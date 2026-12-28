//! Lo que comparten las plantillas: el marco de la página y los filtros.

use super::AppState;
use crate::{config::Contact, domain::calendar, services::shop::Shop};

pub const ADDRESS: &str = "Calle La Calzada, Granada, Nicaragua";
pub const LATITUDE: f64 = 11.9299;
pub const LONGITUDE: f64 = -85.9508;

/// Lo que necesita `base.html` en cualquier página.
pub struct Shell {
    pub css: String,
    pub js: String,
    pub title: String,
    pub description: String,
    pub url: String,
    pub image: String,
    /// Nombre de la página para el navegador: decide qué partes se encienden.
    pub page: &'static str,
    /// Las páginas personales no deben aparecer en buscadores.
    pub indexed: bool,
    pub contact: Contact,
    /// `Abierto hasta las 22:00`, `Hoy cerramos`…
    pub today: String,
    /// Datos estructurados para buscadores, ya en JSON.
    pub structured: Option<String>,
}

impl Shell {
    pub fn new(state: &AppState, page: &'static str, path: &str, title: &str, description: &str) -> Self {
        let config = &state.shop.config;
        Self {
            css: state.assets.url("app.css"),
            js: state.assets.url("app.js"),
            title: title.to_owned(),
            description: description.to_owned(),
            url: format!("{}{path}", config.base_url),
            image: format!("{}/static/img/compartir.webp", config.base_url),
            page,
            indexed: true,
            contact: config.contact.clone(),
            today: today_line(),
            structured: None,
        }
    }

    pub fn private(mut self) -> Self {
        self.indexed = false;
        self
    }

    pub fn describing(mut self, structured: &serde_json::Value) -> Self {
        // Dentro de un <script>, un «<» podría cerrarlo antes de tiempo.
        self.structured = Some(structured.to_string().replace('<', "\\u003c"));
        self
    }

    /// Enlaces a redes que la tienda haya configurado.
    pub fn socials(&self) -> Vec<(&'static str, &str)> {
        [("Instagram", &self.contact.instagram), ("TikTok", &self.contact.tiktok), ("Facebook", &self.contact.facebook)]
            .into_iter()
            .filter(|(_, url)| url.starts_with("https://"))
            .map(|(name, url)| (name, url.as_str()))
            .collect()
    }
}

/// Cómo está el taller en este momento.
fn today_line() -> String {
    let (today, minute) = (Shop::today(), calendar::minute_of_day(&calendar::now()));
    match calendar::opening(today) {
        Some((open, _)) if minute < open => format!("Hoy abrimos a las {}", calendar::clock(open)),
        Some((_, close)) if minute < close => format!("Abierto hasta las {}", calendar::clock(close)),
        Some(_) => "Ya cerramos por hoy".into(),
        None => "Los domingos descansa el telar".into(),
    }
}

pub mod filters {
    //! Filtros que se usan dentro de las plantillas.
    #![allow(clippy::unnecessary_wraps, clippy::trivially_copy_pass_by_ref)]

    use askama::{Result, Values};

    use crate::domain::{calendar, money};

    pub fn usd(cents: &i64, _: &dyn Values) -> Result<String> {
        Ok(money::dollars(*cents))
    }

    pub fn hora(minute: &i64, _: &dyn Values) -> Result<String> {
        Ok(calendar::clock(*minute))
    }

    pub fn fecha(date: &jiff::civil::Date, _: &dyn Values) -> Result<String> {
        Ok(calendar::long_date(*date))
    }

    /// `2027-01-06` se lee `6 de enero`, venga como fecha o como texto.
    pub fn dia(date: impl std::fmt::Display, _: &dyn Values) -> Result<String> {
        let text = date.to_string();
        let parsed = text.parse::<jiff::civil::Date>();
        Ok(parsed.map_or(text, |date| format!("{} de {}", date.day(), calendar::month_name(date))))
    }

    /// `12345` se lee `de lunes a viernes` y `26`, `martes y sábado`.
    pub fn dias(weekdays: &str, _: &dyn Values) -> Result<String> {
        const NAMES: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
        let days: Vec<_> = weekdays.chars().filter_map(|day| (day.to_digit(10)? as usize).checked_sub(1)).collect();
        let name = |day: &usize| NAMES.get(*day).copied().unwrap_or_default();
        let in_a_row = days.windows(2).all(|pair| pair[1] == pair[0] + 1);
        Ok(match days.as_slice() {
            [] => String::new(),
            [only] => name(only).into(),
            [first, _, .., last] if in_a_row => format!("de {} a {}", name(first), name(last)),
            [start @ .., last] => {
                format!("{} y {}", start.iter().map(name).collect::<Vec<_>>().join(", "), name(last))
            }
        })
    }

    /// Cómo se llama un estado guardado.
    pub fn estado(value: &str, _: &dyn Values) -> Result<&'static str> {
        Ok(match value {
            "pendiente" => "Falta el pago",
            "confirmado" => "Confirmado",
            "preparando" => "En el taller",
            "enviado" => "En camino",
            "entregado" => "Entregado",
            "cancelado" => "Cancelado",
            "confirmada" => "Confirmada",
            "atendida" => "Atendida",
            "no_vino" => "No vino",
            "cancelada" => "Cancelada",
            "por_verificar" => "Transferencia por revisar",
            "al_recibir" => "Paga al recibir",
            "pagado" => "Pagado",
            "por_devolver" => "Falta devolver",
            "devuelto_parte" => "Devuelto en parte",
            "devuelto" => "Devuelto",
            "abierto" => "Sin terminar",
            "cobrado" => "Cobrado",
            "rechazado" => "Rechazado",
            "anulado" => "Anulado",
            _ => "Sin datos",
        })
    }

    /// Cómo se llama una forma de pago.
    pub fn forma(value: &str, _: &dyn Values) -> Result<&'static str> {
        Ok(match value {
            "tarjeta" | "stripe" => "Tarjeta",
            "paypal" => "PayPal",
            "prueba" => "Tarjeta de prueba",
            "transferencia" => "Transferencia",
            _ => "Al recibir",
        })
    }

    /// Un momento guardado, en hora del taller.
    pub fn momento(seconds: &i64, _: &dyn Values) -> Result<String> {
        let zone = calendar::now().time_zone().clone();
        let moment = jiff::Timestamp::from_second(*seconds).map(|moment| moment.to_zoned(zone));
        Ok(moment.map_or_else(
            |_| String::new(),
            |moment| {
                format!("{} de {}, {}", moment.day(), calendar::month_name(moment.date()), moment.strftime("%H:%M"))
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::filters;

    #[test]
    fn weekdays_read_like_a_sentence() {
        let read = |days: &str| filters::dias(days, &()).expect("días");
        assert_eq!(read("12345"), "de lunes a viernes");
        assert_eq!(read("246"), "martes, jueves y sábado");
        assert_eq!(read("6"), "sábado");
        assert_eq!(read(""), "");
    }
}
