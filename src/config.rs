use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    app::{App, DisplayMode},
    layout::DisplayLayout,
    literary::LiteraryPosition,
    theme::ThemeId,
    todo::{TodoItem, validate_items},
    world::WorldClockConfig,
};

const MAX_TIMER_SECONDS: u64 = 99 * 60 * 60 + 59 * 60 + 59;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub twelve_hour: bool,
    pub animation: bool,
    pub hand_thickness: u8,
    pub theme: ThemeId,
    pub theme_file: Option<PathBuf>,
    pub use_custom_theme: bool,
    pub mode: DisplayMode,
    pub countdown_seconds: u64,
    pub pomodoro_seconds: u64,
    pub pomodoro_break_seconds: u64,
    pub sound_enabled: bool,
    pub literary_clock: bool,
    pub literary_position: LiteraryPosition,
    pub literary_refresh_seconds: u64,
    pub literary_source: Option<PathBuf>,
    pub world_clock: WorldClockConfig,
    pub layout: DisplayLayout,
    pub todos: Vec<TodoItem>,
    pub fps: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            twelve_hour: false,
            animation: true,
            hand_thickness: 1,
            theme: ThemeId::TokyoNight,
            theme_file: None,
            use_custom_theme: false,
            mode: DisplayMode::Clock,
            countdown_seconds: 5 * 60,
            pomodoro_seconds: 25 * 60,
            pomodoro_break_seconds: 5 * 60,
            sound_enabled: true,
            literary_clock: false,
            literary_position: LiteraryPosition::Bottom,
            literary_refresh_seconds: 30,
            literary_source: None,
            world_clock: WorldClockConfig::default(),
            layout: DisplayLayout::default(),
            todos: Vec::new(),
            fps: 30,
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=5).contains(&self.hand_thickness) {
            return Err("'hand_thickness' must be between 1 and 5".into());
        }
        if self.countdown_seconds > MAX_TIMER_SECONDS {
            return Err("'countdown_seconds' cannot exceed 359999 (99:59:59)".into());
        }
        if self.pomodoro_seconds == 0 || self.pomodoro_seconds > MAX_TIMER_SECONDS {
            return Err("'pomodoro_seconds' must be between 1 and 359999".into());
        }
        if self.pomodoro_break_seconds == 0 || self.pomodoro_break_seconds > MAX_TIMER_SECONDS {
            return Err("'pomodoro_break_seconds' must be between 1 and 359999".into());
        }
        if self.literary_refresh_seconds == 0 || self.literary_refresh_seconds > MAX_TIMER_SECONDS {
            return Err("'literary_refresh_seconds' must be between 1 and 359999".into());
        }
        if !(1..=60).contains(&self.fps) {
            return Err("'fps' must be between 1 and 60".into());
        }
        if self.use_custom_theme && self.theme_file.is_none() {
            return Err("'use_custom_theme' requires 'theme_file'".into());
        }
        self.world_clock.validate()?;
        validate_items(&self.todos)?;
        Ok(())
    }

    fn resolve_paths(&mut self, base: &Path) {
        resolve_relative_path(&mut self.theme_file, base);
        resolve_relative_path(&mut self.literary_source, base);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigChange {
    None,
    Animation,
    HandThickness,
    HourFormat,
    Theme,
    Mode,
    Countdown,
    SoundEnabled,
    LiteraryEnabled,
    LiteraryPosition,
    LiteraryRefresh,
    WorldClockEnabled,
    WorldClockPosition,
    LayoutSeconds,
    LayoutRenderer,
    LayoutSpacing,
    LayoutInactiveHands,
    Todos,
}

pub struct ConfigStore {
    path: Option<PathBuf>,
    saved: Config,
    runtime_theme_file: Option<PathBuf>,
    runtime_literary_source: Option<PathBuf>,
}

impl ConfigStore {
    pub fn open(custom_path: Option<&Path>, disabled: bool) -> Result<Self, String> {
        if disabled {
            return Ok(Self {
                path: None,
                saved: Config::default(),
                runtime_theme_file: None,
                runtime_literary_source: None,
            });
        }

        let path = match custom_path {
            Some(path) => absolute_path(path)?,
            None => default_config_path()?,
        };
        let exists = path
            .try_exists()
            .map_err(|error| format!("failed to inspect config '{}': {error}", path.display()))?;
        let mut config = if exists {
            let source = fs::read_to_string(&path)
                .map_err(|error| format!("failed to read config '{}': {error}", path.display()))?;
            serde_json::from_str::<Config>(&source)
                .map_err(|error| format!("invalid config '{}': {error}", path.display()))?
        } else {
            Config::default()
        };
        let base = path
            .parent()
            .expect("an absolute configuration path has a parent");
        config.resolve_paths(base);
        config
            .validate()
            .map_err(|error| format!("invalid config '{}': {error}", path.display()))?;

        let store = Self {
            path: Some(path),
            runtime_theme_file: config.theme_file.clone(),
            runtime_literary_source: config.literary_source.clone(),
            saved: config,
        };
        if !exists {
            store.write(&store.saved)?;
        }
        Ok(store)
    }

    pub const fn config(&self) -> &Config {
        &self.saved
    }

    pub fn set_runtime_context(&mut self, effective: &Config) {
        self.runtime_theme_file = effective.theme_file.clone();
        self.runtime_literary_source = effective.literary_source.clone();
    }

    pub fn sync(&mut self, change: ConfigChange, app: &App) -> Result<(), String> {
        if change == ConfigChange::None || self.path.is_none() {
            return Ok(());
        }

        let mut next = self.saved.clone();
        match change {
            ConfigChange::None => return Ok(()),
            ConfigChange::Animation => next.animation = app.animate,
            ConfigChange::HandThickness => next.hand_thickness = app.hand_thickness,
            ConfigChange::HourFormat => next.twelve_hour = app.twelve_hour,
            ConfigChange::Theme => {
                next.theme = app.theme;
                next.theme_file = self.runtime_theme_file.clone();
                next.use_custom_theme = app.custom_theme_active();
            }
            ConfigChange::Mode => next.mode = app.mode,
            ConfigChange::Countdown => {
                next.countdown_seconds = app.countdown_preset().as_secs();
            }
            ConfigChange::SoundEnabled => next.sound_enabled = app.sound_enabled,
            ConfigChange::LiteraryEnabled => {
                next.literary_clock = app.literary.enabled;
                next.literary_source = self.runtime_literary_source.clone();
            }
            ConfigChange::LiteraryPosition => {
                next.literary_position = app.literary.position;
                next.literary_source = self.runtime_literary_source.clone();
            }
            ConfigChange::LiteraryRefresh => {
                next.literary_refresh_seconds = app.literary.refresh_interval().as_secs();
                next.literary_source = self.runtime_literary_source.clone();
            }
            ConfigChange::WorldClockEnabled => {
                next.world_clock.enabled = app.world_clock.enabled;
            }
            ConfigChange::WorldClockPosition => {
                next.world_clock.position = app.world_clock.position;
            }
            ConfigChange::LayoutSeconds => {
                next.layout.show_seconds = app.layout.show_seconds;
            }
            ConfigChange::LayoutRenderer => {
                next.layout.renderer = app.layout.renderer;
            }
            ConfigChange::LayoutSpacing => {
                next.layout.digit_spacing = app.layout.digit_spacing;
            }
            ConfigChange::LayoutInactiveHands => {
                next.layout.show_inactive_hands = app.layout.show_inactive_hands;
            }
            ConfigChange::Todos => next.todos = app.todo.items().to_vec(),
        }
        if next == self.saved {
            return Ok(());
        }
        next.validate()?;
        self.write(&next)?;
        self.saved = next;
        Ok(())
    }

    fn write(&self, config: &Config) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let parent = path
            .parent()
            .expect("an absolute configuration path has a parent");
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "failed to create config directory '{}': {error}",
                parent.display()
            )
        })?;
        let mut source = serde_json::to_string_pretty(config)
            .map_err(|error| format!("failed to serialize config: {error}"))?;
        source.push('\n');
        fs::write(path, source)
            .map_err(|error| format!("failed to save config '{}': {error}", path.display()))
    }
}

