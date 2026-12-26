use crate::graphics::Preset;
use crate::timestep::TICK_SECONDS;
use sf_game::stress::Scenario;
use sf_game::{MapSize, Phase};
use sf_net::{LinkProfile, NAMED_PROFILES};
use sf_profile::{Config, Recording, Track};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

pub const CAPACITY: usize = 1 << 20;
pub const FOLDER: &str = "target/profils";

const TICKS_PER_SECOND: u64 = 60;
const MAX_SECONDS: u32 = 600;
const DEFAULT_SEED: u64 = 1;
const CLOCK_SAMPLES: usize = 5;
const HOST_ROLE: &str = "hote";
const GUEST_ROLE: &str = "invite";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetPlan {
    pub name: &'static str,
    pub link: LinkProfile,
    pub host: bool,
}

impl NetPlan {
    pub fn role(&self) -> &'static str {
        if self.host { HOST_ROLE } else { GUEST_ROLE }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecordPlan {
    pub seconds: u32,
    pub scenario: Scenario,
    pub size: MapSize,
    pub seed: u64,
    pub out: Option<PathBuf>,
    pub net: Option<NetPlan>,
    pub preset: Preset,
}

#[cfg(any(debug_assertions, feature = "profile"))]
#[derive(Debug, Default)]
pub struct Gestures {
    pending: Vec<u64>,
}

#[cfg(any(debug_assertions, feature = "profile"))]
impl Gestures {
    pub fn gather(&mut self, playing: bool, ages_ms: &[f64], now_ns: u64) {
        if !playing {
            self.pending.clear();
            return;
        }
        let starts = ages_ms
            .iter()
            .map(|age| now_ns.saturating_sub((age.max(0.0) * 1e6) as u64));
        self.pending.extend(starts);
    }

    pub fn answered(&mut self, ticks: u32) -> Vec<u64> {
        if ticks == 0 {
            return Vec::new();
        }
        std::mem::take(&mut self.pending)
    }
}

#[cfg(all(target_os = "emscripten", any(debug_assertions, feature = "profile")))]
pub fn input_ages() -> Vec<f64> {
    crate::web::input_ages()
}

#[cfg(all(
    not(target_os = "emscripten"),
    any(debug_assertions, feature = "profile")
))]
pub fn input_ages() -> Vec<f64> {
    Vec::new()
}

pub fn lag_us(alpha: f32, interpolated: bool) -> u32 {
    if !interpolated {
        return 0;
    }
    ((1.0 - alpha.clamp(0.0, 1.0)) * TICK_SECONDS * 1e6) as u32
}

fn preset_of(value: &str) -> Result<Preset, String> {
    const NAMES: [(&str, Preset); 4] = [
        ("economie", Preset::Economy),
        ("equilibre", Preset::Balanced),
        ("qualite", Preset::Quality),
        ("ultra", Preset::Ultra),
    ];
    NAMES
        .into_iter()
        .find(|(name, _)| *name == value)
        .map(|(_, preset)| preset)
        .ok_or_else(|| {
            let known = NAMES.map(|(name, _)| name).join(", ");
            format!("préréglage inconnu \"{value}\" : {known}")
        })
}

fn seconds_of(value: &str) -> Result<u32, String> {
    value
        .parse()
        .ok()
        .filter(|seconds| (1..=MAX_SECONDS).contains(seconds))
        .ok_or_else(|| {
            format!("durée invalide \"{value}\" : un nombre de secondes de 1 à {MAX_SECONDS}")
        })
}

fn scenario_of(value: &str) -> Result<Scenario, String> {
    Scenario::ALL
        .into_iter()
        .find(|scenario| scenario.name() == value)
        .ok_or_else(|| {
            let known = Scenario::ALL.map(Scenario::name).join(", ");
            format!("scénario inconnu \"{value}\" : {known}")
        })
}

fn size_of(value: &str) -> Result<MapSize, String> {
    MapSize::ALL
        .into_iter()
        .find(|size| size.name_fr().eq_ignore_ascii_case(value))
        .ok_or_else(|| {
            let known = MapSize::ALL.map(MapSize::name_fr).join(", ");
            format!("taille inconnue \"{value}\" : {known}")
        })
}

