//! Correos de confirmación. Se guardan primero y se envían aparte: comprar no
//! espera al servidor de correo, y si este falla se vuelve a intentar.

use std::time::Duration;

use anyhow::Context;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
};

use crate::{
    config::Config,
    domain::{
        calendar::{clock, long_date},
        money::dollars,
    },
    store::{Appointment, Order, OrderItem, Queued, Store},
};

pub struct Postman {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl Postman {
    pub fn new(url: &str, from: &str) -> anyhow::Result<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::from_url(url)
            .context("SMTP_URL no es válida")?
            .timeout(Some(Duration::from_secs(20)))
            .build();
        Ok(Self { transport, from: from.parse().context("MAIL_FROM no es válido")? })
    }

    /// Revisa cada pocos segundos si hay correos por salir.
    pub async fn deliver_forever(self, store: Store) {
        let mut pause = tokio::time::interval(Duration::from_secs(10));
        loop {
            pause.tick().await;
            match store.due_letters().await {
                Ok(letters) => {
                    for letter in letters {
                        self.deliver(&store, &letter).await;
                    }
                }
                Err(error) => tracing::error!(%error, "no se pudieron leer los correos por enviar"),
            }
        }
    }

    async fn deliver(&self, store: &Store, letter: &Queued) {
        let sent = match self.message(letter) {
            Ok(message) => self.transport.send(message).await.map(|_| ()).map_err(anyhow::Error::from),
            Err(error) => Err(error),
        };
        let saved = match sent {
            Ok(()) => store.letter_sent(letter.id).await,
            Err(error) => {
                tracing::warn!(
                    error = format!("{error:#}"),
                    id = letter.id,
                    "un correo no salió; se intentará de nuevo"
                );
                store.letter_failed(letter).await
            }
        };
        if let Err(error) = saved {
            tracing::error!(%error, id = letter.id, "no se pudo anotar el resultado de un correo");
        }
    }

    fn message(&self, letter: &Queued) -> anyhow::Result<Message> {
        Ok(Message::builder()
            .from(self.from.clone())
            .to(letter.recipient.parse()?)
            .subject(&letter.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(letter.body.clone())?)
    }
}

/// Un correo por escribir.
#[derive(Debug, PartialEq, Eq)]
pub struct Letter {
    pub subject: String,
    pub body: String,
}

fn first_name(name: &str) -> &str {
    name.split(' ').next().unwrap_or_default()
}

/// Lo que hay que contarle a quien compró, según cómo esté su pedido.
pub fn about_order(order: &Order, items: &[OrderItem], config: &Config) -> Letter {
    let pickup = order.address.is_empty();
    let (subject, news) = match (order.status.as_str(), order.payment.as_str()) {
        ("cancelado", "devuelto") => {
            ("Cancelamos tu pedido", "Devolvimos el pago completo. El banco puede tardar unos días en mostrarlo.")
        }
        ("cancelado", "por_devolver") => {
            ("Cancelamos tu pedido", "Vamos a devolverte el pago y te escribiremos en cuanto salga.")
        }
        ("cancelado", _) => ("Cancelamos tu pedido", "No se cobró nada y las prendas volvieron a la tienda."),
        ("pendiente", "por_verificar") => (
            "Guardamos tus prendas 48 horas",
            "Haz la transferencia con el código del pedido como referencia. En cuanto la veamos, empezamos a preparar todo.",
        ),
        ("enviado", _) if pickup => ("Tu pedido te espera en el taller", "Ya puedes pasar a recogerlo."),
        ("enviado", _) => ("Tu pedido va en camino", "Salió hoy del taller."),
        (_, "al_recibir") => ("Tu pedido está confirmado", "Lo pagas cuando lo tengas en las manos."),
        _ => ("Tu pedido está confirmado", "Recibimos tu pago. Te escribiremos cuando esté listo."),
    };
    let mut lines = vec![format!("Hola, {}.", first_name(&order.name)), String::new(), news.to_owned(), String::new()];
    for item in items {
        let initials = if item.initials.is_empty() { String::new() } else { format!(", bordado {}", item.initials) };
        lines.push(format!("{} × {}, {}, talla {}{initials}", item.quantity, item.name, item.color, item.size));
    }
    lines.extend([format!("{}: {}", order.delivery, if pickup { "sin costo" } else { &order.address })]);
    lines.push(format!("Total: {}", dollars(order.total_cents)));
    if order.payment == "por_verificar" {
        lines.push(String::new());
        lines.extend(config.bank_details.iter().cloned());
    }
    lines.extend([
        String::new(),
        format!("Código: {}", order.code),
        format!("{}/pedido/{}", config.base_url, order.code),
        String::new(),
        "Tálamo Wear".to_owned(),
    ]);
    Letter { subject: format!("{subject} ({})", order.code), body: lines.join("\n") }
}

pub fn about_visit(visit: &Appointment, base_url: &str) -> Letter {
    let when = format!("{} a las {}", long_date(visit.date), clock(visit.start));
    let name = first_name(&visit.name);
    if visit.status == "cancelada" {
        let body = format!("Hola, {name}.\n\nTu cita del {when} quedó cancelada.\n\nTálamo Wear");
        return Letter { subject: "Cancelamos tu cita en Tálamo Wear".into(), body };
    }
    let body = format!(
        "Hola, {name}.\n\nTe esperamos el {when}.\n\n{}\nCódigo: {}\n\nVer, guardar en tu calendario o cancelar:\n\
         {base_url}/cita/{}\n\nTálamo Wear",
        visit.service, visit.code, visit.code
    );
    Letter { subject: format!("Tu cita en Tálamo Wear: {when}"), body }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_visit_letter_has_what_matters() {
        let visit = Appointment {
            code: "ABCDEFGHJ".into(),
            date: jiff::civil::date(2027, 1, 8),
            start: 600,
            end: 660,
            name: "Ana Ríos".into(),
            email: "ana@correo.com".into(),
            phone: String::new(),
            notes: String::new(),
            status: "confirmada".into(),
            service: "Prueba a solas".into(),
            price_cents: 0,
        };
        let letter = about_visit(&visit, "https://talamo.test");
        assert_eq!(letter.subject, "Tu cita en Tálamo Wear: viernes 8 de enero a las 10:00");
        for part in ["Hola, Ana.", "Prueba a solas", "https://talamo.test/cita/ABCDEFGHJ"] {
            assert!(letter.body.contains(part), "falta «{part}»");
        }
        let cancelled = Appointment { status: "cancelada".into(), ..visit };
        assert!(about_visit(&cancelled, "").body.contains("quedó cancelada"));
    }
}
