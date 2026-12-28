//! Pedidos: existencias, cobros y vida de cada compra.

use serde::Serialize;
use sqlx::{FromRow, SqliteConnection};

use super::{MAX_FOUND, Store, StoreError, catalog, like, now, random_code};
use crate::domain::{
    pricing::{Coupon, Totals},
    requests::Method,
};

const ORDER: &str = "SELECT o.id, o.code, o.user_id, o.name, o.email, o.phone, o.address, o.city, o.notes, \
    o.subtotal_cents, o.discount_cents, o.shipping_cents, o.total_cents, o.status, o.method, o.payment, o.hold_until, \
    o.created_at, d.name AS delivery, d.slug AS delivery_slug, coalesce(c.code, '') AS coupon \
    FROM orders o JOIN deliveries d ON d.id = o.delivery_id LEFT JOIN coupons c ON c.id = o.coupon_id";
const PAYMENT: &str = "SELECT id, order_id, provider, reference, charge, status, amount_cents, refunded_cents, created_at \
    FROM payments";

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Order {
    pub id: i64,
    pub code: String,
    pub user_id: Option<i64>,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub city: String,
    pub notes: String,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub total_cents: i64,
    pub status: String,
    pub method: String,
    pub payment: String,
    pub hold_until: i64,
    pub created_at: i64,
    pub delivery: String,
    pub delivery_slug: String,
    pub coupon: String,
}

impl Order {
    /// Falta cobrar y todavía hay tiempo.
    pub fn can_be_paid(&self) -> bool {
        self.status == "pendiente" && self.payment == "pendiente" && self.hold_until > now()
    }

    /// Hasta que empieza a prepararse, se cancela sin preguntar a nadie.
    pub fn can_be_cancelled(&self) -> bool {
        matches!(self.status.as_str(), "pendiente" | "confirmado")
    }
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct OrderItem {
    pub variant_id: i64,
    pub name: String,
    pub color: String,
    pub size: String,
    pub image: String,
    pub initials: String,
    pub quantity: i64,
    pub unit_cents: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct Payment {
    pub id: i64,
    pub order_id: i64,
    pub provider: String,
    pub reference: String,
    pub charge: String,
    pub status: String,
    pub amount_cents: i64,
    pub refunded_cents: i64,
    pub created_at: i64,
}

/// Todo lo que se guarda al comprar. Las existencias se vuelven a mirar al escribir.
#[derive(Debug)]
pub struct NewOrder<'a> {
    pub user_id: Option<i64>,
    pub name: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
    pub delivery_id: i64,
    pub address: &'a str,
    pub city: &'a str,
    pub notes: &'a str,
    pub items: Vec<OrderItem>,
    pub totals: Totals,
    pub coupon: Option<&'a Coupon>,
    pub method: Method,
    /// Segundos que se guardan las prendas mientras llega el pago.
    pub hold: Option<i64>,
}

/// Qué cambió al llegar un pago.
#[derive(Debug)]
pub enum Settled {
    /// Repetido o desconocido: no hay nada que hacer.
    Nothing,
    Paid(Order),
    /// Llegó tarde o de más: hay que devolverlo.
    Unwanted(Payment, Order),
}

#[derive(Debug, Clone, FromRow)]
pub struct Customer {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub orders: i64,
    pub spent_cents: i64,
    pub last_at: i64,
    pub has_account: bool,
}

#[derive(Debug, Clone, Default, FromRow)]
pub struct Sales {
    pub orders: i64,
    pub pieces: i64,
    pub cents: i64,
}

/// Una talla que está por acabarse.
#[derive(Debug, Clone, FromRow)]
pub struct Low {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub size: String,
    pub stock: i64,
}

impl Store {
    /// Guarda el pedido y aparta las prendas en la misma transacción: dos
    /// personas no pueden quedarse con la última talla.
    pub async fn place(&self, new: &NewOrder<'_>) -> Result<Order, StoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for item in &new.items {
            let taken = sqlx::query("UPDATE variants SET stock = stock - ?1 WHERE id = ?2 AND stock >= ?1")
                .bind(item.quantity)
                .bind(item.variant_id)
                .execute(&mut *tx)
                .await?;
            if taken.rows_affected() == 0 {
                return Err(StoreError::SoldOut(format!("{}, talla {}", item.name, item.size)));
            }
        }
        if let Some(coupon) = new.coupon {
            // El último uso de un cupón también se puede pelear.
            let fresh = catalog::coupon(&mut tx, &coupon.code).await?;
            fresh.discount(new.totals.subtotal_cents, crate::domain::calendar::now().date())?;
        }
        let code = random_code();
        let (status, payment) = match new.method {
            Method::Entrega => ("confirmado", "al_recibir"),
            Method::Transferencia => ("pendiente", "por_verificar"),
            _ => ("pendiente", "pendiente"),
        };
        let sql = "INSERT INTO orders (code, user_id, name, email, phone, delivery_id, address, city, notes, subtotal_cents, \
            discount_cents, shipping_cents, total_cents, coupon_id, status, method, payment, hold_until, created_at) \
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let id = sqlx::query(sql)
            .bind(&code)
            .bind(new.user_id)
            .bind(new.name)
            .bind(new.email)
            .bind(new.phone)
            .bind(new.delivery_id)
            .bind(new.address)
            .bind(new.city)
            .bind(new.notes)
            .bind(new.totals.subtotal_cents)
            .bind(new.totals.discount_cents)
            .bind(new.totals.shipping_cents)
            .bind(new.totals.total_cents)
            .bind(new.coupon.map(|coupon| coupon.id))
            .bind(status)
            .bind(new.method.name())
            .bind(payment)
            .bind(new.hold.map_or(0, |seconds| now() + seconds))
            .bind(now())
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
        for item in &new.items {
            let sql = "INSERT INTO order_items (order_id, variant_id, name, color, size, image, initials, quantity, unit_cents) \
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
            sqlx::query(sql)
                .bind(id)
                .bind(item.variant_id)
                .bind(&item.name)
                .bind(&item.color)
                .bind(&item.size)
                .bind(&item.image)
                .bind(&item.initials)
                .bind(item.quantity)
                .bind(item.unit_cents)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        self.order(&code).await
    }

