use iced::Color;

pub const USER_COLOR: Color = Color {
    r: 0.505,
    g: 0.631,
    b: 0.757,
    a: 1.0,
};

pub const BACKGROUND: Color = Color {
    r: 0.08,
    g: 0.09,
    b: 0.12,
    a: 1.0,
};

pub const INVALID_LAP_COLOR: Color = Color { // #bf616a
    r: 0.749,
    g: 0.380,
    b: 0.416,
    a: 1.0,
};

pub const FASTEST_LAP_COLOR: Color = Color {  // #7851A9
    r: 0.471,
    g: 0.318,
    b: 0.663,
    a: 1.0,
};

pub const PERSONAL_BEST_LAP_COLOR: Color = Color { // #a3be8c
    r: 0.639,
    g: 0.745,
    b: 0.549,
    a: 1.0,
};

pub const SESSION_BEST_LAP_COLOR: Color = Color { // #8fbcbb
    r: 0.561,
    g: 0.737,
    b: 0.733,
    a: 1.0,
};

pub const RETIRED_COLOR: Color = Color { // #8fbcbb
    r: 0.502,
    g: 0.502,
    b: 0.502,
    a: 1.0,
};

pub const FOREGROUND_COLOR: Color = Color::WHITE;

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    iced::Color { a: alpha, ..color }
}

pub fn get_time_attack_time_color(valid: bool, world_best: bool, personal_best: bool, session_best: bool) -> Color {
    if !valid {
        INVALID_LAP_COLOR
    } else if world_best {
        FASTEST_LAP_COLOR
    } else if personal_best {
        PERSONAL_BEST_LAP_COLOR
    } else if session_best {
        SESSION_BEST_LAP_COLOR
    } else {
        FOREGROUND_COLOR
    }
}

/// Calculate foreground text colors from best and last laps compared to fastest in the session.
///
/// # Arguments
/// - `viewed_participant_index`    Currently viewed participant
/// - `best_lap_opt`                Best lap time [Option].
/// - `last_lap_opt`                Last lap time [Option].
/// - `fastest_session_lap`         Fastest overall lap in the session (in seconds).
///
/// # Returns
/// Tuple containing the main, best lap, and last lap text colors.
pub fn get_text_colors(
    is_viewed_participant: bool,
    best_lap_opt: Option<f32>,
    last_lap_opt: Option<f32>,
    fastest_session_lap: f32
) -> (Color, Color, Color) {
    let best_lap_exists = best_lap_opt.is_some();
    let last_lap_exists = last_lap_opt.is_some();
    let best_lap_is_fastest_lap = if best_lap_exists {fastest_session_lap == best_lap_opt.unwrap()} else {false};
    let last_lap_is_fastest_lap = if last_lap_exists {fastest_session_lap == last_lap_opt.unwrap()} else {false};

    let main_color = if is_viewed_participant { USER_COLOR } else { FOREGROUND_COLOR };

    let best_lap_color =
        if best_lap_exists && best_lap_is_fastest_lap { FASTEST_LAP_COLOR }
        else if is_viewed_participant { USER_COLOR }
        else { FOREGROUND_COLOR };

    let last_lap_color =
        if best_lap_exists && last_lap_exists && last_lap_is_fastest_lap { FASTEST_LAP_COLOR }
        else if is_viewed_participant { USER_COLOR }
        else { FOREGROUND_COLOR };

    (main_color, best_lap_color, last_lap_color)
}