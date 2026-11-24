use iced::{
    alignment,
    time,
    widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke, Text},
    Color, Element, Length, Point, Rectangle, Renderer, Subscription, Theme,
};
use std::time::{Duration, Instant};

const ROW_HEIGHT: f32 = 54.0;
const ROW_GAP: f32 = 8.0;
const ROW_STEP: f32 = ROW_HEIGHT + ROW_GAP;
const ANIMATION_DURATION: Duration = Duration::from_millis(500);

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .subscription(App::subscription)
        .run()
}

struct App {
    rows: [Row; 2],
    next_swap: Instant,
}

#[derive(Clone)]
struct Row {
    driver: &'static str,
    number: &'static str,
    color: Color,
    y: f32,
    from_y: f32,
    target_y: f32,
    animation_started: Instant,
}

#[derive(Debug, Clone)]
enum Message {
    Tick(Instant),
}

impl App {
    fn new() -> Self {
        let now = Instant::now();

        Self {
            rows: [
                Row::new("VER", "1", Color::from_rgb(0.1, 0.4, 0.9), 0.0, now),
                Row::new("HAM", "44", Color::from_rgb(0.1, 0.8, 0.8), ROW_STEP, now),
            ],
            next_swap: now + Duration::from_secs(3),
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Tick(now) => {
                for row in &mut self.rows {
                    row.update_position(now);
                }

                if now >= self.next_swap {
                    self.swap_targets(now);
                    self.next_swap = now + Duration::from_secs(3);
                }
            }
        }
    }

    fn swap_targets(&mut self, now: Instant) {
        for row in &mut self.rows {
            // Retarget from the row's displayed position, so a new transition
            // won't jump if it interrupts an animation.
            row.update_position(now);
            row.from_y = row.y;
            row.target_y = if row.target_y == 0.0 { ROW_STEP } else { 0.0 };
            row.animation_started = now;
        }
    }

    fn view(&self) -> Element<'_, Message> {
        Canvas::new(Tower {
            rows: self.rows.clone(),
        })
        .width(Length::Fixed(360.0))
        .height(Length::Fixed(140.0))
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            time::every(Duration::from_millis(16)).map(Message::Tick),
            time::every(Duration::from_secs(3)).map(Message::Tick),
        ])
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl Row {
    fn new(
        driver: &'static str,
        number: &'static str,
        color: Color,
        y: f32,
        now: Instant,
    ) -> Self {
        Self {
            driver,
            number,
            color,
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

#[derive(Clone)]
struct Tower {
    rows: [Row; 2],
}

impl canvas::Program<Message> for Tower {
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

        for (rank, row) in self.rows.iter().enumerate() {
            let y = row.y;
            let background = Path::rectangle(
                Point::new(0.0, y),
                iced::Size::new(bounds.width, ROW_HEIGHT),
            );

            frame.fill(&background, Color::from_rgb(0.08, 0.09, 0.12));
            frame.stroke(
                &background,
                Stroke::default().with_color(Color::from_rgb(0.25, 0.27, 0.32)),
            );

            frame.fill_text(Text {
                content: format!("{}", rank + 1),
                position: Point::new(14.0, y + 16.0),
                color: Color::WHITE,
                size: 18.0.into(),
                ..Text::default()
            });

            let stripe = Path::rectangle(
                Point::new(48.0, y + 8.0),
                iced::Size::new(5.0, ROW_HEIGHT - 16.0),
            );
            frame.fill(&stripe, row.color);

            frame.fill_text(Text {
                content: row.number.to_string(),
                position: Point::new(66.0, y + 16.0),
                color: Color::from_rgb(0.7, 0.72, 0.76),
                size: 16.0.into(),
                ..Text::default()
            });

            frame.fill_text(Text {
                content: row.driver.to_string(),
                position: Point::new(116.0, y + 14.0),
                color: Color::WHITE,
                size: 20.0.into(),
                ..Text::default()
            });
        }

        vec![frame.into_geometry()]
    }
}
