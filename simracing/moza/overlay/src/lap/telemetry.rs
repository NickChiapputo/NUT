use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct LapFile {
    format_version: u16,
    lap: LapTelemetry,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct LapTelemetry {
    pub points: Vec<TelemetryPoint>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TelemetryPoint {
    lap_distance: f32,
    time: f32,

    // inputs
    throttle: f32,
    brake: f32,
    clutch: f32,
    steering: f32,

    // car
    speed: f32,
    gear: i32,
    rpm: f32,
    abs_active: bool,

    // tires
    tire_y: Vec<f32>,
    tire_rps: Vec<f32>,
    tire_slip_speed: Vec<f32>,
    tire_temp: Vec<f32>,
    tire_height_above_ground: Vec<f32>,
    tire_wear: Vec<f32>,
    brake_temp_celsius: Vec<f32>,
    tire_tread_temp: Vec<f32>,
    tire_layer_temp: Vec<f32>,
    tire_carcass_temp: Vec<f32>,
    tire_rim_temp: Vec<f32>,
    tire_internal_air_temp: Vec<f32>,
    tire_temp_left: Vec<f32>,
    tire_temp_center: Vec<f32>,
    tire_temp_right: Vec<f32>,

    // suspension
    suspension_travel: Vec<f32>,
    ride_height: Vec<f32>,
}

impl LapTelemetry {
    pub fn update(&mut self, data: &std::sync::MutexGuard<'_, super::PCars2Data>) {
        let participant = data.get_active_participant();

        self.points.push(TelemetryPoint {
            lap_distance: participant.current_lap_distance,
            time: data.current_lap_time(),

            throttle: data.unfiltered_throttle(),
            brake: data.unfiltered_brake(),
            clutch: data.unfiltered_clutch(),
            steering: data.unfiltered_steering(),

            speed: data.speed(),
            gear: data.gear(),
            rpm: data.rpm(),
            abs_active: data.abs_active(),

            tire_y: data.tire_y(),
            tire_rps: data.tire_rps(),
            tire_slip_speed: data.tire_slip_speed(),
            tire_temp: data.tire_temp(),
            tire_height_above_ground: data.tire_height_above_ground(),
            tire_wear: data.tire_wear(),
            brake_temp_celsius: data.brake_temp_celsius(),
            tire_tread_temp: data.tire_tread_temp(),
            tire_layer_temp: data.tire_layer_temp(),
            tire_carcass_temp: data.tire_carcass_temp(),
            tire_rim_temp: data.tire_rim_temp(),
            tire_internal_air_temp: data.tire_internal_air_temp(),
            tire_temp_left: data.tire_temp_left(),
            tire_temp_center: data.tire_temp_center(),
            tire_temp_right: data.tire_temp_right(),

            suspension_travel: data.suspension_travel(),
            ride_height: data.ride_height(),
        });
    }

    pub fn to_series(&self) -> iced_plot::Series {
        let points = self
            .points
            .iter()
            .map(|p| [p.lap_distance as f64, p.speed as f64])
            .collect();
        iced_plot::Series::line_only(points, iced_plot::LineStyle::solid().with_pixel_width(4.0))
    }

    fn save(path: &str, lap: &LapTelemetry) -> Result<(), Box<dyn std::error::Error>> {
        let file = LapFile {
            format_version: 1,
            lap: lap.clone(),
        };

        let bytes = postcard::to_stdvec(&file)?;
        std::fs::write(path, bytes)?;
        Ok(())
    }

    fn load(path: &str) -> Result<LapTelemetry, Box<dyn std::error::Error>> {
        let bytes = std::fs::read(path)?;
        let file: LapFile = postcard::from_bytes(&bytes)?;

        if file.format_version != 1 {
            return Err(format!("Unsupported lap format version: {}", file.format_version).into());
        }

        Ok(file.lap)
    }
}