//! Cuentas de clientes, administración y sesiones.

use sqlx::FromRow;

use super::{Store, StoreError, now};

/// Una sesión dura un mes sin volver a pedir la clave.
const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Debug, Clone, FromRow)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub name: String,
    pub phone: String,
    pub password_hash: String,
    pub role: String,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }
}

const USER: &str = "SELECT users.id, email, name, phone, password_hash, role FROM users";

impl Store {
    pub async fn add_user(&self, email: &str, name: &str, phone: &str, hash: &str) -> Result<i64, StoreError> {
        let sql = "INSERT INTO users (email, name, phone, password_hash, created_at) VALUES (?, ?, ?, ?, ?)";
        let result =
            sqlx::query(sql).bind(email).bind(name).bind(phone).bind(hash).bind(now()).execute(&self.pool).await?;
        Ok(result.last_insert_rowid())
    }

    pub async fn user_by_email(&self, email: &str) -> Result<Option<User>, StoreError> {
        Ok(sqlx::query_as(&format!("{USER} WHERE email = ?")).bind(email).fetch_optional(&self.pool).await?)
    }

    /// Crea la cuenta de la casa o le cambia la clave si cambió la configuración.
    pub async fn set_admin(&self, email: &str, hash: &str) -> Result<(), StoreError> {
        let sql = "INSERT INTO users (email, name, password_hash, role, created_at) VALUES (?, 'El taller', ?, 'admin', ?) \
            ON CONFLICT (email) DO UPDATE SET password_hash = excluded.password_hash, role = 'admin'";
        sqlx::query(sql).bind(email).bind(hash).bind(now()).execute(&self.pool).await?;
        // Con otra clave, las sesiones abiertas dejan de valer.
        sqlx::query("DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE email = ?)")
            .bind(email)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn update_user(&self, id: i64, name: &str, phone: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE users SET name = ?, phone = ? WHERE id = ?")
            .bind(name)
            .bind(phone)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Cambia la clave y cierra las demás sesiones.
    pub async fn set_password(&self, id: i64, hash: &str, keep: &str) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(hash).bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM sessions WHERE user_id = ? AND token_hash <> ?")
            .bind(id)
            .bind(keep)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Borra la cuenta y los datos personales. Los pedidos terminados quedan sin
    /// nombre para que la contabilidad siga cuadrando.
    pub async fn erase_user(&self, id: i64) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        let sql = "UPDATE orders SET name = 'Cuenta borrada', email = '', phone = '', address = '', city = '', notes = '' \
            WHERE user_id = ? AND status IN ('entregado', 'cancelado')";
        sqlx::query(sql).bind(id).execute(&mut *tx).await?;
        let sql = "UPDATE appointments SET name = 'Cuenta borrada', email = '', phone = '', notes = '' \
            WHERE user_id = ? AND status <> 'confirmada'";
        sqlx::query(sql).bind(id).execute(&mut *tx).await?;
        sqlx::query("DELETE FROM users WHERE id = ? AND role = 'cliente'").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn open_session(&self, user: i64, token_hash: &str) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM sessions WHERE expires_at < ?").bind(now()).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?, ?, ?)")
            .bind(token_hash)
            .bind(user)
            .bind(now() + SESSION_SECONDS)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn session_user(&self, token_hash: &str) -> Result<Option<User>, StoreError> {
        let sql =
            format!("{USER} JOIN sessions ON sessions.user_id = users.id WHERE token_hash = ? AND expires_at > ?");
        Ok(sqlx::query_as(&sql).bind(token_hash).bind(now()).fetch_optional(&self.pool).await?)
    }

    pub async fn close_session(&self, token_hash: &str) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = ?").bind(token_hash).execute(&self.pool).await?;
        Ok(())
    }
}
