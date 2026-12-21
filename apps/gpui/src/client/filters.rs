//! Exact Length and custom Published conditions for the View editor, as the
//! web's View form sets them: dates are local calendar days (From at 00:00,
//! To at 23:59), lengths are minutes stored as seconds. A reversed pair is
//! reported and never saved.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use podlist_core::domain::types::{PublishedFilter, ViewFilter};

pub const DATE_HINT: &str = "Use a date like 2026-12-21.";
pub const LENGTH_HINT: &str = "Use minutes, like 45, 1:30 or 1h 30m.";
pub const DATE_ORDER: &str = "To must be on or after From.";

/// Parse a calendar day: `2026-12-21`, `2026/12/21` or `2026-12-1`.
pub fn parse_date(text: &str) -> Result<Option<Date>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let parts: Vec<&str> = text.split(['-', '/', '.']).map(str::trim).collect();
    let [y, m, d] = parts.as_slice() else {
        return Err(DATE_HINT);
    };
    let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i16>(), m.parse::<i8>(), d.parse::<i8>()) else {
        return Err(DATE_HINT);
    };
    if !(1900..=9999).contains(&y) {
        return Err(DATE_HINT);
    }
    Date::new(y, m, d).map(Some).map_err(|_| DATE_HINT)
}

/// Milliseconds at the start (From) or the last minute (To) of a day.
pub fn day_ms(date: Date, end_of_day: bool, tz: &TimeZone) -> Option<i64> {
    let time = if end_of_day {
        Time::new(23, 59, 0, 0).ok()?
    } else {
        Time::midnight()
    };
    let zoned = date.to_datetime(time).to_zoned(tz.clone()).ok()?;
    Some(zoned.timestamp().as_millisecond())
}

/// The calendar day of a stored bound, for showing it in a field.
pub fn ms_date(ms: i64, tz: &TimeZone) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| t.to_zoned(tz.clone()).date().to_string())
        .unwrap_or_default()
}

/// The Between bounds of a filter, if it has them.
pub fn between(f: &ViewFilter) -> Option<(Option<i64>, Option<i64>)> {
    match f.published {
        Some(PublishedFilter::Between { from, to }) => Some((from, to)),
        _ => None,
    }
}

/// Set one end of a Between condition from a field's text.
pub fn with_date(
    f: &ViewFilter,
    end: bool,
    text: &str,
    tz: &TimeZone,
) -> Result<ViewFilter, &'static str> {
    let at = match parse_date(text)? {
        Some(d) => Some(day_ms(d, end, tz).ok_or(DATE_HINT)?),
        None => None,
    };
    let (from, to) = between(f).unwrap_or_default();
    let (from, to) = if end { (from, at) } else { (at, to) };
    if let (Some(a), Some(b)) = (from, to)
        && a > b
    {
        return Err(DATE_ORDER);
    }
    let mut next = f.clone();
    next.published = Some(PublishedFilter::Between { from, to });
    Ok(next)
}

/// Parse a length in minutes: `45`, `12.5`, `1:30` (h:mm), `1:30:15`,
/// `90m`, `1h`, `1.5h`, `1h 30m`, `45 min`, `2 hours`, `30s`. Empty is Any.
/// Returns seconds.
pub fn parse_minutes(text: &str) -> Result<Option<f64>, &'static str> {
    let text = text.trim().to_lowercase();
    if text.is_empty() || text == "any" {
        return Ok(None);
    }
    let number = |s: &str| {
        s.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.)
    };
    let seconds = if text.contains(':') {
        let parts: Vec<&str> = text.split(':').collect();
        let values: Option<Vec<f64>> = parts.iter().map(|p| number(p)).collect();
        match values.as_deref() {
            Some([h, m]) if *m < 60. => h * 3600. + m * 60.,
            Some([h, m, s]) if *m < 60. && *s < 60. => h * 3600. + m * 60. + s,
            _ => return Err(LENGTH_HINT),
        }
    } else {
        let mut total = 0.;
        let mut rest = text.as_str();
        let mut any = false;
        while !rest.trim().is_empty() {
            rest = rest.trim_start();
            let digits = rest
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .unwrap_or(rest.len());
            let Some(n) = number(&rest[..digits]) else {
                return Err(LENGTH_HINT);
            };
            rest = rest[digits..].trim_start();
            let unit_len = rest
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(rest.len());
            let scale = match &rest[..unit_len] {
                "" | "m" | "min" | "mins" | "minute" | "minutes" => 60.,
                "h" | "hr" | "hrs" | "hour" | "hours" => 3600.,
                "s" | "sec" | "secs" | "second" | "seconds" => 1.,
                _ => return Err(LENGTH_HINT),
            };
            total += n * scale;
            any = true;
            rest = &rest[unit_len..];
        }
        if !any {
            return Err(LENGTH_HINT);
        }
        total
    };
    Ok(Some(seconds.round()))
}

