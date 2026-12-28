//! API en JSON que usan la bolsa, el pago y la agenda de citas.

use std::{convert::Infallible, time::Duration};

use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::{HeaderMap, StatusCode},
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::{Stream, StreamExt};
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_stream::wrappers::BroadcastStream;

use super::{AppState, error::AppError, session::SignedIn};
use crate::{
    domain::{
        bag::Item,
        requests::{Method, Purchase, Visit},
    },
    services::{
        payments::Notice,
        shop::{Day, Opened, Piece, Quote, TestCard, TestResult},
    },
};

type Asked<T> = Result<Query<T>, QueryRejection>;
type Sent<T> = Result<Json<T>, JsonRejection>;

/// Precio de hoy y existencias de una prenda, sin sus textos.
fn brief(piece: &Piece) -> Value {
    json!({ "slug": piece.product.slug, "price_cents": piece.price_cents, "variants": piece.variants })
}

pub async fn pieces(State(state): State<AppState>) -> Result<Json<Vec<Value>>, AppError> {
    Ok(Json(state.shop.pieces().await?.iter().map(brief).collect()))
}

#[derive(Deserialize)]
pub struct ToQuote {
    items: Vec<Item>,
    #[serde(default)]
    delivery: String,
    #[serde(default)]
    coupon: String,
}

pub async fn quote(State(state): State<AppState>, body: Sent<ToQuote>) -> Result<Json<Quote>, AppError> {
    let Json(asked) = body?;
    Ok(Json(state.shop.quote(asked.items, &asked.delivery, asked.coupon.trim()).await?))
}

pub async fn buy(
    State(state): State<AppState>,
    person: Option<SignedIn>,
    body: Sent<Purchase>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let Json(purchase) = body?;
    if !purchase.website.is_empty() {
        // Un programa llenó el campo escondido: se le responde como si nada.
        return Ok((StatusCode::CREATED, Json(json!({ "code": "", "url": "/" }))));
    }
    let user = person.map(|person| person.user).filter(|user| !user.is_admin());
    let order = state.shop.buy(&purchase.check()?, user.as_ref()).await?;
    let page = if order.can_be_paid() { "pagar" } else { "pedido" };
    Ok((StatusCode::CREATED, Json(json!({ "code": order.code, "url": format!("/{page}/{}", order.code) }))))
}

pub async fn order_state(State(state): State<AppState>, Path(code): Path<String>) -> Result<Json<Value>, AppError> {
    let order = state.shop.refreshed(&code).await?;
    Ok(Json(json!({ "status": order.status, "payment": order.payment, "hold_until": order.hold_until })))
}

#[derive(Deserialize)]
pub struct WithMethod {
    method: Method,
}

pub async fn open_payment(
    State(state): State<AppState>,
    Path(code): Path<String>,
    body: Sent<WithMethod>,
) -> Result<Json<Opened>, AppError> {
    let Json(WithMethod { method }) = body?;
    let order = state.shop.switch_method(&code, method).await?;
    if !order.can_be_paid() {
        return Ok(Json(Opened::Listo));
    }
    Ok(Json(state.shop.open_payment(&code).await?))
}

#[derive(Deserialize)]
pub struct WithCard {
    card: TestCard,
    #[serde(default)]
    confirmed: bool,
}

pub async fn test_payment(
    State(state): State<AppState>,
    Path(code): Path<String>,
    body: Sent<WithCard>,
) -> Result<Json<Value>, AppError> {
    let Json(WithCard { card, confirmed }) = body?;
    let result = state.shop.pay_with_test_card(&code, card, confirmed).await?;
    Ok(Json(json!({ "paid": result == TestResult::Paid })))
}

#[derive(Deserialize)]
pub struct ForService {
    service: String,
}

pub async fn calendar(State(state): State<AppState>, query: Asked<ForService>) -> Result<Json<Vec<Day>>, AppError> {
    Ok(Json(state.shop.calendar(&query?.service).await?))
}

#[derive(Deserialize)]
pub struct ForDay {
    service: String,
    date: Date,
}

pub async fn hours(State(state): State<AppState>, query: Asked<ForDay>) -> Result<Json<Vec<String>>, AppError> {
    let Query(ForDay { service, date }) = query?;
    Ok(Json(state.shop.hours(&service, date).await?))
}

pub async fn visit(
    State(state): State<AppState>,
    person: Option<SignedIn>,
    body: Sent<Visit>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    let Json(visit) = body?;
    if !visit.website.is_empty() {
        return Ok((StatusCode::CREATED, Json(json!({ "code": "", "url": "/" }))));
    }
    let user = person.map(|person| person.user).filter(|user| !user.is_admin());
    let visit = state.shop.visit(&visit.check()?, user.as_ref()).await?;
    Ok((StatusCode::CREATED, Json(json!({ "code": visit.code, "url": format!("/cita/{}", visit.code) }))))
}

/// Avisa a quien está mirando cuando cambian las existencias o las citas.
pub async fn live(State(state): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let changes = BroadcastStream::new(state.shop.live.listen()).map(|message| {
        // Si se perdió algún aviso, el navegador vuelve a preguntar por todo.
        Ok(Event::default().event("cambio").data(message.unwrap_or_else(|_| "todo".into())))
    });
    Sse::new(changes).keep_alive(KeepAlive::new().interval(Duration::from_secs(20)))
}

/// Una pasarela repite el aviso si no recibe un «sí»: por eso lo que no
/// interesa también se responde bien.
async fn attend(
    state: &AppState,
    provider: &str,
    notice: anyhow::Result<Option<Notice>>,
) -> Result<StatusCode, AppError> {
    let notice = notice.map_err(|error| {
        tracing::warn!(provider, error = format!("{error:#}"), "aviso de pago rechazado");
        AppError::Invalid("Aviso no válido.".into())
    })?;
    if let Some(notice) = notice {
        state.shop.heard(provider, &notice).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn stripe_notice(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: String,
) -> Result<StatusCode, AppError> {
    let stripe = state.shop.stripe.as_ref().ok_or(AppError::NotFound)?;
    let signature = headers.get("stripe-signature").and_then(|value| value.to_str().ok()).unwrap_or_default();
    let notice = stripe.read_notice(signature, &body, jiff::Timestamp::now().as_second());
    attend(&state, "stripe", notice).await
}

pub async fn paypal_notice(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: String,
) -> Result<StatusCode, AppError> {
    let paypal = state.shop.paypal.as_ref().ok_or(AppError::NotFound)?;
    let notice = paypal.read_notice(&headers, &body).await;
    attend(&state, "paypal", notice).await
}
