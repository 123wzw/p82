use chrono::{DateTime, Utc};

use crate::types::{Label, LabelSet, Timestamp};

pub const NANOS_PER_SECOND: Timestamp = 1_000_000_000;
pub const NANOS_PER_MILLIS: Timestamp = 1_000_000;
pub const NANOS_PER_MICRO: Timestamp = 1_000;

pub fn current_timestamp() -> Timestamp {
    Utc::now().timestamp_nanos_opt().unwrap_or_default()
}

pub fn timestamp_to_datetime(ts: Timestamp) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_nanos(ts).into()
}

pub fn datetime_to_timestamp(dt: DateTime<Utc>) -> Timestamp {
    dt.timestamp_nanos_opt().unwrap_or_default()
}

pub fn format_duration(duration: Timestamp) -> String {
    if duration < NANOS_PER_MICRO {
        format!("{}ns", duration)
    } else if duration < NANOS_PER_MILLIS {
        format!("{}μs", duration / NANOS_PER_MICRO)
    } else if duration < NANOS_PER_SECOND {
        format!("{}ms", duration / NANOS_PER_MILLIS)
    } else {
        let seconds = duration / NANOS_PER_SECOND;
        if seconds < 60 {
            format!("{}s", seconds)
        } else if seconds < 3600 {
            format!("{}m", seconds / 60)
        } else if seconds < 86400 {
            format!("{}h", seconds / 3600)
        } else {
            format!("{}d", seconds / 86400)
        }
    }
}

pub fn parse_duration(s: &str) -> Option<Timestamp> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }

    let mut chars = s.chars().peekable();
    let mut total = 0i64;

    while chars.peek().is_some() {
        let mut num_str = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() {
                num_str.push(c);
                chars.next();
            } else {
                break;
            }
        }

        let num: i64 = num_str.parse().ok()?;

        let unit = chars.next()?;
        let multiplier = match unit {
            'n' => {
                if chars.next() != Some('s') {
                    return None;
                }
                1
            }
            'u' | 'μ' => {
                if chars.next() != Some('s') {
                    return None;
                }
                NANOS_PER_MICRO
            }
            'm' => {
                if chars.peek() == Some(&'s') {
                    chars.next();
                    NANOS_PER_MILLIS
                } else {
                    60 * NANOS_PER_SECOND
                }
            }
            's' => NANOS_PER_SECOND,
            'h' => 3600 * NANOS_PER_SECOND,
            'd' => 86400 * NANOS_PER_SECOND,
            'w' => 7 * 86400 * NANOS_PER_SECOND,
            'y' => 365 * 86400 * NANOS_PER_SECOND,
            _ => return None,
        };

        total += num * multiplier;
    }

    Some(total)
}

pub fn format_timestamp(ts: Timestamp) -> String {
    if let Some(dt) = timestamp_to_datetime(ts) {
        dt.format("%Y-%m-%dT%H:%M:%S%.9fZ").to_string()
    } else {
        format!("{}", ts)
    }
}

pub fn labelset_from_map(map: std::collections::HashMap<String, String>) -> LabelSet {
    let labels: Vec<Label> = map
        .into_iter()
        .map(|(k, v)| Label::new(k, v))
        .collect();
    LabelSet::new(labels)
}

pub fn is_valid_label_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn is_valid_metric_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_' || first == ':') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
}

pub fn align_timestamp(timestamp: Timestamp, step: Timestamp) -> Timestamp {
    if step <= 0 {
        return timestamp;
    }
    timestamp - (timestamp % step)
}

pub fn generate_series_id(labels: &LabelSet) -> u64 {
    labels.fingerprint()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_duration() {
        assert_eq!(parse_duration("5s"), Some(5 * NANOS_PER_SECOND));
        assert_eq!(parse_duration("1m"), Some(60 * NANOS_PER_SECOND));
        assert_eq!(parse_duration("1h"), Some(3600 * NANOS_PER_SECOND));
        assert_eq!(parse_duration("1d"), Some(86400 * NANOS_PER_SECOND));
        assert_eq!(parse_duration("1ms"), Some(NANOS_PER_MILLIS));
        assert_eq!(parse_duration("1μs"), Some(NANOS_PER_MICRO));
        assert_eq!(parse_duration("1ns"), Some(1));
        assert_eq!(parse_duration("1h30m"), Some(5400 * NANOS_PER_SECOND));
        assert_eq!(parse_duration("invalid"), None);
    }

    #[test]
    fn test_is_valid_label_name() {
        assert!(is_valid_label_name("valid_name"));
        assert!(is_valid_label_name("_private"));
        assert!(!is_valid_label_name("123invalid"));
        assert!(!is_valid_label_name("invalid-name"));
        assert!(!is_valid_label_name(""));
    }

    #[test]
    fn test_align_timestamp() {
        let ts = 1234567890 * NANOS_PER_SECOND;
        let step = 300 * NANOS_PER_SECOND;
        let aligned = align_timestamp(ts, step);
        assert_eq!(aligned % step, 0);
        assert!(aligned <= ts);
        assert!(aligned + step > ts);
    }
}
