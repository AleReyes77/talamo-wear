//! Dinero en centavos de dólar.

/// `$16.50`, `$72` o `−$3.24`.
pub fn dollars(cents: i64) -> String {
    let sign = if cents < 0 { "−" } else { "" };
    let (whole, rest) = (cents.abs() / 100, cents.abs() % 100);
    if rest == 0 { format!("{sign}${whole}") } else { format!("{sign}${whole}.{rest:02}") }
}

/// Aplica un porcentaje y redondea al centavo más cercano.
pub fn percent_of(cents: i64, percent: i64) -> i64 {
    (cents * percent + (cents * percent).signum() * 50) / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_cents_only_when_needed() {
        assert_eq!(dollars(72_00), "$72");
        assert_eq!(dollars(16_50), "$16.50");
        assert_eq!(dollars(-3_05), "−$3.05");
    }

    #[test]
    fn rounds_to_the_nearest_cent() {
        assert_eq!(percent_of(16_50, 10), 1_65);
        assert_eq!(percent_of(14_50, 9), 1_31);
        assert_eq!(percent_of(16_50, -10), -1_65);
    }
}
