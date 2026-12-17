pub fn timings_requested(search: &str) -> bool {
    search
        .trim_start_matches('?')
        .split('&')
        .any(|part| part == "timings" || part.starts_with("timings="))
}

pub fn launch_line(label: &str, millis: f64) -> String {
    format!("launch {label}: {millis:.1} ms")
}

pub fn report(label: &str, millis: f64) {
    println!("{}", launch_line(label, millis));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timings_flag_is_read_from_the_query() {
        assert!(timings_requested("?timings"));
        assert!(timings_requested("?theme=ete&timings"));
        assert!(timings_requested("?timings=1"));
        assert!(!timings_requested(""));
        assert!(!timings_requested("?theme=ete"));
        assert!(!timings_requested("?timingsx"));
    }

    #[test]
    fn launch_lines_name_the_step_and_round_to_a_tenth() {
        assert_eq!(
            launch_line("grid create", 12.345),
            "launch grid create: 12.3 ms"
        );
    }
}
