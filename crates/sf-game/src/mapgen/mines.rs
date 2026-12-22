use super::excavation::{Excavation, Ground, is_free_mouth, roofed};
use super::{BEDROCK_ROWS, Canvas, Site, SiteKind, Terrain, Work};
use crate::tuning::UNIT_HEIGHT;
use sf_core::Rng;
use sf_sim::Material;

const SECTION: i32 = UNIT_HEIGHT + 3;
const HEAD_REACH: usize = 3;
const ATTEMPTS: u32 = 600;
const SURE_WIDTH: i32 = 400;
const DOUBLE_WIDTH: i32 = 900;
const DEPTH: (i32, i32) = (14, 30);
const DEPTH_REDUCTION: i32 = 4;
const MAIN_LENGTH: (i32, i32) = (36, 100);
const SHORTEST_MAIN: i32 = 30;
const MAIN_REDUCTION: i32 = 16;
const SIDE_DROP: (i32, i32) = (8, 14);
const SIDE_LENGTH: (i32, i32) = (25, 50);
const STEP: i32 = 2;
const BEAM_PERIOD: usize = 8;
const BEAM_WIDTH: usize = 3;
const CLEARANCE: i32 = UNIT_HEIGHT + 4;
const OVERHANG: i32 = 3;
const PULLEY: i32 = 2;
const MOUTH_MARGIN: i32 = 2;

#[derive(Copy, Clone)]
pub(super) struct Column {
    pub x: i32,
    pub feet: i32,
    pub flat: bool,
}

pub(super) fn stairs(profile: &mut Vec<Column>, start: (i32, i32), direction: i32, drop: i32) {
    let (x, feet) = start;
    for offset in 0..drop + drop % STEP {
        profile.push(Column {
            x: x + direction * offset,
            feet: feet + (STEP * (offset / STEP + 1)).min(drop),
            flat: false,
        });
    }
}

pub(super) fn level(profile: &mut Vec<Column>, direction: i32, length: i32) {
    let Some(&last) = profile.last() else {
        return;
    };
    for offset in 1..=length {
        profile.push(Column {
            x: last.x + direction * offset,
            feet: last.feet,
            flat: true,
        });
    }
}

pub(super) fn ceiling(profile: &[Column], index: usize) -> i32 {
    let from = index.saturating_sub(HEAD_REACH);
    let to = (index + HEAD_REACH).min(profile.len() - 1);
    let highest = profile[from..=to]
        .iter()
        .map(|column| column.feet)
        .min()
        .unwrap_or(profile[index].feet);
    highest - SECTION + 1
}

pub(super) fn gallery(excavation: &mut Excavation, profile: &[Column]) {
    for (index, column) in profile.iter().enumerate() {
        excavation.column(column.x, ceiling(profile, index), column.feet);
    }
    for column in profile {
        excavation.set(column.x, column.feet + 1, Material::Wood);
    }
}

pub(super) fn is_roofed(terrain: &Terrain, profile: &[Column]) -> bool {
    profile.iter().enumerate().all(|(index, column)| {
        column.feet + 1 >= terrain.surface_at(column.x)
            && (!column.flat || roofed(terrain, column.x, ceiling(profile, index)))
    })
}

pub(super) fn exit_column(terrain: &Terrain, profile: &[Column], direction: i32) -> i32 {
    profile
        .iter()
        .enumerate()
        .find(|&(index, column)| ceiling(profile, index) > terrain.surface_at(column.x) + 1)
        .map_or(profile[profile.len() - 1].x, |(_, column)| column.x)
        + direction
}

pub(super) fn mouth_span(x: i32, direction: i32, far: i32) -> (i32, i32) {
    let near = x - direction * MOUTH_MARGIN;
    let far = far + direction * MOUTH_MARGIN;
    (near.min(far), near.max(far))
}

struct Mine {
    profile: Vec<Column>,
    ends: Vec<usize>,
    post: i32,
    x: i32,
    direction: i32,
}

impl Mine {
    fn excavation(&self, terrain: &Terrain) -> Excavation {
        let mut excavation = Excavation::default();
        gallery(&mut excavation, &self.profile);
        let flats = self
            .profile
            .iter()
            .enumerate()
            .filter(|(_, column)| column.flat);
        for (position, (index, column)) in flats.enumerate() {
            let y = ceiling(&self.profile, index) - 1;
            if position % BEAM_PERIOD < BEAM_WIDTH && y > terrain.surface_at(column.x) {
                excavation.set(column.x, y, Material::Wood);
            }
        }
        excavation
    }

