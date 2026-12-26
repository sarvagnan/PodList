//! Permanent listening log sampling, aggregation, and stats (`Listening.ts`).

use super::types::{ListeningAmount, ListeningLog, Played, PlayedSource};
use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub at: i64,
    pub position: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySeconds {
    pub day: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodTotal {
    pub seconds: f64,
    pub finished: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStats {
    pub totals: [PeriodTotal; 3],
    pub days: Vec<DaySeconds>,
    pub streak: usize,
    pub podcasts: Vec<(String, f64)>,
}

fn utc_day_from_millis(ms: i64) -> String {
    let ts = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
    ts.strftime("%Y-%m-%d").to_string()
}

pub fn format_date(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// Measure forward listening time, rejecting seeks/gaps and splitting across local midnight.
///
/// `offset_minutes` follows JS `Date.prototype.getTimezoneOffset()` convention
/// (UTC - local in minutes; e.g., UTC+5:30 is -330, UTC-5:00 is +300).
pub fn sample(
    before: Option<Sample>,
    after: Sample,
    speed: f64,
    offset_minutes: i64,
) -> Vec<DaySeconds> {
    let Some(before) = before else {
        return Vec::new();
    };
    if speed <= 0.0 || !speed.is_finite() {
        return Vec::new();
    }
    let elapsed = (after.at - before.at) as f64 / 1000.0;
    let progress = (after.position - before.position) / speed;
    if elapsed <= 0.0 || elapsed > 30.0 || progress <= 0.0 || progress > elapsed + 1.0 {
        return Vec::new();
    }
    let seconds = elapsed.min(progress);
    if !seconds.is_finite() {
        return Vec::new();
    }
    let offset = (offset_minutes * 60_000) as f64;
    let after_f = after.at as f64;
    let start = after_f - seconds * 1000.0;
    let midnight = (((start - offset) / 86_400_000.0).floor() + 1.0) * 86_400_000.0 + offset;
    let day = |at: f64| utc_day_from_millis((at - offset).floor() as i64);
    if midnight >= after_f {
        vec![DaySeconds {
            day: day(start),
            seconds,
        }]
    } else {
        vec![
            DaySeconds {
                day: day(start),
                seconds: (midnight - start) / 1000.0,
            },
            DaySeconds {
                day: day(after_f),
                seconds: (after_f - midnight) / 1000.0,
            },
        ]
    }
}

pub fn add(log: &ListeningLog, amounts: &[ListeningAmount]) -> ListeningLog {
    let mut next = log.clone();
    add_in_place(&mut next, amounts);
    next
}

pub(super) fn add_in_place(log: &mut ListeningLog, amounts: &[ListeningAmount]) {
    for amount in amounts {
        let day_entry = log.entry(amount.day.clone()).or_default();
        let entry = day_entry
            .entry(amount.subscription_id.clone())
            .or_insert(0.0);
        *entry += amount.seconds;
    }
}

/// The log is ordered by local calendar day. Skip zero-only and future days.
pub fn longest_streak(log: &ListeningLog, today: Date) -> usize {
    let mut next = None;
    let mut current = 0;
    let mut longest = 0;
    for (key, amounts) in log {
        let Ok(day) = key.parse::<Date>() else {
            continue;
        };
        if day > today || !amounts.values().any(|&amount| amount > 0.) {
            continue;
        }
        current = if next == Some(day) { current + 1 } else { 1 };
        longest = longest.max(current);
        next = day.checked_add(1.day()).ok();
    }
    longest
}

/// Compute week/month/all-time totals, 30-day history, streak, and podcast rankings.
///
/// `local_now` is the local civil wall-clock datetime, and `now_ms` / `week_start_ms` /
/// `month_start_ms` are the corresponding epoch millisecond thresholds (matching `Listening.ts`).
pub fn stats_with_bounds(
    log: &ListeningLog,
    played: &[Played],
    local_now: DateTime,
    now_ms: i64,
    week_start_ms: i64,
    month_start_ms: i64,
) -> ListeningStats {
    let today_date = local_now.date();
    let today = format_date(today_date);
    let weekday_offset = (today_date.weekday().to_monday_zero_offset()) as i64;
    let week_date = today_date
        .checked_sub(weekday_offset.days())
        .unwrap_or(today_date);
    let month_date = Date::new(today_date.year(), today_date.month(), 1).unwrap_or(today_date);
    let week_day = format_date(week_date);
    let month_day = format_date(month_date);

    let mut week_seconds = 0.0;
    let mut month_seconds = 0.0;
    let mut all_time_seconds = 0.0;
    let mut day_totals: HashMap<&str, f64> = HashMap::new();
    let mut day_has_positive: HashSet<String> = HashSet::new();
    let mut podcasts: BTreeMap<String, f64> = BTreeMap::new();

    for (day, amounts) in log {
        let mut day_sum = 0.0;
        let mut positive = false;
        for (id, &seconds) in amounts {
            day_sum += seconds;
            if seconds > 0.0 {
                positive = true;
            }
            *podcasts.entry(id.clone()).or_insert(0.0) += seconds;
        }
        day_totals.insert(day.as_str(), day_sum);
        if positive {
            day_has_positive.insert(day.clone());
        }
        all_time_seconds += day_sum;
        if day.as_str() <= today.as_str() {
            if day.as_str() >= week_day.as_str() {
                week_seconds += day_sum;
            }
            if day.as_str() >= month_day.as_str() {
                month_seconds += day_sum;
            }
        }
    }

    // Matches JS `new Date(0); setFullYear(0, 0, 1); setHours(0, 0, 0, 0)` (~year 0 epoch ms).
    const ALL_TIME_MIN_MS: i64 = -62_167_219_200_000;
    let mut week_finished = 0usize;
    let mut month_finished = 0usize;
    let mut all_time_finished = 0usize;
    for p in played {
        if !matches!(p.source, PlayedSource::Playback { .. }) || p.at > now_ms {
            continue;
        }
        if p.at >= ALL_TIME_MIN_MS {
            all_time_finished += 1;
        }
        if p.at >= month_start_ms {
            month_finished += 1;
        }
        if p.at >= week_start_ms {
            week_finished += 1;
        }
    }

    let days: Vec<DaySeconds> = (0..30)
        .map(|i| {
            let offset = 29 - i;
            let d = today_date
                .checked_sub((offset as i64).days())
                .unwrap_or(today_date);
            let key = format_date(d);
            let seconds = day_totals.get(key.as_str()).copied().unwrap_or(0.0);
            DaySeconds { day: key, seconds }
        })
        .collect();

    let mut cursor = today_date;
    if !day_has_positive.contains(&format_date(cursor)) {
        cursor = cursor.checked_sub(1.day()).unwrap_or(cursor);
    }
    let mut streak = 0usize;
    while day_has_positive.contains(&format_date(cursor)) {
        streak += 1;
        let Some(prev) = cursor.checked_sub(1.day()).ok() else {
            break;
        };
        cursor = prev;
    }

    let mut ranked_podcasts: Vec<(String, f64)> = podcasts
        .into_iter()
        .filter(|(_, seconds)| *seconds > 0.0)
        .collect();
    ranked_podcasts.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });

    ListeningStats {
        totals: [
            PeriodTotal {
                seconds: week_seconds,
                finished: week_finished,
            },
            PeriodTotal {
                seconds: month_seconds,
                finished: month_finished,
            },
            PeriodTotal {
                seconds: all_time_seconds,
                finished: all_time_finished,
            },
        ],
        days,
        streak,
        podcasts: ranked_podcasts,
    }
}

/// Convenience helper for local civil time with a fixed UTC offset in minutes
/// (UTC - local, matching JS `getTimezoneOffset()`).
pub fn stats(
    log: &ListeningLog,
    played: &[Played],
    local_now: DateTime,
    offset_minutes: i64,
) -> ListeningStats {
    let to_ms = |dt: DateTime| -> i64 {
        let utc = jiff::tz::TimeZone::UTC
            .to_timestamp(dt)
            .unwrap_or(Timestamp::UNIX_EPOCH);
        utc.as_millisecond() + offset_minutes * 60_000
    };
    let today = local_now.date();
    let weekday_offset = today.weekday().to_monday_zero_offset() as i64;
    let week_start = today
        .checked_sub(weekday_offset.days())
        .unwrap_or(today)
        .at(0, 0, 0, 0);
    let month_start = Date::new(today.year(), today.month(), 1)
        .unwrap_or(today)
        .at(0, 0, 0, 0);
    stats_with_bounds(
        log,
        played,
        local_now,
        to_ms(local_now),
        to_ms(week_start),
        to_ms(month_start),
    )
}

pub fn played_for_stored_episodes<'a>(
    facts: impl IntoIterator<Item = (&'a str, Option<&'a Played>)>,
    stored: &HashSet<String>,
) -> Vec<Played> {
    facts
        .into_iter()
        .filter_map(|(id, played)| {
            if stored.contains(id) {
                played.cloned()
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod streak_tests {
    use super::*;

    #[test]
    fn longest_streak_handles_a_break_and_leap_day() {
        let log: ListeningLog = [
            ("2024-02-28", 1.),
            ("2024-02-29", 1.),
            ("2024-03-01", 2.),
            ("2024-03-02", 0.),
            ("2024-03-03", 1.),
            ("2024-03-04", 1.),
        ]
        .into_iter()
        .map(|(date, secs)| (date.to_owned(), BTreeMap::from([("show".into(), secs)])))
        .collect();
        assert_eq!(longest_streak(&log, jiff::civil::date(2024, 3, 3)), 3);
        assert_eq!(longest_streak(&log, jiff::civil::date(2024, 2, 29)), 2);
    }
}
