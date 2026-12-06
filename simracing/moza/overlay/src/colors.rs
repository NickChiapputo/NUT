use iced::Color;

pub const DRIVER_COLORS: [Color; 8] = [
    Color::from_rgb(0.20, 0.55, 0.95),
    Color::from_rgb(0.95, 0.35, 0.30),
    Color::from_rgb(0.25, 0.75, 0.50),
    Color::from_rgb(0.90, 0.65, 0.20),
    Color::from_rgb(0.65, 0.40, 0.90),
    Color::from_rgb(0.20, 0.75, 0.78),
    Color::from_rgb(0.90, 0.40, 0.68),
    Color::from_rgb(0.70, 0.72, 0.30),
];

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
