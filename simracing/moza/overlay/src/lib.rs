mod relative_gap_calculator;
mod colors;
mod lap;
mod time_formatter;
mod tower;
mod stint;

use std::sync::{Arc, Mutex};

use iced::widget::column;
use iced::{application, time, window, Color, Element, Subscription, Theme, Point, Size};

use shared_memory::{self, PCars2Data, PCars2SessionState, PitStatus, PitSchedule, RaceState};

const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 1000.0;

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
        size: iced::Size::new(WIDTH, HEIGHT),
        decorations: false,
        transparent: true,
        resizable: false,
        level: window::Level::AlwaysOnTop,
        position: window::Position::SpecificWith(position_at_percent),
        ..Default::default()
    })
    .run()
}

pub type OverlayResult = iced::Result;

pub struct Overlay {
    data: Arc<Mutex<PCars2Data>>,
    wheel: Arc<Mutex<moza::MozaWheel>>,
    mode: TowerMode,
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

enum TowerMode {
    Race(tower::race::RaceTower),
    TimeTrial(tower::time_trial::TimeTrialTower),
    None,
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
    pit_status: PitStatus,
    pit_schedule: PitSchedule,
    race_state: RaceState,
    relative_time: f32,
    relative_laps: u32,
    gap_time: f32,
    gap_laps: u32,
    best_lap_gap: f32,
    is_active: bool,
}

#[derive(Clone, Default, Debug)]
enum Message {
    #[default]
    SelfUpdates,
    OtherDriverUpdates,
    Log,
    SelectLap(usize),
    Plot(iced_plot::PlotUiMessage),

    Race(tower::race::RaceMessage),
    TimeTrial(tower::time_trial::TimeTrialMessage)
}

impl Overlay {
    pub fn new(
        data: Arc<Mutex<PCars2Data>>,
        wheel: Arc<Mutex<moza::MozaWheel>>
    ) -> Self {
        Self {
            data,
            wheel,
            mode: TowerMode::None,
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

                    self.mode = match data.session_state() {
                        shared_memory::PCars2SessionState::SessionInvalid => {
                            TowerMode::None
                        },
                        shared_memory::PCars2SessionState::SessionPractice |
                        shared_memory::PCars2SessionState::SessionQualify |
                        shared_memory::PCars2SessionState::SessionFormationLap |
                        shared_memory::PCars2SessionState::SessionRace => {
                            TowerMode::Race(tower::race::RaceTower::new(WIDTH, HEIGHT,
                                data.laps_in_event(), data.session_duration()))
                        },
                        shared_memory::PCars2SessionState::SessionTest |
                        shared_memory::PCars2SessionState::SessionTimeAttack => {
                            TowerMode::TimeTrial(tower::time_trial::TimeTrialTower::new(Arc::clone(&self.data)))
                        },
                    };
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
                                pit_status: data.pit_modes(index),
                                pit_schedule: data.pit_schedules(index),
                                race_state: data.race_states(index),
                                is_active: info.is_active,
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
                        &self.participants,
                        i - 1,
                        i,
                        data.track_length()
                    ) {
                        Some(val) => val,
                        None => 0.0
                    };
                    self.participants[i].relative_laps = if self.participants[i - 1].lap > self.participants[i].lap {
                        self.participants[i - 1].lap - self.participants[i].lap
                    } else {
                        0
                    };

                    self.participants[i].gap_time = match relative_gap_seconds(
                        &self.participants,
                        0,
                        i,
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
            },
            Message::TimeTrial(message) => {
                if let TowerMode::TimeTrial(tower) = &mut self.mode {
                    let _ = tower.update(message);
                }

                iced::Task::none()
            },
            Message::Race(message) => {
                if let TowerMode::Race(tower) = &mut self.mode {
                    match message {
                        tower::race::RaceMessage::UpdateRoster(now) => {
                            tower.update_roster(&self.participants, now);
                        },
                        _ => tower.update(message)
                    }
                }

                iced::Task::none()
            },
            _ => {
                iced::Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let tower = match &self.mode {
            TowerMode::Race(tower) => tower.view(
                    &self.participants,
                    self.fastest_session_lap,
                    self.event_time_remaining,
                ).map(Message::Race),
            TowerMode::TimeTrial(tower) => tower.view().map(Message::TimeTrial),
            TowerMode::None => column![].into()
        };

        column![tower].into()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            time::every(std::time::Duration::from_millis(1000)).map(|_| Message::OtherDriverUpdates),
            time::every(std::time::Duration::from_millis(50)).map(|_| Message::SelfUpdates),
            time::every(std::time::Duration::from_millis(2000)).map(|_| Message::Log),

            match &self.mode {
                TowerMode::Race(tower) => tower.subscription().map(Message::Race),
                TowerMode::TimeTrial(tower) => tower.subscription().map(Message::TimeTrial),
                _ => Subscription::none()
            }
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

fn relative_gap_seconds(
    participants: &[DisplayedParticipantInfo],
    index_a: usize,
    index_b: usize,
    track_length: f32
) -> Option<f32> {
    relative_gap_calculator::calculate(
        participants[index_a].lap,
        participants[index_a].lap_distance,
        participants[index_a].speed,
        participants[index_b].lap,
        participants[index_b].lap_distance,
        participants[index_b].speed,
        track_length
    )
}

fn position_at_percent(window_size: Size, monitor_size: Size) -> Point {
    Point::new(
        // monitor_size.width * 0.25, // 25% from the monitor's left edge
        monitor_size.width * 0.99 - window_size.width, // right corner is 95% from the monitor's left edge
        monitor_size.height * 0.01, // 1% from its top edge
    )
}

