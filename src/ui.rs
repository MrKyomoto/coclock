use std::time::Instant;

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line as TextLine, Span},
    widgets::{
        Block, BorderType, Borders, Clear, Paragraph, Wrap,
        canvas::{Canvas, Line},
    },
};

use crate::{
    app::{App, DisplayMode},
    layout::{ClockRenderer, DigitSpacing},
    literary::{LiteraryPosition, LiterarySelection},
    theme::{Rgb, ThemePalette},
    todo::TodoView,
    world::WorldClockPosition,
};

const CLOCK_RADIUS: f64 = 0.91;
const PITCH: f64 = 2.08;
const DIGIT_WIDTH: f64 = CLOCK_RADIUS * 2.0 + PITCH * 3.0;
const DIGIT_HEIGHT: f64 = CLOCK_RADIUS * 2.0 + PITCH * 5.0;
// Hands almost reach the neighbouring cell, turning the 4×6 pose map into a
// clean, continuous skeleton instead of 144 visually competing clock faces.
const HAND_LENGTH: f64 = PITCH * 0.48;
const HAND_STROKE_SPACING: f64 = 0.12;
const WORLD_HEIGHT: f64 = DIGIT_HEIGHT;

#[derive(Clone, Copy)]
struct Theme {
    background: Color,
    face: Color,
    hand_a: Color,
    hand_b: Color,
    foreground: Color,
    muted: Color,
    accent: Color,
}

impl Theme {
    const fn from_palette(palette: ThemePalette) -> Self {
        Self {
            background: color(palette.background),
            face: color(palette.inactive),
            hand_a: color(palette.primary),
            hand_b: color(palette.secondary),
            foreground: color(palette.foreground),
            muted: color(palette.muted),
            accent: color(palette.accent),
        }
    }
}

const fn color(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

pub fn render(frame: &mut Frame, app: &App, now: Instant) {
    let theme = Theme::from_palette(app.theme_palette());
    let area = frame.area();
    let literary = app.literary.current(app.wall_time());
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background)),
        area,
    );

    if app.focus_mode {
        render_clock_and_panels(frame, area, app, now, theme, literary, true);
    } else {
        if area.width < 32 || area.height < 10 {
            render_too_small(frame, area, theme);
            return;
        }

        let [header, content_area, footer] = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Min(6),
                Constraint::Length(1),
            ])
            .areas(area);

        render_header(frame, header, app, theme);
        render_clock_and_panels(frame, content_area, app, now, theme, literary, false);
        render_footer(frame, footer, app, theme);
    }

    if app.todo_open {
        render_todo_panel(frame, area, app, theme);
    }
    if app.show_help {
        render_help(frame, area, app, theme);
    }
}

fn render_clock_and_panels(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    now: Instant,
    theme: Theme,
    literary: Option<LiterarySelection<'_>>,
    focused: bool,
) {
    let (area, todo_area) = if app.todo.preview_item().is_some() && area.height >= 7 {
        let [remaining, todo_area] =
            Layout::vertical([Constraint::Min(6), Constraint::Length(1)]).areas(area);
        (remaining, Some(todo_area))
    } else {
        (area, None)
    };

    if !app.world_clock.enabled || area.height < 8 {
        render_clock_and_literature(frame, area, app, now, theme, literary, focused);
        if let Some(todo_area) = todo_area {
            render_todo_preview(frame, todo_area, app, theme);
        }
        return;
    }

    let (world_area, remaining) = match app.world_clock.position {
        WorldClockPosition::Top => {
            let [world_area, remaining] =
                Layout::vertical([Constraint::Length(2), Constraint::Min(6)]).areas(area);
            (world_area, remaining)
        }
        WorldClockPosition::Bottom => {
            let [remaining, world_area] =
                Layout::vertical([Constraint::Min(6), Constraint::Length(2)]).areas(area);
            (world_area, remaining)
        }
    };
    render_world_clocks(frame, world_area, app, theme);
    render_clock_and_literature(frame, remaining, app, now, theme, literary, focused);
    if let Some(todo_area) = todo_area {
        render_todo_preview(frame, todo_area, app, theme);
    }
}

