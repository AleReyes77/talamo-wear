//! Datos estructurados y mapa del sitio para buscadores.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::view::{LATITUDE, LONGITUDE, Shell};
use crate::services::shop::{Piece, Shop};

/// Preguntas que se muestran en la portada y también se describen a los buscadores.
pub const FAQ: &[(&str, &str)] = &[
    (
        "¿Y si no me queda?",
        "Tienes treinta días para cambiar la talla. Si compraste en el taller o en Granada, pasamos a recogerla.",
    ),
    (
        "¿Cómo pago?",
        "Con tarjeta, Apple Pay, Google Pay o PayPal en este mismo sitio, por transferencia, o al recibir si estás en Granada.",
    ),
    (
        "¿Guardan los datos de mi tarjeta?",
        "No. La tarjeta se escribe en el recuadro de la pasarela de pago y nunca pasa por nuestro servidor.",
    ),
    (
        "¿La camisa añil destiñe?",
        "Sí, las primeras tres lavadas. El añil es un tinte natural: lávala sola y verás cómo se suaviza el color.",
    ),
    (
        "¿Cuánto tarda en llegar?",
        "Uno o dos días en Granada y de dos a cuatro en el resto del país. Si la recoges en el taller, está lista al día siguiente.",
    ),
    (
        "¿Puedo cancelar un pedido?",
        "Sí, desde la página de tu pedido hasta que empieza a prepararse. Si ya pagaste, el dinero vuelve solo.",
    ),
];

fn usd(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn store(base: &str, shell: &Shell, rating: Option<(f64, i64)>) -> Value {
    let hours = |days: &[&str], closes: &str| json!({ "@type": "OpeningHoursSpecification", "dayOfWeek": days, "opens": "09:00", "closes": closes });
    let mut store = json!({
        "@type": "ClothingStore",
        "@id": format!("{base}/#tienda"),
        "name": "Tálamo Wear",
        "url": format!("{base}/"),
        "description": shell.description,
        "slogan": "Ropa que se siente antes de verse",
        "image": [format!("{base}/static/img/compartir.webp")],
        "priceRange": "$78 a $380",
        "currenciesAccepted": "USD, NIO",
        "paymentAccepted": "Tarjeta, PayPal, transferencia, efectivo",
        "address": { "@type": "PostalAddress", "streetAddress": "Calle La Calzada", "addressLocality": "Granada", "addressCountry": "NI" },
        "geo": { "@type": "GeoCoordinates", "latitude": LATITUDE, "longitude": LONGITUDE },
        "openingHoursSpecification": [
            hours(&["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"], "18:00"),
            hours(&["Saturday"], "15:00"),
        ],
        "sameAs": shell.socials().iter().map(|(_, url)| *url).collect::<Vec<_>>(),
    });
    if !shell.contact.phone.is_empty() {
        store["telephone"] = json!(shell.contact.phone);
    }
    // Solo cuentan las opiniones de clientes: las de muestra no se declaran.
    if let Some((average, count)) = rating {
        store["aggregateRating"] =
            json!({ "@type": "AggregateRating", "ratingValue": format!("{average:.1}"), "reviewCount": count });
    }
    store
}

pub fn home(base: &str, shell: &Shell, rating: Option<(f64, i64)>) -> Value {
    let questions: Vec<_> = FAQ
        .iter()
        .map(|(question, answer)| json!({ "@type": "Question", "name": question, "acceptedAnswer": { "@type": "Answer", "text": answer } }))
        .collect();
    json!({
        "@context": "https://schema.org",
        "@graph": [
            store(base, shell, rating),
            { "@type": "WebSite", "@id": format!("{base}/#sitio"), "name": "Tálamo Wear", "url": format!("{base}/"), "inLanguage": "es-NI" },
            { "@type": "FAQPage", "@id": format!("{base}/#preguntas"), "mainEntity": questions },
        ],
    })
}

fn item(base: &str, piece: &Piece) -> Value {
    let product = &piece.product;
    let stock = if piece.left() > 0 { "InStock" } else { "OutOfStock" };
    json!({
        "@type": "Product",
        "name": format!("{}, {}", product.name, product.kind.to_lowercase()),
        "description": product.description,
        "sku": product.slug,
        "material": product.composition,
        "color": piece.colors(),
        "url": format!("{base}/prendas/{}", product.slug),
        "image": format!("{base}/static/img/{}-960.webp", product.image),
        "brand": { "@type": "Brand", "name": "Tálamo Wear" },
        "offers": {
            "@type": "Offer", "price": usd(piece.price_cents), "priceCurrency": "USD",
            "availability": format!("https://schema.org/{stock}"),
            "url": format!("{base}/prendas/{}", product.slug),
        },
    })
}

fn crumbs(base: &str, trail: &[(&str, &str)]) -> Value {
    let steps: Vec<_> = trail
        .iter()
        .enumerate()
        .map(|(index, (name, path))| json!({ "@type": "ListItem", "position": index + 1, "name": name, "item": format!("{base}{path}") }))
        .collect();
    json!({ "@type": "BreadcrumbList", "itemListElement": steps })
}

pub fn collection(base: &str, pieces: &[Piece]) -> Value {
    let list: Vec<_> = pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| json!({ "@type": "ListItem", "position": index + 1, "url": format!("{base}/prendas/{}", piece.product.slug) }))
        .collect();
    json!({
        "@context": "https://schema.org",
        "@graph": [
            { "@type": "CollectionPage", "name": "Colección de Tálamo Wear", "url": format!("{base}/coleccion"), "inLanguage": "es-NI",
              "mainEntity": { "@type": "ItemList", "itemListElement": list } },
            crumbs(base, &[("Inicio", "/"), ("Colección", "/coleccion")]),
        ],
    })
}

pub fn product(base: &str, piece: &Piece) -> Value {
    let path = format!("/prendas/{}", piece.product.slug);
    json!({
        "@context": "https://schema.org",
        "@graph": [
            item(base, piece),
            crumbs(base, &[("Inicio", "/"), ("Colección", "/coleccion"), (&piece.product.name, &path)]),
        ],
    })
}

pub fn sitemap(base: &str, pieces: &[Piece]) -> String {
    let today = Shop::today();
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" \
         xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n",
    );
    let mut add = |path: &str, image: &str| {
        // Precios y existencias cambian estas páginas cada día.
        let _ = writeln!(
            xml,
            "  <url><loc>{base}{path}</loc><lastmod>{today}</lastmod><image:image><image:loc>{base}/static/img/{image}.webp</image:loc></image:image></url>"
        );
    };
    add("/", "compartir");
    add("/coleccion", "perchas-1600");
    for piece in pieces {
        add(&format!("/prendas/{}", piece.product.slug), &format!("{}-960", piece.product.image));
    }
    let _ = write!(xml, "  <url><loc>{base}/privacidad</loc></url>\n</urlset>\n");
    xml
}
