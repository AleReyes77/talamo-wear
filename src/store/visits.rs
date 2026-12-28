//! Citas en el taller.

use std::collections::HashMap;

use jiff::civil::Date;
use serde::Serialize;
use sqlx::{Row, sqlite::SqliteRow};

use super::{Store, StoreError, now, parse_date, random_code};
use crate::domain::calendar::{Busy, ROOMS, peak};

const VISIT: &str = "SELECT a.id, a.code, a.user_id, a.date, a.start_min, a.end_min, a.name, a.email, a.phone, a.notes, a.status, \
    s.name AS service, s.price_cents FROM appointments a JOIN services s ON s.id = a.service_id";

#[derive(Debug, Clone, Serialize)]
pub struct Appointment {
    pub code: String,
    pub date: Date,
    pub start: i64,
    pub end: i64,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub notes: String,
    pub status: String,
    pub service: String,
    pub price_cents: i64,
}

impl Appointment {
    pub fn can_be_cancelled(&self) -> bool {
        self.status == "confirmada" && self.date >= crate::domain::calendar::now().date()
    }
}

#[derive(Debug)]
pub struct NewVisit<'a> {
    pub user_id: Option<i64>,
    pub service_id: i64,
    pub date: Date,
    pub start: i64,
    pub end: i64,
    pub name: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
    pub notes: &'a str,
}

impl Store {
    pub async fn closures(&self) -> Result<Vec<Date>, StoreError> {
        let dates: Vec<String> = sqlx::query_scalar("SELECT date FROM closures").fetch_all(&self.pool).await?;
        dates.iter().map(|date| parse_date(date)).collect()
    }

    /// Citas apartadas entre dos fechas, por día.
    pub async fn busy(&self, from: Date, to: Date) -> Result<HashMap<Date, Vec<Busy>>, StoreError> {
        let sql =
            "SELECT date, start_min, end_min FROM appointments WHERE date BETWEEN ? AND ? AND status <> 'cancelada'";
        let rows = sqlx::query(sql).bind(from.to_string()).bind(to.to_string()).fetch_all(&self.pool).await?;
        let mut days: HashMap<_, Vec<Busy>> = HashMap::new();
        for row in rows {
            days.entry(parse_date(row.get("date"))?).or_default().push((row.get("start_min"), row.get("end_min")));
        }
        Ok(days)
    }

    /// Aparta la cita si todavía queda un probador a esa hora.
    pub async fn book(&self, new: &NewVisit<'_>) -> Result<Appointment, StoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let date = new.date.to_string();
        let closed: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM closures WHERE date = ?)")
            .bind(&date)
            .fetch_one(&mut *tx)
            .await?;
        if closed {
            return Err(StoreError::Closed);
        }
        let sql = "SELECT start_min, end_min FROM appointments WHERE date = ? AND status <> 'cancelada'";
        let busy: Vec<Busy> = sqlx::query_as(sql).bind(&date).fetch_all(&mut *tx).await?;
        if i64::try_from(peak(&busy, new.start, new.end)).unwrap_or(i64::MAX) >= ROOMS {
            return Err(StoreError::Full);
        }
        let code = random_code();
        let sql = "INSERT INTO appointments (code, user_id, service_id, date, start_min, end_min, name, email, phone, notes, created_at) \
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        sqlx::query(sql)
            .bind(&code)
            .bind(new.user_id)
            .bind(new.service_id)
            .bind(&date)
            .bind(new.start)
            .bind(new.end)
            .bind(new.name)
            .bind(new.email)
            .bind(new.phone)
            .bind(new.notes)
            .bind(now())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.appointment(&code).await
    }

    pub async fn appointment(&self, code: &str) -> Result<Appointment, StoreError> {
        read(&sqlx::query(&format!("{VISIT} WHERE a.code = ?")).bind(code).fetch_one(&self.pool).await?)
    }

    pub async fn appointments_of(&self, user: i64) -> Result<Vec<Appointment>, StoreError> {
        let sql = format!("{VISIT} WHERE a.user_id = ? ORDER BY a.date DESC, a.start_min LIMIT 40");
        sqlx::query(&sql).bind(user).fetch_all(&self.pool).await?.iter().map(read).collect()
    }

    pub async fn appointments_from(&self, date: Date) -> Result<Vec<Appointment>, StoreError> {
        let sql =
            format!("{VISIT} WHERE a.date >= ? AND a.status <> 'cancelada' ORDER BY a.date, a.start_min LIMIT 80");
        sqlx::query(&sql).bind(date.to_string()).fetch_all(&self.pool).await?.iter().map(read).collect()
    }

    pub async fn move_appointment(&self, code: &str, status: &str) -> Result<Appointment, StoreError> {
        if !matches!(status, "atendida" | "no_vino" | "cancelada") {
            return Err(StoreError::NotFound);
        }
        let result = sqlx::query("UPDATE appointments SET status = ? WHERE code = ? AND status = 'confirmada'")
            .bind(status)
            .bind(code)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 { Err(StoreError::NotFound) } else { self.appointment(code).await }
    }
}

fn read(row: &SqliteRow) -> Result<Appointment, StoreError> {
    Ok(Appointment {
        code: row.get("code"),
        date: parse_date(row.get("date"))?,
        start: row.get("start_min"),
        end: row.get("end_min"),
        name: row.get("name"),
        email: row.get("email"),
        phone: row.get("phone"),
        notes: row.get("notes"),
        status: row.get("status"),
        service: row.get("service"),
        price_cents: row.get("price_cents"),
    })
}
