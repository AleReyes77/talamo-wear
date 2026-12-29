//! Pruebas de extremo a extremo sobre la aplicación real y una base en memoria.
//! Stripe y `PayPal` son servidores de mentira que corren dentro de la prueba.

use std::{
    net::IpAddr,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{Request, Response, StatusCode, header},
    routing::{get, post},
};
use http_body_util::BodyExt;
use jiff::{ToSpan, civil::Date};
use serde_json::{Value, json};
use talamo_wear::{
    config::{AppEnv, Config, Contact, PaypalKeys, StripeKeys},
    domain::calendar,
    http,
    services::{
        cache::Cache,
        live::Live,
        passwords,
        payments::{Paypal, Stripe, sign},
        shop::Shop,
    },
    store::Store,
};
use tower::ServiceExt;

const BASE: &str = "http://localhost:5600";
const TEAM: &str = "equipo@talamo.test";
const PASSWORD: &str = "clave-solo-para-pruebas";
const SECRET: &str = "whsec_prueba";

/// Carpeta con una interfaz mínima: las pruebas no dependen de `npm run build`.
static ROOT: LazyLock<PathBuf> = LazyLock::new(|| {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sitio");
    std::fs::create_dir_all(root.join("dist")).expect("carpeta de prueba");
    std::fs::create_dir_all(root.join("static")).expect("carpeta de prueba");
    std::fs::write(root.join("dist/manifest.json"), r#"{"app.js":"app-1.js","app.css":"app-1.css"}"#)
        .expect("manifiesto");
    std::fs::write(root.join("dist/app-1.js"), "0").expect("archivo");
    root
});

fn config(stripe: Option<StripeKeys>, paypal: Option<PaypalKeys>) -> Config {
    Config {
        env: AppEnv::Development,
        host: IpAddr::from([127, 0, 0, 1]),
        port: 0,
        base_url: BASE.into(),
        database_url: String::new(),
        redis_url: None,
        admin_email: TEAM.into(),
        admin_password: PASSWORD.into(),
        admin_password_is_temporary: false,
        // Cada solicitud puede fingir otra dirección y no topar con el límite.
        trust_proxy: true,
        stripe,
        paypal,
        test_payments: true,
        bank_details: vec!["Banco de prueba".into()],
        smtp_url: Some("smtp://nadie".into()),
        mail_from: "taller@talamo.test".into(),
        contact: Contact { email: "hola@talamo.test".into(), ..Contact::default() },
        uploads: ROOT.join("subidas"),
        root: ROOT.clone(),
    }
}

struct Site {
    app: Router,
    shop: Shop,
}

async fn site_with(config: Config) -> Site {
    let config = Arc::new(config);
    let store = Store::open("sqlite::memory:").await.expect("base en memoria");
    store.set_admin(TEAM, &passwords::hash(PASSWORD.into()).await.expect("clave")).await.expect("equipo");
    let shop = Shop {
        stripe: config.stripe.clone().map(Stripe::new).transpose().expect("Stripe"),
        paypal: config.paypal.clone().map(Paypal::new).transpose().expect("PayPal"),
        cache: Cache::local(),
        live: Live::local(),
        store,
        config,
    };
    Site { app: http::app(shop.clone()).expect("aplicación"), shop }
}

async fn site() -> Site {
    site_with(config(None, None)).await
}

/// Cada solicitud llega desde otra dirección.
fn address() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("10.{}.{}.{}", number >> 16 & 255, number >> 8 & 255, number & 255)
}

async fn text(response: Response<Body>) -> String {
    let bytes = response.into_body().collect().await.expect("cuerpo").to_bytes();
    String::from_utf8(bytes.to_vec()).expect("texto")
}

async fn body(response: Response<Body>) -> Value {
    serde_json::from_str(&text(response).await).expect("JSON")
}

fn cookie(response: &Response<Body>) -> String {
    let value = response.headers().get(header::SET_COOKIE).expect("cookie").to_str().expect("texto");
    value.split(';').next().unwrap_or_default().to_owned()
}

fn location(response: &Response<Body>) -> &str {
    response.headers().get(header::LOCATION).and_then(|value| value.to_str().ok()).unwrap_or_default()
}

impl Site {
    async fn send(&self, request: Request<Body>) -> Response<Body> {
        self.app.clone().oneshot(request).await.expect("respuesta")
    }