    fn fits(&self, terrain: &Terrain, ground: &Ground) -> bool {
        is_roofed(terrain, &self.profile) && self.excavation(terrain).fits(ground)
    }
}

struct Sketch {
    x: i32,
    direction: i32,
    depth: i32,
    main: i32,
    drop: i32,
    side: i32,
}

fn reductions(drawn: i32, least: i32, step: i32) -> impl Iterator<Item = i32> + Clone {
    (0..)
        .map(move |turn| drawn - turn * step)
        .take_while(move |&value| value > least)
        .chain([least])
}

fn extend(terrain: &Terrain, ground: &Ground, mine: &mut Mine, sketch: &Sketch) {
    let direction = mine.direction;
    let tries = [sketch.drop, SIDE_DROP.0]
        .into_iter()
        .flat_map(|drop| [sketch.side, SIDE_LENGTH.0].map(|length| (drop, length)));
    for (drop, length) in tries {
        let mut longer = mine.profile.clone();
        let end = longer[longer.len() - 1];
        stairs(&mut longer, (end.x + direction, end.feet), direction, drop);
        level(&mut longer, direction, length);
        let candidate = Mine {
            profile: longer,
            ends: Vec::new(),
            ..*mine
        };
        if candidate.fits(terrain, ground) {
            mine.profile = candidate.profile;
            mine.ends.push(mine.profile.len());
            return;
        }
    }
}

fn plan(canvas: &Canvas, terrain: &Terrain, ground: &Ground, sketch: &Sketch) -> Option<Mine> {
    let &Sketch { x, direction, .. } = sketch;
    let span = mouth_span(x, direction, x + direction * DEPTH.0);
    if !is_free_mouth(canvas, terrain, x, span) {
        return None;
    }
    let feet = terrain.surface_at(x) - 1;
    for depth in reductions(sketch.depth, DEPTH.0, DEPTH_REDUCTION) {
        if feet + depth >= canvas.height() - BEDROCK_ROWS {
            continue;
        }
        let mut shortest = Vec::new();
        stairs(&mut shortest, (x, feet), direction, depth);
        level(&mut shortest, direction, SHORTEST_MAIN);
        let shortest = Mine {
            profile: shortest,
            ends: Vec::new(),
            post: x,
            x,
            direction,
        };
        if !shortest.fits(terrain, ground) {
            continue;
        }
        for length in reductions(sketch.main, SHORTEST_MAIN, MAIN_REDUCTION) {
            let mut profile = Vec::new();
            stairs(&mut profile, (x, feet), direction, depth);
            level(&mut profile, direction, length);
            let post = exit_column(terrain, &profile, direction);
            let ends = vec![profile.len()];
            let mut mine = Mine {
                profile,
                ends,
                post,
                x,
                direction,
            };
            if !is_free_mouth(canvas, terrain, x, mouth_span(x, direction, post))
                || !mine.fits(terrain, ground)
            {
                continue;
            }
            extend(terrain, ground, &mut mine, sketch);
            return Some(mine);
        }
    }
    None
}

fn headframe(canvas: &mut Canvas, terrain: &Terrain, mine: &Mine) -> i32 {
    let tip = mine.x + mine.direction * OVERHANG;
    let (left, right) = (tip.min(mine.post), tip.max(mine.post));
    let (ground, _) = terrain.span_surface(left, right);
    let beam = ground - CLEARANCE - PULLEY - 1;
    for y in beam..terrain.surface_at(mine.post) {
        canvas.set(mine.post, y, Material::Wood);
    }
    for x in left..=right {
        canvas.set(x, beam, Material::Wood);
    }
    for offset in 0..PULLEY {
        for row in 1..=PULLEY {
            canvas.set(tip + mine.direction * offset, beam + row, Material::Rock);
        }
    }
    beam
}

