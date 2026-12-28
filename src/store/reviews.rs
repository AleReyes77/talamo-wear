//! Opiniones. Solo escribe quien compró, y la casa decide cuáles se publican.

use serde::Serialize;
use sqlx::FromRow;

use super::{Store, StoreError, now};

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Review {
    pub name: String,
    pub piece: String,
    pub rating: i64,
    pub body: String,
    pub sample: bool,
}

impl Store {
    /// Primero las de clientes; las de muestra solo aparecen mientras no haya tres reales.
    pub async fn reviews(&self) -> Result<Vec<Review>, StoreError> {
        let sql = "SELECT name, piece, rating, body, sample FROM reviews WHERE visible = 1 AND \
            (sample = 0 OR (SELECT count(*) FROM reviews WHERE visible = 1 AND sample = 0) < 3) \
            ORDER BY sample, created_at DESC LIMIT 6";
        Ok(sqlx::query_as(sql).fetch_all(&self.pool).await?)
    }

    /// Promedio y cantidad de opiniones reales publicadas, para los buscadores.
    pub async fn rating(&self) -> Result<Option<(f64, i64)>, StoreError> {
        let sql = "SELECT avg(rating), count(*) FROM reviews WHERE visible = 1 AND sample = 0";
        let (average, count): (Option<f64>, i64) = sqlx::query_as(sql).fetch_one(&self.pool).await?;
        Ok(average.map(|average| (average, count)))
    }

    pub async fn add_review(
        &self,
        order: i64,
        name: &str,
        piece: &str,
        rating: i64,
        body: &str,
    ) -> Result<(), StoreError> {
        let sql = "INSERT INTO reviews (order_id, name, piece, rating, body, created_at) VALUES (?, ?, ?, ?, ?, ?)";
        sqlx::query(sql)
            .bind(order)
            .bind(name)
            .bind(piece)
            .bind(rating)
            .bind(body)
            .bind(now())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn has_review(&self, order: i64) -> Result<bool, StoreError> {
        let sql = "SELECT EXISTS (SELECT 1 FROM reviews WHERE order_id = ?)";
        Ok(sqlx::query_scalar(sql).bind(order).fetch_one(&self.pool).await?)
    }
}
