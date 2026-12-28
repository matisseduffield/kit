//! Names of copies that say when they were made, and which of them can go.

use std::collections::HashSet;

const DAY: i64 = 86_400;

/// The year, month and day, the last two from 1, of a day counted from 1970.
pub fn date(day: i64) -> (i64, u32, u32) {
    // Counted from March in the year 0, so that the day too many comes at the end.
    let days = day + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let march = (5 * rest + 2) / 153;
    let month = (march + 2) % 12 + 1;
    (year + era * 400 + i64::from(month < 3), month as u32, (rest - (153 * march + 2) / 5 + 1) as u32)
}

fn day_of(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month < 3);
    let (era, of) = (year.div_euclid(400), year.rem_euclid(400));
    era * 146_097 + of * 365 + of / 4 - of / 100 + (153 * ((month + 9) % 12) + 2) / 5 + day - 1 - 719_468
}

/// `2026-12-28 09.40.05`: sorts by itself, and someone can read it.
pub fn stamp(at: i64) -> String {
    let ((year, month, day), rest) = (date(at.div_euclid(DAY)), at.rem_euclid(DAY));
    format!("{year:04}-{month:02}-{day:02} {:02}.{:02}.{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

pub fn read_stamp(name: &str) -> Option<i64> {
    if name.len() != 19 || !name.is_ascii() { return None }
    let part = |from: usize, to: usize| name[from..to].bytes().all(|b| b.is_ascii_digit()).then(|| name[from..to].parse::<i64>().ok()).flatten();
    let at = day_of(part(0, 4)?, part(5, 7)?, part(8, 10)?) * DAY + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?;
    // Written back it has to be the same, so there's no 31st of February.
    (stamp(at) == name).then_some(at)
}

/// Which of these can go, newest first and none older than it has to be: all of the last two days stay, then one a day for a month,
/// then one a week. After `days` they go, but the newest three never do. 0 days for keeping them for ever.
pub fn too_many(all: &[i64], now: i64, days: u32) -> Vec<i64> {
    let mut kept = HashSet::new();
    all.iter().enumerate().filter(|(at, copy)| {
        let old = (now - **copy).max(0);
        let day = copy.div_euclid(DAY);
        let slot = match old / DAY { 0..=1 => return false, 2..=30 => (0, day), _ => (1, day.div_euclid(7)) };
        // All that are newer count for their day too, or the first of the thinned ones would be one too many.
        let first = kept.insert(slot);
        *at >= 3 && (!first || days > 0 && old > i64::from(days) * DAY)
    }).map(|(_, copy)| *copy).collect()
}
