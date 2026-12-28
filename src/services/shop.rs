//! La tienda trabajando: junta catálogo, existencias, cobros, citas y correo.

use std::{collections::HashMap, sync::Arc, time::Duration};

use anyhow::{Context, anyhow};
use jiff::{ToSpan, Zoned, civil::Date};
use rand::Rng;
use serde::{Deserialize, Serialize};

use super::{
    cache::Cache,
    live::Live,
    mail::{self, Letter},
    payments::{HOLD_SECONDS, News, Notice, Paypal, State, Stripe, TRANSFER_SECONDS},
};
use crate::{
    config::Config,
    domain::{
        Checks, bag,
        calendar::{self, ROOMS, clock, parse_clock},
        pricing::{Coupon, CouponError, EMBROIDERY_CENTS, Rate, Totals, season_for, totals},
        requests::{Method, Purchase, Visit},
    },
    store::{
        Appointment, Delivery, NewOrder, NewVisit, Order, OrderItem, Payment, Product, Service, Settled, Store,
        StoreError, User, Variant,
    },
};

/// Las existencias cambian con cada compra, que borra lo guardado. Esto es solo
/// por si otra copia del servidor vendió algo y su aviso no llegó.
const FRESH: Duration = Duration::from_secs(20);

#[derive(Clone)]
pub struct Shop {
    pub config: Arc<Config>,
    pub store: Store,
    pub cache: Cache,
    pub live: Live,
    pub stripe: Option<Stripe>,
    pub paypal: Option<Paypal>,
}

#[derive(Debug, thiserror::Error)]
pub enum ShopError {
    #[error("{0}")]
    Refused(&'static str),
    #[error("el total cambió")]
    PriceChanged,
    #[error("el banco rechazó la tarjeta")]
    Declined,
    #[error(transparent)]
    Form(#[from] crate::domain::Rejection),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("la pasarela falló: {0}")]
    Gateway(anyhow::Error),
}

/// Una prenda con su precio de hoy y lo que queda de cada talla.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Piece {
    pub product: Product,
    pub price_cents: i64,
    pub season: String,
    /// Si hay una segunda foto en `static/img`.
    pub second: bool,
    pub variants: Vec<Variant>,
}

impl Piece {
    pub fn left(&self) -> i64 {
        self.variants.iter().map(|variant| variant.stock).sum()
    }

    pub fn is_reduced(&self) -> bool {
        self.price_cents < self.product.price_cents
    }

    /// Los colores, sin repetir y en su orden.
    pub fn colors(&self) -> Vec<&str> {
        let mut colors: Vec<&str> = Vec::new();
        for variant in &self.variants {
            if !colors.contains(&variant.color.as_str()) {
                colors.push(&variant.color);
            }
        }
        colors
    }
}

/// Una línea de la bolsa, con lo que queda en este momento.
#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub variant: i64,
    pub slug: String,
    pub name: String,
    pub kind: String,
    pub color: String,
    pub size: String,
    pub image: String,
    pub initials: String,
    pub quantity: i64,
    pub unit_cents: i64,
    pub left: i64,
}

