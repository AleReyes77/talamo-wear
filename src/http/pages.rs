//! Las páginas del sitio.

use askama::Template;
use axum::{
    Form,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;

use super::{
    AppState,
    error::{AppError, PageError},
    ics,
    seo::{self, FAQ},
    session::SignedIn,
    view::{ADDRESS, Shell, filters},
};
use crate::{
    domain::{
        pricing::{EMBROIDERY_CENTS, Season},
        requests::Method,
        tidy,
    },
    services::shop::{Piece, Shop, ShopError},
    store::{Appointment, Delivery, Media, Offer, Order, OrderItem, Review, Service, User},
};

type Page = Result<Html<String>, PageError>;

/// Las categorías, en el orden en que se enseñan.
const CATEGORIES: [(&str, &str); 7] = [
    ("camisas", "Camisas"),
    ("calzado", "Tenis y calzado"),
    ("abrigos", "Abrigos"),
    ("punto", "Punto"),
    ("pantalones", "Pantalones"),
    ("vestidos", "Vestidos y faldas"),
    ("accesorios", "Accesorios"),
];

/// Las telas de la casa y lo que se siente al tocarlas.
const FABRICS: [(&str, &str, &str); 6] = [
    ("lino", "Lino", "Fresco y un poco áspero. Se suaviza cada vez que lo lavas."),
    ("mezclilla", "Mezclilla", "Pesada al principio, tuya al mes. El color cede donde doblas el cuerpo."),
    ("espiga", "Lana en espiga", "Densa y tibia. No la atraviesa el viento de diciembre."),
    ("saten", "Satén", "Frío al primer roce. Resbala y se queda quieto en cuanto toma tu temperatura."),
    ("terciopelo", "Terciopelo", "Cambia de tono según hacia dónde pases la mano."),
    ("ante", "Ante", "Seco y suave. Guarda la marca del dedo hasta que lo cepillas."),
];

#[derive(Template)]
#[template(path = "home.html")]
struct Home {
    shell: Shell,
    pieces: Vec<Piece>,
    categories: Vec<(&'static str, &'static str)>,
    fabrics: &'static [(&'static str, &'static str, &'static str)],
    services: Vec<Service>,
    season: Option<Season>,
    offers: Vec<Offer>,
    reviews: Vec<Review>,
    rating: Option<(f64, i64)>,
    gallery: Vec<Media>,
    faq: &'static [(&'static str, &'static str)],
    address: &'static str,
}

/// Solo las categorías que tienen algo.
fn categories(pieces: &[Piece]) -> Vec<(&'static str, &'static str)> {
    let has = |key: &str| pieces.iter().any(|piece| piece.product.category == key);
    CATEGORIES.into_iter().filter(|(key, _)| has(key)).collect()
}

pub async fn home(State(state): State<AppState>) -> Page {
    let store = &state.shop.store;
    let today = Shop::today();
    let (pieces, services, seasons, offers) =
        tokio::try_join!(state.shop.pieces(), store.services(), store.seasons(), store.offers(today))?;
    let (reviews, rating, gallery) = tokio::try_join!(store.reviews(), store.rating(), store.gallery(false))?;
    let shell = Shell::new(
        &state,
        "portada",
        "/",
        "Tálamo Wear | Camisas, tenis y abrigos hechos en Granada",
        "Ropa que se siente antes de verse: camisas de lino, tenis, abrigos de lana y punto hechos en Granada, Nicaragua. Compra en línea o reserva una prueba a solas.",
    );
    let structured = seo::home(&state.shop.config.base_url, &shell, rating);
    let page = Home {
        shell: shell.describing(&structured),
        categories: categories(&pieces),
        pieces,
        fabrics: &FABRICS,
        services,
        season: seasons.into_iter().rfind(|season| (season.starts_on..=season.ends_on).contains(&today)),
        offers,
        reviews,
        rating,
        gallery,
        faq: FAQ,
        address: ADDRESS,
    };
    Ok(Html(page.render()?))
}

#[derive(Template)]
#[template(path = "collection.html")]
struct Collection {
    shell: Shell,
    pieces: Vec<Piece>,
    categories: Vec<(&'static str, &'static str)>,
    chosen: String,
}

#[derive(Deserialize, Default)]
pub struct InCategory {
    #[serde(default)]
    categoria: String,
}

