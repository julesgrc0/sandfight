use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use anyhow::{Context, Result, bail};

use crate::budget;
use crate::run::{cargo, run_step, workspace_root};
use crate::web::{self, CLEARED_VARS};

const TOLERANCE_PERCENT: u64 = 2;
const TICKS: u32 = 240;
const PREPARATION: &str = "preparation";
const PREPARATION_SOURCE: &str = "partie";
const SCENARIOS: [&str; 6] = [
    "explosions",
    "deluge",
    "reactions",
    "avions",
    "partie",
    "tout",
];
const TUNABLES: &str = "glibc.cpu.hwcaps=-AVX2,-AVX512F,-AVX512VL,-ERMS,-FSRM,-BMI2";
const VALGRIND: [&str; 3] = [
    "--tool=cachegrind",
    "--cache-sim=no",
    "--cachegrind-out-file=/dev/null",
];

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Under,
    Within,
    Over,
}

#[derive(Default)]
struct Judgement {
    over: Vec<String>,
    under: Vec<String>,
}

fn instruction_count(output: &str) -> Result<u64> {
    output
        .lines()
        .find_map(|line| {
            let mut words = line.split_whitespace().skip(1);
            match (words.next(), words.next(), words.next()) {
                (Some("I"), Some("refs:"), Some(count)) => count.replace(',', "").parse().ok(),
                _ => None,
            }
        })
        .with_context(|| format!("compte d'instructions introuvable dans :\n{output}"))
}

fn compare(count: u64, budget: u64) -> Verdict {
    let scaled = u128::from(count) * 100;
    let budget = u128::from(budget);
    if scaled > budget * u128::from(100 + TOLERANCE_PERCENT) {
        Verdict::Over
    } else if scaled < budget * u128::from(100 - TOLERANCE_PERCENT) {
        Verdict::Under
    } else {
        Verdict::Within
    }
}

fn gap(count: u64, budget: u64) -> String {
    let percent = (count as f64 - budget as f64) * 100.0 / budget as f64;
    format!("{percent:+.1} %").replace('.', ",")
}

fn judge(counts: &[(&str, u64)], budgets: &BTreeMap<String, u64>) -> Judgement {
    let mut judgement = Judgement::default();
    for &(name, count) in counts {
        let Some(&budget) = budgets.get(name) else {
            judgement
                .over
                .push(format!("{name} : {count} instructions, aucun budget"));
            continue;
        };
        let line = format!(
            "{name} : {count} instructions, budget {budget} ({})",
            gap(count, budget)
        );
        match compare(count, budget) {
            Verdict::Over => judgement.over.push(line),
            Verdict::Under => judgement.under.push(format!(
                "{line} : baisser le budget avec cargo xtask perf check --update"
            )),
            Verdict::Within => {}
        }
    }
    judgement
}

fn with_instructions(text: &str, counts: &[(&str, u64)]) -> Result<String> {
    let mut budgets: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).context("budget illisible")?;
    let instructions: serde_json::Map<String, serde_json::Value> = counts
        .iter()
        .map(|&(name, count)| (name.to_string(), count.into()))
        .collect();
    budgets.insert("instructions".to_string(), instructions.into());
    Ok(serde_json::to_string_pretty(&budgets)? + "\n")
}

fn ticks_cost(all_ticks: u64, one_tick: u64) -> Result<u64> {
    all_ticks.checked_sub(one_tick).with_context(|| {
        format!("{TICKS} ticks comptent {all_ticks} instructions, moins que 1 tick ({one_tick})")
    })
}

fn runs() -> Vec<(&'static str, u32)> {
    SCENARIOS
        .iter()
        .flat_map(|&name| [(name, TICKS), (name, 1)])
        .collect()
}

fn arguments(scenario: &str, ticks: u32) -> Vec<String> {
    let ticks = ticks.to_string();
    [
        "--size",
        "Moyenne",
        "--scenario",
        scenario,
        "--ticks",
        &ticks,
        "--repeat",
        "1",
    ]
    .map(String::from)
    .into()
}

fn build_command() -> Command {
    let mut command = cargo();
    for name in CLEARED_VARS {
        command.env_remove(name);
    }
    command
        .env("CARGO_INCREMENTAL", "0")
        .args(["build", "--release", "-p", "sf-stress"]);
    command
}

