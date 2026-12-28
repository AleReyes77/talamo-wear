//! Rutas, capas y estado compartido del servidor.

mod account;
mod admin;
mod api;
mod assets;
mod error;
mod ics;
mod limit;
mod pages;
mod security;
mod seo;
mod session;
mod uploads;
mod view;

use std::{path::Path, sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderName, HeaderValue, Request, StatusCode, header},
    middleware,
    routing::{get, post},
};
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer,
    compression::CompressionLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    services::ServeDir,
    set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::{config::AppEnv, services::shop::Shop};
use assets::Assets;
use limit::{LoginLimit, RateLimit};

const BODY_LIMIT: usize = 64 * 1024;
const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone)]
pub struct AppState {
    shop: Shop,
    assets: Arc<Assets>,
    logins: LoginLimit,
}

/// Arma la aplicación completa. Las pruebas usan esta misma función.
#[allow(clippy::too_many_lines)] // Es la lista de rutas: partirla la haría más difícil de leer.
pub fn app(shop: Shop) -> anyhow::Result<Router> {
    let development = shop.config.env == AppEnv::Development;
    let config = Arc::clone(&shop.config);
    std::fs::create_dir_all(&config.uploads)?;
    let state = AppState {
        assets: Arc::new(Assets::load(&config.root.join("dist"), development)?),
        shop,
        logins: LoginLimit::new(),
    };

    // Mirar precios ocurre con cada cambio de la bolsa; comprar, una vez.
    let read_limit = RateLimit::per_minute(300, 80, config.trust_proxy);
    let write_limit = RateLimit::per_minute(20, 10, config.trust_proxy);
    // El código abre el pedido: este límite impide probar códigos al azar.
    let private_limit = RateLimit::per_minute(60, 30, config.trust_proxy);
    let admin_limit = RateLimit::per_minute(180, 60, config.trust_proxy);

    let reads = Router::new()
        .route("/api/prendas", get(api::pieces))
        .route("/api/cotizar", post(api::quote))
        .route("/api/calendario", get(api::calendar))
        .route("/api/horas", get(api::hours))
        .route("/api/cuenta", get(account::me))
        .route("/api/en-vivo", get(api::live))
        .route_layer(middleware::from_fn_with_state(read_limit, limit::enforce));
    let writes = Router::new()
        .route("/api/pedidos", post(api::buy))
        .route("/api/citas", post(api::visit))
        .route("/api/cuenta/registro", post(account::register))
        .route("/api/cuenta/entrar", post(account::sign_in))
        .route("/api/cuenta/salir", post(account::sign_out))
        .route("/api/cuenta/datos", post(account::update))
        .route("/api/cuenta/clave", post(account::change_password))
        .route("/api/cuenta/borrar", post(account::erase))
        .route_layer(middleware::from_fn_with_state(state.clone(), security::own_writes))
        .route_layer(middleware::from_fn_with_state(write_limit, limit::enforce));
    let private = Router::new()
        .route("/cuenta", get(pages::account))
        .route("/pagar", get(pages::checkout))
        .route("/pagar/{code}", get(pages::pay))
        .route("/pagos/paypal/{code}", get(pages::back_from_paypal))
        .route("/pedido/{code}", get(pages::order))
        .route("/pedido/{code}/cancelar", post(pages::cancel_order))
        .route("/pedido/{code}/opinion", post(pages::review))
        .route("/cita/{code}", get(pages::visit))
        .route("/cita/{code}/calendario.ics", get(pages::calendar_file))
        .route("/cita/{code}/cancelar", post(pages::cancel_visit))
        .route("/api/pedidos/{code}", get(api::order_state))
        .route("/api/pedidos/{code}/cobro", post(api::open_payment))
        .route("/api/pedidos/{code}/prueba", post(api::test_payment))
        .route_layer(middleware::from_fn_with_state(state.clone(), security::own_writes))
        .route_layer(middleware::from_fn(security::private))
        .route_layer(middleware::from_fn_with_state(private_limit, limit::enforce));
    let admin = Router::new()
        .route("/admin", get(admin::today))
        .route("/admin/pedidos", get(admin::orders))
        .route("/admin/pedidos/{code}", get(admin::order))
        .route("/admin/buscar", get(admin::search))
        .route("/admin/clientes/borrar", post(admin::erase_customer))
        .route("/admin/pedidos/{code}/estado", post(admin::move_order))
        .route("/admin/pedidos/{code}/devolver", post(admin::refund))
        .route("/admin/citas/{code}/estado", post(admin::move_visit))
        .route(
            "/admin/galeria",
            get(admin::gallery).post(admin::upload).layer(DefaultBodyLimit::max(uploads::MAX_BYTES + BODY_LIMIT)),
        )
        .route("/admin/galeria/{id}/ver", post(admin::show_media))
        .route("/admin/galeria/{id}/borrar", post(admin::delete_media))
        .route("/admin/tablas/{table}", get(admin::table))
        .route("/admin/tablas/{table}/{id}", get(admin::row).post(admin::save))
        .route("/admin/tablas/{table}/{id}/borrar", post(admin::delete))
        .route_layer(middleware::from_fn_with_state(state.clone(), security::own_writes))
        .route_layer(middleware::from_fn(security::private))
        .route_layer(middleware::from_fn_with_state(admin_limit, limit::enforce));
    let site = Router::new()
        .route("/", get(pages::home))
        .route("/coleccion", get(pages::collection))
        .route("/prendas/{slug}", get(pages::product))
        .route("/privacidad", get(pages::privacy))
        .route("/robots.txt", get(pages::robots))
        .route("/sitemap.xml", get(pages::sitemap))
        .route("/health/live", get(|| async { "ok" }))
        .route("/health/ready", get(pages::ready))
        // Llegan desde las pasarelas: cada una se comprueba con su firma.
        .route("/api/pagos/stripe", post(api::stripe_notice))
        .route("/api/pagos/paypal", post(api::paypal_notice));

    let static_cache = if development { "no-cache" } else { "public, max-age=604800" };
    let router = Router::new()
        .merge(site)
        .merge(reads)
        .merge(writes)
        .merge(private)
        .merge(admin)
        .fallback(pages::not_found)
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(CompressionLayer::new())
        // `dist/` lleva la huella en el nombre: puede guardarse para siempre.
        .nest_service("/build", files(&config.root.join("dist"), "public, max-age=31536000, immutable"))
        .nest_service("/static", files(&config.root.join("static"), static_cache))
        .nest_service("/subidas", files(&config.uploads, "public, max-age=31536000, immutable"))
        .layer(
            ServiceBuilder::new()
                .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
                .layer(TraceLayer::new_for_http().make_span_with(|request: &Request<_>| {
                    let id = request.headers().get(&REQUEST_ID).and_then(|id| id.to_str().ok()).unwrap_or("-");
                    tracing::info_span!("http", method = %request.method(), path = public_path(request.uri().path()), id)
                }))
                .layer(PropagateRequestIdLayer::new(REQUEST_ID))
                .layer(middleware::from_fn_with_state(state.clone(), security::headers))
                .layer(CatchPanicLayer::new())
                .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(60))),
        )
        .with_state(state);
    Ok(router)
}