fn render_todo_preview(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    let Some(item) = app.todo.preview_item() else {
        return;
    };
    let remaining = app.todo.remaining_count();
    frame.render_widget(
        Paragraph::new(TextLine::from(vec![
            Span::styled(
                "TODO  ",
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("[ ] ", Style::default().fg(theme.accent)),
            Span::styled(&item.text, Style::default().fg(theme.foreground)),
            Span::styled(
                format!("  ·  {remaining} remaining  ·  x open"),
                Style::default().fg(theme.muted),
            ),
        ]))
        .alignment(Alignment::Center)
        .style(Style::default().bg(theme.background)),
        area,
    );
}

fn render_clock_and_literature(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    now: Instant,
    theme: Theme,
    literary: Option<LiterarySelection<'_>>,
    focused: bool,
) {
    let Some(selection) = literary else {
        render_clock_content(frame, area, app, now, theme, !focused);
        return;
    };

    let preferred_height = if area.height >= 24 {
        7
    } else if area.height >= 17 {
        5
    } else {
        3
    };
    let literary_height = preferred_height.min(area.height.saturating_sub(6));
    if literary_height < 2 {
        render_clock_content(frame, area, app, now, theme, !focused);
        return;
    }

    let (literary_area, clock_area) = match app.literary.position {
        LiteraryPosition::Top => {
            let [literary_area, clock_area] =
                Layout::vertical([Constraint::Length(literary_height), Constraint::Min(6)])
                    .areas(area);
            (literary_area, clock_area)
        }
        LiteraryPosition::Bottom => {
            let [clock_area, literary_area] =
                Layout::vertical([Constraint::Min(6), Constraint::Length(literary_height)])
                    .areas(area);
            (literary_area, clock_area)
        }
    };

    render_literary_excerpt(frame, literary_area, selection, theme);
    render_clock_content(frame, clock_area, app, now, theme, !focused);
}

fn render_clock_content(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    now: Instant,
    theme: Theme,
    show_time: bool,
) {
    if area.width < 31 || area.height < 6 {
        return;
    }
    match app.layout.renderer {
        ClockRenderer::Braille => render_clock_canvas(frame, area, app, now, theme),
        ClockRenderer::Compact => render_compact_clock(frame, area, app, theme, show_time),
        ClockRenderer::Auto if area.width >= 88 && area.height >= 12 => {
            render_clock_canvas(frame, area, app, now, theme);
        }
        ClockRenderer::Auto => render_compact_clock(frame, area, app, theme, show_time),
    }
}

fn render_world_clocks(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    let times = app
        .world_clock
        .times(app.wall_time(), app.twelve_hour, app.layout.show_seconds);
    let mut spans = vec![Span::styled(
        " WORLD  ",
        Style::default()
            .fg(theme.background)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )];
    for (index, world_time) in times.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled("  ·  ", Style::default().fg(theme.face)));
        }
        spans.push(Span::styled(
            format!("{} ", world_time.label),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!("{} ", world_time.date),
            Style::default().fg(theme.muted),
        ));
        spans.push(Span::styled(
            world_time.time,
            Style::default().fg(theme.foreground),
        ));
    }
    frame.render_widget(
        Paragraph::new(TextLine::from(spans))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .style(Style::default().bg(theme.background)),
        area,
    );
}

fn render_literary_excerpt(
    frame: &mut Frame,
    area: Rect,
    selection: LiterarySelection<'_>,
    theme: Theme,
) {
    let [quote_area, attribution_area] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(area);
    let quote_style = Style::default()
        .fg(theme.foreground)
        .add_modifier(Modifier::ITALIC);
    let highlight_style = Style::default()
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let (spans, attribution) = if let Some(excerpt) = selection.excerpt {
        let mut spans = Vec::new();
        let lowercase_quote = excerpt.quote.to_ascii_lowercase();
        let lowercase_phrase = excerpt.time_phrase.to_ascii_lowercase();
        if !lowercase_phrase.is_empty()
            && let Some(start) = lowercase_quote.find(&lowercase_phrase)
        {
            let end = start + excerpt.time_phrase.len();
            spans.push(Span::styled("“", quote_style));
            spans.push(Span::styled(excerpt.quote[..start].to_owned(), quote_style));
            spans.push(Span::styled(
                excerpt.quote[start..end].to_owned(),
                highlight_style,
            ));
            spans.push(Span::styled(excerpt.quote[end..].to_owned(), quote_style));
            spans.push(Span::styled("”", quote_style));
        } else {
            if !excerpt.time_phrase.is_empty() {
                spans.push(Span::styled(
                    excerpt.time_phrase.to_owned(),
                    highlight_style,
                ));
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(format!("“{}”", excerpt.quote), quote_style));
        }
        (spans, format!("— {}  ·  {}", excerpt.title, excerpt.author))
    } else {
        (
            vec![Span::styled("“此刻，书页暂时保持沉默。”", quote_style)],
            "— coclock".to_owned(),
        )
    };

    frame.render_widget(
        Paragraph::new(TextLine::from(spans))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .style(Style::default().bg(theme.background)),
        quote_area,
    );

    frame.render_widget(
        Paragraph::new(attribution)
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.muted).bg(theme.background)),
        attribution_area,
    );
}

