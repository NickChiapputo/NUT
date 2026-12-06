use crate::lap::Lap;

use serde::{Serialize};

#[derive(Serialize)]
struct StintFile<'a> {
    format_version: u16,
    stint: &'a Stint,
}

#[derive(Default, Serialize)]
pub struct Stint {
    name: String,
    car: String,
    car_class: String,
    track_location: String,
    track_variation: String,
    tire_compounds: Vec<String>,
    pub laps: Vec<Lap>
}

impl Stint {
    pub fn set_weather(&mut self, data: &std::sync::MutexGuard<'_, super::PCars2Data>) {
        self.name = data.get_active_participant().name;
        self.car = data.car_name();
        self.car_class = data.car_class_name();
        self.track_location = data.track_location();
        self.track_variation = data.track_variation();
        self.tire_compounds = data.tire_compounds();
        self.laps = Vec::new();
    }

    pub fn update(&mut self, data: &std::sync::MutexGuard<'_, super::PCars2Data>) {
        let active_participant = data.get_active_participant();
        let lap_num = active_participant.current_lap;
        let current_sector = active_participant.current_sector;
        let sector_1_time = data.sector_1_time();
        let sector_2_time = if current_sector > 0 { data.sector_2_time() } else { 0.0 };
        let sector_3_time = if current_sector > 1 { data.sector_3_time() } else { 0.0 };
        let current_lap_time = data.current_lap_time();
        let lap_valid = data.is_lap_valid();

        let num_laps_in_list = self.laps.len();

        let updating_existing_lap = self.laps.len() > 0 &&
            self.laps[num_laps_in_list - 1].time <= current_lap_time;
        if updating_existing_lap && current_lap_time < 0_f32 {
            // Lap is probably an outlap with no timing information
            self.laps[num_laps_in_list - 1].telemetry = Default::default();
        } else if updating_existing_lap {
            let previous_time = self.laps[num_laps_in_list - 1].time;
            if previous_time != current_lap_time && current_lap_time >= 0_f32 {
                self.laps[num_laps_in_list - 1].telemetry.update(&data);
            }

            self.laps[num_laps_in_list - 1].time = current_lap_time;
            self.laps[num_laps_in_list - 1].sector1_time = sector_1_time;
            self.laps[num_laps_in_list - 1].sector2_time = sector_2_time;
            self.laps[num_laps_in_list - 1].sector3_time = sector_3_time;
            self.laps[num_laps_in_list - 1].valid = lap_valid;
        } else {
            if num_laps_in_list > 0 {
                // need to update the last sector 3 time recording since the last tick doesn't get it before
                // we get to the next lap. The previous lap sector 3 time will stay populated until sector 3
                // is started again.
                self.laps[num_laps_in_list - 1].sector3_time = data.sector_3_time();
                self.laps[num_laps_in_list - 1].time = data.last_lap_time();

                // Update flags for all previous laps.
                for lap in &mut self.laps {
                    lap.update_flags(&data);
                }
            }

            let mut lap = Lap {
                lap_number: lap_num,
                time: current_lap_time,
                sector1_time: sector_1_time,
                sector2_time: sector_2_time,
                sector3_time: sector_3_time,
                valid: lap_valid,
                ambient_temperature: data.ambient_temperature(),
                track_temperature: data.track_temperature(),
                rain_density: data.rain_density(),
                wind_speed: data.wind_speed(),
                wind_direction_x: data.wind_direction_x(),
                wind_direction_y: data.wind_direction_y(),
                cloud_brightness: data.cloud_brightness(),
                ..Default::default()
            };
            lap.telemetry.update(&data);
            self.laps.push(lap);
        }
    }

    pub fn finalize(&mut self) {
        // Remove the last lap because I *think* AMS2 will make it seem like a new lap
        // is starting when the driver goes to the garage. Probably needs more testing...
        if self.laps.len() > 0 {
            self.laps.remove(self.laps.len() - 1);
        }
    }

    pub fn save_json(stint: &Stint, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let file = StintFile {
            format_version: 1,
            stint,
        };

        let json = serde_json::to_vec_pretty(&file)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}
