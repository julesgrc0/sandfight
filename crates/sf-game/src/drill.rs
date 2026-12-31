use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::path::offset;
use crate::settings::GameSettings;
use crate::tuning::{
    DRILL_GRIP, DRILL_IDLE_TICKS, DRILL_MIN_TICKS, DRILL_TICKS_PER_CELL, GRAVITY, MAX_FALL_SPEED,
};
use crate::unit::{Facing, Motion};
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, SPECK_SIZE, World};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drill {
    pub unit: u8,
    pub dx: i8,
    pub dy: i8,
    pub idle: u32,
}

fn cells(rect: IRect) -> impl Iterator<Item = (i32, i32)> {
    (rect.min_y..=rect.max_y).flat_map(move |y| (rect.min_x..=rect.max_x).map(move |x| (x, y)))
}

#[derive(Copy, Clone)]
pub(crate) enum Side {
    Left,
    Right,
    Up,
    Down,
}

pub(crate) fn strip(rect: IRect, side: Side, depth: i32) -> IRect {
    let IRect {
        min_x,
        min_y,
        max_x,
        max_y,
    } = rect;
    match side {
        Side::Left => IRect::new(min_x - depth, min_y, min_x - 1, max_y),
        Side::Right => IRect::new(max_x + 1, min_y, max_x + depth, max_y),
        Side::Up => IRect::new(min_x, min_y - depth, max_x, min_y - 1),
        Side::Down => IRect::new(min_x, max_y + 1, max_x, max_y + depth),
    }
}

fn touches(world: &World, rect: IRect, side: Side, matter: fn(Material) -> bool) -> bool {
    cells(strip(rect, side, DRILL_GRIP)).any(|(x, y)| {
        world.in_bounds(x, y) && world.is_blocking(x, y) && matter(world.material(x, y))
    })
}

pub(crate) fn holds(world: &World, rect: IRect) -> bool {
    let grips = |side| touches(world, rect, side, |material| material != Material::Body);
    grips(Side::Down)
}

pub(crate) fn sides((dx, dy): (i32, i32)) -> impl Iterator<Item = Side> {
    [
        (dx < 0, Side::Left),
        (dx > 0, Side::Right),
        (dy < 0, Side::Up),
        (dy > 0, Side::Down),
    ]
    .into_iter()
    .filter_map(|(pushing, side)| pushing.then_some(side))
}

pub(crate) fn bites(world: &World, rect: IRect, heading: (i32, i32)) -> bool {
    sides(heading).any(|side| {
        touches(world, rect, side, |material| {
            !matches!(material, Material::Body | Material::Bedrock)
        })
    })
}

pub(crate) fn steering(buttons: Buttons) -> (i32, i32) {
    let axis = |positive, negative| {
        i32::from(buttons.contains(positive)) - i32::from(buttons.contains(negative))
    };
    (
        axis(Buttons::RIGHT, Buttons::LEFT),
        axis(Buttons::DOWN, Buttons::UP),
    )
}

fn can_drill_into(world: &World, rect: IRect) -> bool {
    cells(rect).all(|(x, y)| world.in_bounds(x, y) && world.material(x, y) != Material::Bedrock)
}

pub(crate) fn drill_step(
    world: &World,
    rect: IRect,
    (dx, dy): (i32, i32),
) -> Option<((i32, i32), IRect)> {
    [(dx, dy), (dx, 0), (0, dy)]
        .into_iter()
        .filter(|&step| step != (0, 0))
        .map(|step| (step, offset(rect, step.0, step.1)))
        .find(|&(step, target)| {
            can_drill_into(world, target)
                && (step.1 >= 0 || bites(world, rect, step) || holds(world, target))
        })
}

pub(crate) fn tunnel(target: IRect, (_, dy): (i32, i32)) -> IRect {
    let mut hollow = target.expand(1);
    if dy <= 0 {
        hollow.max_y = target.max_y;
    }
    hollow
}

pub(crate) fn ahead(rect: IRect, (dx, dy): (i32, i32)) -> IVec2 {
    let edge = |step: i32, low: i32, high: i32| match step.signum() {
        -1 => low - 1,
        1 => high + 1,
        _ => (low + high + 1) / 2,
    };
    IVec2 {
        x: edge(dx, rect.min_x, rect.max_x),
        y: edge(dy, rect.min_y, rect.max_y),
    }
}

