use libc::{MAP_SHARED, O_RDONLY, PROT_READ, c_char, c_void, mmap, munmap, shm_open, size_t};
use std::ffi::{CString};

mod ac_static;
mod ac_graphics;
mod ac_physics;
mod pcars2;
mod c_interface;

pub use pcars2::SessionState as PCars2SessionState;
pub use pcars2::ParticipantInfo;
pub use pcars2::PitStatus;
pub use pcars2::RaceState;
pub use pcars2::PitSchedule;

#[derive(Clone, Copy)]
enum SharedMemoryFile {
    AcStatic,
    AcPhysics,
    AcGraphics,
    Pcars2,
}

impl SharedMemoryFile {
    fn get_file_size(file:Self) -> size_t {
        match file {
            Self::AcStatic => 2048,
            Self::AcPhysics => 2048,
            Self::AcGraphics => 2048,
            Self::Pcars2 => 102288,
        }
    }
}

impl From<SharedMemoryFile> for String {
    fn from(value: SharedMemoryFile) -> Self {
        match value {
            SharedMemoryFile::AcStatic => "acpmf_static",
            SharedMemoryFile::AcGraphics => "acpmf_graphics",
            SharedMemoryFile::AcPhysics => "acpmf_physics",
            SharedMemoryFile::Pcars2 => "$pcars2$",
        }.to_string()
    }
}

impl From<SharedMemoryFile> for *const c_char {
    fn from(value: SharedMemoryFile) -> Self {
        let c_string = std::ffi::CString::new(String::from(value)).unwrap();
        c_string.as_ptr()
    }
}

pub struct SharedMemory<T> {
    data: *mut T,
    shared_memory_file_descriptor: i32,
    shared_memory_file_type: SharedMemoryFile,
}

pub struct PCars2Data {
    data: SharedMemory<pcars2::ProjectCars2>
}

fn c_string_to_string(c_str: &[u8]) -> String {
    std::ffi::CStr::from_bytes_until_nul(c_str)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned()
}

impl PCars2Data {
    pub fn new() -> Result<Self, ()> {
        Ok(PCars2Data {
            data: match open_shared_memory::<pcars2::ProjectCars2>(SharedMemoryFile::Pcars2) {
                Ok(data) => data,
                Err(_) => return Err(())
            }
        })
    }

    // Version number
    pub fn version(&self) -> u32 {
        self.data.access().version
    }

    pub fn build_version(&self) -> u32 {
        self.data.access().build_version_number
    }

    // Game states
    pub fn game_state(&self) -> pcars2::GameState {
        self.data.access().game_state.into()
    }

    pub fn race_state(&self) -> pcars2::RaceState {
        self.data.access().race_state.into()
    }

    pub fn is_in_game(&self) -> bool {
        match self.game_state() {
            pcars2::GameState::InGameIMenuTimeTicking |
            pcars2::GameState::InGamePaused |
            pcars2::GameState::InGamePlaying |
            pcars2::GameState::InGameReplay |
            pcars2::GameState::InGameRestarting => true,
            _ => false
        }
    }

    pub fn session_state(&self) -> pcars2::SessionState {
        self.data.access().session_state.into()
    }

    pub fn session_is_valid(&self) -> bool {
        self.session_state() != pcars2::SessionState::SessionInvalid
    }

    pub fn session_is_test(&self) -> bool {
        self.session_state() == pcars2::SessionState::SessionTest
    }

    pub fn session_is_practice(&self) -> bool {
        self.session_state() != pcars2::SessionState::SessionPractice
    }

    pub fn session_is_qualifying(&self) -> bool {
        self.session_state() != pcars2::SessionState::SessionQualify
    }

    pub fn session_is_race(&self) -> bool {
        self.session_state() != pcars2::SessionState::SessionRace
    }

    pub fn session_is_time_attack(&self) -> bool {
        self.session_state() != pcars2::SessionState::SessionTimeAttack
    }

    pub fn session_is_formation_lap(&self) -> bool {
        self.session_state() != pcars2::SessionState::SessionFormationLap
    }

    // Participant info
    pub fn num_participants(&self) -> usize {
        self.data.access().num_participants.max(0) as usize
    }

    pub fn get_participants(&self) -> Vec<pcars2::ParticipantInfo> {
        if self.num_participants() == 0 {
            Vec::new()
        } else {
            self.data.access().participant_info[..self.num_participants()]
                .iter()
                .map(|val| val.into())
                .collect::<Vec<pcars2::ParticipantInfo>>()
        }
    }

