use std::time::{Duration, Instant};

use chrono::{DateTime, Local, Timelike};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::{
    audio::SoundCue,
    digits::{Pose, poses_for_time},
    layout::DisplayLayout,
    literary::LiteraryClock,
    theme::{CustomTheme, ThemeId, ThemePalette},
    todo::TodoList,
    world::WorldClock,
};

const CLOCK_COUNT: usize = 6 * 24;
const TRANSITION_MS: u64 = 460;
const INTRO_MS: u64 = 900;
const MAX_TIMER_SECONDS: u64 = 99 * 60 * 60 + 59 * 60 + 59;
const COUNTDOWN_PLACE_SECONDS: [u64; 6] = [10 * 3600, 3600, 10 * 60, 60, 10, 1];
const MIN_HAND_THICKNESS: u8 = 1;
const MAX_HAND_THICKNESS: u8 = 5;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayMode {
    #[default]
    Clock,
    Stopwatch,
    Countdown,
    Pomodoro,
}

impl DisplayMode {
    pub const fn next(self) -> Self {
        match self {
            Self::Clock => Self::Stopwatch,
            Self::Stopwatch => Self::Countdown,
            Self::Countdown => Self::Pomodoro,
            Self::Pomodoro => Self::Clock,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Clock => "CLOCK",
            Self::Stopwatch => "STOPWATCH",
            Self::Countdown => "COUNTDOWN",
            Self::Pomodoro => "POMODORO",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PomodoroPhase {
    #[default]
    Focus,
    Break,
    Finished,
}

impl PomodoroPhase {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Focus => "FOCUS",
            Self::Break => "BREAK",
            Self::Finished => "COMPLETE",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Motion {
    from: [f64; 2],
    to: [f64; 2],
}

impl Motion {
    const fn at(angles: [f64; 2]) -> Self {
        Self {
            from: angles,
            to: angles,
        }
    }

    fn sample(self, progress: f64) -> [f64; 2] {
        let eased = progress * progress * (3.0 - 2.0 * progress);
        [
            self.from[0] + (self.to[0] - self.from[0]) * eased,
            self.from[1] + (self.to[1] - self.from[1]) * eased,
        ]
    }
}

#[derive(Debug)]
pub struct App {
    pub should_quit: bool,
    pub paused: bool,
    pub show_help: bool,
    pub focus_mode: bool,
    pub animate: bool,
    pub twelve_hour: bool,
    pub hand_thickness: u8,
    pub sound_enabled: bool,
    pub theme: ThemeId,
    pub mode: DisplayMode,
    pub literary: LiteraryClock,
    pub world_clock: WorldClock,
    pub layout: DisplayLayout,
    pub todo_open: bool,
    pub todo: TodoList,
    todo_notice: Option<&'static str>,
    custom_theme: Option<CustomTheme>,
    custom_theme_active: bool,
    wall_time: DateTime<Local>,
    stopwatch_elapsed: Duration,
    countdown_preset: Duration,
    countdown_remaining: Duration,
    countdown_cursor: usize,
    pomodoro_duration: Duration,
    pomodoro_break_duration: Duration,
    pomodoro_remaining: Duration,
    pomodoro_phase: PomodoroPhase,
    pomodoro_task: Option<usize>,
    pending_sound: Option<SoundCue>,
    todo_dirty: bool,
    timer_started: Instant,
    countdown_finished: bool,
    digits: [u8; 6],
    motions: [Motion; CLOCK_COUNT],
    transition_started: Instant,
    transition_duration: Duration,
}

impl App {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        wall_time: DateTime<Local>,
        now: Instant,
        theme: ThemeId,
        custom_theme: Option<CustomTheme>,
        custom_theme_active: bool,
        literary: LiteraryClock,
        world_clock: WorldClock,
        layout: DisplayLayout,
        todo: TodoList,
        twelve_hour: bool,
        animate: bool,
        hand_thickness: u8,
        mode: DisplayMode,
        countdown_preset: Duration,
        pomodoro_duration: Duration,
        pomodoro_break_duration: Duration,
        sound_enabled: bool,
    ) -> Self {
        let countdown_preset = capped_duration(countdown_preset);
        let pomodoro_duration = capped_duration(pomodoro_duration);
        let pomodoro_break_duration = capped_duration(pomodoro_break_duration);
        let digits = match mode {
            DisplayMode::Clock => digits_for_hms(
                wall_time.hour(),
                wall_time.minute(),
                wall_time.second(),
                twelve_hour,
            ),
            DisplayMode::Stopwatch => digits_for_duration(Duration::ZERO),
            DisplayMode::Countdown => digits_for_duration(countdown_preset),
            DisplayMode::Pomodoro => digits_for_duration(pomodoro_duration),
        };
        let target = poses_for_time(digits);
        let mut motions = [Motion::at([0.0, 0.0]); CLOCK_COUNT];

        for (index, pose) in target.into_iter().enumerate() {
            let target = pose.angles();
            motions[index] = if animate {
                let from = [intro_angle(index, 0), intro_angle(index, 1)];
                Motion {
                    from,
                    to: [
                        clockwise_destination(from[0], target[0]),
                        clockwise_destination(from[1], target[1]),
                    ],
                }
            } else {
                Motion::at(target)
            };
        }

        let custom_theme_active = custom_theme_active && custom_theme.is_some();
        Self {
            should_quit: false,
            paused: mode != DisplayMode::Clock,
            show_help: false,
            focus_mode: false,
            animate,
            twelve_hour,
            hand_thickness: hand_thickness.clamp(MIN_HAND_THICKNESS, MAX_HAND_THICKNESS),
            sound_enabled,
            theme,
            mode,
            literary,
            world_clock,
            layout,
            todo_open: false,
            todo,
            todo_notice: None,
            custom_theme,
            custom_theme_active,
            wall_time,
            stopwatch_elapsed: Duration::ZERO,
            countdown_preset,
            countdown_remaining: countdown_preset,
            // Preserve the old ±1 minute default while exposing all six places.
            countdown_cursor: 3,
            pomodoro_duration,
            pomodoro_break_duration,
            pomodoro_remaining: pomodoro_duration,
            pomodoro_phase: PomodoroPhase::Focus,
            pomodoro_task: None,
            pending_sound: None,
            todo_dirty: false,
            timer_started: now,
            countdown_finished: false,
            digits,
            motions,
            transition_started: now,
            transition_duration: Duration::from_millis(if animate { INTRO_MS } else { 0 }),
        }
    }

    pub fn tick(&mut self, wall_time: DateTime<Local>, now: Instant) {
        self.wall_time = wall_time;
        if self.paused {
            return;
        }

        let digits = match self.mode {
            DisplayMode::Clock => self.clock_digits(),
            DisplayMode::Stopwatch => digits_for_duration(self.current_stopwatch(now)),
            DisplayMode::Countdown => {
                let remaining = self.current_countdown(now);
                if remaining.is_zero() {
                    self.countdown_remaining = Duration::ZERO;
                    self.countdown_finished = true;
                    self.paused = true;
                }
                digits_for_duration(remaining)
            }
            DisplayMode::Pomodoro => {
                let remaining = self.advance_pomodoro(now);
                digits_for_duration(remaining)
            }
        };
        if digits != self.digits {
            self.transition_to(digits, now);
        }
    }

    pub fn toggle_pause(&mut self, wall_time: DateTime<Local>, now: Instant) {
        self.wall_time = wall_time;
        match self.mode {
            DisplayMode::Clock => {
                self.paused = !self.paused;
                if !self.paused {
                    self.tick(self.wall_time, now);
                }
            }
            DisplayMode::Stopwatch => {
                if self.paused {
                    self.timer_started = now;
                    self.paused = false;
                } else {
                    self.stopwatch_elapsed = self.current_stopwatch(now);
                    self.paused = true;
                }
            }
            DisplayMode::Countdown => {
                if self.paused {
                    if self.countdown_remaining.is_zero() {
                        self.countdown_remaining = self.countdown_preset;
                    }
                    if !self.countdown_remaining.is_zero() {
                        self.countdown_finished = false;
                        self.timer_started = now;
                        self.paused = false;
                    }
                } else {
                    self.countdown_remaining = self.current_countdown(now);
                    self.paused = true;
                }
            }
            DisplayMode::Pomodoro => {
                if self.paused {
                    if self.pomodoro_phase == PomodoroPhase::Finished {
                        self.pomodoro_phase = PomodoroPhase::Focus;
                        self.pomodoro_remaining = self.pomodoro_duration;
                    }
                    let starts_focus = self.pomodoro_phase == PomodoroPhase::Focus
                        && self.pomodoro_remaining == self.pomodoro_duration;
                    if !self.pomodoro_remaining.is_zero() {
                        self.countdown_finished = false;
                        self.timer_started = now;
                        self.paused = false;
                        if starts_focus {
                            self.pending_sound = Some(SoundCue::Start);
                        }
                    }
                } else {
                    self.pomodoro_remaining = self.current_pomodoro(now);
                    self.paused = true;
                }
            }
        }
    }

    pub fn set_mode(&mut self, mode: DisplayMode, now: Instant) {
        if mode == self.mode {
            return;
        }
        self.freeze_timer(now);
        self.mode = mode;
        self.paused = mode != DisplayMode::Clock;
        self.countdown_finished =
            mode == DisplayMode::Pomodoro && self.pomodoro_phase == PomodoroPhase::Finished;
        self.refresh_display(now);
    }

    pub fn cycle_mode(&mut self, now: Instant) {
        self.set_mode(self.mode.next(), now);
    }

    pub fn reset_current_mode(&mut self, now: Instant) {
        match self.mode {
            DisplayMode::Clock => self.replay_intro(now),
            DisplayMode::Stopwatch => {
                self.stopwatch_elapsed = Duration::ZERO;
                self.paused = true;
                self.timer_started = now;
                self.refresh_display(now);
            }
            DisplayMode::Countdown => {
                self.countdown_remaining = self.countdown_preset;
                self.countdown_finished = false;
                self.paused = true;
                self.timer_started = now;
                self.refresh_display(now);
            }
            DisplayMode::Pomodoro => {
                self.pomodoro_phase = PomodoroPhase::Focus;
                self.pomodoro_remaining = self.pomodoro_duration;
                self.countdown_finished = false;
                self.paused = true;
                self.timer_started = now;
                self.refresh_display(now);
            }
        }
    }

    pub fn start_pomodoro_for_selected(&mut self, now: Instant) -> bool {
        let index = self.todo.selected();
        let Some(item) = self.todo.selected_item() else {
            return false;
        };
        if item.done || self.pomodoro_duration.is_zero() {
            return false;
        }
        self.freeze_timer(now);
        self.mode = DisplayMode::Pomodoro;
        self.pomodoro_task = Some(index);
        self.pomodoro_phase = PomodoroPhase::Focus;
        self.pomodoro_remaining = self.pomodoro_duration;
        self.countdown_finished = false;
        self.timer_started = now;
        self.paused = false;
        self.pending_sound = Some(SoundCue::Start);
        self.refresh_display(now);
        true
    }

    pub fn delete_selected_todo(&mut self) -> bool {
        let selected = self.todo.selected();
        if self.pomodoro_task == Some(selected) {
            if self.mode == DisplayMode::Pomodoro && !self.paused && !self.countdown_finished {
                self.todo_notice =
                    Some("Running Pomodoro protects this task · x close, Space pause, then delete");
                return false;
            }
            self.pomodoro_task = None;
        }
        if !self.todo.delete_selected() {
            return false;
        }
        self.todo_notice = None;
        if let Some(index) = &mut self.pomodoro_task
            && selected < *index
        {
            *index -= 1;
        }
        true
    }

    pub const fn todo_notice(&self) -> Option<&'static str> {
        self.todo_notice
    }

    pub fn clear_todo_notice(&mut self) {
        self.todo_notice = None;
    }

    pub fn pomodoro_task_text(&self) -> Option<&str> {
        self.pomodoro_task
            .and_then(|index| self.todo.items().get(index))
            .map(|item| item.text.as_str())
    }

    pub fn pomodoro_duration_text(&self) -> String {
        format_duration(self.pomodoro_duration)
    }

    pub fn pomodoro_break_duration_text(&self) -> String {
        format_duration(self.pomodoro_break_duration)
    }

    pub const fn pomodoro_phase(&self) -> PomodoroPhase {
        self.pomodoro_phase
    }

    pub fn take_sound_cue(&mut self) -> Option<SoundCue> {
        self.pending_sound.take()
    }

    pub fn toggle_sound(&mut self) {
        self.sound_enabled = !self.sound_enabled;
    }

    pub fn take_todo_dirty(&mut self) -> bool {
        std::mem::take(&mut self.todo_dirty)
    }

    pub fn move_countdown_cursor(&mut self, direction: i8) {
        if self.mode != DisplayMode::Countdown || !self.paused {
            return;
        }
        self.countdown_cursor = (self.countdown_cursor as i8 + direction).rem_euclid(6) as usize;
    }

    pub fn adjust_countdown_digit(&mut self, direction: i8, now: Instant) {
        if self.mode != DisplayMode::Countdown || !self.paused {
            return;
        }
        let seconds =
            COUNTDOWN_PLACE_SECONDS[self.countdown_cursor] as i64 * i64::from(direction.signum());
        let next = self
            .countdown_preset
            .as_secs()
            .saturating_add_signed(seconds);
        self.countdown_preset = Duration::from_secs(next.min(MAX_TIMER_SECONDS));
        self.countdown_remaining = self.countdown_preset;
        self.countdown_finished = false;
        self.refresh_display(now);
    }

    pub fn countdown_cursor(&self) -> Option<usize> {
        (self.mode == DisplayMode::Countdown && self.paused).then_some(self.countdown_cursor)
    }

    pub fn toggle_animation(&mut self, now: Instant) {
        self.animate = !self.animate;
        if !self.animate {
            self.snap_to_targets(now);
        }
    }

    pub fn cycle_hand_thickness(&mut self) {
        self.hand_thickness = if self.hand_thickness == MAX_HAND_THICKNESS {
            MIN_HAND_THICKNESS
        } else {
            self.hand_thickness + 1
        };
    }

    pub fn toggle_hour_format(&mut self, now: Instant) {
        self.twelve_hour = !self.twelve_hour;
        if self.mode == DisplayMode::Clock {
            self.refresh_display(now);
        }
    }

    pub fn replay_intro(&mut self, now: Instant) {
        let targets = poses_for_time(self.digits);
        for (index, pose) in targets.into_iter().enumerate() {
            let from = [intro_angle(index, 0), intro_angle(index, 1)];
            let target = pose.angles();
            self.motions[index] = Motion {
                from,
                to: [
                    clockwise_destination(from[0], target[0]),
                    clockwise_destination(from[1], target[1]),
                ],
            };
        }
        self.transition_started = now;
        self.transition_duration = Duration::from_millis(INTRO_MS);
    }

    pub fn cycle_theme(&mut self) {
        if self.custom_theme_active {
            self.custom_theme_active = false;
            self.theme = ThemeId::TokyoNight;
        } else if self.theme == ThemeId::Dracula && self.custom_theme.is_some() {
            self.custom_theme_active = true;
        } else {
            self.theme = self.theme.next();
        }
    }

    pub fn theme_label(&self) -> &str {
        if self.custom_theme_active {
            &self
                .custom_theme
                .as_ref()
                .expect("active custom theme exists")
                .name
        } else {
            self.theme.label()
        }
    }

    pub fn theme_palette(&self) -> ThemePalette {
        if self.custom_theme_active {
            self.custom_theme
                .as_ref()
                .expect("active custom theme exists")
                .palette
        } else {
            self.theme.palette()
        }
    }

    pub const fn custom_theme_active(&self) -> bool {
        self.custom_theme_active
    }

    pub fn angles(&self, now: Instant) -> [[f64; 2]; CLOCK_COUNT] {
        let progress = self.transition_progress(now);
        self.motions.map(|motion| motion.sample(progress))
    }

    pub fn poses(&self) -> [Pose; CLOCK_COUNT] {
        poses_for_time(self.digits)
    }

    pub const fn wall_time(&self) -> &DateTime<Local> {
        &self.wall_time
    }

    pub fn formatted_time(&self) -> String {
        if self.visible_digit_count() == 4 {
            format!(
                "{}{}:{}{}",
                self.digits[0], self.digits[1], self.digits[2], self.digits[3]
            )
        } else {
            format!(
                "{}{}:{}{}:{}{}",
                self.digits[0],
                self.digits[1],
                self.digits[2],
                self.digits[3],
                self.digits[4],
                self.digits[5]
            )
        }
    }

    pub fn visible_digit_count(&self) -> usize {
        if self.mode == DisplayMode::Clock && !self.layout.show_seconds {
            4
        } else {
            6
        }
    }

    pub const fn status_label(&self) -> &'static str {
        if let DisplayMode::Pomodoro = self.mode {
            return match (self.pomodoro_phase, self.paused) {
                (PomodoroPhase::Finished, _) => "COMPLETE",
                (PomodoroPhase::Break, false) => "BREAK",
                (_, true) => "READY",
                (PomodoroPhase::Focus, false) => "FOCUS",
            };
        }
        match (self.mode, self.paused, self.countdown_finished) {
            (DisplayMode::Clock, true, _) => "PAUSED",
            (DisplayMode::Clock, false, _) => "LIVE",
            (DisplayMode::Countdown, _, true) => "FINISHED",
            (_, true, _) => "READY",
            (_, false, _) => "RUNNING",
        }
    }

    pub fn countdown_preset_text(&self) -> String {
        format_duration(self.countdown_preset)
    }

    pub const fn countdown_preset(&self) -> Duration {
        self.countdown_preset
    }

    fn clock_digits(&self) -> [u8; 6] {
        digits_for_hms(
            self.wall_time.hour(),
            self.wall_time.minute(),
            self.wall_time.second(),
            self.twelve_hour,
        )
    }

    fn current_stopwatch(&self, now: Instant) -> Duration {
        if self.mode == DisplayMode::Stopwatch && !self.paused {
            capped_duration(
                self.stopwatch_elapsed + now.saturating_duration_since(self.timer_started),
            )
        } else {
            self.stopwatch_elapsed
        }
    }

    fn current_countdown(&self, now: Instant) -> Duration {
        if self.mode == DisplayMode::Countdown && !self.paused {
            self.countdown_remaining
                .saturating_sub(now.saturating_duration_since(self.timer_started))
        } else {
            self.countdown_remaining
        }
    }

    fn current_pomodoro(&self, now: Instant) -> Duration {
        if self.mode == DisplayMode::Pomodoro && !self.paused {
            self.pomodoro_remaining
                .saturating_sub(now.saturating_duration_since(self.timer_started))
        } else {
            self.pomodoro_remaining
        }
    }

    fn advance_pomodoro(&mut self, now: Instant) -> Duration {
        let remaining = self.current_pomodoro(now);
        if !remaining.is_zero() {
            return remaining;
        }

        self.pomodoro_remaining = Duration::ZERO;
        match self.pomodoro_phase {
            PomodoroPhase::Focus => {
                if let Some(index) = self.pomodoro_task
                    && self.todo.record_pomodoro(index)
                {
                    self.todo_dirty = true;
                }
                self.pomodoro_phase = PomodoroPhase::Break;
                self.pomodoro_remaining = self.pomodoro_break_duration;
                self.timer_started = now;
                self.pending_sound = Some(SoundCue::Break);
                self.pomodoro_remaining
            }
            PomodoroPhase::Break => {
                self.pomodoro_phase = PomodoroPhase::Finished;
                self.countdown_finished = true;
                self.paused = true;
                self.pending_sound = Some(SoundCue::Finish);
                Duration::ZERO
            }
            PomodoroPhase::Finished => Duration::ZERO,
        }
    }

    fn freeze_timer(&mut self, now: Instant) {
        if self.paused {
            return;
        }
        match self.mode {
            DisplayMode::Stopwatch => self.stopwatch_elapsed = self.current_stopwatch(now),
            DisplayMode::Countdown => self.countdown_remaining = self.current_countdown(now),
            DisplayMode::Pomodoro => self.pomodoro_remaining = self.current_pomodoro(now),
            DisplayMode::Clock => {}
        }
    }

    fn refresh_display(&mut self, now: Instant) {
        let digits = match self.mode {
            DisplayMode::Clock => self.clock_digits(),
            DisplayMode::Stopwatch => digits_for_duration(self.current_stopwatch(now)),
            DisplayMode::Countdown => digits_for_duration(self.current_countdown(now)),
            DisplayMode::Pomodoro => digits_for_duration(self.current_pomodoro(now)),
        };
        if digits != self.digits {
            self.transition_to(digits, now);
        }
    }

    fn transition_to(&mut self, digits: [u8; 6], now: Instant) {
        let current = self.angles(now);
        let targets = poses_for_time(digits);

        for (index, pose) in targets.into_iter().enumerate() {
            let target = pose.angles();
            self.motions[index] = if self.animate {
                Motion {
                    from: current[index],
                    to: [
                        clockwise_destination(current[index][0], target[0]),
                        clockwise_destination(current[index][1], target[1]),
                    ],
                }
            } else {
                Motion::at(target)
            };
        }

        self.digits = digits;
        self.transition_started = now;
        self.transition_duration =
            Duration::from_millis(if self.animate { TRANSITION_MS } else { 0 });
    }

    fn snap_to_targets(&mut self, now: Instant) {
        let targets = poses_for_time(self.digits);
        for (motion, pose) in self.motions.iter_mut().zip(targets) {
            *motion = Motion::at(pose.angles());
        }
        self.transition_started = now;
        self.transition_duration = Duration::ZERO;
    }

    fn transition_progress(&self, now: Instant) -> f64 {
        if self.transition_duration.is_zero() {
            return 1.0;
        }
        now.saturating_duration_since(self.transition_started)
            .div_duration_f64(self.transition_duration)
            .clamp(0.0, 1.0)
    }
}

pub const fn digits_for_hms(hour: u32, minute: u32, second: u32, twelve_hour: bool) -> [u8; 6] {
    let hour = if twelve_hour {
        match hour % 12 {
            0 => 12,
            hour => hour,
        }
    } else {
        hour
    };

    [
        (hour / 10) as u8,
        (hour % 10) as u8,
        (minute / 10) as u8,
        (minute % 10) as u8,
        (second / 10) as u8,
        (second % 10) as u8,
    ]
}

pub fn digits_for_duration(duration: Duration) -> [u8; 6] {
    let total = duration.as_secs().min(MAX_TIMER_SECONDS);
    let hours = total / 3600;
    let minutes = total % 3600 / 60;
    let seconds = total % 60;
    [
        (hours / 10) as u8,
        (hours % 10) as u8,
        (minutes / 10) as u8,
        (minutes % 10) as u8,
        (seconds / 10) as u8,
        (seconds % 10) as u8,
    ]
}

pub fn parse_duration(input: &str) -> Result<Duration, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("duration cannot be empty".into());
    }

    let seconds = if input.contains(':') {
        parse_colon_duration(input)?
    } else {
        parse_unit_duration(input)?
    };
    if seconds > MAX_TIMER_SECONDS {
        return Err("duration cannot exceed 99:59:59".into());
    }
    Ok(Duration::from_secs(seconds))
}