fn seed_of(value: &str) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| format!("graine invalide \"{value}\" : un nombre entier positif ou nul"))
}

fn out_of(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err("fichier de sortie manquant après out".to_string());
    }
    Ok(PathBuf::from(value))
}

fn net_of(name: Option<&str>, role: Option<&str>) -> Result<Option<NetPlan>, String> {
    let Some(name) = name else {
        return match role {
            Some(_) => Err("role ne sert qu'avec net".to_string()),
            None => Ok(None),
        };
    };
    let (name, link) = NAMED_PROFILES
        .into_iter()
        .find(|(known, _)| *known == name)
        .ok_or_else(|| {
            let known = NAMED_PROFILES.map(|(known, _)| known).join(", ");
            format!("réseau inconnu \"{name}\" : {known}")
        })?;
    let host = match role.unwrap_or(GUEST_ROLE) {
        HOST_ROLE => true,
        GUEST_ROLE => false,
        other => {
            return Err(format!(
                "rôle inconnu \"{other}\" : {HOST_ROLE}, {GUEST_ROLE}"
            ));
        }
    };
    Ok(Some(NetPlan { name, link, host }))
}

impl RecordPlan {
    pub fn from_pairs(pairs: &[(String, String)]) -> Result<Option<RecordPlan>, String> {
        let get = |key: &str| {
            pairs
                .iter()
                .find(|(known, _)| known == key)
                .map(|(_, value)| value.as_str())
        };
        let Some(seconds) = get("profile") else {
            return Ok(None);
        };
        let plan = RecordPlan {
            seconds: seconds_of(seconds)?,
            scenario: get("scenario").map_or(Ok(Scenario::FullMatch), scenario_of)?,
            size: get("size").map_or(Ok(MapSize::Huge), size_of)?,
            seed: get("seed").map_or(Ok(DEFAULT_SEED), seed_of)?,
            out: get("out").map(out_of).transpose()?,
            net: net_of(get("net"), get("role"))?,
            preset: get("preset").map_or(Ok(Preset::Balanced), preset_of)?,
        };
        if plan.net.is_some() && plan.scenario != Scenario::FullMatch {
            return Err("net ne marche qu'avec le scénario partie".to_string());
        }
        Ok(Some(plan))
    }

    pub fn last_tick(&self) -> u64 {
        u64::from(self.seconds) * TICKS_PER_SECOND
    }

    pub fn shortfall(&self, tick: u64, phase: Option<Phase>) -> Option<String> {
        let last = self.last_tick();
        let complete = tick >= last || phase == Some(Phase::MatchOver);
        (!complete).then(|| format!("tick {tick} sur {last}"))
    }
}

pub fn argument_pairs(arguments: &[String]) -> Vec<(String, String)> {
    arguments
        .iter()
        .enumerate()
        .filter_map(|(index, argument)| {
            let key = argument.strip_prefix("--")?;
            let value = arguments
                .get(index + 1)
                .filter(|next| !next.starts_with("--"))
                .cloned()
                .unwrap_or_default();
            Some((key.to_string(), value))
        })
        .collect()
}

pub fn query_pairs(search: &str) -> Vec<(String, String)> {
    search
        .trim_start_matches('?')
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (key, value) = part.split_once('=').unwrap_or((part, ""));
            (key.to_string(), value.to_string())
        })
        .collect()
}

fn clock() -> u64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    u64::try_from(ORIGIN.get_or_init(Instant::now).elapsed().as_nanos()).unwrap_or(u64::MAX)
}

pub fn restart() {
    if sf_profile::ENABLED {
        sf_profile::start(Config {
            capacity: CAPACITY,
            clock,
            tracks: Track::ALL,
        });
    }
}

pub fn clock_step_ns() -> u64 {
    let step = || {
        let before = clock();
        loop {
            let after = clock();
            if after > before {
                return after - before;
            }
        }
    };
    (0..CLOCK_SAMPLES).map(|_| step()).min().unwrap_or(0)
}

#[cfg(not(target_os = "emscripten"))]
pub fn keep(recording: &Recording, name: &str, out: Option<&Path>) -> Result<String, String> {
    let path = out.map_or_else(|| Path::new(FOLDER).join(name), Path::to_path_buf);
    save(recording, &path)?;
    Ok(path.display().to_string())
}

