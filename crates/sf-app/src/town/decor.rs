use crate::calendar::{Holiday, Theme};
use crate::gfx::{faded, mixed};
use crate::graphics::ParticleLevel;
use crate::season_view::{SeasonFall, season_tint, sky_color};
use crate::theme::theme;
use crate::town::cycle::TownPhase;
use crate::town::plan::{FIR_HEIGHT, FIR_TRUNK, GROUND_Y, TOWN_WIDTH, TreeKind};
use crate::town::villagers::Doing;
use crate::town::{Town, span, unit};
use sf_assets::{Rgba, SpriteId};
use sf_core::{Rng, hash32};
use sf_game::Season;
use sf_sim::Material;

const SKY_NEW_YEAR: u32 = 0x1a2444;
const SKY_HALLOWEEN: u32 = 0x2a3a66;
const VEIL_LOVE_AMOUNT: f32 = 0.18;
const VEIL_LOVE: u32 = 0xd08a55;
const GARLAND_COLORS: [u32; 4] = [0xe0381f, 0xffd23f, 0x6cb04a, 0x7fd0e8];
const GARLAND_STEP: i32 = 3;
const GARLAND_BLINK_SECONDS: f32 = 0.5;
const MAX_SPARKS: usize = 300;
const MAX_HEARTS: usize = 8;
const FLAG_STEP: i32 = 4;
const BAT_COUNT: usize = 4;
const EGG_COUNT: usize = 12;
const STAR_COUNT: u32 = 40;
const FLOWER_ODDS: u32 = 11;
const CALM_FIREWORK_SECONDS: f32 = 2.0;
const PARTY_FIREWORK_SECONDS: f32 = 0.35;
const SPARK_GRAVITY: f32 = 18.0;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Item {
    Rect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: Rgba,
    },
    Sprite {
        id: SpriteId,
        frame: usize,
        team: usize,
        x: i32,
        y: i32,
        mirrored: bool,
    },
}

fn rect(x: i32, y: i32, w: i32, h: i32, color: Rgba) -> Item {
    Item::Rect { x, y, w, h, color }
}

fn sprite(id: SpriteId, frame: usize, x: i32, y: i32) -> Item {
    Item::Sprite {
        id,
        frame,
        team: 0,
        x,
        y,
        mirrored: false,
    }
}

fn hex(value: u32) -> Rgba {
    Rgba::hex(value)
}

pub fn sky_for(theme_of_town: Theme) -> Rgba {
    match theme_of_town {
        Theme::Season(season) => sky_color(Some(season)),
        Theme::Holiday(Holiday::Noel) => sky_color(Some(Season::Hiver)),
        Theme::Holiday(Holiday::NouvelAn) => hex(SKY_NEW_YEAR),
        Theme::Holiday(Holiday::Halloween) => hex(SKY_HALLOWEEN),
        Theme::Holiday(Holiday::Paques) => sky_color(Some(Season::Printemps)),
        Theme::Holiday(Holiday::FeteNationale) => sky_color(Some(Season::Ete)),
        Theme::Holiday(Holiday::SaintValentin) => sky_color(None),
    }
}

pub fn veil_base(theme_of_town: Theme) -> Rgba {
    let background = theme().background;
    if theme_of_town == Theme::Holiday(Holiday::SaintValentin) {
        mixed(background, hex(VEIL_LOVE), VEIL_LOVE_AMOUNT)
    } else {
        background
    }
}

pub fn burst_palette(theme_of_town: Theme) -> Vec<Rgba> {
    match theme_of_town {
        Theme::Holiday(Holiday::Noel) => vec![hex(0xe0381f), hex(0x6cb04a), hex(0xffd23f)],
        Theme::Holiday(Holiday::Halloween) => vec![hex(0xff8a1f), hex(0x8a52d8), hex(0xff8a1f)],
        _ => vec![hex(0xc2a060), hex(0x82808a), hex(0x7a3a2a), hex(0xd9b46c)],
    }
}

fn fall_season(theme_of_town: Theme) -> Option<Season> {
    match theme_of_town {
        Theme::Season(Season::Ete) => None,
        Theme::Season(season) => Some(season),
        Theme::Holiday(Holiday::Noel) => Some(Season::Hiver),
        Theme::Holiday(Holiday::Paques) => Some(Season::Printemps),
        Theme::Holiday(_) => None,
    }
}