    pub async fn order(&self, code: &str) -> Result<Order, StoreError> {
        Ok(sqlx::query_as(&format!("{ORDER} WHERE o.code = ?")).bind(code).fetch_one(&self.pool).await?)
    }

    pub async fn order_by_id(&self, id: i64) -> Result<Order, StoreError> {
        Ok(sqlx::query_as(&format!("{ORDER} WHERE o.id = ?")).bind(id).fetch_one(&self.pool).await?)
    }

    pub async fn items(&self, order: i64) -> Result<Vec<OrderItem>, StoreError> {
        let sql = "SELECT variant_id, name, color, size, image, initials, quantity, unit_cents FROM order_items \
            WHERE order_id = ? ORDER BY id";
        Ok(sqlx::query_as(sql).bind(order).fetch_all(&self.pool).await?)
    }

    pub async fn orders_of(&self, user: i64) -> Result<Vec<Order>, StoreError> {
        let sql = format!("{ORDER} WHERE o.user_id = ? ORDER BY o.id DESC LIMIT 60");
        Ok(sqlx::query_as(&sql).bind(user).fetch_all(&self.pool).await?)
    }

    /// Los pedidos en un estado. `abiertos`: todo lo que falta entregar.
    pub async fn orders_in(&self, status: &str) -> Result<Vec<Order>, StoreError> {
        let filter = if status == "abiertos" {
            "o.status IN ('pendiente', 'confirmado', 'preparando', 'enviado') AND ?1 <> ''"
        } else {
            "o.status = ?1"
        };
        let sql = format!("{ORDER} WHERE {filter} ORDER BY o.id DESC LIMIT 120");
        Ok(sqlx::query_as(&sql).bind(status).fetch_all(&self.pool).await?)
    }

    pub async fn search_orders(&self, text: &str) -> Result<Vec<Order>, StoreError> {
        let sql = format!(
            "{ORDER} WHERE o.code = upper(?1) OR o.name LIKE ?2 ESCAPE '\\' OR o.email LIKE ?2 ESCAPE '\\' \
             OR o.phone LIKE ?2 ESCAPE '\\' ORDER BY o.id DESC LIMIT {MAX_FOUND}"
        );
        Ok(sqlx::query_as(&sql).bind(text).bind(like(text)).fetch_all(&self.pool).await?)
    }

