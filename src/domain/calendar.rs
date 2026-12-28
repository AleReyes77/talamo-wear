//! Días, horarios y lugar en los probadores.

use jiff::{ToSpan, Zoned, civil::Date, tz::TimeZone};

/// Se puede reservar desde hoy hasta dentro de dos meses.
pub const DAYS_AHEAD: i32 = 60;
/// Cada cuánto puede empezar una cita.
pub const STEP: i64 = 30;
/// Margen mínimo entre apartar la cita y llegar.
pub const NOTICE: i64 = 120;
/// Citas que se atienden a la vez.
pub const ROOMS: i64 = 2;

const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const DAYS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];

/// La hora del taller. Nicaragua no cambia de horario durante el año.
pub fn now() -> Zoned {
    let zone = TimeZone::get("America/Managua").unwrap_or_else(|_| TimeZone::fixed(jiff::tz::offset(-6)));
    jiff::Timestamp::now().to_zoned(zone)
}

/// 1 lunes … 7 domingo.
pub fn weekday(date: Date) -> i8 {
    date.weekday().to_monday_one_offset()
}

/// Si el día está en una lista como `4567`.
pub fn on_weekday(list: &str, date: Date) -> bool {
    list.contains(char::from(b'0' + weekday(date).unsigned_abs()))
}

/// Apertura y cierre en minutos. Los domingos se descansa.
pub fn opening(date: Date) -> Option<(i64, i64)> {
    match weekday(date) {
        7 => None,
        6 => Some((9 * 60, 15 * 60)),
        _ => Some((9 * 60, 18 * 60)),
    }
}

/// Horas de inicio posibles para algo que dura `minutes`.
pub fn starts(date: Date, minutes: i64, now: &Zoned) -> Vec<i64> {
    let Some((open, close)) = opening(date) else { return Vec::new() };
    let earliest = if date == now.date() { minute_of_day(now) + NOTICE } else { 0 };
    (open..=close - minutes).step_by(usize::try_from(STEP).unwrap_or(30)).filter(|start| *start >= earliest).collect()
}

pub fn minute_of_day(now: &Zoned) -> i64 {
    i64::from(now.hour()) * 60 + i64::from(now.minute())
}

/// Si la fecha entra en el periodo en que se aceptan reservas.
pub fn is_bookable(date: Date, today: Date) -> bool {
    date >= today && last_day(today).is_some_and(|last| date <= last)
}

pub fn last_day(today: Date) -> Option<Date> {
    today.checked_add(DAYS_AHEAD.days()).ok()
}

/// Una cita ya apartada: desde y hasta.
pub type Busy = (i64, i64);

/// Citas a la vez en el momento más lleno entre `start` y `end`.
pub fn peak(busy: &[Busy], start: i64, end: i64) -> usize {
    let overlapping: Vec<_> = busy.iter().filter(|(from, to)| *from < end && *to > start).collect();
    // El máximo siempre coincide con la llegada de alguien.
    let moments = overlapping.iter().map(|(from, _)| (*from).max(start)).chain([start]);
    moments.map(|at| overlapping.iter().filter(|(from, to)| *from <= at && *to > at).count()).max().unwrap_or(0)
}

/// `19:30`. Lo que pasa de medianoche vuelve a empezar.
pub fn clock(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60 % 24, minute % 60)
}

/// `19:30` a minutos.
pub fn parse_clock(value: &str) -> Option<i64> {
    let (hour, minute) = value.split_once(':')?;
    let (hour, minute): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    ((0..=24).contains(&hour) && (0..60).contains(&minute)).then_some(hour * 60 + minute)
}

/// `jueves 7 de enero`.
pub fn long_date(date: Date) -> String {
    let day = DAYS[usize::from(date.weekday().to_monday_zero_offset().unsigned_abs())];
    format!("{day} {} de {}", date.day(), month_name(date))
}

pub fn month_name(date: Date) -> &'static str {
    MONTHS[usize::from(date.month().unsigned_abs()) - 1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn at(day: Date, hour: i8, minute: i8) -> Zoned {
        day.at(hour, minute, 0, 0).to_zoned(TimeZone::UTC).expect("fecha")
    }

    #[test]
    fn sundays_are_closed_and_long_visits_start_earlier() {
        let now = at(date(2027, 1, 5), 9, 0);
        assert!(starts(date(2027, 1, 10), 60, &now).is_empty());
        let thursday = starts(date(2027, 1, 7), 60, &now);
        assert_eq!((thursday.first(), thursday.last()), (Some(&540), Some(&1020)));
        assert_eq!(starts(date(2027, 1, 9), 120, &now).last(), Some(&780));
    }

    #[test]
    fn today_needs_some_notice() {
        let today = date(2027, 1, 7);
        assert_eq!(starts(today, 60, &at(today, 12, 20)).first(), Some(&870));
        assert!(starts(today, 60, &at(today, 16, 0)).is_empty());
    }

    #[test]
    fn the_peak_counts_only_visits_at_the_same_time() {
        // Dos citas seguidas nunca coinciden: no se suman.
        let busy = [(540, 600), (600, 660), (570, 630)];
        assert_eq!(peak(&busy, 540, 660), 2);
        assert_eq!(peak(&busy, 630, 690), 1);
        assert_eq!(peak(&busy, 660, 720), 0);
    }

    #[test]
    fn the_booking_window_has_two_ends() {
        let today = date(2027, 1, 7);
        assert!(is_bookable(today, today));
        assert!(is_bookable(date(2027, 3, 8), today));
        assert!(!is_bookable(date(2027, 3, 9), today));
        assert!(!is_bookable(date(2027, 1, 6), today));
    }

    #[test]
    fn dates_and_hours_read_naturally() {
        assert_eq!(long_date(date(2027, 1, 7)), "jueves 7 de enero");
        assert_eq!(clock(1470), "00:30");
        assert_eq!(parse_clock("19:30"), Some(1170));
        assert_eq!(parse_clock("25:00"), None);
        assert!(on_weekday("456", date(2027, 1, 7)));
        assert!(!on_weekday("456", date(2027, 1, 10)));
    }
}
