use iced::{
    time,
    widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke, Text},
    Color, Element, Length, Point, Rectangle, Renderer, Subscription, Theme,
};
use std::time::{Duration, Instant};
use std::collections::HashMap;

use super::super::time_formatter::{generate_gap_string, format_duration_from_f32};
use super::colors;
use super::super::{PitStatus, PitSchedule, RaceState};

const MAX_ROW_HEIGHT: f32 = 54.0;
const MIN_ROW_HEIGHT: f32 = 27.0;
const ROW_GAP: f32 = 0.0;
// const ROW_STEP: f32 = ROW_HEIGHT + ROW_GAP;
const ANIMATION_DURATION: Duration = Duration::from_millis(500);
const EVENT_HEADER_HEIGHT: f32 = 36.0;
const HEADER_HEIGHT: f32 = 28.0;
const TOTAL_HEADER_HEIGHT: f32 = EVENT_HEADER_HEIGHT + HEADER_HEIGHT;

type DriverId = String;

pub struct RaceTower {
    rows: HashMap<DriverId, RaceRow>,
    width: f32,
    max_height: f32,
    row_height: f32,
    laps_in_event: u32,
    session_duration_s: f32,
    event_is_time_based: bool,
}

#[derive(Clone)]
struct RaceRow {
    rank: usize,
    color: Color,
    y: f32,
    from_y: f32,
    target_y: f32,
    animation_started: Instant,
}

#[derive(Clone)]
struct RaceViewRow {
    rank: usize,
    info: super::DisplayedParticipantInfo,
    y: f32,
    name: String,
    color: Color,
}

#[derive(Clone, Debug)]
pub enum RaceMessage {
    Tick(Instant),
    UpdateRoster(Instant),
}

impl RaceTower {
    pub fn new(
        width: f32,
        max_height: f32,
        laps_in_event: u32,
        session_duration_s: f32,
    ) -> Self {
        RaceTower {
            rows: HashMap::new(),
            width: width,
            max_height: max_height,
            row_height: MAX_ROW_HEIGHT,
            laps_in_event: laps_in_event,
            session_duration_s: session_duration_s,
            event_is_time_based: laps_in_event == 0
        }
    }

    pub fn view(
        &self,
        current_order: &[super::DisplayedParticipantInfo],
        best_lap: f32,
        time_remaining_in_session: f32,
    ) -> Element<'_, RaceMessage> {
        let rows: Vec<RaceViewRow> = current_order
            .iter()
            .filter_map(|info| {
                let row_state = self.rows.get(&info.name)?;

                // Use the current row rank instead of updating the rank
                // immediately. This makes the displayed rank reliant on the
                // actual position updates so that it changes when the animation
                // begins in update_roster.
                Some(RaceViewRow {
                    rank: row_state.rank,
                    info: info.clone(),
                    y: row_state.y,
                    name: info.name.clone(),
                    color: row_state.color,
                })
            })
            .collect();

        let gaps_height = rows.len().saturating_sub(1) as f32 * ROW_GAP;
        let canvas_height = TOTAL_HEADER_HEIGHT +
            rows.len() as f32 * self.row_height +
            gaps_height;

        let current_lead_lap = if current_order.len() > 0 { current_order[0].lap } else { 1 };

        let canvas = RaceCanvas {
            rows: rows,
            row_height: self.row_height,
            fastest_lap: best_lap,
            laps_in_event: self.laps_in_event,
            current_lead_lap: current_lead_lap,
            _session_duration_s: self.session_duration_s,
            time_remaining_in_session: time_remaining_in_session,
            event_is_time_based: self.event_is_time_based
        };