fn require_valgrind() -> Result<()> {
    let available = Command::new("valgrind")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !available {
        bail!(
            "valgrind est introuvable : installez-le (sudo apt-get install valgrind, Linux seulement) pour compter les instructions"
        );
    }
    Ok(())
}

fn binary() -> PathBuf {
    let root = workspace_root();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), |folder| root.join(folder));
    target.join("release").join("sf-stress")
}

fn measure(binary: &PathBuf, scenario: &str, ticks: u32) -> Result<u64> {
    let output = Command::new("valgrind")
        .args(VALGRIND)
        .arg(binary)
        .args(arguments(scenario, ticks))
        .env("GLIBC_TUNABLES", TUNABLES)
        .output()
        .context("impossible de lancer valgrind")?;
    let report = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        bail!(
            "échec : {scenario} sur {ticks} ticks ({})\n{report}",
            output.status
        );
    }
    instruction_count(&report)
}

fn measure_all(binary: &PathBuf) -> Result<BTreeMap<(&'static str, u32), u64>> {
    let runs = runs();
    let next = AtomicUsize::new(0);
    let workers = thread::available_parallelism().map_or(1, |cores| cores.get());
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers.min(runs.len()))
            .map(|_| {
                scope.spawn(|| {
                    let mut measured = Vec::new();
                    while let Some(&(name, ticks)) = runs.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        measured.push(((name, ticks), measure(binary, name, ticks)?));
                    }
                    anyhow::Ok(measured)
                })
            })
            .collect();
        let mut counts = BTreeMap::new();
        for handle in handles {
            counts.extend(handle.join().expect("aucun fil n'a paniqué")?);
        }
        Ok(counts)
    })
}

fn count_instructions() -> Result<Vec<(&'static str, u64)>> {
    require_valgrind()?;
    run_step(&mut build_command(), "build sf-stress")?;
    println!("==> instructions de {TICKS} ticks, carte Moyenne, graine 1");
    let measured = measure_all(&binary())?;
    let mut counts = vec![(PREPARATION, measured[&(PREPARATION_SOURCE, 1)])];
    for name in SCENARIOS {
        counts.push((
            name,
            ticks_cost(measured[&(name, TICKS)], measured[&(name, 1)])?,
        ));
    }
    for (name, count) in &counts {
        println!("{name:<11} {count:>14}");
    }
    Ok(counts)
}

fn instructions(update: bool) -> Result<()> {
    let counts = count_instructions()?;
    let path = workspace_root().join(budget::BUDGETS_FILE);
    if update {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("lecture de {}", path.display()))?;
        std::fs::write(&path, with_instructions(&text, &counts)?)
            .with_context(|| format!("écriture de {}", path.display()))?;
        println!(
            "budgets d'instructions écrits dans {}",
            budget::BUDGETS_FILE
        );
        return Ok(());
    }
    let judgement = judge(&counts, &budget::read(&path)?.instructions);
    for line in &judgement.under {
        println!("{line}");
    }
    if !judgement.over.is_empty() {
        bail!(
            "budget d'instructions dépassé (tolérance {TOLERANCE_PERCENT} %) :\n{}\nréduire le coût ou relever le budget avec cargo xtask perf check --update",
            judgement.over.join("\n")
        );
    }
    println!("instructions : dans les budgets");
    Ok(())
}

fn web_size() -> Result<()> {
    let dist = workspace_root().join("target").join("web-dist");
    if !dist.is_dir() {
        println!(
            "web : taille non vérifiée, {} n'existe pas (cargo xtask web --release)",
            dist.display()
        );
        return Ok(());
    }
    web::check_budget(&dist)
}

