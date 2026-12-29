//! Cabeceras de seguridad para todas las respuestas.

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, header},
    middleware::Next,
    response::Response,
};

use super::{
    AppState,
    error::{AppError, for_path},
};

/// Todo sale de este mismo sitio, salvo los cuadros del mapa.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; \
    img-src 'self' data: blob: https://tile.openstreetmap.org; media-src 'self'; font-src 'self'; \
    connect-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// La página donde se paga con tarjeta. Stripe pide estos permisos y ninguna
/// otra página los tiene: <https://docs.stripe.com/security/guide>
const PAYMENT_POLICY: &str = "default-src 'self'; script-src 'self' https://js.stripe.com https://*.js.stripe.com; \
    style-src 'self'; img-src 'self' data: blob: https://*.stripe.com; media-src 'self'; font-src 'self'; \
    connect-src 'self' blob: https://api.stripe.com; \
    frame-src https://js.stripe.com https://*.js.stripe.com https://hooks.stripe.com; \
    object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub async fn headers(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let pays_here = state.shop.stripe.is_some() && request.uri().path().starts_with("/pagar/");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    // Apple Pay y Google Pay necesitan permiso y una ventana propia.
    let (policy, opener, permissions) = if pays_here {
        (
            PAYMENT_POLICY,
            "same-origin-allow-popups",
            "camera=(), microphone=(), geolocation=(), payment=(self \"https://js.stripe.com\")",
        )
    } else {
        (CONTENT_SECURITY_POLICY, "same-origin", "camera=(), microphone=(), geolocation=(), payment=()")
    };
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, policy),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (HeaderName::from_static("cross-origin-opener-policy"), opener),
        // Otra web no puede incrustar las fotos ni los videos de esta.
        (HeaderName::from_static("cross-origin-resource-policy"), "same-origin"),
        (HeaderName::from_static("permissions-policy"), permissions),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers.entry(header::REFERRER_POLICY).or_insert(HeaderValue::from_static("strict-origin-when-cross-origin"));
    if state.shop.config.is_https() {
        headers.insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static("max-age=31536000"));
    }
    response
}

/// Páginas con datos de clientes: ni copias en cachés ni aparición en buscadores.
pub async fn private(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(HeaderName::from_static("x-robots-tag"), HeaderValue::from_static("noindex"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    response
}

/// Los navegadores actuales declaran de dónde viene cada envío.
pub fn is_same_site(headers: &HeaderMap, base_url: &str) -> bool {
    let value = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    match (value("sec-fetch-site"), value("origin")) {
        (Some(site), _) => site == "same-origin",
        (None, Some(origin)) => origin == base_url,
        (None, None) => false,
    }
}

/// El navegador adjunta la sesión a cualquier envío, también a los que prepara
/// otro sitio: por eso solo se aceptan los que salen de aquí.
pub async fn own_writes(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if request.method().is_safe() || is_same_site(request.headers(), &state.shop.config.base_url) {
        return next.run(request).await;
    }
    for_path(request.uri().path(), request.headers(), AppError::CrossSite)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_requests_from_this_site_pass() {
        let check = |name: &'static str, value: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(name, HeaderValue::from_static(value));
            is_same_site(&headers, "https://talamo.test")
        };
        assert!(check("sec-fetch-site", "same-origin"));
        assert!(!check("sec-fetch-site", "cross-site"));
        assert!(check("origin", "https://talamo.test"));
        assert!(!check("origin", "https://otro.test"));
        assert!(!is_same_site(&HeaderMap::new(), "https://talamo.test"));
    }
}
