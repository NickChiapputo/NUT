mod relative_gap_calculator;
mod colors;
mod lap;
mod time_formatter;

use std::sync::{Arc, Mutex};

use iced::widget::{Text, column, container, row, button, text};
use iced::{application, time, window, Color, Element, Subscription, Theme, Length};

use shared_memory::{self, PCars2Data, PCars2SessionState};
use colors::{PERSONAL_BEST_LAP_COLOR, FASTEST_LAP_COLOR, FOREGROUND_COLOR};
use time_formatter::format_duration_from_f32;

pub fn run(
    data: PCars2Data,
    wheel: moza::MozaWheel
) -> iced::Result {
    let data = Arc::new(Mutex::new(data));
    let wheel = Arc::new(Mutex::new(wheel));

    application(
        {
            let data = Arc::clone(&data);
            let wheel = Arc::clone(&wheel);

            move || {
                (
                    Overlay::new(Arc::clone(&data), Arc::clone(&wheel)),
                    iced::Task::none(),
                )
            }
        },
        Overlay::update,
        Overlay::view,
    )
    .title(Overlay::title)
    .subscription(Overlay::subscription)
    .style(Overlay::style)
    .window(window::Settings {
        size: iced::Size::new(400.0, 1000.0),
        decorations: false,
        transparent: true,
        resizable: false,
        level: window::Level::AlwaysOnTop,
        ..Default::default()
    })
    .run()
}

pub type OverlayResult = iced::Result;

pub struct Overlay {
    data: Arc<Mutex<PCars2Data>>,
    wheel: Arc<Mutex<moza::MozaWheel>>,
    rpm: f32,
    max_rpm: f32,
    participants: Vec<DisplayedParticipantInfo>,
    event_time_remaining: f32,
    last_state: PCars2SessionState,
    fastest_session_lap: f32,
    lap_data: Vec<lap::Lap>,
    plot: Option<iced_plot::PlotWidget>,
    selected_laps_for_telemetry: Vec<usize>,
}

#[derive(Clone)]
struct DisplayedParticipantInfo {
    name: String,
    index: usize,
    overall_position: u32,
    lap: u32,
    lap_distance: f32,
    speed: f32,
    last_lap_opt: Option<f32>,
    best_lap_opt: Option<f32>,
    relative_time: f32,
    relative_laps: u32,
    gap_time: f32,
    gap_laps: u32,
    best_lap_gap: f32,
}

#[derive(Debug, Clone, Default)]
enum Message {
    #[default]
    SelfUpdates,
    OtherDriverUpdates,
    Log,
    SelectLap(usize),
    Plot(iced_plot::PlotUiMessage),
}

impl Overlay {
    pub fn new(
        data: Arc<Mutex<PCars2Data>>,
        wheel: Arc<Mutex<moza::MozaWheel>>
    ) -> Self {
        Self {
            data,
            wheel,
            rpm: 0.0,
            max_rpm: 1.0,
            participants: Vec::new(),
            event_time_remaining: 0.0,
            last_state: PCars2SessionState::SessionInvalid,
            fastest_session_lap: -1.0,
            lap_data: Vec::new(),
            plot: None,
            selected_laps_for_telemetry: Vec::new(),
        }
    }

    pub fn title(&self) -> String {
        String::from("AMS2 Overlay")
    }

