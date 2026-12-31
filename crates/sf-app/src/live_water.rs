use sf_core::{IVec2, hash32};
use sf_game::tuning::{SHOCK_TICKS, TICKS_PER_SECOND};
use std::f32::consts::TAU;

pub(crate) const LIVE_WATER_SECONDS: f32 = SHOCK_TICKS as f32 / TICKS_PER_SECOND as f32;
const SPREAD_SECONDS: f32 = 0.35;
const LINK_STEPS: i32 = 2;
const LINK_ROWS: i32 = 3;
const UNSAMPLED_CELLS: usize = 32;
const CURRENT_SWAY: f32 = 1.5;
const GLOW_ALPHA: f32 = 0.35;
pub(crate) const GLOW_CELLS: f32 = 3.0;
pub(crate) const WATER_HALO: f32 = 2.2;
pub(crate) const WATER_CORE: f32 = 0.9;
const GLOW_BEATS_PER_SECOND: f32 = 4.0;
const GLOW_BEAT_DEPTH: f32 = 0.25;
const FADE_SHARE: f32 = 0.25;
const BURST_RARITY: u32 = 3;
const LEAP_RARITY: u32 = 6;
const PLUNGE_RARITY: u32 = 8;
const LEAP_CELLS: (u32, u32) = (3, 4);
const PLUNGE_CELLS: (u32, u32) = (3, 4);
const UNKNOWN_FLOOR_CELLS: i32 = 5;
const MAX_SPARKS: usize = 24;

type Point = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Glow,
    Current,
    Spark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stroke {
    pub(crate) part: Part,
    pub(crate) from: Point,
    pub(crate) to: Point,
    pub(crate) alpha: f32,
}

struct Sheet {
    cells: Vec<IVec2>,
    depths: Vec<i32>,
    origin: usize,
}

pub(crate) struct LiveCharge {
    sheets: Vec<Sheet>,
    pub(crate) age: f32,
}

impl LiveCharge {
    pub(crate) fn new(
        cells: &[IVec2],
        tower: Option<Point>,
        depth: impl Fn(IVec2) -> i32,
    ) -> LiveCharge {
        let sheets = sheets(cells)
            .into_iter()
            .map(|cells| {
                let origin = tower.map_or(cells.len() / 2, |tower| nearest(&cells, tower));
                let depths = cells.iter().map(|&cell| depth(cell)).collect();
                Sheet {
                    cells,
                    depths,
                    origin,
                }
            })
            .collect();
        LiveCharge { sheets, age: 0.0 }
    }
}

fn nearest(cells: &[IVec2], to: Point) -> usize {
    let away = |cell: &IVec2| (cell.x as f32 + 0.5 - to.0).hypot(cell.y as f32 - to.1);
    (0..cells.len())
        .min_by(|&near, &far| away(&cells[near]).total_cmp(&away(&cells[far])))
        .unwrap_or(0)
}

fn sampling_step(sorted: &[IVec2]) -> i32 {
    if sorted.len() <= UNSAMPLED_CELLS {
        return 1;
    }
    let mut gaps: Vec<i32> = sorted
        .windows(2)
        .map(|pair| pair[1].x - pair[0].x)
        .filter(|&gap| gap > 0)
        .collect();
    sf_core::sort_by_rank(&mut gaps, |&gap| [i64::from(gap), 0, 0, 0]);
    gaps.get(gaps.len() / 2).copied().unwrap_or(1)
}

fn sheets(cells: &[IVec2]) -> Vec<Vec<IVec2>> {
    let mut sorted = cells.to_vec();
    sf_core::sort_by_rank(&mut sorted, |cell| {
        [i64::from(cell.x), i64::from(cell.y), 0, 0]
    });
    let reach = LINK_STEPS * sampling_step(&sorted);
    let mut sheets: Vec<Vec<IVec2>> = Vec::new();
    for cell in sorted {
        let linked = sheets.iter_mut().find(|sheet| {
            sheet.last().is_some_and(|last| {
                cell.x - last.x <= reach && (cell.y - last.y).abs() <= LINK_ROWS
            })
        });
        match linked {
            Some(sheet) => sheet.push(cell),
            None => sheets.push(vec![cell]),
        }
    }
    sheets
}

