use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::pipeline::{self, Desk};
use crate::run::{cargo, workspace_root};
use crate::slot;
use crate::state::{self, Request, State};
use crate::suite::seconds_text;
use crate::web::find_emsdk;

const BRANCH: &str = "bench-dev";
const PERF_FILE: &str = "docs/PERF.md";
const TABLE_HEADER: &str =
    "| Situation | Avant | De l'enregistrement au verdict | De la commande au verdict | Commande |";
const NOT_MEASURED: &str = "non mesuré";
const ABSENT: &str = "-";
const LONGEST_WAIT: Duration = Duration::from_secs(180);
const WAIT_POLL: Duration = Duration::from_millis(100);
const PREPARED: (&str, &str) = (
    "espace de travail déjà préparé",
    "cargo xtask slot open <branche>",
);

type Marker = (&'static str, &'static str);

const APP: Marker = (
    "crates/sf-app/src/app/battle_frame/mod.rs",
    "fn battle_frame(",
);
const SIM: Marker = ("crates/sf-sim/src/step/mod.rs", "fn visit(");
const GAME: Marker = ("crates/sf-game/src/game.rs", "pub fn step(&mut self");

#[derive(Clone, Copy)]
enum Second {
    Measured,
    Same,
    Absent,
}

struct Loop {
    situation: &'static str,
    edit: Option<Marker>,
    primed: bool,
    passes: usize,
    args: &'static [&'static str],
    second: Second,
}

const LOOPS: [Loop; 7] = [
    Loop {
        situation: "`sf-app` modifiée, tous les tests touchés",
        edit: Some(APP),
        primed: false,
        passes: 3,
        args: &["test"],
        second: Second::Measured,
    },
    Loop {
        situation: "`sf-sim` modifiée, tests rapides",
        edit: Some(SIM),
        primed: false,
        passes: 3,
        args: &["test", "--quick"],
        second: Second::Measured,
    },
    Loop {
        situation: "`sf-game` modifiée, tests rapides",
        edit: Some(GAME),
        primed: false,
        passes: 3,
        args: &["test", "--quick"],
        second: Second::Measured,
    },
    Loop {
        situation: "`sf-game` modifiée, tous les tests",
        edit: Some(GAME),
        primed: false,
        passes: 3,
        args: &["test"],
        second: Second::Measured,
    },
    Loop {
        situation: "rien de modifié",
        edit: None,
        primed: true,
        passes: 3,
        args: &["test"],
        second: Second::Same,
    },
    Loop {
        situation: "suite complète, déjà compilée",
        edit: None,
        primed: false,
        passes: 1,
        args: &["test", "--no-cache"],
        second: Second::Absent,
    },
    Loop {
        situation: "CI locale, `sf-app` modifiée",
        edit: Some(APP),
        primed: true,
        passes: 1,
        args: &["ci"],
        second: Second::Measured,
    },
];

const WEB: Loop = Loop {
    situation: "version web, `sf-app` modifiée",
    edit: Some(APP),
    primed: false,
    passes: 3,
    args: &["web"],
    second: Second::Absent,
};

struct Measure {
    situation: &'static str,
    saved: Option<String>,
    asked: Option<String>,
    command: String,
}

pub struct Cells {
    pub situation: String,
    pub saved: Option<String>,
    pub asked: Option<String>,
}

pub fn edited(source: &str, marker: &str, nonce: u32) -> Result<String> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let found: Vec<usize> = (0..lines.len())
        .filter(|&index| lines[index].contains(marker))
        .collect();
    let &[at] = found.as_slice() else {
        bail!("repère {marker} trouvé {} fois au lieu d'une", found.len());
    };
    let line = lines[at];
    if !line.trim_end().ends_with('{') {
        bail!("la ligne du repère {marker} ne finit pas par {{");
    }
    let indent = &line[..line.len() - line.trim_start().len()];
    Ok(format!(
        "{}{indent}    std::hint::black_box({nonce}u32);\n{}",
        lines[..=at].concat(),
        lines[at + 1..].concat()
    ))
}

pub fn update_table(markdown: &str, results: &[Cells]) -> Result<String> {
    let mut lines: Vec<String> = markdown.split_inclusive('\n').map(String::from).collect();
    let header = lines
        .iter()
        .position(|line| line.trim_end() == TABLE_HEADER)
        .with_context(|| format!("tableau introuvable : {TABLE_HEADER}"))?;
    let end = lines[header..]
        .iter()
        .position(|line| !line.starts_with('|'))
        .map_or(lines.len(), |length| header + length);
    for result in results {
        let situation = result.situation.as_str();
        let row = lines[header + 1..end]
            .iter_mut()
            .find(|line| line.split('|').nth(1).map(str::trim) == Some(situation))
            .with_context(|| format!("situation absente du tableau : {situation}"))?;
        let mut cells: Vec<String> = row.split('|').map(String::from).collect();
        if cells.len() < 7 {
            bail!("ligne incomplète : {situation}");
        }
        for (column, value) in [(3, &result.saved), (4, &result.asked)] {
            if let Some(value) = value {
                cells[column] = format!(" {value} ");
            }
        }
        *row = cells.join("|");
    }
    Ok(lines.concat())
}