        Canvas::new(canvas)
            .width(Length::Fixed(self.width))
            .height(Length::Fixed(canvas_height))
            .into()
    }

    pub fn subscription(&self) -> Subscription<RaceMessage> {
        Subscription::batch([
            time::every(Duration::from_millis(16)).map(RaceMessage::Tick),
            time::every(Duration::from_secs(2)).map(RaceMessage::UpdateRoster),
        ])
    }

    pub fn update(&mut self, message: RaceMessage) {
        match message {
            RaceMessage::Tick(now) => {
                for row in self.rows.values_mut() {
                    row.update_position(now);
                }
            },
            _ => {}
        }
    }

    pub fn update_roster(&mut self, incoming_order: &[super::DisplayedParticipantInfo], now: Instant) {
        self.row_height = self.calculate_row_height(incoming_order.len());
        let row_step = self.row_height + ROW_GAP;

        for (index, info) in incoming_order.iter().enumerate() {
            let target_y = TOTAL_HEADER_HEIGHT + index as f32 * row_step;
            let id = &info.name;
            let position = index + 1;

            match self.rows.get_mut(id) {
                Some(row) => {
                    // Preserve the current visual position if retargeting mid-animation.
                    row.update_position(now);
                    row.from_y = row.y;
                    row.target_y = target_y;
                    row.rank = position;
                    row.animation_started = now;
                }
                None => {
                    // New drivers start at their target position.
                    self.rows.insert(
                        id.clone(),
                        RaceRow::new(
                            info,
                            position,
                            target_y,
                            now
                        )
                    );
                }
            }
        }

        // Departed drivers are removed immediately.
        self.rows.retain(|id, _|
            incoming_order
                .iter()
                .any(|participant| participant.name == *id)
        );
    }

    fn calculate_row_height(&self, row_count: usize) -> f32 {
        if row_count == 0 {
            return MAX_ROW_HEIGHT;
        }

        let gaps_height = (row_count - 1) as f32 * ROW_GAP;
        let available_for_rows = (self.max_height - TOTAL_HEADER_HEIGHT - gaps_height).max(0.0);

        (available_for_rows / row_count as f32)
            .clamp(MIN_ROW_HEIGHT, MAX_ROW_HEIGHT)
    }
}

struct RaceCanvas {
    rows: Vec<RaceViewRow>,
    row_height: f32,
    fastest_lap: f32,
    laps_in_event: u32,
    current_lead_lap: u32,
    _session_duration_s: f32,
    time_remaining_in_session: f32,
    event_is_time_based: bool,
}

impl canvas::Program<RaceMessage> for RaceCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(_renderer, bounds.size());

        draw_event_header(
            &mut frame,
            bounds.width,
            self.laps_in_event,
            self.current_lead_lap,
            self.time_remaining_in_session,
            self.event_is_time_based,
        );

        draw_header(&mut frame, EVENT_HEADER_HEIGHT, bounds.width);

        for row in self.rows.iter() {
            draw_row(&mut frame, row, bounds.width, self.row_height, self.fastest_lap);
        }

        vec![frame.into_geometry()]
    }
}

fn ellipsize(name: &str, max_chars: usize) -> String {
    let chars: Vec<char> = name.chars().collect();

    if chars.len() <= max_chars {
        return name.to_owned();
    }

    let keep = max_chars.saturating_sub(1);
    String::from(format!("{}…", chars.iter().take(keep).collect::<String>()))
}