fn parse_colon_duration(input: &str) -> Result<u64, String> {
    let parts: Vec<_> = input.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err("use MM:SS or HH:MM:SS".into());
    }
    let values: Vec<u64> = parts
        .iter()
        .map(|part| part.parse::<u64>().map_err(|_| "invalid duration number"))
        .collect::<Result<_, _>>()?;
    if values[values.len() - 1] >= 60 || (values.len() == 3 && values[1] >= 60) {
        return Err("minutes and seconds must be below 60".into());
    }
    if values.len() == 2 {
        values[0]
            .checked_mul(60)
            .and_then(|minutes| minutes.checked_add(values[1]))
            .ok_or_else(|| "duration is too large".into())
    } else {
        values[0]
            .checked_mul(3600)
            .and_then(|hours| {
                values[1]
                    .checked_mul(60)
                    .and_then(|minutes| hours.checked_add(minutes))
            })
            .and_then(|subtotal| subtotal.checked_add(values[2]))
            .ok_or_else(|| "duration is too large".into())
    }
}

fn parse_unit_duration(input: &str) -> Result<u64, String> {
    let mut total = 0_u64;
    let mut number = String::new();
    let mut saw_unit = false;
    for character in input.chars() {
        if character.is_ascii_digit() {
            number.push(character);
            continue;
        }
        let value = number
            .parse::<u64>()
            .map_err(|_| "each duration unit needs a number")?;
        number.clear();
        let multiplier = match character.to_ascii_lowercase() {
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return Err("use units h, m and s (for example 5m30s)".into()),
        };
        let component = value
            .checked_mul(multiplier)
            .ok_or("duration is too large")?;
        total = total
            .checked_add(component)
            .ok_or("duration is too large")?;
        saw_unit = true;
    }
    if !number.is_empty() {
        if saw_unit {
            return Err("a trailing number needs h, m or s".into());
        }
        total = number.parse().map_err(|_| "invalid duration number")?;
    }
    Ok(total)
}