fn surface_line(cells: &[IVec2]) -> Vec<Point> {
    let mut line: Vec<Point> = cells
        .iter()
        .map(|cell| (cell.x as f32 + 0.5, cell.y as f32))
        .collect();
    if let Some(first) = line.first_mut() {
        first.0 -= 0.5;
    }
    match line.as_mut_slice() {
        [] => {}
        [only] => {
            let end = (only.0 + 1.0, only.1);
            line.push(end);
        }
        [.., last] => last.0 += 0.5,
    }
    line
}

fn fraction(draw: u32) -> f32 {
    (draw % 1024) as f32 / 1023.0
}

fn glow_alpha(age: f32, animated: bool) -> f32 {
    if !animated {
        return GLOW_ALPHA;
    }
    let beat = 1.0 - GLOW_BEAT_DEPTH * (1.0 - (TAU * GLOW_BEATS_PER_SECOND * age).cos());
    let fade = (LIVE_WATER_SECONDS - age) / (LIVE_WATER_SECONDS * FADE_SHARE);
    GLOW_ALPHA * beat * fade.clamp(0.0, 1.0)
}

fn current(out: &mut Vec<Stroke>, sheet: &Sheet, line: &[Point], age: f32, seed: u32) {
    let origin = sheet.cells[sheet.origin].x as f32 + 0.5;
    let farthest = line
        .iter()
        .map(|point| (point.0 - origin).abs())
        .fold(0.0, f32::max);
    let front = farthest * (age / SPREAD_SECONDS).min(1.0);
    let salt = sheet.cells[0].x as u32;
    let swayed: Vec<Point> = line
        .iter()
        .enumerate()
        .map(|(index, &(x, y))| {
            let draw = fraction(hash32(seed, index as u32, salt));
            (x, y + (2.0 * draw - 1.0) * CURRENT_SWAY)
        })
        .collect();
    for (index, pair) in swayed.windows(2).enumerate() {
        let lit = if age <= SPREAD_SECONDS {
            let near = (pair[0].0 - origin).abs().min((pair[1].0 - origin).abs());
            near <= front
        } else {
            !hash32(seed, index as u32, salt ^ 1).is_multiple_of(BURST_RARITY)
        };
        if lit {
            out.push(Stroke {
                part: Part::Current,
                from: pair[0],
                to: pair[1],
                alpha: 1.0,
            });
        }
    }
}

fn spark_height(draw: u32, depth: i32) -> Option<f32> {
    let pick = draw >> 8;
    if draw.is_multiple_of(PLUNGE_RARITY) {
        let floor = if depth > 0 {
            depth
        } else {
            UNKNOWN_FLOOR_CELLS
        };
        let length = (PLUNGE_CELLS.0 + pick % PLUNGE_CELLS.1) as i32;
        Some(length.min(floor) as f32)
    } else if (draw % LEAP_RARITY) == 1 {
        Some(-((LEAP_CELLS.0 + pick % LEAP_CELLS.1) as f32))
    } else {
        None
    }
}

fn sparks(out: &mut Vec<Stroke>, sheet: &Sheet, age: f32, seed: u32, left: &mut usize) {
    let origin = sheet.cells[sheet.origin].x;
    let farthest = sheet
        .cells
        .iter()
        .map(|cell| (cell.x - origin).abs())
        .max()
        .unwrap_or(0);
    let front = farthest as f32 * (age / SPREAD_SECONDS).min(1.0);
    for (cell, &depth) in sheet.cells.iter().zip(&sheet.depths) {
        if *left == 0 {
            return;
        }
        if (cell.x - origin).abs() as f32 > front {
            continue;
        }
        let draw = hash32(seed, cell.x as u32, cell.y as u32);
        let Some(height) = spark_height(draw, depth) else {
            continue;
        };
        *left -= 1;
        let foot = (cell.x as f32 + 0.5, cell.y as f32);
        let lean = fraction(draw >> 4) * 2.0 - 1.0;
        let bend = (foot.0 + lean, foot.1 + height / 2.0);
        let tip = (foot.0, foot.1 + height);
        for (from, to) in [(foot, bend), (bend, tip)] {
            out.push(Stroke {
                part: Part::Spark,
                from,
                to,
                alpha: 1.0,
            });
        }
    }
}