fn render_header(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    let format = match app.mode {
        DisplayMode::Clock if app.twelve_hour => "12H",
        DisplayMode::Clock => "24H",
        _ => "HH:MM:SS",
    };
    let title = TextLine::from(vec![
        Span::styled(
            " COCLOCK ",
            Style::default()
                .fg(theme.background)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  {} · {format} · {} · {} · STROKE {}",
                app.mode.label(),
                app.theme_label(),
                app.status_label(),
                app.hand_thickness
            ),
            Style::default().fg(theme.muted),
        ),
    ]);
    let detail = match app.mode {
        DisplayMode::Clock => format!(
            "{}  ·  {}  ·  {} spacing",
            app.wall_time().format("%A  ·  %Y-%m-%d"),
            app.layout.renderer.label(),
            app.layout.digit_spacing.label().to_ascii_lowercase()
        ),
        DisplayMode::Stopwatch => "Count up from zero  ·  space to start or pause".into(),
        DisplayMode::Countdown => format!(
            "Preset {}  ·  ←/→ select digit  ·  ↑/↓ change value",
            app.countdown_preset_text()
        ),
        DisplayMode::Pomodoro => format!(
            "{}  ·  focus {} / break {}  ·  {}  ·  sound:{}",
            app.pomodoro_phase().label(),
            app.pomodoro_duration_text(),
            app.pomodoro_break_duration_text(),
            app.pomodoro_task_text().unwrap_or("no TODO bound"),
            if app.sound_enabled { "on" } else { "off" }
        ),
    };
    let detail = TextLine::from(Span::styled(detail, Style::default().fg(theme.foreground)));
    frame.render_widget(
        Paragraph::new(vec![title, detail])
            .alignment(Alignment::Center)
            .style(Style::default().bg(theme.background)),
        area,
    );
}

fn render_clock_canvas(frame: &mut Frame, area: Rect, app: &App, now: Instant, theme: Theme) {
    let digit_count = app.visible_digit_count();
    let world_width = clock_world_width(digit_count, app.layout.digit_spacing);
    let canvas_area = fitted_canvas_rect(area, world_width);
    let angles = app.angles(now);
    let poses = app.poses();
    let selected_digit = app.countdown_cursor();

    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .background_color(theme.background)
        .x_bounds([-0.18, world_width + 0.18])
        .y_bounds([-0.18, WORLD_HEIGHT + 0.18])
        .paint(move |context| {
            for digit_index in 0..digit_count {
                let digit_x = digit_origin(digit_index, digit_count, app.layout.digit_spacing);
                for cell_index in 0..24 {
                    let column = (cell_index % 4) as f64;
                    let row = (cell_index / 4) as f64;
                    let x = digit_x + CLOCK_RADIUS + column * PITCH;
                    let y = WORLD_HEIGHT - CLOCK_RADIUS - row * PITCH;
                    let clock_index = digit_index * 24 + cell_index;
                    let inactive = matches!(poses[clock_index], crate::digits::Pose::Empty);
                    if inactive && !app.layout.show_inactive_hands {
                        continue;
                    }
                    let selected = selected_digit == Some(digit_index);
                    let (hand_a, hand_b) = if inactive {
                        (theme.face, theme.face)
                    } else if selected {
                        (theme.accent, theme.foreground)
                    } else {
                        (theme.hand_a, theme.hand_b)
                    };

                    draw_hand(
                        context,
                        x,
                        y,
                        angles[clock_index][1],
                        hand_b,
                        app.hand_thickness,
                    );
                    draw_hand(
                        context,
                        x,
                        y,
                        angles[clock_index][0],
                        hand_a,
                        app.hand_thickness,
                    );
                }
            }
        });

    frame.render_widget(canvas, canvas_area);
}

fn draw_hand(
    context: &mut ratatui::widgets::canvas::Context<'_>,
    x: f64,
    y: f64,
    css_angle: f64,
    color: Color,
    thickness: u8,
) {
    let radians = css_angle.to_radians();
    let direction_x = radians.cos();
    let direction_y = -radians.sin();
    let perpendicular_x = -direction_y;
    let perpendicular_y = direction_x;

    let center = f64::from(thickness.saturating_sub(1)) / 2.0;
    for stroke in 0..thickness {
        let offset = (f64::from(stroke) - center) * HAND_STROKE_SPACING;
        let x1 = x + perpendicular_x * offset;
        let y1 = y + perpendicular_y * offset;
        context.draw(&Line {
            x1,
            y1,
            x2: x1 + direction_x * HAND_LENGTH,
            y2: y1 + direction_y * HAND_LENGTH,
            color,
        });
    }
}