    pub async fn customers(&self, text: &str) -> Result<Vec<Customer>, StoreError> {
        let sql = format!(
            "SELECT max(name) AS name, lower(email) AS email, max(phone) AS phone, count(*) AS orders, \
             sum(CASE WHEN payment = 'pagado' THEN total_cents ELSE 0 END) AS spent_cents, max(created_at) AS last_at, \
             max(user_id IS NOT NULL) AS has_account FROM orders WHERE email <> '' AND \
             (name LIKE ?1 ESCAPE '\\' OR email LIKE ?1 ESCAPE '\\' OR phone LIKE ?1 ESCAPE '\\') \
             GROUP BY lower(email) ORDER BY last_at DESC LIMIT {MAX_FOUND}"
        );
        Ok(sqlx::query_as(&sql).bind(like(text)).fetch_all(&self.pool).await?)
    }

    /// Borra los datos personales de un cliente en lo que ya terminó.
    pub async fn erase_customer(&self, email: &str) -> Result<u64, StoreError> {
        let mut tx = self.pool.begin().await?;
        let sql = "UPDATE orders SET name = 'Datos borrados', email = '', phone = '', address = '', city = '', notes = '' \
            WHERE email = ? COLLATE NOCASE AND status IN ('entregado', 'cancelado')";
        let orders = sqlx::query(sql).bind(email).execute(&mut *tx).await?.rows_affected();
        let sql = "UPDATE appointments SET name = 'Datos borrados', email = '', phone = '', notes = '' \
            WHERE email = ? COLLATE NOCASE AND status <> 'confirmada'";
        let visits = sqlx::query(sql).bind(email).execute(&mut *tx).await?.rows_affected();
        tx.commit().await?;
        Ok(orders + visits)
    }

    /// Ventas cobradas desde un momento, sin lo que se devolvió.
    pub async fn sales_since(&self, moment: i64) -> Result<Sales, StoreError> {
        let sql = "SELECT count(*) AS orders, \
            coalesce(sum((SELECT sum(quantity) FROM order_items i WHERE i.order_id = o.id)), 0) AS pieces, \
            coalesce(sum(total_cents - (SELECT coalesce(sum(refunded_cents), 0) FROM payments p \
                WHERE p.order_id = o.id AND o.payment = 'devuelto_parte')), 0) AS cents \
            FROM orders o WHERE payment IN ('pagado', 'devuelto_parte') AND created_at >= ?";
        Ok(sqlx::query_as(sql).bind(moment).fetch_one(&self.pool).await?)
    }

    pub async fn running_low(&self) -> Result<Vec<Low>, StoreError> {
        let sql = "SELECT v.id, p.name, v.color, v.size, v.stock FROM variants v JOIN products p ON p.id = v.product_id \
            WHERE v.stock <= 2 AND v.visible = 1 AND p.visible = 1 ORDER BY v.stock, p.position, v.position LIMIT 40";
        Ok(sqlx::query_as(sql).fetch_all(&self.pool).await?)
    }

    /// Cambia el estado solo si el cambio tiene sentido.
    pub async fn move_order(&self, code: &str, status: &str) -> Result<Order, StoreError> {
        let from = match status {
            "preparando" => "'confirmado', 'enviado'",
            "enviado" => "'confirmado', 'preparando'",
            "entregado" => "'confirmado', 'preparando', 'enviado'",
            _ => return Err(StoreError::NotFound),
        };
        // Lo que se paga al recibir queda pagado cuando se entrega.
        let sql = format!(
            "UPDATE orders SET status = ?1, payment = CASE WHEN ?1 = 'entregado' AND payment = 'al_recibir' THEN 'pagado' \
             ELSE payment END WHERE code = ?2 AND status IN ({from})"
        );
        let result = sqlx::query(&sql).bind(status).bind(code).execute(&self.pool).await?;
        if result.rows_affected() == 0 { Err(StoreError::NotFound) } else { self.order(code).await }
    }