fn open(canvas: &mut Canvas, terrain: &mut Terrain, mine: &Mine) {
    mine.excavation(terrain).open(canvas, terrain);
    let mouth = (mine.x, terrain.surface_at(mine.x) - 1);
    let mut from = 0;
    let mut galleries = Vec::new();
    for &to in &mine.ends {
        galleries.push(
            mine.profile[from..to]
                .iter()
                .map(|column| (column.x, column.feet))
                .collect::<Vec<_>>(),
        );
        from = to;
    }
    terrain
        .occupied
        .push(mouth_span(mine.x, mine.direction, mine.post));
    let top = headframe(canvas, terrain, mine);
    terrain.works.push(Work {
        site: Site::around(SiteKind::Mine, &mine.profile, mouth, top),
        galleries,
    });
}

fn sketch(terrain: &Terrain, rng: &mut Rng) -> Sketch {
    let (first, last) = terrain.inland;
    Sketch {
        x: rng.range_i32(first, last),
        direction: if rng.chance(1, 2) { 1 } else { -1 },
        depth: rng.range_i32(DEPTH.0, DEPTH.1),
        main: rng.range_i32(MAIN_LENGTH.0, MAIN_LENGTH.1),
        drop: rng.range_i32(SIDE_DROP.0, SIDE_DROP.1),
        side: rng.range_i32(SIDE_LENGTH.0, SIDE_LENGTH.1),
    }
}

pub(super) fn dig(canvas: &mut Canvas, terrain: &mut Terrain, wet: &[bool], rng: &mut Rng) {
    let width = canvas.width();
    let wanted = if width >= DOUBLE_WIDTH {
        2
    } else {
        i32::from(width >= SURE_WIDTH)
    };
    for _ in 0..wanted {
        let ground = Ground::new(canvas, terrain, wet);
        let planned = (0..ATTEMPTS).find_map(|_| {
            let sketch = sketch(terrain, rng);
            plan(canvas, terrain, &ground, &sketch)
        });
        if let Some(mine) = planned {
            open(canvas, terrain, &mine);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::mapgen::caves::reaches;
    use crate::mapgen::{Canvas, SiteKind, Terrain, Work, draft};
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use crate::tuning::UNIT_HEIGHT;
    use sf_sim::Material;

    const SEEDS: u64 = 100;
    const MIN_MINE_PERCENT: u64 = 80;
    const MIN_DWELLING_PERCENT: u64 = 40;

    fn check_work(canvas: &Canvas, terrain: &Terrain, work: &Work, context: &str) {
        let (x, _) = work.galleries[0][0];
        let mouth = (x, terrain.surface_at(x) - 1);
        for gallery in &work.galleries {
            let end = gallery[gallery.len() - 1];
            assert!(
                reaches(canvas, mouth, end),
                "{context}: {end:?} unreachable from {mouth:?}"
            );
            for &(column, feet) in gallery {
                for row in feet - UNIT_HEIGHT + 1..=feet {
                    assert!(
                        !matches!(
                            canvas.get(column, row),
                            Material::Water | Material::Lava | Material::Oil | Material::Acid
                        ),
                        "{context}: liquid at {column},{row}"
                    );
                }
            }
        }
    }

    #[test]
    fn mines_and_dwellings_are_common_dry_and_open_from_their_mouth() {
        std::thread::scope(|scope| {
            for size in MapSize::ALL {
                scope.spawn(move || {
                    let settings = GameSettings {
                        map_size: size,
                        terrain: TerrainMode::Generated,
                        ..GameSettings::default()
                    };
                    let (mut mined, mut inhabited) = (0, 0);
                    for seed in 1..=SEEDS {
                        let (canvas, terrain) = draft(&settings, 4, seed);
                        let has = |kind| terrain.works.iter().any(|work| work.site.kind == kind);
                        mined += u64::from(has(SiteKind::Mine));
                        inhabited += u64::from(has(SiteKind::Dwelling));
                        for work in &terrain.works {
                            check_work(&canvas, &terrain, work, &format!("{size:?} {seed}"));
                        }
                    }
                    assert!(
                        mined * 100 >= SEEDS * MIN_MINE_PERCENT,
                        "{size:?}: {mined} mines"
                    );
                    assert!(
                        inhabited * 100 >= SEEDS * MIN_DWELLING_PERCENT,
                        "{size:?}: {inhabited} dwellings"
                    );
                });
            }
        });
    }
}