fn render_compact_clock(frame: &mut Frame, area: Rect, app: &App, theme: Theme, show_time: bool) {
    let poses = app.poses();
    let selected_digit = app.countdown_cursor();
    let digit_count = app.visible_digit_count();
    let mut rows = Vec::with_capacity(8);
    if show_time && area.height >= 9 {
        rows.push(TextLine::from(""));
    }
    for row in 0..6 {
        let mut spans = Vec::new();
        for digit_index in 0..digit_count {
            for column in 0..4 {
                let pose = poses[digit_index * 24 + row * 4 + column];
                let inactive = matches!(pose, crate::digits::Pose::Empty);
                let color = if inactive { theme.muted } else { theme.accent };
                let style = if selected_digit == Some(digit_index) {
                    Style::default()
                        .fg(theme.background)
                        .bg(theme.accent)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(color).add_modifier(Modifier::BOLD)
                };
                let glyph = if inactive && !app.layout.show_inactive_hands {
                    " "
                } else {
                    pose.glyph()
                };
                spans.push(Span::styled(glyph, style));
            }
            if digit_index + 1 < digit_count {
                let gap = compact_gap_after(digit_index, digit_count, app.layout.digit_spacing);
                spans.push(Span::raw(gap));
            }
        }
        rows.push(TextLine::from(spans));
    }
    if show_time && area.height >= 9 {
        rows.push(TextLine::from(""));
        rows.push(TextLine::from(Span::styled(
            app.formatted_time(),
            Style::default().fg(theme.muted),
        )));
    }
    frame.render_widget(
        Paragraph::new(rows)
            .alignment(Alignment::Center)
            .style(Style::default().bg(theme.background)),
        vertically_center(area, if show_time && area.height >= 9 { 9 } else { 6 }),
    );
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    let base = if area.width >= 105 {
        match app.mode {
            DisplayMode::Clock => {
                "q quit  space pause  m mode  x todo  c done  z focus  w world  s seconds  ? help"
            }
            DisplayMode::Stopwatch => {
                "q quit  space start/pause  r reset  m mode  x todo  c done  z focus  ? help"
            }
            DisplayMode::Countdown => {
                "q quit  space start/pause  ←/→ select  ↑/↓ ±1  x todo  c done  ? help"
            }
            DisplayMode::Pomodoro => {
                "q quit  space pause/resume  r reset  x todo  c done  n sound  z focus  ? help"
            }
        }
    } else if area.width >= 62 {
        "q quit · space start/pause · x todo · c done · m mode · ? help"
    } else {
        "q quit · m mode · x todo · ? help"
    };
    let text = if area.width >= 132 {
        let literary = if app.literary.enabled {
            format!(
                "l lit:on  p:{}  [/]{}",
                app.literary.position.label().to_ascii_lowercase(),
                app.literary.refresh_label()
            )
        } else {
            "l literature".into()
        };
        format!("{base}  {literary}")
    } else if area.width >= 105 {
        format!("{base}  l lit")
    } else {
        base.to_owned()
    };
    let color = if app.paused {
        theme.accent
    } else {
        theme.muted
    };
    frame.render_widget(
        Paragraph::new(text)
            .alignment(Alignment::Center)
            .style(Style::default().fg(color).bg(theme.background)),
        area,
    );
}

