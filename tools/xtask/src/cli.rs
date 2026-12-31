use std::path::PathBuf;

use anyhow::{Result, bail};

const PRESETS: [&str; 4] = ["economie", "equilibre", "qualite", "ultra"];

pub const USAGE: &str = "usage : cargo xtask <ci | test [--quick] [--no-cache] | resident <start | stop | status> | slot <open <branche> [base] | close <branche> | list | refresh> | web [--release | --watch] | bench-dev [--write] | net-stress [--profile <nom>] [--real] [--seconds <n>] [--repeat <n>] [--out <dossier>] | perf check [--update] | sheets | package | site [--release] | shots [<nom>...] [niveau:<nom>...] [--niveaux] [--touch] [--out <dossier>] [--every <images>] [--from <image>] [--count <n>] [--after <images>] [--crop <largeur>x<hauteur>] [--at <x>,<y>] [--scale <n>] [--screen <largeur>x<hauteur>] [--inset <gauche>,<haut>,<droite>,<bas>] [--seed <n>] [--no-build] | mobile android-libs [--release] | mobile android [--release] | mobile ios [--simulator] [--release] | profile <report <fichier> [--span <clé>] [--json] | frame <fichier> <numéro | pire> | diff <avant> <après> [--threshold <pourcentage>] | export <fichier> [--out <fichier.json>] | view <fichier> [<autre>] [--no-open] | record [--scenario <nom>] [--size <taille>] [--seconds <n>] [--seed <n>] [--web] [--net <local|bon|moyen|mauvais>] [--role <hote|invite>] [--preset <economie|equilibre|qualite|ultra>] [--out <fichier>]>>";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Ci,
    Test { quick: bool, cached: bool },
    Resident(ResidentCommand),
    Slot(SlotCommand),
    Web { release: bool },
    WebWatch,
    BenchDev { write: bool },
    NetStress { options: Vec<String> },
    PerfCheck { update: bool },
    Sheets,
    Package,
    Site { release: bool },
    Shots { options: Vec<String>, build: bool },
    AndroidLibs { release: bool },
    Android { release: bool },
    Ios { simulator: bool, release: bool },
    Profile(ProfileCommand),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResidentCommand {
    Start,
    Stop,
    Status,
    Run,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProfileCommand {
    Report {
        file: PathBuf,
        span: Option<String>,
        json: bool,
    },
    Frame {
        file: PathBuf,
        frame: FrameChoice,
    },
    Diff {
        before: PathBuf,
        after: PathBuf,
        threshold: u32,
    },
    Export {
        file: PathBuf,
        out: Option<PathBuf>,
    },
    View {
        file: PathBuf,
        other: Option<PathBuf>,
        open: bool,
    },
    Record(RecordOptions),
}

#[derive(Debug, PartialEq, Eq)]
pub struct RecordOptions {
    pub scenario: String,
    pub size: String,
    pub seconds: u32,
    pub seed: u64,
    pub web: bool,
    pub out: Option<PathBuf>,
    pub net: Option<String>,
    pub role: Option<String>,
    pub preset: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FrameChoice {
    Number(u32),
    Worst,
}

const DEFAULT_THRESHOLD: u32 = 10;

#[derive(Debug, PartialEq, Eq)]
pub enum SlotCommand {
    Open { branch: String, base: String },
    Close { branch: String },
    List,
    Refresh,
}

pub fn parse(args: &[String]) -> Result<Command> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["ci"] => Ok(Command::Ci),
        ["test"] => Ok(Command::Test {
            quick: false,
            cached: true,
        }),
        ["test", "--quick"] => Ok(Command::Test {
            quick: true,
            cached: true,
        }),
        ["test", "--no-cache"] => Ok(Command::Test {
            quick: false,
            cached: false,
        }),
        ["test", "--quick", "--no-cache"] | ["test", "--no-cache", "--quick"] => {
            Ok(Command::Test {
                quick: true,
                cached: false,
            })
        }
        ["resident", "start"] => Ok(Command::Resident(ResidentCommand::Start)),
        ["resident", "stop"] => Ok(Command::Resident(ResidentCommand::Stop)),
        ["resident", "status"] => Ok(Command::Resident(ResidentCommand::Status)),
        ["resident", "run"] => Ok(Command::Resident(ResidentCommand::Run)),
        ["slot", "open", branch] => Ok(Command::Slot(SlotCommand::Open {
            branch: branch.to_string(),
            base: "HEAD".to_string(),
        })),
        ["slot", "open", branch, base] => Ok(Command::Slot(SlotCommand::Open {
            branch: branch.to_string(),
            base: base.to_string(),
        })),
        ["slot", "close", branch] => Ok(Command::Slot(SlotCommand::Close {
            branch: branch.to_string(),
        })),
        ["slot", "list"] => Ok(Command::Slot(SlotCommand::List)),
        ["slot", "refresh"] => Ok(Command::Slot(SlotCommand::Refresh)),
        ["perf", "check"] => Ok(Command::PerfCheck { update: false }),
        ["perf", "check", "--update"] => Ok(Command::PerfCheck { update: true }),
        ["sheets"] => Ok(Command::Sheets),
        ["package"] => Ok(Command::Package),
        ["site"] => Ok(Command::Site { release: false }),
        ["site", "--release"] => Ok(Command::Site { release: true }),
        ["shots", options @ ..] => Ok(Command::Shots {
            options: options
                .iter()
                .filter(|option| **option != "--no-build")
                .map(|option| option.to_string())
                .collect(),
            build: !options.contains(&"--no-build"),
        }),
        ["web"] => Ok(Command::Web { release: false }),
        ["web", "--release"] => Ok(Command::Web { release: true }),
        ["web", "--watch"] => Ok(Command::WebWatch),
        ["bench-dev"] => Ok(Command::BenchDev { write: false }),
        ["bench-dev", "--write"] => Ok(Command::BenchDev { write: true }),
        ["net-stress", options @ ..] => Ok(Command::NetStress {
            options: options.iter().map(|option| option.to_string()).collect(),
        }),
        ["mobile", "android"] => Ok(Command::Android { release: false }),
        ["mobile", "android", "--release"] => Ok(Command::Android { release: true }),
        ["mobile", "android-libs"] => Ok(Command::AndroidLibs { release: false }),
        ["mobile", "android-libs", "--release"] => Ok(Command::AndroidLibs { release: true }),
        ["mobile", "ios", flags @ ..] => ios(flags),
        ["profile", words @ ..] => profile(words).map(Command::Profile),
        _ => bail!("{USAGE}"),
    }
}