    async fn get(&self, path: &str) -> Response<Body> {
        self.get_as("", path).await
    }

    async fn get_as(&self, cookie: &str, path: &str) -> Response<Body> {
        let request = Request::get(path).header("x-forwarded-for", address()).header(header::COOKIE, cookie);
        self.send(request.body(Body::empty()).expect("solicitud")).await
    }

    async fn post(&self, path: &str, body: &Value) -> Response<Body> {
        self.post_as("", path, body).await
    }

    async fn post_as(&self, cookie: &str, path: &str, body: &Value) -> Response<Body> {
        let request = Request::post(path)
            .header("x-forwarded-for", address())
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json");
        self.send(request.body(Body::from(body.to_string())).expect("solicitud")).await
    }

    async fn form(&self, cookie: &str, path: &str, body: &str) -> Response<Body> {
        let request = Request::post(path)
            .header("x-forwarded-for", address())
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        self.send(request.body(Body::from(body.to_owned())).expect("solicitud")).await
    }

    async fn team(&self) -> String {
        let entered = self.post("/api/cuenta/entrar", &json!({ "email": TEAM, "password": PASSWORD })).await;
        assert_eq!(entered.status(), StatusCode::OK);
        cookie(&entered)
    }

    /// Una talla con existencias de una prenda.
    async fn variant(&self, slug: &str) -> (i64, i64) {
        let pieces = body(self.get("/api/prendas").await).await;
        let piece = pieces.as_array().expect("lista").iter().find(|piece| piece["slug"] == slug).expect("prenda");
        let sizes = piece["variants"].as_array().expect("tallas");
        let size = sizes.iter().max_by_key(|size| size["stock"].as_i64()).expect("talla");
        (size["id"].as_i64().expect("número"), size["stock"].as_i64().expect("existencias"))
    }

    async fn stock(&self, variant: i64) -> i64 {
        let pieces = self.shop.pieces().await.expect("catálogo");
        let mut variants = pieces.iter().flat_map(|piece| &piece.variants);
        variants.find(|known| known.id == variant).expect("talla").stock
    }

    /// Hace un pedido de una camisa y devuelve su código.
    async fn buy(&self, method: &str) -> (String, i64) {
        let (variant, _) = self.variant("clavicula").await;
        let made = self.post("/api/pedidos", &purchase(variant, 1, method, 78_00)).await;
        let status = made.status();
        let made = body(made).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        (made["code"].as_str().expect("código").to_owned(), variant)
    }

    async fn state(&self, code: &str) -> (String, String) {
        let order = self.shop.store.order(code).await.expect("pedido");
        (order.status, order.payment)
    }

    async fn pay_test(&self, code: &str, card: &str, confirmed: bool) -> Response<Body> {
        let path = format!("/api/pedidos/{code}/prueba");
        self.post(&path, &json!({ "card": card, "confirmed": confirmed })).await
    }
}

fn purchase(variant: i64, quantity: i64, method: &str, seen: i64) -> Value {
    json!({
        "items": [{ "variant": variant, "quantity": quantity }],
        "name": "Ana Ríos", "email": "ana@correo.com", "phone": "8888 0000",
        "delivery": "taller", "method": method, "accept": true, "seen_cents": seen,
    })
}

fn next(weekday: i8) -> Date {
    let today = calendar::now().date();
    today.series(1.day()).skip(1).find(|date| calendar::weekday(*date) == weekday).expect("un día")
}

fn state(status: &str, payment: &str) -> (String, String) {
    (status.into(), payment.into())
}

// ——— Páginas ———

