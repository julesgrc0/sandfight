use sf_game::Season;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CivilDate {
    pub const fn new(year: i32, month: u8, day: u8) -> CivilDate {
        CivilDate { year, month, day }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Holiday {
    Noel,
    NouvelAn,
    Halloween,
    Paques,
    FeteNationale,
    SaintValentin,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Theme {
    Season(Season),
    Holiday(Holiday),
}

const THEME_NAMES: [(&str, Theme); 10] = [
    ("printemps", Theme::Season(Season::Printemps)),
    ("ete", Theme::Season(Season::Ete)),
    ("automne", Theme::Season(Season::Automne)),
    ("hiver", Theme::Season(Season::Hiver)),
    ("noel", Theme::Holiday(Holiday::Noel)),
    ("nouvel-an", Theme::Holiday(Holiday::NouvelAn)),
    ("halloween", Theme::Holiday(Holiday::Halloween)),
    ("paques", Theme::Holiday(Holiday::Paques)),
    ("fete-nationale", Theme::Holiday(Holiday::FeteNationale)),
    ("saint-valentin", Theme::Holiday(Holiday::SaintValentin)),
];

pub fn days_from_civil(date: CivilDate) -> i64 {
    let month = date.month as i64;
    let year = date.year as i64 - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + date.day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

pub fn civil_from_days(days: i64) -> CivilDate {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    CivilDate {
        year: year as i32,
        month: month as u8,
        day: day as u8,
    }
}

pub fn today_utc() -> CivilDate {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64);
    match seconds {
        Ok(seconds) => civil_from_days(seconds / 86_400),
        Err(_) => CivilDate::new(2000, 1, 1),
    }
}

pub fn easter_sunday(year: i32) -> CivilDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    CivilDate::new(year, month as u8, day as u8)
}

pub fn season_of(date: CivilDate) -> Season {
    match date.month {
        3..=5 => Season::Printemps,
        6..=8 => Season::Ete,
        9..=11 => Season::Automne,
        _ => Season::Hiver,
    }
}

fn between(date: CivilDate, from: (u8, u8), to: (u8, u8)) -> bool {
    (date.month, date.day) >= from && (date.month, date.day) <= to
}

pub fn holiday_of(date: CivilDate) -> Option<Holiday> {
    let easter = days_from_civil(easter_sunday(date.year));
    let offset = days_from_civil(date) - easter;
    if (-3..=1).contains(&offset) {
        return Some(Holiday::Paques);
    }
    if between(date, (12, 15), (12, 26)) {
        Some(Holiday::Noel)
    } else if between(date, (12, 30), (12, 31)) || between(date, (1, 1), (1, 2)) {
        Some(Holiday::NouvelAn)
    } else if between(date, (10, 25), (11, 1)) {
        Some(Holiday::Halloween)
    } else if between(date, (7, 13), (7, 15)) {
        Some(Holiday::FeteNationale)
    } else if between(date, (2, 13), (2, 15)) {
        Some(Holiday::SaintValentin)
    } else {
        None
    }
}

pub fn theme_of(date: CivilDate) -> Theme {
    holiday_of(date)
        .map(Theme::Holiday)
        .unwrap_or_else(|| Theme::Season(season_of(date)))
}

pub fn theme_from_name(name: &str) -> Option<Theme> {
    let lowered = name.to_ascii_lowercase();
    THEME_NAMES
        .iter()
        .find(|(known, _)| *known == lowered)
        .map(|(_, theme)| *theme)
}

pub fn theme_from_args(args: &[String]) -> Option<Theme> {
    args.iter().enumerate().find_map(|(index, argument)| {
        if let Some(name) = argument.strip_prefix("--theme=") {
            theme_from_name(name)
        } else if argument == "--theme" {
            args.get(index + 1).and_then(|name| theme_from_name(name))
        } else {
            None
        }
    })
}

pub fn theme_from_query(query: &str) -> Option<Theme> {
    query
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix("theme="))
        .and_then(theme_from_name)
}

#[cfg(not(target_os = "emscripten"))]
pub fn launch_theme() -> Theme {
    let args: Vec<String> = std::env::args().collect();
    theme_from_args(&args).unwrap_or_else(|| theme_of(today_utc()))
}

#[cfg(target_os = "emscripten")]
pub fn launch_theme() -> Theme {
    theme_from_query(&crate::web::page_search()).unwrap_or_else(|| theme_of(today_utc()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> CivilDate {
        CivilDate::new(year, month, day)
    }

    #[test]
    fn easter_dates_match_known_years() {
        for (year, month, day) in [
            (2000, 4, 23),
            (2024, 3, 31),
            (2025, 4, 20),
            (2026, 4, 5),
            (2027, 3, 28),
            (2038, 4, 25),
        ] {
            assert_eq!(easter_sunday(year), date(year, month, day), "{year}");
        }
    }

    #[test]
    fn civil_days_round_trip() {
        for days in -1000..=100_000 {
            assert_eq!(days_from_civil(civil_from_days(days)), days);
        }
        assert_eq!(days_from_civil(date(1970, 1, 1)), 0);
        assert_eq!(days_from_civil(date(2000, 3, 1)), 11_017);
    }

    #[test]
    fn seasons_follow_meteorological_months() {
        let cases = [
            (date(2027, 3, 1), Season::Printemps),
            (date(2027, 5, 31), Season::Printemps),
            (date(2027, 6, 1), Season::Ete),
            (date(2027, 8, 31), Season::Ete),
            (date(2027, 9, 1), Season::Automne),
            (date(2027, 11, 30), Season::Automne),
            (date(2027, 12, 1), Season::Hiver),
            (date(2028, 2, 29), Season::Hiver),
            (date(2028, 3, 1), Season::Printemps),
        ];
        for (day, expected) in cases {
            assert_eq!(season_of(day), expected, "{day:?}");
        }
    }

    #[test]
    fn holiday_windows_are_inclusive() {
        use Holiday::*;
        let winter = Theme::Season(Season::Hiver);
        let summer = Theme::Season(Season::Ete);
        let autumn = Theme::Season(Season::Automne);
        let spring = Theme::Season(Season::Printemps);
        let cases = [
            (date(2027, 12, 14), winter),
            (date(2027, 12, 15), Theme::Holiday(Noel)),
            (date(2027, 12, 26), Theme::Holiday(Noel)),
            (date(2027, 12, 27), winter),
            (date(2027, 12, 29), winter),
            (date(2027, 12, 30), Theme::Holiday(NouvelAn)),
            (date(2027, 12, 31), Theme::Holiday(NouvelAn)),
            (date(2028, 1, 1), Theme::Holiday(NouvelAn)),
            (date(2028, 1, 2), Theme::Holiday(NouvelAn)),
            (date(2028, 1, 3), winter),
            (date(2027, 10, 24), autumn),
            (date(2027, 10, 25), Theme::Holiday(Halloween)),
            (date(2027, 11, 1), Theme::Holiday(Halloween)),
            (date(2027, 11, 2), autumn),
            (date(2027, 7, 12), summer),
            (date(2027, 7, 13), Theme::Holiday(FeteNationale)),
            (date(2027, 7, 15), Theme::Holiday(FeteNationale)),
            (date(2027, 7, 16), summer),
            (date(2027, 2, 12), winter),
            (date(2027, 2, 13), Theme::Holiday(SaintValentin)),
            (date(2027, 2, 15), Theme::Holiday(SaintValentin)),
            (date(2027, 2, 16), winter),
            (date(2026, 4, 1), spring),
            (date(2026, 4, 2), Theme::Holiday(Paques)),
            (date(2026, 4, 6), Theme::Holiday(Paques)),
            (date(2026, 4, 7), spring),
            (date(2024, 3, 27), spring),
            (date(2024, 3, 28), Theme::Holiday(Paques)),
            (date(2024, 4, 1), Theme::Holiday(Paques)),
            (date(2024, 4, 2), spring),
        ];
        for (day, expected) in cases {
            assert_eq!(theme_of(day), expected, "{day:?}");
        }
    }

    #[test]
    fn today_is_noel_on_2026_12_16() {
        assert_eq!(
            theme_of(civil_from_days(days_from_civil(date(2026, 12, 16)))),
            Theme::Holiday(Holiday::Noel)
        );
        let today = today_utc();
        assert!(today.year >= 2026);
    }

    #[test]
    fn theme_names_round_trip() {
        for (name, theme) in THEME_NAMES {
            assert_eq!(theme_from_name(name), Some(theme));
            assert_eq!(theme_from_name(&name.to_uppercase()), Some(theme));
        }
    }

    #[test]
    fn unknown_theme_is_ignored() {
        assert_eq!(theme_from_name("xyz"), None);
        assert_eq!(theme_from_name(""), None);
    }

    #[test]
    fn theme_flags_parse() {
        let args = |list: &[&str]| -> Vec<String> { list.iter().map(|a| a.to_string()).collect() };
        let noel = Some(Theme::Holiday(Holiday::Noel));
        assert_eq!(theme_from_args(&args(&["sf", "--theme=noel"])), noel);
        assert_eq!(theme_from_args(&args(&["sf", "--theme", "noel"])), noel);
        assert_eq!(theme_from_args(&args(&["sf"])), None);
        assert_eq!(theme_from_args(&args(&["sf", "--theme=xyz"])), None);
        assert_eq!(theme_from_args(&args(&["sf", "--theme"])), None);
    }

    #[test]
    fn theme_query_parses() {
        assert_eq!(
            theme_from_query("?theme=halloween"),
            Some(Theme::Holiday(Holiday::Halloween))
        );
        assert_eq!(
            theme_from_query("?signal=x&theme=paques"),
            Some(Theme::Holiday(Holiday::Paques))
        );
        assert_eq!(theme_from_query("?theme="), None);
        assert_eq!(theme_from_query(""), None);
    }
}