fn render_todo_panel(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    let popup = centered_rect(
        80.min(area.width.saturating_sub(2)),
        18.min(area.height.saturating_sub(2)),
        area,
    );
    frame.render_widget(Clear, popup);

    let editing = app.todo.is_editing();
    let reserved_rows = if editing { 4 } else { 3 };
    let capacity = usize::from(popup.height.saturating_sub(reserved_rows + 2)).max(1);
    let selected = app.todo.selected();
    let visible: Vec<_> = app.todo.visible_items().collect();
    let selected_position = visible
        .iter()
        .position(|(index, _)| *index == selected)
        .unwrap_or(0);
    let start = selected_position.saturating_add(1).saturating_sub(capacity);
    let end = (start + capacity).min(visible.len());
    let mut lines = Vec::new();

    if visible.is_empty() {
        let message = match app.todo.view() {
            TodoView::Active => "No active tasks — press a to add one.",
            TodoView::Archive => "Archive is empty — completed tasks appear here.",
        };
        lines.push(TextLine::from(Span::styled(
            message,
            Style::default().fg(theme.muted),
        )));
    } else {
        for (absolute_index, item) in visible[start..end].iter().copied() {
            let marker = if absolute_index == selected {
                "›"
            } else {
                " "
            };
            let checkbox = if item.done { "[x]" } else { "[ ]" };
            let text_style = if item.done {
                Style::default()
                    .fg(theme.muted)
                    .add_modifier(Modifier::CROSSED_OUT)
            } else if absolute_index == selected {
                Style::default()
                    .fg(theme.foreground)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.foreground)
            };
            let mut item_spans = vec![
                Span::styled(format!("{marker} "), Style::default().fg(theme.accent)),
                Span::styled(
                    format!("{checkbox} "),
                    Style::default().fg(if item.done { theme.muted } else { theme.accent }),
                ),
                Span::styled(&item.text, text_style),
            ];
            if item.pomodoros > 0 {
                item_spans.push(Span::styled(
                    format!("  ·  {} pom", item.pomodoros),
                    Style::default().fg(theme.muted),
                ));
            }
            if app.todo.view() == TodoView::Archive {
                item_spans.push(Span::styled(
                    format!(
                        "  ·  done {}",
                        item.completed_at_label()
                            .unwrap_or_else(|| "time unavailable".to_owned())
                    ),
                    Style::default().fg(theme.muted),
                ));
            }
            lines.push(TextLine::from(item_spans));
        }
    }

    while lines.len() < capacity {
        lines.push(TextLine::from(""));
    }
    if let Some(input) = app.todo.input() {
        lines.push(TextLine::from(vec![
            Span::styled("New task  ", Style::default().fg(theme.accent)),
            Span::styled(input, Style::default().fg(theme.foreground)),
            Span::styled("█", Style::default().fg(theme.accent)),
        ]));
        lines.push(TextLine::from(Span::styled(
            "Enter save  ·  Esc cancel  ·  maximum 80 characters",
            Style::default().fg(theme.muted),
        )));
    } else if let Some(notice) = app.todo_notice() {
        lines.push(TextLine::from(Span::styled(
            notice,
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )));
    } else {
        let controls = match app.todo.view() {
            TodoView::Active => {
                "a add · f focus · Tab archive · ↑/↓ move · Space done · d delete · x close"
            }
            TodoView::Archive => {
                "a add · Tab active · ↑/↓ move · Space restore · d delete · x close"
            }
        };
        lines.push(TextLine::from(Span::styled(
            controls,
            Style::default().fg(theme.muted),
        )));
    }

    frame.render_widget(
        Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(theme.face))
                    .title(Span::styled(
                        format!(
                            " TODO · {} {} ",
                            app.todo.view().label(),
                            app.todo.visible_count()
                        ),
                        Style::default()
                            .fg(theme.accent)
                            .add_modifier(Modifier::BOLD),
                    )),
            )
            .style(Style::default().bg(theme.background)),
        popup,
    );
}