#[tokio::test]
async fn public_pages_open_and_say_what_they_sell() {
    let site = site().await;
    for (path, expected) in [
        ("/", "Clavícula"),
        ("/coleccion", "Camisa de lino crudo"),
        ("/prendas/tobillo", "Medianoche"),
        ("/privacidad", "tarjeta"),
        ("/pagar", "Recoger en el taller"),
        ("/cuenta", "Crear cuenta"),
        ("/sitemap.xml", "/prendas/clavicula"),
        ("/robots.txt", "Disallow: /pedido/"),
    ] {
        let response = site.get(path).await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert!(text(response).await.contains(expected), "{path} no dice «{expected}»");
    }
    assert_eq!(site.get("/prendas/nada").await.status(), StatusCode::NOT_FOUND);
    assert_eq!(site.get("/pedido/ABCDEFGHJ").await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn every_page_is_protected_by_headers() {
    let site = site().await;
    let response = site.get("/").await;
    let policy = response.headers()["content-security-policy"].to_str().expect("texto").to_owned();
    assert!(policy.contains("script-src 'self';"), "{policy}");
    assert!(!policy.contains("stripe"), "Stripe solo entra en la página de pago");
    assert_eq!(response.headers()["x-frame-options"], "DENY");
    assert_eq!(response.headers()["cross-origin-resource-policy"], "same-origin");
    let request = Request::post("/api/pedidos")
        .header("sec-fetch-site", "cross-site")
        .header("x-forwarded-for", address())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .expect("solicitud");
    assert_eq!(site.send(request).await.status(), StatusCode::FORBIDDEN);
}

// ——— Bolsa y pedidos ———

#[tokio::test]
async fn a_quote_adds_embroidery_coupon_and_shipping() {
    let site = site().await;
    let (variant, _) = site.variant("clavicula").await;
    let asked = json!({
        "items": [{ "variant": variant, "quantity": 2, "initials": "a.r" }],
        "delivery": "pais", "coupon": "primerhilo",
    });
    let quote = body(site.post("/api/cotizar", &asked).await).await;
    assert_eq!(quote["lines"][0]["initials"], "AR");
    assert_eq!(quote["subtotal_cents"], 168_00);
    assert_eq!(quote["discount_cents"], 16_80);
    assert_eq!(quote["shipping_cents"], 7_00);
    assert_eq!(quote["total_cents"], 158_20);
    let wrong = json!({ "items": [{ "variant": variant, "quantity": 1 }], "coupon": "NADA" });
    let quote = body(site.post("/api/cotizar", &wrong).await).await;
    assert_eq!(quote["total_cents"], 78_00, "sin cupón válido la bolsa se sigue viendo");
    assert!(quote["coupon_problem"].as_str().expect("motivo").contains("no existe"));
}

#[tokio::test]
async fn paying_on_pickup_confirms_at_once_and_takes_stock() {
    let site = site().await;
    let (_, before) = site.variant("clavicula").await;
    let (code, variant) = site.buy("entrega").await;
    assert_eq!(site.state(&code).await, state("confirmado", "al_recibir"));
    assert_eq!(site.stock(variant).await, before - 1);
    let page = text(site.get(&format!("/pedido/{code}")).await).await;
    assert!(page.contains("Clavícula") && page.contains(&code));
    let letters = site.shop.store.due_letters().await.expect("correos");
    assert!(letters[0].subject.contains("está confirmado") && letters[0].body.contains("1 × Clavícula"));

    let cancelled = site.form("", &format!("/pedido/{code}/cancelar"), "").await;
    assert_eq!(cancelled.status(), StatusCode::SEE_OTHER);
    assert_eq!(site.state(&code).await.0, "cancelado");
    assert_eq!(site.stock(variant).await, before, "las prendas vuelven a su sitio");
}

#[tokio::test]
async fn the_last_piece_is_sold_once() {
    let site = site().await;
    let (variant, stock) = site.variant("clavicula").await;
    let first = purchase(variant, stock.min(6), "entrega", stock.min(6) * 78_00);
    let mut left = stock;
    while left > 0 {
        let quantity = left.min(6);
        let order = purchase(variant, quantity, "entrega", quantity * 78_00);
        assert_eq!(site.post("/api/pedidos", &order).await.status(), StatusCode::CREATED);
        left -= quantity;
    }
    let refused = site.post("/api/pedidos", &first).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let message = body(refused).await["error"]["message"].as_str().expect("mensaje").to_owned();
    assert!(message.contains("Ya no queda Clavícula"), "{message}");
    assert_eq!(site.stock(variant).await, 0);
}

#[tokio::test]
async fn an_order_is_checked_before_it_is_made() {
    let site = site().await;
    let (variant, stock) = site.variant("clavicula").await;
    let old_price = site.post("/api/pedidos", &purchase(variant, 1, "entrega", 50_00)).await;
    assert_eq!(old_price.status(), StatusCode::CONFLICT, "el total que se vio ya no es ese");

    let mut far = purchase(variant, 1, "transferencia", 85_00);
    far["delivery"] = json!("pais");
    let missing = body(site.post("/api/pedidos", &far).await).await;
    assert_eq!(missing["error"]["fields"][0]["field"], "address");
    far["address"] = json!("Del parque, dos cuadras al sur");
    far["city"] = json!("Estelí");
    far["method"] = json!("entrega");
    let refused = body(site.post("/api/pedidos", &far).await).await;
    assert!(refused["error"]["message"].as_str().expect("mensaje").contains("pagar antes"));
    far["method"] = json!("tarjeta");
    assert_eq!(site.post("/api/pedidos", &far).await.status(), StatusCode::UNPROCESSABLE_ENTITY, "sin Stripe");

    let mut robot = purchase(variant, 1, "entrega", 78_00);
    robot["website"] = json!("http://spam.test");
    assert_eq!(body(site.post("/api/pedidos", &robot).await).await["code"], "");
    assert_eq!(site.stock(variant).await, stock, "nada de esto apartó prendas");
}

// ——— Pago simulado ———

#[tokio::test]
async fn the_test_cards_behave_like_real_ones() {
    let site = site().await;
    let (code, _) = site.buy("prueba").await;
    assert_eq!(site.state(&code).await, state("pendiente", "pendiente"));
    assert_eq!(site.get(&format!("/pagar/{code}")).await.status(), StatusCode::OK);
    let opened = body(site.post(&format!("/api/pedidos/{code}/cobro"), &json!({ "method": "prueba" })).await).await;
    assert_eq!(opened["con"], "prueba");

    let declined = site.pay_test(&code, "rechazada", false).await;
    assert_eq!(declined.status(), StatusCode::PAYMENT_REQUIRED);
    assert_eq!(site.state(&code).await.0, "pendiente", "se puede volver a intentar");
    assert_eq!(body(site.pay_test(&code, "banco", false).await).await["paid"], false);
    assert_eq!(body(site.pay_test(&code, "banco", true).await).await["paid"], true);
    assert_eq!(site.state(&code).await, state("confirmado", "pagado"));
    assert_eq!(site.pay_test(&code, "aprobada", false).await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(location(&site.get(&format!("/pagar/{code}")).await), format!("/pedido/{code}"));
}

#[tokio::test]
async fn test_cards_do_not_exist_when_turned_off() {
    let site = site_with(Config { test_payments: false, ..config(None, None) }).await;
    let (variant, _) = site.variant("clavicula").await;
    let refused = site.post("/api/pedidos", &purchase(variant, 1, "prueba", 78_00)).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn unpaid_orders_are_released() {
    let site = site().await;
    let (code, variant) = site.buy("prueba").await;
    let left = site.stock(variant).await;
    site.shop.release_expired().await.expect("revisión");
    assert_eq!(site.state(&code).await.0, "pendiente", "todavía tiene tiempo");
    site.shop.store.expire_now(&code).await.expect("vencer");
    site.shop.release_expired().await.expect("revisión");
    assert_eq!(site.state(&code).await.0, "cancelado");
    assert_eq!(site.stock(variant).await, left + 1);
}

// ——— Stripe y PayPal de mentira ———

#[derive(Default)]
struct Bank {
    /// Lo que respondería Stripe al preguntar por el cobro.
    intent: Mutex<&'static str>,
    captured: Mutex<bool>,
    refunds: Mutex<Vec<String>>,
}

type Shared = State<Arc<Bank>>;

fn intent(bank: &Bank) -> Json<Value> {
    let status = match *bank.intent.lock().expect("banco") {
        "" => "requires_payment_method",
        status => status,
    };
    Json(
        json!({ "id": "pi_1", "client_secret": "pi_1_secret", "status": status, "currency": "usd", "amount_received": 7800 }),
    )
}

fn paypal_order(bank: &Bank) -> Json<Value> {
    let captures = if *bank.captured.lock().expect("banco") {
        json!([{ "id": "CAPTURE1", "status": "COMPLETED", "amount": { "currency_code": "USD", "value": "78.00" } }])
    } else {
        json!([])
    };
    Json(json!({
        "id": "PAYPALORDER1", "status": "CREATED",
        "links": [{ "rel": "payer-action", "href": "https://paypal.test/aprobar" }],
        "purchase_units": [{ "payments": { "captures": captures } }],
    }))
}

/// Levanta un banco de mentira en un puerto libre.
async fn bank() -> (Arc<Bank>, String) {
    let bank = Arc::new(Bank::default());
    let app = Router::new()
        .route("/v1/payment_intents", post(async |State(bank): Shared| intent(&bank)))
        .route("/v1/payment_intents/{id}", get(async |State(bank): Shared| intent(&bank)))
        .route(
            "/v1/payment_intents/{id}/cancel",
            post(async |State(bank): Shared| {
                if *bank.intent.lock().expect("banco") == "succeeded" {
                    return Err(StatusCode::BAD_REQUEST);
                }
                *bank.intent.lock().expect("banco") = "canceled";
                Ok(intent(&bank))
            }),
        )
        .route(
            "/v1/refunds",
            post(async |State(bank): Shared, body: String| {
                bank.refunds.lock().expect("banco").push(body);
                Json(json!({ "id": "re_1" }))
            }),
        )
        .route("/v1/oauth2/token", post(async || Json(json!({ "access_token": "permiso", "expires_in": 3600 }))))
        .route(
            "/v1/notifications/verify-webhook-signature",
            post(async |Json(body): Json<Value>| {
                let good = body["transmission_sig"] == "buena" && body["webhook_id"] == "WH-PRUEBA";
                Json(json!({ "verification_status": if good { "SUCCESS" } else { "FAILURE" } }))
            }),
        )
        .route("/v2/checkout/orders", post(async |State(bank): Shared| paypal_order(&bank)))
        .route("/v2/checkout/orders/{id}", get(async |State(bank): Shared| paypal_order(&bank)))
        .route(
            "/v2/checkout/orders/{id}/capture",
            post(async |State(bank): Shared| {
                *bank.captured.lock().expect("banco") = true;
                paypal_order(&bank)
            }),
        )
        .route(
            "/v2/payments/captures/{id}/refund",
            post(async |State(bank): Shared, Path(id): Path<String>, Json(body): Json<Value>| {
                let line = format!("{id} {}", body["amount"]["value"].as_str().unwrap_or_default());
                bank.refunds.lock().expect("banco").push(line);
                Json(json!({ "id": "RE1" }))
            }),
        )
        .with_state(Arc::clone(&bank));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("puerto");
    let base = format!("http://{}", listener.local_addr().expect("dirección"));
    tokio::spawn(async move { axum::serve(listener, app).await });
    (bank, base)
}

async fn site_with_bank() -> (Site, Arc<Bank>) {
    let (bank, base) = bank().await;
    let stripe = StripeKeys {
        secret: "sk_test".into(),
        publishable: "pk_test".into(),
        webhook_secret: SECRET.into(),
        api_base: base.clone(),
    };
    let paypal = PaypalKeys {
        client_id: "tienda".into(),
        secret: "secreto".into(),
        webhook_id: "WH-PRUEBA".into(),
        api_base: base,
    };
    (site_with(config(Some(stripe), Some(paypal))).await, bank)
}

impl Site {
    async fn stripe_says(&self, event: &str, kind: &str, object: &Value) -> StatusCode {
        let body = json!({ "id": event, "type": kind, "data": { "object": object } }).to_string();
        let signature = sign(SECRET, &body, jiff::Timestamp::now().as_second());
        let request = Request::post("/api/pagos/stripe").header("stripe-signature", signature);
        self.send(request.body(Body::from(body)).expect("solicitud")).await.status()
    }
}

fn succeeded(cents: i64) -> Value {
    json!({ "id": "pi_1", "status": "succeeded", "currency": "usd", "amount_received": cents })
}

#[tokio::test]
async fn a_card_payment_is_confirmed_by_the_signed_notice() {
    let (site, bank) = site_with_bank().await;
    let (code, _) = site.buy("tarjeta").await;
    let page = site.get(&format!("/pagar/{code}")).await;
    let policy = page.headers()["content-security-policy"].to_str().expect("texto").to_owned();
    assert!(policy.contains("script-src 'self' https://js.stripe.com") && policy.contains("frame-src"));
    let pay = json!({ "method": "tarjeta" });
    let opened = body(site.post(&format!("/api/pedidos/{code}/cobro"), &pay).await).await;
    assert_eq!((&opened["con"], &opened["secret"]), (&json!("stripe"), &json!("pi_1_secret")));

    let forged = Request::post("/api/pagos/stripe").header("stripe-signature", "t=1,v1=00");
    let forged = site.send(forged.body(Body::from("{}")).expect("solicitud")).await;
    assert_eq!(forged.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.stripe_says("evt_0", "payment_intent.succeeded", &succeeded(1_00)).await, StatusCode::NO_CONTENT);
    assert_eq!(site.state(&code).await.0, "pendiente", "pagó menos de lo pedido");

    for _ in 0..2 {
        let status = site.stripe_says("evt_1", "payment_intent.succeeded", &succeeded(78_00)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    assert_eq!(site.state(&code).await, state("confirmado", "pagado"));
    assert_eq!(site.shop.store.due_letters().await.expect("correos").len(), 1, "un solo correo");

    // Una devolución parcial desde el panel y el resto al cancelar.
    let team = site.team().await;
    site.form(&team, &format!("/admin/pedidos/{code}/devolver"), "amount=20").await;
    assert_eq!(site.state(&code).await.1, "devuelto_parte");
    site.form(&team, &format!("/admin/pedidos/{code}/estado"), "status=cancelado").await;
    assert_eq!(site.state(&code).await, state("cancelado", "devuelto"));
    let refunds = bank.refunds.lock().expect("banco").clone();
    assert_eq!(refunds, ["payment_intent=pi_1&amount=2000", "payment_intent=pi_1&amount=5800"]);
}

#[tokio::test]
async fn a_late_payment_is_given_back() {
    let (site, bank) = site_with_bank().await;
    let (code, _) = site.buy("tarjeta").await;
    site.post(&format!("/api/pedidos/{code}/cobro"), &json!({ "method": "tarjeta" })).await;
    site.form("", &format!("/pedido/{code}/cancelar"), "").await;
    assert_eq!(site.state(&code).await.0, "cancelado");
    site.stripe_says("evt_1", "payment_intent.succeeded", &succeeded(78_00)).await;
    assert_eq!(site.state(&code).await, state("cancelado", "devuelto"));
    assert_eq!(bank.refunds.lock().expect("banco").len(), 1);
}

#[tokio::test]
async fn a_payment_counts_even_if_the_notice_never_arrives() {
    let (site, bank) = site_with_bank().await;
    let (code, _) = site.buy("tarjeta").await;
    site.post(&format!("/api/pedidos/{code}/cobro"), &json!({ "method": "tarjeta" })).await;
    *bank.intent.lock().expect("banco") = "succeeded";
    // Aunque el plazo venza, primero se pregunta si alguien pagó.
    site.shop.store.expire_now(&code).await.expect("vencer");
    site.shop.release_expired().await.expect("revisión");
    assert_eq!(site.state(&code).await, state("confirmado", "pagado"));
}

#[tokio::test]
async fn paypal_charges_only_what_was_approved() {
    let (site, bank) = site_with_bank().await;
    let (code, _) = site.buy("tarjeta").await;
    site.post(&format!("/api/pedidos/{code}/cobro"), &json!({ "method": "tarjeta" })).await;
    let opened = body(site.post(&format!("/api/pedidos/{code}/cobro"), &json!({ "method": "paypal" })).await).await;
    assert_eq!(opened["url"], "https://paypal.test/aprobar");
    assert_eq!(*bank.intent.lock().expect("banco"), "canceled", "el cobro con tarjeta se anula");

    let (other, _) = site.buy("prueba").await;
    let stolen = site.get(&format!("/pagos/paypal/{other}?token=PAYPALORDER1")).await;
    assert_eq!(stolen.status(), StatusCode::NOT_FOUND, "cada orden paga solo su pedido");
    assert!(!*bank.captured.lock().expect("banco"));

    let returned = site.get(&format!("/pagos/paypal/{code}?token=PAYPALORDER1")).await;
    assert_eq!(location(&returned), format!("/pedido/{code}?pago=recibido"));
    assert_eq!(site.state(&code).await, state("confirmado", "pagado"));
    site.form("", &format!("/pedido/{code}/cancelar"), "").await;
    assert_eq!(site.state(&code).await, state("cancelado", "devuelto"));
    assert_eq!(*bank.refunds.lock().expect("banco"), ["CAPTURE1 78.00"]);
}

#[tokio::test]
async fn paypal_notices_are_verified() {
    let (site, _) = site_with_bank().await;
    let (code, _) = site.buy("paypal").await;
    site.post(&format!("/api/pedidos/{code}/cobro"), &json!({ "method": "paypal" })).await;
    let event = json!({ "id": "WH-1", "event_type": "CHECKOUT.ORDER.APPROVED", "resource": { "id": "PAYPALORDER1" } });
    let send = async |signature: &str| {
        let request = Request::post("/api/pagos/paypal").header("paypal-transmission-sig", signature);
        site.send(request.body(Body::from(event.to_string())).expect("solicitud")).await.status()
    };
    assert_eq!(send("mala").await, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(site.state(&code).await.0, "pendiente");
    // Aprobó y cerró la ventana antes de volver: el aviso termina el cobro.
    assert_eq!(send("buena").await, StatusCode::NO_CONTENT);
    assert_eq!(site.state(&code).await, state("confirmado", "pagado"));
}

#[tokio::test]
async fn a_transfer_waits_for_the_team() {
    let site = site().await;
    let (code, _) = site.buy("transferencia").await;
    assert_eq!(site.state(&code).await, state("pendiente", "por_verificar"));
    assert!(text(site.get(&format!("/pedido/{code}")).await).await.contains("Banco de prueba"));
    let team = site.team().await;
    let move_to = async |status: &str| {
        let sent = site.form(&team, &format!("/admin/pedidos/{code}/estado"), &format!("status={status}")).await;
        sent.status()
    };
    assert_eq!(move_to("entregado").await, StatusCode::NOT_FOUND, "sin pagar no se entrega");
    assert_eq!(move_to("transferencia").await, StatusCode::SEE_OTHER);
    assert_eq!(site.state(&code).await, state("confirmado", "pagado"));
    assert_eq!(move_to("cancelado").await, StatusCode::SEE_OTHER);
    assert_eq!(site.state(&code).await.1, "por_devolver", "lo pagado por fuera se devuelve a mano");
    assert_eq!(move_to("devuelto").await, StatusCode::SEE_OTHER);
    assert_eq!(site.state(&code).await.1, "devuelto");
}

// ——— Citas ———

fn visit(date: Date, time: &str) -> Value {
    json!({
        "service": "prueba", "date": date, "time": time, "name": "Ana Ríos",
        "email": "ana@correo.com", "phone": "8888 0000", "accept": true,
    })
}

#[tokio::test]
async fn visits_fill_the_two_rooms() {
    let site = site().await;
    let friday = next(5);
    for _ in 0..2 {
        assert_eq!(site.post("/api/citas", &visit(friday, "10:00")).await.status(), StatusCode::CREATED);
    }
    assert_eq!(site.post("/api/citas", &visit(friday, "10:30")).await.status(), StatusCode::CONFLICT);
    let hours = body(site.get(&format!("/api/horas?service=prueba&date={friday}")).await).await;
    let hours: Vec<_> = hours.as_array().expect("horas").iter().filter_map(Value::as_str).collect();
    assert!(!hours.contains(&"10:00") && !hours.contains(&"09:30") && hours.contains(&"11:00"), "{hours:?}");
    assert_eq!(site.post("/api/citas", &visit(next(7), "10:00")).await.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let days = body(site.get("/api/calendario?service=prueba").await).await;
    let sunday = days.as_array().expect("días").iter().find(|day| day["date"] == json!(next(7))).expect("domingo");
    assert_eq!(sunday["state"], "cerrado");
}

#[tokio::test]
async fn a_visit_has_its_page_and_its_calendar_file() {
    let site = site().await;
    let made = body(site.post("/api/citas", &visit(next(5), "11:00")).await).await;
    let code = made["code"].as_str().expect("código");
    assert!(text(site.get(&format!("/cita/{code}")).await).await.contains("Prueba a solas"));
    let file = text(site.get(&format!("/cita/{code}/calendario.ics")).await).await;
    assert!(file.contains("BEGIN:VEVENT") && file.contains("T170000Z"), "las once en Granada son las 17:00 UTC");
    site.form("", &format!("/cita/{code}/cancelar"), "").await;
    assert_eq!(site.shop.store.appointment(code).await.expect("cita").status, "cancelada");
}

// ——— Cuentas y panel ———

#[tokio::test]
async fn an_account_keeps_its_orders_until_it_is_erased() {
    let site = site().await;
    let new = json!({
        "name": "Ana Ríos", "email": "ana@correo.com", "phone": "", "password": "una-clave-larga", "accept": true,
    });
    let created = site.post("/api/cuenta/registro", &new).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let session = cookie(&created);
    assert_eq!(site.post("/api/cuenta/registro", &new).await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let (variant, _) = site.variant("palma").await;
    let price = body(site.post("/api/cotizar", &json!({ "items": [{ "variant": variant, "quantity": 1 }] })).await)
        .await["total_cents"]
        .as_i64()
        .expect("total");
    let made = body(site.post_as(&session, "/api/pedidos", &purchase(variant, 1, "entrega", price)).await).await;
    let code = made["code"].as_str().expect("código");
    assert!(text(site.get_as(&session, "/cuenta").await).await.contains(code));
    assert_eq!(location(&site.get_as(&session, "/admin").await), "/cuenta?volver=panel");

    let team = site.team().await;
    let path = format!("/admin/pedidos/{code}/estado");
    site.form(&team, &path, "status=enviado").await;
    site.form(&team, &path, "status=entregado").await;
    assert_eq!(site.state(code).await, state("entregado", "pagado"));
    let review = site.form("", &format!("/pedido/{code}/opinion"), "rating=5&body=Abriga+y+no+pesa+nada.").await;
    assert_eq!(review.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        site.form("", &format!("/pedido/{code}/opinion"), "rating=5&body=Otra+vez+lo+mismo.").await.status(),
        StatusCode::CONFLICT
    );

    let erased = site.post_as(&session, "/api/cuenta/borrar", &json!({ "password": "una-clave-larga" })).await;
    assert_eq!(erased.status(), StatusCode::OK);
    assert_eq!(site.shop.store.order(code).await.expect("pedido").name, "Cuenta borrada");
}

#[tokio::test]
async fn the_panel_opens_every_page_only_for_the_team() {
    let site = site().await;
    let (code, _) = site.buy("prueba").await;
    site.pay_test(&code, "aprobada", false).await;
    site.post("/api/citas", &visit(next(5), "11:00")).await;
    let team = site.team().await;
    let mut pages = vec![
        "/admin".to_owned(),
        "/admin/pedidos".into(),
        "/admin/pedidos?estado=confirmado".into(),
        format!("/admin/pedidos/{code}"),
        "/admin/buscar?q=ana".into(),
        "/admin/galeria".into(),
    ];
    for table in ["products", "variants", "seasons", "coupons", "deliveries", "services", "closures", "reviews"] {
        pages.push(format!("/admin/tablas/{table}"));
        if table != "closures" {
            pages.push(format!("/admin/tablas/{table}/1"));
        }
        if table != "reviews" {
            pages.push(format!("/admin/tablas/{table}/nueva"));
        }
    }
    for page in &pages {
        assert_eq!(site.get(page).await.status(), StatusCode::SEE_OTHER, "{page} sin sesión");
        assert_eq!(site.get_as(&team, page).await.status(), StatusCode::OK, "{page}");
    }
    assert!(text(site.get_as(&team, "/admin/tablas/variants").await).await.contains("Clavícula"));
}

#[tokio::test]
async fn a_price_changed_in_the_panel_shows_at_once() {
    let site = site().await;
    let team = site.team().await;
    let id = site.shop.pieces().await.expect("catálogo").into_iter().find(|piece| piece.product.slug == "clavicula");
    let id = id.expect("prenda").product.id;
    let path = format!("/admin/tablas/products/{id}");
    let row = "name=Clav%C3%ADcula&slug=clavicula&kind=Camisa&category=camisas&tagline=Una&description=Otra&fabric=lino\
        &composition=Lino&care=Agua&price_cents=81.50&image=clavicula&shape=alto&alt=Camisa&embroidery=1&position=2&visible=1";
    assert_eq!(site.form(&team, &path, row).await.status(), StatusCode::SEE_OTHER);
    let pieces = site.shop.pieces().await.expect("catálogo");
    assert_eq!(pieces.iter().find(|piece| piece.product.slug == "clavicula").expect("prenda").price_cents, 81_50);
    let wrong = site.form(&team, &path, &row.replace("81.50", "gratis")).await;
    assert_eq!(wrong.status(), StatusCode::OK, "se queda en el formulario con el error");
}