#[derive(Debug, Serialize)]
pub struct Quote {
    pub lines: Vec<Line>,
    #[serde(flatten)]
    pub totals: Totals,
    /// Por qué no se aplicó el cupón. La bolsa se sigue viendo sin él.
    pub coupon_problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DayState {
    Abierto,
    Completo,
    Cerrado,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Day {
    pub date: Date,
    pub state: DayState,
}

/// Lo que el navegador necesita para cobrar.
#[derive(Debug, Serialize)]
#[serde(tag = "con", rename_all = "lowercase")]
pub enum Opened {
    Stripe {
        key: String,
        secret: String,
    },
    Paypal {
        url: String,
    },
    Prueba,
    /// Resulta que ya estaba pagado.
    Listo,
}

/// Qué tarjeta de prueba se eligió.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestCard {
    Aprobada,
    Rechazada,
    /// El banco pide confirmar, como en 3D Secure.
    Banco,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestResult {
    Paid,
    AskBank,
}

fn piece_line(piece: &Piece, variant: &Variant, item: &bag::Item) -> Line {
    let product = &piece.product;
    let initials = if product.embroidery { item.initials.clone() } else { String::new() };
    Line {
        variant: variant.id,
        slug: product.slug.clone(),
        name: product.name.clone(),
        kind: product.kind.clone(),
        color: variant.color.clone(),
        size: variant.size.clone(),
        image: product.image.clone(),
        unit_cents: piece.price_cents + if initials.is_empty() { 0 } else { EMBROIDERY_CENTS },
        initials,
        quantity: item.quantity,
        left: variant.stock,
    }
}

/// Las líneas que todavía existen en el catálogo.
fn lines(pieces: &[Piece], items: &[bag::Item]) -> Vec<Line> {
    let find = |item: &bag::Item| {
        pieces.iter().find_map(|piece| {
            let variant = piece.variants.iter().find(|variant| variant.id == item.variant)?;
            Some(piece_line(piece, variant, item))
        })
    };
    items.iter().filter_map(find).collect()
}

fn sums(lines: &[Line]) -> impl Iterator<Item = (i64, i64)> {
    lines.iter().map(|line| (line.unit_cents, line.quantity))
}

impl Shop {
    pub fn today() -> Date {
        calendar::now().date()
    }

    /// Todo el catálogo con precio de temporada y existencias.
    pub async fn pieces(&self) -> Result<Vec<Piece>, StoreError> {
        const KEY: &str = "catalogo";
        if let Some(saved) = self.cache.get(KEY).await {
            return Ok(saved);
        }
        let (products, variants, seasons) =
            tokio::try_join!(self.store.products(), self.store.variants(), self.store.seasons())?;
        let today = Self::today();
        let mut by_product: HashMap<i64, Vec<Variant>> = HashMap::new();
        for variant in variants {
            by_product.entry(variant.product_id).or_default().push(variant);
        }
        let pieces: Vec<_> = products
            .into_iter()
            .map(|product| {
                let season = season_for(&seasons, &product.category, today);
                let second = format!("static/img/{}-2-960.webp", product.image);
                Piece {
                    second: self.config.root.join(second).is_file(),
                    price_cents: season.map_or(product.price_cents, |season| season.adjust(product.price_cents)),
                    season: season.map(|season| season.name.clone()).unwrap_or_default(),
                    variants: by_product.remove(&product.id).unwrap_or_default(),
                    product,
                }
            })
            .collect();
        self.cache.set(KEY, &pieces, FRESH).await;
        Ok(pieces)
    }

    /// Las formas de pago que la tienda puede atender ahora mismo.
    pub fn methods(&self) -> Vec<Method> {
        let works = |method: &Method| match method {
            Method::Tarjeta => self.stripe.is_some(),
            Method::Paypal => self.paypal.is_some(),
            Method::Prueba => self.config.test_payments,
            Method::Transferencia => !self.config.bank_details.is_empty(),
            Method::Entrega => true,
        };
        Method::ALL.into_iter().filter(works).collect()
    }

    /// Cuánto cuesta una bolsa. Sin forma de entrega, el envío va en cero.
    pub async fn quote(&self, items: Vec<bag::Item>, delivery: &str, code: &str) -> Result<Quote, StoreError> {
        let lines = lines(&self.pieces().await?, &bag::tidy_items(items));
        let rate = match delivery {
            "" => Rate { price_cents: 0, free_from_cents: 0 },
            slug => self.store.delivery(slug).await?.rate(),
        };
        let today = Self::today();
        let sum = |coupon: Option<&Coupon>| totals(sums(&lines), coupon, rate, today);
        let coupon = if code.is_empty() { Ok(None) } else { self.store.coupon(code).await.map(Some) };
        let (totals, coupon_problem) = match coupon {
            Ok(coupon) => match sum(coupon.as_ref()) {
                Ok(totals) => (totals, None),
                Err(problem) => (sum(None)?, Some(problem.to_string())),
            },
            Err(StoreError::Coupon(problem)) => (sum(None)?, Some(problem.to_string())),
            Err(error) => return Err(error),
        };
        Ok(Quote { lines, totals, coupon_problem })
    }

    /// Hace el pedido y aparta las prendas. El cobro se abre aparte.
    pub async fn buy(&self, asked: &Purchase, user: Option<&User>) -> Result<Order, ShopError> {
        let delivery = self.delivery_for(asked).await?;
        let lines = lines(&self.pieces().await?, &asked.items);
        if lines.len() != asked.items.len() {
            return Err(ShopError::Refused("Una prenda de tu bolsa ya no está a la venta. Quítala para seguir."));
        }
        let coupon = match asked.coupon.as_str() {
            "" => None,
            code => Some(self.store.coupon(code).await?),
        };
        let coupon_error = |problem: CouponError| ShopError::Store(problem.into());
        let totals = totals(sums(&lines), coupon.as_ref(), delivery.rate(), Self::today()).map_err(coupon_error)?;
        if totals.total_cents != asked.seen_cents {
            return Err(ShopError::PriceChanged);
        }
        // Un cupón puede cubrirlo todo: entonces no hay nada que cobrar.
        let method = if totals.total_cents == 0 { Method::Entrega } else { asked.method };
        let hold = match method {
            Method::Entrega => None,
            Method::Transferencia => Some(TRANSFER_SECONDS),
            _ => Some(HOLD_SECONDS),
        };
        let items = lines
            .into_iter()
            .map(|line| OrderItem {
                variant_id: line.variant,
                name: line.name,
                color: line.color,
                size: line.size,
                image: line.image,
                initials: line.initials,
                quantity: line.quantity,
                unit_cents: line.unit_cents,
            })
            .collect();
        let order = self
            .store
            .place(&NewOrder {
                user_id: user.map(|user| user.id),
                name: &asked.name,
                email: &asked.email,
                phone: &asked.phone,
                delivery_id: delivery.id,
                address: if delivery.needs_address { &asked.address } else { "" },
                city: if delivery.needs_address { &asked.city } else { "" },
                notes: &asked.notes,
                items,
                totals,
                coupon: coupon.as_ref(),
                method,
                hold,
            })
            .await?;
        self.stock_changed().await;
        // Si se paga en línea, se escribe cuando el pago llegue.
        if !method.is_online() {
            self.write_order(&order).await;
        }
        Ok(order)
    }

    async fn delivery_for(&self, asked: &Purchase) -> Result<Delivery, ShopError> {
        let delivery = self.store.delivery(&asked.delivery).await?;
        let mut checks = Checks::default();
        if delivery.needs_address {
            checks.require(asked.address.chars().count() >= 8, "address", "Escribe la dirección de entrega.");
            checks.require(asked.city.chars().count() >= 3, "city", "Escribe la ciudad.");
        }
        checks.finish()?;
        self.check_method(asked.method, &delivery)?;
        Ok(delivery)
    }

    fn check_method(&self, method: Method, delivery: &Delivery) -> Result<(), ShopError> {
        if !self.methods().contains(&method) {
            return Err(ShopError::Refused("Esa forma de pago no está disponible. Elige otra."));
        }
        if method == Method::Entrega && !delivery.pay_on_arrival {
            return Err(ShopError::Refused("Con ese envío hay que pagar antes. Elige otra forma de pago."));
        }
        Ok(())
    }

    /// Cambia la forma de pago de un pedido que aún no se paga.
    pub async fn switch_method(&self, code: &str, method: Method) -> Result<Order, ShopError> {
        let order = self.payable(code).await?;
        self.check_method(method, &self.store.delivery(&order.delivery_slug).await?)?;
        if order.method == method.name() {
            return Ok(order);
        }
        if self.close_open_payments(&order).await? {
            return Ok(self.store.order(code).await?);
        }
        let hold = (method == Method::Transferencia).then_some(TRANSFER_SECONDS);
        let order = self.store.change_method(code, method, hold).await?;
        if !method.is_online() {
            self.write_order(&order).await;
        }
        Ok(order)
    }

    async fn payable(&self, code: &str) -> Result<Order, ShopError> {
        let order = self.store.order(code).await?;
        if order.can_be_paid() {
            Ok(order)
        } else {
            Err(ShopError::Refused("Este pedido ya no espera un pago en línea."))
        }
    }

    /// Prepara el cobro con la forma de pago del pedido.
    pub async fn open_payment(&self, code: &str) -> Result<Opened, ShopError> {
        let order = self.store.order(code).await?;
        if order.payment == "pagado" {
            return Ok(Opened::Listo);
        }
        let order = self.payable(&order.code).await?;
        let payments = self.store.payments(order.id).await?;
        let attempt = i64::try_from(payments.len()).unwrap_or(i64::MAX);
        match Method::from_name(&order.method) {
            Some(Method::Tarjeta) => self.open_stripe(&order, &payments, attempt).await,
            Some(Method::Paypal) => {
                let paypal = self.paypal.as_ref().context("PayPal no está configurado").map_err(ShopError::Gateway)?;
                self.close_open_payments(&order).await?;
                let opened = paypal.open(&order, attempt, &self.config.base_url).await;
                let (reference, url) = opened.map_err(ShopError::Gateway)?;
                self.store.add_payment(&order, "paypal", &reference).await?;
                Ok(Opened::Paypal { url })
            }
            Some(Method::Prueba) if self.config.test_payments => Ok(Opened::Prueba),
            _ => Err(ShopError::Refused("Este pedido no se paga en línea.")),
        }
    }

    async fn open_stripe(&self, order: &Order, payments: &[Payment], attempt: i64) -> Result<Opened, ShopError> {
        let stripe = self.stripe.as_ref().context("Stripe no está configurado").map_err(ShopError::Gateway)?;
        // Una tarjeta rechazada no cierra el intento: se vuelve a usar el mismo.
        let known = payments
            .iter()
            .rev()
            .find(|payment| payment.provider == "stripe" && matches!(payment.status.as_str(), "abierto" | "rechazado"));
        if let Some(known) = known {
            let intent = stripe.find(&known.reference).await.map_err(ShopError::Gateway)?;
            match (intent.state(), intent.client_secret) {
                (State::Open, Some(secret)) => {
                    return Ok(Opened::Stripe { key: stripe.publishable_key().to_owned(), secret });
                }
                (State::Paid { charge, cents }, _) => {
                    self.paid("stripe", &known.reference, &charge, cents).await?;
                    return Ok(Opened::Listo);
                }
                _ => self.store.close_payment(known.id, "anulado").await?,
            }
        }
        let intent = stripe.open(order, attempt).await.map_err(ShopError::Gateway)?;
        self.store.add_payment(order, "stripe", &intent.id).await?;
        let secret = intent.client_secret.ok_or_else(|| ShopError::Gateway(anyhow!("cobro sin clave")))?;
        Ok(Opened::Stripe { key: stripe.publishable_key().to_owned(), secret })
    }

    /// Cierra lo que estuviera a medias para que nadie pague dos veces.
    /// Devuelve `true` si resulta que uno ya estaba pagado.
    async fn close_open_payments(&self, order: &Order) -> Result<bool, ShopError> {
        for payment in self.store.payments(order.id).await? {
            if !matches!(payment.status.as_str(), "abierto" | "rechazado") {
                continue;
            }
            // Una orden de PayPal que no se cobra caduca sola: basta con no cobrarla.
            if let (Some(stripe), "stripe") = (&self.stripe, payment.provider.as_str()) {
                let state = stripe.void(&payment.reference).await.map_err(ShopError::Gateway)?;
                if let State::Paid { charge, cents } = state {
                    self.paid("stripe", &payment.reference, &charge, cents).await?;
                    return Ok(true);
                }
            }
            self.store.close_payment(payment.id, "anulado").await?;
        }
        Ok(false)
    }

    /// Paga con una tarjeta de prueba. En producción esto no existe.
    pub async fn pay_with_test_card(
        &self,
        code: &str,
        card: TestCard,
        bank_said_yes: bool,
    ) -> Result<TestResult, ShopError> {
        if !self.config.test_payments {
            return Err(StoreError::NotFound.into());
        }
        let order = self.payable(code).await?;
        if order.method != Method::Prueba.name() {
            return Err(ShopError::Refused("Este pedido se paga de otra forma."));
        }
        if card == TestCard::Banco && !bank_said_yes {
            return Ok(TestResult::AskBank);
        }
        let reference = format!("prueba-{:016x}", rand::rng().random::<u64>());
        self.store.add_payment(&order, "prueba", &reference).await?;
        if card == TestCard::Rechazada {
            let payment = self.store.payment("prueba", &reference).await?;
            self.store.close_payment(payment.id, "rechazado").await?;
            return Err(ShopError::Declined);
        }
        self.paid("prueba", &reference, &reference, order.total_cents).await?;
        Ok(TestResult::Paid)
    }

    /// La persona volvió de `PayPal` después de aprobar.
    pub async fn finish_paypal(&self, code: &str, reference: &str) -> Result<(), ShopError> {
        let order = self.store.order(code).await?;
        let payment = self.store.payment("paypal", reference).await?;
        if payment.order_id != order.id {
            return Err(StoreError::NotFound.into());
        }
        self.capture(&payment, &order).await
    }

    async fn capture(&self, payment: &Payment, order: &Order) -> Result<(), ShopError> {
        // Si el pedido ya se soltó o se pagó de otra forma, aprobar no cobra nada.
        if payment.status != "abierto" || !order.can_be_paid() {
            return Ok(());
        }
        let Some(paypal) = &self.paypal else { return Ok(()) };
        match paypal.capture(&payment.reference).await.map_err(ShopError::Gateway)? {
            State::Paid { charge, cents } => Ok(self.paid("paypal", &payment.reference, &charge, cents).await?),
            State::Failed => {
                self.store.close_payment(payment.id, "rechazado").await?;
                Err(ShopError::Declined)
            }
            State::Open | State::Void => Ok(()),
        }
    }

    /// El pedido al día. Si el aviso de Stripe tarda, se le pregunta.
    pub async fn refreshed(&self, code: &str) -> Result<Order, StoreError> {
        let order = self.store.order(code).await?;
        let Some(stripe) = self.stripe.as_ref().filter(|_| order.can_be_paid()) else { return Ok(order) };
        for payment in self.store.payments(order.id).await? {
            if payment.provider != "stripe" || payment.status == "anulado" {
                continue;
            }
            match stripe.find(&payment.reference).await.map(|intent| intent.state()) {
                Ok(State::Paid { charge, cents }) => {
                    self.paid("stripe", &payment.reference, &charge, cents).await?;
                    return self.store.order(code).await;
                }
                Ok(_) => {}
                Err(error) => tracing::warn!(error = format!("{error:#}"), "no se pudo consultar un cobro"),
            }
        }
        Ok(order)
    }

    /// Un aviso comprobado de una pasarela.
    pub async fn heard(&self, provider: &str, notice: &Notice) -> Result<(), ShopError> {
        let event = format!("{provider}:{}", notice.event);
        if !self.store.is_new_event(&event).await? {
            return Ok(());
        }
        let done = self.attend(provider, notice).await;
        if done.is_err() {
            // Sin anotarlo como atendido, la pasarela lo repetirá más tarde.
            self.store.forget_event(&event).await?;
        }
        done
    }

    async fn attend(&self, provider: &str, notice: &Notice) -> Result<(), ShopError> {
        let payment = match self.store.payment(provider, &notice.reference).await {
            Ok(payment) => payment,
            // De otro sistema que usa la misma cuenta.
            Err(StoreError::NotFound) => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        match &notice.news {
            News::State(State::Paid { charge, cents }) => {
                self.paid(provider, &notice.reference, charge, *cents).await?;
            }
            News::State(State::Failed) => self.store.close_payment(payment.id, "rechazado").await?,
            News::State(State::Void) => self.store.close_payment(payment.id, "anulado").await?,
            News::State(State::Open) => {}
            News::Refunded(total) => self.store.refunded(payment.id, *total).await?,
            News::Approved => {
                let order = self.store.order_by_id(payment.order_id).await?;
                self.capture(&payment, &order).await?;
            }
        }
        Ok(())
    }

    /// Anota un pago y sigue con el pedido. Repetirlo no cambia nada.
    async fn paid(&self, provider: &str, reference: &str, charge: &str, cents: i64) -> Result<(), StoreError> {
        let known = self.store.payment(provider, reference).await?;
        if cents < known.amount_cents {
            tracing::error!(provider, cents, expected = known.amount_cents, "llegó un pago por menos de lo pedido");
            return Ok(());
        }
        match self.store.settle(provider, reference, charge).await? {
            Settled::Nothing => {}
            Settled::Paid(order) => self.write_order(&order).await,
            Settled::Unwanted(payment, order) => {
                tracing::warn!(pedido = order.id, "pago tardío o repetido: se devuelve");
                self.return_payment(&payment, payment.amount_cents, &order).await?;
            }
        }
        Ok(())
    }

    /// Devuelve dinero de un cobro. Si la pasarela falla, queda pendiente en el panel.
    async fn return_payment(&self, payment: &Payment, cents: i64, order: &Order) -> Result<bool, StoreError> {
        // La llave cambia con lo ya devuelto: repetir el clic no devuelve dos veces.
        let key = format!("devolver-{}-{}-{cents}", payment.id, payment.refunded_cents);
        let result = match (payment.provider.as_str(), &self.stripe, &self.paypal) {
            ("stripe", Some(stripe), _) => stripe.refund(&payment.charge, cents, &key).await,
            ("paypal", _, Some(paypal)) => paypal.refund(&payment.charge, cents, &key).await,
            ("prueba", ..) => Ok(()),
            _ => Err(anyhow!("la pasarela {} ya no está configurada", payment.provider)),
        };
        match result {
            Ok(()) => {
                self.store.refunded(payment.id, payment.refunded_cents + cents).await?;
                Ok(true)
            }
            Err(error) => {
                tracing::error!(error = format!("{error:#}"), "no se pudo devolver un pago; queda en el panel");
                self.store.set_payment(&order.code, "por_devolver").await?;
                Ok(false)
            }
        }
    }

    /// Devuelve hasta `cents` de lo cobrado en un pedido.
    pub async fn refund(&self, code: &str, cents: i64) -> Result<Order, ShopError> {
        let order = self.store.order(code).await?;
        let payments = self.store.payments(order.id).await?;
        let mut rest = cents;
        for payment in payments.iter().filter(|payment| payment.status == "cobrado") {
            let part = rest.min(payment.amount_cents - payment.refunded_cents);
            if part > 0 {
                if !self.return_payment(payment, part, &order).await? {
                    return Err(ShopError::Refused("La pasarela no aceptó la devolución. Inténtalo más tarde."));
                }
                rest -= part;
            }
        }
        if rest == cents {
            return Err(ShopError::Refused("En ese pedido no queda nada cobrado en línea por devolver."));
        }
        Ok(self.store.order(code).await?)
    }

    /// Cancela un pedido, devuelve las prendas a su sitio y el dinero a su dueño.
    pub async fn cancel(&self, code: &str, by_house: bool) -> Result<Order, ShopError> {
        let before = self.store.order(code).await?;
        if before.payment == "pendiente"
            && let Err(error) = self.close_open_payments(&before).await
        {
            // Si llega a pagarse después, el aviso encontrará el pedido cancelado y lo devolverá.
            tracing::warn!(%error, "quedó un cobro abierto en un pedido cancelado");
        }
        let mut order = self.store.cancel_order(code, by_house).await?;
        self.stock_changed().await;
        if matches!(order.payment.as_str(), "pagado" | "devuelto_parte") {
            // Lo que se pagó por transferencia o en persona se devuelve a mano.
            self.store.set_payment(code, "por_devolver").await?;
            for payment in self.store.payments(order.id).await? {
                let rest = payment.amount_cents - payment.refunded_cents;
                if payment.status == "cobrado" && rest > 0 {
                    self.return_payment(&payment, rest, &order).await?;
                }
            }
            order = self.store.order(code).await?;
        }
        self.write_order(&order).await;
        Ok(order)
    }

    /// El equipo mueve un pedido: en preparación, enviado o entregado.
    pub async fn advance(&self, code: &str, status: &str) -> Result<Order, StoreError> {
        let order = self.store.move_order(code, status).await?;
        if status == "enviado" {
            self.write_order(&order).await;
        }
        Ok(order)
    }

    pub async fn confirm_transfer(&self, code: &str) -> Result<Order, StoreError> {
        let order = self.store.confirm_transfer(code).await?;
        self.write_order(&order).await;
        Ok(order)
    }

    /// Los días en que se puede reservar un servicio y cómo están.
    pub async fn calendar(&self, service: &str) -> Result<Vec<Day>, StoreError> {
        let key = format!("citas:mes:{service}");
        if let Some(saved) = self.cache.get(&key).await {
            return Ok(saved);
        }
        let now = calendar::now();
        let today = now.date();
        let last = calendar::last_day(today).unwrap_or(today);
        let service = self.store.service(service).await?;
        let (closed, busy) = tokio::try_join!(self.store.closures(), self.store.busy(today, last))?;
        let days: Vec<_> = today
            .series(1.day())
            .take_while(|date| *date <= last)
            .map(|date| {
                let starts = if closed.contains(&date) { Vec::new() } else { starts(&service, date, &now) };
                let taken = busy.get(&date).map_or(&[][..], Vec::as_slice);
                let state = match (starts.is_empty(), starts.iter().any(|start| free(taken, *start, &service) > 0)) {
                    (true, _) => DayState::Cerrado,
                    (false, true) => DayState::Abierto,
                    (false, false) => DayState::Completo,
                };
                Day { date, state }
            })
            .collect();
        self.cache.set(&key, &days, FRESH).await;
        Ok(days)
    }

    /// Las horas libres de un día.
    pub async fn hours(&self, service: &str, date: Date) -> Result<Vec<String>, StoreError> {
        let now = calendar::now();
        let service = self.store.service(service).await?;
        let (closed, busy) = tokio::try_join!(self.store.closures(), self.store.busy(date, date))?;
        if !calendar::is_bookable(date, now.date()) || closed.contains(&date) {
            return Ok(Vec::new());
        }
        let taken = busy.get(&date).map_or(&[][..], Vec::as_slice);
        let open = starts(&service, date, &now).into_iter().filter(|start| free(taken, *start, &service) > 0);
        Ok(open.map(clock).collect())
    }

    pub async fn visit(&self, asked: &Visit, user: Option<&User>) -> Result<Appointment, ShopError> {
        let service = self.store.service(&asked.service).await?;
        let now = calendar::now();
        let start = parse_clock(&asked.time).ok_or(ShopError::Refused("Elige una hora de la lista."))?;
        if !calendar::is_bookable(asked.date, now.date()) || !starts(&service, asked.date, &now).contains(&start) {
            return Err(ShopError::Refused("Esa hora ya no está disponible. Elige otra."));
        }
        let visit = self
            .store
            .book(&NewVisit {
                user_id: user.map(|user| user.id),
                service_id: service.id,
                date: asked.date,
                start,
                end: start + service.minutes,
                name: &asked.name,
                email: &asked.email,
                phone: &asked.phone,
                notes: &asked.notes,
            })
            .await?;
        self.visits_changed().await;
        self.write_visit(&visit).await;
        Ok(visit)
    }

    pub async fn move_visit(&self, code: &str, status: &str) -> Result<Appointment, StoreError> {
        let visit = self.store.move_appointment(code, status).await?;
        self.visits_changed().await;
        if status == "cancelada" {
            self.write_visit(&visit).await;
        }
        Ok(visit)
    }

    async fn write_order(&self, order: &Order) {
        let letter = async {
            let items = self.store.items(order.id).await?;
            Ok::<_, StoreError>(mail::about_order(order, &items, &self.config))
        };
        match letter.await {
            Ok(letter) => self.post(&order.email, letter).await,
            Err(error) => tracing::error!(%error, "no se pudo preparar un correo"),
        }
    }

    async fn write_visit(&self, visit: &Appointment) {
        self.post(&visit.email, mail::about_visit(visit, &self.config.base_url)).await;
    }

    /// Deja un correo en la bandeja de salida. Sin SMTP no se guarda ninguno.
    async fn post(&self, to: &str, letter: Letter) {
        if self.config.smtp_url.is_none() || to.is_empty() {
            return;
        }
        if let Err(error) = self.store.queue_letter(to, &letter.subject, &letter.body).await {
            tracing::error!(%error, "no se pudo guardar un correo");
        }
    }

    /// Olvida el catálogo guardado y avisa a quienes están mirando.
    pub async fn stock_changed(&self) {
        self.cache.forget("catalogo").await;
        self.live.announce("prendas").await;
    }

    async fn visits_changed(&self) {
        self.cache.forget("citas:").await;
        self.live.announce("citas").await;
    }

    /// Algo cambió desde el panel: todo lo guardado puede ser viejo.
    pub async fn everything_changed(&self) {
        self.cache.forget("").await;
        self.live.announce("todo").await;
    }

    /// Vuelve a poner a la venta lo que nadie terminó de pagar.
    pub async fn release_expired(&self) -> Result<(), ShopError> {
        for order in self.store.expired().await? {
            // Si justo se pagó, el pedido sigue; si no, se suelta.
            if order.payment == "pendiente" && self.close_open_payments(&order).await? {
                continue;
            }
            match self.store.cancel_order(&order.code, true).await {
                Ok(order) => {
                    self.stock_changed().await;
                    self.write_order(&order).await;
                }
                // Se canceló o se pagó mientras tanto.
                Err(StoreError::NotFound) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub async fn release_forever(self) {
        let mut pause = tokio::time::interval(Duration::from_secs(30));
        loop {
            pause.tick().await;
            if let Err(error) = self.release_expired().await {
                tracing::error!(%error, "no se pudieron revisar los pedidos sin pagar");
            }
        }
    }
}

/// Probadores libres para un servicio que empieza a esa hora.
fn free(busy: &[calendar::Busy], start: i64, service: &Service) -> i64 {
    ROOMS - i64::try_from(calendar::peak(busy, start, start + service.minutes)).unwrap_or(ROOMS)
}

fn starts(service: &Service, date: Date, now: &Zoned) -> Vec<i64> {
    if calendar::on_weekday(&service.weekdays, date) {
        calendar::starts(date, service.minutes, now)
    } else {
        Vec::new()
    }
}
