use chrono::{DateTime, Local};
use chrono_tz::Tz;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum WorldClockPosition {
    Top,
    #[default]
    Bottom,
}

impl WorldClockPosition {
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldZoneConfig {
    pub label: String,
    pub timezone: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorldClockConfig {
    pub enabled: bool,
    pub position: WorldClockPosition,
    pub zones: Vec<WorldZoneConfig>,
}

impl Default for WorldClockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            position: WorldClockPosition::Bottom,
            zones: vec![
                WorldZoneConfig {
                    label: "HONG KONG".into(),
                    timezone: "Asia/Hong_Kong".into(),
                },
                WorldZoneConfig {
                    label: "TOKYO".into(),
                    timezone: "Asia/Tokyo".into(),
                },
                WorldZoneConfig {
                    label: "LONDON".into(),
                    timezone: "Europe/London".into(),
                },
                WorldZoneConfig {
                    label: "NEW YORK".into(),
                    timezone: "America/New_York".into(),
                },
            ],
        }
    }
}

impl WorldClockConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.zones.is_empty() {
            return Err("'world_clock.zones' must contain at least one entry".into());
        }
        if self.zones.len() > 8 {
            return Err("'world_clock.zones' supports at most 8 entries".into());
        }
        for (index, zone) in self.zones.iter().enumerate() {
            let label = zone.label.trim();
            if label.is_empty() || label.chars().count() > 20 {
                return Err(format!(
                    "'world_clock.zones[{index}].label' must contain 1 to 20 characters"
                ));
            }
            zone.timezone.parse::<Tz>().map_err(|_| {
                format!(
                    "'world_clock.zones[{index}].timezone' is not a valid IANA time zone: {}",
                    zone.timezone
                )
            })?;
        }
        Ok(())
    }
}

#[derive(Debug)]
struct WorldZone {
    label: String,
    timezone: Tz,
}

#[derive(Debug)]
pub struct WorldClock {
    pub enabled: bool,
    pub position: WorldClockPosition,
    zones: Vec<WorldZone>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct WorldTime<'a> {
    pub label: &'a str,
    pub date: String,
    pub time: String,
}

impl WorldClock {
    pub fn from_config(config: &WorldClockConfig) -> Result<Self, String> {
        config.validate()?;
        let zones = config
            .zones
            .iter()
            .map(|zone| {
                Ok(WorldZone {
                    label: zone.label.trim().to_owned(),
                    timezone: zone
                        .timezone
                        .parse::<Tz>()
                        .map_err(|_| format!("invalid IANA time zone: {}", zone.timezone))?,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            enabled: config.enabled,
            position: config.position,
            zones,
        })
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    #[cfg(test)]
    pub fn disabled() -> Self {
        Self::from_config(&WorldClockConfig::default()).expect("default world clock is valid")
    }

    pub fn toggle_position(&mut self) {
        self.position = self.position.toggled();
    }

    pub fn times(
        &self,
        now: &DateTime<Local>,
        twelve_hour: bool,
        show_seconds: bool,
    ) -> Vec<WorldTime<'_>> {
        self.zones
            .iter()
            .map(|zone| {
                let local = now.with_timezone(&zone.timezone);
                let time = match (twelve_hour, show_seconds) {
                    (true, true) => local.format("%I:%M:%S %p").to_string(),
                    (true, false) => local.format("%I:%M %p").to_string(),
                    (false, true) => local.format("%H:%M:%S").to_string(),
                    (false, false) => local.format("%H:%M").to_string(),
                };
                WorldTime {
                    label: &zone.label,
                    date: local.format("%m-%d").to_string(),
                    time,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn rejects_unknown_iana_timezones() {
        let config = WorldClockConfig {
            enabled: true,
            zones: vec![WorldZoneConfig {
                label: "NOWHERE".into(),
                timezone: "Mars/Olympus_Mons".into(),
            }],
            ..WorldClockConfig::default()
        };
        assert!(config.validate().unwrap_err().contains("IANA"));
    }

    #[test]
    fn converts_world_times_with_daylight_saving_rules() {
        let config = WorldClockConfig {
            enabled: true,
            zones: vec![WorldZoneConfig {
                label: "LONDON".into(),
                timezone: "Europe/London".into(),
            }],
            ..WorldClockConfig::default()
        };
        let clock = WorldClock::from_config(&config).unwrap();
        let utc = Utc.with_ymd_and_hms(2026, 8, 15, 12, 0, 0).unwrap();
        let local = utc.with_timezone(&Local);
        assert_eq!(clock.times(&local, false, false)[0].time, "13:00");
    }
}
