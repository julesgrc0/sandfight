const MAX_SIGNIFICANT_DIGITS: usize = 15;
const MAX_EXACT_POWER: usize = 22;

pub(super) fn parse_decimal(text: &str) -> Option<f32> {
    let (negative, body) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let (whole, fraction) = body.split_once('.').unwrap_or((body, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    if fraction.len() > MAX_EXACT_POWER {
        return None;
    }
    let mut mantissa: i64 = 0;
    let mut significant = 0;
    for byte in whole.bytes().chain(fraction.bytes()) {
        if !byte.is_ascii_digit() {
            return None;
        }
        let digit = i64::from(byte - b'0');
        if mantissa > 0 || digit > 0 {
            significant += 1;
        }
        if significant > MAX_SIGNIFICANT_DIGITS {
            return None;
        }
        mantissa = mantissa * 10 + digit;
    }
    let divisor = (0..fraction.len()).fold(1.0_f64, |power, _| power * 10.0);
    let value = (mantissa as f64 / divisor) as f32;
    Some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{parse_sounds, write_sounds};
    use proptest::prelude::*;

    const SOUNDS: &str = include_str!("../../data/sounds.sfx");

    #[test]
    fn simple_decimals_are_read() {
        assert_eq!(parse_decimal("0.35"), Some(0.35));
        assert_eq!(parse_decimal("-12"), Some(-12.0));
        assert_eq!(parse_decimal("+3.5"), Some(3.5));
        assert_eq!(parse_decimal(".5"), Some(0.5));
        assert_eq!(parse_decimal("5."), Some(5.0));
        assert_eq!(
            parse_decimal("-0").map(f32::to_bits),
            Some((-0.0_f32).to_bits())
        );
    }

    #[test]
    fn malformed_text_is_refused() {
        for text in [
            "",
            "-",
            "+",
            ".",
            "-.",
            "1.2.3",
            "1e3",
            "1E3",
            "inf",
            "nan",
            " 1",
            "1 ",
            "--1",
            "1,5",
            "0x10",
            "1234567890123456",
            "0.1234567890123456",
        ] {
            assert_eq!(parse_decimal(text), None, "{text:?}");
        }
    }

    #[test]
    fn fifteen_significant_digits_are_accepted() {
        assert!(parse_decimal("123456789012345").is_some());
        assert!(parse_decimal("0.000000000000000123456789012345").is_none());
        assert!(parse_decimal("000000000000000000001").is_some());
    }

    #[test]
    fn every_value_of_the_sound_file_matches_the_standard_parser() {
        let mut checked = 0;
        for line in SOUNDS.lines() {
            let Some(value) = line.split_whitespace().nth(1) else {
                continue;
            };
            let Ok(expected) = value.parse::<f32>() else {
                continue;
            };
            let read = parse_decimal(value).unwrap_or_else(|| panic!("{value}"));
            assert_eq!(read.to_bits(), expected.to_bits(), "{value}");
            checked += 1;
        }
        assert!(checked > 100);
    }

    #[test]
    fn written_sounds_are_read_back_unchanged() {
        let table = parse_sounds(SOUNDS).unwrap();
        let written = write_sounds(&table);
        assert_eq!(parse_sounds(&written).unwrap(), table);
    }

    proptest! {
        #[test]
        fn short_decimals_match_the_standard_parser(
            whole in 0_u32..1_000_000_000,
            places in 0_usize..7,
            digits in 0_u32..1_000_000,
            negative in any::<bool>(),
        ) {
            let fraction = format!("{digits:06}");
            let text = format!(
                "{}{whole}{}{}",
                if negative { "-" } else { "" },
                if places > 0 { "." } else { "" },
                &fraction[..places]
            );
            let expected: f32 = text.parse().unwrap();
            let read = parse_decimal(&text).unwrap();
            prop_assert_eq!(read.to_bits(), expected.to_bits(), "{}", text);
        }

        #[test]
        fn displayed_floats_are_read_back(value in -100_000.0_f32..100_000.0) {
            let text = format!("{value}");
            let read = parse_decimal(&text).unwrap();
            prop_assert_eq!(read.to_bits(), value.to_bits(), "{}", text);
        }
    }
}
