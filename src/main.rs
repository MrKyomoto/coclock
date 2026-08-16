mod app;
mod audio;
mod config;
mod digits;
mod layout;
mod literary;
mod theme;
mod todo;
mod ui;
mod world;

use std::{
    error::Error,
    io,
    path::PathBuf,
    time::{Duration, Instant},
};

use app::{App, DisplayMode, parse_duration};
use audio::AudioPlayer;
use chrono::Local;
use clap::Parser;
use config::{Config, ConfigChange, ConfigStore};
use crossterm::{
    cursor::{Hide, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use layout::{ClockRenderer, DigitSpacing};
use literary::{LiteraryClock, LiteraryPosition, parse_refresh_interval};
use ratatui::{Terminal, backend::CrosstermBackend};
use theme::{CustomTheme, ThemeId, load_custom_theme};
use todo::TodoList;
use world::{WorldClock, WorldClockPosition};

#[derive(Debug, Parser)]
#[command(
    name = "coclock",
    version,
    about = "A terminal clock made from 144 tiny analog clocks"
)]
struct Cli {
    /// Use another JSON config file instead of the platform default.
    #[arg(long, value_name = "FILE", conflicts_with = "no_config")]
    config: Option<PathBuf>,

    /// Ignore the global config and do not save runtime setting changes.
    #[arg(long)]
    no_config: bool,

    /// Start in 12-hour mode.
    #[arg(long = "12h", conflicts_with = "twenty_four_hour")]
    twelve_hour: bool,

    /// Start in 24-hour mode, overriding the saved format.
    #[arg(long = "24h", conflicts_with = "twelve_hour")]
    twenty_four_hour: bool,

    /// Disable the smooth clockwise hand choreography.
    #[arg(long, conflicts_with = "animation")]
    no_animation: bool,

    /// Enable hand animation, overriding the saved setting.
    #[arg(long, conflicts_with = "no_animation")]
    animation: bool,

    /// Thickness of the Braille clock hands, from 1 (thin) to 5 (heavy).
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=5))]
    hand_thickness: Option<u8>,

    /// Initial color theme.
    #[arg(long, value_enum)]
    theme: Option<ThemeId>,

    /// Load and activate a custom JSON theme.
    #[arg(long, value_name = "FILE")]
    theme_file: Option<PathBuf>,

    /// Initial display mode.
    #[arg(long, value_enum)]
    mode: Option<DisplayMode>,

    /// Countdown preset, such as 5m, 90s, 01:30 or 1h30m.
    #[arg(long, value_parser = parse_duration)]
    countdown: Option<Duration>,

    /// Pomodoro focus duration, such as 25m or 1500s.
    #[arg(long, value_parser = parse_duration)]
    pomodoro: Option<Duration>,

    /// Pomodoro break duration, such as 5m or 300s.
    #[arg(long, value_parser = parse_duration)]
    pomodoro_break: Option<Duration>,

    /// Enable Pomodoro notification sounds.
    #[arg(long, conflicts_with = "no_sound")]
    sound: bool,

    /// Disable Pomodoro notification sounds.
    #[arg(long, conflicts_with = "sound")]
    no_sound: bool,

    /// Enable excerpts that mention the current time.
    #[arg(long, alias = "literary", conflicts_with = "no_literary_clock")]
    literary_clock: bool,

    /// Disable literary excerpts, overriding the saved setting.
    #[arg(long, conflicts_with = "literary_clock")]
    no_literary_clock: bool,

    /// Place the literary excerpt above or below the clock.
    #[arg(long, value_enum)]
    literary_position: Option<LiteraryPosition>,

    /// How often another excerpt may be selected.
    #[arg(long, value_parser = parse_refresh_interval)]
    literary_refresh: Option<Duration>,

    /// Load literary excerpts from another annotated pipe-delimited file.
    #[arg(long, value_name = "FILE")]
    literary_source: Option<PathBuf>,

    /// Enable the configured world clocks.
    #[arg(long, conflicts_with = "no_world_clock")]
    world_clock: bool,

    /// Disable world clocks, overriding the saved setting.
    #[arg(long, conflicts_with = "world_clock")]
    no_world_clock: bool,

    /// Place the world clock row above or below the main clock.
    #[arg(long, value_enum)]
    world_clock_position: Option<WorldClockPosition>,

    /// Show seconds in clock mode, overriding the saved layout.
    #[arg(long, conflicts_with = "hide_seconds")]
    show_seconds: bool,

    /// Hide seconds in clock mode.
    #[arg(long, conflicts_with = "show_seconds")]
    hide_seconds: bool,

    /// Select automatic, Braille, or compact rendering.
    #[arg(long, value_enum)]
    renderer: Option<ClockRenderer>,

    /// Select tight, normal, or wide digit spacing.
    #[arg(long, value_enum)]
    digit_spacing: Option<DigitSpacing>,

    /// Show inactive clock hands, overriding the saved layout.
    #[arg(long, conflicts_with = "hide_inactive_hands")]
    show_inactive_hands: bool,

    /// Hide inactive clock hands.
    #[arg(long, conflicts_with = "show_inactive_hands")]
    hide_inactive_hands: bool,

    /// Maximum redraw rate.
    #[arg(long, value_parser = clap::value_parser!(u8).range(1..=60))]
    fps: Option<u8>,
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let mut config_store = ConfigStore::open(cli.config.as_deref(), cli.no_config)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let mut settings = config_store.config().clone();
    apply_cli_overrides(&mut settings, &cli);
    settings
        .validate()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let custom_theme = settings
        .theme_file
        .as_deref()
        .map(load_custom_theme)
        .transpose()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let literary = LiteraryClock::load(
        settings.literary_clock,
        settings.literary_position,
        Duration::from_secs(settings.literary_refresh_seconds),
        settings.literary_source.as_deref(),
    )
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let world_clock = WorldClock::from_config(&settings.world_clock)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let todos = TodoList::from_items(settings.todos.clone())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    config_store.set_runtime_context(&settings);
    run(
        settings,
        custom_theme,
        literary,
        world_clock,
        todos,
        config_store,
    )?;
    Ok(())
}

