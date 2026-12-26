use std::collections::HashSet;

use super::diff::{Diff, Row, Side};
use super::report::{
    Class, Counter, CounterValue, Finding, FrameView, Gesture, Item, PathDetail, Reason, Report,
    SpanDetail,
};

const MAX_LINES: usize = 100;
const BAR_WIDTH: usize = 40;
const MICROSECONDS_FROM_NS: f64 = 10_000.0;
const FOLD_SHARE: f64 = 0.005;
const FOLD_MAX_NS: u64 = 1_000_000;
const KNOWN_INFO: [&str; 10] = [
    "scenario",
    "taille",
    "plateforme",
    "commit",
    "horloge_ns",
    "ecran",
    "graine",
    "graphismes",
    "reseau",
    "jeu",
];
const ORDINALS: [&str; 8] = [
    "premier",
    "deuxième",
    "troisième",
    "quatrième",
    "cinquième",
    "sixième",
    "septième",
    "huitième",
];

pub fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn decimal(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let (whole, fraction) = text
        .split_once('.')
        .map_or((text.as_str(), None), |parts| (parts.0, Some(parts.1)));
    let whole = whole.parse().map_or_else(|_| whole.to_string(), thousands);
    match fraction {
        Some(fraction) => format!("{whole},{fraction}"),
        None => whole,
    }
}

pub fn ms(ns: f64, decimals: usize) -> String {
    decimal(ns / 1e6, decimals)
}

pub fn amount(value: f64) -> String {
    let decimals = if value < 10.0 && value.fract() != 0.0 {
        2
    } else {
        0
    };
    decimal(value, decimals)
}

fn singular(unit: &str) -> &str {
    match unit.strip_suffix('s') {
        Some(stem) if stem.len() > 1 => stem,
        _ => unit,
    }
}

pub fn quantity(value: f64, unit: &str) -> String {
    let unit = if value < 2.0 { singular(unit) } else { unit };
    format!("{} {unit}", amount(value))
}

fn per_unit(ns: f64, unit: &str) -> String {
    let cost = if ns >= MICROSECONDS_FROM_NS {
        format!("{} us", decimal(ns / 1e3, 0))
    } else {
        let decimals = if ns < 10.0 { 1 } else { 0 };
        format!("{} ns", decimal(ns, decimals))
    };
    format!("{cost}/{}", singular(unit))
}

pub fn place(frame: u32, tick: Option<u32>) -> String {
    match tick {
        Some(tick) => format!("image {frame}, tick {tick}"),
        None => format!("image {frame}"),
    }
}

pub fn volumes(counters: &[CounterValue], duration_ns: u64) -> String {
    counters
        .iter()
        .filter(|counter| counter.is_volume())
        .map(|counter| {
            let mut text = format!(", {}", quantity(counter.value as f64, &counter.unit));
            if counter.value > 0 {
                let cost = duration_ns as f64 / counter.value as f64;
                text.push_str(&format!(", {}", per_unit(cost, &counter.unit)));
            }
            text
        })
        .collect()
}

fn plural(count: u64, one: &str, many: &str) -> String {
    let word = if count > 1 { many } else { one };
    format!("{} {word}", thousands(count))
}

fn clock(value: &str) -> String {
    match value.parse::<u64>() {
        Ok(ns) if ns >= 1_000_000 => format!("{} ms", amount(ns as f64 / 1e6)),
        Ok(ns) if ns >= 1_000 => format!("{} us", amount(ns as f64 / 1e3)),
        Ok(ns) => format!("{ns} ns"),
        Err(_) => value.to_string(),
    }
}

