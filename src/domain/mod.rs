//! Reglas de la casa, sin base de datos ni HTTP.

pub mod bag;
pub mod calendar;
pub mod money;
pub mod pricing;
pub mod requests;

use serde::Serialize;

/// Un campo que hay que corregir y qué escribir en él.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub field: &'static str,
    pub message: String,
}

/// Datos que no se pueden aceptar todavía.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Revisa los datos marcados.")]
pub struct Rejection(pub Vec<FieldError>);

/// Junta los errores de un formulario para mostrarlos todos a la vez.
#[derive(Debug, Default)]
pub struct Checks(Vec<FieldError>);

impl Checks {
    pub fn require(&mut self, ok: bool, field: &'static str, message: &str) {
        if !ok {
            self.0.push(FieldError { field, message: message.to_owned() });
        }
    }

    pub fn finish(self) -> Result<(), Rejection> {
        if self.0.is_empty() { Ok(()) } else { Err(Rejection(self.0)) }
    }
}

/// Lo justo para descartar errores de dedo; la prueba real es que llegue el correo.
pub fn is_email(value: &str) -> bool {
    let Some((user, domain)) = value.rsplit_once('@') else { return false };
    value.len() <= 120
        && !user.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && value.chars().all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, ',' | '<' | '>' | '"'))
}

/// Un teléfono con entre 8 y 15 dígitos, como permite la norma internacional.
pub fn is_phone(value: &str) -> bool {
    let digits = value.chars().filter(char::is_ascii_digit).count();
    (8..=15).contains(&digits) && value.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '(' | ')'))
}

/// Quita espacios repetidos y caracteres de control; los saltos de línea quedan como espacio.
pub fn tidy(value: &str) -> String {
    value
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails_and_phones() {
        assert!(is_email("ana@correo.com"));
        for bad in
            ["ana", "ana@", "@correo.com", "ana@correo", "a b@correo.com", "ana@correo.com\r\nBcc: x@y.z", "ana@.com"]
        {
            assert!(!is_email(bad), "{bad}");
        }
        assert!(is_phone("+505 8888 0000"));
        assert!(!is_phone("1234"));
        assert!(!is_phone("8888 0000 ext 2"));
    }

    #[test]
    fn tidy_keeps_words_and_drops_control_characters() {
        assert_eq!(tidy("  Ana \r\n María\u{0} "), "Ana María");
    }
}
