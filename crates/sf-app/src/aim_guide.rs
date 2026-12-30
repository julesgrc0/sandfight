use crate::layout::Rect;
use crate::theme::theme;
use sf_assets::Rgba;
use sf_core::IVec2;
#[cfg(test)]
use sf_game::tuning::GIRDER_RANGE;
use sf_game::tuning::STAIRS_RANGE;
use sf_game::{
    AimGuide, Aiming, BUILD_RANGE, Behavior, BuildingKind, CRATE_AMMO, CRATE_HEAL, CrateKind, Game,
    POWER_TICKS, Phase, Trajectory, VehicleKind, WallPreview, WeaponKind, aim_trajectory,
    sight_line, wall_preview,
};
use sf_lang::{fill, tr};
use sf_sim::{Cell, Material, RenderPalette};

pub const SHORT_TICKS: u32 = 25;
pub const FULL_TICKS: u32 = 400;
pub const REFERENCE_POWER: u32 = POWER_TICKS / 2;
pub const SHORT_SIGHT: i32 = 30;
pub const DOT_SPACING_TICKS: usize = 3;
pub const GAUGE_WIDTH: i32 = 20;
pub const GAUGE_HEIGHT: i32 = 2;
pub const WALL_PREVIEW_ALPHA: u8 = 180;
pub const REFUSED_TINT: Rgba = Rgba {
    r: 0xff,
    g: 0x5a,
    b: 0x48,
    a: WALL_PREVIEW_ALPHA,
};
pub const RING_ALPHA: u8 = 90;
const RING_SPACING: f32 = 4.0;
const TINT_STEPS: f32 = 6.0;
const CROSS_OFFSETS: [(i32, i32); 5] = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuideShape {
    Arc(Trajectory),
    Line { from: IVec2, to: IVec2 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GuideKey {
    unit: u8,
    at: IVec2,
    aim_tenths: i32,
    facing: i32,
    power: u32,
    wind: i32,
    weapon: WeaponKind,
    fuse_seconds: u8,
    target: Option<IVec2>,
    mode: AimGuide,
}

impl GuideKey {
    fn of(game: &Game, mode: AimGuide) -> Option<GuideKey> {
        if mode == AimGuide::Off || game.phase() != Phase::Action {
            return None;
        }
        let unit = game.units().get(usize::from(game.active_unit()?))?;
        if let Some(vehicle) = game.vehicle_of(unit.id) {
            return (vehicle.kind == VehicleKind::Tank).then(|| GuideKey {
                unit: unit.id,
                at: vehicle.muzzle(),
                aim_tenths: vehicle.aim_tenths,
                facing: vehicle.facing.sign(),
                power: 0,
                wind: game.wind(),
                weapon: WeaponKind::Rocket,
                fuse_seconds: game.fuse_seconds(),
                target: None,
                mode,
            });
        }
        let weapon = game.selected_weapon();
        if weapon == WeaponKind::RockWall {
            return None;
        }
        let power = match weapon.spec().aiming {
            Aiming::AngleAndPower | Aiming::TargetAndPower if game.charging() => {
                game.power().max(1)
            }
            Aiming::AngleAndPower | Aiming::TargetAndPower => REFERENCE_POWER,
            Aiming::Angle => 0,
            _ => return None,
        };
        Some(GuideKey {
            unit: unit.id,
            at: unit.center(),
            aim_tenths: unit.aim_degrees * 10,
            facing: unit.facing.sign(),
            power,
            wind: game.wind(),
            weapon,
            fuse_seconds: game.fuse_seconds(),
            target: game.target(),
            mode,
        })
    }

    fn shape(&self, game: &Game) -> Option<GuideShape> {
        let unit = game.units().get(usize::from(self.unit))?;
        let full = self.mode == AimGuide::Full;
        Some(match self.weapon.spec().aiming {
            Aiming::AngleAndPower | Aiming::TargetAndPower => {
                let ticks = if full { FULL_TICKS } else { SHORT_TICKS };
                GuideShape::Arc(aim_trajectory(game, unit, self.weapon, self.power, ticks))
            }
            _ => {
                let reach = (!full).then_some(SHORT_SIGHT);
                let (from, to) = sight_line(game, unit, reach);
                GuideShape::Line { from, to }
            }
        })
    }
}

#[derive(Default)]
pub struct AimGuideCache {
    key: Option<GuideKey>,
    shape: Option<GuideShape>,
    computations: u32,
}

impl AimGuideCache {
    pub fn refresh(
        &mut self,
        game: &Game,
        mode: AimGuide,
        local_turn: bool,
    ) -> Option<&GuideShape> {
        let key = GuideKey::of(game, mode).filter(|_| local_turn);
        if key != self.key {
            self.shape = key.and_then(|key| key.shape(game));
            self.key = key;
            self.computations += 1;
        }
        self.shape.as_ref()
    }

    pub fn computations(&self) -> u32 {
        self.computations
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WallKey {
    unit: u8,
    at: IVec2,
    aim_degrees: i32,
    facing: i32,
    weapon: WeaponKind,
    ammo: i8,
    tick: u64,
    target: Option<IVec2>,
    hovered: Option<IVec2>,
}

impl WallKey {
    fn of(game: &Game, hovered: Option<IVec2>) -> Option<WallKey> {
        let weapon = game.selected_weapon();
        let previewed = matches!(weapon, WeaponKind::RockWall | WeaponKind::Girder)
            || matches!(
                weapon.behavior(),
                Behavior::Build(_) | Behavior::Stairs | Behavior::Fort
            );
        if !previewed {
            return None;
        }
        let unit = game.units().get(usize::from(game.active_unit()?))?;
        Some(WallKey {
            unit: unit.id,
            at: unit.center(),
            aim_degrees: unit.aim_degrees,
            facing: unit.facing.sign(),
            weapon,
            ammo: game.ammo(unit.id, weapon),
            tick: game.tick(),
            target: game.target(),
            hovered,
        })
    }
}

#[derive(Default)]
pub struct WallPreviewCache {
    key: Option<WallKey>,
    preview: Option<WallPreview>,
    computations: u32,
}

impl WallPreviewCache {
    pub fn refresh(
        &mut self,
        game: &Game,
        local_turn: bool,
        hovered: Option<IVec2>,
    ) -> Option<&WallPreview> {
        let key = WallKey::of(game, hovered).filter(|_| local_turn);
        if key != self.key {
            self.preview = key.and_then(|_| wall_preview(game, hovered));
            self.key = key;
            self.computations += 1;
        }
        self.preview.as_ref()
    }

    pub fn computations(&self) -> u32 {
        self.computations
    }
}

pub fn shows_crosshair(preview: Option<&WallPreview>) -> bool {
    preview.is_none_or(|preview| !preview.allowed)
}

pub fn preview_strips(preview: &WallPreview, seed: u64, palette: &RenderPalette) -> Vec<WallStrip> {
    let mut strips = wall_strips(&preview.cells, seed, palette);
    if !preview.allowed {
        for strip in &mut strips {
            strip.tint = REFUSED_TINT;
        }
    }
    strips
}

pub fn girder_ring(game: &Game, local_turn: bool) -> Option<IVec2> {
    if !local_turn || game.phase() != Phase::Action || game.selected_weapon() != WeaponKind::Girder
    {
        return None;
    }
    let unit = game.units().get(usize::from(game.active_unit()?))?;
    (unit.alive && game.vehicle_of(unit.id).is_none()).then(|| unit.center())
}

pub fn building_rings(game: &Game, local_turn: bool, hovered: Option<IVec2>) -> Vec<(IVec2, i32)> {
    let kind = match game.selected_weapon().behavior() {
        Behavior::Build(kind) => Some(kind),
        Behavior::Stairs => None,
        _ => return Vec::new(),
    };
    if !local_turn || game.phase() != Phase::Action {
        return Vec::new();
    }
    let builder = game
        .active_unit()
        .and_then(|id| game.units().get(usize::from(id)))
        .filter(|unit| unit.alive && game.vehicle_of(unit.id).is_none());
    let Some(unit) = builder else {
        return Vec::new();
    };
    let Some(kind) = kind else {
        return vec![(unit.center(), STAIRS_RANGE)];
    };
    let reach = (unit.center(), BUILD_RANGE);
    let ringed = game
        .target()
        .or(hovered)
        .filter(|_| kind != BuildingKind::Fan);
    let site = ringed.map(|foot| {
        let rect = kind.site(foot);
        let center = IVec2 {
            x: (rect.min_x + rect.max_x + 1) / 2,
            y: (rect.min_y + rect.max_y + 1) / 2,
        };
        (center, kind.radius())
    });
    std::iter::once(reach).chain(site).collect()
}

pub fn ring_cells(center: IVec2, radius: i32) -> impl Iterator<Item = IVec2> {
    let radius = radius as f32;
    let count = (std::f32::consts::TAU * radius / RING_SPACING).round() as u32;
    (0..count).map(move |index| {
        let angle = std::f32::consts::TAU * index as f32 / count as f32;
        IVec2 {
            x: center.x + (radius * angle.cos()).round() as i32,
            y: center.y + (radius * angle.sin()).round() as i32,
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallStrip {
    pub at: IVec2,
    pub length: i32,
    pub tint: Rgba,
}

pub fn wall_strips(cells: &[IVec2], seed: u64, palette: &RenderPalette) -> Vec<WallStrip> {
    let mut cells = cells.to_vec();
    sf_core::sort_by_rank(&mut cells, |cell| {
        [i64::from(cell.y), i64::from(cell.x), 0, 0]
    });
    let mut strips: Vec<WallStrip> = Vec::new();
    for at in cells {
        let rock = Cell::spawn(Material::Rock, at.x, at.y, seed);
        let [r, g, b, _] = palette.rgba(rock, at.x, at.y);
        let tint = Rgba {
            r,
            g,
            b,
            a: WALL_PREVIEW_ALPHA,
        };
        match strips.last_mut() {
            Some(last)
                if last.at.y == at.y && last.at.x + last.length == at.x && last.tint == tint =>
            {
                last.length += 1;
            }
            _ => strips.push(WallStrip {
                at,
                length: 1,
                tint,
            }),
        }
    }
    strips
}

#[derive(Default)]
pub struct PowerMarks {
    marks: Vec<Option<u32>>,
    last_charge: u32,
}

impl PowerMarks {
    pub fn observe(&mut self, game: &Game) {
        if game.charging() {
            self.last_charge = game.power().max(1);
        }
    }

    pub fn fired(&mut self, player: u8) {
        let index = usize::from(player);
        if self.marks.len() <= index {
            self.marks.resize(index + 1, None);
        }
        self.marks[index] = Some(self.last_charge.clamp(1, POWER_TICKS));
        self.last_charge = 0;
    }

    pub fn mark(&self, player: u8) -> Option<u32> {
        self.marks.get(usize::from(player)).copied().flatten()
    }
}

pub fn power_fraction(power: u32) -> f32 {
    power.min(POWER_TICKS) as f32 / POWER_TICKS as f32
}

pub fn power_percent(power: u32) -> u32 {
    (power.min(POWER_TICKS) * 100 + POWER_TICKS / 2) / POWER_TICKS
}

pub fn gauge_tint(fraction: f32) -> Rgba {
    let colors = theme();
    let step = (fraction.clamp(0.0, 1.0) * TINT_STEPS).round() / TINT_STEPS;
    if step <= 0.5 {
        crate::gfx::mixed(colors.accent, colors.button_pressed, step * 2.0)
    } else {
        crate::gfx::mixed(colors.button_pressed, colors.danger, (step - 0.5) * 2.0)
    }
}

pub fn guide_dots(guide: &GuideShape) -> Vec<(i32, i32)> {
    match guide {
        GuideShape::Arc(path) => {
            let mut dots: Vec<(i32, i32)> = path
                .points
                .iter()
                .skip(DOT_SPACING_TICKS - 1)
                .step_by(DOT_SPACING_TICKS)
                .map(|point| (point.x, point.y))
                .collect();
            if let Some(impact) = path.impact {
                dots.extend(CROSS_OFFSETS.map(|(dx, dy)| (impact.x + dx, impact.y + dy)));
            }
            dots
        }
        GuideShape::Line { from, to } => {
            let (dx, dy) = ((to.x - from.x) as f32, (to.y - from.y) as f32);
            let length = dx.hypot(dy);
            let steps = (length / DOT_SPACING_TICKS as f32) as i32;
            (1..=steps)
                .map(|step| {
                    let t = (step * DOT_SPACING_TICKS as i32) as f32 / length;
                    (
                        from.x + (dx * t).round() as i32,
                        from.y + (dy * t).round() as i32,
                    )
                })
                .collect()
        }
    }
}

pub struct GaugeRects {
    pub frame: Rect,
    pub track: Rect,
    pub fill: Rect,
    pub mark: Option<Rect>,
}

pub fn gauge_rects(
    center_x: i32,
    top: i32,
    zoom: f32,
    power: u32,
    mark: Option<u32>,
) -> GaugeRects {
    let unit = zoom.round().max(1.0) as i32;
    let inner_width = GAUGE_WIDTH * unit;
    let inner_height = GAUGE_HEIGHT * unit;
    let frame = Rect {
        x: center_x - inner_width / 2 - unit,
        y: top,
        w: inner_width + 2 * unit,
        h: inner_height + 2 * unit,
    };
    let track = Rect {
        x: frame.x + unit,
        y: frame.y + unit,
        w: inner_width,
        h: inner_height,
    };
    let fill = Rect {
        w: (inner_width as f32 * power_fraction(power)).round() as i32,
        ..track
    };
    let mark = mark.map(|power| Rect {
        x: track.x + (inner_width as f32 * power_fraction(power)).round() as i32 - unit / 2,
        y: frame.y - unit,
        w: unit,
        h: frame.h + 2 * unit,
    });
    GaugeRects {
        frame,
        track,
        fill,
        mark,
    }
}

pub fn crate_message(kind: CrateKind) -> String {
    match kind {
        CrateKind::Health => fill(tr("+{0} PV"), &[&CRATE_HEAL]),
        CrateKind::Ammo(weapon) => fill(tr("+{0} {1}"), &[&CRATE_AMMO, &tr(weapon.spec().name_fr)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::mapgen::generate;
    use sf_game::{Buttons, GameSettings, MapSize, TerrainMode, TickInput};

    fn battle(aim_guide: AimGuide) -> Game {
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            wind: false,
            aim_guide,
            ..GameSettings::default()
        };
        let world = generate(&settings, 2, 7);
        let mut game = Game::new(settings, 2, &world, 7);
        for _ in 0..1200 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game
    }

    fn press(game: &mut Game, buttons: Buttons) {
        game.step(&TickInput {
            buttons,
            commands: Vec::new(),
        });
    }

    #[test]
    fn short_guide_flies_at_most_twenty_five_ticks() {
        let game = battle(AimGuide::Short);
        let mut cache = AimGuideCache::default();
        let Some(GuideShape::Arc(path)) = cache.refresh(&game, AimGuide::Short, true) else {
            panic!("no arc");
        };
        assert!(path.points.len() <= SHORT_TICKS as usize);
    }

    #[test]
    fn full_guide_ends_at_the_impact() {
        let game = battle(AimGuide::Full);
        let mut cache = AimGuideCache::default();
        let Some(GuideShape::Arc(path)) = cache.refresh(&game, AimGuide::Full, true) else {
            panic!("no arc");
        };
        assert_eq!(path.points.last().copied(), path.impact);
    }

    #[test]
    fn off_and_foreign_turns_show_nothing() {
        let game = battle(AimGuide::Off);
        let mut cache = AimGuideCache::default();
        assert!(cache.refresh(&game, AimGuide::Off, true).is_none());
        assert!(cache.refresh(&game, AimGuide::Full, false).is_none());
    }

    #[test]
    fn cache_is_reused_until_the_angle_changes() {
        let mut game = battle(AimGuide::Full);
        let mut cache = AimGuideCache::default();
        cache.refresh(&game, AimGuide::Full, true);
        let first = cache.computations();
        press(&mut game, Buttons::empty());
        cache.refresh(&game, AimGuide::Full, true);
        assert_eq!(cache.computations(), first);
        press(&mut game, Buttons::UP);
        cache.refresh(&game, AimGuide::Full, true);
        assert_eq!(cache.computations(), first + 1);
    }

    fn holding_a_wall(aim_guide: AimGuide) -> Game {
        let mut game = battle(aim_guide);
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::RockWall)],
        });
        assert_eq!(game.selected_weapon(), WeaponKind::RockWall);
        game
    }

    #[test]
    fn the_wall_is_previewed_even_without_an_aim_guide() {
        for mode in AimGuide::ALL {
            let game = holding_a_wall(mode);
            let mut cache = WallPreviewCache::default();
            let cells = cache.refresh(&game, true, None).expect("preview").clone();
            assert!(!cells.cells.is_empty());
            assert_eq!(Some(cells), wall_preview(&game, None));
        }
    }

    #[test]
    fn the_wall_is_previewed_only_on_a_local_turn() {
        let game = holding_a_wall(AimGuide::Full);
        let mut cache = WallPreviewCache::default();
        assert_eq!(cache.refresh(&game, false, None), None);
        assert!(cache.refresh(&game, true, None).is_some());
        assert_eq!(cache.refresh(&game, false, None), None);
    }

    #[test]
    fn a_building_site_is_previewed_under_the_pointer() {
        let mut game = battle(AimGuide::Full);
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::Turret)],
        });
        assert_eq!(game.selected_weapon(), WeaponKind::Turret);
        let hovered = Some(IVec2 { x: 100, y: 50 });
        let mut cache = WallPreviewCache::default();
        let preview = cache.refresh(&game, true, hovered).expect("preview");
        assert_eq!(preview.cells.len(), 11 * 12);
    }

    #[test]
    fn the_crosshair_gives_way_to_the_wall_preview_only() {
        let mut game = holding_a_wall(AimGuide::Full);
        let mut cache = WallPreviewCache::default();
        assert!(!shows_crosshair(cache.refresh(&game, true, None)));
        assert!(shows_crosshair(cache.refresh(&game, false, None)));
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::Rocket)],
        });
        assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
        assert!(shows_crosshair(cache.refresh(&game, true, None)));
    }

    #[test]
    fn the_wall_preview_replaces_the_dotted_line() {
        let game = holding_a_wall(AimGuide::Full);
        let mut cache = AimGuideCache::default();
        assert_eq!(cache.refresh(&game, AimGuide::Full, true), None);
    }

    #[test]
    fn the_wall_preview_is_computed_once_per_tick() {
        let mut game = holding_a_wall(AimGuide::Off);
        let mut cache = WallPreviewCache::default();
        cache.refresh(&game, true, None);
        cache.refresh(&game, true, None);
        assert_eq!(cache.computations(), 1);
        press(&mut game, Buttons::UP);
        cache.refresh(&game, true, None);
        assert_eq!(cache.computations(), 2);
    }

    #[test]
    fn wall_strips_have_the_colors_of_the_built_rock() {
        let mut game = holding_a_wall(AimGuide::Off);
        let palette = RenderPalette::standard();
        let cells = wall_preview(&game, None).expect("preview").cells;
        let strips = wall_strips(&cells, game.world().seed(), &palette);
        press(&mut game, Buttons::FIRE);
        let covered: i32 = strips.iter().map(|strip| strip.length).sum();
        assert_eq!(covered as usize, cells.len());
        assert!(strips.len() < cells.len());
        for strip in &strips {
            assert_eq!(strip.tint.a, WALL_PREVIEW_ALPHA);
            for x in strip.at.x..strip.at.x + strip.length {
                let built = game.world().get(x, strip.at.y);
                assert_eq!(built.mat, Material::Rock);
                let [r, g, b, _] = palette.rgba(built, x, strip.at.y);
                assert_eq!((strip.tint.r, strip.tint.g, strip.tint.b), (r, g, b));
            }
        }
        for pair in strips.windows(2) {
            let touching =
                pair[0].at.y == pair[1].at.y && pair[0].at.x + pair[0].length == pair[1].at.x;
            assert!(!touching || pair[0].tint != pair[1].tint);
        }
    }

    #[test]
    fn arc_dots_are_spaced_every_three_ticks_with_a_cross_at_the_impact() {
        let points: Vec<IVec2> = (0..9).map(|x| IVec2 { x, y: 0 }).collect();
        let arc = GuideShape::Arc(Trajectory {
            points,
            impact: None,
        });
        assert_eq!(guide_dots(&arc), vec![(2, 0), (5, 0), (8, 0)]);
        let hit = GuideShape::Arc(Trajectory {
            points: vec![IVec2 { x: 1, y: 1 }],
            impact: Some(IVec2 { x: 10, y: 10 }),
        });
        assert_eq!(guide_dots(&hit).len(), 5);
    }

    #[test]
    fn line_dots_stay_on_the_segment() {
        let line = GuideShape::Line {
            from: IVec2 { x: 0, y: 0 },
            to: IVec2 { x: 10, y: 0 },
        };
        assert_eq!(guide_dots(&line), vec![(3, 0), (6, 0), (9, 0)]);
    }

    #[test]
    fn power_marks_remember_the_last_shot_per_player() {
        let mut marks = PowerMarks::default();
        assert_eq!(marks.mark(1), None);
        marks.fired(1);
        assert_eq!(marks.mark(1), Some(1));
        assert_eq!(marks.mark(0), None);
    }

    #[test]
    fn power_is_shown_as_a_percentage() {
        assert_eq!(power_percent(0), 0);
        assert_eq!(power_percent(45), 50);
        assert_eq!(power_percent(POWER_TICKS), 100);
        assert_eq!(power_percent(POWER_TICKS * 2), 100);
        assert_eq!(power_fraction(POWER_TICKS / 3), 1.0 / 3.0);
    }

    #[test]
    fn gauge_goes_from_accent_to_danger_in_steps() {
        let colors = theme();
        assert_eq!(gauge_tint(0.0), colors.accent);
        assert_eq!(gauge_tint(1.0), colors.danger);
        assert_eq!(gauge_tint(0.50), colors.button_pressed);
        assert_eq!(gauge_tint(0.51), gauge_tint(0.5));
    }

    #[test]
    fn gauge_fill_follows_the_power_inside_a_one_cell_frame() {
        let empty = gauge_rects(100, 50, 2.0, 0, None);
        assert_eq!(empty.fill.w, 0);
        assert_eq!(empty.track.x - empty.frame.x, 2);
        assert_eq!(empty.track.w, GAUGE_WIDTH * 2);
        let half = gauge_rects(100, 50, 2.0, POWER_TICKS / 2, None);
        assert_eq!(half.fill.w, GAUGE_WIDTH);
        let full = gauge_rects(100, 50, 2.0, POWER_TICKS, Some(POWER_TICKS / 2));
        assert_eq!(full.fill.w, full.track.w);
        let mark = full.mark.expect("mark");
        assert!(mark.x > full.track.x && mark.x < full.track.x + full.track.w);
    }

    #[test]
    fn crate_messages_name_what_was_picked() {
        assert_eq!(crate_message(CrateKind::Health), "+25 PV");
        let message = crate_message(CrateKind::Ammo(WeaponKind::Rocket));
        assert_eq!(message, format!("+1 {}", WeaponKind::Rocket.spec().name_fr));
        assert!(message.starts_with("+1 "));
    }

    #[test]
    fn a_tank_shows_the_path_of_its_shell() {
        let mut game = crate::test_game::game_in_action();
        crate::test_game::park_beside_active(&mut game, sf_game::VehicleKind::Tank);
        crate::test_game::press(&mut game, sf_game::Buttons::BACKFLIP);
        if game.vehicles()[0].center().x > game.world().width() / 2 {
            crate::test_game::press(&mut game, sf_game::Buttons::LEFT);
        }
        for _ in 0..90 {
            game.step(&sf_game::TickInput {
                buttons: sf_game::Buttons::UP,
                commands: Vec::new(),
            });
        }
        let muzzle = game.vehicles()[0].muzzle();
        let length = |mode| {
            let mut cache = AimGuideCache::default();
            match cache.refresh(&game, mode, true) {
                Some(GuideShape::Arc(path)) => {
                    let first = path.points[0];
                    assert!((first.x - muzzle.x).abs() <= 10, "{first:?} {muzzle:?}");
                    path.points.len()
                }
                other => panic!("{other:?}"),
            }
        };
        let (short, full) = (length(AimGuide::Short), length(AimGuide::Full));
        assert!(
            short <= SHORT_TICKS as usize && full > short,
            "{short} {full}"
        );
    }

    #[test]
    fn a_helicopter_has_no_aim_guide() {
        let mut game = crate::test_game::game_in_action();
        crate::test_game::park_beside_active(&mut game, sf_game::VehicleKind::Helicopter);
        crate::test_game::press(&mut game, sf_game::Buttons::BACKFLIP);
        let mut cache = AimGuideCache::default();
        assert_eq!(cache.refresh(&game, AimGuide::Full, true), None);
    }

    fn holding_a_girder() -> Game {
        let mut game = battle(AimGuide::Full);
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::Girder)],
        });
        assert_eq!(game.selected_weapon(), WeaponKind::Girder);
        game
    }

    fn above_the_unit(game: &Game, dx: i32) -> IVec2 {
        let unit = &game.units()[usize::from(game.active_unit().expect("unit"))];
        IVec2 {
            x: unit.center().x + dx,
            y: unit.center().y - 40,
        }
    }

    #[test]
    fn the_girder_preview_follows_the_pointer() {
        let game = holding_a_girder();
        let mut cache = WallPreviewCache::default();
        assert_eq!(cache.refresh(&game, true, None), None);
        let first = above_the_unit(&game, 30);
        let shown = cache.refresh(&game, true, Some(first)).cloned();
        assert!(shown.is_some());
        let computed = cache.computations();
        cache.refresh(&game, true, Some(first));
        assert_eq!(cache.computations(), computed);
        let moved = cache
            .refresh(&game, true, Some(above_the_unit(&game, -30)))
            .cloned();
        assert_eq!(cache.computations(), computed + 1);
        assert_ne!(moved, shown);
        assert_eq!(cache.refresh(&game, false, Some(first)), None);
        assert_eq!(girder_ring(&game, false), None);
        assert!(girder_ring(&game, true).is_some());
    }

    #[test]
    fn a_refused_girder_keeps_the_crosshair_and_turns_red() {
        let game = holding_a_girder();
        let palette = RenderPalette::standard();
        let mut cache = WallPreviewCache::default();
        let own = game.units()[usize::from(game.active_unit().expect("unit"))].center();
        let preview = cache.refresh(&game, true, Some(own)).expect("preview");
        assert!(shows_crosshair(Some(preview)));
        let strips = preview_strips(preview, game.world().seed(), &palette);
        assert!(!strips.is_empty());
        assert!(strips.iter().all(|strip| strip.tint == REFUSED_TINT));
    }

    #[test]
    fn the_range_ring_is_a_dotted_circle() {
        let center = IVec2 { x: 200, y: 100 };
        let cells: Vec<IVec2> = ring_cells(center, GIRDER_RANGE).collect();
        assert_eq!(cells.len(), 188);
        for cell in cells {
            let distance = ((cell.x - center.x) as f32).hypot((cell.y - center.y) as f32);
            assert!((distance - GIRDER_RANGE as f32).abs() <= 1.0, "{cell:?}");
        }
    }
}
