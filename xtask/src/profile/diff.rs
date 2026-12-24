use std::collections::{BTreeMap, HashMap};

use anyhow::{Result, bail};

use super::report::{Item, Report};

const COMPARED_INFO: [(&str, &str); 3] = [
    ("scenario", "scénario"),
    ("taille", "taille"),
    ("plateforme", "plateforme"),
];
const SIGNIFICANT_NS: f64 = 50_000.0;
pub const WORK: &str = "travail par image";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub frame_mean_ns: f64,
    pub max_ns: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub before: Option<Side>,
    pub after: Option<Side>,
}

impl Row {
    pub fn change_ns(&self) -> f64 {
        let mean = |side: Option<Side>| side.map_or(0.0, |side| side.frame_mean_ns);
        mean(self.after) - mean(self.before)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diff {
    pub warnings: Vec<String>,
    pub threshold: u32,
    pub work: Row,
    pub rows: Vec<Row>,
    pub regressions: Vec<String>,
}

fn side(item: &Item) -> Side {
    Side {
        frame_mean_ns: item.frame_mean_ns,
        max_ns: item.stats.max_ns,
    }
}

fn work(report: &Report) -> Side {
    Side {
        frame_mean_ns: report.work.mean_ns,
        max_ns: report.work.max_ns,
    }
}

fn warnings(before: &Report, after: &Report) -> Vec<String> {
    let get = |report: &Report, key: &str| {
        report
            .info
            .iter()
            .find(|(known, _)| known == key)
            .map_or_else(|| "inconnu".to_string(), |(_, value)| value.clone())
    };
    COMPARED_INFO
        .iter()
        .filter_map(|&(key, name)| {
            let (old, new) = (get(before, key), get(after, key));
            (old != new).then(|| format!("attention : {name} différent, {old} puis {new}"))
        })
        .collect()
}

fn rows(before: &Report, after: &Report) -> Vec<Row> {
    let mut paths: BTreeMap<&[String], (Option<Side>, Option<Side>)> = BTreeMap::new();
    let listed = |item: &&Item| !item.idle && item.path.len() > 1;
    for item in before.items.iter().filter(listed) {
        paths.entry(&item.path).or_default().0 = Some(side(item));
    }
    for item in after.items.iter().filter(listed) {
        paths.entry(&item.path).or_default().1 = Some(side(item));
    }
    let mut keys: HashMap<&str, usize> = HashMap::new();
    for key in paths.keys().filter_map(|path| path.last()) {
        *keys.entry(key).or_default() += 1;
    }
    let mut rows: Vec<Row> = paths
        .into_iter()
        .map(|(path, (before, after))| {
            let label = match path {
                [.., parent, key] if keys.get(key.as_str()).is_some_and(|&count| count > 1) => {
                    format!("{key} (sous {parent})")
                }
                [.., key] => key.clone(),
                [] => String::new(),
            };
            Row {
                label,
                before,
                after,
            }
        })
        .collect();
    rows.sort_by(|a, b| b.change_ns().abs().total_cmp(&a.change_ns().abs()));
    rows
}

fn regressed(row: &Row, threshold: u32) -> bool {
    let Some(after) = row.after else {
        return false;
    };
    match row.before {
        Some(before) => {
            after.frame_mean_ns >= SIGNIFICANT_NS
                && after.frame_mean_ns * 100.0
                    > before.frame_mean_ns * f64::from(100u32.saturating_add(threshold))
        }
        None => after.frame_mean_ns > SIGNIFICANT_NS,
    }
}

impl Diff {
    pub fn of(before: &Report, after: &Report, threshold: u32) -> Diff {
        let work = Row {
            label: WORK.to_string(),
            before: Some(work(before)),
            after: Some(work(after)),
        };
        let rows = rows(before, after);
        let slower = work.change_ns() * 100.0
            > work.before.map_or(0.0, |side| side.frame_mean_ns) * f64::from(threshold);
        let regressions = slower
            .then(|| work.label.clone())
            .into_iter()
            .chain(
                rows.iter()
                    .filter(|row| regressed(row, threshold))
                    .map(|row| row.label.clone()),
            )
            .collect();
        Diff {
            warnings: warnings(before, after),
            threshold,
            work,
            rows,
            regressions,
        }
    }

    pub fn verdict(&self) -> Result<()> {
        if !self.regressions.is_empty() {
            bail!(
                "régression au-delà de {} % : {}",
                self.threshold,
                self.regressions.join(", ")
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sf_profile::{Recording, Timeline};

    use super::*;
    use crate::profile::sample::{Builder, Part, span};
    use crate::profile::text;

    fn recording(scenario: &str, parts: &[(&'static str, u64)]) -> Recording {
        let mut builder = Builder::new().info("scenario", scenario);
        for number in 1..=10 {
            let parts: Vec<Part> = parts
                .iter()
                .map(|&(key, duration)| span(key, duration, vec![]))
                .collect();
            builder = builder.frame(number, span("image", 10_000, parts));
        }
        builder.build()
    }

    fn compare(before: &[(&'static str, u64)], after: &[(&'static str, u64)]) -> Diff {
        let report = |parts| {
            let recording = recording("partie", parts);
            Report::of(&recording, &Timeline::of(&recording))
        };
        Diff::of(&report(before), &report(after), 10)
    }

    #[test]
    fn a_slower_span_fails_the_comparison() {
        let diff = compare(
            &[("rendu.terrain", 1_000), ("rendu.interface", 500)],
            &[("rendu.terrain", 1_500), ("rendu.interface", 500)],
        );
        assert_eq!(diff.regressions, ["rendu.terrain"]);
        assert_eq!(diff.rows[0].label, "rendu.terrain");
        assert_eq!(diff.rows[0].change_ns(), 500_000.0);
        assert_eq!(
            diff.verdict().unwrap_err().to_string(),
            "régression au-delà de 10 % : rendu.terrain"
        );
        let text = text::diff(&diff);
        assert!(text.contains("+50 %"), "{text}");
    }

    #[test]
    fn a_change_below_the_threshold_passes() {
        let diff = compare(&[("rendu.terrain", 1_000)], &[("rendu.terrain", 1_100)]);
        assert!(diff.regressions.is_empty());
        assert!(diff.verdict().is_ok());
        assert!(text::diff(&diff).contains("aucune régression au-delà de 10 %"));
    }

    #[test]
    fn a_slower_frame_fails_even_without_a_slower_span() {
        let report = |duration| {
            let recording = Builder::new()
                .frame(1, span("image", duration, vec![]))
                .build();
            Report::of(&recording, &Timeline::of(&recording))
        };
        let diff = Diff::of(&report(1_000), &report(1_200), 10);
        assert_eq!(diff.regressions, [WORK]);
    }

    #[test]
    fn a_span_missing_on_one_side_is_reported_not_dropped() {
        let diff = compare(&[("rendu.decor", 800)], &[("rendu.horizon", 800)]);
        let row = |label: &str| {
            diff.rows
                .iter()
                .find(|row| row.label == label)
                .expect("row kept")
        };
        assert_eq!(row("rendu.decor").after, None);
        assert_eq!(row("rendu.horizon").before, None);
        assert_eq!(diff.regressions, ["rendu.horizon"]);
        let text = text::diff(&diff);
        let line = text
            .lines()
            .find(|line| line.starts_with("rendu.decor"))
            .expect("line kept");
        assert_eq!(
            line.split_whitespace().collect::<Vec<_>>(),
            ["rendu.decor", "0,800", "-", "-", "0,800", "-", "-"]
        );
    }

    #[test]
    fn tiny_spans_never_fail_the_comparison() {
        let diff = compare(
            &[("rendu.terrain", 1_000), ("rendu.texte", 10)],
            &[
                ("rendu.terrain", 1_000),
                ("rendu.texte", 40),
                ("rendu.lots", 50),
            ],
        );
        assert!(diff.regressions.is_empty(), "{:?}", diff.regressions);
        assert_eq!(diff.rows.len(), 3);
    }

    #[test]
    fn different_scenarios_are_announced() {
        let report = |scenario| {
            let recording = recording(scenario, &[]);
            Report::of(&recording, &Timeline::of(&recording))
        };
        let diff = Diff::of(&report("partie"), &report("tempête"), 10);
        assert_eq!(
            diff.warnings,
            ["attention : scénario différent, partie puis tempête"]
        );
        assert!(diff.verdict().is_ok());
        assert!(text::diff(&diff).starts_with("attention : scénario"));
    }
}