/// La ruta que va al registro. El código de un pedido da acceso a él, así que
/// no se escribe; la consulta tampoco.
fn public_path(path: &str) -> &str {
    const PRIVATE: [(&str, &str); 7] = [
        ("/pedido/", "/pedido/…"),
        ("/cita/", "/cita/…"),
        ("/pagar/", "/pagar/…"),
        ("/pagos/paypal/", "/pagos/paypal/…"),
        ("/api/pedidos/", "/api/pedidos/…"),
        ("/admin/pedidos/", "/admin/pedidos/…"),
        ("/admin/citas/", "/admin/citas/…"),
    ];
    PRIVATE.into_iter().find_map(|(prefix, public)| path.starts_with(prefix).then_some(public)).unwrap_or(path)
}

type Files = tower_http::set_header::SetResponseHeader<ServeDir, HeaderValue>;

fn files(folder: &Path, cache: &'static str) -> Files {
    use tower::Layer;
    let serve = ServeDir::new(folder).precompressed_br().precompressed_gzip().append_index_html_on_directories(false);
    SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static(cache)).layer(serve)
}

#[cfg(test)]
mod tests {
    use super::public_path;

    #[test]
    fn order_codes_stay_out_of_the_log() {
        assert_eq!(public_path("/pedido/ABCD23456/cancelar"), "/pedido/…");
        assert_eq!(public_path("/admin/pedidos/ABCD23456/estado"), "/admin/pedidos/…");
        assert_eq!(public_path("/coleccion"), "/coleccion");
    }
}