    pub fn get_active_participant(&self) -> ParticipantInfo {
        let mut active_participant = pcars2::ParticipantInfoSharedMemory::default();
        for participant in &self.data.access().participant_info {
            if participant.is_active != 0 {
                active_participant = participant.clone();
                break;
            }
        }

        (&active_participant).into()
    }

    pub fn get_active_participant_index(&self) -> usize {
        for i in 0..self.data.access().participant_info.len() {
            if self.data.access().participant_info[i].is_active != 0 {
                return i;
            }
        }

        0
    }

    pub fn get_viewed_participant_index(&self) -> usize {
        self.data.access().viewed_participant_index as usize
    }

    pub fn get_viewed_participant(&self) -> ParticipantInfo {
        (&(self.data.access().participant_info[self.get_viewed_participant_index()].clone())).into()
    }

    pub fn current_sector(&self) -> u32 {
        self.get_participants()[self.get_viewed_participant_index()].current_sector
    }

    // Unfiltered input
    pub fn unfiltered_throttle(&self) -> f32 {
        self.data.access().unfiltered_throttle
    }

    pub fn unfiltered_brake(&self) -> f32 {
        self.data.access().unfiltered_brake
    }

    pub fn unfiltered_steering(&self) -> f32 {
        self.data.access().unfiltered_steering
    }

    pub fn unfiltered_clutch(&self) -> f32 {
        self.data.access().unfiltered_clutch
    }

    // Vehicle information
    pub fn car_name(&self) -> String {
        c_string_to_string(&self.data.access().car_name)
    }

    pub fn car_class_name(&self) -> String {
        c_string_to_string(&self.data.access().car_class_name)
    }

    // Event information
    pub fn laps_in_event(&self) -> u32 {
        self.data.access().laps_in_event
    }

    pub fn track_location(&self) -> String {
        c_string_to_string(&self.data.access().track_location)
    }

    pub fn track_variation(&self) -> String {
        c_string_to_string(&self.data.access().track_variation)
    }

    pub fn track_length(&self) -> f32 {
        self.data.access().track_length
    }

    // Timings
    pub fn num_sectors(&self) -> i32 {
        self.data.access().num_sectors
    }

    pub fn is_lap_valid(&self) -> bool {
        !(self.data.access().lap_invalidated == 1)
    }

    pub fn best_lap_time(&self) -> f32 {
        self.data.access().best_lap_time
    }

    pub fn last_lap_time(&self) -> f32 {
        self.data.access().last_lap_time
    }

    pub fn current_lap_time(&self) -> f32 {
        self.data.access().current_time
    }

    pub fn split_time_ahead(&self) -> f32 {
        self.data.access().split_time_ahead
    }

    pub fn split_time_behind(&self) -> f32 {
        self.data.access().split_time_behind
    }

    pub fn split_time(&self) -> f32 {
        self.data.access().split_time
    }

    pub fn event_time_remaining(&self) -> f32 {
        self.data.access().event_time_remaining
    }

    pub fn world_best_lap_time(&self) -> f32 {
        self.data.access().world_fastest_lap_time
    }

    pub fn personal_best_lap_time(&self) -> f32 {
        self.data.access().personal_fastest_lap_time
    }

    pub fn sector_1_time(&self) -> f32 {
        self.data.access().current_sector1_time
    }

    pub fn sector_2_time(&self) -> f32 {
        self.data.access().current_sector2_time
    }

    pub fn sector_3_time(&self) -> f32 {
        self.data.access().current_sector3_time
    }

    pub fn session_best_sector1_time(&self) -> f32 {
        self.data.access().fastest_sector1_time
    }

    pub fn session_best_sector2_time(&self) -> f32 {
        self.data.access().fastest_sector2_time
    }

    pub fn session_best_sector3_time(&self) -> f32 {
        self.data.access().fastest_sector3_time
    }

    pub fn personal_best_sector1_time(&self) -> f32 {
        self.data.access().personal_fastest_sector1_time
    }

    pub fn personal_best_sector2_time(&self) -> f32 {
        self.data.access().personal_fastest_sector2_time
    }

    pub fn personal_best_sector3_time(&self) -> f32 {
        self.data.access().personal_fastest_sector3_time
    }

    pub fn world_best_sector1_time(&self) -> f32 {
        self.data.access().world_fastest_sector1_time
    }

    pub fn world_best_sector2_time(&self) -> f32 {
        self.data.access().world_fastest_sector2_time
    }

    pub fn world_best_sector3_time(&self) -> f32 {
        self.data.access().world_fastest_sector3_time
    }

    // Flags
    pub fn highest_flag_colour(&self) -> u32 {
        self.data.access().highest_flag_colour
    }

    pub fn highest_flag_reason(&self) -> u32 {
        self.data.access().highest_flag_reason
    }