    /// Cancela y devuelve las prendas a su lugar. El equipo puede cancelar
    /// también lo que ya se está preparando.
    pub async fn cancel_order(&self, code: &str, by_house: bool) -> Result<Order, StoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let from = if by_house { "'pendiente', 'confirmado', 'preparando'" } else { "'pendiente', 'confirmado'" };
        let sql = format!(
            "UPDATE orders SET status = 'cancelado', hold_until = 0 WHERE code = ? AND status IN ({from}) RETURNING id"
        );
        let id: Option<i64> = sqlx::query_scalar(&sql).bind(code).fetch_optional(&mut *tx).await?;
        restock(&mut tx, id.ok_or(StoreError::NotFound)?).await?;
        tx.commit().await?;
        self.order(code).await
    }

    /// Los que se acabaron de guardar sin que llegara el pago.
    pub async fn expired(&self) -> Result<Vec<Order>, StoreError> {
        let sql = format!("{ORDER} WHERE o.status = 'pendiente' AND o.hold_until BETWEEN 1 AND ? LIMIT 50");
        Ok(sqlx::query_as(&sql).bind(now()).fetch_all(&self.pool).await?)
    }

    /// Deja un pedido con el plazo vencido. Lo usan las pruebas.
    #[doc(hidden)]
    pub async fn expire_now(&self, code: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE orders SET hold_until = 1 WHERE code = ?").bind(code).execute(&self.pool).await?;
        Ok(())
    }

    /// Pasa a otra forma de pago un pedido que todavía no se paga.
    pub async fn change_method(&self, code: &str, method: Method, hold: Option<i64>) -> Result<Order, StoreError> {
        let (status, payment) = match method {
            Method::Entrega => ("confirmado", "al_recibir"),
            Method::Transferencia => ("pendiente", "por_verificar"),
            _ => ("pendiente", "pendiente"),
        };
        // Entre las formas en línea se conserva el plazo: cambiar de una a otra no regala tiempo.
        let sql = "UPDATE orders SET method = ?, status = ?, payment = ?, \
            hold_until = CASE WHEN ?4 THEN hold_until ELSE ?5 END WHERE code = ?6 AND status = 'pendiente' AND payment = 'pendiente'";
        let result = sqlx::query(sql)
            .bind(method.name())
            .bind(status)
            .bind(payment)
            .bind(method.is_online())
            .bind(hold.map_or(0, |seconds| now() + seconds))
            .bind(code)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 { Err(StoreError::NotFound) } else { self.order(code).await }
    }

    pub async fn confirm_transfer(&self, code: &str) -> Result<Order, StoreError> {
        let sql = "UPDATE orders SET payment = 'pagado', status = 'confirmado', hold_until = 0 \
            WHERE code = ? AND payment = 'por_verificar' AND status = 'pendiente'";
        let result = sqlx::query(sql).bind(code).execute(&self.pool).await?;
        if result.rows_affected() == 0 { Err(StoreError::NotFound) } else { self.order(code).await }
    }