pub fn check(update: bool) -> Result<()> {
    let counted = instructions(update);
    let sized = web_size();
    println!(
        "ailleurs : draw calls par bun run test:draws (dans web/), réseau par le test stress de sf-session"
    );
    match (counted, sized) {
        (Err(counted), Err(sized)) => bail!("{counted:#}\n{sized:#}"),
        (counted, sized) => counted.and(sized),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budgets(entries: &[(&str, u64)]) -> BTreeMap<String, u64> {
        entries
            .iter()
            .map(|(name, count)| (name.to_string(), *count))
            .collect()
    }

    #[test]
    fn reads_the_instruction_count_from_the_valgrind_output() {
        let output = "==12== Cachegrind, a high-precision tracing profiler\n==12== \n==12== I   refs:      3,664,512,007\n";
        assert_eq!(instruction_count(output).unwrap(), 3_664_512_007);
        assert_eq!(instruction_count("==7== I refs: 912\n").unwrap(), 912);
    }

    #[test]
    fn an_output_without_a_count_is_refused() {
        assert!(instruction_count("==12== Cachegrind\n").is_err());
        assert!(instruction_count("==12== I   refs:      beaucoup\n").is_err());
    }

    #[test]
    fn a_count_is_compared_with_two_percent_of_tolerance() {
        for (count, verdict) in [
            (979, Verdict::Under),
            (980, Verdict::Within),
            (1_000, Verdict::Within),
            (1_020, Verdict::Within),
            (1_021, Verdict::Over),
        ] {
            assert_eq!(compare(count, 1_000), verdict, "{count}");
        }
    }

    #[test]
    fn an_exceeded_budget_names_the_scenario_count_budget_and_gap() {
        let report = judge(
            &[("preparation", 1_000), ("deluge", 1_050)],
            &budgets(&[("preparation", 1_000), ("deluge", 1_000)]),
        );
        assert_eq!(
            report.over,
            ["deluge : 1050 instructions, budget 1000 (+5,0 %)"]
        );
        assert!(report.under.is_empty());
    }

    #[test]
    fn a_count_well_under_its_budget_invites_to_lower_it_without_failing() {
        let report = judge(&[("avions", 900)], &budgets(&[("avions", 1_000)]));
        assert!(report.over.is_empty());
        assert_eq!(
            report.under,
            [
                "avions : 900 instructions, budget 1000 (-10,0 %) : baisser le budget avec cargo xtask perf check --update"
            ]
        );
    }

    #[test]
    fn a_scenario_without_a_budget_fails() {
        let report = judge(&[("tout", 5)], &budgets(&[]));
        assert_eq!(report.over, ["tout : 5 instructions, aucun budget"]);
    }

    #[test]
    fn rewriting_the_counts_keeps_the_other_budgets() {
        let text = "{\n  \"web_gzip_bytes\": 970698,\n  \"instructions\": { \"ancien\": 1 }\n}\n";
        let written = with_instructions(text, &[("preparation", 12), ("deluge", 34)]).unwrap();
        assert!(written.ends_with("}\n"));
        let value: serde_json::Value = serde_json::from_str(&written).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "web_gzip_bytes": 970698,
                "instructions": { "preparation": 12, "deluge": 34 }
            })
        );
    }

    #[test]
    fn the_versioned_budgets_cover_every_scenario() {
        let budgets = budget::read(&workspace_root().join(budget::BUDGETS_FILE)).unwrap();
        for name in SCENARIOS.iter().chain([&PREPARATION]) {
            assert!(budgets.instructions.contains_key(*name), "{name}");
        }
        assert_eq!(budgets.instructions.len(), SCENARIOS.len() + 1);
    }

    #[test]
    fn a_scenario_costs_its_ticks_without_its_preparation() {
        assert_eq!(ticks_cost(441, 401).unwrap(), 40);
        assert!(ticks_cost(400, 401).is_err());
    }

    #[test]
    fn each_scenario_runs_with_one_tick_and_with_all_of_them() {
        let runs = runs();
        assert_eq!(runs.len(), 12);
        for name in SCENARIOS {
            assert!(runs.contains(&(name, 1)), "{name}");
            assert!(runs.contains(&(name, TICKS)), "{name}");
        }
        assert_eq!(
            arguments("deluge", 240),
            [
                "--size",
                "Moyenne",
                "--scenario",
                "deluge",
                "--ticks",
                "240",
                "--repeat",
                "1"
            ]
        );
    }

    #[test]
    fn the_build_is_never_incremental() {
        let command = build_command();
        assert!(command.get_envs().any(|(key, value)| {
            key == "CARGO_INCREMENTAL" && value.is_some_and(|value| value == "0")
        }));
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["build", "--release", "-p", "sf-stress"]
        );
    }
}