fn render_help(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    let popup = centered_rect(
        68.min(area.width.saturating_sub(2)),
        31.min(area.height),
        area,
    );
    frame.render_widget(Clear, popup);
    let text = vec![
        TextLine::from(Span::styled(
            "A DIGITAL CLOCK BUILT FROM 144 ANALOG CLOCKS",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        TextLine::from(""),
        help_line(
            "m / 1-4",
            "cycle / select clock, stopwatch, countdown, pomodoro",
            theme,
        ),
        help_line("space", "pause / resume the active mode", theme),
        help_line("← / →", "countdown: select one of the six digits", theme),
        help_line(
            "↑ / ↓",
            "countdown: increase / decrease selected digit",
            theme,
        ),
        help_line("r", "reset timer / replay clock choreography", theme),
        help_line("n", "toggle Pomodoro notification sounds", theme),
        help_line("z", "toggle focus mode; shortcuts remain active", theme),
        help_line("x", "open the persistent TODO panel", theme),
        help_line("Tab", "TODO panel: switch active / archive", theme),
        help_line("c", "complete the TODO shown on the main screen", theme),
        help_line("a", "toggle hand animation", theme),
        help_line("b", "cycle Braille hand thickness (1-5)", theme),
        help_line("s", "show / hide seconds in clock mode", theme),
        help_line("v", "cycle auto / Braille / compact renderer", theme),
        help_line("d", "cycle tight / normal / wide digit spacing", theme),
        help_line("i", "show / hide inactive clock hands", theme),
        help_line("f", "switch 12 / 24-hour time", theme),
        help_line("t", "cycle curated color themes", theme),
        help_line("w", "toggle the world clock row", theme),
        help_line("o", "move world clocks to top / bottom", theme),
        help_line("l", "toggle literary clock excerpts", theme),
        help_line("p", "move literary excerpt to top / bottom", theme),
        help_line("[ / ]", "change literary excerpt refresh interval", theme),
        help_line("?", "close this panel", theme),
        help_line("q / esc", "quit", theme),
        TextLine::from(""),
        TextLine::from(Span::styled(
            format!("Now showing  {}", app.formatted_time()),
            Style::default().fg(theme.muted),
        )),
        TextLine::from(Span::styled(
            format!(
                "Literature {}  ·  {}  ·  {}  ·  {} excerpts",
                if app.literary.enabled { "ON" } else { "OFF" },
                app.literary.position.label(),
                app.literary.refresh_label(),
                app.literary.entry_count()
            ),
            Style::default().fg(theme.muted),
        )),
        TextLine::from(Span::styled(
            format!(
                "World clocks {}  ·  {}  ·  layout {} / {}",
                if app.world_clock.enabled { "ON" } else { "OFF" },
                app.world_clock.position.label(),
                app.layout.renderer.label(),
                app.layout.digit_spacing.label()
            ),
            Style::default().fg(theme.muted),
        )),
    ];
    let panel = Paragraph::new(text)
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme.face))
                .title(Span::styled(
                    " HELP ",
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .style(Style::default().fg(theme.foreground).bg(theme.background));
    frame.render_widget(panel, popup);
}

fn help_line<'a>(key: &'a str, description: &'a str, theme: Theme) -> TextLine<'a> {
    TextLine::from(vec![
        Span::styled(format!("{key:>7}  "), Style::default().fg(theme.accent)),
        Span::styled(description, Style::default().fg(theme.foreground)),
    ])
}

fn render_too_small(frame: &mut Frame, area: Rect, theme: Theme) {
    frame.render_widget(
        Paragraph::new("COCLOCK\n\nTerminal too small\nResize to at least 32 × 10\n\nq  quit")
            .alignment(Alignment::Center)
            .style(Style::default().fg(theme.accent).bg(theme.background)),
        vertically_center(area, 7.min(area.height)),
    );
}

fn digit_origin(index: usize, digit_count: usize, spacing: DigitSpacing) -> f64 {
    let mut x = 0.0;
    for previous in 0..index {
        x += DIGIT_WIDTH;
        x += canvas_gap_after(previous, digit_count, spacing);
    }
    x
}

fn clock_world_width(digit_count: usize, spacing: DigitSpacing) -> f64 {
    let gaps = (0..digit_count.saturating_sub(1))
        .map(|index| canvas_gap_after(index, digit_count, spacing))
        .sum::<f64>();
    DIGIT_WIDTH * digit_count as f64 + gaps
}

fn canvas_gap_after(index: usize, digit_count: usize, spacing: DigitSpacing) -> f64 {
    let grouped = index == 1 || (digit_count == 6 && index == 3);
    match (spacing, grouped) {
        (DigitSpacing::Tight, false) => 0.28,
        (DigitSpacing::Tight, true) => 1.35,
        (DigitSpacing::Normal, false) => 0.68,
        (DigitSpacing::Normal, true) => 2.55,
        (DigitSpacing::Wide, false) => 1.10,
        (DigitSpacing::Wide, true) => 3.35,
    }
}

fn compact_gap_after(index: usize, digit_count: usize, spacing: DigitSpacing) -> &'static str {
    let grouped = index == 1 || (digit_count == 6 && index == 3);
    match (spacing, grouped) {
        (DigitSpacing::Tight, false) => "",
        (DigitSpacing::Tight, true) => " ",
        (DigitSpacing::Normal, false) => " ",
        (DigitSpacing::Normal, true) => "   ",
        (DigitSpacing::Wide, false) => "  ",
        (DigitSpacing::Wide, true) => "     ",
    }
}

fn fitted_canvas_rect(area: Rect, world_width: f64) -> Rect {
    let world_aspect = world_width / WORLD_HEIGHT;
    let width_from_height = (f64::from(area.height) * 2.0 * world_aspect).floor() as u16;

    let (width, height) = if width_from_height <= area.width {
        (width_from_height.max(1), area.height)
    } else {
        let height = (f64::from(area.width) / (2.0 * world_aspect)).floor() as u16;
        (area.width, height.max(1))
    };

    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

fn vertically_center(area: Rect, height: u16) -> Rect {
    Rect {
        x: area.x,
        y: area.y + area.height.saturating_sub(height) / 2,
        width: area.width,
        height: height.min(area.height),
    }
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width: width.min(area.width),
        height: height.min(area.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeId;

    #[test]
    fn digit_origins_include_larger_group_gaps() {
        let ordinary = digit_origin(1, 6, DigitSpacing::Normal)
            - digit_origin(0, 6, DigitSpacing::Normal)
            - DIGIT_WIDTH;
        let grouped = digit_origin(2, 6, DigitSpacing::Normal)
            - digit_origin(1, 6, DigitSpacing::Normal)
            - DIGIT_WIDTH;
        assert!((ordinary - 0.68).abs() < 1e-12);
        assert!((grouped - 2.55).abs() < 1e-12);
    }

    #[test]
    fn fitted_canvas_never_exceeds_available_area() {
        for area in [Rect::new(0, 0, 100, 20), Rect::new(2, 3, 160, 14)] {
            let fitted = fitted_canvas_rect(area, clock_world_width(6, DigitSpacing::Normal));
            assert!(fitted.width <= area.width);
            assert!(fitted.height <= area.height);
            assert!(fitted.x >= area.x && fitted.y >= area.y);
        }
    }

    #[test]
    fn renders_braille_hand_skeleton_in_a_large_terminal() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 14, 12, 34, 56)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            crate::todo::TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        let mut terminal = Terminal::new(TestBackend::new(120, 20)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");

        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        let braille_cells = symbols
            .chars()
            .filter(|symbol| ('\u{2800}'..='\u{28ff}').contains(symbol))
            .count();
        assert!(symbols.contains("COCLOCK"));
        assert!(braille_cells > 100, "rendered only {braille_cells} cells");
    }

    #[test]
    fn focus_mode_hides_chrome_but_still_renders_the_todo_panel() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 14, 12, 34, 56)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let mut app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            crate::todo::TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        app.focus_mode = true;
        app.todo_open = true;
        let mut terminal = Terminal::new(TestBackend::new(120, 20)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(!symbols.contains("COCLOCK"));
        assert!(!symbols.contains("quit"));
        assert!(symbols.contains("No active tasks"));
        assert!(symbols.contains("x close"));
        assert!(
            symbols
                .chars()
                .any(|symbol| ('\u{2800}'..='\u{28ff}').contains(&symbol))
        );
    }

    #[test]
    fn literary_excerpt_renders_below_the_clock() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 15, 12, 34, 0)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let literary = crate::literary::LiteraryClock::load(
            true,
            crate::literary::LiteraryPosition::Bottom,
            std::time::Duration::from_secs(30),
            None,
        )
        .expect("embedded source is valid");
        let title = literary
            .current(&wall_time)
            .expect("current excerpt")
            .excerpt
            .expect("12:34 has an excerpt")
            .title
            .clone();
        let app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            literary,
            crate::world::WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            crate::todo::TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");

        let title_row = terminal
            .backend()
            .buffer()
            .content()
            .chunks(120)
            .position(|row| {
                row.iter()
                    .map(|cell| cell.symbol())
                    .collect::<String>()
                    .contains(&title)
            })
            .expect("attribution is rendered");
        assert!(title_row > 20, "attribution rendered on row {title_row}");
    }

    #[test]
    fn literary_clock_renders_timeless_placeholder_for_missing_minute() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 15, 6, 7, 0)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let literary = crate::literary::LiteraryClock::load(
            true,
            crate::literary::LiteraryPosition::Bottom,
            std::time::Duration::from_secs(30),
            None,
        )
        .expect("embedded source is valid");
        assert!(
            literary
                .current(&wall_time)
                .expect("placeholder selection")
                .excerpt
                .is_none()
        );
        let app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            literary,
            crate::world::WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            crate::todo::TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        let without_cell_padding: String = symbols
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect();
        assert!(without_cell_padding.contains("此刻，书页暂时保持沉默。"));
        assert!(!symbols.contains("nearest"));
    }

    #[test]
    fn world_clock_row_renders_configured_iana_zones() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 15, 12, 34, 56)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let world_config = crate::world::WorldClockConfig {
            enabled: true,
            ..crate::world::WorldClockConfig::default()
        };
        let app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::from_config(&world_config).unwrap(),
            crate::layout::DisplayLayout::default(),
            crate::todo::TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        let mut terminal = Terminal::new(TestBackend::new(140, 24)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(symbols.contains("WORLD"));
        assert!(symbols.contains("HONG KONG"));
        assert!(symbols.contains("LONDON"));
    }

    #[test]
    fn compact_layout_can_hide_seconds_and_inactive_hands() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 15, 12, 34, 56)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let layout = crate::layout::DisplayLayout {
            show_seconds: false,
            renderer: ClockRenderer::Compact,
            digit_spacing: DigitSpacing::Tight,
            show_inactive_hands: false,
        };
        let app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::disabled(),
            layout,
            crate::todo::TodoList::default(),
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        let mut terminal = Terminal::new(TestBackend::new(120, 20)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert_eq!(app.formatted_time(), "12:34");
        assert!(symbols.contains('━'));
        assert!(!symbols.contains('╲'));
        assert!(
            !symbols
                .chars()
                .any(|symbol| ('\u{2800}'..='\u{28ff}').contains(&symbol))
        );
    }

    #[test]
    fn todo_preview_and_panel_render_tasks_on_the_main_screen() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 15, 12, 34, 56)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let todos = crate::todo::TodoList::from_items(vec![
            crate::todo::TodoItem {
                text: "write documentation".into(),
                done: true,
                pomodoros: 2,
                completed_at: Some("2026-08-15T11:20:30+08:00".into()),
            },
            crate::todo::TodoItem {
                text: "publish release".into(),
                done: false,
                pomodoros: 0,
                completed_at: None,
            },
        ])
        .unwrap();
        let mut app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            todos,
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        let mut terminal = Terminal::new(TestBackend::new(100, 24)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let preview_symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(preview_symbols.contains("TODO  [ ] publish release"));
        assert!(preview_symbols.contains("1 remaining"));

        app.todo_open = true;
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(symbols.contains("TODO · ACTIVE 1"));
        assert!(symbols.contains("[ ] publish release"));
        assert!(!symbols.contains("write documentation"));

        app.todo.toggle_view();
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let archive_symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(archive_symbols.contains("TODO · ARCHIVE 1"));
        assert!(archive_symbols.contains("[x] write documentation"));
        assert!(archive_symbols.contains("2 pom"));
        assert!(archive_symbols.contains("2026-08-15 11:20:30"));

        app.todo_open = false;
        app.todo.toggle_view();
        assert!(app.todo.toggle_selected(
            chrono::DateTime::parse_from_rfc3339("2026-08-15T12:34:56+08:00").unwrap()
        ));
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let completed_symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(!completed_symbols.contains("remaining"));
    }

    #[test]
    fn bound_pomodoro_shows_the_focused_todo_on_the_main_screen() {
        use chrono::TimeZone;
        use ratatui::{Terminal, backend::TestBackend};

        let wall_time = chrono::Local
            .with_ymd_and_hms(2026, 8, 16, 9, 0, 0)
            .single()
            .expect("valid local time");
        let now = Instant::now();
        let todos = crate::todo::TodoList::from_items(vec![crate::todo::TodoItem {
            text: "finish pomodoro feature".into(),
            done: false,
            pomodoros: 0,
            completed_at: None,
        }])
        .unwrap();
        let mut app = App::new(
            wall_time,
            now,
            ThemeId::TokyoNight,
            None,
            false,
            crate::literary::LiteraryClock::disabled(),
            crate::world::WorldClock::disabled(),
            crate::layout::DisplayLayout::default(),
            todos,
            false,
            false,
            1,
            DisplayMode::Clock,
            std::time::Duration::from_secs(300),
            std::time::Duration::from_secs(1500),
            std::time::Duration::from_secs(300),
            true,
        );
        assert!(app.start_pomodoro_for_selected(now));
        let mut terminal = Terminal::new(TestBackend::new(120, 20)).expect("test terminal");
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(symbols.contains("POMODORO"));
        assert!(symbols.contains("FOCUS"));
        assert!(symbols.contains("focus 00:25:00 / break 00:05:00"));
        assert!(symbols.contains("finish pomodoro feature"));
        assert!(symbols.contains("00:25:00"));

        app.todo_open = true;
        assert!(!app.delete_selected_todo());
        terminal
            .draw(|frame| render(frame, &app, now))
            .expect("render succeeds");
        let notice_symbols: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(notice_symbols.contains("Running Pomodoro protects this task"));
        assert!(notice_symbols.contains("Space pause, then delete"));
    }
}
