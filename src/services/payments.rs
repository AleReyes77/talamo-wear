//! Las pasarelas: Stripe, `PayPal` y el simulador de desarrollo.
//!
//! La tarjeta se escribe dentro del recuadro de Stripe o en la página de
//! `PayPal`: por este servidor nunca pasan sus datos. Un pago se da por hecho
//! cuando lo dice la pasarela, nunca porque el navegador vuelva al sitio.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Context, bail, ensure};
use axum::http::HeaderMap;
use hmac::{Hmac, Mac};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::{
    config::{PaypalKeys, StripeKeys},
    store::Order,
};

/// Cuánto se guardan las prendas mientras alguien paga en línea.
pub const HOLD_SECONDS: i64 = 30 * 60;
/// Cuánto se espera una transferencia.
pub const TRANSFER_SECONDS: i64 = 48 * 60 * 60;
/// Diferencia de reloj que se tolera en un aviso.
const TOLERANCE: i64 = 5 * 60;

/// Cómo está un cobro según la pasarela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Open,
    /// `charge` es lo que se usa después para devolver el dinero.
    Paid {
        charge: String,
        cents: i64,
    },
    Failed,
    Void,
}

/// Un aviso ya comprobado.
#[derive(Debug, PartialEq, Eq)]
pub struct Notice {
    pub event: String,
    pub reference: String,
    pub news: News,
}

#[derive(Debug, PartialEq, Eq)]
pub enum News {
    State(State),
    /// El total devuelto hasta ahora.
    Refunded(i64),
    /// En `PayPal` la persona aprobó y falta cobrar.
    Approved,
}

fn client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder().timeout(Duration::from_secs(15)).build()?)
}

async fn read<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> anyhow::Result<T> {
    let response = request.send().await.context("la pasarela no respondió")?;
    let status = response.status();
    if !status.is_success() {
        let detail = response.text().await.unwrap_or_default();
        bail!("la pasarela respondió {status}: {}", detail.chars().take(400).collect::<String>());
    }
    response.json().await.context("respuesta de la pasarela sin el formato esperado")
}

#[derive(Clone)]
pub struct Stripe {
    keys: StripeKeys,
    client: reqwest::Client,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Intent {
    pub id: String,
    pub client_secret: Option<String>,
    status: String,
    currency: String,
    amount_received: i64,
    // En los avisos de devolución llega un cargo, que apunta a su intento.
    #[serde(rename = "payment_intent")]
    of_charge: Option<String>,
    amount_refunded: i64,
}

impl Intent {
    pub fn state(&self) -> State {
        match self.status.as_str() {
            "succeeded" if self.currency == "usd" => {
                State::Paid { charge: self.id.clone(), cents: self.amount_received }
            }
            "canceled" => State::Void,
            _ => State::Open,
        }
    }
}

#[derive(Deserialize)]
struct StripeEvent {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    data: StripeData,
}

#[derive(Deserialize)]
struct StripeData {
    object: Intent,
}

impl Stripe {
    pub fn new(keys: StripeKeys) -> anyhow::Result<Self> {
        Ok(Self { keys, client: client()? })
    }

    pub fn publishable_key(&self) -> &str {
        &self.keys.publishable
    }

    fn post(&self, path: &str, key: &str) -> reqwest::RequestBuilder {
        // Con la misma llave, repetir el envío no crea otro cobro ni otra devolución.
        self.client
            .post(format!("{}{path}", self.keys.api_base))
            .bearer_auth(&self.keys.secret)
            .header("Idempotency-Key", key)
    }

    /// Abre un cobro. Stripe decide qué formas de pago enseñar según el país,
    /// el teléfono y lo que esté activo en la cuenta.
    pub async fn open(&self, order: &Order, attempt: i64) -> anyhow::Result<Intent> {
        let form = [
            ("amount", order.total_cents.to_string()),
            ("currency", "usd".to_owned()),
            ("automatic_payment_methods[enabled]", "true".to_owned()),
            ("description", format!("Tálamo Wear, pedido {}", order.code)),
            ("receipt_email", order.email.clone()),
            ("metadata[pedido]", order.code.clone()),
        ];
        read(self.post("/v1/payment_intents", &format!("cobro-{}-{attempt}", order.code)).form(&form)).await
    }

    pub async fn find(&self, reference: &str) -> anyhow::Result<Intent> {
        let url = format!("{}/v1/payment_intents/{reference}", self.keys.api_base);
        read(self.client.get(url).bearer_auth(&self.keys.secret)).await
    }

