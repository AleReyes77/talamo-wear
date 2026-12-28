//! Claves e identificadores de sesión.

use std::sync::LazyLock;

use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use rand::RngCore;
use sha2::{Digest, Sha256};

/// Huella de relleno, con el mismo costo que las de verdad.
static DECOY: LazyLock<String> = LazyLock::new(|| compute(b"relleno").unwrap_or_default());

fn compute(password: &[u8]) -> Result<String, argon2::password_hash::Error> {
    Ok(Argon2::default().hash_password(password, &SaltString::generate(&mut OsRng))?.to_string())
}

/// Calcula la huella en otro hilo: tarda a propósito y no debe frenar al resto.
pub async fn hash(password: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || compute(password.as_bytes()))
        .await?
        .map_err(|error| anyhow::anyhow!("no se pudo proteger la clave: {error}"))
}

/// Compara una clave con su huella. Sin huella tarda lo mismo: así la
/// respuesta no revela si un correo tiene cuenta.
pub async fn verify(password: String, hash: Option<String>) -> bool {
    let known = hash.is_some();
    let check = move || {
        let hash = hash.as_deref().unwrap_or(&DECOY);
        PasswordHash::new(hash)
            .is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
    };
    tokio::task::spawn_blocking(check).await.unwrap_or(false) && known
}

/// 256 bits al azar para la cookie.
pub fn new_token() -> String {
    let mut bytes = [0; 32];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Lo que se guarda en la base en lugar de la cookie.
pub fn fingerprint(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_right_password_opens() {
        let hash = hash("nueve capas de verdad".into()).await.expect("huella");
        assert!(verify("nueve capas de verdad".into(), Some(hash.clone())).await);
        assert!(!verify("ocho capas".into(), Some(hash)).await);
        assert!(!verify("cualquiera".into(), None).await);
    }

    #[test]
    fn tokens_do_not_repeat() {
        let token = new_token();
        assert_eq!(token.len(), 64);
        assert_ne!(token, new_token());
        assert_ne!(token, fingerprint(&token));
    }
}