/// Minutes for a field: `20`, `1.5`, or `—` for nothing.
pub fn minutes_text(seconds: Option<f64>) -> String {
    let Some(s) = seconds else {
        return String::new();
    };
    let m = s / 60.;
    if m.fract() == 0. {
        format!("{m:.0}")
    } else {
        format!("{m:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

/// Error for a reversed pair, in the web's words.
pub fn length_order(min: Option<f64>, max: Option<f64>) -> Option<String> {
    match (min, max) {
        (Some(a), Some(b)) if a > b => Some(format!(
            "At most must be {} minutes or more.",
            minutes_text(Some(a))
        )),
        _ => None,
    }
}

/// Set At least (`max == false`) or At most from a field's text.
pub fn with_length(f: &ViewFilter, max: bool, text: &str) -> Result<ViewFilter, String> {
    let value = parse_minutes(text).map_err(str::to_owned)?;
    let mut next = f.clone();
    if max {
        next.max_duration = value;
    } else {
        next.min_duration = value;
    }
    if let Some(e) = length_order(next.min_duration, next.max_duration) {
        return Err(e);
    }
    Ok(next)
}

/// A short description of a custom condition for its chip.
pub fn between_label(f: &ViewFilter, tz: &TimeZone) -> Option<String> {
    let (from, to) = between(f)?;
    Some(match (from, to) {
        (Some(a), Some(b)) => format!("{} – {}", ms_date(a, tz), ms_date(b, tz)),
        (Some(a), None) => format!("From {}", ms_date(a, tz)),
        (None, Some(b)) => format!("Until {}", ms_date(b, tz)),
        (None, None) => "Between dates…".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc() -> TimeZone {
        TimeZone::UTC
    }

    #[test]
    fn dates_parse_to_local_day_bounds() {
        assert_eq!(parse_date(""), Ok(None));
        assert_eq!(parse_date("2026-12-21"), Ok(Date::new(2026, 12, 21).ok()));
        assert_eq!(parse_date(" 2026/2/3 "), Ok(Date::new(2026, 2, 3).ok()));
        assert_eq!(parse_date("2026-02-30"), Err(DATE_HINT));
        assert_eq!(parse_date("21/12/2026"), Err(DATE_HINT));
        assert_eq!(parse_date("tomorrow"), Err(DATE_HINT));
        let day = Date::new(2026, 12, 21).unwrap_or_default();
        let start = day_ms(day, false, &utc()).unwrap_or_default();
        let end = day_ms(day, true, &utc()).unwrap_or_default();
        assert_eq!(start, 1_797_811_200_000);
        assert_eq!(end - start, (23 * 60 + 59) * 60_000);
        let tokyo = TimeZone::fixed(jiff::tz::offset(9));
        assert_eq!(
            day_ms(day, false, &tokyo).unwrap_or_default(),
            start - 9 * 3_600_000
        );
        assert_eq!(ms_date(end, &utc()), "2026-12-21");
        assert_eq!(ms_date(start, &tokyo), "2026-12-21");
    }

    #[test]
    fn between_keeps_the_other_end_and_rejects_reversed_days() {
        let f = ViewFilter::default();
        let f = with_date(&f, false, "2026-12-01", &utc()).unwrap_or_default();
        let f = with_date(&f, true, "2026-12-21", &utc()).unwrap_or_default();
        let (from, to) = between(&f).unwrap_or_default();
        assert_eq!(ms_date(from.unwrap_or_default(), &utc()), "2026-12-01");
        assert_eq!(ms_date(to.unwrap_or_default(), &utc()), "2026-12-21");
        assert_eq!(
            between_label(&f, &utc()).as_deref(),
            Some("2026-12-01 – 2026-12-21")
        );
        assert_eq!(with_date(&f, false, "2026-12-22", &utc()), Err(DATE_ORDER));
        assert_eq!(with_date(&f, true, "2026-11-30", &utc()), Err(DATE_ORDER));
        assert_eq!(with_date(&f, true, "soon", &utc()), Err(DATE_HINT));
        // The same day for both ends is allowed.
        assert!(with_date(&f, false, "2026-12-21", &utc()).is_ok());
        let open = with_date(&f, true, "", &utc()).unwrap_or_default();
        assert_eq!(between(&open).map(|b| b.1), Some(None));
        assert_eq!(
            between_label(&open, &utc()).as_deref(),
            Some("From 2026-12-01")
        );
    }

    #[test]
    fn lengths_parse_minutes_hours_and_clock_times() {
        let secs = |t: &str| parse_minutes(t).ok().flatten();
        assert_eq!(parse_minutes(""), Ok(None));
        assert_eq!(parse_minutes("Any"), Ok(None));
        assert_eq!(secs("45"), Some(2700.));
        assert_eq!(secs("12.5"), Some(750.));
        assert_eq!(secs("1:30"), Some(5400.));
        assert_eq!(secs("1:30:15"), Some(5415.));
        assert_eq!(secs("90m"), Some(5400.));
        assert_eq!(secs("1.5h"), Some(5400.));
        assert_eq!(secs("1h 30m"), Some(5400.));
        assert_eq!(secs("1 hour 5 min"), Some(3900.));
        assert_eq!(secs("2 hours"), Some(7200.));
        assert_eq!(secs("30s"), Some(30.));
        assert_eq!(secs("0"), Some(0.));
        for bad in ["-5", "1:75", "ten", "5 days", "1::2", "h", "."] {
            assert_eq!(parse_minutes(bad), Err(LENGTH_HINT), "{bad}");
        }
        assert_eq!(minutes_text(Some(1200.)), "20");
        assert_eq!(minutes_text(Some(90.)), "1.5");
        assert_eq!(minutes_text(Some(100.)), "1.67");
        assert_eq!(minutes_text(None), "");
    }

    #[test]
    fn length_pairs_are_checked_before_saving() {
        let f = ViewFilter::default();
        let f = with_length(&f, false, "40").unwrap_or_default();
        assert_eq!(f.min_duration, Some(2400.));
        assert_eq!(
            with_length(&f, true, "30"),
            Err("At most must be 40 minutes or more.".to_owned())
        );
        let f = with_length(&f, true, "1:05").unwrap_or_default();
        assert_eq!(f.max_duration, Some(3900.));
        let f = with_length(&f, false, "").unwrap_or_default();
        assert_eq!(f.min_duration, None);
        assert_eq!(with_length(&f, false, "x"), Err(LENGTH_HINT.to_owned()));
    }
}