fn apply_cli_overrides(settings: &mut Config, cli: &Cli) {
    if cli.twelve_hour {
        settings.twelve_hour = true;
    } else if cli.twenty_four_hour {
        settings.twelve_hour = false;
    }
    if cli.no_animation {
        settings.animation = false;
    } else if cli.animation {
        settings.animation = true;
    }
    if let Some(hand_thickness) = cli.hand_thickness {
        settings.hand_thickness = hand_thickness;
    }
    if let Some(theme) = cli.theme {
        settings.theme = theme;
        settings.use_custom_theme = false;
    }
    if let Some(theme_file) = &cli.theme_file {
        settings.theme_file = Some(theme_file.clone());
        settings.use_custom_theme = true;
    }
    if let Some(mode) = cli.mode {
        settings.mode = mode;
    }
    if let Some(countdown) = cli.countdown {
        settings.countdown_seconds = countdown.as_secs();
    }
    if let Some(pomodoro) = cli.pomodoro {
        settings.pomodoro_seconds = pomodoro.as_secs();
    }
    if let Some(pomodoro_break) = cli.pomodoro_break {
        settings.pomodoro_break_seconds = pomodoro_break.as_secs();
    }
    if cli.sound {
        settings.sound_enabled = true;
    } else if cli.no_sound {
        settings.sound_enabled = false;
    }
    if cli.literary_clock {
        settings.literary_clock = true;
    } else if cli.no_literary_clock {
        settings.literary_clock = false;
    }
    if let Some(position) = cli.literary_position {
        settings.literary_position = position;
    }
    if let Some(refresh) = cli.literary_refresh {
        settings.literary_refresh_seconds = refresh.as_secs();
    }
    if let Some(source) = &cli.literary_source {
        settings.literary_source = Some(source.clone());
    }
    if cli.world_clock {
        settings.world_clock.enabled = true;
    } else if cli.no_world_clock {
        settings.world_clock.enabled = false;
    }
    if let Some(position) = cli.world_clock_position {
        settings.world_clock.position = position;
    }
    if cli.show_seconds {
        settings.layout.show_seconds = true;
    } else if cli.hide_seconds {
        settings.layout.show_seconds = false;
    }
    if let Some(renderer) = cli.renderer {
        settings.layout.renderer = renderer;
    }
    if let Some(spacing) = cli.digit_spacing {
        settings.layout.digit_spacing = spacing;
    }
    if cli.show_inactive_hands {
        settings.layout.show_inactive_hands = true;
    } else if cli.hide_inactive_hands {
        settings.layout.show_inactive_hands = false;
    }
    if let Some(fps) = cli.fps {
        settings.fps = fps;
    }
}

