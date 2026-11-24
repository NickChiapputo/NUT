use std::sync::{Arc, Mutex};
use std::time::{Duration};

use iced::{
    time,
    widget::{column, container, row, button, text},
    Color, Element, Length, Subscription, Theme,
};

use super::super::colors;
use super::super::time_formatter::format_duration_from_f32;

pub struct TimeTrialTower {
    data: Arc<Mutex<super::super::PCars2Data>>,
    lap_data: Vec<super::super::lap::Lap>,
    last_state: super::super::PCars2SessionState,
    fastest_session_lap: f32,
}

struct TimeTrialRow {
    lap_data: super::super::lap::Lap,
}

#[derive(Clone, Debug)]
pub enum TimeTrialMessage {
    Tick,
    SelectLap(usize)
}

impl TimeTrialTower {
    pub fn new(
        data: Arc<Mutex<super::super::PCars2Data>>,
    ) -> Self {
        TimeTrialTower {
            data,
            lap_data: Vec::new(),
            last_state: super::super::PCars2SessionState::SessionInvalid,
            fastest_session_lap: -1.0,
        }
    }

    pub fn update(&mut self, message: TimeTrialMessage) -> iced::Task<TimeTrialMessage> {
        match message {
            TimeTrialMessage::Tick => {
                let data = self.data.lock().expect("telemetry mutex poisoned");

                if self.last_state != data.session_state() {
                    self.fastest_session_lap = -1.0;
                    self.last_state = data.session_state();
                    self.lap_data.clear();
                }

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

                        let mut lap = super::super::lap::Lap {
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
            },
            TimeTrialMessage::SelectLap(_lap_num) => {
                // if self.selected_laps_for_telemetry.contains(&lap_num) {
                //     if let Some(index) = self.selected_laps_for_telemetry.iter().position(|&value| value == lap_num) {
                //         self.selected_laps_for_telemetry.remove(index);
                //     }
                // } else {
                //     self.selected_laps_for_telemetry.push(lap_num);
                // }

                // let mut plot_widget_builder = iced_plot::PlotWidgetBuilder::new()
                //     .with_x_label("Lap Distance")
                //     .with_y_label("Speed");
                // for lap_num in self.selected_laps_for_telemetry.iter() {
                //     plot_widget_builder = plot_widget_builder
                //         .add_series(self.lap_data[*lap_num].telemetry.to_series());
                // }

                // self.plot = match plot_widget_builder.build() {
                //     Ok(plot) => Some(plot),
                //     Err(_) => None
                // };

                iced::Task::none()
            },
        }
    }

    pub fn view(&self) -> Element<'_, TimeTrialMessage> {
        let data = self.data.lock().expect("telemetry mutex poisoned");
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
        println!("Adding time trial tower subscriptions");
        Subscription::batch([
            time::every(Duration::from_millis(50)).map(|_| TimeTrialMessage::Tick),
        ])
    }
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