#[cfg(target_os = "emscripten")]
pub fn keep(recording: &Recording, name: &str, _out: Option<&Path>) -> Result<String, String> {
    if crate::web::download_profile(name, &recording.encode()) {
        Ok(name.to_string())
    } else {
        Err(format!("téléchargement de {name} impossible"))
    }
}

pub fn save(recording: &Recording, path: &Path) -> Result<(), String> {
    let failed =
        |error: std::io::Error| format!("écriture de {} impossible : {error}", path.display());
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    std::fs::write(path, recording.encode()).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(arguments: &[&str]) -> Vec<(String, String)> {
        let arguments: Vec<String> = arguments.iter().map(|part| part.to_string()).collect();
        argument_pairs(&arguments)
    }

    fn plan(search: &str) -> Result<Option<RecordPlan>, String> {
        RecordPlan::from_pairs(&query_pairs(search))
    }

    #[test]
    fn the_preset_is_balanced_unless_named() {
        let preset = |search: &str| plan(search).expect("valid").expect("a plan").preset;
        assert_eq!(preset("?profile=20"), Preset::Balanced);
        for (name, expected) in [
            ("economie", Preset::Economy),
            ("equilibre", Preset::Balanced),
            ("qualite", Preset::Quality),
            ("ultra", Preset::Ultra),
        ] {
            assert_eq!(preset(&format!("?profile=20&preset={name}")), expected);
        }
        let error = plan("?profile=20&preset=max").expect_err("unknown preset");
        assert_eq!(
            error,
            "préréglage inconnu \"max\" : economie, equilibre, qualite, ultra"
        );
    }

    #[test]
    fn a_gesture_waits_for_the_first_image_that_plays_a_tick() {
        let mut gestures = Gestures::default();
        gestures.gather(true, &[10.0], 20_000_000);
        assert!(gestures.answered(0).is_empty());
        gestures.gather(true, &[2.5], 36_000_000);
        assert_eq!(gestures.answered(1), [10_000_000, 33_500_000]);
        assert!(gestures.answered(1).is_empty());
    }

    #[test]
    fn gestures_made_outside_the_battle_are_forgotten() {
        let mut gestures = Gestures::default();
        gestures.gather(true, &[1.0], 5_000_000);
        gestures.gather(false, &[1.0], 6_000_000);
        assert!(gestures.answered(1).is_empty());
        gestures.gather(true, &[9.0, -1.0], 4_000_000);
        assert_eq!(gestures.answered(2), [0, 4_000_000]);
    }

    #[test]
    fn the_lag_is_what_interpolation_leaves_of_the_tick() {
        assert_eq!(lag_us(1.0, true), 0);
        assert_eq!(lag_us(0.5, true), 8_333);
        assert_eq!(lag_us(0.0, true), 16_666);
        assert_eq!(lag_us(0.25, false), 0);
    }

    #[test]
    fn a_recording_cut_short_says_where_it_stopped() {
        let plan = plan("?profile=20").expect("valid").expect("a plan");
        assert_eq!(
            plan.shortfall(312, Some(Phase::Action)).as_deref(),
            Some("tick 312 sur 1200")
        );
        assert_eq!(plan.shortfall(0, None).as_deref(), Some("tick 0 sur 1200"));
        assert_eq!(plan.shortfall(1200, Some(Phase::Action)), None);
        assert_eq!(plan.shortfall(312, Some(Phase::MatchOver)), None);
    }

    #[test]
    fn arguments_and_queries_give_the_same_plan() {
        let native = RecordPlan::from_pairs(&pairs(&[
            "--profile",
            "20",
            "--scenario",
            "tout",
            "--size",
            "Grande",
            "--seed",
            "5",
        ]));
        let web = plan("?profile=20&scenario=tout&size=Grande&seed=5");
        assert_eq!(native, web);
        let expected = RecordPlan {
            seconds: 20,
            scenario: Scenario::Everything,
            size: MapSize::Large,
            seed: 5,
            out: None,
            net: None,
            preset: Preset::Balanced,
        };
        assert_eq!(native, Ok(Some(expected)));
        let kept = RecordPlan::from_pairs(&pairs(&["--profile", "3", "--out", "a/b.sfprof"]))
            .expect("valid")
            .expect("a plan");
        assert_eq!(kept.out, Some(PathBuf::from("a/b.sfprof")));
        assert_eq!(kept.last_tick(), 180);
    }

    #[test]
    fn a_plan_has_sensible_defaults() {
        let expected = RecordPlan {
            seconds: 10,
            scenario: Scenario::FullMatch,
            size: MapSize::Huge,
            seed: 1,
            out: None,
            net: None,
            preset: Preset::Balanced,
        };
        assert_eq!(plan("?theme=ete&profile=10"), Ok(Some(expected)));
    }

    #[test]
    fn an_unknown_scenario_lists_the_known_ones() {
        let error = plan("?profile=10&scenario=orage").expect_err("unknown scenario");
        assert!(error.contains("orage"), "{error}");
        for scenario in Scenario::ALL {
            assert!(error.contains(scenario.name()), "{error}");
        }
        let error = plan("?profile=10&size=geante").expect_err("unknown size");
        for size in MapSize::ALL {
            assert!(error.contains(size.name_fr()), "{error}");
        }
        assert!(plan("?profile=10&seed=-1").is_err());
        assert!(RecordPlan::from_pairs(&pairs(&["--profile", "10", "--out"])).is_err());
    }

    #[test]
    fn sizes_are_read_in_any_case() {
        for name in ["immense", "IMMENSE", "Immense"] {
            let found = plan(&format!("?profile=1&size={name}")).expect("valid");
            assert_eq!(found.expect("a plan").size, MapSize::Huge, "{name}");
        }
    }

    #[test]
    fn seconds_out_of_range_are_refused() {
        for seconds in ["", "0", "601", "-3", "dix"] {
            let found = plan(&format!("?profile={seconds}"));
            assert!(found.is_err(), "{seconds} accepted");
        }
        assert!(plan("?profile=600").is_ok());
        assert!(plan("?profile").is_err());
    }

    #[test]
    fn a_network_and_a_role_are_read() {
        let native = RecordPlan::from_pairs(&pairs(&[
            "--profile",
            "5",
            "--net",
            "moyen",
            "--role",
            "hote",
        ]));
        assert_eq!(native, plan("?profile=5&net=moyen&role=hote"));
        let net = native.expect("valid").expect("a plan").net;
        assert_eq!(
            net,
            Some(NetPlan {
                name: "moyen",
                link: LinkProfile::named("moyen").expect("named"),
                host: true,
            })
        );
        let read = |search: &str| plan(search).expect("valid").expect("a plan").net;
        assert!(!read("?profile=5&net=local").expect("a network").host);
        assert!(
            !read("?profile=5&net=bon&role=invite")
                .expect("a network")
                .host
        );
        assert_eq!(read("?profile=5"), None);
    }

    #[test]
    fn an_unknown_network_lists_the_known_ones() {
        assert_eq!(
            plan("?profile=5&net=x"),
            Err("réseau inconnu \"x\" : local, bon, moyen, mauvais".to_string())
        );
        assert_eq!(
            plan("?profile=5&net=bon&role=x"),
            Err("rôle inconnu \"x\" : hote, invite".to_string())
        );
    }

    #[test]
    fn a_role_without_a_network_is_refused() {
        assert_eq!(
            plan("?profile=5&role=hote"),
            Err("role ne sert qu'avec net".to_string())
        );
    }

    #[test]
    fn only_a_full_match_is_played_online() {
        assert_eq!(
            plan("?profile=5&net=bon&scenario=tout"),
            Err("net ne marche qu'avec le scénario partie".to_string())
        );
        assert!(plan("?profile=5&net=bon&scenario=partie").is_ok());
    }

    #[test]
    fn no_plan_without_the_profile_key() {
        assert_eq!(plan(""), Ok(None));
        assert_eq!(plan("?scenario=orage&seed=x"), Ok(None));
        assert_eq!(
            RecordPlan::from_pairs(&pairs(&["--bench-graphics", "5"])),
            Ok(None)
        );
    }
}
