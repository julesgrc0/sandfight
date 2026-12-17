use crate::event::GameEvent;
use crate::game::Game;
use crate::objects::CrateKind;
use crate::projectile::Projectile;
use crate::tuning::{
    AIRSTRIKE_SPEED, CRATE_SIZE, RELEASE_OPEN_TICKS, UNIT_HEIGHT, UNIT_WIDTH, airstrike_start_y,
    cargo_bay_row, cargo_top, jet_top,
};
use crate::tuning::{
    PLANE_MARGIN, STRIKE_CROSSING_TICKS, SUPPLY_CROSSING_TICKS, TRANSPORT_CROSSING_TICKS,
};
use crate::unit::Motion;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, FxVec2, IRect, IVec2};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlyoverKind {
    Transport,
    Supply,
    Strike { owner: u8 },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cargo {
    Unit(u8),
    Crate { kind: CrateKind, x: i32 },
    Missile { x: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flyover {
    pub kind: FlyoverKind,
    pub started: u64,
    pub from_left: bool,
    pub cargo: Vec<Cargo>,
    pub released_at: Option<u64>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Bay {
    pub open: bool,
    pub emerging: Option<Emerging>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Emerging {
    pub cargo: Cargo,
    pub percent: i32,
}

impl Flyover {
    pub fn duration(&self) -> u64 {
        u64::from(match self.kind {
            FlyoverKind::Transport => TRANSPORT_CROSSING_TICKS,
            FlyoverKind::Supply => SUPPLY_CROSSING_TICKS,
            FlyoverKind::Strike { .. } => STRIKE_CROSSING_TICKS,
        })
    }

    pub fn center_x(&self, tick: u64, width: i32) -> i32 {
        let duration = self.duration();
        let elapsed = tick.saturating_sub(self.started).min(duration) as i64;
        let span = i64::from(width) + 2 * i64::from(PLANE_MARGIN);
        let travel = (elapsed * span / duration as i64) as i32;
        if self.from_left {
            -PLANE_MARGIN + travel
        } else {
            width + PLANE_MARGIN - travel
        }
    }

    pub fn finished(&self, tick: u64) -> bool {
        tick.saturating_sub(self.started) >= self.duration()
    }

    pub fn top(&self, world_height: i32) -> i32 {
        match self.kind {
            FlyoverKind::Transport | FlyoverKind::Supply => cargo_top(world_height),
            FlyoverKind::Strike { .. } => jet_top(world_height),
        }
    }

    pub fn release_tick(&self, width: i32, x: i32) -> u64 {
        let duration = self.duration() as i64;
        let span = i64::from(width) + 2 * i64::from(PLANE_MARGIN);
        let travel = if self.from_left {
            i64::from(x) + i64::from(PLANE_MARGIN)
        } else {
            i64::from(width) + i64::from(PLANE_MARGIN) - i64::from(x)
        };
        let elapsed = (travel.max(0) * duration + span - 1) / span;
        self.started + elapsed.min(duration) as u64
    }

    pub fn reached(&self, tick: u64, width: i32, x: i32) -> bool {
        let center = self.center_x(tick, width);
        if self.from_left {
            center >= x
        } else {
            center <= x
        }
    }
}

impl Game {
    pub fn flyovers(&self) -> &[Flyover] {
        &self.flyovers
    }

    pub(crate) fn launch_flyover(
        &mut self,
        kind: FlyoverKind,
        from_left: bool,
        mut cargo: Vec<Cargo>,
    ) {
        cargo.sort_by_key(|item| {
            let x = self.cargo_x(item);
            if from_left { x } else { -x }
        });
        self.flyovers.push(Flyover {
            kind,
            started: self.tick,
            from_left,
            cargo,
            released_at: None,
        });
        self.events.push(GameEvent::FlyoverStarted { kind });
    }

    pub(crate) fn step_flyovers(&mut self) {
        let width = self.world.width();
        let tick = self.tick;
        let mut flyovers = std::mem::take(&mut self.flyovers);
        for flyover in &mut flyovers {
            let finished = flyover.finished(tick);
            while let Some(&item) = flyover.cargo.first() {
                if !finished && !flyover.reached(tick, width, self.cargo_x(&item)) {
                    break;
                }
                flyover.cargo.remove(0);
                flyover.released_at = Some(tick);
                self.release(flyover.kind, item);
            }
        }
        flyovers.retain(|flyover| !flyover.finished(tick));
        self.flyovers = flyovers;
    }

    pub(crate) fn release_aboard_units(&mut self) {
        let row = cargo_bay_row(self.world.height());
        let aboard: Vec<usize> = (0..self.units.len())
            .filter(|&index| self.units[index].motion == Motion::Aboard)
            .collect();
        for index in aboard {
            let center = self.units[index].pos.floor().x + UNIT_WIDTH / 2;
            let planned = self.units[index].pos.floor().y;
            let at = self.release_cell(center, row.max(planned), (UNIT_WIDTH, UNIT_HEIGHT));
            self.units[index].pos = FxVec2::from_ints(at.x, at.y);
            self.units[index].motion = Motion::Parachute;
        }
        for flyover in &mut self.flyovers {
            flyover.cargo.retain(|item| !matches!(item, Cargo::Unit(_)));
        }
    }

    fn cargo_x(&self, cargo: &Cargo) -> i32 {
        match *cargo {
            Cargo::Unit(id) => self
                .units
                .get(usize::from(id))
                .map_or(0, |unit| unit.pos.floor().x + UNIT_WIDTH / 2),
            Cargo::Crate { x, .. } => x + CRATE_SIZE / 2,
            Cargo::Missile { x } => x,
        }
    }

    pub fn bay(&self, flyover: &Flyover) -> Bay {
        let width = self.world.width();
        let pending = flyover
            .cargo
            .first()
            .filter(|item| !matches!(item, Cargo::Missile { .. }));
        let upcoming = pending.map(|item| {
            let release = flyover.release_tick(width, self.cargo_x(item));
            (*item, release)
        });
        let closing = flyover
            .released_at
            .is_some_and(|at| self.tick <= at + u64::from(RELEASE_OPEN_TICKS));
        let window = u64::from(RELEASE_OPEN_TICKS);
        let opening = upcoming.filter(|&(_, release)| release <= self.tick + window);
        let emerging = opening.map(|(cargo, release)| {
            let begin = flyover
                .released_at
                .map_or(release.saturating_sub(window), |at| {
                    release.saturating_sub(window).max(at)
                });
            let length = release.saturating_sub(begin).max(1);
            let done = self.tick.saturating_sub(begin).min(length);
            Emerging {
                cargo,
                percent: (done * 100 / length) as i32,
            }
        });
        Bay {
            open: closing || emerging.is_some(),
            emerging,
        }
    }

    fn release_cell(&self, center_x: i32, row: i32, size: (i32, i32)) -> IVec2 {
        let x = center_x - size.0 / 2;
        let mut y = row;
        let limit = self.world.height() - size.1;
        while y < limit
            && self
                .world
                .rect_blocked(IRect::from_pos_size(x, y, size.0, size.1))
        {
            y += 1;
        }
        IVec2 { x, y }
    }

    fn release(&mut self, kind: FlyoverKind, cargo: Cargo) {
        let row = cargo_bay_row(self.world.height());
        match cargo {
            Cargo::Unit(id) => {
                let center = self.cargo_x(&cargo);
                let planned = self
                    .units
                    .get(usize::from(id))
                    .map_or(0, |unit| unit.pos.floor().y);
                let at = self.release_cell(center, row.max(planned), (UNIT_WIDTH, UNIT_HEIGHT));
                if let Some(unit) = self.units.get_mut(usize::from(id))
                    && unit.motion == Motion::Aboard
                {
                    unit.pos = FxVec2::from_ints(at.x, at.y);
                    unit.motion = Motion::Parachute;
                }
            }
            Cargo::Crate { kind, x } => {
                let center = self.cargo_x(&cargo);
                let at = self.release_cell(center, row, (CRATE_SIZE, CRATE_SIZE));
                self.spawn_crate(at, kind);
                self.events.push(GameEvent::CrateDropped { x, kind });
            }
            Cargo::Missile { x } => {
                let FlyoverKind::Strike { owner } = kind else {
                    return;
                };
                self.projectiles.push(Projectile {
                    weapon: WeaponKind::Airstrike,
                    owner,
                    pos: FxVec2::from_ints(x, airstrike_start_y(self.world.height())),
                    vel: FxVec2::new(Fx::ZERO, AIRSTRIKE_SPEED),
                    age: 0,
                    fuse: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Phase;
    use crate::input::TickInput;
    use crate::settings::{GameSettings, MapSize};
    use crate::tuning::DROP_MAX_TICKS;
    use sf_sim::{Material, World};

    fn dropping_game() -> Game {
        let (width, height) = MapSize::Small.dimensions();
        let mut world = World::new(width, height, 3);
        for y in height - 70..height {
            for x in 0..width {
                world.place(x, y, Material::Rock);
            }
        }
        let mut game = Game::new(GameSettings::default(), 2, &world, 5);
        while game.phase() != Phase::Drop {
            game.step(&TickInput::default());
        }
        game.step(&TickInput::default());
        game
    }

    #[test]
    fn drop_timeout_releases_everyone() {
        let mut game = dropping_game();
        assert!(game.units.iter().all(|unit| unit.motion == Motion::Aboard));
        game.phase_elapsed = DROP_MAX_TICKS - 1;
        game.step(&TickInput::default());
        assert!(game.units.iter().all(|unit| unit.motion != Motion::Aboard));
        assert!(game.flyovers.iter().all(|flyover| {
            !flyover
                .cargo
                .iter()
                .any(|item| matches!(item, Cargo::Unit(_)))
        }));
        assert_ne!(game.phase(), Phase::Drop);
    }

    #[test]
    fn release_position_is_free_of_terrain() {
        let mut game = dropping_game();
        let row = cargo_bay_row(game.world.height());
        for y in row..row + 6 {
            for x in 0..game.world.width() {
                game.world.place(x, y, Material::Rock);
            }
        }
        let mut checked = 0;
        for _ in 0..1000 {
            game.step(&TickInput::default());
            for unit in &game.units {
                if unit.motion == Motion::Parachute && unit.pos.floor().y < row + 12 {
                    let rock = game
                        .world
                        .count_in_rect(unit.rect(), |material| material == Material::Rock);
                    assert_eq!(rock, 0);
                    assert!(unit.pos.floor().y >= row + 6);
                    checked += 1;
                }
            }
            if game.units.iter().all(|unit| unit.motion != Motion::Aboard) {
                break;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn round_restart_clears_flyovers() {
        let mut game = dropping_game();
        assert!(!game.flyovers.is_empty());
        game.restart_round();
        assert!(game.flyovers.is_empty());
        assert_eq!(game.phase(), Phase::Settle);
    }
}
