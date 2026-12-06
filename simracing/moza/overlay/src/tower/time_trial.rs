use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::{
    time,
    widget::{column, container, row, button, text},
    Color, Element, Length, Subscription, Theme,
};

use shared_memory::PitStatus;
use crate::stint::Stint;
use crate::colors;
use crate::time_formatter::format_duration_from_f32;

pub struct TimeTrialTower {
    data: Arc<Mutex<super::super::PCars2Data>>,
    stint_data: Stint,
    last_state: super::super::PCars2SessionState,
    last_pit_mode: PitStatus,
    fastest_session_lap: f32,
    stint_initialized: bool,
}

#[derive(Clone, Debug)]
pub enum TimeTrialMessage {
    Tick,
    SelectLap(usize),
}

impl TimeTrialTower {
    pub fn new(
        data: Arc<Mutex<super::super::PCars2Data>>,
    ) -> Self {
        TimeTrialTower {
            data,
            stint_data: Stint::default(),
            last_state: super::super::PCars2SessionState::SessionInvalid,
            last_pit_mode: PitStatus::InGarage,
            fastest_session_lap: -1.0,
            stint_initialized: false,
        }
    }

    pub fn update(&mut self, message: TimeTrialMessage) -> iced::Task<TimeTrialMessage> {
        match message {
            TimeTrialMessage::Tick => {
                let data = self.data.lock().expect("telemetry mutex poisoned");

                if !self.stint_initialized {
                    self.stint_data.set_weather(&data);
                    self.stint_initialized = true;
                }

                if self.last_state != data.session_state() {
                    self.fastest_session_lap = -1.0;
                    self.last_state = data.session_state();
                    self.stint_data = Stint::default();
                    self.stint_data.set_weather(&data);
                }

                if !data.session_is_valid() {
                    return iced::Task::none();
                }

                let current_pit_mode = data.pit_mode();
                let pit_mode_changed = self.last_pit_mode != current_pit_mode;
                let finished_stint = pit_mode_changed && current_pit_mode == PitStatus::InGarage;
                self.last_pit_mode = current_pit_mode;

                if finished_stint {
                    self.stint_data.finalize();

                    let filename = generate_filename();
                    match Stint::save_json(&self.stint_data, &filename) {
                        Ok(()) => println!("Saved stint to {}", &filename),
                        Err(_err) => eprintln!("Failed to save stint to {}!", &filename)
                    };
                    self.stint_data = Stint::default();
                    self.stint_data.set_weather(&data);
                } else {
                    self.stint_data.update(&data);
                }

                iced::Task::none()
            },
            TimeTrialMessage::SelectLap(_lap_num) => {
                iced::Task::none()
            },
        }
    }

    pub fn view(&self) -> Element<'_, TimeTrialMessage> {
        let data = self.data.lock().expect("telemetry mutex poisoned");
        let lap_rows = self.stint_data.laps
            .iter()
            .enumerate()
            .map(|(idx, info)| {
                let lap_time_color = colors::get_time_attack_time_color(info.valid, info.world_best_lap,
                    info.personal_best_lap, info.session_best_lap);
                let sector1_color = colors::get_time_attack_time_color(info.valid, info.world_best_sector1,
                    info.personal_best_sector1, info.session_best_sector1);
                let sector2_color = colors::get_time_attack_time_color(info.valid, info.world_best_sector2,
                    info.personal_best_sector2, info.session_best_sector2);
                let sector3_color = colors::get_time_attack_time_color(info.valid, info.world_best_sector3,
                    info.personal_best_sector3, info.session_best_sector3);
                button(
                    row![
                        generate_text_block(info.lap_number, 1, colors::FOREGROUND_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(info.time), 3), 2, lap_time_color, 12),
                        generate_text_block(format_duration_from_f32(Some(info.sector1_time), 3), 2, sector1_color, 12),
                        generate_text_block(format_duration_from_f32(Some(info.sector2_time), 3), 2, sector2_color, 12),
                        generate_text_block(format_duration_from_f32(Some(info.sector3_time), 3), 2, sector3_color, 12),
                    ]
                    .spacing(4)
                )
                .style(|_theme, _status| {
                    button::Style::default().with_background(Color::TRANSPARENT)
                })
                .on_press(TimeTrialMessage::SelectLap(idx))
                .into()
            });

        container(
            column![
                column![
                    row![
                        generate_text_block("L",    1, colors::FOREGROUND_COLOR, 16),
                        generate_text_block("Time", 2, colors::FOREGROUND_COLOR, 16),
                        generate_text_block("S1",   2, colors::FOREGROUND_COLOR, 16),
                        generate_text_block("S2",   2, colors::FOREGROUND_COLOR, 16),
                        generate_text_block("S3",   2, colors::FOREGROUND_COLOR, 16),
                    ].spacing(4)
                ],
                column![
                    row![
                        generate_text_block("World", 1, colors::FOREGROUND_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_lap_time()), 3), 2, colors::FASTEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_sector1_time()), 3), 2, colors::FASTEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_sector2_time()), 3), 2, colors::FASTEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_sector3_time()), 3), 2, colors::FASTEST_LAP_COLOR, 12),
                    ]
                ],
                column![
                    row![
                        generate_text_block("Personal", 1, colors::FOREGROUND_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_lap_time()), 3), 2, colors::PERSONAL_BEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_sector1_time()), 3), 2, colors::PERSONAL_BEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_sector2_time()), 3), 2, colors::PERSONAL_BEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_sector3_time()), 3), 2, colors::PERSONAL_BEST_LAP_COLOR, 12),
                    ]
                ],
                column(lap_rows).spacing(4),
            ]
            .spacing(8),
        )
        .padding(12)
        .style(|_theme: &Theme| {
            container::Style {
                background: Some(Color::from_rgba(0.02, 0.02, 0.02, 0.72).into()),
                text_color: Some(Color::WHITE),
                ..Default::default()
            }
        })
        .into()
    }

    pub fn subscription(&self) -> Subscription<TimeTrialMessage> {
        Subscription::batch([
            time::every(Duration::from_millis(50)).map(|_| TimeTrialMessage::Tick),
        ])
    }
}

fn generate_filename() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before the Unix epoch")
        .as_secs() as i64;

    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);

    // Convert days since 1970-01-01 to a Gregorian date.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);

    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;

    String::from(format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}.json"))
}

fn generate_text_block<'a>(
    position:impl text::IntoFragment<'a>,
    width:u16,
    color:Color,
    text_size:u32
) -> iced::widget::Text<'a> {
    text(position)
        .width(Length::FillPortion(width))
        .color(color)
        .size(text_size)
}
