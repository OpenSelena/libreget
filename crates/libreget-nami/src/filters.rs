use crate::MediaItem;
use regex::Regex;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    Since,
    Until,
}

#[derive(Debug, Clone, Default)]
pub struct MediaFilterOptions {
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub limit: Option<u32>,
    pub reverse_chronological: bool,
    pub early_exit_threshold: Option<u32>,
}

impl MediaFilterOptions {
    pub fn reverse_default() -> Self {
        Self {
            reverse_chronological: true,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemFilterResult {
    pub include: bool,
    pub stop: bool,
}

/// Converts a UTC civil date to days since 1970-01-01 (Howard Hinnant algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> Option<i64> {
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_i64 = m as i64;
    let doy = (153 * (m_i64 + if m_i64 > 2 { -3 } else { 9 }) + 2) / 5 + (d as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

pub fn format_iso_utc(epoch_seconds: i64) -> String {
    let days = epoch_seconds.div_euclid(86_400);
    let rem = epoch_seconds.rem_euclid(86_400);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.000Z")
}

pub fn format_yyyymmdd(epoch_seconds: i64) -> String {
    let days = epoch_seconds.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}{month:02}{day:02}")
}

fn utc_epoch(year: i64, month: u32, day: u32, h: i64, m: i64, s: i64) -> Option<i64> {
    if day > days_in_month(year, month) {
        return None;
    }
    let days = days_from_civil(year, month, day)?;
    Some(days * 86_400 + h * 3600 + m * 60 + s)
}

fn rel_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^(\d+)\s*(s|m|h|d|w|y)$").unwrap())
}

fn iso_datetime_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2}))?(?:\.\d+)?Z?)?$")
            .unwrap()
    })
}

pub fn parse_date_boundary_with_now(
    input: Option<&str>,
    boundary: Boundary,
    now_seconds: i64,
) -> Option<i64> {
    let trimmed = input?.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(caps) = rel_regex().captures(trimmed) {
        let amount: i64 = caps.get(1)?.as_str().parse().ok()?;
        let unit = caps.get(2)?.as_str().to_ascii_lowercase();
        let mult = match unit.as_str() {
            "s" => 1,
            "m" => 60,
            "h" => 3600,
            "d" => 86_400,
            "w" => 604_800,
            "y" => 31_536_000,
            _ => 86_400,
        };
        return Some(now_seconds - amount.saturating_mul(mult));
    }

    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        if trimmed.len() == 4 {
            let year: i64 = trimmed.parse().ok()?;
            if (1990..=2100).contains(&year) {
                return match boundary {
                    Boundary::Until => utc_epoch(year, 12, 31, 23, 59, 59),
                    Boundary::Since => utc_epoch(year, 1, 1, 0, 0, 0),
                };
            }
        }
        if trimmed.len() == 8 {
            let year: i64 = trimmed[0..4].parse().ok()?;
            let month: u32 = trimmed[4..6].parse().ok()?;
            let day: u32 = trimmed[6..8].parse().ok()?;
            return match boundary {
                Boundary::Until => utc_epoch(year, month, day, 23, 59, 59),
                Boundary::Since => utc_epoch(year, month, day, 0, 0, 0),
            };
        }
        let num: i64 = trimmed.parse().ok()?;
        if num > 4_000_000_000 {
            return Some(num / 1000);
        }
        return Some(num);
    }

    if trimmed.len() == 7 && &trimmed[4..5] == "-" {
        if let (Ok(year), Ok(month)) = (trimmed[0..4].parse::<i64>(), trimmed[5..7].parse::<u32>())
        {
            if (1..=12).contains(&month) {
                return match boundary {
                    Boundary::Until => {
                        utc_epoch(year, month, days_in_month(year, month), 23, 59, 59)
                    }
                    Boundary::Since => utc_epoch(year, month, 1, 0, 0, 0),
                };
            }
        }
    }

    if let Some(caps) = iso_datetime_regex().captures(trimmed) {
        let year: i64 = caps.get(1)?.as_str().parse().ok()?;
        let month: u32 = caps.get(2)?.as_str().parse().ok()?;
        let day: u32 = caps.get(3)?.as_str().parse().ok()?;
        let (h, m, s) = if caps.get(4).is_some() {
            (
                caps.get(4)
                    .and_then(|v| v.as_str().parse().ok())
                    .unwrap_or(0),
                caps.get(5)
                    .and_then(|v| v.as_str().parse().ok())
                    .unwrap_or(0),
                caps.get(6)
                    .and_then(|v| v.as_str().parse().ok())
                    .unwrap_or(0),
            )
        } else {
            match boundary {
                Boundary::Until => (23, 59, 59),
                Boundary::Since => (0, 0, 0),
            }
        };
        if (0..=23).contains(&h) && (0..=59).contains(&m) && (0..=59).contains(&s) {
            return utc_epoch(year, month, day, h, m, s);
        }
    }

    None
}