fn header(report: &Report) -> [String; 2] {
    let get = |key: &str| {
        report
            .info
            .iter()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value.as_str())
    };
    let mut first = Vec::new();
    let game: Vec<&str> = [get("scenario"), get("taille")]
        .into_iter()
        .flatten()
        .collect();
    if !game.is_empty() {
        first.push(game.join(" "));
    }
    first.extend(get("plateforme").map(String::from));
    first.push(format!(
        "{} image{}",
        report.frames,
        if report.frames > 1 { "s" } else { "" }
    ));
    first.push(format!("{} s", decimal(report.duration_ns as f64 / 1e9, 1)));
    first.extend(get("commit").map(|commit| format!("commit {commit}")));

    let mut second = Vec::new();
    second.extend(get("horloge_ns").map(|value| format!("horloge {}", clock(value))));
    second.push(plural(
        report.skipped_frames as u64,
        "image incomplète ignorée",
        "images incomplètes ignorées",
    ));
    second.push(plural(
        report.dropped,
        "événement perdu",
        "événements perdus",
    ));
    for (key, label) in [
        ("ecran", "écran"),
        ("graine", "graine"),
        ("graphismes", "graphismes"),
        ("reseau", "réseau"),
        ("jeu", "jeu"),
    ] {
        second.extend(get(key).map(|value| format!("{label} {value}")));
    }
    second.extend(
        report
            .info
            .iter()
            .filter(|(key, _)| !KNOWN_INFO.contains(&key.as_str()))
            .map(|(key, value)| format!("{key} {value}")),
    );
    [first.join(", "), second.join(", ")]
}

fn summary(report: &Report) -> String {
    let work = &report.work;
    format!(
        "image    moy {} ms   p50 {}   p95 {}   p99 {}   max {}   hors budget {} sur {} ({} ms)   expliqué {} %",
        ms(work.mean_ns, 2),
        ms(work.p50_ns as f64, 2),
        ms(work.p95_ns as f64, 2),
        ms(work.p99_ns as f64, 2),
        ms(work.max_ns as f64, 2),
        report.over_budget,
        report.frames,
        ms(report.budget_ns as f64, 1),
        decimal(report.explained * 100.0, 0),
    )
}

fn table_header() -> String {
    format!(
        "{:<30}{:>9}{:>8}{:>10}{:>15}{:>12}{:>9}{:>9}{:>9}   pire",
        "poste", "moy/image", "part", "propre", "appels/image", "moy/appel", "p95", "p99", "max"
    )
}

fn indent(item: &Item) -> String {
    "  ".repeat(item.path.len().saturating_sub(2))
}

fn row(item: &Item) -> String {
    let name = format!("{}{}", indent(item), item.key());
    format!(
        "{name:<29} {:>9}{:>8}{:>10}{:>15}{:>12}{:>9}{:>9}{:>9}   {}",
        format!("{} ms", ms(item.frame_mean_ns, 3)),
        format!("{} %", decimal(item.share * 100.0, 0)),
        ms(item.self_frame_ns, 3),
        decimal(item.calls_per_frame, 2),
        ms(item.stats.mean_ns, 3),
        ms(item.stats.p95_ns as f64, 3),
        ms(item.stats.p99_ns as f64, 3),
        ms(item.stats.max_ns as f64, 3),
        place(item.worst.frame, item.worst.tick),
    )
}

fn counter_rows(item: &Item) -> impl Iterator<Item = String> {
    let indent = indent(item);
    item.counters.iter().map(move |counter| {
        let name = format!("{indent}  {}", counter.key);
        let mut line = format!(
            "{name:<30} {}/appel",
            quantity(counter.call_mean, &counter.unit)
        );
        if let Some(cost) = counter.unit_ns {
            line.push_str(&format!(", {}", per_unit(cost, &counter.unit)));
        }
        line
    })
}

fn in_table(item: &Item) -> bool {
    !item.idle && item.path.len() > 1
}

fn table(report: &Report, folded: &HashSet<usize>) -> Vec<String> {
    let mut lines = vec![table_header()];
    for (index, item) in report.items.iter().enumerate() {
        if in_table(item) && !folded.contains(&index) {
            lines.push(row(item));
            lines.extend(counter_rows(item));
        }
    }
    for item in report.items.iter().filter(|item| item.path.len() == 1) {
        lines.extend(counter_rows(item));
    }
    if !folded.is_empty() {
        let rest: f64 = folded
            .iter()
            .map(|&index| report.items[index].self_frame_ns)
            .sum();
        let name = format!("autres postes ({})", folded.len());
        lines.push(format!(
            "{name:<29} {:>9}{:>8}",
            format!("{} ms", ms(rest, 3)),
            format!(
                "{} %",
                decimal(rest / report.work.mean_ns.max(1.0) * 100.0, 0)
            ),
        ));
    }
    let mut idle: Vec<(&str, f64)> = Vec::new();
    for item in report.items.iter().filter(|item| item.idle) {
        let parent_idle = item.path.len() > 1
            && report
                .items
                .iter()
                .any(|other| other.idle && other.path[..] == item.path[..item.path.len() - 1]);
        if parent_idle {
            continue;
        }
        match idle.iter_mut().find(|(key, _)| *key == item.key()) {
            Some((_, total)) => *total += item.frame_mean_ns,
            None => idle.push((item.key(), item.frame_mean_ns)),
        }
    }
    lines.extend(idle.into_iter().map(|(key, mean)| {
        let mean = format!("{} ms", ms(mean, 3));
        format!("{key:<29} {mean:>9} par image, hors travail")
    }));
    if report.outside.spans > 0 {
        lines.push(format!(
            "hors image : {}, {} ms",
            plural(report.outside.spans as u64, "portée", "portées"),
            ms(report.outside.total_ns as f64, 3)
        ));
    }
    lines
}