fn ios(flags: &[&str]) -> Result<Command> {
    let (simulator, release) = match flags {
        [] => (false, false),
        ["--simulator"] => (true, false),
        ["--release"] => (false, true),
        ["--simulator", "--release"] => (true, true),
        _ => bail!("{USAGE}"),
    };
    Ok(Command::Ios { simulator, release })
}

fn profile(words: &[&str]) -> Result<ProfileCommand> {
    match words {
        ["report", file, flags @ ..] => report(file, flags),
        ["frame", file, frame] => {
            let frame = match *frame {
                "pire" => FrameChoice::Worst,
                number => match number.parse() {
                    Ok(number) => FrameChoice::Number(number),
                    Err(_) => bail!("{USAGE}"),
                },
            };
            Ok(ProfileCommand::Frame {
                file: file.into(),
                frame,
            })
        }
        ["diff", before, after] => Ok(ProfileCommand::Diff {
            before: before.into(),
            after: after.into(),
            threshold: DEFAULT_THRESHOLD,
        }),
        ["diff", before, after, "--threshold", threshold] => match threshold.parse() {
            Ok(threshold) => Ok(ProfileCommand::Diff {
                before: before.into(),
                after: after.into(),
                threshold,
            }),
            Err(_) => bail!("{USAGE}"),
        },
        ["export", file] => Ok(ProfileCommand::Export {
            file: file.into(),
            out: None,
        }),
        ["export", file, "--out", out] => Ok(ProfileCommand::Export {
            file: file.into(),
            out: Some(out.into()),
        }),
        ["view", files @ ..] => view(files),
        ["record", flags @ ..] => record(flags),
        _ => bail!("{USAGE}"),
    }
}

