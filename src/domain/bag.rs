//! La bolsa: lo que el navegador dice que quiere comprar.

use serde::Deserialize;

/// Piezas iguales por línea y líneas por pedido.
pub const MAX_QUANTITY: i64 = 6;
pub const MAX_LINES: usize = 20;

#[derive(Debug, Clone, Deserialize)]
pub struct Item {
    pub variant: i64,
    pub quantity: i64,
    #[serde(default)]
    pub initials: String,
}

/// Junta las líneas repetidas y descarta lo que no tiene sentido.
pub fn tidy_items(items: Vec<Item>) -> Vec<Item> {
    let mut clean: Vec<Item> = Vec::new();
    for mut item in items.into_iter().filter(|item| item.quantity > 0) {
        item.initials = initials(&item.initials);
        let same = clean.iter().position(|known| known.variant == item.variant && known.initials == item.initials);
        if let Some(index) = same {
            clean[index].quantity = (clean[index].quantity + item.quantity).min(MAX_QUANTITY);
        } else if clean.len() < MAX_LINES {
            item.quantity = item.quantity.min(MAX_QUANTITY);
            clean.push(item);
        }
    }
    clean
}

/// Hasta tres letras, en mayúsculas.
pub fn initials(written: &str) -> String {
    written.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_uppercase).take(3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(variant: i64, quantity: i64, initials: &str) -> Item {
        Item { variant, quantity, initials: initials.into() }
    }

    #[test]
    fn repeated_lines_become_one() {
        let clean = tidy_items(vec![item(1, 2, ""), item(1, 9, ""), item(1, 1, "ar"), item(2, 0, ""), item(3, -4, "")]);
        let seen: Vec<_> = clean.iter().map(|item| (item.variant, item.quantity, item.initials.as_str())).collect();
        assert_eq!(seen, [(1, MAX_QUANTITY, ""), (1, 1, "AR")]);
    }

    #[test]
    fn initials_are_letters_only() {
        assert_eq!(initials("a. r.<b>"), "ARB");
        assert_eq!(initials("ñandú"), "ÑAN");
    }
}
