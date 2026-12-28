//! Registro, entrada y datos de la cuenta.

use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::{HeaderName, HeaderValue, StatusCode},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    AppState,
    error::AppError,
    session::{self, SignedIn},
};
use crate::{
    domain::{Checks, is_email, is_phone, tidy},
    services::passwords,
    store::StoreError,
};

const MIN_PASSWORD: usize = 10;
const MAX_PASSWORD: usize = 200;
const PASSWORD_HELP: &str = "Usa al menos 10 letras o números.";

type Sent<T> = Result<Json<T>, JsonRejection>;
type Cookie = [(HeaderName, HeaderValue); 1];

fn is_password(value: &str) -> bool {
    (MIN_PASSWORD..=MAX_PASSWORD).contains(&value.len())
}

#[derive(Deserialize)]
pub struct NewAccount {
    name: String,
    email: String,
    #[serde(default)]
    phone: String,
    password: String,
    #[serde(default)]
    accept: bool,
}

pub async fn register(
    State(state): State<AppState>,
    body: Sent<NewAccount>,
) -> Result<(StatusCode, Cookie, Json<Value>), AppError> {
    let Json(new) = body?;
    let (name, email, phone) = (tidy(&new.name), new.email.trim(), tidy(&new.phone));
    let mut checks = Checks::default();
    checks.require((2..=80).contains(&name.chars().count()), "name", "Escribe tu nombre.");
    checks.require(is_email(email), "email", "Escribe un correo válido, como ana@correo.com.");
    checks.require(phone.is_empty() || is_phone(&phone), "phone", "Escribe un teléfono con al menos 8 números.");
    checks.require(is_password(&new.password), "password", PASSWORD_HELP);
    checks.require(new.accept, "accept", "Acepta el uso de tus datos para crear la cuenta.");
    checks.finish()?;
    let hash = passwords::hash(new.password).await?;
    let id = match state.shop.store.add_user(email, &name, &phone, &hash).await {
        Err(StoreError::Duplicate) => {
            let mut taken = Checks::default();
            taken.require(false, "email", "Ya hay una cuenta con ese correo. Entra con tu clave.");
            taken.finish()?;
            return Err(AppError::Conflict);
        }
        other => other?,
    };
    Ok((StatusCode::CREATED, [session::open(&state, id).await?], Json(json!({ "url": "/cuenta" }))))
}

#[derive(Deserialize)]
pub struct Credentials {
    email: String,
    password: String,
}

pub async fn sign_in(
    State(state): State<AppState>,
    body: Sent<Credentials>,
) -> Result<(Cookie, Json<Value>), AppError> {
    let Json(given) = body?;
    let email = given.email.trim();
    state.logins.check(email)?;
    if given.password.len() > MAX_PASSWORD {
        return Err(AppError::WrongPassword);
    }
    let user = state.shop.store.user_by_email(email).await?;
    let matches = passwords::verify(given.password, user.as_ref().map(|user| user.password_hash.clone())).await;
    let user = user.filter(|_| matches).ok_or(AppError::WrongPassword)?;
    let url = if user.is_admin() { "/admin" } else { "/cuenta" };
    Ok(([session::open(&state, user.id).await?], Json(json!({ "url": url }))))
}

pub async fn sign_out(
    State(state): State<AppState>,
    person: Option<SignedIn>,
) -> Result<(Cookie, Json<Value>), AppError> {
    if let Some(person) = person {
        state.shop.store.close_session(&person.token).await?;
    }
    Ok(([session::closing_cookie(&state)], Json(json!({ "url": "/" }))))
}

/// Datos para rellenar los formularios de quien ya tiene cuenta.
pub async fn me(person: Option<SignedIn>) -> Json<Value> {
    Json(match person {
        Some(SignedIn { user, .. }) if !user.is_admin() => {
            json!({ "name": user.name, "email": user.email, "phone": user.phone })
        }
        _ => Value::Null,
    })
}

#[derive(Deserialize)]
pub struct Details {
    name: String,
    phone: String,
}

pub async fn update(
    State(state): State<AppState>,
    person: SignedIn,
    body: Sent<Details>,
) -> Result<Json<Value>, AppError> {
    let Json(new) = body?;
    let (name, phone) = (tidy(&new.name), tidy(&new.phone));
    let mut checks = Checks::default();
    checks.require((2..=80).contains(&name.chars().count()), "name", "Escribe tu nombre.");
    checks.require(phone.is_empty() || is_phone(&phone), "phone", "Escribe un teléfono con al menos 8 números.");
    checks.finish()?;
    state.shop.store.update_user(person.user.id, &name, &phone).await?;
    Ok(Json(json!({ "message": "Datos guardados." })))
}

#[derive(Deserialize)]
pub struct NewPassword {
    current: String,
    next: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    person: SignedIn,
    body: Sent<NewPassword>,
) -> Result<Json<Value>, AppError> {
    let Json(given) = body?;
    let mut checks = Checks::default();
    checks.require(is_password(&given.next), "next", PASSWORD_HELP);
    checks.finish()?;
    confirm(&state, &person, given.current, "current").await?;
    let hash = passwords::hash(given.next).await?;
    state.shop.store.set_password(person.user.id, &hash, &person.token).await?;
    Ok(Json(json!({ "message": "Clave cambiada. Cerramos tus otras sesiones." })))
}

#[derive(Deserialize)]
pub struct Farewell {
    password: String,
}

pub async fn erase(
    State(state): State<AppState>,
    person: SignedIn,
    body: Sent<Farewell>,
) -> Result<(Cookie, Json<Value>), AppError> {
    let Json(given) = body?;
    if person.user.is_admin() {
        return Err(AppError::Conflict);
    }
    confirm(&state, &person, given.password, "password").await?;
    state.shop.store.erase_user(person.user.id).await?;
    Ok(([session::closing_cookie(&state)], Json(json!({ "url": "/" }))))
}

/// Pide la clave otra vez antes de un cambio delicado.
async fn confirm(state: &AppState, person: &SignedIn, password: String, field: &'static str) -> Result<(), AppError> {
    state.logins.check(&person.user.email)?;
    let right =
        password.len() <= MAX_PASSWORD && passwords::verify(password, Some(person.user.password_hash.clone())).await;
    let mut checks = Checks::default();
    checks.require(right, field, "Esa no es tu clave actual.");
    Ok(checks.finish()?)
}