fn run(
    settings: Config,
    custom_theme: Option<CustomTheme>,
    literary: LiteraryClock,
    world_clock: WorldClock,
    todos: TodoList,
    mut config_store: ConfigStore,
) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    if let Err(error) = execute!(stdout, EnterAlternateScreen, Hide) {
        let _ = disable_raw_mode();
        return Err(error);
    }
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut audio = AudioPlayer::new(settings.sound_enabled);

    let now = Instant::now();
    let mut app = App::new(
        Local::now(),
        now,
        settings.theme,
        custom_theme,
        settings.use_custom_theme,
        literary,
        world_clock,
        settings.layout,
        todos,
        settings.twelve_hour,
        settings.animation,
        settings.hand_thickness,
        settings.mode,
        Duration::from_secs(settings.countdown_seconds),
        Duration::from_secs(settings.pomodoro_seconds),
        Duration::from_secs(settings.pomodoro_break_seconds),
        settings.sound_enabled,
    );
    let frame_time = Duration::from_secs_f64(1.0 / f64::from(settings.fps));

    while !app.should_quit {
        let frame_started = Instant::now();
        app.tick(Local::now(), frame_started);
        if app.take_todo_dirty() {
            config_store
                .sync(ConfigChange::Todos, &app)
                .map_err(io::Error::other)?;
        }
        if let Some(cue) = app.take_sound_cue() {
            audio.play(cue);
        }
        terminal.draw(|frame| ui::render(frame, &app, frame_started))?;

        let timeout = frame_time.saturating_sub(frame_started.elapsed());
        if event::poll(timeout)? {
            let event = event::read()?;
            let change = handle_event(&mut app, event);
            if change == ConfigChange::SoundEnabled {
                audio.set_enabled(app.sound_enabled);
            }
            config_store.sync(change, &app).map_err(io::Error::other)?;
        }
    }

    Ok(())
}

