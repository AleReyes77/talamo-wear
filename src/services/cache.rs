//! Respuestas guardadas por poco tiempo, en Redis si hay o en este proceso si no.
//!
//! Si Redis falla, el sitio sigue: se consulta la base y se anota el problema.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use redis::{AsyncCommands, aio::ConnectionManager};
use serde::{Serialize, de::DeserializeOwned};

const PREFIX: &str = "talamo:";
/// Entradas en memoria antes de hacer limpieza.
const MAX_LOCAL: usize = 2_000;

type Local = Arc<Mutex<HashMap<String, (Instant, String)>>>;

#[derive(Clone)]
pub enum Cache {
    Local(Local),
    Redis(ConnectionManager),
}

impl Cache {
    pub fn local() -> Self {
        Self::Local(Local::default())
    }

    /// Lo guardado para `key`, si todavía vale.
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let text = match self {
            Self::Local(entries) => {
                let entries = entries.lock().unwrap_or_else(PoisonError::into_inner);
                entries.get(key).filter(|(until, _)| *until > Instant::now()).map(|(_, text)| text.clone())
            }
            Self::Redis(connection) => {
                let found: redis::RedisResult<Option<String>> = connection.clone().get(format!("{PREFIX}{key}")).await;
                found.inspect_err(|error| tracing::warn!(%error, "Redis no respondió")).ok().flatten()
            }
        }?;
        serde_json::from_str(&text).ok()
    }

    pub async fn set<T: Serialize>(&self, key: &str, value: &T, ttl: Duration) {
        let Ok(text) = serde_json::to_string(value) else { return };
        match self {
            Self::Local(entries) => {
                let now = Instant::now();
                let mut entries = entries.lock().unwrap_or_else(PoisonError::into_inner);
                if entries.len() >= MAX_LOCAL {
                    entries.retain(|_, (until, _)| *until > now);
                }
                if entries.len() < MAX_LOCAL {
                    entries.insert(key.to_owned(), (now + ttl, text));
                }
            }
            Self::Redis(connection) => {
                let saved: redis::RedisResult<()> =
                    connection.clone().set_ex(format!("{PREFIX}{key}"), text, ttl.as_secs().max(1)).await;
                if let Err(error) = saved {
                    tracing::warn!(%error, "Redis no guardó");
                }
            }
        }
    }

    /// Olvida todo lo que empieza por `prefix`.
    pub async fn forget(&self, prefix: &str) {
        match self {
            Self::Local(entries) => {
                entries.lock().unwrap_or_else(PoisonError::into_inner).retain(|key, _| !key.starts_with(prefix));
            }
            Self::Redis(connection) => {
                // SCAN recorre por partes y no detiene a los demás, al revés que KEYS.
                let script = redis::Script::new(
                    "local c = '0' repeat local r = redis.call('SCAN', c, 'MATCH', ARGV[1], 'COUNT', 200) c = r[1] \
                     for _, k in ipairs(r[2]) do redis.call('UNLINK', k) end until c == '0' return 1",
                );
                let done: redis::RedisResult<i64> =
                    script.arg(format!("{PREFIX}{prefix}*")).invoke_async(&mut connection.clone()).await;
                if let Err(error) = done {
                    tracing::warn!(%error, "Redis no borró");
                }
            }
        }
    }

    pub async fn ping(&self) -> bool {
        match self {
            Self::Local(_) => true,
            Self::Redis(connection) => redis::cmd("PING").query_async::<String>(&mut connection.clone()).await.is_ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn entries_expire_and_can_be_forgotten() {
        let cache = Cache::local();
        cache.set("cupo:2027-01-08:a", &7, Duration::from_secs(30)).await;
        cache.set("cupo:2027-01-09:a", &8, Duration::from_secs(30)).await;
        cache.set("breve", &1, Duration::ZERO).await;
        assert_eq!(cache.get::<i32>("cupo:2027-01-08:a").await, Some(7));
        assert_eq!(cache.get::<i32>("breve").await, None);
        cache.forget("cupo:2027-01-08").await;
        assert_eq!(cache.get::<i32>("cupo:2027-01-08:a").await, None);
        assert_eq!(cache.get::<i32>("cupo:2027-01-09:a").await, Some(8));
    }

    /// Solo corre si hay un Redis de prueba: `REDIS_TEST_URL=redis://127.0.0.1:6379`.
    #[tokio::test]
    async fn redis_behaves_the_same() {
        let Ok(url) = std::env::var("REDIS_TEST_URL") else { return };
        let client = redis::Client::open(url).expect("dirección de Redis");
        let cache = Cache::Redis(client.get_connection_manager().await.expect("Redis"));
        cache.set("prueba:uno", &vec![1, 2], Duration::from_secs(30)).await;
        cache.set("otra:uno", &3, Duration::from_secs(30)).await;
        assert_eq!(cache.get::<Vec<i32>>("prueba:uno").await, Some(vec![1, 2]));
        cache.forget("prueba:").await;
        assert_eq!(cache.get::<Vec<i32>>("prueba:uno").await, None);
        assert_eq!(cache.get::<i32>("otra:uno").await, Some(3));
        cache.forget("otra:").await;
        assert!(cache.ping().await);
    }
}