impl Game {
    pub(crate) fn start_drill(&mut self, index: usize) {
        let remaining = self.phase_ticks_left();
        self.release_rope();
        let driller = &mut self.units[index];
        driller.motion = Motion::Drilling;
        driller.vel = FxVec2::ZERO;
        let unit = driller.id;
        self.drill = Some(Drill {
            unit,
            dx: 0,
            dy: 0,
            idle: 0,
        });
        self.events.push(GameEvent::DrillStarted { unit });
        self.finish_shot(index, self.selected_weapon);
        self.phase_limit = (remaining / 2).max(DRILL_MIN_TICKS);
    }

    pub(crate) fn stop_drill(&mut self) {
        let Some(drill) = self.drill.take() else {
            return;
        };
        let unit = &mut self.units[usize::from(drill.unit)];
        if unit.motion == Motion::Drilling {
            unit.motion = Motion::Airborne;
            unit.vel = FxVec2::ZERO;
        }
        if self.phase == Phase::Retreat {
            let retreat = GameSettings::ticks(self.settings.retreat_seconds);
            self.phase_limit = self.phase_limit.min(self.phase_elapsed + retreat);
        }
    }

    pub(crate) fn step_drill(&mut self, buttons: Buttons) {
        let Some(mut drill) = self.drill else {
            return;
        };
        let index = usize::from(drill.unit);
        let unit = &self.units[index];
        if !unit.alive {
            return;
        }
        let free = matches!(
            unit.motion,
            Motion::Grounded | Motion::Airborne | Motion::Climbing | Motion::Drilling
        );
        if !free || !buttons.contains(Buttons::FIRE) {
            self.rest_drill(index, drill);
            return;
        }
        drill.idle = 0;
        self.drill = Some(drill);
        let unit = &mut self.units[index];
        if unit.motion != Motion::Drilling {
            unit.motion = Motion::Drilling;
            unit.vel = FxVec2::ZERO;
        }
        let rect = unit.rect();
        self.dig(rect);
        let (dx, dy) = steering(buttons);
        if !holds(&self.world, rect) && !bites(&self.world, rect, (dx, dy)) {
            self.drop_driller(index);
            return;
        }
        self.units[index].vel = FxVec2::ZERO;
        if self.phase_elapsed.is_multiple_of(DRILL_TICKS_PER_CELL) {
            drill.dx = dx as i8;
            drill.dy = dy as i8;
            self.drill = Some(drill);
            self.advance_drill(index, drill);
        }
    }

    fn rest_drill(&mut self, index: usize, mut drill: Drill) {
        let unit = &mut self.units[index];
        if unit.motion == Motion::Drilling {
            unit.motion = Motion::Airborne;
        }
        drill.idle += 1;
        self.drill = Some(drill);
        if drill.idle >= DRILL_IDLE_TICKS {
            self.stop_drill();
        }
    }

    fn advance_drill(&mut self, index: usize, drill: Drill) {
        let (dx, dy) = (i32::from(drill.dx), i32::from(drill.dy));
        let rect = self.units[index].rect();
        let Some((step, target)) = drill_step(&self.world, rect, (dx, dy)) else {
            return;
        };
        if self.dig(tunnel(target, step)) {
            self.report_drilled(drill.unit, target, step);
        }
        let unit = &mut self.units[index];
        unit.pos = FxVec2::from_ints(target.min_x, target.min_y);
        match dx.signum() {
            -1 => unit.facing = Facing::Left,
            1 => unit.facing = Facing::Right,
            _ => {}
        }
    }

    pub(crate) fn report_drilled(&mut self, unit: u8, target: IRect, (dx, dy): (i32, i32)) {
        let at = ahead(target, (dx, dy));
        self.events.push(GameEvent::Drilled {
            unit,
            x: at.x,
            y: at.y,
            dx: dx as i8,
            dy: dy as i8,
        });
    }