    fn update(&mut self, message: Message) -> iced::Task<Message> {
        match message {
            Message::SelfUpdates => {
                let data = self.data.lock().expect("telemetry mutex poisoned");
                let wheel = self.wheel.lock().expect("wheel mutex poisoned");

                if self.last_state != data.session_state() {
                    self.fastest_session_lap = -1.0;
                    self.last_state = data.session_state();
                    self.lap_data.clear();
                    self.selected_laps_for_telemetry.clear();
                }

                self.rpm = data.rpm();
                self.max_rpm = data.max_rpm().max(1.0);
                let rpm = match data.is_pit_limited() {
                    true => data.max_rpm(),
                    false => data.rpm()
                };
                wheel.set_rpm_leds_from_rpm(rpm as i32, data.max_rpm() as i32);

                if data.session_is_valid() && data.get_active_participant().is_active {
                    let active_participant = data.get_active_participant();
                    let lap_num = active_participant.current_lap;
                    let current_sector = active_participant.current_sector;
                    let sector_1_time = data.sector_1_time();
                    let sector_2_time = if current_sector > 0 { data.sector_2_time() } else { 0.0 };
                    let sector_3_time = if current_sector > 1 { data.sector_3_time() } else { 0.0 };
                    let current_lap_time = data.current_lap_time();
                    let lap_valid = data.is_lap_valid();

                    let num_laps_in_list = self.lap_data.len();

                    let updating_existing_lap = self.lap_data.len() > 0 &&
                        self.lap_data[num_laps_in_list - 1].time <= current_lap_time;
                    if updating_existing_lap {
                        let previous_time = self.lap_data[num_laps_in_list - 1].time;
                        if previous_time != current_lap_time {
                            self.lap_data[num_laps_in_list - 1].telemetry.update(&data);
                        }

                        self.lap_data[num_laps_in_list - 1].time = current_lap_time;
                        self.lap_data[num_laps_in_list - 1].sector1_time = sector_1_time;
                        self.lap_data[num_laps_in_list - 1].sector2_time = sector_2_time;
                        self.lap_data[num_laps_in_list - 1].sector3_time = sector_3_time;
                        self.lap_data[num_laps_in_list - 1].valid = lap_valid;
                    } else {
                        if num_laps_in_list > 0 {
                            // need to update the last sector 3 time recording since the last tick doesn't get it before
                            // we get to the next lap. The previous lap sector 3 time will stay populated until sector 3
                            // is started again.
                            self.lap_data[num_laps_in_list - 1].sector3_time = data.sector_3_time();
                            self.lap_data[num_laps_in_list - 1].time = data.last_lap_time();

                            // Update flags for all previous laps.
                            for lap in &mut self.lap_data {
                                lap.update_flags(&data);
                            }
                        }

                        let mut lap = lap::Lap {
                            lap_number: lap_num,
                            time: current_lap_time,
                            sector1_time: sector_1_time,
                            sector2_time: sector_2_time,
                            sector3_time: sector_3_time,
                            valid: lap_valid,
                            ..Default::default()
                        };
                        lap.telemetry.update(&data);
                        self.lap_data.push(lap);
                    }
                }

                iced::Task::none()
            }
            Message::OtherDriverUpdates => {
                let data = self.data.lock().expect("telemetry mutex poisoned");
                if self.last_state != data.session_state() {
                    self.fastest_session_lap = -1.0;
                    self.last_state = data.session_state();
                    self.lap_data.clear();
                }
                self.event_time_remaining = data.event_time_remaining();
                self.participants = data.get_participants()
                    .iter()
                    .enumerate()
                    .filter_map(|(index, info)|
                        if info.name == "Safety Car" {
                            None
                        } else {
                            Some(DisplayedParticipantInfo {
                                name: info.name.clone(),
                                index: index,
                                overall_position: info.race_position,
                                lap: info.current_lap,
                                lap_distance: info.current_lap_distance,
                                speed: data.get_speed(index),
                                last_lap_opt: data.get_last_lap(index),
                                best_lap_opt: data.get_best_lap(index),
                                relative_time: 0.0, // and below to be calculated next
                                relative_laps: 0,
                                gap_time: 0.0,
                                gap_laps: 0,
                                best_lap_gap: 0.0
                            })
                        }
                    )
                    .collect();

                self.participants.sort_by(|a, b|
                    a.overall_position.cmp(&b.overall_position));

                if self.participants.len() > 0 {
                    check_best_lap(&mut self.fastest_session_lap, &self.participants[0]);
                }

                for i in 1..self.participants.len() {
                    self.participants[i].relative_time = match relative_gap_seconds(
                        &self.participants[i - 1],
                        &self.participants[i],
                        data.track_length()
                    ) {
                        Some(rel) => rel,
                        None => 0.0
                    };
                    self.participants[i].relative_laps = if self.participants[i - 1].lap > self.participants[i].lap {
                        self.participants[i - 1].lap - self.participants[i].lap
                    } else {
                        0
                    };

                    self.participants[i].gap_time = match relative_gap_seconds(
                        &self.participants[0],
                        &self.participants[i],
                        data.track_length()
                    ) {
                        Some(rel) => rel,
                        None => 0.0
                    };
                    self.participants[i].gap_laps = if self.participants[0].lap > self.participants[i].lap {
                        self.participants[0].lap - self.participants[i].lap
                    } else {
                        0
                    };

                    if self.participants[i].best_lap_opt.is_some() {
                        let this_best_lap = self.participants[i].best_lap_opt.unwrap();
                        self.participants[i].best_lap_gap =
                            if self.participants[0].best_lap_opt.is_some() {
                                self.participants[0].best_lap_opt.unwrap() - this_best_lap
                            } else {
                                0.0
                            };
                        check_best_lap(&mut self.fastest_session_lap, &self.participants[i]);
                    }
                }

                iced::Task::none()
            },
            Message::SelectLap(lap_num) => {
                if self.selected_laps_for_telemetry.contains(&lap_num) {
                    if let Some(index) = self.selected_laps_for_telemetry.iter().position(|&value| value == lap_num) {
                        self.selected_laps_for_telemetry.remove(index);
                    }
                } else {
                    self.selected_laps_for_telemetry.push(lap_num);
                }

                let mut plot_widget_builder = iced_plot::PlotWidgetBuilder::new()
                    .with_x_label("Lap Distance")
                    .with_y_label("Speed");
                for lap_num in self.selected_laps_for_telemetry.iter() {
                    plot_widget_builder = plot_widget_builder
                        .add_series(self.lap_data[*lap_num].telemetry.to_series());
                }

                self.plot = match plot_widget_builder.build() {
                    Ok(plot) => Some(plot),
                    Err(_) => None
                };

                iced::Task::none()
            },
            Message::Log => {

                iced::Task::none()
            }
            _ => {
                iced::Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let data = self.data.lock().expect("telemetry mutex poisoned");

        match data.session_state() {
            shared_memory::PCars2SessionState::SessionInvalid => {
                self.build_empty_view(data)
            },
            shared_memory::PCars2SessionState::SessionPractice |
            shared_memory::PCars2SessionState::SessionQualify => {
                self.build_qualify_view(data)
            },
            shared_memory::PCars2SessionState::SessionFormationLap |
            shared_memory::PCars2SessionState::SessionRace => {
                self.build_race_view(data)
            },
            shared_memory::PCars2SessionState::SessionTest |
            shared_memory::PCars2SessionState::SessionTimeAttack => {
                self.build_time_attack_view(data)
            },
        }
    }

    fn build_empty_view(&self, _data:std::sync::MutexGuard<'_, PCars2Data>) -> Element<'_, Message> {
        container(column![]).into()
    }

    fn build_qualify_view(&self, data:std::sync::MutexGuard<'_, PCars2Data>) -> Element<'_, Message> {
        let lap_rows = self.participants
            .iter()
            .enumerate()
            .map(|(position, info)| {
                let (color, best_lap_color, last_lap_color) = colors::get_text_colors(
                    data.get_viewed_participant_index() == info.index,
                    info.best_lap_opt,
                    info.last_lap_opt,
                    self.fastest_session_lap
                );

                row![
                    generate_text_block(position+1, 1, color, 12),
                    generate_text_block(info.name.clone(), 6, color, 12),
                    generate_text_block(generate_gap_string(0, info.best_lap_gap), 2, color, 12),
                    generate_text_block(format_duration_from_f32(info.last_lap_opt, 3), 2, last_lap_color, 12),
                    generate_text_block(format_duration_from_f32(info.best_lap_opt, 3), 2, best_lap_color, 12),
                ].spacing(4).into()
            });

        container(
            column![
                text(format_duration_from_f32(Some(self.event_time_remaining), 0)).size(16),
                column![
                    row![
                        generate_text_block("P",    1, FOREGROUND_COLOR, 16),
                        generate_text_block("Name", 7, FOREGROUND_COLOR, 16),
                        generate_text_block("Gap",  2, FOREGROUND_COLOR, 16),
                        generate_text_block("Last", 2, FOREGROUND_COLOR, 16),
                        generate_text_block("Best", 2, FOREGROUND_COLOR, 16),
                    ].spacing(4)
                ],
                column(lap_rows).spacing(4)
            ]
            .spacing(8),
        )
        .padding(12)
        .style(|_theme: &Theme| {
            container::Style {
                background: Some(Color::from_rgba(0.02, 0.02, 0.02, 0.72).into()),
                text_color: Some(FOREGROUND_COLOR),
                ..Default::default()
            }
        })
        .into()
    }

    fn build_time_attack_view(&self, data:std::sync::MutexGuard<'_, PCars2Data>) -> Element<'_, Message> {
        let lap_rows = self.lap_data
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
                        generate_text_block(info.lap_number, 1, FOREGROUND_COLOR, 12),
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
                .on_press(Message::SelectLap(idx))
                .into()
            });

        let telemetry_plot_row = match &self.plot {
            Some(plot) => plot.view().map(Message::Plot),
            None => text("Telemetry failed!").into()
        };

        container(
            column![
                column![
                    row![
                        generate_text_block("L",    1, FOREGROUND_COLOR, 16),
                        generate_text_block("Time", 2, FOREGROUND_COLOR, 16),
                        generate_text_block("S1",   2, FOREGROUND_COLOR, 16),
                        generate_text_block("S2",   2, FOREGROUND_COLOR, 16),
                        generate_text_block("S3",   2, FOREGROUND_COLOR, 16),
                    ].spacing(4)
                ],
                column![
                    row![
                        generate_text_block("World", 1, FOREGROUND_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_lap_time()), 3), 2, FASTEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_sector1_time()), 3), 2, FASTEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_sector2_time()), 3), 2, FASTEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.world_best_sector3_time()), 3), 2, FASTEST_LAP_COLOR, 12),
                    ]
                ],
                column![
                    row![
                        generate_text_block("Personal", 1, FOREGROUND_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_lap_time()), 3), 2, PERSONAL_BEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_sector1_time()), 3), 2, PERSONAL_BEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_sector2_time()), 3), 2, PERSONAL_BEST_LAP_COLOR, 12),
                        generate_text_block(format_duration_from_f32(Some(data.personal_best_sector3_time()), 3), 2, PERSONAL_BEST_LAP_COLOR, 12),
                    ]
                ],
                column(lap_rows).spacing(4),
                column![
                    text("Telemetry"),
                    telemetry_plot_row,
                ]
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

    fn build_race_view(&self, data:std::sync::MutexGuard<'_, PCars2Data>) -> Element<'_, Message> {
        let lap_rows = self.participants
            .iter()
            .enumerate()
            .map(|(position, info)| {
                let (color, best_lap_color, last_lap_color) = colors::get_text_colors(
                    data.get_viewed_participant_index() == info.index,
                    info.best_lap_opt,
                    info.last_lap_opt,
                    self.fastest_session_lap
                );

                row![
                    generate_text_block(position+1, 1, color, 12),
                    generate_text_block(info.name.clone(), 6, color, 12),
                    generate_text_block(generate_gap_string(info.relative_laps, info.relative_time), 2, color, 12),
                    generate_text_block(generate_gap_string(info.gap_laps, info.gap_time), 2, color, 12),
                    generate_text_block(format_duration_from_f32(info.last_lap_opt, 3), 2, last_lap_color, 12),
                    generate_text_block(format_duration_from_f32(info.best_lap_opt, 3), 2, best_lap_color, 12),
                ].spacing(4).into()
            });

        container(
            column![
                text(format_duration_from_f32(Some(self.event_time_remaining), 0)).size(16),
                column![
                    row![
                        generate_text_block("P",        1, FOREGROUND_COLOR, 16),
                        generate_text_block("Name",     7, FOREGROUND_COLOR, 16),
                        generate_text_block("Interval", 2, FOREGROUND_COLOR, 16),
                        generate_text_block("Gap",      2, FOREGROUND_COLOR, 16),
                        generate_text_block("Last",     2, FOREGROUND_COLOR, 16),
                        generate_text_block("Best",     2, FOREGROUND_COLOR, 16),
                    ].spacing(4)
                ],
                column(lap_rows).spacing(4)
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

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            time::every(std::time::Duration::from_millis(1000)).map(|_| Message::OtherDriverUpdates),
            time::every(std::time::Duration::from_millis(50)).map(|_| Message::SelfUpdates),
            time::every(std::time::Duration::from_millis(2000)).map(|_| Message::Log),
        ])
    }

    fn style(&self, theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        }
    }
}