fn handle_event(app: &mut App, event: Event) -> ConfigChange {
    let Event::Key(KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        ..
    }) = event
    else {
        return ConfigChange::None;
    };

    if modifiers.contains(KeyModifiers::CONTROL) && matches!(code, KeyCode::Char('c')) {
        app.should_quit = true;
        return ConfigChange::None;
    }

    if app.todo_open {
        return handle_todo_event(app, code, modifiers);
    }

    if app.show_help {
        match code {
            KeyCode::Char('?') | KeyCode::Esc => app.show_help = false,
            KeyCode::Char('q') => app.should_quit = true,
            _ => {}
        }
        return ConfigChange::None;
    }

    let now = Instant::now();
    match code {
        KeyCode::Char('q') | KeyCode::Esc => {
            app.should_quit = true;
            ConfigChange::None
        }
        KeyCode::Char(' ') => {
            app.toggle_pause(Local::now(), now);
            ConfigChange::None
        }
        KeyCode::Char('a') => {
            app.toggle_animation(now);
            ConfigChange::Animation
        }
        KeyCode::Char('b') => {
            app.cycle_hand_thickness();
            ConfigChange::HandThickness
        }
        KeyCode::Char('f') => {
            app.toggle_hour_format(now);
            ConfigChange::HourFormat
        }
        KeyCode::Char('t') => {
            app.cycle_theme();
            ConfigChange::Theme
        }
        KeyCode::Char('n') => {
            app.toggle_sound();
            ConfigChange::SoundEnabled
        }
        KeyCode::Char('l') => {
            app.literary.toggle();
            ConfigChange::LiteraryEnabled
        }
        KeyCode::Char('p') => {
            app.literary.toggle_position();
            ConfigChange::LiteraryPosition
        }
        KeyCode::Char('[') => {
            app.literary.step_refresh(-1);
            ConfigChange::LiteraryRefresh
        }
        KeyCode::Char(']') => {
            app.literary.step_refresh(1);
            ConfigChange::LiteraryRefresh
        }
        KeyCode::Char('w') => {
            app.world_clock.toggle();
            ConfigChange::WorldClockEnabled
        }
        KeyCode::Char('o') => {
            app.world_clock.toggle_position();
            ConfigChange::WorldClockPosition
        }
        KeyCode::Char('s') => {
            app.layout.toggle_seconds();
            ConfigChange::LayoutSeconds
        }
        KeyCode::Char('v') => {
            app.layout.cycle_renderer();
            ConfigChange::LayoutRenderer
        }
        KeyCode::Char('d') => {
            app.layout.cycle_digit_spacing();
            ConfigChange::LayoutSpacing
        }
        KeyCode::Char('i') => {
            app.layout.toggle_inactive_hands();
            ConfigChange::LayoutInactiveHands
        }
        KeyCode::Char('x') => {
            app.todo_open = true;
            ConfigChange::None
        }
        KeyCode::Char('c') => {
            if app.todo.complete_preview(Local::now().fixed_offset()) {
                ConfigChange::Todos
            } else {
                ConfigChange::None
            }
        }
        KeyCode::Char('m') => {
            app.cycle_mode(now);
            ConfigChange::Mode
        }
        KeyCode::Char('1') => set_mode(app, DisplayMode::Clock, now),
        KeyCode::Char('2') => set_mode(app, DisplayMode::Stopwatch, now),
        KeyCode::Char('3') => set_mode(app, DisplayMode::Countdown, now),
        KeyCode::Char('4') => set_mode(app, DisplayMode::Pomodoro, now),
        KeyCode::Char('r') => {
            app.reset_current_mode(now);
            ConfigChange::None
        }
        KeyCode::Char('z') => {
            app.focus_mode = !app.focus_mode;
            ConfigChange::None
        }
        KeyCode::Up | KeyCode::Char('+') | KeyCode::Char('=') => adjust_countdown(app, 1, now),
        KeyCode::Down | KeyCode::Char('-') => adjust_countdown(app, -1, now),
        KeyCode::Right => {
            app.move_countdown_cursor(1);
            ConfigChange::None
        }
        KeyCode::Left => {
            app.move_countdown_cursor(-1);
            ConfigChange::None
        }
        KeyCode::Char('?') => {
            app.show_help = true;
            ConfigChange::None
        }
        _ => ConfigChange::None,
    }
}

fn handle_todo_event(app: &mut App, code: KeyCode, modifiers: KeyModifiers) -> ConfigChange {
    if app.todo.is_editing() {
        return match code {
            KeyCode::Esc => {
                app.todo.cancel_add();
                ConfigChange::None
            }
            KeyCode::Enter => {
                if app.todo.submit_add() {
                    ConfigChange::Todos
                } else {
                    ConfigChange::None
                }
            }
            KeyCode::Backspace => {
                app.todo.pop_char();
                ConfigChange::None
            }
            KeyCode::Char(character)
                if !modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                app.todo.push_char(character);
                ConfigChange::None
            }
            _ => ConfigChange::None,
        };
    }

    if !matches!(code, KeyCode::Char('d') | KeyCode::Delete) {
        app.clear_todo_notice();
    }

    match code {
        KeyCode::Char('x') | KeyCode::Esc => {
            app.todo_open = false;
            ConfigChange::None
        }
        KeyCode::Char('a') => {
            app.todo.begin_add();
            ConfigChange::None
        }
        KeyCode::Char('f') => {
            if app.start_pomodoro_for_selected(Instant::now()) {
                app.todo_open = false;
                ConfigChange::Mode
            } else {
                ConfigChange::None
            }
        }
        KeyCode::Tab | KeyCode::BackTab => {
            app.todo.toggle_view();
            ConfigChange::None
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.todo.move_selection(-1);
            ConfigChange::None
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.todo.move_selection(1);
            ConfigChange::None
        }
        KeyCode::Char(' ') => {
            if app.todo.toggle_selected(Local::now().fixed_offset()) {
                ConfigChange::Todos
            } else {
                ConfigChange::None
            }
        }
        KeyCode::Char('d') | KeyCode::Delete => {
            if app.delete_selected_todo() {
                ConfigChange::Todos
            } else {
                ConfigChange::None
            }
        }
        _ => ConfigChange::None,
    }
}

