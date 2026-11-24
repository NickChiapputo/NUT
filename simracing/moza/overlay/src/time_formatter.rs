pub fn format_duration_from_f32(
    seconds: Option<f32>,
    ms_digits: usize
) -> String {
    let Some(seconds) = seconds else {
        return String::from("---")
    };

    let is_negative = seconds < 0.0;
    let d = std::time::Duration::from_secs_f32(seconds.abs());

    let total_seconds = d.as_secs();
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    let mut result = String::new();

    if is_negative {
        result.push('-');
    };

    if hours > 0 {
        result.push_str(&format!("{hours}:{minutes:02}:{seconds:02}"));
    } else if minutes > 0 {
        result.push_str(&format!("{minutes}:{seconds:02}"));
    } else {
        result.push_str(&seconds.to_string());
    };

    if ms_digits > 0 {
        let fractional = format!("{:09}", d.subsec_nanos());
        result.push('.');
        result.push_str(&fractional[..ms_digits.min(9)]);
        result.push_str(&"0".repeat(ms_digits.saturating_sub(9)));
    }

    return result;
}

pub fn generate_gap_string(
    lap_difference: u32,
    time_difference: f32,
    decimals: usize,
) -> String {
    if lap_difference > 0 {
        String::from(format!("{} lap{}", lap_difference, if lap_difference > 1 {"s"} else {""}))
    } else {
        format_duration_from_f32(if time_difference == 0.0 { None } else { Some(time_difference) }, decimals)
    }
}
