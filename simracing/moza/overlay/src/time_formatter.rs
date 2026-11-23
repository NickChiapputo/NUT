pub fn format_duration_from_f32(
    seconds: Option<f32>,
    ms_digits: usize
) -> String {
    if seconds.is_none() {
        return format!("---")
    } else {
        let is_negative = seconds.unwrap() < 0.0;

        let mut d = std::time::Duration::from_secs_f32(f32::abs(seconds.unwrap()));
        let hours = d.as_secs() / 3600;

        d = d - std::time::Duration::from_secs_f32((hours * 3600) as f32);
        let minutes = d.as_secs() / 60;
        let seconds = d.as_secs() % 60;
        let milliseconds = d.subsec_millis();

        let sign_string = if is_negative { format!("-") } else { format!("") };

        let hours_string: String = if hours > 0 {
            String::from(format!("{sign_string}{hours}:"))
        } else {
            String::from(format!("{sign_string}"))
        };

        let minutes_string: String = if minutes > 0 || hours > 0 {
            if hours > 0 {
                String::from(format!("{hours_string}{minutes:02}:"))
            } else {
                String::from(format!("{hours_string}{minutes}:"))
            }
        } else {
            String::from(format!(""))
        };

        let seconds_string: String = if minutes > 0 {
            String::from(format!("{minutes_string}{seconds:02}"))
        } else {
            String::from(format!("{seconds}"))
        };

        let ms_string: String = if ms_digits > 0 {
            String::from(format!("{seconds_string}.{milliseconds:0width$}", width=ms_digits))
        } else {
            seconds_string
        };
        return ms_string;
    }
}