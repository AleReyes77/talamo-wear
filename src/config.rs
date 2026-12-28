//! Configuración leída del entorno, revisada una sola vez al arrancar.

use std::{env, net::IpAddr, path::PathBuf};

use anyhow::{Context, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

/// Datos de contacto que salen en el sitio. Vacío: no se muestra.
#[derive(Debug, Clone, Default)]
pub struct Contact {
    pub email: String,
    pub phone: String,
    pub instagram: String,
    pub tiktok: String,
    pub facebook: String,
}

/// Cuenta de Stripe: tarjetas, Apple Pay y Google Pay.
#[derive(Clone)]
pub struct StripeKeys {
    pub secret: String,
    /// La única que viaja al navegador.
    pub publishable: String,
    pub webhook_secret: String,
    pub api_base: String,
}

#[derive(Clone)]
pub struct PaypalKeys {
    pub client_id: String,
    pub secret: String,
    pub webhook_id: String,
    pub api_base: String,
}

#[derive(Clone)]
pub struct Config {
    pub env: AppEnv,
    pub host: IpAddr,
    pub port: u16,
    pub base_url: String,
    pub database_url: String,
    pub redis_url: Option<String>,
    pub admin_email: String,
    pub admin_password: String,
    /// La clave se generó en este arranque y hay que mostrarla en la terminal.
    pub admin_password_is_temporary: bool,
    pub trust_proxy: bool,
    pub stripe: Option<StripeKeys>,
    pub paypal: Option<PaypalKeys>,
    /// Simulador de tarjetas. Solo existe en desarrollo.
    pub test_payments: bool,
    /// Datos para transferir, una línea por dato. Vacío: no se ofrece.
    pub bank_details: Vec<String>,
    /// `smtp://usuario:clave@servidor:587`. Sin él no se envían correos.
    pub smtp_url: Option<String>,
    pub mail_from: String,
    pub contact: Contact,
    /// Carpeta que contiene `static/` y `dist/`.
    pub root: PathBuf,
    /// Fotos y videos que se suben desde el panel.
    pub uploads: PathBuf,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let env = match var("APP_ENV").as_deref() {
            None | Some("development") => AppEnv::Development,
            Some("production") => AppEnv::Production,
            Some(other) => bail!("APP_ENV debe ser development o production, no «{other}»"),
        };
        let port = var("PORT").map_or(Ok(5600), |port| port.parse()).context("PORT no es un puerto válido")?;
        let default_host = if env == AppEnv::Production { "0.0.0.0" } else { "127.0.0.1" };
        let host = var("HOST").as_deref().unwrap_or(default_host).parse().context("HOST no es una IP válida")?;
        let base_url = match (var("BASE_URL"), env) {
            (Some(url), _) => url.trim_end_matches('/').to_owned(),
            (None, AppEnv::Production) => bail!("BASE_URL es obligatoria en producción"),
            (None, AppEnv::Development) => format!("http://127.0.0.1:{port}"),
        };
        if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
            bail!("BASE_URL debe empezar con http:// o https://");
        }
        let (admin_password, admin_password_is_temporary) = match (var("ADMIN_PASSWORD"), env) {
            (Some(password), AppEnv::Production) if password.len() < 16 => {
                bail!("ADMIN_PASSWORD debe tener al menos 16 caracteres en producción")
            }
            (Some(password), _) => (password, false),
            (None, AppEnv::Production) => bail!("ADMIN_PASSWORD es obligatoria en producción"),
            (None, AppEnv::Development) => (temporary_password(), true),
        };
        let stripe = match (var("STRIPE_SECRET_KEY"), var("STRIPE_PUBLISHABLE_KEY"), var("STRIPE_WEBHOOK_SECRET")) {
            (Some(secret), Some(publishable), Some(webhook_secret)) => Some(StripeKeys {
                secret,
                publishable,
                webhook_secret,
                api_base: var("STRIPE_API_BASE").unwrap_or_else(|| "https://api.stripe.com".into()),
            }),
            (None, None, None) => None,
            _ => bail!("STRIPE_SECRET_KEY, STRIPE_PUBLISHABLE_KEY y STRIPE_WEBHOOK_SECRET van juntas: falta alguna"),
        };
        let paypal = match (var("PAYPAL_CLIENT_ID"), var("PAYPAL_SECRET"), var("PAYPAL_WEBHOOK_ID")) {
            (Some(client_id), Some(secret), Some(webhook_id)) => {
                let live = var("PAYPAL_ENV").as_deref() == Some("live");
                let known = if live { "https://api-m.paypal.com" } else { "https://api-m.sandbox.paypal.com" };
                let api_base = var("PAYPAL_API_BASE").unwrap_or_else(|| known.into());
                Some(PaypalKeys { client_id, secret, webhook_id, api_base })
            }
            (None, None, None) => None,
            _ => bail!("PAYPAL_CLIENT_ID, PAYPAL_SECRET y PAYPAL_WEBHOOK_ID van juntas: falta alguna"),
        };
        let bank_details = match (var("BANK_DETAILS"), env) {
            (Some(text), _) => text,
            (None, AppEnv::Development) => {
                "Banco de muestra|Cuenta en dólares 000 000 0000|A nombre de Tálamo Wear|Estos datos son de ejemplo"
                    .into()
            }
            (None, AppEnv::Production) => String::new(),
        };
        let root = var("APP_ROOT").map_or_else(|| PathBuf::from("."), PathBuf::from);
        Ok(Self {
            env,
            host,
            port,
            base_url,
            database_url: var("DATABASE_URL").unwrap_or_else(|| "sqlite://data/talamo-wear.db".into()),
            redis_url: var("REDIS_URL"),
            admin_email: var("ADMIN_EMAIL").unwrap_or_else(|| "taller@talamowear.example".into()),
            admin_password,
            admin_password_is_temporary,
            trust_proxy: var("TRUST_PROXY").is_some_and(|value| value == "true"),
            stripe,
            paypal,
            test_payments: env == AppEnv::Development && var("TEST_PAYMENTS").as_deref() != Some("false"),
            bank_details: bank_details
                .split('|')
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(Into::into)
                .collect(),
            smtp_url: var("SMTP_URL"),
            mail_from: var("MAIL_FROM").unwrap_or_else(|| "Tálamo Wear <pedidos@talamowear.example>".into()),
            contact: Contact {
                email: var("CONTACT_EMAIL").unwrap_or_else(|| "hola@talamowear.example".into()),
                phone: var("CONTACT_PHONE").unwrap_or_default(),
                instagram: var("SOCIAL_INSTAGRAM").unwrap_or_default(),
                tiktok: var("SOCIAL_TIKTOK").unwrap_or_default(),
                facebook: var("SOCIAL_FACEBOOK").unwrap_or_default(),
            },
            uploads: var("UPLOADS_DIR").map_or_else(|| root.join("data/subidas"), PathBuf::from),
            root,
        })
    }

    pub fn is_https(&self) -> bool {
        self.base_url.starts_with("https://")
    }
}

/// Una variable vacía cuenta como ausente.
fn var(name: &str) -> Option<String> {
    env::var(name).ok().map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

fn temporary_password() -> String {
    use rand::{Rng, distr::Alphanumeric};
    rand::rng().sample_iter(Alphanumeric).take(20).map(char::from).collect()
}