pub async fn collection(State(state): State<AppState>, Query(asked): Query<InCategory>) -> Page {
    let pieces = state.shop.pieces().await?;
    let categories = categories(&pieces);
    let chosen = categories.iter().find(|(key, _)| *key == asked.categoria).map_or("", |(key, _)| key).to_owned();
    let shell = Shell::new(
        &state,
        "coleccion",
        "/coleccion",
        "Colección completa y precios | Tálamo Wear",
        "Todas las prendas de Tálamo Wear con su precio de hoy y las tallas que quedan: camisas, calzado, pantalones, vestidos, abrigos, punto y accesorios.",
    );
    let structured = seo::collection(&state.shop.config.base_url, &pieces);
    Ok(Html(Collection { shell: shell.describing(&structured), pieces, categories, chosen }.render()?))
}

#[derive(Template)]
#[template(path = "product.html")]
struct ProductPage {
    shell: Shell,
    piece: Piece,
    near: Vec<Piece>,
    embroidery_cents: i64,
}

pub async fn product(State(state): State<AppState>, Path(slug): Path<String>) -> Page {
    let mut others = state.shop.pieces().await?;
    let position = others.iter().position(|piece| piece.product.slug == slug).ok_or(AppError::NotFound)?;
    let piece = others.remove(position);
    // Primero lo que se hace con la misma tela; después, lo que sigue en la lista.
    others.sort_by_key(|other| other.product.fabric != piece.product.fabric);
    others.truncate(4);
    let product = &piece.product;
    let mut shell = Shell::new(
        &state,
        "prenda",
        &format!("/prendas/{slug}"),
        &format!("{}: {} | Tálamo Wear", product.name, product.kind.to_lowercase()),
        &format!("{} {} {}.", product.tagline, product.description, product.composition.trim_end_matches('.')),
    );
    shell.image = format!("{}/static/img/{}-960.webp", state.shop.config.base_url, product.image);
    let structured = seo::product(&state.shop.config.base_url, &piece);
    let page =
        ProductPage { shell: shell.describing(&structured), piece, near: others, embroidery_cents: EMBROIDERY_CENTS };
    Ok(Html(page.render()?))
}

/// Una forma de pago, como se lee al elegirla.
struct Way {
    name: &'static str,
    title: &'static str,
    note: &'static str,
}

fn way(method: Method) -> Way {
    let (title, note) = match method {
        Method::Tarjeta => ("Tarjeta, Apple Pay o Google Pay", "Los datos los guarda Stripe, nunca nosotros."),
        Method::Paypal => ("PayPal", "Apruebas en PayPal y vuelves aquí."),
        Method::Prueba => ("Tarjeta de prueba", "Para ver cómo funciona el pago. No mueve dinero."),
        Method::Transferencia => ("Transferencia bancaria", "Guardamos tus prendas 48 horas."),
        Method::Entrega => ("Al recibir", "En efectivo o con tarjeta, cuando la tengas en las manos."),
    };
    Way { name: method.name(), title, note }
}

#[derive(Template)]
#[template(path = "checkout.html")]
struct Checkout {
    shell: Shell,
    deliveries: Vec<Delivery>,
    ways: Vec<Way>,
}

pub async fn checkout(State(state): State<AppState>) -> Page {
    let shell = Shell::new(&state, "comprar", "/pagar", "Tu compra | Tálamo Wear", "Entrega y pago.").private();
    let ways = state.shop.methods().into_iter().map(way).collect();
    Ok(Html(Checkout { shell, deliveries: state.shop.store.deliveries().await?, ways }.render()?))
}

#[derive(Template)]
#[template(path = "pay.html")]
struct Pay {
    shell: Shell,
    order: Order,
    items: Vec<OrderItem>,
    ways: Vec<Way>,
    /// Vuelve de una pasarela que no pudo cobrar.
    problem: &'static str,
}

#[derive(Deserialize, Default)]
pub struct Returning {
    #[serde(default)]
    problema: String,
}

pub async fn pay(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Query(back): Query<Returning>,
) -> Result<Response, PageError> {
    let order = state.shop.refreshed(&code).await?;
    if !order.can_be_paid() {
        return Ok(Redirect::to(&format!("/pedido/{code}")).into_response());
    }
    let delivery = state.shop.store.delivery(&order.delivery_slug).await;
    let on_arrival = delivery.is_ok_and(|delivery| delivery.pay_on_arrival);
    let methods = state.shop.methods().into_iter().filter(|method| *method != Method::Entrega || on_arrival);
    let shell =
        Shell::new(&state, "pagar", &format!("/pagar/{code}"), "Pagar | Tálamo Wear", "Paga tu pedido.").private();
    let page = Pay {
        shell,
        items: state.shop.store.items(order.id).await?,
        ways: methods.map(way).collect(),
        problem: match back.problema.as_str() {
            "rechazado" => "PayPal no pudo cobrar. No se movió dinero: intenta de nuevo o elige otra forma.",
            "" => "",
            _ => "No pudimos hablar con PayPal. No se movió dinero: intenta de nuevo o elige otra forma.",
        },
        order,
    };
    Ok(Html(page.render()?).into_response())
}

