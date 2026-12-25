use std::fs;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::run::{cargo, workspace_root};
use crate::slot;
use crate::suite::seconds_text;
use crate::web::find_emsdk;

const BRANCH: &str = "bench-dev";
const PERF_FILE: &str = "docs/PERF.md";
const TABLE_HEADER: &str = "| Situation | Avant | Après | Commande |";
const NOT_MEASURED: &str = "non mesuré";
const PREPARED: (&str, &str) = (
    "espace de travail déjà préparé",
    "cargo xtask slot open <branche>",
);

type Marker = (&'static str, &'static str);

const APP: Marker = ("crates/sf-app/src/app.rs", "fn battle_frame(");
const SIM: Marker = ("crates/sf-sim/src/step/mod.rs", "fn visit(");
const GAME: Marker = ("crates/sf-game/src/game.rs", "pub fn step(&mut self");

struct Loop {
    situation: &'static str,
    edit: Option<Marker>,
    primed: bool,
    passes: usize,
    args: &'static [&'static str],
}

const LOOPS: [Loop; 6] = [
    Loop {
        situation: "`sf-app` modifiée, tous les tests touchés",
        edit: Some(APP),
        primed: false,
        passes: 3,
        args: &["test"],
    },
    Loop {
        situation: "`sf-sim` modifiée, tests rapides",
        edit: Some(SIM),
        primed: false,
        passes: 3,
        args: &["test", "--quick"],
    },
    Loop {
        situation: "`sf-game` modifiée, tests rapides",
        edit: Some(GAME),
        primed: false,
        passes: 3,
        args: &["test", "--quick"],
    },
    Loop {
        situation: "rien de modifié",
        edit: None,
        primed: true,
        passes: 1,
        args: &["test"],
    },
    Loop {
        situation: "suite complète, déjà compilée",
        edit: None,
        primed: false,
        passes: 1,
        args: &["test", "--no-cache"],
    },
    Loop {
        situation: "CI locale, `sf-app` modifiée",
        edit: Some(APP),
        primed: true,
        passes: 1,
        args: &["ci"],
    },
];

const WEB: Loop = Loop {
    situation: "version web, `sf-app` modifiée",
    edit: Some(APP),
    primed: false,
    passes: 3,
    args: &["web"],
};

struct Measure {
    situation: &'static str,
    value: String,
    command: String,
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

pub fn update_table(markdown: &str, results: &[(String, String)]) -> Result<String> {
    let mut lines: Vec<String> = markdown.split_inclusive('\n').map(String::from).collect();
    let header = lines
        .iter()
        .position(|line| line.trim_end() == TABLE_HEADER)
        .with_context(|| format!("tableau introuvable : {TABLE_HEADER}"))?;
    let end = lines[header..]
        .iter()
        .position(|line| !line.starts_with('|'))
        .map_or(lines.len(), |length| header + length);
    for (situation, value) in results {
        let row = lines[header + 1..end]
            .iter_mut()
            .find(|line| line.split('|').nth(1).map(str::trim) == Some(situation.as_str()))
            .with_context(|| format!("situation absente du tableau : {situation}"))?;
        let cell = format!(" {value} ");
        let mut cells: Vec<&str> = row.split('|').collect();
        let after = cells
            .get_mut(3)
            .with_context(|| format!("ligne incomplète : {situation}"))?;
        *after = &cell;
        let updated = cells.join("|");
        *row = updated;
    }
    Ok(lines.concat())
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn timed(slot: &Path, args: &[&str]) -> Result<f64> {
    let label = format!("cargo xtask {}", args.join(" "));
    let start = Instant::now();
    let output = cargo()
        .current_dir(slot)
        .env("SANDFIGHT_RESIDENT", "non")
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
    let seconds = start.elapsed().as_secs_f64();
    println!("==> {label} : ok en {}", seconds_text(seconds));
    Ok(seconds)
}

fn measure_loop(slot: &Path, repeated: &Loop, nonce: &mut u32) -> Result<Measure> {
    println!("{}", repeated.situation);
    if repeated.primed {
        timed(slot, repeated.args)?;
    }
    let edit = repeated
        .edit
        .map(|(file, marker)| {
            let path = slot.join(file);
            let original = fs::read_to_string(&path)
                .with_context(|| format!("lecture de {}", path.display()))?;
            anyhow::Ok((path, original, marker))
        })
        .transpose()?;
    let outcome: Result<Vec<f64>> = (0..repeated.passes)
        .map(|_| {
            if let Some((path, original, marker)) = &edit {
                *nonce = nonce.wrapping_add(1);
                fs::write(path, edited(original, marker, *nonce)?)
                    .with_context(|| format!("écriture de {}", path.display()))?;
            }
            timed(slot, repeated.args)
        })
        .collect();
    if let Some((path, original, _)) = &edit {
        fs::write(path, original)
            .with_context(|| format!("remise en état de {}", path.display()))?;
    }
    let mut seconds = outcome?;
    Ok(Measure {
        situation: repeated.situation,
        value: seconds_text(median(&mut seconds)),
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
        value: seconds_text(opened),
        command: PREPARED.1.to_string(),
    });
    measures.push(if web {
        measure_loop(slot, &WEB, &mut nonce)?
    } else {
        Measure {
            situation: WEB.situation,
            value: NOT_MEASURED.to_string(),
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
    let released = release(root);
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
    let results: Vec<(String, String)> = measures
        .iter()
        .filter(|measure| measure.value != NOT_MEASURED)
        .map(|measure| (measure.situation.to_string(), measure.value.clone()))
        .collect();
    fs::write(&path, update_table(&markdown, &results)?)
        .with_context(|| format!("écriture de {}", path.display()))?;
    println!("{PERF_FILE} : colonne Après mise à jour");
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
    println!("| Situation | Mesure | Commande |");
    println!("| --- | --- | --- |");
    for measure in &measures {
        println!(
            "| {} | {} | `{}` |",
            measure.situation, measure.value, measure.command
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

    const PERF: &str = "### Boucles de développement

Machine virtuelle Linux 4 coeurs.

| Situation | Avant | Après | Commande |
| --- | --- | --- | --- |
| `sf-app` modifiée, tous les tests touchés | 210 s | 6,3 s | `cargo xtask test` |
| rien de modifié | 204 s | 1,3 s | `cargo xtask test` |
| espace de travail neuf, à compiler | 362 s | 139 s | `cargo xtask slot refresh` |

- Quand rien n'a changé, la seconde restante vient des tests de `xtask`.

| Contrôle | Avant | Après | Quand, désormais |
| --- | --- | --- | --- |
| rien de modifié | 370 s | 216 s | chaque poussée |
";

    fn result(situation: &str, value: &str) -> (String, String) {
        (situation.to_string(), value.to_string())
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
            result("rien de modifié", "0,9 s"),
            result("`sf-app` modifiée, tous les tests touchés", "7,0 s"),
        ];
        assert_eq!(
            update_table(PERF, &results).unwrap(),
            PERF.replace("| 6,3 s |", "| 7,0 s |")
                .replace("| 1,3 s |", "| 0,9 s |")
        );
    }

    #[test]
    fn an_unknown_situation_is_refused() {
        let error = update_table(PERF, &[result("version web", "1,0 s")]).unwrap_err();
        assert!(error.to_string().contains("version web"));
        assert!(update_table("aucun tableau\n", &[]).is_err());
    }

    #[test]
    fn the_median_of_three_passes_is_kept() {
        assert_eq!(median(&mut [9.0, 2.0, 4.0]), 4.0);
        assert_eq!(median(&mut [5.0]), 5.0);
    }
}
