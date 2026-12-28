//! Cuánto cuesta un pedido: precio de temporada, bordado, cupón y envío.

use jiff::civil::Date;
use serde::Serialize;

use super::money::percent_of;

/// Bordar unas iniciales en una prenda.
pub const EMBROIDERY_CENTS: i64 = 6_00;

#[derive(Debug, Clone, Serialize)]
pub struct Season {
    pub name: String,
    pub note: String,
    pub starts_on: Date,
    pub ends_on: Date,
    /// Una categoría, o `todo`.
    pub category: String,
    pub percent: i64,
}

impl Season {
    pub fn covers(&self, category: &str, date: Date) -> bool {
        (self.starts_on..=self.ends_on).contains(&date) && (self.category == "todo" || self.category == category)
    }

    pub fn adjust(&self, cents: i64) -> i64 {
        cents + percent_of(cents, self.percent)
    }
}

/// Si dos temporadas se cruzan, manda la que empezó más tarde: suele ser la excepción.
pub fn season_for<'a>(seasons: &'a [Season], category: &str, date: Date) -> Option<&'a Season> {
    seasons.iter().filter(|season| season.covers(category, date)).max_by_key(|season| season.starts_on)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discount {
    Percent(i64),
    Amount(i64),
}

#[derive(Debug, Clone)]
pub struct Coupon {
    pub id: i64,
    pub code: String,
    pub discount: Discount,
    pub min_total: i64,
    pub starts_on: Date,
    pub ends_on: Date,
    pub max_uses: i64,
    pub uses: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CouponError {
    #[error("Ese cupón no existe o ya venció.")]
    Unknown,
    #[error("Ese cupón ya se usó todas las veces posibles.")]
    UsedUp,
    #[error("Ese cupón vale a partir de {}.", super::money::dollars(*.0))]
    BelowMinimum(i64),
}

impl Coupon {
    /// Cuánto descuenta. Nunca más que el total.
    pub fn discount(&self, subtotal: i64, today: Date) -> Result<i64, CouponError> {
        if !(self.starts_on..=self.ends_on).contains(&today) {
            return Err(CouponError::Unknown);
        }
        if self.max_uses > 0 && self.uses >= self.max_uses {
            return Err(CouponError::UsedUp);
        }
        if subtotal < self.min_total {
            return Err(CouponError::BelowMinimum(self.min_total));
        }
        let amount = match self.discount {
            Discount::Percent(percent) => percent_of(subtotal, percent),
            Discount::Amount(cents) => cents,
        };
        Ok(amount.clamp(0, subtotal))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub shipping_cents: i64,
    pub total_cents: i64,
}

/// Tarifa de una forma de entrega y desde cuánto sale gratis.
#[derive(Debug, Clone, Copy)]
pub struct Rate {
    pub price_cents: i64,
    pub free_from_cents: i64,
}

impl Rate {
    fn for_total(self, cents: i64) -> i64 {
        if self.free_from_cents > 0 && cents >= self.free_from_cents { 0 } else { self.price_cents }
    }
}

/// Suma las líneas (precio por unidad y cantidad). El envío se decide con lo
/// que queda después del cupón.
pub fn totals(
    lines: impl IntoIterator<Item = (i64, i64)>,
    coupon: Option<&Coupon>,
    rate: Rate,
    today: Date,
) -> Result<Totals, CouponError> {
    let subtotal = lines.into_iter().map(|(unit, quantity)| unit * quantity).sum();
    let discount = coupon.map_or(Ok(0), |coupon| coupon.discount(subtotal, today))?;
    let shipping = rate.for_total(subtotal - discount);
    Ok(Totals {
        subtotal_cents: subtotal,
        discount_cents: discount,
        shipping_cents: shipping,
        total_cents: subtotal - discount + shipping,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn season(name: &str, from: Date, to: Date, category: &str, percent: i64) -> Season {
        Season {
            name: name.into(),
            note: String::new(),
            starts_on: from,
            ends_on: to,
            category: category.into(),
            percent,
        }
    }

    fn coupon(discount: Discount) -> Coupon {
        Coupon {
            id: 1,
            code: "HILO".into(),
            discount,
            min_total: 0,
            starts_on: date(2027, 1, 1),
            ends_on: date(2027, 1, 31),
            max_uses: 2,
            uses: 0,
        }
    }

    const FREE: Rate = Rate { price_cents: 0, free_from_cents: 0 };

    #[test]
    fn a_season_only_touches_its_category() {
        let all = [
            season("Lana", date(2027, 1, 1), date(2027, 2, 14), "abrigos", -15),
            season("Fiesta", date(2027, 1, 20), date(2027, 1, 21), "todo", 10),
        ];
        let name = |category, day| season_for(&all, category, day).map(|season| season.name.as_str());
        assert_eq!(name("abrigos", date(2027, 1, 5)), Some("Lana"));
        assert_eq!(name("camisas", date(2027, 1, 5)), None);
        assert_eq!(name("abrigos", date(2027, 1, 20)), Some("Fiesta"), "manda la más reciente");
        assert_eq!(all[0].adjust(320_00), 272_00);
    }

    #[test]
    fn totals_add_up() {
        let lines = [(78_00, 2), (120_00 + EMBROIDERY_CENTS, 1)];
        let rate = Rate { price_cents: 7_00, free_from_cents: 300_00 };
        let result = totals(lines, Some(&coupon(Discount::Percent(10))), rate, date(2027, 1, 3)).expect("total");
        assert_eq!(result.subtotal_cents, 282_00);
        assert_eq!(result.discount_cents, 28_20);
        assert_eq!(result.shipping_cents, 7_00);
        assert_eq!(result.total_cents, 260_80);
    }

    #[test]
    fn shipping_is_free_from_a_total_after_the_coupon() {
        let rate = Rate { price_cents: 7_00, free_from_cents: 200_00 };
        let day = date(2027, 1, 3);
        assert_eq!(totals([(200_00, 1)], None, rate, day).expect("total").shipping_cents, 0);
        let off = coupon(Discount::Amount(1_00));
        assert_eq!(totals([(200_00, 1)], Some(&off), rate, day).expect("total").shipping_cents, 7_00);
    }

    #[test]
    fn coupons_have_limits() {
        let today = date(2027, 1, 10);
        let fixed = coupon(Discount::Amount(5_00));
        assert_eq!(fixed.discount(3_00, today), Ok(3_00), "nunca descuenta más que el total");
        assert_eq!(fixed.discount(30_00, date(2027, 2, 1)), Err(CouponError::Unknown));
        assert_eq!(Coupon { uses: 2, ..fixed.clone() }.discount(30_00, today), Err(CouponError::UsedUp));
        let picky = Coupon { min_total: 40_00, ..fixed };
        assert_eq!(picky.discount(30_00, today), Err(CouponError::BelowMinimum(40_00)));
        assert_eq!(totals([(10_00, 1)], None, FREE, today).expect("total").total_cents, 10_00);
    }
}
