use std::{fs, path::Path, time::Duration};

use chrono::{DateTime, Local, Timelike};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

const MINUTES_PER_DAY: usize = 24 * 60;
const REFRESH_STEPS: [u64; 6] = [5, 15, 30, 60, 5 * 60, 15 * 60];
const EMBEDDED_SOURCE: &str = include_str!("../litclock_annotated.md");

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum LiteraryPosition {
    Top,
    #[default]
    Bottom,
}

impl LiteraryPosition {
    pub const fn toggled(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Top => "TOP",
            Self::Bottom => "BOTTOM",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Excerpt {
    minute: u16,
    pub time_phrase: String,
    pub quote: String,
    pub title: String,
    pub author: String,
    pub rating: String,
}

#[derive(Clone, Copy, Debug)]
pub struct LiterarySelection<'a> {
    pub excerpt: Option<&'a Excerpt>,
}

#[derive(Debug)]
pub struct LiteraryClock {
    pub enabled: bool,
    pub position: LiteraryPosition,
    refresh: Duration,
    entries: Vec<Vec<Excerpt>>,
    entry_count: usize,
}

impl LiteraryClock {
    pub fn load(
        enabled: bool,
        position: LiteraryPosition,
        refresh: Duration,
        source_path: Option<&Path>,
    ) -> Result<Self, String> {
        if refresh.is_zero() {
            return Err("literary refresh interval must be greater than zero".into());
        }
        let owned_source;
        let source = if let Some(path) = source_path {
            owned_source = fs::read_to_string(path).map_err(|error| {
                format!(
                    "failed to read literary clock source '{}': {error}",
                    path.display()
                )
            })?;
            owned_source.as_str()
        } else {
            EMBEDDED_SOURCE
        };

        let (entries, entry_count) = parse_source(source)?;
        Ok(Self {
            enabled,
            position,
            refresh,
            entries,
            entry_count,
        })
    }

    #[cfg(test)]
    pub fn disabled() -> Self {
        Self::load(
            false,
            LiteraryPosition::Bottom,
            Duration::from_secs(30),
            None,
        )
        .expect("embedded literary source is valid")
    }

    pub fn current(&self, now: &DateTime<Local>) -> Option<LiterarySelection<'_>> {
        if !self.enabled {
            return None;
        }
        let requested = (now.hour() * 60 + now.minute()) as usize;
        let candidates = &self.entries[requested];
        if candidates.is_empty() {
            return Some(LiterarySelection { excerpt: None });
        }
        let bucket = now.timestamp().div_euclid(self.refresh.as_secs() as i64) as u64;
        let index = selection_hash(bucket, requested as u64) as usize % candidates.len();
        Some(LiterarySelection {
            excerpt: Some(&candidates[index]),
        })
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    pub fn toggle_position(&mut self) {
        self.position = self.position.toggled();
    }

    pub fn step_refresh(&mut self, direction: i8) {
        let seconds = self.refresh.as_secs();
        let next = if direction >= 0 {
            REFRESH_STEPS
                .iter()
                .copied()
                .find(|candidate| *candidate > seconds)
                .unwrap_or(REFRESH_STEPS[0])
        } else {
            REFRESH_STEPS
                .iter()
                .copied()
                .rev()
                .find(|candidate| *candidate < seconds)
                .unwrap_or(*REFRESH_STEPS.last().expect("refresh steps are non-empty"))
        };
        self.refresh = Duration::from_secs(next);
    }

    pub fn refresh_label(&self) -> String {
        let seconds = self.refresh.as_secs();
        if seconds % 60 == 0 {
            format!("{}m", seconds / 60)
        } else {
            format!("{seconds}s")
        }
    }

    pub const fn refresh_interval(&self) -> Duration {
        self.refresh
    }