fn smallest_leaf(report: &Report, folded: &HashSet<usize>) -> Option<usize> {
    let shown = |index: &usize| in_table(&report.items[*index]) && !folded.contains(index);
    let visible: Vec<usize> = (0..report.items.len()).filter(shown).collect();
    visible
        .iter()
        .copied()
        .filter(|&index| {
            let path = &report.items[index].path;
            !visible.iter().any(|&other| {
                let other = &report.items[other].path;
                other.len() > path.len() && other.starts_with(path)
            })
        })
        .min_by_key(|&index| report.items[index].total_ns)
}

fn fitted_table(report: &Report, room: usize) -> Vec<String> {
    let mut folded: HashSet<usize> = (0..report.items.len())
        .filter(|&index| {
            let item = &report.items[index];
            in_table(item) && item.share < FOLD_SHARE && item.stats.max_ns <= FOLD_MAX_NS
        })
        .collect();
    loop {
        let lines = table(report, &folded);
        match smallest_leaf(report, &folded) {
            Some(leaf) if lines.len() > room => {
                folded.insert(leaf);
            }
            _ => return lines,
        }
    }
}

fn worst_calls(report: &Report) -> Vec<String> {
    let mut lines = vec!["Appels les plus chers".to_string()];
    for &index in &report.worst_calls {
        let item = &report.items[index];
        lines.push(format!(
            "  {:<28} max {} ms, {}, {}{}",
            item.label,
            ms(item.stats.max_ns as f64, 2),
            plural(item.calls as u64, "appel", "appels"),
            place(item.worst.frame, item.worst.tick),
            volumes(&item.worst.counters, item.worst.duration_ns),
        ));
    }
    lines
}

fn worst_frames(report: &Report) -> Vec<String> {
    let mut lines = vec!["Pires images".to_string()];
    for frame in &report.worst_frames {
        let top: Vec<String> = frame
            .top
            .iter()
            .map(|time| {
                format!(
                    "{} {} ms ({} %)",
                    time.label,
                    ms(time.self_ns as f64, 2),
                    decimal(time.self_ns as f64 / frame.work_ns.max(1) as f64 * 100.0, 0),
                )
            })
            .collect();
        lines.push(format!(
            "  {:<28} {:>8}    {}",
            place(frame.number, frame.tick),
            format!("{} ms", ms(frame.work_ns as f64, 2)),
            top.join(", ")
        ));
    }
    lines
}

fn cited(item: &Item, per_call: bool) -> String {
    item.counters
        .iter()
        .filter(|counter| counter.volume)
        .map(|counter| {
            let (mean, basis) = if per_call {
                (counter.call_mean, "par appel")
            } else {
                (counter.frame_mean, "par image")
            };
            format!(" ; {} {basis}", quantity(mean, &counter.unit))
        })
        .collect()
}