    fn drop_driller(&mut self, index: usize) {
        let unit = &mut self.units[index];
        unit.vel.y = (unit.vel.y + GRAVITY).min(MAX_FALL_SPEED);
        let target = unit.pos.y + unit.vel.y;
        let start = unit.rect();
        let mut rect = start;
        while rect.min_y < target.floor() {
            let below = offset(rect, 0, 1);
            if self.world.rect_blocked(below) {
                break;
            }
            rect = below;
            if holds(&self.world, rect) {
                break;
            }
        }
        let stopped = rect.min_y < target.floor() || holds(&self.world, rect);
        unit.pos.y = if stopped {
            Fx::from_int(rect.min_y)
        } else {
            target
        };
    }

    pub(crate) fn dig(&mut self, rect: IRect) -> bool {
        let mut dug = false;
        for (x, y) in cells(rect) {
            if self.world.in_bounds(x, y)
                && self.world.is_blocking(x, y)
                && self.world.material(x, y) != Material::Bedrock
            {
                self.world.place(x, y, Material::Empty);
                dug = true;
            }
        }
        if dug {
            self.world.loosen_specks(rect.expand(SPECK_SIZE as i32 + 1));
        }
        dug
    }
}

#[cfg(test)]
mod tests {
    use crate::event::GameEvent;
    use crate::input::{Buttons, Command, TickInput};
    use crate::projectile::{Load, Projectile};
    use crate::{DevCommand, Game, GameSettings, Motion, Phase, WeaponKind};
    use sf_core::{FxVec2, IVec2};
    use sf_sim::{Material, World};

    fn held(buttons: Buttons) -> TickInput {
        TickInput {
            buttons,
            commands: Vec::new(),
        }
    }