fn firework_palette(theme_of_town: Theme) -> Vec<Rgba> {
    match theme_of_town {
        Theme::Holiday(Holiday::FeteNationale) => vec![hex(0x2f6fe0), hex(0xfffaf0), hex(0xe0381f)],
        _ => vec![hex(0xffd23f), hex(0xfffaf0), hex(0xff8a1f), hex(0x7fd0e8)],
    }
}

#[derive(Copy, Clone, Debug)]
struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    color: Rgba,
}

#[derive(Copy, Clone, Debug)]
struct Heart {
    x: f32,
    y: f32,
    speed: f32,
    phase: f32,
}

pub struct Decor {
    theme: Theme,
    rng: Rng,
    windows: Vec<(i32, i32)>,
    stars: Vec<(i32, i32, Rgba)>,
    flowers: Vec<(i32, Rgba)>,
    eggs: Vec<i32>,
    sparks: Vec<Spark>,
    hearts: Vec<Heart>,
    firework_timer: f32,
    heart_timer: f32,
    fall: SeasonFall,
}

impl Decor {
    pub fn new(town: &Town, seed: u64) -> Decor {
        let key = seed as u32;
        Decor {
            theme: town.theme,
            rng: Rng::new(seed ^ 0x00DE_C0DE),
            windows: window_corners(town),
            stars: (0..STAR_COUNT)
                .map(|index| {
                    let x = (hash32(index, key, 1) % TOWN_WIDTH as u32) as i32;
                    let y = (hash32(index, key, 2) % 80) as i32;
                    let color = if index % 3 == 0 { 0xffd23f } else { 0xfffaf0 };
                    (x, y, hex(color))
                })
                .collect(),
            flowers: flower_cells(town, key),
            eggs: egg_cells(town, key),
            sparks: Vec::new(),
            hearts: Vec::new(),
            firework_timer: 0.0,
            heart_timer: 0.0,
            fall: SeasonFall::new(key | 1),
        }
    }

    pub fn fall(&self) -> &SeasonFall {
        &self.fall
    }

    pub fn advance(&mut self, dt: f32, phase: TownPhase, screen: (i32, i32), level: ParticleLevel) {
        self.fall
            .advance(dt, screen, fall_season(self.theme), level);
        self.advance_fireworks(dt, phase, level);
        self.advance_hearts(dt, phase);
    }

    fn advance_fireworks(&mut self, dt: f32, phase: TownPhase, level: ParticleLevel) {
        for spark in &mut self.sparks {
            spark.age += dt;
            spark.vy += SPARK_GRAVITY * dt;
            spark.x += spark.vx * dt;
            spark.y += spark.vy * dt;
        }
        self.sparks.retain(|spark| spark.age < spark.life);
        let interval = match (self.theme, phase) {
            (Theme::Holiday(Holiday::NouvelAn | Holiday::FeteNationale), TownPhase::Party) => {
                PARTY_FIREWORK_SECONDS
            }
            (Theme::Holiday(Holiday::NouvelAn), TownPhase::Calm) => CALM_FIREWORK_SECONDS,
            _ => {
                self.firework_timer = 0.0;
                return;
            }
        };
        self.firework_timer += dt;
        if self.firework_timer < interval || level == ParticleLevel::None {
            return;
        }
        self.firework_timer = 0.0;
        let palette = firework_palette(self.theme);
        let count = if level == ParticleLevel::Reduced {
            14
        } else {
            28
        };
        let (cx, cy) = (
            span(&mut self.rng, 40.0, 280.0),
            span(&mut self.rng, 20.0, 60.0),
        );
        let color = palette[self.rng.next_u32() as usize % palette.len()];
        for index in 0..count {
            if self.sparks.len() >= MAX_SPARKS {
                break;
            }
            let angle = index as f32 / count as f32 * std::f32::consts::TAU;
            let speed = span(&mut self.rng, 14.0, 24.0);
            self.sparks.push(Spark {
                x: cx,
                y: cy,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                age: 0.0,
                life: span(&mut self.rng, 0.8, 1.4),
                color,
            });
        }
    }