fn check_best_lap(best_lap: &mut f32, participant: &DisplayedParticipantInfo) {
    if participant.best_lap_opt.is_some() {
        let this_best_lap = participant.best_lap_opt.unwrap();
        let faster = *best_lap < 0.0 ||
            this_best_lap < *best_lap;
        if faster {
            *best_lap = this_best_lap;
        }
    }
}

fn generate_gap_string(
    lap_difference: u32,
    time_difference: f32
) -> String {
    if lap_difference > 0 {
        String::from(format!("{} lap{}", lap_difference, if lap_difference > 1 {"s"} else {""}))
    } else {
        format_duration_from_f32(if time_difference == 0.0 { None } else { Some(time_difference) }, 3)
    }
}

fn generate_text_block<'a>(
    position:impl text::IntoFragment<'a>,
    width:u16,
    color:Color,
    text_size:u32
) -> Text<'a> {
    text(position)
        .width(Length::FillPortion(width))
        .color(color)
        .size(text_size)
}

fn relative_gap_seconds(
    participant_a: &DisplayedParticipantInfo,
    participant_b: &DisplayedParticipantInfo,
    track_length: f32
) -> Option<f32> {
    relative_gap_calculator::calculate(
        participant_a.lap,
        participant_a.lap_distance,
        participant_a.speed,
        participant_b.lap,
        participant_b.lap_distance,
        participant_b.speed,
        track_length
    )
}
