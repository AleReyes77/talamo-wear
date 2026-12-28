//! Quién está al otro lado: la cookie de sesión y las cuentas.

use std::convert::Infallible;

use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts},
    http::{HeaderMap, HeaderValue, header, request::Parts},
    response::{IntoResponse, Redirect, Response},
};

use super::{AppState, error::AppError};
use crate::{
    services::passwords::{fingerprint, new_token},
    store::User,
};

const MONTH: i64 = 30 * 24 * 60 * 60;

/// Con HTTPS, el prefijo `__Host-` impide que otro subdominio la escriba.
fn cookie_name(https: bool) -> &'static str {
    if https { "__Host-talamo" } else { "talamo" }
}

fn cookie(https: bool, value: &str, seconds: i64) -> HeaderValue {
    let secure = if https { "; Secure" } else { "" };
    let text = format!("{}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}", cookie_name(https));
    HeaderValue::from_str(&text).unwrap_or_else(|_| HeaderValue::from_static(""))
}

/// Abre una sesión y devuelve la cabecera que la guarda en el navegador.
pub async fn open(state: &AppState, user: i64) -> Result<(header::HeaderName, HeaderValue), AppError> {
    let token = new_token();
    state.shop.store.open_session(user, &fingerprint(&token)).await?;
    Ok((header::SET_COOKIE, cookie(state.shop.config.is_https(), &token, MONTH)))
}

pub fn closing_cookie(state: &AppState) -> (header::HeaderName, HeaderValue) {
    (header::SET_COOKIE, cookie(state.shop.config.is_https(), "", 0))
}

/// La huella de la sesión que trae la solicitud.
pub fn token(headers: &HeaderMap, https: bool) -> Option<String> {
    let name = cookie_name(https);
    let cookies = headers.get_all(header::COOKIE).iter().filter_map(|value| value.to_str().ok());
    let value =
        cookies.flat_map(|line| line.split(';')).find_map(|pair| pair.trim().strip_prefix(name)?.strip_prefix('='))?;
    (value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())).then(|| fingerprint(value))
}

/// Una persona con la sesión abierta.
pub struct SignedIn {
    pub user: User,
    pub token: String,
}

async fn read(parts: &Parts, state: &AppState) -> Result<Option<SignedIn>, AppError> {
    let Some(token) = token(&parts.headers, state.shop.config.is_https()) else { return Ok(None) };
    let user = state.shop.store.session_user(&token).await?;
    Ok(user.map(|user| SignedIn { user, token }))
}

impl FromRequestParts<AppState> for SignedIn {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        read(parts, state).await?.ok_or(AppError::SignIn)
    }
}

impl OptionalFromRequestParts<AppState> for SignedIn {
    type Rejection = Infallible;

    /// Si algo falla al leer la sesión, se sigue como visitante.
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Option<Self>, Infallible> {
        let found = read(parts, state).await;
        Ok(found.inspect_err(|error| tracing::error!(%error, "no se pudo leer una sesión")).ok().flatten())
    }
}

/// Alguien del equipo. Los demás van a la página para entrar.
pub struct Admin;

impl FromRequestParts<AppState> for Admin {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Response> {
        match read(parts, state).await {
            Ok(Some(person)) if person.user.is_admin() => Ok(Self),
            Ok(_) => Err(Redirect::to("/cuenta?volver=panel").into_response()),
            Err(error) => Err(super::error::PageError::from(error).into_response()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_well_formed_cookie_counts() {
        let check = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::COOKIE, value.parse().expect("cookie"));
            token(&headers, false)
        };
        let good = "a".repeat(64);
        assert_eq!(check(&format!("otra=1; talamo={good}")), Some(fingerprint(&good)));
        assert_eq!(check("talamo=corta"), None);
        assert_eq!(check(&format!("talamoX={good}")), None);
        assert_eq!(check(&format!("talamo={}", "z".repeat(64))), None);
    }

    #[test]
    fn cookies_are_locked_down() {
        let text = |https| cookie(https, "x", 60).to_str().expect("texto").to_owned();
        assert_eq!(text(true), "__Host-talamo=x; Path=/; HttpOnly; SameSite=Lax; Max-Age=60; Secure");
        assert!(!text(false).contains("Secure"));
    }
}