    // Pit info
    pub fn pit_mode(&self) -> PitStatus {
        self.data.access().pit_mode.into()
    }

    pub fn pit_schedule(&self) -> PitSchedule {
        self.data.access().pit_schedule.into()
    }

    // Car state
    pub fn is_pit_limited(&self) -> bool {
        self.data.access().car_flags & (1 << 3) != 0
    }

    pub fn abs_active(&self) -> bool {
        self.data.access().car_flags & (1 << 4) != 0
    }

    pub fn tcs_active(&self) -> bool {
        self.data.access().car_flags & (1 << 6) != 0
    }

    pub fn oil_temp_celsius(&self) -> f32 {
        self.data.access().oil_temp_celsius
    }

    pub fn oil_pressure_k_pa(&self) -> f32 {
        self.data.access().oil_pressure_k_pa
    }

    pub fn water_temp_celsius(&self) -> f32 {
        self.data.access().water_temp_celsius
    }

    pub fn water_pressure_k_pa(&self) -> f32 {
        self.data.access().water_pressure_k_pa
    }

    pub fn fuel_pressure_k_pa(&self) -> f32 {
        self.data.access().fuel_pressure_k_pa
    }

    pub fn fuel_level(&self) -> f32 {
        self.data.access().fuel_level
    }

    pub fn fuel_capacity(&self) -> f32 {
        self.data.access().fuel_capacity
    }

    pub fn speed(&self) -> f32 {
        self.data.access().speed
    }

    pub fn rpm(&self) -> f32 {
        self.data.access().rpm
    }

    pub fn max_rpm(&self) -> f32 {
        self.data.access().max_rpm
    }

    pub fn brake(&self) -> f32 {
        self.data.access().brake
    }

    pub fn throttle(&self) -> f32 {
        self.data.access().throttle
    }

    pub fn clutch(&self) -> f32 {
        self.data.access().clutch
    }

    pub fn steering(&self) -> f32 {
        self.data.access().steering
    }

    pub fn gear(&self) -> i32 {
        self.data.access().gear
    }

    pub fn num_gears(&self) -> i32 {
        self.data.access().num_gears
    }

    pub fn odometer_km(&self) -> f32 {
        self.data.access().odometer_km
    }

    pub fn last_opponent_collision_index(&self) -> i32 {
        self.data.access().last_opponent_collision_index
    }

    pub fn last_opponent_collision_magnitude(&self) -> f32 {
        self.data.access().last_opponent_collision_magnitude
    }

    pub fn boost_active(&self) -> bool {
        self.data.access().boost_active != 0
    }

    pub fn boost_amount(&self) -> f32 {
        self.data.access().boost_amount
    }

    // Motion and device related

    // Wheels/tires
    pub fn tire_flags(&self) -> Vec<u32> {
        self.data.access().tyre_flags.iter().map(|flag| *flag).collect()
    }

    pub fn terrain(&self) -> Vec<u32> {
        self.data.access().terrain.iter().map(|flag| *flag).collect()
    }

    pub fn tire_y(&self) -> Vec<f32> {
        self.data.access().tyre_y.iter().map(|flag| *flag).collect()
    }

    pub fn tire_rps(&self) -> Vec<f32> {
        self.data.access().tyre_rps.iter().map(|flag| *flag).collect()
    }

    pub fn tire_slip_speed(&self) -> Vec<f32> {
        self.data.access().tyre_slip_speed.iter().map(|flag| *flag).collect()
    }

    pub fn tire_temp(&self) -> Vec<f32> {
        self.data.access().tyre_temp.iter().map(|flag| *flag).collect()
    }

    pub fn tire_height_above_ground(&self) -> Vec<f32> {
        self.data.access().tyre_height_above_ground.iter().map(|flag| *flag).collect()
    }

    pub fn tire_wear(&self) -> Vec<f32> {
        self.data.access().tyre_wear.iter().map(|flag| *flag).collect()
    }

    pub fn brake_temp_celsius(&self) -> Vec<f32> {
        self.data.access().brake_temp_celsius.iter().map(|flag| *flag).collect()
    }

    pub fn tire_tread_temp(&self) -> Vec<f32> {
        self.data.access().tyre_tread_temp.iter().map(|flag| *flag).collect()
    }

    pub fn tire_layer_temp(&self) -> Vec<f32> {
        self.data.access().tyre_layer_temp.iter().map(|flag| *flag).collect()
    }

    pub fn tire_carcass_temp(&self) -> Vec<f32> {
        self.data.access().tyre_carcass_temp.iter().map(|flag| *flag).collect()
    }