    /// Anula un cobro abierto. Si la persona alcanzó a pagar, devuelve ese pago.
    pub async fn void(&self, reference: &str) -> anyhow::Result<State> {
        let path = format!("/v1/payment_intents/{reference}/cancel");
        match read::<Intent>(self.post(&path, &format!("anular-{reference}"))).await {
            Ok(intent) => Ok(intent.state()),
            Err(_) => Ok(self.find(reference).await?.state()),
        }
    }

    pub async fn refund(&self, charge: &str, cents: i64, key: &str) -> anyhow::Result<()> {
        let form = [("payment_intent", charge.to_owned()), ("amount", cents.to_string())];
        read::<Value>(self.post("/v1/refunds", key).form(&form)).await.map(|_| ())
    }

    /// Comprueba la firma y traduce el aviso. `Ok(None)`: es de otro tipo.
    pub fn read_notice(&self, signature: &str, body: &str, now: i64) -> anyhow::Result<Option<Notice>> {
        verify(&self.keys.webhook_secret, signature, body, now)?;
        let event: StripeEvent = serde_json::from_str(body).context("aviso sin el formato esperado")?;
        let object = event.data.object;
        let (reference, news) = match event.kind.as_str() {
            "payment_intent.succeeded" | "payment_intent.canceled" => (object.id.clone(), News::State(object.state())),
            "payment_intent.payment_failed" => (object.id.clone(), News::State(State::Failed)),
            "charge.refunded" => (object.of_charge.unwrap_or_default(), News::Refunded(object.amount_refunded)),
            _ => return Ok(None),
        };
        Ok(Some(Notice { event: event.id, reference, news }))
    }
}

/// `Stripe-Signature: t=…,v1=…`. Puede traer varias firmas si se está cambiando la clave.
fn verify(secret: &str, header: &str, body: &str, now: i64) -> anyhow::Result<()> {
    let values = |name: &'static str| {
        header.split(',').filter_map(move |part| part.trim().strip_prefix(name)?.strip_prefix('='))
    };
    let time: i64 = values("t").next().and_then(|time| time.parse().ok()).context("firma sin hora")?;
    ensure!((now - time).abs() <= TOLERANCE, "aviso fuera de hora");
    let signed = format!("{time}.{body}");
    let matches = values("v1").filter_map(|text| hex::decode(text).ok()).any(|signature| {
        Hmac::<Sha256>::new_from_slice(secret.as_bytes())
            .is_ok_and(|mac| mac.chain_update(signed.as_bytes()).verify_slice(&signature).is_ok())
    });
    ensure!(matches, "la firma no coincide");
    Ok(())
}

/// Firma un cuerpo como lo haría Stripe. Lo usan las pruebas.
#[doc(hidden)]
pub fn sign(secret: &str, body: &str, time: i64) -> String {
    let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map(|mac| mac.chain_update(format!("{time}.{body}")));
    let signature = mac.map(|mac| hex::encode(mac.finalize().into_bytes())).unwrap_or_default();
    format!("t={time},v1={signature}")
}

#[derive(Clone)]
pub struct Paypal {
    keys: PaypalKeys,
    client: reqwest::Client,
    /// El permiso dura varias horas: se pide una vez y se guarda.
    pass: Arc<Mutex<Option<(String, Instant)>>>,
}

#[derive(Deserialize)]
struct Pass {
    access_token: String,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct Money {
    currency_code: String,
    value: String,
}

#[derive(Debug, Deserialize)]
struct Link {
    href: String,
    rel: String,
}

#[derive(Debug, Deserialize)]
struct Capture {
    id: String,
    status: String,
    amount: Money,
}

#[derive(Debug, Default, Deserialize)]
struct Captures {
    #[serde(default)]
    captures: Vec<Capture>,
}

#[derive(Debug, Deserialize)]
struct Unit {
    #[serde(default)]
    payments: Captures,
}

#[derive(Debug, Deserialize)]
struct PaypalOrder {
    id: String,
    #[serde(default)]
    links: Vec<Link>,
    #[serde(default)]
    purchase_units: Vec<Unit>,
}

impl PaypalOrder {
    fn state(&self) -> State {
        let captures = self.purchase_units.iter().flat_map(|unit| &unit.payments.captures);
        for capture in captures {
            match capture.status.as_str() {
                "COMPLETED" => {
                    return cents(&capture.amount)
                        .map_or(State::Open, |cents| State::Paid { charge: capture.id.clone(), cents });
                }
                "DECLINED" | "FAILED" => return State::Failed,
                _ => {}
            }
        }
        State::Open
    }
}

/// `78.00` dólares son 7800 centavos. Otra moneda no cuenta como pago.
fn cents(money: &Money) -> Option<i64> {
    let (whole, rest) = money.value.split_once('.').unwrap_or((&money.value, "0"));
    let rest: i64 = format!("{rest:0<2}").get(..2)?.parse().ok()?;
    (money.currency_code == "USD").then_some(whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(rest)?)
}

fn dollars(cents: i64) -> Value {
    json!({ "currency_code": "USD", "value": format!("{}.{:02}", cents / 100, cents % 100) })
}

impl Paypal {
    pub fn new(keys: PaypalKeys) -> anyhow::Result<Self> {
        Ok(Self { keys, client: client()?, pass: Arc::default() })
    }