fn absolute_path(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        return Ok(path.to_owned());
    }
    env::current_dir()
        .map(|directory| directory.join(path))
        .map_err(|error| format!("failed to resolve '{}': {error}", path.display()))
}

fn resolve_relative_path(path: &mut Option<PathBuf>, base: &Path) {
    if let Some(value) = path
        && value.is_relative()
    {
        *value = base.join(&*value);
    }
}

#[cfg(target_os = "windows")]
fn default_config_path() -> Result<PathBuf, String> {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|root| root.join("coclock").join("config.json"))
        .ok_or_else(|| "cannot locate the config directory because APPDATA is not set".into())
}

#[cfg(target_os = "macos")]
fn default_config_path() -> Result<PathBuf, String> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .map(|root| {
            root.join("Library")
                .join("Application Support")
                .join("coclock")
                .join("config.json")
        })
        .ok_or_else(|| "cannot locate the config directory because HOME is not set".into())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn default_config_path() -> Result<PathBuf, String> {
    if let Some(root) = env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(root).join("coclock").join("config.json"));
    }
    env::var_os("HOME")
        .map(PathBuf::from)
        .map(|root| root.join(".config").join("coclock").join("config.json"))
        .ok_or_else(|| {
            "cannot locate the config directory because XDG_CONFIG_HOME and HOME are not set".into()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use chrono::{Local, TimeZone};

    fn temporary_config() -> (PathBuf, PathBuf) {
        let directory = env::temp_dir().join(format!(
            "coclock-config-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = directory.join("config.json");
        (directory, path)
    }

    #[test]
    fn partial_json_uses_documented_defaults() {
        let config: Config = serde_json::from_str(r#"{"hand_thickness": 4}"#).unwrap();
        assert_eq!(config.hand_thickness, 4);
        assert_eq!(config.theme, ThemeId::TokyoNight);
        assert_eq!(config.countdown_seconds, 300);
        assert_eq!(config.pomodoro_seconds, 1500);
        assert_eq!(config.pomodoro_break_seconds, 300);
        assert!(config.sound_enabled);
        assert!(config.animation);
    }

    #[test]
    fn validation_rejects_unsafe_ranges_and_incomplete_custom_theme() {
        let mut config = Config {
            hand_thickness: 0,
            ..Config::default()
        };
        assert!(config.validate().unwrap_err().contains("hand_thickness"));
        config.hand_thickness = 1;
        config.use_custom_theme = true;
        assert!(config.validate().unwrap_err().contains("theme_file"));
        config.use_custom_theme = false;
        config.pomodoro_seconds = 0;
        assert!(config.validate().unwrap_err().contains("pomodoro_seconds"));
        config.pomodoro_seconds = 1500;
        config.pomodoro_break_seconds = 0;
        assert!(
            config
                .validate()
                .unwrap_err()
                .contains("pomodoro_break_seconds")
        );
    }

    #[test]
    fn opening_a_missing_explicit_path_creates_a_default_config() {
        let (directory, path) = temporary_config();
        let store = ConfigStore::open(Some(&path), false).expect("config is created");
        assert_eq!(store.config(), &Config::default());
        let source = fs::read_to_string(&path).expect("created config is readable");
        assert!(source.contains("\"hand_thickness\": 1"));
        fs::remove_dir_all(directory).expect("temporary config is removed");
    }

    #[test]
    fn runtime_change_is_saved_and_loaded_again() {
        let (directory, path) = temporary_config();
        let mut store = ConfigStore::open(Some(&path), false).expect("config is created");
        let wall_time = Local
            .with_ymd_and_hms(2026, 8, 15, 12, 34, 56)
            .single()
            .expect("valid local time");
        let completed_at = wall_time.fixed_offset();
        let expected_completed_at =
            completed_at.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        let mut app = App::new(
            wall_time,
            Instant::now(),
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::disabled(),
            DisplayLayout::default(),
            crate::todo::TodoList::default(),
            false,
            true,
            1,
            DisplayMode::Clock,
            Duration::from_secs(300),
            Duration::from_secs(1500),
            Duration::from_secs(300),
            true,
        );
        app.cycle_hand_thickness();
        store
            .sync(ConfigChange::HandThickness, &app)
            .expect("runtime setting is saved");
        app.world_clock.toggle();
        store
            .sync(ConfigChange::WorldClockEnabled, &app)
            .expect("world clock setting is saved");
        app.layout.toggle_seconds();
        store
            .sync(ConfigChange::LayoutSeconds, &app)
            .expect("layout setting is saved");
        app.toggle_sound();
        store
            .sync(ConfigChange::SoundEnabled, &app)
            .expect("sound setting is saved");
        app.todo.begin_add();
        for character in "remember me".chars() {
            app.todo.push_char(character);
        }
        assert!(app.todo.submit_add());
        assert!(app.todo.complete_preview(completed_at));
        store
            .sync(ConfigChange::Todos, &app)
            .expect("TODO list is saved");
        let reloaded = ConfigStore::open(Some(&path), false).expect("config reloads");
        assert_eq!(reloaded.config().hand_thickness, 2);
        assert!(reloaded.config().world_clock.enabled);
        assert!(!reloaded.config().layout.show_seconds);
        assert!(!reloaded.config().sound_enabled);
        assert_eq!(reloaded.config().todos[0].text, "remember me");
        assert!(reloaded.config().todos[0].done);
        assert_eq!(
            reloaded.config().todos[0].completed_at.as_deref(),
            Some(expected_completed_at.as_str())
        );
        fs::remove_dir_all(directory).expect("temporary config is removed");
    }
}