fn set_mode(app: &mut App, mode: DisplayMode, now: Instant) -> ConfigChange {
    if app.mode == mode {
        ConfigChange::None
    } else {
        app.set_mode(mode, now);
        ConfigChange::Mode
    }
}

fn adjust_countdown(app: &mut App, direction: i8, now: Instant) -> ConfigChange {
    if app.mode == DisplayMode::Countdown && app.paused {
        app.adjust_countdown_digit(direction, now);
        ConfigChange::Countdown
    } else {
        ConfigChange::None
    }
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use crossterm::event::KeyEvent;

    fn test_app() -> App {
        let wall_time = Local
            .with_ymd_and_hms(2026, 8, 14, 12, 34, 56)
            .single()
            .expect("valid local time");
        App::new(
            wall_time,
            Instant::now(),
            ThemeId::TokyoNight,
            None,
            false,
            LiteraryClock::disabled(),
            WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            Duration::from_secs(300),
            Duration::from_secs(1500),
            Duration::from_secs(300),
            true,
        )
    }

    #[test]
    fn focus_mode_is_toggled_by_z_without_blocking_shortcuts() {
        let mut app = test_app();
        let press = |app: &mut App, code| {
            handle_event(app, Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
        };

        press(&mut app, KeyCode::Char('z'));
        assert!(app.focus_mode);

        assert_eq!(
            press(&mut app, KeyCode::Char('w')),
            ConfigChange::WorldClockEnabled
        );
        assert!(app.world_clock.enabled);
        assert!(app.focus_mode);

        assert_eq!(
            press(&mut app, KeyCode::Char('l')),
            ConfigChange::LiteraryEnabled
        );
        assert!(app.literary.enabled);
        assert!(app.focus_mode);

        assert_eq!(
            press(&mut app, KeyCode::Char('n')),
            ConfigChange::SoundEnabled
        );
        assert!(!app.sound_enabled);
        assert!(app.focus_mode);

        press(&mut app, KeyCode::Char('x'));
        assert!(app.todo_open);
        assert!(app.focus_mode);
        press(&mut app, KeyCode::Char('x'));
        assert!(!app.todo_open);
        assert!(app.focus_mode);

        press(&mut app, KeyCode::Char('z'));
        assert!(!app.focus_mode);
    }

    #[test]
    fn numeric_shortcuts_select_timer_modes() {
        let mut app = test_app();
        handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE)),
        );
        assert_eq!(app.mode, DisplayMode::Stopwatch);
        handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE)),
        );
        assert_eq!(app.mode, DisplayMode::Countdown);
        handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE)),
        );
        assert_eq!(app.mode, DisplayMode::Pomodoro);
    }

    #[test]
    fn literary_shortcuts_toggle_and_reconfigure_excerpts() {
        let mut app = test_app();
        assert!(!app.literary.enabled);
        handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE)),
        );
        assert!(app.literary.enabled);

        let original_position = app.literary.position;
        handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE)),
        );
        assert_ne!(app.literary.position, original_position);

        let original_refresh = app.literary.refresh_label();
        handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE)),
        );
        assert_ne!(app.literary.refresh_label(), original_refresh);
    }

    #[test]
    fn thickness_shortcut_cycles_the_hand_weight() {
        let mut app = test_app();
        let change = handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE)),
        );
        assert_eq!(app.hand_thickness, 2);
        assert_eq!(change, ConfigChange::HandThickness);
    }

    #[test]
    fn cli_values_override_config_while_omitted_values_are_preserved() {
        let cli = Cli::try_parse_from([
            "coclock",
            "--24h",
            "--animation",
            "--hand-thickness",
            "4",
            "--mode",
            "countdown",
            "--world-clock",
            "--renderer",
            "compact",
            "--hide-seconds",
            "--pomodoro",
            "45m",
            "--pomodoro-break",
            "10m",
            "--no-sound",
        ])
        .expect("valid CLI");
        let mut settings = Config {
            twelve_hour: true,
            animation: false,
            hand_thickness: 2,
            theme: ThemeId::Nord,
            ..Config::default()
        };
        apply_cli_overrides(&mut settings, &cli);
        assert!(!settings.twelve_hour);
        assert!(settings.animation);
        assert_eq!(settings.hand_thickness, 4);
        assert_eq!(settings.mode, DisplayMode::Countdown);
        assert_eq!(settings.theme, ThemeId::Nord);
        assert!(settings.world_clock.enabled);
        assert_eq!(settings.layout.renderer, ClockRenderer::Compact);
        assert!(!settings.layout.show_seconds);
        assert_eq!(settings.pomodoro_seconds, 45 * 60);
        assert_eq!(settings.pomodoro_break_seconds, 10 * 60);
        assert!(!settings.sound_enabled);
    }

    #[test]
    fn world_clock_and_layout_shortcuts_report_persisted_changes() {
        let mut app = test_app();
        let world_change = handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE)),
        );
        assert!(app.world_clock.enabled);
        assert_eq!(world_change, ConfigChange::WorldClockEnabled);

        let seconds_change = handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE)),
        );
        assert_eq!(app.formatted_time(), "12:34");
        assert_eq!(seconds_change, ConfigChange::LayoutSeconds);
    }

    #[test]
    fn todo_panel_adds_toggles_and_deletes_without_triggering_global_keys() {
        let mut app = test_app();
        let press = |app: &mut App, code| {
            handle_event(app, Event::Key(KeyEvent::new(code, KeyModifiers::NONE)))
        };

        assert_eq!(press(&mut app, KeyCode::Char('x')), ConfigChange::None);
        assert!(app.todo_open);
        press(&mut app, KeyCode::Char('a'));
        for character in "quit later".chars() {
            press(&mut app, KeyCode::Char(character));
        }
        assert!(!app.should_quit, "q inside TODO input must remain text");
        assert_eq!(press(&mut app, KeyCode::Enter), ConfigChange::Todos);
        assert_eq!(app.todo.items()[0].text, "quit later");
        assert_eq!(press(&mut app, KeyCode::Char(' ')), ConfigChange::Todos);
        assert!(app.todo.items()[0].done);
        assert!(app.todo.items()[0].completed_at.is_some());
        assert_eq!(app.todo.visible_count(), 0);
        assert_eq!(press(&mut app, KeyCode::Tab), ConfigChange::None);
        assert_eq!(app.todo.visible_count(), 1);
        assert_eq!(press(&mut app, KeyCode::Char('d')), ConfigChange::Todos);
        assert!(app.todo.items().is_empty());
        press(&mut app, KeyCode::Char('x'));
        assert!(!app.todo_open);
    }

    #[test]
    fn main_screen_shortcut_completes_the_previewed_todo() {
        let mut app = test_app();
        app.todo.begin_add();
        for character in "quick task".chars() {
            app.todo.push_char(character);
        }
        assert!(app.todo.submit_add());

        let change = handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE)),
        );
        assert_eq!(change, ConfigChange::Todos);
        assert!(app.todo.items()[0].done);
        assert!(app.todo.items()[0].completed_at.is_some());
        assert!(app.todo.preview_item().is_none());
    }

    #[test]
    fn todo_focus_shortcut_starts_a_bound_pomodoro() {
        let mut app = test_app();
        app.todo.begin_add();
        for character in "focus task".chars() {
            app.todo.push_char(character);
        }
        assert!(app.todo.submit_add());
        app.todo_open = true;

        let change = handle_event(
            &mut app,
            Event::Key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE)),
        );
        assert_eq!(change, ConfigChange::Mode);
        assert_eq!(app.mode, DisplayMode::Pomodoro);
        assert_eq!(app.pomodoro_task_text(), Some("focus task"));
        assert!(!app.todo_open);
        assert!(!app.paused);
    }
}