pub fn parse_date_boundary(input: Option<&str>, boundary: Boundary) -> Option<i64> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    parse_date_boundary_with_now(input, boundary, now)
}

pub fn resolve_date_filter(input: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(raw) = input else {
        return (None, None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("all")
        || trimmed.eq_ignore_ascii_case("none")
    {
        return (None, None);
    }
    if let Some((a, b)) = trimmed.split_once("..") {
        return (Some(a.trim().to_string()), Some(b.trim().to_string()));
    }
    if trimmed.len() == 4 && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return (Some(trimmed.to_string()), Some(trimmed.to_string()));
    }
    if trimmed.len() == 7
        && &trimmed[4..5] == "-"
        && trimmed[0..4].bytes().all(|b| b.is_ascii_digit())
        && trimmed[5..7].bytes().all(|b| b.is_ascii_digit())
    {
        return (Some(trimmed.to_string()), Some(trimmed.to_string()));
    }
    (Some(trimmed.to_string()), None)
}

pub fn parse_limit(input: Option<&str>) -> Option<u32> {
    let trimmed = input?.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("all")
        || trimmed.eq_ignore_ascii_case("none")
        || trimmed == "0"
    {
        return None;
    }
    let val: u32 = trimmed.parse().ok()?;
    if val == 0 {
        None
    } else {
        Some(val)
    }
}

pub fn should_include_item(item: &MediaItem, filters: &MediaFilterOptions) -> ItemFilterResult {
    if let Some(item_date) = item.date {
        if let Some(until) = filters.until {
            if item_date > until {
                return ItemFilterResult {
                    include: false,
                    stop: false,
                };
            }
        }
        if let Some(since) = filters.since {
            if item_date < since {
                return ItemFilterResult {
                    include: false,
                    stop: filters.reverse_chronological,
                };
            }
        }
    }
    ItemFilterResult {
        include: true,
        stop: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_date_boundaries_accurately() {
        assert_eq!(
            parse_date_boundary_with_now(Some("2024-05-01"), Boundary::Since, 2_000_000_000),
            Some(1_714_521_600)
        );
        assert_eq!(
            parse_date_boundary_with_now(Some("2024-02"), Boundary::Until, 2_000_000_000),
            utc_epoch(2024, 2, 29, 23, 59, 59)
        );
        assert_eq!(
            parse_date_boundary_with_now(Some("7d"), Boundary::Since, 1_700_604_800),
            Some(1_700_000_000)
        );
        assert_eq!(
            parse_date_boundary_with_now(Some("20240501"), Boundary::Since, 0),
            Some(1_714_521_600)
        );
    }

    #[test]
    fn filters_reverse_chrono_items() {
        let item = MediaItem {
            id: "1".into(),
            url: "https://example.com/1.mp4".into(),
            filename: "f".into(),
            extension: "mp4".into(),
            media_type: crate::MediaType::Video,
            caption: None,
            date: Some(900),
            width: None,
            height: None,
            thumbnail_url: None,
            author: None,
            platform: None,
            carousel_id: None,
            carousel_index: None,
            carousel_total: None,
            metadata: None,
        };
        let opts = MediaFilterOptions {
            since: Some(1000),
            until: Some(2000),
            reverse_chronological: true,
            ..Default::default()
        };
        assert_eq!(
            should_include_item(&item, &opts),
            ItemFilterResult {
                include: false,
                stop: true
            }
        );
    }
}