fn cell_time(seconds: f64) -> String {
    if seconds < 1.0 {
        format!("{seconds:.2} s").replace('.', ",")
    } else {
        seconds_text(seconds)
    }
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn launch(slot: &Path, args: &[&str]) -> Result<()> {
    let label = format!("cargo xtask {}", args.join(" "));
    let output = cargo()
        .current_dir(slot)
        .arg("xtask")
        .args(args)
        .output()
        .with_context(|| format!("impossible de lancer : {label}"))?;
    if !output.status.success() {
        bail!(
            "échec : {label} ({})\n{}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(())
}

fn timed(slot: &Path, args: &[&str]) -> Result<f64> {
    let start = Instant::now();
    launch(slot, args)?;
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "==> cargo xtask {} : ok en {}",
        args.join(" "),
        seconds_text(seconds)
    );
    Ok(seconds)
}

fn await_verdict(desk: &Desk, tree: u64, longest: Duration) -> Result<()> {
    let start = Instant::now();
    while !State::load(&desk.folder()).answers(tree, desk.setting, Request::Ci) {
        if start.elapsed() >= longest {
            bail!(
                "échec : le résident de {} n'a pas fini en {}",
                desk.root.display(),
                seconds_text(longest.as_secs_f64())
            );
        }
        thread::sleep(WAIT_POLL);
    }
    Ok(())
}

fn wait_for_resident(slot: &Path) -> Result<()> {
    launch(slot, &["resident", "start"])?;
    let desk = Desk {
        root: slot.to_path_buf(),
        setting: state::setting(slot),
    };
    await_verdict(&desk, pipeline::settled(slot)?.fingerprint(), LONGEST_WAIT)
}

struct Edit {
    path: PathBuf,
    original: String,
    marker: &'static str,
}

impl Edit {
    fn read(slot: &Path, (file, marker): Marker) -> Result<Edit> {
        let path = slot.join(file);
        let original =
            fs::read_to_string(&path).with_context(|| format!("lecture de {}", path.display()))?;
        Ok(Edit {
            path,
            original,
            marker,
        })
    }

    fn save(&self, nonce: &mut u32) -> Result<()> {
        *nonce = nonce.wrapping_add(1);
        fs::write(&self.path, edited(&self.original, self.marker, *nonce)?)
            .with_context(|| format!("écriture de {}", self.path.display()))
    }

    fn restore(&self) -> Result<()> {
        fs::write(&self.path, &self.original)
            .with_context(|| format!("remise en état de {}", self.path.display()))
    }
}

fn passes(
    slot: &Path,
    repeated: &Loop,
    edit: Option<&Edit>,
    nonce: &mut u32,
) -> Result<(Vec<f64>, Vec<f64>)> {
    let mut saved = Vec::new();
    let mut asked = Vec::new();
    for _ in 0..repeated.passes {
        wait_for_resident(slot)?;
        if let Some(edit) = edit {
            edit.save(nonce)?;
        }
        saved.push(timed(slot, repeated.args)?);
        if let (Second::Measured, Some(edit)) = (repeated.second, edit) {
            wait_for_resident(slot)?;
            edit.save(nonce)?;
            wait_for_resident(slot)?;
            asked.push(timed(slot, repeated.args)?);
        }
    }
    Ok((saved, asked))
}

fn measure_loop(slot: &Path, repeated: &Loop, nonce: &mut u32) -> Result<Measure> {
    println!("{}", repeated.situation);
    if repeated.primed {
        timed(slot, repeated.args)?;
    }
    let edit = repeated
        .edit
        .map(|marker| Edit::read(slot, marker))
        .transpose()?;
    let outcome = passes(slot, repeated, edit.as_ref(), nonce);
    if let Some(edit) = &edit {
        edit.restore()?;
    }
    let (mut saved, mut asked) = outcome?;
    let saved = cell_time(median(&mut saved));
    let asked = match repeated.second {
        Second::Measured => cell_time(median(&mut asked)),
        Second::Same => saved.clone(),
        Second::Absent => ABSENT.to_string(),
    };
    Ok(Measure {
        situation: repeated.situation,
        saved: Some(saved),
        asked: Some(asked),
        command: format!("cargo xtask {}", repeated.args.join(" ")),
    })
}

fn measure(slot: &Path, opened: f64) -> Result<Vec<Measure>> {
    let web = find_emsdk().is_ok();
    println!("échauffement dans {}", slot.display());
    timed(slot, &["test"])?;
    if web {
        timed(slot, &["web"])?;
    }
    let mut nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    let mut measures = Vec::new();
    for repeated in &LOOPS {
        measures.push(measure_loop(slot, repeated, &mut nonce)?);
    }
    measures.push(Measure {
        situation: PREPARED.0,
        saved: Some(cell_time(opened)),
        asked: Some(ABSENT.to_string()),
        command: PREPARED.1.to_string(),
    });
    measures.push(if web {
        measure_loop(slot, &WEB, &mut nonce)?
    } else {
        Measure {
            situation: WEB.situation,
            saved: None,
            asked: None,
            command: "cargo xtask web".to_string(),
        }
    });
    Ok(measures)
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    slot::read(slot::git(root).args(args))
}

fn release(root: &Path) -> Result<()> {
    slot::close(root, BRANCH)?;
    git(root, &["branch", "-D", BRANCH])?;
    Ok(())
}

fn replay(root: &Path) -> Result<Vec<Measure>> {
    let reference = format!("refs/heads/{BRANCH}");
    if !git(root, &["for-each-ref", &reference])?.is_empty() {
        bail!(
            "la branche {BRANCH} existe déjà, sans doute après un passage interrompu : lancer git restore . dans son emplacement (voir cargo xtask slot list), puis cargo xtask slot close {BRANCH} et git branch -D {BRANCH}"
        );
    }
    let start = Instant::now();
    let slot = slot::open(root, BRANCH, "HEAD")?;
    let outcome = measure(&slot, start.elapsed().as_secs_f64());
    let stopped = launch(&slot, &["resident", "stop"]);
    let closed = release(root);
    let released = stopped.and(closed);
    match (outcome, released) {
        (Ok(measures), Ok(())) => Ok(measures),
        (Ok(_), Err(error)) => Err(error),
        (Err(error), released) => {
            if let Err(second) = released {
                eprintln!("{second:#}");
            }
            Err(error)
        }
    }
}

fn record(root: &Path, measures: &[Measure]) -> Result<()> {
    let path = root.join(PERF_FILE);
    let markdown =
        fs::read_to_string(&path).with_context(|| format!("lecture de {}", path.display()))?;
    let results: Vec<Cells> = measures
        .iter()
        .map(|measure| Cells {
            situation: measure.situation.to_string(),
            saved: measure.saved.clone(),
            asked: measure.asked.clone(),
        })
        .collect();
    fs::write(&path, update_table(&markdown, &results)?)
        .with_context(|| format!("écriture de {}", path.display()))?;
    println!("{PERF_FILE} : temps mis à jour");
    Ok(())
}

pub fn run(write: bool) -> Result<()> {
    let root = workspace_root();
    let measures = replay(&root)?;
    let cores = std::thread::available_parallelism()?;
    println!(
        "\n{} {}, {cores} coeurs\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!(
        "| Situation | De l'enregistrement au verdict | De la commande au verdict | Commande |"
    );
    println!("| --- | --- | --- | --- |");
    for measure in &measures {
        println!(
            "| {} | {} | {} | `{}` |",
            measure.situation,
            measure.saved.as_deref().unwrap_or(NOT_MEASURED),
            measure.asked.as_deref().unwrap_or(NOT_MEASURED),
            measure.command
        );
    }
    if write {
        record(&root, &measures)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Outcome;

    #[test]
    fn the_real_performance_report_accepts_every_measured_loop() {
        let markdown = fs::read_to_string(workspace_root().join(PERF_FILE)).unwrap();
        let results: Vec<Cells> = LOOPS
            .iter()
            .chain([&WEB])
            .map(|measured| Cells {
                situation: measured.situation.to_string(),
                saved: Some("9,9 s".to_string()),
                asked: Some("8,8 s".to_string()),
            })
            .collect();
        let rewritten = update_table(&markdown, &results).unwrap();
        assert!(rewritten.contains("| 9,9 s | 8,8 s |"));
        assert_eq!(rewritten.lines().count(), markdown.lines().count());
    }

    #[test]
    fn every_marker_is_in_the_sources() {
        for (path, marker) in [APP, SIM, GAME] {
            let source = fs::read_to_string(workspace_root().join(path))
                .unwrap_or_else(|error| panic!("{path} : {error}"));
            if let Err(error) = edited(&source, marker, 0) {
                panic!("{path} : {error}");
            }
        }
    }

    const PERF: &str = "### Boucles de développement

Machine virtuelle Linux 4 coeurs.

| Situation | Avant | De l'enregistrement au verdict | De la commande au verdict | Commande |
| --- | --- | --- | --- | --- |
| `sf-app` modifiée, tous les tests touchés | 210 s | 6,3 s | 5,1 s | `cargo xtask test` |
| rien de modifié | 204 s | 1,3 s | 1,2 s | `cargo xtask test` |
| espace de travail neuf, à compiler | 362 s | 139 s | - | `cargo xtask slot refresh` |

- Quand rien n'a changé, la seconde restante vient des tests de `xtask`.

| Contrôle | Avant | Après | Quand, désormais |
| --- | --- | --- | --- |
| rien de modifié | 370 s | 216 s | chaque poussée |
";

    fn result(situation: &str, saved: Option<&str>, asked: Option<&str>) -> Cells {
        Cells {
            situation: situation.to_string(),
            saved: saved.map(String::from),
            asked: asked.map(String::from),
        }
    }

    #[test]
    fn an_edit_changes_only_the_line_after_the_marker() {
        let source = "impl A {\n    fn visit(&mut self) {\n        step();\n    }\n}\n";
        assert_eq!(
            edited(source, "fn visit(", 7).unwrap(),
            "impl A {\n    fn visit(&mut self) {\n        std::hint::black_box(7u32);\n        step();\n    }\n}\n"
        );
        assert_eq!(
            edited("fn visit() {\n}\n", "fn visit(", 8).unwrap(),
            "fn visit() {\n    std::hint::black_box(8u32);\n}\n"
        );
    }

    #[test]
    fn a_missing_or_double_marker_is_refused() {
        for source in [
            "fn other() {\n}\n",
            "fn visit() {\n}\nfn visit(x: u8) {\n}\n",
            "fn visit(\n    x: u8,\n) {\n}\n",
        ] {
            assert!(edited(source, "fn visit(", 1).is_err(), "{source}");
        }
    }

    #[test]
    fn the_table_keeps_everything_but_the_measured_cells() {
        let results = [
            result("rien de modifié", Some("0,9 s"), Some("0,8 s")),
            result(
                "`sf-app` modifiée, tous les tests touchés",
                Some("7,0 s"),
                Some("-"),
            ),
        ];
        assert_eq!(
            update_table(PERF, &results).unwrap(),
            PERF.replace("| 6,3 s | 5,1 s |", "| 7,0 s | - |")
                .replace("| 1,3 s | 1,2 s |", "| 0,9 s | 0,8 s |")
        );
    }

    #[test]
    fn an_absent_value_leaves_its_cell_as_it_is() {
        let results = [result("rien de modifié", None, Some("0,8 s"))];
        assert_eq!(
            update_table(PERF, &results).unwrap(),
            PERF.replace("| 1,2 s |", "| 0,8 s |")
        );
        let nothing = [result("rien de modifié", None, None)];
        assert_eq!(update_table(PERF, &nothing).unwrap(), PERF);
    }

    #[test]
    fn an_unknown_situation_is_refused() {
        let results = [result("version web", Some("1,0 s"), None)];
        let error = update_table(PERF, &results).unwrap_err();
        assert!(error.to_string().contains("version web"));
        assert!(update_table("aucun tableau\n", &[]).is_err());
    }

    #[test]
    fn the_wait_ends_when_the_resident_has_every_stage_of_the_tree() {
        let root = crate::test_dir("xtask-bench-wait");
        let _ = fs::remove_dir_all(&root);
        let desk = Desk {
            root: root.clone(),
            setting: 2,
        };
        let verdict = || Outcome {
            green: true,
            report: String::new(),
            seconds: 0.0,
            unsaved: false,
        };
        for &stage in Request::Ci.stages() {
            assert!(await_verdict(&desk, 1, Duration::ZERO).is_err());
            State::record(&desk.folder(), 1, 2, stage, verdict()).unwrap();
        }
        await_verdict(&desk, 1, Duration::ZERO).unwrap();
        assert!(await_verdict(&desk, 3, Duration::ZERO).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_duration_under_a_second_keeps_two_decimals() {
        assert_eq!(cell_time(0.066), "0,07 s");
        assert_eq!(cell_time(0.5), "0,50 s");
        assert_eq!(cell_time(1.0), "1,0 s");
        assert_eq!(cell_time(13.64), "13,6 s");
    }

    #[test]
    fn the_median_of_three_passes_is_kept() {
        assert_eq!(median(&mut [9.0, 2.0, 4.0]), 4.0);
        assert_eq!(median(&mut [5.0]), 5.0);
    }
}