fn view(words: &[&str]) -> Result<ProfileCommand> {
    let (files, open) = match words {
        [files @ .., "--no-open"] => (files, false),
        files => (files, true),
    };
    if files.iter().any(|file| file.starts_with("--")) {
        bail!("{USAGE}");
    }
    let (file, other) = match files {
        [file] => (file, None),
        [file, other] => (file, Some(other.into())),
        _ => bail!("{USAGE}"),
    };
    Ok(ProfileCommand::View {
        file: file.into(),
        other,
        open,
    })
}

fn record(mut flags: &[&str]) -> Result<ProfileCommand> {
    let (mut scenario, mut size, mut seconds, mut seed, mut out) = (None, None, None, None, None);
    let (mut net, mut role, mut preset) = (None, None, None);
    let mut web = false;
    loop {
        match flags {
            [] => break,
            ["--web", rest @ ..] if !web => {
                web = true;
                flags = rest;
            }
            [flag, value, rest @ ..] if !value.starts_with("--") => {
                match *flag {
                    "--scenario" => once(&mut scenario, value.to_string())?,
                    "--size" => once(&mut size, value.to_string())?,
                    "--seconds" => once(&mut seconds, number(value)?)?,
                    "--seed" => once(&mut seed, number(value)?)?,
                    "--out" => once(&mut out, PathBuf::from(value))?,
                    "--net" => once(&mut net, value.to_string())?,
                    "--role" => once(&mut role, value.to_string())?,
                    "--preset" if PRESETS.contains(value) => once(&mut preset, value.to_string())?,
                    _ => bail!("{USAGE}"),
                }
                flags = rest;
            }
            _ => bail!("{USAGE}"),
        }
    }
    Ok(ProfileCommand::Record(RecordOptions {
        scenario: scenario.unwrap_or_else(|| "partie".to_string()),
        size: size.unwrap_or_else(|| "Immense".to_string()),
        seconds: seconds.unwrap_or(20),
        seed: seed.unwrap_or(1),
        web,
        out,
        net,
        role,
        preset,
    }))
}

fn once<T>(slot: &mut Option<T>, value: T) -> Result<()> {
    if slot.replace(value).is_some() {
        bail!("{USAGE}");
    }
    Ok(())
}

fn number<T: std::str::FromStr>(word: &str) -> Result<T> {
    word.parse().or_else(|_| bail!("{USAGE}"))
}