    pub const fn entry_count(&self) -> usize {
        self.entry_count
    }
}

pub fn parse_refresh_interval(input: &str) -> Result<Duration, String> {
    let duration = crate::app::parse_duration(input)?;
    if duration.is_zero() {
        return Err("refresh interval must be greater than zero".into());
    }
    Ok(duration)
}

fn parse_source(source: &str) -> Result<(Vec<Vec<Excerpt>>, usize), String> {
    let mut entries = vec![Vec::new(); MINUTES_PER_DAY];
    let mut count = 0;

    for (line_index, raw_line) in source.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || !line.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let fields: Vec<_> = line.split('|').collect();
        if fields.len() != 6 {
            return Err(format!(
                "literary source line {} has {} fields; expected 6",
                line_index + 1,
                fields.len()
            ));
        }
        let minute = parse_time(fields[0])
            .map_err(|error| format!("literary source line {} has {error}", line_index + 1))?;
        entries[minute as usize].push(Excerpt {
            minute,
            time_phrase: clean_text(fields[1]),
            quote: clean_text(fields[2]),
            title: clean_text(fields[3]),
            author: clean_text(fields[4]),
            rating: fields[5].trim().to_owned(),
        });
        count += 1;
    }

    if count == 0 {
        return Err("literary source contains no HH:MM entries".into());
    }
    Ok((entries, count))
}

fn parse_time(value: &str) -> Result<u16, &'static str> {
    let Some((hour, minute)) = value.split_once(':') else {
        return Err("an invalid time");
    };
    let hour: u16 = hour.parse().map_err(|_| "an invalid hour")?;
    let minute: u16 = minute.parse().map_err(|_| "an invalid minute")?;
    if hour >= 24 || minute >= 60 {
        return Err("a time outside 00:00-23:59");
    }
    Ok(hour * 60 + minute)
}

fn clean_text(value: &str) -> String {
    value
        .replace("<br/>", " ")
        .replace("<br />", " ")
        .replace("<br>", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn selection_hash(mut value: u64, minute: u64) -> u64 {
    value ^= minute.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const SOURCE: &str = "\
00:00|midnight|At midnight the bell rang.<br/>Then all was still.|The Bell|A. Writer|sfw\n\
00:00|twelve|It struck twelve.|Another Book|B. Writer|unknown\n\
00:02|two minutes past midnight|Two minutes had passed.|A Third Book|C. Writer|sfw";

    #[test]
    fn parses_pipe_records_and_cleans_breaks() {
        let (entries, count) = parse_source(SOURCE).expect("valid source");
        assert_eq!(count, 3);
        assert_eq!(
            entries[0][0].quote,
            "At midnight the bell rang. Then all was still."
        );
        assert_eq!(entries[2][0].minute, 2);
    }

    #[test]
    fn missing_minutes_return_a_placeholder_selection() {
        let (entries, entry_count) = parse_source(SOURCE).expect("valid source");
        let clock = LiteraryClock {
            enabled: true,
            position: LiteraryPosition::Bottom,
            refresh: Duration::from_secs(30),
            entries,
            entry_count,
        };
        let time = Local
            .with_ymd_and_hms(2026, 8, 15, 0, 1, 0)
            .single()
            .expect("valid local time");
        let selected = clock.current(&time).expect("placeholder selection");
        assert!(selected.excerpt.is_none());
    }

    #[test]
    fn refresh_steps_wrap_in_both_directions() {
        let mut clock = LiteraryClock::disabled();
        clock.refresh = Duration::from_secs(15 * 60);
        clock.step_refresh(1);
        assert_eq!(clock.refresh_label(), "5s");
        clock.step_refresh(-1);
        assert_eq!(clock.refresh_label(), "15m");
    }

    #[test]
    fn embedded_source_has_expected_coverage() {
        let clock = LiteraryClock::disabled();
        let covered = clock
            .entries
            .iter()
            .filter(|entries| !entries.is_empty())
            .count();
        assert!(clock.entry_count() >= 3_600);
        assert!(covered >= 1_400);
    }
}