    fn drilling_duel() -> Game {
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Drill)],
        });
        game.step(&held(Buttons::FIRE));
        assert!(game.drill().is_some());
        game
    }

    #[test]
    fn an_explosion_stops_the_drill() {
        let mut game = drilling_duel();
        for _ in 0..40 {
            game.step(&held(Buttons::FIRE | Buttons::DOWN));
        }
        let id = usize::from(game.drill().expect("drill").unit);
        let center = game.units[id].center();
        game.projectiles.push(Projectile {
            weapon: WeaponKind::Dynamite,
            owner: 0,
            pos: FxVec2::from_ints(center.x + 6, center.y),
            vel: FxVec2::ZERO,
            age: 0,
            fuse: Some(1),
            load: Load::Weapon,
            homing: None,
            hunted: None,
        });
        game.drain_events();
        for _ in 0..5 {
            game.step(&held(Buttons::FIRE));
            let exploded = game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::Explosion { .. }));
            if exploded {
                assert!(game.drill().is_none());
                assert_ne!(game.units[id].motion, Motion::Drilling);
                assert!(Game::load(&game.save()).is_ok());
                return;
            }
        }
        panic!("no explosion");
    }

    fn assert_released(game: &Game, id: usize) {
        assert!(game.drill().is_none());
        assert_ne!(game.units[id].motion, Motion::Drilling);
        assert!(Game::load(&game.save()).is_ok());
    }

    #[test]
    fn a_forfeit_releases_the_driller() {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        let player = game.units[id].player;
        game.forfeit(player);
        assert_eq!(game.phase(), Phase::Resolve);
        assert_released(&game, id);
    }

    #[test]
    fn a_dying_driller_releases_the_drill() {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        game.units[id].hp = 1;
        game.units[id].burning_ticks = 60;
        for _ in 0..20 {
            if !game.units[id].alive {
                break;
            }
            game.step(&TickInput::default());
        }
        assert!(!game.units[id].alive);
        assert_released(&game, id);
        let retreat = GameSettings::ticks(game.settings().retreat_seconds);
        assert!(game.phase_ticks_left() <= retreat);
    }

    #[test]
    fn a_dev_explosion_releases_the_drill() {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        let at = game.units[id].center();
        game.apply_dev(DevCommand::Explode { at, radius: 4 });
        assert_released(&game, id);
    }

    use super::DRILL_GRIP;
    use crate::UNIT_WIDTH;
    use crate::tuning::{DRILL_IDLE_TICKS, DRILL_MIN_TICKS, DRILL_TICKS_PER_CELL};
    use sf_core::{Fx, IRect};

    const CAVE: IRect = IRect {
        min_x: 200,
        min_y: 120,
        max_x: 239,
        max_y: 149,
    };

    fn fill(game: &mut Game, area: IRect, material: Material) {
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                game.world.place(x, y, material);
            }
        }
    }

    fn driller_in(mass: IRect, hollow: Option<IRect>, at: IVec2) -> (Game, usize) {
        let mut game = drilling_duel();
        let id = usize::from(game.drill().expect("drill").unit);
        fill(&mut game, IRect::new(0, 0, 479, 199), Material::Empty);
        fill(&mut game, mass, Material::Rock);
        if let Some(hollow) = hollow {
            fill(&mut game, hollow, Material::Empty);
        }
        game.units[id].pos = FxVec2::from_ints(at.x, at.y);
        (game, id)
    }

    fn in_the_cave(at: IVec2) -> (Game, usize) {
        driller_in(IRect::new(150, 70, 290, 199), Some(CAVE), at)
    }

    const DRILL_STEP: i32 = 1;
    const DIG_REACH: i32 = 1;

    fn rock_count(game: &Game, area: IRect) -> i64 {
        i64::from(
            game.world
                .count_in_rect(area, |material| material == Material::Rock),
        )
    }

    fn rock_in(game: &Game, area: IRect) -> bool {
        (area.min_y..=area.max_y)
            .any(|y| (area.min_x..=area.max_x).any(|x| game.world.material(x, y) == Material::Rock))
    }

    fn supported(game: &Game, id: usize) -> bool {
        let rect = game.units[id].rect();
        if rect.max_y + 1 >= game.world.height() {
            return true;
        }
        let below = IRect::new(
            rect.min_x,
            rect.max_y + 1,
            rect.max_x,
            rect.max_y + DRILL_GRIP,
        );
        rock_in(game, below)
    }

    fn never_floats(game: &mut Game, id: usize, buttons: Buttons, label: &str) {
        let mut idle = 0;
        let rock_at_start = rock_count(game, game.world.bounds());
        let mut dug = 0;
        for tick in 0..600 {
            let before = game.units[id].pos.y;
            let reach = game.units[id].rect().expand(DRILL_STEP + DIG_REACH);
            let rock = rock_count(game, reach);
            game.step(&held(buttons | Buttons::FIRE));
            assert!(game.drill().is_some(), "{label}: drill ended at {tick}");
            let left = rock_count(game, reach);
            let moving = game.units[id].pos.y > before || left < rock;
            dug += rock - left;
            idle = if moving || supported(game, id) {
                0
            } else {
                idle + 1
            };
            assert!(
                idle <= DRILL_TICKS_PER_CELL,
                "{label}: floating at tick {tick} {:?}",
                game.units[id].rect()
            );
        }
        assert_eq!(
            rock_at_start - rock_count(game, game.world.bounds()),
            dug,
            "{label}: rock changed out of reach"
        );
    }

    #[test]
    fn side_walls_no_longer_hold_a_driller() {
        let shaft = IRect::new(217, 110, 217 + UNIT_WIDTH - 1, 179);
        let (mut game, id) = driller_in(
            IRect::new(150, 100, 290, 199),
            Some(shaft),
            IVec2 { x: 217, y: 110 },
        );
        for _ in 0..120 {
            game.step(&held(Buttons::FIRE));
        }
        assert!(game.units[id].rect().max_y >= shaft.max_y - 1);
    }

    #[test]
    fn a_driller_cannot_cross_a_cave() {
        let starts = [
            ("centre", IVec2 { x: 217, y: 130 }),
            ("left", IVec2 { x: 200, y: 125 }),
            ("right", IVec2 { x: 235, y: 125 }),
            ("ceiling", IVec2 { x: 217, y: 120 }),
        ];
        let directions = [
            Buttons::UP,
            Buttons::DOWN,
            Buttons::LEFT,
            Buttons::RIGHT,
            Buttons::UP | Buttons::LEFT,
            Buttons::UP | Buttons::RIGHT,
            Buttons::DOWN | Buttons::LEFT,
            Buttons::DOWN | Buttons::RIGHT,
        ];
        for (name, at) in starts {
            for buttons in directions {
                let (mut game, id) = in_the_cave(at);
                never_floats(&mut game, id, buttons, &format!("{name} {buttons:?}"));
            }
        }
    }

    #[test]
    fn a_driller_cannot_fly_under_a_ceiling() {
        for buttons in [Buttons::LEFT, Buttons::RIGHT] {
            let (mut game, id) = in_the_cave(IVec2 { x: 217, y: 120 });
            for _ in 0..120 {
                game.step(&held(buttons | Buttons::FIRE));
            }
            assert!(game.units[id].rect().max_y >= CAVE.max_y - 1, "{buttons:?}");
        }
    }

    #[test]
    fn a_driller_cannot_climb_a_bare_wall() {
        for (x, away) in [(200, Buttons::RIGHT), (235, Buttons::LEFT)] {
            let (mut game, id) = in_the_cave(IVec2 { x, y: 141 });
            for tick in 0..600 {
                let buttons = if tick % 80 < 72 {
                    Buttons::UP
                } else {
                    Buttons::UP | away
                };
                game.step(&held(buttons | Buttons::FIRE));
                assert!(
                    game.units[id].rect().max_y >= CAVE.max_y - 2,
                    "climbed to {:?} at {tick}",
                    game.units[id].rect()
                );
            }
        }
    }

    #[test]
    fn a_driller_cannot_climb_back_up_its_own_shaft() {
        let ground = IRect::new(150, 100, 290, 199);
        let (mut game, id) = driller_in(ground, None, IVec2 { x: 217, y: 91 });
        for _ in 0..200 {
            game.step(&held(Buttons::FIRE | Buttons::DOWN));
        }
        let bottom = game.units[id].rect();
        assert!(bottom.min_y >= 135, "{bottom:?}");
        for _ in 0..400 {
            game.step(&held(Buttons::FIRE | Buttons::UP));
            let rect = game.units[id].rect();
            assert!(rect.min_y >= bottom.min_y - DRILL_GRIP, "{rect:?}");
        }
    }

    #[test]
    fn a_driller_digs_diagonally_upwards() {
        for (x, buttons, step) in [
            (235, Buttons::UP | Buttons::RIGHT, 1),
            (200, Buttons::UP | Buttons::LEFT, -1),
        ] {
            let (mut game, id) = in_the_cave(IVec2 { x, y: 141 });
            let start = game.units[id].rect();
            let mut previous = game.units[id].pos;
            for tick in 0..120 {
                game.step(&held(buttons | Buttons::FIRE));
                let pos = game.units[id].pos;
                assert!(pos.y <= previous.y + Fx::ONE, "fell at {tick}");
                previous = pos;
            }
            let end = game.units[id].rect();
            assert!(end.min_y <= start.min_y - 20, "{end:?}");
            assert!((end.min_x - start.min_x) * step >= 20, "{end:?}");
        }
    }

    #[test]
    fn the_drill_never_runs_out() {
        let mut game = drilling_duel();
        let id = game.drill().expect("drill").unit;
        assert_eq!(game.ammo(id, WeaponKind::Drill), -1);
        assert_eq!(GameSettings::default().ammo[WeaponKind::Drill.index()], -1);
        for _ in 0..3 {
            game.step(&held(Buttons::empty()));
            for _ in 0..DRILL_IDLE_TICKS {
                game.step(&held(Buttons::empty()));
            }
            assert!(game.drill().is_none());
            game.phase = Phase::Action;
            game.shots_left = 1;
            game.selected_weapon = WeaponKind::Drill;
            game.step(&held(Buttons::empty()));
            game.step(&held(Buttons::FIRE));
            assert!(game.drill().is_some());
        }
        assert_eq!(game.ammo(id, WeaponKind::Drill), -1);
    }

    #[test]
    fn drilling_lasts_half_as_long() {
        let turn = GameSettings::ticks(GameSettings::default().turn_seconds);
        let game = drilling_duel();
        let left = game.phase_ticks_left();
        assert!(left <= turn / 2 && left >= turn / 2 - 10, "{left}");
        assert_eq!(DRILL_MIN_TICKS, 600);
        let mut late = drilling_duel();
        late.step(&held(Buttons::FIRE));
        late.phase = Phase::Action;
        late.phase_limit = late.phase_elapsed + 100;
        late.shots_left = 1;
        late.selected_weapon = WeaponKind::Drill;
        late.step(&held(Buttons::empty()));
        late.step(&held(Buttons::FIRE));
        assert!(late.drill().is_some());
        let left = late.phase_ticks_left();
        assert!((590..=600).contains(&left), "{left}");
    }
}