fn draw_event_header(
    frame: &mut Frame,
    width: f32,
    laps_in_event: u32,
    current_lead_lap: u32,
    time_remaining_s: f32,
    event_is_time_based: bool,
) {
    let is_last_lap =
        (!event_is_time_based && laps_in_event > 0 && current_lead_lap >= laps_in_event) ||
        (event_is_time_based && time_remaining_s <= 0.0);

    if is_last_lap {
        // Checkered background
        let cell = 8.0;
        let cols = (width / cell).ceil() as u32;
        let rows = (EVENT_HEADER_HEIGHT / cell).ceil() as u32;

        for row in 0..rows {
            for col in 0..cols {
                let square = Path::rectangle(
                    Point::new(col as f32 * cell, row as f32 * cell),
                    iced::Size::new(cell, cell),
                );

                let color = if (row + col) % 2 == 0 {
                    Color::WHITE
                } else {
                    Color::from_rgb(0.08, 0.09, 0.12)
                };

                frame.fill(&square, color);
            }
        }
    } else {
        let background = Path::rectangle(
            Point::new(0.0, 0.0),
            iced::Size::new(width, EVENT_HEADER_HEIGHT),
        );
        frame.fill(&background, colors::BACKGROUND);

        let label = if event_is_time_based {
            String::from(format_duration_from_f32(Some(time_remaining_s.max(0.0)), 0))
        } else {
            String::from(format!("Lap: {} / {}", current_lead_lap, laps_in_event))
        };

        frame.fill_text(Text {
            content: label,
            position: Point::new(width / 2.0, EVENT_HEADER_HEIGHT / 2.0),
            color: Color::WHITE,
            size: 16.0.into(),
            align_x: iced::alignment::Horizontal::Center.into(),
            align_y: iced::alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

fn draw_header(frame: &mut Frame, y: f32, width: f32) {
    let background = Path::rectangle(
        Point::new(0.0, y),
        iced::Size::new(width, HEADER_HEIGHT),
    );
    frame.fill(&background, Color::from_rgb(0.16, 0.17, 0.20));

    for (label, x) in [
        ("POS", 8.0),
        ("DRIVER", 48.0),
        ("GAP", 145.0),
        ("LAST", 210.0),
        ("BEST", 280.0),
    ] {
        frame.fill_text(Text {
            content: label.to_string(),
            position: Point::new(x, y + 6.0),
            color: Color::from_rgb(0.72, 0.74, 0.78),
            size: 12.0.into(),
            ..Text::default()
        });
    }
}

fn draw_row(
    frame: &mut Frame,
    row: &RaceViewRow,
    width: f32,
    row_height: f32,
    fastest_lap: f32,
) {
    // Background panel
    let background = Path::rectangle(
        Point::new(0.0, row.y),
        iced::Size::new(width, row_height),
    );

    frame.fill(&background, colors::BACKGROUND);
    frame.stroke(
        &background,
        Stroke::default().with_color(Color::from_rgb(0.25, 0.27, 0.32)),
    );

    // Team colored stripe
    let stripe = Path::rectangle(
        Point::new(38.0, row.y + 8.0),
        iced::Size::new(5.0, row_height - 16.0),
    );
    frame.fill(&stripe, row.color);

    let display_name = ellipsize(&row.name, 12);
    let gap_string = generate_gap_string(row.info.gap_laps, row.info.gap_time, 1);
    let _relative_string = generate_gap_string(row.info.relative_laps, row.info.relative_time, 1);
    let best_lap_string = format_duration_from_f32(row.info.best_lap_opt, 3);
    let last_lap_string = format_duration_from_f32(row.info.last_lap_opt, 3);

    let retired = row.info.pit_status == PitStatus::InGarage;

    let foreground_color = if retired {
        colors::FOREGROUND_COLOR
    } else {
        colors::FOREGROUND_COLOR
    };

    let best_lap_color = if row.info.best_lap_opt == Some(fastest_lap) {
        colors::FASTEST_LAP_COLOR
    } else {
        colors::FOREGROUND_COLOR
    };

    let last_lap_color = match row.info.last_lap_opt {
        Some(last_lap_time) if last_lap_time == fastest_lap => {
            colors::FASTEST_LAP_COLOR
        }
        Some(last_lap_time) if Some(last_lap_time) == row.info.best_lap_opt => {
            colors::PERSONAL_BEST_LAP_COLOR
        }
        _ => colors::FOREGROUND_COLOR,
    };

    let foreground_color = if retired { colors::with_alpha(foreground_color, 0.5) } else { foreground_color };
    let best_lap_color = if retired { colors::with_alpha(best_lap_color, 0.5) } else { best_lap_color };
    let last_lap_color = if retired { colors::with_alpha(last_lap_color, 0.5) } else { last_lap_color };

    for (content, x, color) in [
        (row.rank.to_string(), 8.0, foreground_color), // position
        (display_name, 48.0, foreground_color), // name
        (gap_string, 145.0, foreground_color), // gap string
        (last_lap_string, 210.0, last_lap_color),
        (best_lap_string, 280.0, best_lap_color),
    ] {
        frame.fill_text(Text {
            content,
            position: Point::new(x, row.y + 12.0),
            color: color,
            size: 13.0.into(),
            ..Text::default()
        });
    }

    let slot1_x = width - 52.0;
    let slot2_x = width - 28.0;
    let badge_y = row.y + (row_height - 20.0) / 2.0;

    if row.info.race_state == RaceState::Finished {
        draw_checkered_badge(frame, slot1_x, badge_y);
    } else if row.info.pit_status != PitStatus::NotInPits {
        draw_badge(frame, slot1_x, badge_y, "P", Color::from_rgb(0.10, 0.35, 0.85));
    }

    if row.info.race_state == RaceState::Disqualified {
        draw_badge(
            frame,
            slot2_x,
            badge_y,
            "DQ",
            Color::from_rgb(0.75, 0.12, 0.12),
        );
    }
    else if row.info.pit_schedule == PitSchedule::DriveThrough {
        draw_badge(
            frame,
            slot2_x,
            badge_y,
            "DT",
            Color::from_rgb(0.75, 0.12, 0.12),
        );
    } else if row.info.best_lap_opt == Some(fastest_lap) {
        draw_stopwatch_badge(
            frame,
            slot2_x,
            badge_y,
            super::colors::FASTEST_LAP_COLOR,
        );
    }
}

fn draw_badge(frame: &mut Frame, x: f32, y: f32, label: &str, bg: Color) {
    let size = 20.0;
    let badge = Path::rectangle(
        Point::new(x, y),
        iced::Size::new(size, size),
    );

    frame.fill(&badge, bg);

    frame.fill_text(Text {
        content: label.to_string(),
        position: Point::new(x + size / 2.0, y + size / 2.0),
        color: Color::WHITE,
        size: 14.0.into(),
        align_x: iced::alignment::Horizontal::Center.into(),
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

fn draw_stopwatch_badge(frame: &mut Frame, x: f32, y: f32, bg: Color) {
    let size = 20.0;
    let center = Point::new(x + size / 2.0, y + size / 2.0);

    let badge = Path::rectangle(
        Point::new(x, y),
        iced::Size::new(size, size),
    );
    frame.fill(&badge, bg);

    // Watch face
    let face = Path::circle(center, 5.5);
    frame.stroke(
        &face,
        Stroke::default()
            .with_color(Color::WHITE)
            .with_width(1.5),
    );

    // Crown and side button
    frame.stroke(
        &Path::line(
            Point::new(center.x - 2.0, y + 2.0),
            Point::new(center.x + 2.0, y + 2.0),
        ),
        Stroke::default().with_color(Color::WHITE).with_width(1.5),
    );
    frame.stroke(
        &Path::line(
            Point::new(center.x + 5.0, y + 5.0),
            Point::new(center.x + 7.0, y + 6.0),
        ),
        Stroke::default().with_color(Color::WHITE).with_width(1.5),
    );

    // Hand
    frame.stroke(
        &Path::line(center, Point::new(center.x + 2.5, center.y - 1.5)),
        Stroke::default().with_color(Color::WHITE).with_width(1.2),
    );
}

fn draw_checkered_badge(frame: &mut Frame, x: f32, y: f32) {
    let _size = 20.0;
    let cell = 3.0;
    let start_x = x + 5.0;
    let start_y = y + 3.0;

    // Flag pole
    frame.stroke(
        &Path::line(
            Point::new(x + 4.0, y + 3.0),
            Point::new(x + 4.0, y + 17.0),
        ),
        Stroke::default().with_color(Color::WHITE).with_width(1.5),
    );

    // 3 × 3 checker pattern
    for row in 0..3 {
        for col in 0..3 {
            if (row + col) % 2 == 0 {
                let square = Path::rectangle(
                    Point::new(
                        start_x + col as f32 * cell,
                        start_y + row as f32 * cell,
                    ),
                    iced::Size::new(cell, cell),
                );
                frame.fill(&square, Color::WHITE);
            }
        }
    }
}

impl RaceRow {
    fn new(
        info: &super::DisplayedParticipantInfo,
        rank: usize,
        y: f32,
        now: Instant,
    ) -> Self {
        Self {
            rank,
            color: color_for_driver(&info.name),
            y,
            from_y: y,
            target_y: y,
            animation_started: now,
        }
    }

    fn update_position(&mut self, now: Instant) {
        let elapsed = now
            .saturating_duration_since(self.animation_started)
            .as_secs_f32();

        let duration = ANIMATION_DURATION.as_secs_f32();
        let t = (elapsed / duration).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);

        self.y = self.from_y + (self.target_y - self.from_y) * eased;
    }
}

const DRIVER_COLORS: [Color; 8] = [
    Color::from_rgb(0.20, 0.55, 0.95),
    Color::from_rgb(0.95, 0.35, 0.30),
    Color::from_rgb(0.25, 0.75, 0.50),
    Color::from_rgb(0.90, 0.65, 0.20),
    Color::from_rgb(0.65, 0.40, 0.90),
    Color::from_rgb(0.20, 0.75, 0.78),
    Color::from_rgb(0.90, 0.40, 0.68),
    Color::from_rgb(0.70, 0.72, 0.30),
];

fn color_for_driver(id: &str) -> Color {
    // Small deterministic hash; same ID gets the same palette entry.
    let hash = id.bytes().fold(0usize, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as usize)
    });

    DRIVER_COLORS[hash % DRIVER_COLORS.len()]
}
