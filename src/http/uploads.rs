//! Fotos y videos que se suben desde el panel.

use std::path::Path;

use axum::extract::multipart::Field;
use tokio::{fs, io::AsyncWriteExt};

use super::error::AppError;
use crate::services::passwords::new_token;

pub const MAX_BYTES: usize = 40 * 1024 * 1024;

/// Tipo y extensión según los primeros bytes. El nombre del archivo y lo que
/// dice el navegador no se creen.
fn sniff(start: &[u8]) -> Option<(&'static str, &'static str)> {
    let brand = start.get(4..12);
    if start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WEBP") {
        Some(("foto", "webp"))
    } else if start.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("foto", "jpg"))
    } else if start.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("foto", "png"))
    } else if matches!(brand, Some(b"ftypavif")) {
        Some(("foto", "avif"))
    } else if matches!(
        brand,
        Some(b"ftypisom" | b"ftypiso5" | b"ftypiso6" | b"ftypmp41" | b"ftypmp42" | b"ftypavc1" | b"ftypM4V ")
    ) {
        Some(("video", "mp4"))
    } else if start.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        Some(("video", "webm"))
    } else {
        None
    }
}

/// Guarda el archivo con un nombre al azar. Devuelve su tipo y su nombre.
pub async fn save(mut field: Field<'_>, folder: &Path) -> Result<(&'static str, String), AppError> {
    let unreadable = |_| AppError::Invalid("El archivo no llegó completo. Intenta subirlo de nuevo.".into());
    let mut start = Vec::new();
    while start.len() < 16 {
        match field.chunk().await.map_err(unreadable)? {
            Some(chunk) => start.extend_from_slice(&chunk),
            None => break,
        }
    }
    let (kind, extension) = sniff(&start)
        .ok_or_else(|| AppError::Invalid("Sube una foto (WebP, AVIF, JPG o PNG) o un video (MP4 o WebM).".into()))?;
    let name = format!("{}.{extension}", &new_token()[..24]);
    let path = folder.join(&name);
    let result = async {
        let mut file = fs::File::create(&path).await.map_err(anyhow::Error::from)?;
        let mut size = start.len();
        file.write_all(&start).await.map_err(anyhow::Error::from)?;
        while let Some(chunk) = field.chunk().await.map_err(unreadable)? {
            size += chunk.len();
            if size > MAX_BYTES {
                return Err(AppError::Invalid("El archivo pesa más de 40 MB.".into()));
            }
            file.write_all(&chunk).await.map_err(anyhow::Error::from)?;
        }
        file.flush().await.map_err(anyhow::Error::from)?;
        Ok(())
    }
    .await;
    if let Err(error) = result {
        discard(folder, &name).await;
        return Err(error);
    }
    Ok((kind, name))
}

/// Borra un archivo subido. El nombre sale de la base, pero igual se revisa.
pub async fn discard(folder: &Path, name: &str) {
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return;
    }
    if let Err(error) = fs::remove_file(folder.join(name)).await {
        tracing::warn!(%error, name, "no se pudo borrar un archivo subido");
    }
}

#[cfg(test)]
mod tests {
    use super::sniff;

    #[test]
    fn the_content_decides_the_type() {
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some(("foto", "webp")));
        assert_eq!(sniff(b"\0\0\0\x20ftypisom\0\0"), Some(("video", "mp4")));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
        assert_eq!(sniff(b"<!doctype html><script>"), None);
        assert_eq!(sniff(b""), None);
    }
}
