//! Lo que llega de los formularios de compra y de citas, ya revisado.

use jiff::civil::Date;
use serde::Deserialize;

use super::{Checks, Rejection, bag, is_email, is_phone, tidy};

/// Cómo se paga. Cada nombre es también el que se guarda en la base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    /// Tarjeta, Apple Pay o Google Pay, con Stripe.
    Tarjeta,
    Paypal,
    /// Simulador para desarrollo: no mueve dinero.
    Prueba,
    Transferencia,
    /// Se paga al recoger o al recibir.
    Entrega,
}

impl Method {
    pub const ALL: [Self; 5] = [Self::Tarjeta, Self::Paypal, Self::Prueba, Self::Transferencia, Self::Entrega];

    pub fn name(self) -> &'static str {
        match self {
            Self::Tarjeta => "tarjeta",
            Self::Paypal => "paypal",
            Self::Prueba => "prueba",
            Self::Transferencia => "transferencia",
            Self::Entrega => "entrega",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.name() == name)
    }

    /// Se cobra en el momento: las prendas se guardan solo mientras se paga.
    pub fn is_online(self) -> bool {
        matches!(self, Self::Tarjeta | Self::Paypal | Self::Prueba)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Purchase {
    pub items: Vec<bag::Item>,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub delivery: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub city: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub coupon: String,
    pub method: Method,
    #[serde(default)]
    pub accept: bool,
    /// El total que la persona vio. Si ya no es ese, se le pregunta otra vez.
    pub seen_cents: i64,
    /// Trampa para programas: nadie ve este campo.
    #[serde(default)]
    pub website: String,
}

impl Purchase {
    pub fn check(mut self) -> Result<Self, Rejection> {
        for text in
            [&mut self.name, &mut self.phone, &mut self.address, &mut self.city, &mut self.notes, &mut self.coupon]
        {
            *text = tidy(text);
        }
        self.email = self.email.trim().to_owned();
        self.items = bag::tidy_items(self.items);
        let mut checks = Checks::default();
        checks.require(!self.items.is_empty(), "items", "Tu bolsa está vacía.");
        checks.require((2..=80).contains(&self.name.chars().count()), "name", "Escribe tu nombre.");
        checks.require(is_email(&self.email), "email", "Escribe un correo válido, como ana@correo.com.");
        checks.require(is_phone(&self.phone), "phone", "Escribe un teléfono con al menos 8 números.");
        checks.require(self.address.chars().count() <= 200, "address", "Usa 200 letras o menos.");
        checks.require(self.city.chars().count() <= 80, "city", "Usa 80 letras o menos.");
        checks.require(self.notes.chars().count() <= 400, "notes", "Usa 400 letras o menos.");
        checks.require(self.accept, "accept", "Acepta las condiciones para hacer el pedido.");
        checks.finish()?;
        Ok(self)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Visit {
    pub service: String,
    pub date: Date,
    pub time: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub accept: bool,
    #[serde(default)]
    pub website: String,
}

impl Visit {
    pub fn check(mut self) -> Result<Self, Rejection> {
        for text in [&mut self.name, &mut self.phone, &mut self.notes] {
            *text = tidy(text);
        }
        self.email = self.email.trim().to_owned();
        let mut checks = Checks::default();
        checks.require((2..=80).contains(&self.name.chars().count()), "name", "Escribe tu nombre.");
        checks.require(is_email(&self.email), "email", "Escribe un correo válido, como ana@correo.com.");
        checks.require(is_phone(&self.phone), "phone", "Escribe un teléfono con al menos 8 números.");
        checks.require(self.notes.chars().count() <= 400, "notes", "Usa 400 letras o menos.");
        checks.require(self.accept, "accept", "Acepta que guardemos tus datos para la cita.");
        checks.finish()?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_purchase_is_tidied_and_checked() {
        let body = r#"{"items":[{"variant":1,"quantity":1}],"name":" Ana   Ríos ","email":"ana@correo.com","phone":"8888 0000",
            "delivery":"taller","method":"entrega","accept":true,"seen_cents":7800}"#;
        let purchase: Purchase = serde_json::from_str(body).expect("formulario");
        assert_eq!(purchase.clone().check().expect("válido").name, "Ana Ríos");
        let Rejection(problems) = Purchase { email: "ana".into(), accept: false, items: Vec::new(), ..purchase }
            .check()
            .expect_err("errores");
        let fields: Vec<_> = problems.iter().map(|problem| problem.field).collect();
        assert_eq!(fields, ["items", "email", "accept"]);
    }

    #[test]
    fn methods_have_one_name_each() {
        for method in Method::ALL {
            assert_eq!(Method::from_name(method.name()), Some(method));
        }
        assert_eq!(Method::from_name("cripto"), None);
    }
}