pub(crate) fn strokes(charge: &LiveCharge, seed: u32, animated: bool) -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut left = MAX_SPARKS;
    let alpha = glow_alpha(charge.age, animated);
    for sheet in &charge.sheets {
        let line = surface_line(&sheet.cells);
        out.extend(line.windows(2).map(|pair| Stroke {
            part: Part::Glow,
            from: pair[0],
            to: pair[1],
            alpha,
        }));
        if animated {
            current(&mut out, sheet, &line, charge.age, seed);
            sparks(&mut out, sheet, charge.age, seed, &mut left);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(from: i32, to: i32, y: i32) -> Vec<IVec2> {
        (from..=to).map(|x| IVec2 { x, y }).collect()
    }

    fn of(strokes: &[Stroke], part: Part) -> impl Iterator<Item = &Stroke> {
        strokes.iter().filter(move |stroke| stroke.part == part)
    }

    fn reach(strokes: &[Stroke]) -> f32 {
        of(strokes, Part::Current)
            .map(|stroke| stroke.to.0)
            .fold(0.0, f32::max)
    }

    fn charged(cells: &[IVec2], age: f32) -> LiveCharge {
        let mut charge = LiveCharge::new(cells, Some((0.0, 0.0)), |_| 0);
        charge.age = age;
        charge
    }

    fn drawn_segments(strokes: &[Stroke]) -> usize {
        strokes
            .iter()
            .map(|stroke| if stroke.part == Part::Glow { 1 } else { 2 })
            .sum()
    }

    #[test]
    fn water_links_only_neighbouring_cells() {
        let mut basins = pool(40, 50, 30);
        basins.extend(pool(10, 20, 30));
        assert_eq!(sheets(&basins), [pool(10, 20, 30), pool(40, 50, 30)]);
        let mut stacked = pool(10, 20, 30);
        stacked.extend(pool(10, 20, 34));
        assert_eq!(sheets(&stacked).len(), 2);
        let mut stepped = pool(10, 20, 30);
        stepped.extend(pool(21, 30, 33));
        assert_eq!(sheets(&stepped).len(), 1);
        let sampled: Vec<IVec2> = (0..40)
            .map(|index| IVec2 {
                x: 3 * index,
                y: 30,
            })
            .collect();
        assert_eq!(sheets(&sampled).len(), 1);
        assert!(sheets(&[]).is_empty());
    }

    #[test]
    fn the_current_spreads_from_the_strike() {
        let cells = pool(0, 60, 30);
        let early = strokes(&charged(&cells, 0.1), 1, true);
        assert!(
            reach(&early) > 1.0 && reach(&early) < 30.0,
            "{}",
            reach(&early)
        );
        let spread = strokes(&charged(&cells, SPREAD_SECONDS), 1, true);
        assert_eq!(of(&spread, Part::Current).count(), cells.len() - 1);
        assert_eq!(reach(&spread), 61.0);
        let mut middle = LiveCharge::new(&cells, None, |_| 0);
        middle.age = 0.05;
        let started = strokes(&middle, 1, true);
        assert!(of(&started, Part::Current).all(|stroke| (stroke.to.0 - 30.0).abs() < 8.0));
        let bursts = strokes(&charged(&cells, 1.0), 1, true);
        let lit = of(&bursts, Part::Current).count();
        assert!(lit > 0 && lit < cells.len() - 1);
    }

    #[test]
    fn the_current_hugs_the_surface() {
        let cells = pool(0, 60, 30);
        for seed in 0..50 {
            let all = strokes(&charged(&cells, SPREAD_SECONDS), seed, true);
            for stroke in of(&all, Part::Current) {
                for point in [stroke.from, stroke.to] {
                    assert!((point.1 - 30.0).abs() <= CURRENT_SWAY, "{point:?}");
                }
            }
            for arc in of(&all, Part::Spark).collect::<Vec<_>>().chunks(2) {
                let height = arc[1].to.1 - 30.0;
                assert!(
                    (-6.0..=-3.0).contains(&height) || (3.0..=5.0).contains(&height),
                    "{height}"
                );
            }
        }
        let sparks = |seed| strokes(&charged(&cells, SPREAD_SECONDS), seed, true);
        let heights: Vec<f32> = (0..50)
            .flat_map(sparks)
            .filter(|stroke| stroke.part == Part::Spark)
            .map(|stroke| stroke.to.1 - 30.0)
            .collect();
        assert!(heights.iter().any(|&height| height <= -3.0));
        assert!(heights.iter().any(|&height| height >= 3.0));
    }

    #[test]
    fn still_water_only_glows_without_animations() {
        let cells = pool(0, 20, 30);
        let early = strokes(&charged(&cells, 0.1), 0, false);
        assert!(!early.is_empty());
        assert!(early.iter().all(|stroke| stroke.part == Part::Glow));
        assert_eq!(strokes(&charged(&cells, 1.9), 0, false), early);
        let alive = |age| strokes(&charged(&cells, age), 0, true)[0].alpha;
        assert_ne!(alive(0.1), alive(0.2));
        assert!(alive(LIVE_WATER_SECONDS - 0.05) < alive(1.0) / 3.0);
    }

    fn plunges(depth: i32) -> Vec<f32> {
        let cells = pool(0, 60, 30);
        (0..100)
            .flat_map(|seed| {
                let mut charge = LiveCharge::new(&cells, None, |_| depth);
                charge.age = SPREAD_SECONDS;
                strokes(&charge, seed, true)
            })
            .filter(|stroke| stroke.part == Part::Spark && stroke.to.1 > 30.0)
            .map(|stroke| stroke.to.1 - 30.0)
            .collect()
    }

    #[test]
    fn the_plunging_sparks_stop_at_the_floor_of_the_pool() {
        for (depth, shallowest, deepest) in [(0, 1.5, 5.0), (2, 1.0, 2.0), (6, 1.5, 6.0)] {
            let lengths = plunges(depth);
            assert!(
                lengths.iter().all(|&y| y >= shallowest && y <= deepest),
                "{depth}"
            );
            assert!(lengths.contains(&deepest), "{depth}");
        }
    }

    #[test]
    fn electrified_water_stands_out() {
        let cells = pool(0, 60, 30);
        let still = strokes(&charged(&cells, 0.1), 0, false);
        assert!(of(&still, Part::Glow).all(|stroke| stroke.alpha == 0.35));
        assert_eq!((GLOW_CELLS, WATER_HALO, WATER_CORE), (3.0, 2.2, 0.9));
        let most = (0..100)
            .map(|seed| {
                of(
                    &strokes(&charged(&cells, SPREAD_SECONDS), seed, true),
                    Part::Spark,
                )
                .count()
            })
            .max();
        assert!(most > Some(2 * 16) && most <= Some(2 * 24), "{most:?}");
    }

    #[test]
    fn live_water_stays_cheap() {
        let scattered: Vec<IVec2> = (0..64)
            .map(|index| IVec2 {
                x: index,
                y: 10 * index,
            })
            .collect();
        for cells in [pool(0, 63, 30), scattered] {
            for seed in 0..200 {
                for age in [0.1, SPREAD_SECONDS, 1.0, 1.9] {
                    let count = drawn_segments(&strokes(&charged(&cells, age), seed, true));
                    assert!(count <= 300, "{count}");
                }
            }
        }
    }
}