fn format_duration(duration: Duration) -> String {
    let digits = digits_for_duration(duration);
    format!(
        "{}{}:{}{}:{}{}",
        digits[0], digits[1], digits[2], digits[3], digits[4], digits[5]
    )
}

fn capped_duration(duration: Duration) -> Duration {
    Duration::from_secs(duration.as_secs().min(MAX_TIMER_SECONDS))
}

fn clockwise_destination(current: f64, target: f64) -> f64 {
    let current_normalized = current.rem_euclid(360.0);
    let delta = (target - current_normalized).rem_euclid(360.0);
    current + delta
}

fn intro_angle(clock_index: usize, hand_index: usize) -> f64 {
    let mut value = (clock_index as u64 + 1)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((hand_index as u64 + 7).wrapping_mul(0x85EB_CA6B));
    value ^= value >> 16;
    value = value.wrapping_mul(0xC2B2_AE35);
    ((value % 360) as f64 / 15.0).round() * 15.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn test_app(mode: DisplayMode, countdown: Duration) -> App {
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
            crate::world::WorldClock::disabled(),
            DisplayLayout::default(),
            TodoList::default(),
            false,
            false,
            1,
            mode,
            countdown,
            Duration::from_secs(1500),
            Duration::from_secs(300),
            true,
        )
    }

    #[test]
    fn converts_midnight_and_afternoon_to_twelve_hour_time() {
        assert_eq!(digits_for_hms(0, 5, 9, true), [1, 2, 0, 5, 0, 9]);
        assert_eq!(digits_for_hms(13, 42, 7, true), [0, 1, 4, 2, 0, 7]);
    }

    #[test]
    fn converts_timer_duration_to_six_digits() {
        assert_eq!(
            digits_for_duration(Duration::from_secs(12 * 3600 + 34 * 60 + 56)),
            [1, 2, 3, 4, 5, 6]
        );
    }

    #[test]
    fn parses_human_friendly_durations() {
        assert_eq!(parse_duration("5m30s").unwrap().as_secs(), 330);
        assert_eq!(parse_duration("01:30").unwrap().as_secs(), 90);
        assert_eq!(parse_duration("2:03:04").unwrap().as_secs(), 7384);
        assert!(parse_duration("1:99").is_err());
    }

    #[test]
    fn stopwatch_accumulates_only_while_running() {
        let mut app = test_app(DisplayMode::Stopwatch, Duration::from_secs(300));
        let started = Instant::now();
        app.toggle_pause(Local::now(), started);
        app.tick(Local::now(), started + Duration::from_secs(65));
        assert_eq!(app.formatted_time(), "00:01:05");
        app.toggle_pause(Local::now(), started + Duration::from_secs(65));
        app.tick(Local::now(), started + Duration::from_secs(90));
        assert_eq!(app.formatted_time(), "00:01:05");
    }

    #[test]
    fn countdown_stops_at_zero() {
        let mut app = test_app(DisplayMode::Countdown, Duration::from_secs(2));
        let started = Instant::now();
        app.toggle_pause(Local::now(), started);
        app.tick(Local::now(), started + Duration::from_secs(3));
        assert_eq!(app.formatted_time(), "00:00:00");
        assert!(app.paused);
        assert_eq!(app.status_label(), "FINISHED");
    }

    #[test]
    fn countdown_adjustment_is_clamped_and_updates_display() {
        let mut app = test_app(DisplayMode::Countdown, Duration::from_secs(30));
        app.adjust_countdown_digit(-1, Instant::now());
        assert_eq!(app.formatted_time(), "00:00:00");
        app.adjust_countdown_digit(1, Instant::now());
        assert_eq!(app.formatted_time(), "00:01:00");
    }

    #[test]
    fn countdown_cursor_selects_each_positional_weight_and_wraps() {
        let mut app = test_app(DisplayMode::Countdown, Duration::ZERO);
        assert_eq!(app.countdown_cursor(), Some(3));
        app.move_countdown_cursor(1);
        assert_eq!(app.countdown_cursor(), Some(4));
        app.adjust_countdown_digit(1, Instant::now());
        assert_eq!(app.formatted_time(), "00:00:10");
        app.move_countdown_cursor(2);
        assert_eq!(app.countdown_cursor(), Some(0));
        app.adjust_countdown_digit(1, Instant::now());
        assert_eq!(app.formatted_time(), "10:00:10");
    }

    #[test]
    fn hand_thickness_is_clamped_and_cycles_through_all_levels() {
        let mut app = test_app(DisplayMode::Clock, Duration::ZERO);
        assert_eq!(app.hand_thickness, 1);
        app.cycle_hand_thickness();
        assert_eq!(app.hand_thickness, 2);
        app.cycle_hand_thickness();
        app.cycle_hand_thickness();
        app.cycle_hand_thickness();
        assert_eq!(app.hand_thickness, 5);
        app.cycle_hand_thickness();
        assert_eq!(app.hand_thickness, 1);
    }

    #[test]
    fn bound_pomodoro_records_focus_then_completes_its_break() {
        let mut app = test_app(DisplayMode::Clock, Duration::ZERO);
        app.todo.begin_add();
        for character in "write tests".chars() {
            app.todo.push_char(character);
        }
        assert!(app.todo.submit_add());
        let started = Instant::now();
        assert!(app.start_pomodoro_for_selected(started));
        assert_eq!(app.mode, DisplayMode::Pomodoro);
        assert_eq!(app.pomodoro_task_text(), Some("write tests"));
        assert_eq!(app.take_sound_cue(), Some(SoundCue::Start));

        let focus_ended = started + Duration::from_secs(1501);
        app.tick(Local::now(), focus_ended);
        assert_eq!(app.formatted_time(), "00:05:00");
        assert_eq!(app.pomodoro_phase(), PomodoroPhase::Break);
        assert_eq!(app.todo.items()[0].pomodoros, 1);
        assert!(app.take_todo_dirty());
        assert!(!app.take_todo_dirty());
        assert_eq!(app.take_sound_cue(), Some(SoundCue::Break));
        assert_eq!(app.status_label(), "BREAK");
        assert!(!app.paused);

        app.tick(Local::now(), focus_ended + Duration::from_secs(301));
        assert_eq!(app.formatted_time(), "00:00:00");
        assert_eq!(app.pomodoro_phase(), PomodoroPhase::Finished);
        assert_eq!(app.take_sound_cue(), Some(SoundCue::Finish));
        assert_eq!(app.status_label(), "COMPLETE");
        assert!(app.paused);
    }

    #[test]
    fn bound_todo_cannot_be_deleted_during_a_pomodoro() {
        let mut app = test_app(DisplayMode::Clock, Duration::ZERO);
        app.todo.begin_add();
        app.todo.push_char('x');
        assert!(app.todo.submit_add());
        assert!(app.start_pomodoro_for_selected(Instant::now()));
        assert!(!app.delete_selected_todo());
        assert_eq!(app.todo.items().len(), 1);
        assert_eq!(
            app.todo_notice(),
            Some("Running Pomodoro protects this task · x close, Space pause, then delete")
        );
    }

    #[test]
    fn paused_pomodoro_allows_deleting_and_unbinds_its_todo() {
        let mut app = test_app(DisplayMode::Clock, Duration::ZERO);
        app.todo.begin_add();
        for character in "paused task".chars() {
            app.todo.push_char(character);
        }
        assert!(app.todo.submit_add());
        let now = Instant::now();
        assert!(app.start_pomodoro_for_selected(now));

        app.toggle_pause(Local::now(), now + Duration::from_secs(1));
        assert!(app.paused);
        assert!(app.delete_selected_todo());
        assert!(app.todo.items().is_empty());
        assert!(app.pomodoro_task_text().is_none());
        assert!(app.todo_notice().is_none());
    }

    #[test]
    fn clockwise_motion_never_goes_backwards() {
        let cases = [(350.0, 10.0), (270.0, 90.0), (90.0, 0.0), (720.0, 0.0)];
        for (current, target) in cases {
            let destination = clockwise_destination(current, target);
            assert!(destination >= current);
            assert!((destination - target).rem_euclid(360.0) < f64::EPSILON);
        }
    }

    #[test]
    fn motion_uses_smooth_endpoints() {
        let motion = Motion {
            from: [10.0, 20.0],
            to: [110.0, 220.0],
        };
        assert_eq!(motion.sample(0.0), motion.from);
        assert_eq!(motion.sample(1.0), motion.to);
    }
}