#[derive(Deserialize)]
pub struct Token {
    token: String,
}

/// `PayPal` manda de vuelta a la persona con el número de la orden.
pub async fn back_from_paypal(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Query(back): Query<Token>,
) -> Result<Redirect, PageError> {
    let page = match state.shop.finish_paypal(&code, &back.token).await {
        Ok(()) => format!("/pedido/{code}?pago=recibido"),
        Err(ShopError::Declined) => format!("/pagar/{code}?problema=rechazado"),
        Err(ShopError::Gateway(error)) => {
            tracing::error!(error = format!("{error:#}"), "no se pudo cobrar con PayPal");
            format!("/pagar/{code}?problema=paypal")
        }
        Err(error) => return Err(AppError::from(error).into()),
    };
    Ok(Redirect::to(&page))
}

#[derive(Template)]
#[template(path = "order.html")]
struct OrderPage {
    shell: Shell,
    order: Order,
    items: Vec<OrderItem>,
    bank_details: Vec<String>,
    address: &'static str,
    /// La pasarela mandó de vuelta a esta persona, pero su aviso aún no llega.
    waiting: bool,
    can_review: bool,
    reviewed: bool,
}

impl OrderPage {
    /// En qué paso va, de 1 a 4. Un pedido cancelado no tiene.
    fn step(&self) -> i64 {
        match self.order.status.as_str() {
            "pendiente" => 1,
            "confirmado" => 2,
            "preparando" => 3,
            "enviado" => 4,
            "entregado" => 5,
            _ => 0,
        }
    }
}

#[derive(Deserialize, Default)]
pub struct Arrival {
    #[serde(default)]
    pago: String,
    #[serde(default)]
    opinion: String,
}

pub async fn order(State(state): State<AppState>, Path(code): Path<String>, Query(arrival): Query<Arrival>) -> Page {
    let order = state.shop.refreshed(&code).await?;
    let store = &state.shop.store;
    let (items, reviewed) = tokio::try_join!(store.items(order.id), store.has_review(order.id))?;
    let shell =
        Shell::new(&state, "pedido", &format!("/pedido/{code}"), "Tu pedido | Tálamo Wear", "Tu pedido.").private();
    let page = OrderPage {
        shell,
        waiting: arrival.pago == "recibido" && order.status == "pendiente",
        can_review: order.status == "entregado" && !reviewed,
        reviewed: arrival.opinion == "gracias",
        bank_details: if order.payment == "por_verificar" && order.status == "pendiente" {
            state.shop.config.bank_details.clone()
        } else {
            Vec::new()
        },
        address: ADDRESS,
        order,
        items,
    };
    Ok(Html(page.render()?))
}

pub async fn cancel_order(State(state): State<AppState>, Path(code): Path<String>) -> Result<Redirect, PageError> {
    if state.shop.store.order(&code).await?.can_be_cancelled() {
        state.shop.cancel(&code, false).await?;
    }
    Ok(Redirect::to(&format!("/pedido/{code}")))
}

#[derive(Deserialize)]
pub struct Opinion {
    rating: i64,
    body: String,
}

pub async fn review(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Form(opinion): Form<Opinion>,
) -> Result<Redirect, PageError> {
    let store = &state.shop.store;
    let order = store.order(&code).await?;
    if order.status != "entregado" || store.has_review(order.id).await? {
        return Err(AppError::Conflict.into());
    }
    let body = tidy(&opinion.body);
    if !(1..=5).contains(&opinion.rating) || !(10..=600).contains(&body.chars().count()) {
        return Err(AppError::Invalid("Elige una nota y escribe entre 10 y 600 letras.".into()).into());
    }
    let items = store.items(order.id).await?;
    let piece = items.first().map_or("", |item| &item.name);
    let first_name = order.name.split(' ').next().unwrap_or_default();
    store.add_review(order.id, first_name, piece, opinion.rating, &body).await?;
    Ok(Redirect::to(&format!("/pedido/{code}?opinion=gracias")))
}