    fn advance_hearts(&mut self, dt: f32, phase: TownPhase) {
        for heart in &mut self.hearts {
            heart.y -= heart.speed * dt;
            heart.phase += dt * 2.0;
        }
        self.hearts.retain(|heart| heart.y > -6.0);
        let loving = self.theme == Theme::Holiday(Holiday::SaintValentin)
            && matches!(phase, TownPhase::Calm | TownPhase::Party);
        if !loving {
            return;
        }
        self.heart_timer += dt;
        if self.heart_timer >= 0.6 && self.hearts.len() < MAX_HEARTS {
            self.heart_timer = 0.0;
            self.hearts.push(Heart {
                x: span(&mut self.rng, 12.0, 308.0),
                y: GROUND_Y as f32 - 8.0,
                speed: span(&mut self.rng, 6.0, 10.0),
                phase: unit(&mut self.rng) * std::f32::consts::TAU,
            });
        }
    }

    pub fn behind_world(&self) -> Vec<Item> {
        match self.theme {
            Theme::Season(Season::Ete) | Theme::Holiday(Holiday::FeteNationale) => {
                disc(292, 18, &[2, 4, 6, 6, 4, 2], hex(0xffd23f))
            }
            Theme::Holiday(Holiday::Halloween) => {
                disc(48, 18, &[4, 6, 8, 10, 10, 10, 10, 8, 6, 4], hex(0xf2d89a))
            }
            Theme::Holiday(Holiday::NouvelAn) => self
                .stars
                .iter()
                .map(|(x, y, color)| rect(*x, *y, 1, 1, *color))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn on_world(&self, town: &Town, clock: f32) -> Vec<Item> {
        let mut items = Vec::new();
        match self.theme {
            Theme::Season(Season::Printemps) => {
                for (x, color) in &self.flowers {
                    items.push(rect(*x, GROUND_Y - 1, 1, 1, *color));
                }
            }
            Theme::Season(Season::Automne) => tint_leaves(town, &mut items),
            Theme::Holiday(Holiday::Noel) => {
                garlands(town, clock, &mut items);
                fir_trimmings(town, &mut items);
            }
            Theme::Holiday(Holiday::NouvelAn) => {
                for (x, y) in &self.windows {
                    items.push(rect(*x, *y, 3, 3, hex(0xffd23f)));
                }
            }
            Theme::Holiday(Holiday::Halloween) => {
                for door in town.plan.doors() {
                    items.push(sprite(SpriteId::TownPumpkin, 0, door.x + 3, GROUND_Y - 6));
                }
            }
            Theme::Holiday(Holiday::Paques) => {
                for (index, x) in self.eggs.iter().enumerate() {
                    items.push(Item::Sprite {
                        id: SpriteId::TownEgg,
                        frame: 0,
                        team: index % 8,
                        x: *x,
                        y: GROUND_Y - 4,
                        mirrored: false,
                    });
                }
            }
            Theme::Holiday(Holiday::FeteNationale) => flags(town, clock, &mut items),
            _ => {}
        }
        items
    }

    pub fn above(&self, phase: TownPhase, clock: f32) -> Vec<Item> {
        let mut items = Vec::new();
        for spark in &self.sparks {
            let alpha = (1.0 - spark.age / spark.life).clamp(0.0, 1.0);
            items.push(rect(
                spark.x as i32,
                spark.y as i32,
                1,
                1,
                faded(spark.color, alpha),
            ));
        }
        for heart in &self.hearts {
            let x = heart.x + heart.phase.sin() * 3.0;
            items.push(sprite(SpriteId::TownHeart, 0, x as i32, heart.y as i32));
        }
        if self.theme == Theme::Holiday(Holiday::Halloween) && phase == TownPhase::Calm {
            for index in 0..BAT_COUNT {
                let speed = 14.0 + 3.0 * index as f32;
                let travelled = (clock * speed + 90.0 * index as f32) % (TOWN_WIDTH as f32 + 60.0);
                let rightwards = index % 2 == 0;
                let x = if rightwards {
                    travelled - 30.0
                } else {
                    TOWN_WIDTH as f32 + 30.0 - travelled
                };
                let y = 30.0 + 9.0 * index as f32 + (clock * 2.0 + index as f32).sin() * 4.0;
                items.push(Item::Sprite {
                    id: SpriteId::TownBat,
                    frame: (clock * 6.0) as usize % 2,
                    team: 0,
                    x: x as i32,
                    y: y as i32,
                    mirrored: !rightwards,
                });
            }
        }
        items
    }
}

fn disc(x: i32, y: i32, widths: &[i32], color: Rgba) -> Vec<Item> {
    let tallest = widths.iter().copied().max().unwrap_or(0);
    widths
        .iter()
        .enumerate()
        .map(|(row, width)| rect(x + (tallest - width) / 2, y + row as i32, *width, 1, color))
        .collect()
}

fn window_corners(town: &Town) -> Vec<(i32, i32)> {
    let mut corners = Vec::new();
    for y in 0..GROUND_Y {
        for x in 0..TOWN_WIDTH {
            let ice = |dx: i32, dy: i32| town.plan.material(x + dx, y + dy) == Material::Ice;
            if ice(0, 0) && !ice(-1, 0) && !ice(0, -1) {
                corners.push((x, y));
            }
        }
    }
    corners
}

fn flower_cells(town: &Town, key: u32) -> Vec<(i32, Rgba)> {
    const COLORS: [u32; 3] = [0xffd23f, 0xfffaf0, 0xd08a55];
    (0..TOWN_WIDTH)
        .filter(|x| hash32(*x as u32, key, 7).is_multiple_of(FLOWER_ODDS))
        .filter(|x| town.plan.material(*x, GROUND_Y - 1) == Material::Empty)
        .map(|x| {
            (
                x,
                hex(COLORS[hash32(x as u32, key, 8) as usize % COLORS.len()]),
            )
        })
        .collect()
}

fn egg_cells(town: &Town, key: u32) -> Vec<i32> {
    let mut eggs = Vec::new();
    for attempt in 0..200u32 {
        if eggs.len() >= EGG_COUNT {
            break;
        }
        let x = 8 + (hash32(attempt, key, 9) % 300) as i32;
        let free = (x..x + 3).all(|cell| town.plan.material(cell, GROUND_Y - 1) == Material::Empty);
        let apart = eggs.iter().all(|other: &i32| (other - x).abs() > 4);
        if free && apart {
            eggs.push(x);
        }
    }
    eggs
}

fn tint_leaves(town: &Town, items: &mut Vec<Item>) {
    let tint = faded(season_tint(Season::Automne), 0.5);
    for tree in town
        .plan
        .trees
        .iter()
        .filter(|tree| tree.kind == TreeKind::Round)
    {
        let center = tree.crown_center();
        for y in center.y - tree.radius..=center.y + tree.radius {
            let mut run_start: Option<i32> = None;
            for x in tree.x - tree.radius..=tree.x + 2 + tree.radius {
                let leaf = town.world.material(x, y) == Material::Leaves;
                match (leaf, run_start) {
                    (true, None) => run_start = Some(x),
                    (false, Some(start)) => {
                        items.push(rect(start, y, x - start, 1, tint));
                        run_start = None;
                    }
                    _ => {}
                }
            }
        }
    }
}

fn garlands(town: &Town, clock: f32, items: &mut Vec<Item>) {
    let blink = (clock / GARLAND_BLINK_SECONDS) as i32;
    for building in &town.plan.buildings {
        let mut x = building.x;
        while x <= building.right() {
            if let Some(roof) = building.roof_y(x) {
                let pick = ((x / GARLAND_STEP + blink) as usize) % GARLAND_COLORS.len();
                items.push(rect(x, roof + 1, 1, 1, hex(GARLAND_COLORS[pick])));
            }
            x += GARLAND_STEP;
        }
    }
}

fn fir_trimmings(town: &Town, items: &mut Vec<Item>) {
    let Some(fir) = town
        .plan
        .trees
        .iter()
        .find(|tree| tree.kind == TreeKind::Fir)
    else {
        return;
    };
    let apex = GROUND_Y - FIR_TRUNK - FIR_HEIGHT;
    for row in (2..FIR_HEIGHT).step_by(3) {
        let half = 1 + row * (fir.radius - 1) / (FIR_HEIGHT - 1);
        let offset = hash32(row as u32, fir.x as u32, 3) as i32 % (2 * half);
        let color = if row % 2 == 0 { 0xe0381f } else { 0xffd23f };
        items.push(rect(
            fir.x + 1 - half + offset,
            apex + row,
            1,
            1,
            hex(color),
        ));
    }
    items.push(sprite(SpriteId::TownStar, 0, fir.x - 1, apex - 4));
}

fn flags(town: &Town, clock: f32, items: &mut Vec<Item>) {
    let shift = (clock * 2.0) as usize;
    for pair in town.plan.buildings.windows(2) {
        let (left, right) = (&pair[0], &pair[1]);
        let from = (
            left.right() + 1,
            left.roof_y(left.right()).unwrap_or(left.top),
        );
        let to = (right.x - 1, right.roof_y(right.x).unwrap_or(right.top));
        let length = (to.0 - from.0).max(1);
        for step in 0..=length {
            let t = step as f32 / length as f32;
            let sag = (4.0 * t * (1.0 - t) * 3.0) as i32;
            let y = from.1 + ((to.1 - from.1) as f32 * t) as i32 + sag;
            let x = from.0 + step;
            items.push(rect(x, y, 1, 1, hex(0x16121c)));
            if step % FLAG_STEP == 1 {
                let frame = (step as usize / FLAG_STEP as usize + shift) % 3;
                items.push(sprite(SpriteId::TownFlag, frame, x - 1, y + 1));
            }
        }
    }
}

pub fn villager_items(town: &Town) -> Vec<Item> {
    let mut items = Vec::new();
    let alert = town.phase() == TownPhase::Alert;
    for villager in town.crowd.visible() {
        let (id, frame) = match villager.doing {
            Doing::Run => (
                SpriteId::TownVillagerRun,
                (villager.clock * 10.0) as usize % 2,
            ),
            Doing::Work => (
                SpriteId::TownVillagerWork,
                (villager.clock * 4.0) as usize % 2,
            ),
            Doing::Cheer => (
                SpriteId::TownVillagerCheer,
                (villager.clock * 5.0) as usize % 2,
            ),
            Doing::Walk => (
                SpriteId::TownVillagerWalk,
                (villager.clock * 6.0) as usize % 2,
            ),
            Doing::Idle | Doing::Look => (SpriteId::TownVillagerWalk, 0),
        };
        let x = villager.x.round() as i32 - 2;
        let y = villager.feet_y() - 7 - villager.jump.round() as i32;
        items.push(Item::Sprite {
            id,
            frame,
            team: villager.team.index(),
            x,
            y,
            mirrored: villager.dir < 0.0,
        });
        if alert {
            let red = hex(0xe0381f);
            items.push(rect(x + 2, y - 6, 1, 2, red));
            items.push(rect(x + 2, y - 3, 1, 1, red));
        }
    }
    items
}

pub fn raid_items(town: &Town) -> Vec<Item> {
    let mut items = Vec::new();
    for bomb in town.raid.bombs() {
        items.push(sprite(
            SpriteId::TownBomb,
            0,
            bomb.x as i32 - 1,
            bomb.y as i32,
        ));
    }
    for bomber in town.raid.bombers().iter().filter(|bomber| bomber.launched) {
        items.push(Item::Sprite {
            id: SpriteId::TownBomber,
            frame: (town.clock * 20.0) as usize % 2,
            team: 0,
            x: bomber.x as i32 - 7,
            y: bomber.y as i32 - 2,
            mirrored: !bomber.facing_right(),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::Season;

    fn town(theme: Theme) -> Town {
        Town::new(11, theme, false)
    }

    fn sprites_of(items: &[Item], wanted: SpriteId) -> usize {
        items
            .iter()
            .filter(|item| matches!(item, Item::Sprite { id, .. } if *id == wanted))
            .count()
    }

    #[test]
    fn every_theme_has_a_flat_sky() {
        let themes = [
            Theme::Holiday(Holiday::Noel),
            Theme::Holiday(Holiday::NouvelAn),
            Theme::Holiday(Holiday::Halloween),
            Theme::Holiday(Holiday::Paques),
            Theme::Holiday(Holiday::FeteNationale),
            Theme::Holiday(Holiday::SaintValentin),
            Theme::Season(Season::Hiver),
        ];
        for theme in themes {
            assert_eq!(sky_for(theme).a, 255);
        }
        assert_eq!(
            sky_for(Theme::Holiday(Holiday::NouvelAn)),
            hex(SKY_NEW_YEAR)
        );
        assert_eq!(
            sky_for(Theme::Holiday(Holiday::Halloween)),
            hex(SKY_HALLOWEEN)
        );
        assert_ne!(
            sky_for(Theme::Holiday(Holiday::Halloween)),
            sky_for(Theme::Season(Season::Automne))
        );
    }

    #[test]
    fn halloween_puts_a_pumpkin_at_every_door() {
        let town = town(Theme::Holiday(Holiday::Halloween));
        let decor = Decor::new(&town, 1);
        let items = decor.on_world(&town, 0.0);
        assert_eq!(
            sprites_of(&items, SpriteId::TownPumpkin),
            town.plan.doors().len()
        );
    }

    #[test]
    fn christmas_lights_blink() {
        let town = town(Theme::Holiday(Holiday::Noel));
        let decor = Decor::new(&town, 1);
        let first = decor.on_world(&town, 0.0);
        let later = decor.on_world(&town, GARLAND_BLINK_SECONDS);
        assert_ne!(first, later);
        assert_eq!(sprites_of(&first, SpriteId::TownStar), 1);
    }

    #[test]
    fn fireworks_follow_the_party_on_bastille_day() {
        let town = town(Theme::Holiday(Holiday::FeteNationale));
        let mut decor = Decor::new(&town, 1);
        for _ in 0..180 {
            decor.advance(
                1.0 / 60.0,
                TownPhase::Calm,
                (640, 360),
                ParticleLevel::Normal,
            );
        }
        assert!(decor.above(TownPhase::Calm, 0.0).is_empty());
        for _ in 0..180 {
            decor.advance(
                1.0 / 60.0,
                TownPhase::Party,
                (640, 360),
                ParticleLevel::Normal,
            );
        }
        assert!(decor.above(TownPhase::Party, 0.0).len() > 20);
        assert!(!flags_of(&town).is_empty());
    }

    fn flags_of(town: &Town) -> Vec<Item> {
        let mut items = Vec::new();
        flags(town, 0.0, &mut items);
        items
    }

    #[test]
    fn new_year_fireworks_also_light_the_calm() {
        let town = town(Theme::Holiday(Holiday::NouvelAn));
        let mut decor = Decor::new(&town, 1);
        for _ in 0..(3 * 60) {
            decor.advance(
                1.0 / 60.0,
                TownPhase::Calm,
                (640, 360),
                ParticleLevel::Normal,
            );
        }
        assert!(!decor.above(TownPhase::Calm, 0.0).is_empty());
        assert!(!decor.windows.is_empty());
        assert_eq!(decor.behind_world().len(), STAR_COUNT as usize);
    }

    #[test]
    fn hearts_rise_only_when_loving() {
        let town = town(Theme::Holiday(Holiday::SaintValentin));
        let mut decor = Decor::new(&town, 1);
        for _ in 0..(5 * 60) {
            decor.advance(
                1.0 / 60.0,
                TownPhase::Raid,
                (640, 360),
                ParticleLevel::Normal,
            );
        }
        assert_eq!(
            sprites_of(&decor.above(TownPhase::Raid, 0.0), SpriteId::TownHeart),
            0
        );
        for _ in 0..(5 * 60) {
            decor.advance(
                1.0 / 60.0,
                TownPhase::Calm,
                (640, 360),
                ParticleLevel::Normal,
            );
        }
        assert!(sprites_of(&decor.above(TownPhase::Calm, 0.0), SpriteId::TownHeart) > 3);
    }

    #[test]
    fn bats_fly_in_the_calm_only() {
        let town = town(Theme::Holiday(Holiday::Halloween));
        let decor = Decor::new(&town, 1);
        assert_eq!(
            sprites_of(&decor.above(TownPhase::Calm, 3.0), SpriteId::TownBat),
            BAT_COUNT
        );
        assert_eq!(
            sprites_of(&decor.above(TownPhase::Raid, 3.0), SpriteId::TownBat),
            0
        );
    }

    #[test]
    fn villagers_are_drawn_standing_on_their_feet() {
        let town = town(Theme::Season(Season::Ete));
        let items = villager_items(&town);
        assert_eq!(items.len(), town.crowd.visible().count());
        for (item, villager) in items.iter().zip(town.crowd.visible()) {
            let Item::Sprite { y, .. } = item else {
                panic!("sprite attendu");
            };
            assert_eq!(*y + 7, villager.feet_y());
        }
    }

    #[test]
    fn spring_has_flowers_and_easter_has_eggs() {
        let spring = town(Theme::Season(Season::Printemps));
        assert!(Decor::new(&spring, 1).on_world(&spring, 0.0).len() > 5);
        let easter = town(Theme::Holiday(Holiday::Paques));
        let eggs = Decor::new(&easter, 1).on_world(&easter, 0.0);
        assert_eq!(sprites_of(&eggs, SpriteId::TownEgg), EGG_COUNT);
    }
}