    pub fn tire_rim_temp(&self) -> Vec<f32> {
        self.data.access().tyre_rim_temp.iter().map(|flag| *flag).collect()
    }

    pub fn tire_internal_air_temp(&self) -> Vec<f32> {
        self.data.access().tyre_internal_air_temp.iter().map(|flag| *flag).collect()
    }

    // Car damage

    // Weather
    pub fn ambient_temperature(&self) -> f32 {
        self.data.access().ambient_temperature
    }

    pub fn track_temperature(&self) -> f32 {
        self.data.access().track_temperature
    }

    pub fn rain_density(&self) -> f32 {
        self.data.access().rain_density
    }

    pub fn wind_speed(&self) -> f32 {
        self.data.access().wind_speed
    }

    pub fn wind_direction_x(&self) -> f32 {
        self.data.access().wind_direction_x
    }

    pub fn wind_direction_y(&self) -> f32 {
        self.data.access().wind_direction_y
    }

    pub fn cloud_brightness(&self) -> f32 {
        self.data.access().cloud_brightness
    }

    // PCars2 additions start, version 8

    // Sequence number to help slightly with data integrity needs
    pub fn sequence_number(&self) -> u32 {
        self.data.access().sequence_number
    }

    // Additional car data
    pub fn wheel_local_position_y(&self) -> Vec<f32> {
        self.data.access().wheel_local_position_y.iter().map(|x| *x).collect()
    }

    pub fn suspension_travel(&self) -> Vec<f32> {
        self.data.access().suspension_travel.iter().map(|x| *x).collect()
    }

    pub fn suspension_velocity(&self) -> Vec<f32> {
        self.data.access().suspension_velocity.iter().map(|x| *x).collect()
    }

    pub fn air_pressure(&self) -> Vec<f32> {
        self.data.access().air_pressure.iter().map(|x| *x).collect()
    }

    pub fn engine_speed(&self) -> f32 {
        self.data.access().engine_speed
    }

    pub fn engine_torque(&self) -> f32 {
        self.data.access().engine_torque
    }

    pub fn wings(&self) -> Vec<f32> {
        self.data.access().wings.iter().map(|x| *x).collect()
    }

    pub fn hand_brake(&self) -> f32 {
        self.data.access().hand_brake
    }

    // Additional race data
    pub fn sector1_times(&self, index: usize) -> f32 {
        self.data.access().current_sector1_times[index]
    }

    pub fn sector2_times(&self, index: usize) -> f32 {
        self.data.access().current_sector2_times[index]
    }

    pub fn sector3_times(&self, index: usize) -> f32 {
        self.data.access().current_sector3_times[index]
    }

    pub fn get_last_lap(&self, index: usize) -> Option<f32> {
        let time = self.data.access().last_lap_times[index];
        if time < 0.0_f32 {
            None
        } else {
            Some(time)
        }
    }

    pub fn get_best_lap(&self, index: usize) -> Option<f32> {
        let time = self.data.access().fastest_lap_times[index];
        if time < 0.0_f32 {
            None
        } else {
            Some(time)
        }
    }

    pub fn get_speed(&self, index: usize) -> f32 {
        self.data.access().speeds[index]
    }

    pub fn race_states(&self, index: usize) -> RaceState {
        self.data.access().race_states[index].into()
    }

    pub fn pit_modes(&self, index: usize) -> PitStatus {
        self.data.access().pit_modes[index].into()
    }

    pub fn pit_schedules(&self, index: usize) -> PitSchedule {
        self.data.access().pit_schedules[index].into()
    }

    // ???
    pub fn tire_compounds(&self) -> Vec<String> {
        self.data.access()
            .tyre_compound
            .chunks_exact(pcars2::TYRE_COMPOUND_NAME_LENGTH_MAX)
            .map(|compound|
                c_string_to_string(compound)
            )
            .collect()
    }

    // Tires
    pub fn tire_temp_left(&self) -> Vec<f32> {
        self.data.access().tyre_temp_left.iter().map(|x|*x).collect()
    }

    pub fn tire_temp_center(&self) -> Vec<f32> {
        self.data.access().tyre_temp_center.iter().map(|x|*x).collect()
    }

    pub fn tire_temp_right(&self) -> Vec<f32> {
        self.data.access().tyre_temp_right.iter().map(|x|*x).collect()
    }

    // Suspension
    pub fn ride_height(&self) -> Vec<f32> {
        self.data.access().ride_height.iter().map(|x|*x).collect()
    }

    // Session info
    pub fn session_duration(&self) -> f32 {
        self.data.access().session_duration
    }