fn report(file: &str, mut flags: &[&str]) -> Result<ProfileCommand> {
    let (mut span, mut json) = (None, false);
    loop {
        match flags {
            [] => break,
            ["--json", rest @ ..] if !json => {
                json = true;
                flags = rest;
            }
            ["--span", key, rest @ ..] if span.is_none() => {
                span = Some(key.to_string());
                flags = rest;
            }
            _ => bail!("{USAGE}"),
        }
    }
    Ok(ProfileCommand::Report {
        file: file.into(),
        span,
        json,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_every_command() {
        assert_eq!(parse(&args("ci")).unwrap(), Command::Ci);
        for (line, quick, cached) in [
            ("test", false, true),
            ("test --quick", true, true),
            ("test --no-cache", false, false),
            ("test --quick --no-cache", true, false),
            ("test --no-cache --quick", true, false),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Test { quick, cached },
                "{line}"
            );
        }
        for (line, command) in [
            (
                "slot open feature/a",
                SlotCommand::Open {
                    branch: "feature/a".into(),
                    base: "HEAD".into(),
                },
            ),
            (
                "slot open feature/a main",
                SlotCommand::Open {
                    branch: "feature/a".into(),
                    base: "main".into(),
                },
            ),
            (
                "slot close feature/a",
                SlotCommand::Close {
                    branch: "feature/a".into(),
                },
            ),
            ("slot list", SlotCommand::List),
            ("slot refresh", SlotCommand::Refresh),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Slot(command),
                "{line}"
            );
        }
        for (line, command) in [
            ("resident start", ResidentCommand::Start),
            ("resident stop", ResidentCommand::Stop),
            ("resident status", ResidentCommand::Status),
            ("resident run", ResidentCommand::Run),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Resident(command),
                "{line}"
            );
        }
        assert_eq!(
            parse(&args("perf check")).unwrap(),
            Command::PerfCheck { update: false }
        );
        assert_eq!(
            parse(&args("perf check --update")).unwrap(),
            Command::PerfCheck { update: true }
        );
        assert_eq!(parse(&args("sheets")).unwrap(), Command::Sheets);
        assert_eq!(parse(&args("package")).unwrap(), Command::Package);
        assert_eq!(
            parse(&args("site")).unwrap(),
            Command::Site { release: false }
        );
        assert_eq!(
            parse(&args("site --release")).unwrap(),
            Command::Site { release: true }
        );
        assert_eq!(
            parse(&args("shots")).unwrap(),
            Command::Shots {
                options: Vec::new(),
                build: true
            }
        );
        assert_eq!(
            parse(&args("shots rocket --no-build --count 4")).unwrap(),
            Command::Shots {
                options: args("rocket --count 4"),
                build: false
            }
        );
        assert!(USAGE.contains("shots"));
        for option in ["niveau:<nom>", "--niveaux", "--touch", "--after <images>"] {
            assert!(USAGE.contains(option), "{option}");
        }
        assert_eq!(
            parse(&args("shots --niveaux --touch")).unwrap(),
            Command::Shots {
                options: args("--niveaux --touch"),
                build: true
            }
        );
        assert_eq!(
            parse(&args("web")).unwrap(),
            Command::Web { release: false }
        );
        assert_eq!(
            parse(&args("web --release")).unwrap(),
            Command::Web { release: true }
        );
        assert_eq!(parse(&args("web --watch")).unwrap(), Command::WebWatch);
        for (line, write) in [("bench-dev", false), ("bench-dev --write", true)] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::BenchDev { write },
                "{line}"
            );
        }
        assert_eq!(
            parse(&args("mobile android-libs")).unwrap(),
            Command::AndroidLibs { release: false }
        );
        assert_eq!(
            parse(&args("mobile android-libs --release")).unwrap(),
            Command::AndroidLibs { release: true }
        );
        assert_eq!(
            parse(&args("mobile android")).unwrap(),
            Command::Android { release: false }
        );
        assert_eq!(
            parse(&args("mobile android --release")).unwrap(),
            Command::Android { release: true }
        );
    }

    #[test]
    fn passes_the_net_stress_options_through() {
        for line in ["net-stress", "net-stress --real --seconds 20"] {
            let options = args(line).split_off(1);
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::NetStress { options },
                "{line}"
            );
        }
    }

    #[test]
    fn parses_the_ios_command() {
        for (line, simulator, release) in [
            ("mobile ios", false, false),
            ("mobile ios --simulator", true, false),
            ("mobile ios --release", false, true),
            ("mobile ios --simulator --release", true, true),
        ] {
            assert_eq!(
                parse(&args(line)).unwrap(),
                Command::Ios { simulator, release },
                "{line}"
            );
        }
    }

    #[test]
    fn parses_the_profile_commands() {
        let report = |span: Option<&str>, json| ProfileCommand::Report {
            file: "a.sfp".into(),
            span: span.map(String::from),
            json,
        };
        let frame = |frame| ProfileCommand::Frame {
            file: "a.sfp".into(),
            frame,
        };
        let diff = |threshold| ProfileCommand::Diff {
            before: "a.sfp".into(),
            after: "b.sfp".into(),
            threshold,
        };
        let export = |out: Option<&str>| ProfileCommand::Export {
            file: "a.sfp".into(),
            out: out.map(PathBuf::from),
        };
        let view = |other: Option<&str>, open| ProfileCommand::View {
            file: "a.sfp".into(),
            other: other.map(PathBuf::from),
            open,
        };
        for (line, command) in [
            ("view a.sfp", view(None, true)),
            ("view a.sfp --no-open", view(None, false)),
            ("view a.sfp b.sfp", view(Some("b.sfp"), true)),
            ("view a.sfp b.sfp --no-open", view(Some("b.sfp"), false)),
            ("report a.sfp", report(None, false)),
            ("report a.sfp --json", report(None, true)),
            ("report a.sfp --span image", report(Some("image"), false)),
            (
                "report a.sfp --json --span image",
                report(Some("image"), true),
            ),
            ("frame a.sfp 132", frame(FrameChoice::Number(132))),
            ("frame a.sfp pire", frame(FrameChoice::Worst)),
            ("diff a.sfp b.sfp", diff(10)),
            ("diff a.sfp b.sfp --threshold 25", diff(25)),
            ("export a.sfp", export(None)),
            ("export a.sfp --out t.json", export(Some("t.json"))),
        ] {
            assert_eq!(
                parse(&args(&format!("profile {line}"))).unwrap(),
                Command::Profile(command),
                "{line}"
            );
        }
    }

    #[test]
    fn record_options_have_defaults() {
        let defaults = RecordOptions {
            scenario: "partie".into(),
            size: "Immense".into(),
            seconds: 20,
            seed: 1,
            web: false,
            out: None,
            net: None,
            role: None,
            preset: None,
        };
        assert_eq!(
            parse(&args("profile record")).unwrap(),
            Command::Profile(ProfileCommand::Record(defaults))
        );
        let line = "profile record --web --seed 7 --seconds 10 --size petite --scenario tout --out a.sfprof";
        assert_eq!(
            parse(&args(line)).unwrap(),
            Command::Profile(ProfileCommand::Record(RecordOptions {
                scenario: "tout".into(),
                size: "petite".into(),
                seconds: 10,
                seed: 7,
                web: true,
                out: Some("a.sfprof".into()),
                net: None,
                role: None,
                preset: None,
            }))
        );
    }

    #[test]
    fn record_options_carry_the_network_and_the_role() {
        let line = "profile record --net moyen --role hote";
        let Command::Profile(ProfileCommand::Record(options)) = parse(&args(line)).unwrap() else {
            panic!("{line}");
        };
        assert_eq!(options.net.as_deref(), Some("moyen"));
        assert_eq!(options.role.as_deref(), Some("hote"));
    }

    #[test]
    fn record_options_carry_the_preset() {
        let line = "profile record --preset qualite";
        let Command::Profile(ProfileCommand::Record(options)) = parse(&args(line)).unwrap() else {
            panic!("{line}");
        };
        assert_eq!(options.preset.as_deref(), Some("qualite"));
    }

    #[test]
    fn rejects_unknown_input() {
        for line in [
            "",
            "build",
            "web --fast",
            "web --watch --release",
            "bench-dev --fast",
            "perf",
            "perf check --fast",
            "serve",
            "ci extra",
            "test --fast",
            "test --quick --quick",
            "package --release",
            "site --fast",
            "resident",
            "resident restart",
            "slot",
            "slot open",
            "slot close",
            "slot list extra",
            "mobile",
            "mobile ios-libs",
            "mobile ios --fast",
            "mobile ios --release --simulator",
            "mobile android-libs --fast",
            "mobile android --fast",
            "profile",
            "profile report",
            "profile report a --span",
            "profile report a --json --json",
            "profile frame a",
            "profile frame a douze",
            "profile diff a",
            "profile diff a b --threshold x",
            "profile export a --out",
            "profile view",
            "profile view --no-open",
            "profile view a --open",
            "profile view a b c",
            "profile record extra",
            "profile record --seconds",
            "profile record --seconds dix",
            "profile record --seed -1",
            "profile record --web --web",
            "profile record --size Petite --size Grande",
            "profile record --out --web",
            "profile record --net",
            "profile record --preset",
            "profile record --preset max",
            "profile record --preset ultra --preset ultra",
            "profile record --net bon --net bon",
            "profile record --net bon --role --web",
        ] {
            assert!(parse(&args(line)).is_err(), "{line}");
        }
    }
}
