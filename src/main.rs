use std::{net::SocketAddr, sync::Arc};

use anyhow::Context;
use talamo_wear::{
    config::{AppEnv, Config},
    http,
    services::{
        cache::Cache,
        live::Live,
        mail::Postman,
        passwords,
        payments::{Paypal, Stripe},
        shop::Shop,
    },
    store::Store,
};
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let config = Arc::new(Config::from_env()?);
    init_tracing(config.env);

    let store = Store::open(&config.database_url).await?;
    let address = SocketAddr::new(config.host, config.port);
    let listener = TcpListener::bind(address)
        .await
        .with_context(|| format!("no se pudo usar el puerto {}: ¿ya hay otro servidor abierto?", config.port))?;

    open_admin(&store, &config).await?;
    let (cache, live) = connect_redis(&config).await?;
    let shop = Shop {
        store: store.clone(),
        cache,
        live,
        stripe: config.stripe.clone().map(Stripe::new).transpose()?,
        paypal: config.paypal.clone().map(Paypal::new).transpose()?,
        config: Arc::clone(&config),
    };
    tokio::spawn(shop.clone().release_forever());
    if let Some(url) = &config.smtp_url {
        tokio::spawn(Postman::new(url, &config.mail_from)?.deliver_forever(store.clone()));
    }

    println!("\n  Tálamo Wear está abierta en {}", config.base_url);
    if config.admin_password_is_temporary {
        println!("  Panel: {}/admin", config.base_url);
        println!("  Correo: {}   Clave de esta sesión: {}", config.admin_email, config.admin_password);
    }
    println!();

    let app = http::app(shop)?;
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    store.close().await;
    tracing::info!("servidor cerrado");
    Ok(())
}

/// Deja lista la cuenta del equipo con la clave configurada.
async fn open_admin(store: &Store, config: &Config) -> anyhow::Result<()> {
    let known = store.user_by_email(&config.admin_email).await?.filter(talamo_wear::store::User::is_admin);
    let current = known.map(|user| user.password_hash);
    if current.is_none() || !passwords::verify(config.admin_password.clone(), current).await {
        store.set_admin(&config.admin_email, &passwords::hash(config.admin_password.clone()).await?).await?;
    }
    Ok(())
}

/// Caché y avisos en Redis, o en memoria si no se configuró.
async fn connect_redis(config: &Config) -> anyhow::Result<(Cache, Live)> {
    let Some(url) = &config.redis_url else { return Ok((Cache::local(), Live::local())) };
    let client = redis::Client::open(url.as_str()).context("REDIS_URL no es válida")?;
    let connection = client.get_connection_manager().await.context("no se pudo conectar con Redis")?;
    Ok((Cache::Redis(connection.clone()), Live::with_redis(client, connection)))
}

fn init_tracing(env: AppEnv) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("talamo_wear=info,tower_http=info"));
    let registry = tracing_subscriber::registry().with(filter);
    match env {
        AppEnv::Production => registry.with(tracing_subscriber::fmt::layer().json()).init(),
        AppEnv::Development => registry.with(tracing_subscriber::fmt::layer().compact()).init(),
    }
}

/// Espera Ctrl+C o, en Linux, la señal que envía el orquestador.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "no se puede escuchar Ctrl+C");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "no se puede escuchar SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { () = ctrl_c => {}, () = terminate => {} }
}