    async fn pass(&self) -> anyhow::Result<String> {
        let saved = self.pass.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some((pass, until)) = saved
            && until > Instant::now()
        {
            return Ok(pass);
        }
        let request = self
            .client
            .post(format!("{}/v1/oauth2/token", self.keys.api_base))
            .basic_auth(&self.keys.client_id, Some(&self.keys.secret))
            .form(&[("grant_type", "client_credentials")]);
        let fresh: Pass = read(request).await?;
        let until = Instant::now() + Duration::from_secs(fresh.expires_in.saturating_sub(120));
        *self.pass.lock().unwrap_or_else(PoisonError::into_inner) = Some((fresh.access_token.clone(), until));
        Ok(fresh.access_token)
    }

    async fn post<T: DeserializeOwned>(&self, path: &str, key: &str, body: &Value) -> anyhow::Result<T> {
        let url = format!("{}{path}", self.keys.api_base);
        let request = self.client.post(url).bearer_auth(self.pass().await?).header("PayPal-Request-Id", key);
        read(request.header("Prefer", "return=representation").json(body)).await
    }

    /// Abre un cobro. Devuelve su número y la dirección donde se aprueba.
    pub async fn open(&self, order: &Order, attempt: i64, base_url: &str) -> anyhow::Result<(String, String)> {
        let body = json!({
            "intent": "CAPTURE",
            "purchase_units": [{
                "reference_id": order.code,
                "custom_id": order.code,
                "description": format!("Tálamo Wear, pedido {}", order.code),
                "amount": dollars(order.total_cents),
            }],
            "payment_source": { "paypal": { "experience_context": {
                "brand_name": "Tálamo Wear",
                "locale": "es-ES",
                "user_action": "PAY_NOW",
                "shipping_preference": "NO_SHIPPING",
                "return_url": format!("{base_url}/pagos/paypal/{}", order.code),
                "cancel_url": format!("{base_url}/pagar/{}", order.code),
            } } },
        });
        let opened: PaypalOrder =
            self.post("/v2/checkout/orders", &format!("cobro-{}-{attempt}", order.code), &body).await?;
        let link = opened.links.into_iter().find(|link| matches!(link.rel.as_str(), "payer-action" | "approve"));
        Ok((opened.id, link.context("PayPal no dijo dónde aprobar el pago")?.href))
    }

    /// Cobra lo que la persona aprobó. Repetirlo no cobra dos veces.
    pub async fn capture(&self, reference: &str) -> anyhow::Result<State> {
        ensure!(is_reference(reference), "número de orden no válido");
        let path = format!("/v2/checkout/orders/{reference}/capture");
        match self.post::<PaypalOrder>(&path, &format!("captura-{reference}"), &json!({})).await {
            Ok(order) => Ok(order.state()),
            // Ya estaba cobrada, o no se pudo: manda lo que diga la orden.
            Err(error) => {
                let state = self.find(reference).await?;
                if state == State::Open { Err(error) } else { Ok(state) }
            }
        }
    }

    pub async fn find(&self, reference: &str) -> anyhow::Result<State> {
        ensure!(is_reference(reference), "número de orden no válido");
        let url = format!("{}/v2/checkout/orders/{reference}", self.keys.api_base);
        Ok(read::<PaypalOrder>(self.client.get(url).bearer_auth(self.pass().await?)).await?.state())
    }

    pub async fn refund(&self, charge: &str, cents: i64, key: &str) -> anyhow::Result<()> {
        ensure!(is_reference(charge), "cobro no válido");
        let path = format!("/v2/payments/captures/{charge}/refund");
        self.post::<Value>(&path, key, &json!({ "amount": dollars(cents) })).await.map(|_| ())
    }