    pub async fn set_payment(&self, code: &str, payment: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE orders SET payment = ? WHERE code = ?")
            .bind(payment)
            .bind(code)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Lo que se devolvió a mano, fuera de la pasarela.
    pub async fn mark_returned(&self, code: &str) -> Result<(), StoreError> {
        let sql = "UPDATE orders SET payment = 'devuelto' WHERE code = ? AND payment = 'por_devolver'";
        let result = sqlx::query(sql).bind(code).execute(&self.pool).await?;
        if result.rows_affected() == 0 { Err(StoreError::NotFound) } else { Ok(()) }
    }

    pub async fn payments(&self, order: i64) -> Result<Vec<Payment>, StoreError> {
        Ok(sqlx::query_as(&format!("{PAYMENT} WHERE order_id = ? ORDER BY id"))
            .bind(order)
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn payment(&self, provider: &str, reference: &str) -> Result<Payment, StoreError> {
        let sql = format!("{PAYMENT} WHERE provider = ? AND reference = ?");
        Ok(sqlx::query_as(&sql).bind(provider).bind(reference).fetch_one(&self.pool).await?)
    }

    pub async fn add_payment(&self, order: &Order, provider: &str, reference: &str) -> Result<(), StoreError> {
        let sql = "INSERT INTO payments (order_id, provider, reference, status, amount_cents, created_at) \
            VALUES (?, ?, ?, 'abierto', ?, ?) ON CONFLICT (provider, reference) DO NOTHING";
        sqlx::query(sql)
            .bind(order.id)
            .bind(provider)
            .bind(reference)
            .bind(order.total_cents)
            .bind(now())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Cierra un cobro que no llegó a pagarse. Un cobro ya hecho no se toca.
    pub async fn close_payment(&self, id: i64, status: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE payments SET status = ? WHERE id = ? AND status IN ('abierto', 'rechazado')")
            .bind(status)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Anota un pago una sola vez, venga del aviso, del regreso o de una consulta.
    pub async fn settle(&self, provider: &str, reference: &str, charge: &str) -> Result<Settled, StoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let sql = "UPDATE payments SET status = 'cobrado', charge = ? WHERE provider = ? AND reference = ? \
            AND status <> 'cobrado' RETURNING order_id";
        let order: Option<i64> =
            sqlx::query_scalar(sql).bind(charge).bind(provider).bind(reference).fetch_optional(&mut *tx).await?;
        let Some(order) = order else { return Ok(Settled::Nothing) };
        let sql = "UPDATE orders SET status = 'confirmado', payment = 'pagado', hold_until = 0 \
            WHERE id = ? AND status = 'pendiente' AND payment = 'pendiente' RETURNING code";
        let paid: Option<String> = sqlx::query_scalar(sql).bind(order).fetch_optional(&mut *tx).await?;
        let code: String = match &paid {
            Some(code) => code.clone(),
            None => sqlx::query_scalar("SELECT code FROM orders WHERE id = ?").bind(order).fetch_one(&mut *tx).await?,
        };
        tx.commit().await?;
        let order = self.order(&code).await?;
        if paid.is_some() {
            return Ok(Settled::Paid(order));
        }
        Ok(Settled::Unwanted(self.payment(provider, reference).await?, order))
    }

    /// Anota lo devuelto. `total` es lo acumulado: así un aviso repetido no suma dos veces.
    pub async fn refunded(&self, payment: i64, total: i64) -> Result<(), StoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("UPDATE payments SET refunded_cents = max(refunded_cents, min(?, amount_cents)) WHERE id = ?")
            .bind(total)
            .bind(payment)
            .execute(&mut *tx)
            .await?;
        // Un cobro de más se devuelve entero sin tocar el pedido, que sigue pagado con el otro.
        let sql = "UPDATE orders SET payment = CASE \
            WHEN (SELECT sum(amount_cents - refunded_cents) FROM payments WHERE order_id = orders.id AND status = 'cobrado') <= 0 \
            THEN 'devuelto' \
            WHEN (SELECT sum(amount_cents - refunded_cents) FROM payments WHERE order_id = orders.id AND status = 'cobrado') < total_cents \
            THEN 'devuelto_parte' ELSE payment END WHERE id = (SELECT order_id FROM payments WHERE id = ?)";
        sqlx::query(sql).bind(payment).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Si un aviso llega por primera vez.
    pub async fn is_new_event(&self, event: &str) -> Result<bool, StoreError> {
        let sql = "INSERT INTO payment_events (id, received_at) VALUES (?, ?) ON CONFLICT DO NOTHING";
        Ok(sqlx::query(sql).bind(event).bind(now()).execute(&self.pool).await?.rows_affected() == 1)
    }

    /// Un aviso que no se pudo atender: se olvida para aceptarlo cuando la pasarela lo repita.
    pub async fn forget_event(&self, event: &str) -> Result<(), StoreError> {
        sqlx::query("DELETE FROM payment_events WHERE id = ?").bind(event).execute(&self.pool).await?;
        Ok(())
    }
}

async fn restock(connection: &mut SqliteConnection, order: i64) -> Result<(), StoreError> {
    let sql = "UPDATE variants SET stock = stock + (SELECT sum(quantity) FROM order_items WHERE order_id = ?1 AND variant_id = variants.id) \
        WHERE id IN (SELECT variant_id FROM order_items WHERE order_id = ?1)";
    sqlx::query(sql).bind(order).execute(connection).await?;
    Ok(())
}
