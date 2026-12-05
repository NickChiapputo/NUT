mod telemetry;

use serde::{Deserialize, Serialize};

use super::PCars2Data;

#[derive(Serialize, Deserialize)]
struct LapFile {
    format_version: u16,
    lap: Vec<Lap>,
}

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

    pub fn save_json(laps: &[Lap], path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let file = LapFile {
            format_version: 1,
            lap: laps.to_vec(),
        };

        let json = serde_json::to_vec_pretty(&file)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}
