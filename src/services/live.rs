//! Avisos en vivo: cuando alguien compra, las demás pantallas se enteran.
//!
//! Dentro de un proceso basta un canal. Con Redis, el aviso pasa también por
//! él y llega a las personas conectadas a otras copias del servidor.

use std::time::Duration;

use futures_util::StreamExt;
use redis::{AsyncCommands, aio::ConnectionManager};
use tokio::sync::broadcast;

const CHANNEL: &str = "talamo:en-vivo";

#[derive(Clone)]
pub struct Live {
    local: broadcast::Sender<String>,
    redis: Option<ConnectionManager>,
}

impl Live {
    pub fn local() -> Self {
        Self { local: broadcast::channel(64).0, redis: None }
    }

    /// Escucha el canal de Redis y repite aquí cada aviso.
    pub fn with_redis(client: redis::Client, connection: ConnectionManager) -> Self {
        let live = Self { redis: Some(connection), ..Self::local() };
        let sender = live.local.clone();
        tokio::spawn(async move {
            loop {
                match client.get_async_pubsub().await {
                    Ok(mut subscription) => {
                        if subscription.subscribe(CHANNEL).await.is_ok() {
                            let mut messages = subscription.on_message();
                            while let Some(message) = messages.next().await {
                                if let Ok(topic) = message.get_payload::<String>() {
                                    // Sin nadie conectado no hay a quién avisar.
                                    let _ = sender.send(topic);
                                }
                            }
                        }
                    }
                    Err(error) => tracing::warn!(%error, "sin avisos en vivo desde Redis"),
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
        });
        live
    }

    /// Avisa qué cambió: `prendas`, `citas` o `todo`.
    pub async fn announce(&self, topic: &str) {
        if let Some(connection) = &self.redis {
            let sent: redis::RedisResult<i64> = connection.clone().publish(CHANNEL, topic).await;
            if sent.is_ok() {
                return;
            }
        }
        let _ = self.local.send(topic.to_owned());
    }

    pub fn listen(&self) -> broadcast::Receiver<String> {
        self.local.subscribe()
    }
}
