//! Prendas, tallas, temporadas, cupones, entregas, servicios y galería.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, SqliteConnection, sqlite::SqliteRow};

use super::{Store, StoreError, parse_date};
use crate::domain::pricing::{Coupon, CouponError, Discount, Rate, Season};

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct Product {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub category: String,
    pub kind: String,
    pub tagline: String,
    pub description: String,
    pub fabric: String,
    pub composition: String,
    pub care: String,
    pub price_cents: i64,
    pub image: String,
    pub shape: String,
    pub alt: String,
    pub embroidery: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow, Serialize, Deserialize)]
pub struct Variant {
    pub id: i64,
    #[serde(skip_serializing, default)]
    pub product_id: i64,
    pub color: String,
    pub size: String,
    pub stock: i64,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Delivery {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub price_cents: i64,
    pub free_from_cents: i64,
    pub needs_address: bool,
    /// Se puede pagar al recibir.
    pub pay_on_arrival: bool,
}

impl Delivery {
    pub fn rate(&self) -> Rate {
        Rate { price_cents: self.price_cents, free_from_cents: self.free_from_cents }
    }
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Service {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub minutes: i64,
    pub price_cents: i64,
    pub weekdays: String,
    pub image: String,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Media {
    pub id: i64,
    pub kind: String,
    pub file: String,
    pub alt: String,
    pub width: i64,
    pub height: i64,
    pub uploaded: bool,
    pub visible: bool,
}

/// Un cupón que la casa anuncia en el sitio.
#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Offer {
    pub code: String,
    pub description: String,
    pub ends_on: String,
}

const DELIVERY: &str = "SELECT id, slug, name, description, price_cents, free_from_cents, needs_address, pay_on_arrival FROM deliveries \
    WHERE visible = 1";
const SERVICE: &str = "SELECT id, slug, name, summary, description, minutes, price_cents, weekdays, image FROM services \
    WHERE visible = 1";
const COUPON: &str = "SELECT id, code, kind, value, min_total_cents, starts_on, ends_on, max_uses, \
    (SELECT count(*) FROM orders o WHERE o.coupon_id = coupons.id AND o.status <> 'cancelado') AS uses \
    FROM coupons WHERE visible = 1 AND code = ?";

impl Store {
    pub async fn products(&self) -> Result<Vec<Product>, StoreError> {
        let sql = "SELECT id, slug, name, category, kind, tagline, description, fabric, composition, care, price_cents, \
            image, shape, alt, embroidery FROM products WHERE visible = 1 ORDER BY position, id";
        Ok(sqlx::query_as(sql).fetch_all(&self.pool).await?)
    }

    pub async fn variants(&self) -> Result<Vec<Variant>, StoreError> {
        let sql = "SELECT id, product_id, color, size, stock FROM variants WHERE visible = 1 ORDER BY position, id";
        Ok(sqlx::query_as(sql).fetch_all(&self.pool).await?)
    }

    pub async fn deliveries(&self) -> Result<Vec<Delivery>, StoreError> {
        Ok(sqlx::query_as(&format!("{DELIVERY} ORDER BY position, id")).fetch_all(&self.pool).await?)
    }

    pub async fn delivery(&self, slug: &str) -> Result<Delivery, StoreError> {
        Ok(sqlx::query_as(&format!("{DELIVERY} AND slug = ?")).bind(slug).fetch_one(&self.pool).await?)
    }

    pub async fn services(&self) -> Result<Vec<Service>, StoreError> {
        Ok(sqlx::query_as(&format!("{SERVICE} ORDER BY position, id")).fetch_all(&self.pool).await?)
    }

    pub async fn service(&self, slug: &str) -> Result<Service, StoreError> {
        Ok(sqlx::query_as(&format!("{SERVICE} AND slug = ?")).bind(slug).fetch_one(&self.pool).await?)
    }

    pub async fn seasons(&self) -> Result<Vec<Season>, StoreError> {
        let sql = "SELECT name, note, category, starts_on, ends_on, percent FROM seasons WHERE visible = 1 ORDER BY starts_on";
        sqlx::query(sql).fetch_all(&self.pool).await?.iter().map(season).collect()
    }

    pub async fn coupon(&self, code: &str) -> Result<Coupon, StoreError> {
        let mut connection = self.pool.acquire().await?;
        coupon(&mut connection, code).await
    }

    pub async fn offers(&self, today: Date) -> Result<Vec<Offer>, StoreError> {
        let sql = "SELECT code, description, ends_on FROM coupons \
            WHERE visible = 1 AND public = 1 AND ? BETWEEN starts_on AND ends_on ORDER BY id";
        Ok(sqlx::query_as(sql).bind(today.to_string()).fetch_all(&self.pool).await?)
    }

    pub async fn gallery(&self, everything: bool) -> Result<Vec<Media>, StoreError> {
        let sql = "SELECT id, kind, file, alt, width, height, uploaded, visible FROM media \
            WHERE visible = 1 OR ? ORDER BY position, id";
        Ok(sqlx::query_as(sql).bind(everything).fetch_all(&self.pool).await?)
    }

    pub async fn add_media(&self, kind: &str, file: &str, alt: &str, size: (i64, i64)) -> Result<(), StoreError> {
        let sql = "INSERT INTO media (kind, file, alt, width, height, uploaded, position) \
            VALUES (?, ?, ?, ?, ?, 1, (SELECT coalesce(max(position), 0) + 1 FROM media))";
        sqlx::query(sql).bind(kind).bind(file).bind(alt).bind(size.0).bind(size.1).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn show_media(&self, id: i64, visible: bool) -> Result<(), StoreError> {
        sqlx::query("UPDATE media SET visible = ? WHERE id = ?").bind(visible).bind(id).execute(&self.pool).await?;
        Ok(())
    }

    /// Quita una entrada de la galería. Devuelve el archivo si se había subido
    /// desde el panel, para poder borrarlo del disco.
    pub async fn remove_media(&self, id: i64) -> Result<Option<String>, StoreError> {
        let sql = "DELETE FROM media WHERE id = ? RETURNING file, uploaded";
        let row = sqlx::query(sql).bind(id).fetch_one(&self.pool).await?;
        Ok(row.get::<bool, _>("uploaded").then(|| row.get("file")))
    }
}

pub(super) async fn coupon(connection: &mut SqliteConnection, code: &str) -> Result<Coupon, StoreError> {
    let row = sqlx::query(COUPON).bind(code).fetch_optional(connection).await?;
    let row = row.ok_or(CouponError::Unknown)?;
    let value = row.get("value");
    Ok(Coupon {
        id: row.get("id"),
        code: row.get("code"),
        discount: if row.get::<&str, _>("kind") == "monto" {
            Discount::Amount(value)
        } else {
            Discount::Percent(value)
        },
        min_total: row.get("min_total_cents"),
        starts_on: parse_date(row.get("starts_on"))?,
        ends_on: parse_date(row.get("ends_on"))?,
        max_uses: row.get("max_uses"),
        uses: row.get("uses"),
    })
}

fn season(row: &SqliteRow) -> Result<Season, StoreError> {
    Ok(Season {
        name: row.get("name"),
        note: row.get("note"),
        category: row.get("category"),
        starts_on: parse_date(row.get("starts_on"))?,
        ends_on: parse_date(row.get("ends_on"))?,
        percent: row.get("percent"),
    })
}