fn finding_line(report: &Report, finding: &Finding, heavy: usize) -> String {
    let item = &report.items[finding.item];
    let worst = place(item.worst.frame, item.worst.tick);
    match finding.reason {
        Reason::Heavy => {
            let share = item.self_frame_ns / report.work.mean_ns.max(1.0) * 100.0;
            format!(
                "{} : {} poste, {} % du temps d'image en temps propre{}",
                item.label,
                ORDINALS[heavy.min(ORDINALS.len() - 1)],
                decimal(share, 0),
                cited(item, false)
            )
        }
        Reason::Rare => format!(
            "{} : rare mais cher, {} ms en un appel ({worst}){}",
            item.label,
            ms(item.stats.max_ns as f64, 2),
            cited(item, true)
        ),
        Reason::Peaks => format!(
            "{} : pics, {} ms au pire pour un p95 de {} ms ({worst}){}",
            item.label,
            ms(item.stats.max_ns as f64, 2),
            ms(item.stats.p95_ns as f64, 3),
            cited(item, true)
        ),
    }
}

fn to_look_at(report: &Report) -> Vec<String> {
    let mut lines = vec!["A regarder".to_string()];
    if report.findings.is_empty() {
        lines.push("  rien de particulier".to_string());
    }
    for (rank, finding) in report.findings.iter().enumerate() {
        lines.push(format!(
            "  {}. {}",
            rank + 1,
            finding_line(report, finding, rank)
        ));
    }
    if let Some(&index) = report.worst_calls.first() {
        lines.push(format!(
            "  détail d'un poste : cargo xtask profile report <fichier> --span {}",
            report.items[index].key()
        ));
    }
    if let Some(frame) = report.worst_frames.first() {
        lines.push(format!(
            "  détail d'une image : cargo xtask profile frame <fichier> {}",
            frame.number
        ));
    }
    lines
}

fn tracks(report: &Report) -> Vec<String> {
    let mut lines = vec![format!(
        "{:<16}{:<26}{:>8}{:>12}{:>12}{:>12}{:>12}",
        "piste", "intervalle", "nombre", "total ms", "moyenne", "p95", "max"
    )];
    lines.extend(report.intervals.iter().map(|row| {
        format!(
            "{:<16}{:<26}{:>8}{:>12}{:>12}{:>12}{:>12}",
            row.track,
            row.key,
            thousands(row.count as u64),
            ms(row.total_ns as f64, 3),
            ms(row.stats.mean_ns, 3),
            ms(row.stats.p95_ns as f64, 3),
            ms(row.stats.max_ns as f64, 3),
        )
    }));
    lines.push(String::new());
    lines.push(format!(
        "{:<16}{:<26}{:>12}{:>12}",
        "piste", "compteur", "moyenne", "max"
    ));
    lines.extend(report.levels.iter().map(|level| {
        format!(
            "{:<16}{:<26}{:>12}{:>12}  {}",
            level.track,
            level.key,
            decimal(level.mean, 2),
            thousands(level.max),
            level.unit
        )
    }));
    lines
}

fn printed(lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| format!("{}\n", line.trim_end()))
        .collect()
}

fn joined(mut lines: Vec<String>) -> String {
    if lines.len() > MAX_LINES {
        let hidden = lines.len() - MAX_LINES + 1;
        lines.truncate(MAX_LINES - 1);
        lines.push(format!("... {hidden} lignes de plus, voir --json"));
    }
    printed(&lines)
}

fn gesture_line(gesture: Gesture) -> String {
    format!(
        "geste à l'image ({}) : moyenne {} ms, p50 {} ms, p95 {} ms ; recul moyen {} ms",
        thousands(gesture.count as u64),
        ms(gesture.reaction.mean_ns, 1),
        ms(gesture.reaction.p50_ns as f64, 1),
        ms(gesture.reaction.p95_ns as f64, 1),
        ms(gesture.lag_mean_ns, 1),
    )
}

pub fn report(report: &Report) -> String {
    let mut lines = header(report).to_vec();
    lines.push(String::new());
    if report.frames == 0 {
        lines.extend(tracks(report));
        return joined(lines);
    }
    lines.push(summary(report));
    lines.extend(report.gesture.map(gesture_line));
    lines.push(String::new());
    let tail: Vec<String> = [
        worst_calls(report),
        worst_frames(report),
        to_look_at(report),
    ]
    .into_iter()
    .flat_map(|section| std::iter::once(String::new()).chain(section))
    .collect();
    let room = MAX_LINES.saturating_sub(lines.len() + tail.len());
    lines.extend(fitted_table(report, room));
    lines.extend(tail);
    joined(lines)
}

