//! Correos por enviar. Se guardan antes de enviarse para no perder ninguno.

use sqlx::FromRow;

use super::{Store, StoreError, now};

const MAX_ATTEMPTS: i64 = 8;

#[derive(Debug, Clone, FromRow)]
pub struct Queued {
    pub id: i64,
    pub recipient: String,
    pub subject: String,
    pub body: String,
    pub attempts: i64,
}

impl Store {
    pub async fn queue_letter(&self, recipient: &str, subject: &str, body: &str) -> Result<(), StoreError> {
        let sql = "INSERT INTO outbox (recipient, subject, body, next_at) VALUES (?, ?, ?, ?)";
        sqlx::query(sql).bind(recipient).bind(subject).bind(body).bind(now()).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn due_letters(&self) -> Result<Vec<Queued>, StoreError> {
        let sql = "SELECT id, recipient, subject, body, attempts FROM outbox \
            WHERE sent_at IS NULL AND next_at <= ? AND attempts < ? ORDER BY id LIMIT 20";
        Ok(sqlx::query_as(sql).bind(now()).bind(MAX_ATTEMPTS).fetch_all(&self.pool).await?)
    }

    pub async fn letter_sent(&self, id: i64) -> Result<(), StoreError> {
        // El contenido ya no hace falta y tiene datos personales.
        sqlx::query("UPDATE outbox SET sent_at = ?, body = '', recipient = '' WHERE id = ?")
            .bind(now())
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Espera cada vez más entre intentos: 1, 2, 4… minutos.
    pub async fn letter_failed(&self, letter: &Queued) -> Result<(), StoreError> {
        let wait = 60 << letter.attempts.clamp(0, 10);
        sqlx::query("UPDATE outbox SET attempts = attempts + 1, next_at = ? WHERE id = ?")
            .bind(now() + wait)
            .bind(letter.id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