#[derive(Template)]
#[template(path = "visit.html")]
struct VisitPage {
    shell: Shell,
    visit: Appointment,
    address: &'static str,
}

pub async fn visit(State(state): State<AppState>, Path(code): Path<String>) -> Page {
    let visit = state.shop.store.appointment(&code).await?;
    let shell = Shell::new(&state, "cita", &format!("/cita/{code}"), "Tu cita | Tálamo Wear", "Tu cita.").private();
    Ok(Html(VisitPage { shell, visit, address: ADDRESS }.render()?))
}

pub async fn calendar_file(State(state): State<AppState>, Path(code): Path<String>) -> Result<Response, PageError> {
    let visit = state.shop.store.appointment(&code).await?;
    let file = ics::event(&visit, ADDRESS, &state.shop.config.base_url);
    let headers = [
        (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
        (header::CONTENT_DISPOSITION, "attachment; filename=\"talamo-wear.ics\""),
    ];
    Ok((headers, file).into_response())
}

pub async fn cancel_visit(State(state): State<AppState>, Path(code): Path<String>) -> Result<Redirect, PageError> {
    if state.shop.store.appointment(&code).await?.can_be_cancelled() {
        state.shop.move_visit(&code, "cancelada").await?;
    }
    Ok(Redirect::to(&format!("/cita/{code}")))
}

#[derive(Template)]
#[template(path = "privacy.html")]
struct Privacy {
    shell: Shell,
}

pub async fn privacy(State(state): State<AppState>) -> Page {
    let description =
        "Qué datos guarda Tálamo Wear cuando compras o abres una cuenta, para qué los usa y cómo borrarlos.";
    let shell = Shell::new(&state, "texto", "/privacidad", "Privacidad | Tálamo Wear", description);
    Ok(Html(Privacy { shell }.render()?))
}

#[derive(Template)]
#[template(path = "account.html")]
struct Account {
    shell: Shell,
    user: Option<User>,
    orders: Vec<Order>,
    visits: Vec<Appointment>,
    for_team: bool,
}

#[derive(Deserialize, Default)]
pub struct Back {
    #[serde(default)]
    volver: String,
}

pub async fn account(
    State(state): State<AppState>,
    person: Option<SignedIn>,
    Query(back): Query<Back>,
) -> Result<Response, PageError> {
    let user = person.map(|person| person.user);
    if user.as_ref().is_some_and(User::is_admin) {
        return Ok(Redirect::to("/admin").into_response());
    }
    let store = &state.shop.store;
    let (orders, visits) = match &user {
        Some(user) => tokio::try_join!(store.orders_of(user.id), store.appointments_of(user.id))?,
        None => (Vec::new(), Vec::new()),
    };
    let shell =
        Shell::new(&state, "cuenta", "/cuenta", "Tu cuenta | Tálamo Wear", "Tus pedidos y tus datos.").private();
    let page = Account { shell, user, orders, visits, for_team: back.volver == "panel" };
    Ok(Html(page.render()?).into_response())
}

pub async fn robots(State(state): State<AppState>) -> Response {
    let base = &state.shop.config.base_url;
    let private = ["/admin", "/api/", "/cuenta", "/pagar", "/pedido/", "/cita/"];
    let rules = private.map(|path| format!("Disallow: {path}")).join("\n");
    let text = format!("User-agent: *\n{rules}\n\nSitemap: {base}/sitemap.xml\n");
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response()
}

pub async fn sitemap(State(state): State<AppState>) -> Result<Response, AppError> {
    let xml = seo::sitemap(&state.shop.config.base_url, &state.shop.pieces().await?);
    Ok(([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], xml).into_response())
}

/// Si la tienda puede atender: la base responde y, si hay Redis, también.
pub async fn ready(State(state): State<AppState>) -> Response {
    let (store, cache) = tokio::join!(state.shop.store.ping(), state.shop.cache.ping());
    if let Err(error) = store {
        tracing::error!(%error, "la base de datos no responde");
        return (StatusCode::SERVICE_UNAVAILABLE, "la base de datos no responde").into_response();
    }
    // Sin Redis el sitio sigue: solo pierde la caché y los avisos entre copias.
    (StatusCode::OK, if cache { "ok" } else { "ok, sin caché" }).into_response()
}

pub async fn not_found(uri: axum::http::Uri, headers: axum::http::HeaderMap) -> Response {
    super::error::for_path(uri.path(), &headers, AppError::NotFound)
}