fn values(counters: &[CounterValue]) -> String {
    counters
        .iter()
        .map(|counter| format!("{} {}", counter.key, thousands(counter.value)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn bars(classes: &[Class]) -> Vec<String> {
    let largest = classes.iter().map(|class| class.count).max().unwrap_or(0);
    classes
        .iter()
        .map(|class| {
            let width = (class.count * BAR_WIDTH).div_ceil(largest.max(1));
            format!(
                "    {:>9} - {:>9} ms  {:<BAR_WIDTH$}{:>6}",
                ms(class.from_ns as f64, 3),
                ms(class.to_ns as f64, 3),
                "#".repeat(width),
                thousands(class.count as u64)
            )
        })
        .collect()
}

fn counter_detail(counter: &Counter) -> String {
    let mut line = format!(
        "    {:<30}{}/appel, {}/image, max {}",
        counter.key,
        quantity(counter.call_mean, &counter.unit),
        amount(counter.frame_mean),
        thousands(counter.max)
    );
    if let Some(cost) = counter.unit_ns {
        line.push_str(&format!(", {}", per_unit(cost, &counter.unit)));
    }
    line
}

fn path_detail(detail: &PathDetail) -> Vec<String> {
    let item = &detail.item;
    let stats = &item.stats;
    let mut lines = vec![
        item.path.join(" > "),
        format!(
            "{} sur {}, moy {} ms, p50 {}, p95 {}, p99 {}, max {}",
            plural(item.calls as u64, "appel", "appels"),
            plural(item.frames_present as u64, "image", "images"),
            ms(stats.mean_ns, 3),
            ms(stats.p50_ns as f64, 3),
            ms(stats.p95_ns as f64, 3),
            ms(stats.p99_ns as f64, 3),
            ms(stats.max_ns as f64, 3),
        ),
        "  durées".to_string(),
    ];
    lines.extend(bars(&detail.histogram));
    lines.push("  pires appels".to_string());
    lines.extend(detail.worst.iter().map(|call| {
        format!(
            "    {:<26}{:>9} ms   propre {:>9} ms   {}",
            place(call.frame, call.tick),
            ms(call.duration_ns as f64, 3),
            ms(call.self_ns as f64, 3),
            values(&call.counters)
        )
    }));
    if !detail.children.is_empty() {
        lines.push("  enfants directs".to_string());
        lines.extend(detail.children.iter().map(|child| {
            format!(
                "    {:<30}{}, {} ms par image, max {} ms",
                child.key(),
                plural(child.calls as u64, "appel", "appels"),
                ms(child.frame_mean_ns, 3),
                ms(child.stats.max_ns as f64, 3)
            )
        }));
    }
    if !item.counters.is_empty() {
        lines.push("  compteurs".to_string());
        lines.extend(item.counters.iter().map(counter_detail));
    }
    lines
}

pub fn span(detail: &SpanDetail) -> String {
    let lines: Vec<String> = detail
        .paths
        .iter()
        .map(path_detail)
        .collect::<Vec<_>>()
        .join(&String::new());
    printed(&lines)
}

pub fn frame(view: &FrameView) -> String {
    let mut lines = vec![
        format!(
            "{}   travail {} ms   durée {} ms",
            place(view.number, view.tick),
            ms(view.work_ns as f64, 3),
            ms(view.duration_ns as f64, 3)
        ),
        String::new(),
        format!(
            "{:<36}{:>10}{:>10}{:>11}   compteurs",
            "portée", "début ms", "durée ms", "propre ms"
        ),
    ];
    lines.extend(view.lines.iter().map(|line| {
        let name = format!("{}{}", "  ".repeat(usize::from(line.depth)), line.key);
        format!(
            "{name:<35} {:>10}{:>10}{:>11}   {}",
            ms(line.offset_ns as f64, 3),
            ms(line.duration_ns as f64, 3),
            ms(line.self_ns as f64, 3),
            values(&line.counters)
        )
    }));
    printed(&lines)
}

fn change(before: Option<f64>, after: Option<f64>) -> String {
    match before.zip(after) {
        Some((before, after)) if before > 0.0 => {
            format!("{:+.0} %", (after - before) / before * 100.0)
        }
        _ => "-".to_string(),
    }
}

fn diff_row(row: &Row) -> String {
    let mean = |side: Option<Side>| side.map(|side| side.frame_mean_ns);
    let max = |side: Option<Side>| side.map(|side| side.max_ns as f64);
    let shown = |value: Option<f64>| value.map_or_else(|| "-".to_string(), |ns| ms(ns, 3));
    format!(
        "{:<43} {:>9}{:>10}{:>9}{:>13}{:>12}{:>9}",
        row.label,
        shown(mean(row.before)),
        shown(mean(row.after)),
        change(mean(row.before), mean(row.after)),
        shown(max(row.before)),
        shown(max(row.after)),
        change(max(row.before), max(row.after)),
    )
}

pub fn diff(diff: &Diff) -> String {
    let mut lines = diff.warnings.clone();
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines.push("moyenne par image et pire appel, en ms".to_string());
    lines.push(format!(
        "{:<43} {:>9}{:>10}{:>9}{:>13}{:>12}{:>9}",
        "poste", "moy avant", "moy après", "écart", "pire avant", "pire après", "écart"
    ));
    lines.push(diff_row(&diff.work));
    lines.extend(diff.rows.iter().map(diff_row));
    if diff.regressions.is_empty() {
        lines.push(String::new());
        lines.push(format!("aucune régression au-delà de {} %", diff.threshold));
    }
    printed(&lines)
}

#[cfg(test)]
mod tests {
    use sf_profile::{Recording, Timeline};

    use super::*;
    use crate::profile::sample::{self, Builder, Part, span};

    fn text(recording: &Recording) -> String {
        report(&Report::of(recording, &Timeline::of(recording)))
    }

    #[test]
    fn numbers_use_a_decimal_comma_and_spaced_thousands() {
        assert_eq!(thousands(40_960), "40 960");
        assert_eq!(thousands(1_234_567), "1 234 567");
        assert_eq!(decimal(1234.5, 2), "1 234,50");
        assert_eq!(ms(420_000.0, 3), "0,420");
        assert_eq!(amount(1.0), "1");
        assert_eq!(amount(0.25), "0,25");
    }

    #[test]
    fn a_quantity_below_two_takes_a_singular_unit() {
        assert_eq!(quantity(1.0, "ticks"), "1 tick");
        assert_eq!(quantity(1.5, "cellules"), "1,50 cellule");
        assert_eq!(quantity(2.0, "ticks"), "2 ticks");
        assert_eq!(quantity(1.0, "ms"), "1 ms");
        assert_eq!(per_unit(999_174.0, "ticks"), "999 us/tick");
        assert_eq!(per_unit(9_999.0, "octets"), "9 999 ns/octet");
    }

    #[test]
    fn a_recording_with_gestures_says_how_late_the_image_is() {
        let recording = Builder::new()
            .frame(
                1,
                span(
                    "image",
                    2_000,
                    vec![Part::Count("image.recul", "us", 8_000)],
                ),
            )
            .frame(
                2,
                span("image", 2_000, vec![Part::Count("image.recul", "us", 0)]),
            )
            .interval("image.reaction", 0, 0, 10_000)
            .interval("image.reaction", 0, 0, 20_000)
            .interval("image.reaction", 0, 0, 30_000)
            .build();
        let text = text(&recording);
        assert!(
            text.contains(
                "geste à l'image (3) : moyenne 20,0 ms, p50 20,0 ms, p95 30,0 ms ; recul moyen 4,0 ms"
            ),
            "{text}"
        );
    }

    #[test]
    fn small_items_are_folded() {
        let text = text(&sample::recording());
        assert!(text.contains("autres postes (3)"), "{text}");
        assert!(!text.contains("  image.camera "), "{text}");
    }

    #[test]
    fn the_text_report_stays_under_a_hundred_lines() {
        let keys: Vec<&'static str> = (0..150)
            .map(|index| &*Box::leak(format!("rendu.poste{index}").into_boxed_str()))
            .collect();
        let parts = keys.iter().map(|key| span(key, 100, vec![])).collect();
        let recording = Builder::new()
            .frame(1, span("image", 15_100, parts))
            .build();
        let text = text(&recording);
        assert_eq!(text.lines().count(), 100, "{text}");
        assert!(text.contains("autres postes ("), "{text}");
        assert!(text.contains("A regarder"), "{text}");
        assert!(text.contains("détail d'une image"), "{text}");
    }

    #[test]
    fn a_recording_without_frames_lists_intervals_and_counters() {
        let text = text(&sample::without_frames());
        assert!(text.starts_with("réseau, 0 image, "), "{text}");
        assert!(text.contains("reseau.commande"), "{text}");
        assert!(text.contains("Hôte"), "{text}");
        assert!(text.contains("reseau.tampon"), "{text}");
        assert!(!text.contains("A regarder"), "{text}");
        assert!(!text.contains("poste  "), "{text}");
    }

    #[test]
    fn a_span_reads_with_its_histogram_and_worst_calls() {
        let recording = sample::recording();
        let timeline = Timeline::of(&recording);
        let detail = SpanDetail::of(&recording, &timeline, "simulation.placement").unwrap();
        assert_eq!(super::span(&detail), EXPECTED_SPAN);
    }

    #[test]
    fn a_frame_reads_as_a_tree_in_time_order() {
        let recording = sample::recording();
        let timeline = Timeline::of(&recording);
        let view = FrameView::of(&recording, &timeline, Some(62)).unwrap();
        assert_eq!(frame(&view), EXPECTED_FRAME);
    }

    const EXPECTED_SPAN: &str = r#"image > image.ticks > simulation.tick > simulation.placement
1 appel sur 1 image, moy 12,000 ms, p50 12,000, p95 12,000, p99 12,000, max 12,000
  durées
       12,000 -    12,000 ms  ########################################     1
  pires appels
    image 62, tick 62            12,000 ms   propre    12,000 ms   simulation.colonnes 40 960
  compteurs
    simulation.colonnes           40 960 colonnes/appel, 339/image, max 40 960, 293 ns/colonne
"#;

    const EXPECTED_FRAME: &str = r#"image 62, tick 62   travail 21,000 ms   durée 31,000 ms

portée                                début ms  durée ms  propre ms   compteurs
image                                    0,000    31,000      0,045
  image.entrees                          0,000     0,050      0,050
  image.ticks                            0,050    12,900      0,050   image.ticks_joues 1
    simulation.tick                      0,050    12,850      0,350
      simulation.monde                   0,050     0,500      0,500   simulation.visitees 5 000
      simulation.placement               0,550    12,000     12,000   simulation.colonnes 40 960
  image.camera                          12,950     0,005      0,005
  rendu.terrain                         12,955     7,800      0,200
    rendu.horizon                       12,955     0,600      0,600   rendu.colonnes 1 280
    rendu.texture                       13,555     7,000      7,000
  rendu.monde                           20,755     0,050      0,042
    rendu.texte                         20,755     0,008      0,008
  rendu.interface                       20,805     0,080      0,050
    rendu.texte                         20,805     0,030      0,030
  reseau.tour                           20,885     0,040      0,040
  image.presentation                    20,925    10,030      0,030
    image.attente                       20,925    10,000     10,000
"#;

    #[test]
    fn a_peak_is_told_by_its_worst_call_and_its_p95() {
        let report = text(&sample::one_slow_call_among_thousands());
        assert!(
            report.lines().any(|line| line
                == "  2. rendu.bref : pics, 20,00 ms au pire pour un p95 de 0,002 ms (image 1)"),
            "{report}"
        );
    }

    #[test]
    fn the_text_report_reads_as_documented() {
        assert_eq!(text(&sample::recording()), EXPECTED);
    }

    const EXPECTED: &str = r#"partie Immense, web, 121 images, 1,5 s, commit 739254b
horloge 5 us, 1 image incomplète ignorée, 0 événement perdu

image    moy 2,16 ms   p50 2,00   p95 2,00   p99 2,00   max 21,00   hors budget 1 sur 121 (16,7 ms)   expliqué 98 %

poste                         moy/image    part    propre   appels/image   moy/appel      p95      p99      max   pire
image.ticks                    0,999 ms    46 %     0,050           1,00       0,999    0,900    0,900   12,900   image 62, tick 62
  image.ticks_joues            1 tick/appel, 999 us/tick
  simulation.tick              0,949 ms    44 %     0,347           1,00       0,949    0,850    0,850   12,850   image 62, tick 62
    simulation.monde           0,500 ms    23 %     0,500           1,00       0,500    0,500    0,500    0,500   image 1, tick 1
      simulation.visitees      5 000 cellules/appel, 100 ns/cellule
    simulation.placement       0,099 ms     5 %     0,099           0,01      12,000   12,000   12,000   12,000   image 62, tick 62
      simulation.colonnes      40 960 colonnes/appel, 293 ns/colonne
rendu.terrain                  0,858 ms    40 %     0,200           1,00       0,858    0,800    0,800    7,800   image 62, tick 62
  rendu.horizon                0,600 ms    28 %     0,600           1,00       0,600    0,600    0,600    0,600   image 1, tick 1
    rendu.colonnes             1 280 colonnes/appel, 469 ns/colonne
  rendu.texture                0,058 ms     3 %     0,058           0,01       7,000    7,000    7,000    7,000   image 62, tick 62
rendu.interface                0,080 ms     4 %     0,050           1,00       0,080    0,080    0,080    0,080   image 1, tick 1
  rendu.texte                  0,030 ms     1 %     0,030           1,00       0,030    0,030    0,030    0,030   image 1, tick 1
image.entrees                  0,050 ms     2 %     0,050           1,00       0,050    0,050    0,050    0,050   image 1, tick 1
rendu.monde                    0,050 ms     2 %     0,042           1,00       0,050    0,050    0,050    0,050   image 1, tick 1
reseau.tour                    0,040 ms     2 %     0,040           1,00       0,040    0,040    0,040    0,040   image 1, tick 1
image.presentation             0,030 ms     1 %     0,030           1,00       0,030    0,030    0,030    0,030   image 1, tick 1
autres postes (3)              0,016 ms     1 %
reseau.simules                 0,298 ms par image, hors travail
image.attente                 10,000 ms par image, hors travail

Appels les plus chers
  simulation.placement         max 12,00 ms, 1 appel, image 62, tick 62, 40 960 colonnes, 293 ns/colonne
  rendu.texture                max 7,00 ms, 1 appel, image 62, tick 62
  rendu.horizon                max 0,60 ms, 121 appels, image 1, tick 1, 1 280 colonnes, 469 ns/colonne
  simulation.monde             max 0,50 ms, 121 appels, image 1, tick 1, 5 000 cellules, 100 ns/cellule
  simulation.controle          max 0,20 ms, 2 appels, image 60, tick 60, 100 000 cellules, 2,0 ns/cellule
  rendu.interface              max 0,08 ms, 121 appels, image 1, tick 1
  image.entrees                max 0,05 ms, 121 appels, image 1, tick 1
  rendu.monde                  max 0,05 ms, 121 appels, image 1, tick 1

Pires images
  image 62, tick 62            21,00 ms    simulation.placement 12,00 ms (57 %), rendu.texture 7,00 ms (33 %), rendu.horizon 0,60 ms (3 %)
  image 1, tick 1               2,00 ms    rendu.horizon 0,60 ms (30 %), simulation.monde 0,50 ms (25 %), simulation.tick 0,35 ms (18 %)
  image 2, tick 2               2,00 ms    rendu.horizon 0,60 ms (30 %), simulation.monde 0,50 ms (25 %), simulation.tick 0,35 ms (18 %)
  image 3, tick 3               2,00 ms    rendu.horizon 0,60 ms (30 %), simulation.monde 0,50 ms (25 %), simulation.tick 0,35 ms (18 %)
  image 4, tick 4               2,00 ms    rendu.horizon 0,60 ms (30 %), simulation.monde 0,50 ms (25 %), simulation.tick 0,35 ms (18 %)

A regarder
  1. rendu.horizon : premier poste, 28 % du temps d'image en temps propre ; 1 280 colonnes par image
  2. simulation.monde : deuxième poste, 23 % du temps d'image en temps propre ; 5 000 cellules par image
  3. simulation.tick : troisième poste, 16 % du temps d'image en temps propre
  4. simulation.placement : rare mais cher, 12,00 ms en un appel (image 62, tick 62) ; 40 960 colonnes par appel
  5. rendu.texture : rare mais cher, 7,00 ms en un appel (image 62, tick 62)
  détail d'un poste : cargo xtask profile report <fichier> --span simulation.placement
  détail d'une image : cargo xtask profile frame <fichier> 62
"#;
}
