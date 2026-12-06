mod telemetry;

use serde::{Deserialize, Serialize};

use super::PCars2Data;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Lap {
    pub lap_number: u32,
    pub time: f32,
    pub sector1_time: f32,
    pub sector2_time: f32,
    pub sector3_time: f32,
    pub valid: bool,
    pub world_best_lap: bool,
    pub world_best_sector1: bool,
    pub world_best_sector2: bool,
    pub world_best_sector3: bool,
    pub personal_best_lap: bool,
    pub personal_best_sector1: bool,
    pub personal_best_sector2: bool,
    pub personal_best_sector3: bool,
    pub session_best_lap: bool,
    pub session_best_sector1: bool,
    pub session_best_sector2: bool,
    pub session_best_sector3: bool,
    pub telemetry: telemetry::LapTelemetry,

    // Weather at the start of the lap
    pub ambient_temperature: f32,
    pub track_temperature: f32,
    pub rain_density: f32,
    pub wind_speed: f32,
    pub wind_direction_x: f32,
    pub wind_direction_y: f32,
    pub cloud_brightness: f32,
}

impl Lap {
    pub fn update_flags(&mut self, data: &std::sync::MutexGuard<'_, PCars2Data>) {
        // Set session best flags
        self.session_best_lap = self.valid && self.time == data.best_lap_time();
        self.session_best_sector1 = self.valid && self.sector1_time == data.session_best_sector1_time();
        self.session_best_sector2 = self.valid && self.sector2_time == data.session_best_sector2_time();
        self.session_best_sector3 = self.valid && self.sector3_time == data.session_best_sector3_time();

        // Set world best flags
        self.world_best_lap = self.valid && self.time == data.world_best_lap_time();
        self.world_best_sector1 = self.valid && self.sector1_time == data.world_best_sector1_time();
        self.world_best_sector2 = self.valid && self.sector2_time == data.world_best_sector2_time();
        self.world_best_sector3 = self.valid && self.sector3_time == data.world_best_sector3_time();

        // Set personal best flags
        self.personal_best_lap = self.valid && self.time == data.personal_best_lap_time();
        self.personal_best_sector1 = self.valid && self.sector1_time == data.personal_best_sector1_time();
        self.personal_best_sector2 = self.valid && self.sector2_time == data.personal_best_sector2_time();
        self.personal_best_sector3 = self.valid && self.sector3_time == data.personal_best_sector3_time();
    }
}