    /// `PayPal` no firma con una clave compartida: se le pregunta si el aviso es suyo.
    pub async fn read_notice(&self, headers: &HeaderMap, body: &str) -> anyhow::Result<Option<Notice>> {
        let event: Value = serde_json::from_str(body).context("aviso sin el formato esperado")?;
        let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
        let question = json!({
            "auth_algo": header("paypal-auth-algo"),
            "cert_url": header("paypal-cert-url"),
            "transmission_id": header("paypal-transmission-id"),
            "transmission_sig": header("paypal-transmission-sig"),
            "transmission_time": header("paypal-transmission-time"),
            "webhook_id": self.keys.webhook_id,
            "webhook_event": event,
        });
        let url = format!("{}/v1/notifications/verify-webhook-signature", self.keys.api_base);
        let answer: Value = read(self.client.post(url).bearer_auth(self.pass().await?).json(&question)).await?;
        ensure!(answer["verification_status"] == "SUCCESS", "la firma no coincide");
        Ok(paypal_notice(&event))
    }
}

/// Los números de `PayPal` son letras y cifras: nada más puede entrar en la dirección.
fn is_reference(text: &str) -> bool {
    (8..=40).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn paypal_notice(event: &Value) -> Option<Notice> {
    let resource = &event["resource"];
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let (reference, news) = match event["event_type"].as_str()? {
        "CHECKOUT.ORDER.APPROVED" => (text(&resource["id"])?, News::Approved),
        "PAYMENT.CAPTURE.COMPLETED" => {
            let paid = cents(&serde_json::from_value(resource["amount"].clone()).ok()?)?;
            let order = text(&resource["supplementary_data"]["related_ids"]["order_id"])?;
            (order, News::State(State::Paid { charge: text(&resource["id"])?, cents: paid }))
        }
        _ => return None,
    };
    Some(Notice { event: text(&event["id"])?, reference, news })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "clave-de-prueba";

    fn stripe() -> Stripe {
        let keys = StripeKeys {
            secret: String::new(),
            publishable: String::new(),
            webhook_secret: SECRET.into(),
            api_base: String::new(),
        };
        Stripe::new(keys).expect("pasarela")
    }

    fn notice(body: &str) -> Option<Notice> {
        stripe().read_notice(&sign(SECRET, body, 1_000), body, 1_010).expect("firma")
    }

    #[test]
    fn a_signed_payment_is_understood() {
        let body = r#"{"id":"evt_1","type":"payment_intent.succeeded","data":{"object":{"id":"pi_1","status":"succeeded","currency":"usd","amount_received":7800}}}"#;
        let paid = News::State(State::Paid { charge: "pi_1".into(), cents: 78_00 });
        assert_eq!(notice(body), Some(Notice { event: "evt_1".into(), reference: "pi_1".into(), news: paid }));
        let euros = body.replace("usd", "eur");
        assert_eq!(notice(&euros).map(|notice| notice.news), Some(News::State(State::Open)), "otra moneda no paga");
    }

    #[test]
    fn refunds_and_unknown_events() {
        let refund = r#"{"id":"evt_2","type":"charge.refunded","data":{"object":{"id":"ch_1","payment_intent":"pi_1","amount_refunded":500}}}"#;
        assert_eq!(
            notice(refund),
            Some(Notice { event: "evt_2".into(), reference: "pi_1".into(), news: News::Refunded(5_00) })
        );
        assert_eq!(notice(r#"{"id":"evt_3","type":"customer.created","data":{"object":{}}}"#), None);
    }

    #[test]
    fn forged_or_old_notices_are_rejected() {
        let body = r#"{"id":"evt_1","type":"x","data":{"object":{}}}"#;
        assert!(stripe().read_notice(&sign("otra", body, 1_000), body, 1_000).is_err());
        assert!(stripe().read_notice(&sign(SECRET, body, 1_000), body, 2_000).is_err());
        assert!(stripe().read_notice(&sign(SECRET, body, 1_000), r#"{"id":"evt_9"}"#, 1_000).is_err());
        assert!(stripe().read_notice("", body, 1_000).is_err());
    }

    #[test]
    fn paypal_amounts_and_notices() {
        let money = |value: &str, currency: &str| cents(&Money { value: value.into(), currency_code: currency.into() });
        assert_eq!(money("78.00", "USD"), Some(78_00));
        assert_eq!(money("78.5", "USD"), Some(78_50));
        assert_eq!(money("78", "USD"), Some(78_00));
        assert_eq!(money("78.00", "EUR"), None);
        let event = json!({
            "id": "WH-1", "event_type": "PAYMENT.CAPTURE.COMPLETED",
            "resource": { "id": "CAP12345", "amount": { "currency_code": "USD", "value": "12.34" },
                "supplementary_data": { "related_ids": { "order_id": "ORD12345" } } },
        });
        let paid = News::State(State::Paid { charge: "CAP12345".into(), cents: 12_34 });
        assert_eq!(
            paypal_notice(&event),
            Some(Notice { event: "WH-1".into(), reference: "ORD12345".into(), news: paid })
        );
        assert!(is_reference("5O190127TN364715T"));
        assert!(!is_reference("../../v1/algo"));
    }
}