    pub fn session_additional_laps(&self) -> i32 {
        self.data.access().session_additional_laps
    }
}

pub struct ACData {
    static_data: SharedMemory<ac_static::SPageFileStatic>,
    physics_data: SharedMemory<ac_physics::SPageFilePhysics>,
    graphics_data: SharedMemory<ac_graphics::SPageFileGraphic>,
}

impl<T> SharedMemory<T> {
    pub fn is_valid(&self) -> bool {
        self.shared_memory_file_descriptor != -1
    }

    pub fn access(&self) -> &T {
        unsafe {
            self.data.as_ref().unwrap()
        }
    }
}

impl<T> Drop for SharedMemory<T> {
    fn drop(&mut self) {
        unsafe {
            munmap(self.data as *mut c_void, SharedMemoryFile::get_file_size(self.shared_memory_file_type));
        }
    }
}

impl<T> From<SharedMemoryFile> for SharedMemory<T> {
    fn from(value: SharedMemoryFile) -> Self {
        let (shared_memory_file_descriptor, data) = unsafe {
            let fd = shm_open(
                value.into(),
                O_RDONLY,
                0o666
            );

            let address = match fd {
                -1 => std::ptr::null_mut(),
                _ => mmap(
                        std::ptr::null_mut(),
                        SharedMemoryFile::get_file_size(value),
                        PROT_READ,
                        MAP_SHARED,
                        fd,
                        0
                )
            };

            (fd, address as *mut T)
        };

        SharedMemory {data, shared_memory_file_descriptor, shared_memory_file_type: value}
    }
}

fn open_shared_memory<T>(memory_type: SharedMemoryFile) -> Result<SharedMemory<T>, u8> {
    let (shared_memory_file_descriptor, data) = unsafe {
        let fd = shm_open(
            CString::new(String::from(memory_type)).unwrap().as_ptr(),
            O_RDONLY,
            0o666
        );

        if fd == -1 {
            return Err(1);
        }

        let address = mmap(
            std::ptr::null_mut(),
            SharedMemoryFile::get_file_size(memory_type),
            PROT_READ,
            MAP_SHARED,
            fd,
            0
        );

        (fd, address as *mut T)
    };

    Ok(SharedMemory {data, shared_memory_file_descriptor, shared_memory_file_type: memory_type})
}

impl ACData {
    /// Attempt to connect with shared data from an AC-compatible shared memory game.
    ///
    /// # Returns
    /// [Result]:
    /// - [Ok]: If all three shared memory files exist and can be opened, return a newly constructed [ACData] instance.
    /// - [Err]: Tuple of flags corresponding to the shared memory files.
    ///   Flag is set to true if shared memory failed to load.
    pub fn new() -> Result<Self, (bool, bool, bool)> {
        Ok(ACData {
            static_data: match open_shared_memory::<ac_static::SPageFileStatic>(SharedMemoryFile::AcStatic) {
                Ok(data) => data,
                Err(_) => return Err((true, true, true))
            },
            physics_data: match open_shared_memory::<ac_physics::SPageFilePhysics>(SharedMemoryFile::AcPhysics) {
                Ok(data) => data,
                Err(_) => return Err((false, true, true))
            },
            graphics_data: match open_shared_memory::<ac_graphics::SPageFileGraphic>(SharedMemoryFile::AcGraphics) {
                Ok(data) => data,
                Err(_) => return Err((false, false, true))
            }
        })
    }

    pub fn get_rpms(&self) -> i32 {
        self.physics_data.access().rpm
    }

    pub fn get_max_rpm(&self) -> i32 {
        self.physics_data.access().current_max_rpm
    }

    pub fn is_pit_limited(&self) -> bool {
        self.physics_data.access().pit_limiter_on == 1
    }

    pub fn is_valid(&self) -> bool {
        self.static_data.is_valid() && self.physics_data.is_valid()
            && self.graphics_data.is_valid()
    }

    pub fn get_status(&self) -> ac_graphics::Status {
        self.graphics_data.access().status.into()
    }

    pub fn get_session_type(&self) -> ac_graphics::SessionType {
        self.graphics_data.access().session.into()
    }

    pub fn get_flag(&self) -> ac_graphics::Flag {
        self.graphics_data.access().flag.into()
    }

    pub fn abs(&self) -> i32 {
        self.graphics_data.access().abs
    }

    pub fn is_yellow(&self) -> Vec<bool> {
        return vec![
            self.graphics_data.access().global_yellow == 1,
            self.graphics_data.access().global_yellow1 == 1,
            self.graphics_data.access().global_yellow2 == 1,
            self.graphics_data.access().global_yellow3 == 1
        ]
    }
}


#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
    }
}
