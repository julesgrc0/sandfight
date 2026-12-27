use crate::event::GameEvent;
use crate::flyover::{Cargo, FlyoverKind};
use crate::game::Game;
use crate::settings::TerrainMode;
use crate::spawn::{dry_column, hall_spots, land_bounds};
use crate::tuning::{
    CRATE_AMMO, CRATE_FALL_TICKS, CRATE_HEAL, CRATE_MARGIN, CRATE_SIZE, MAX_AMMO, MINE_ARM_TICKS,
    MINE_FUSE_TICKS, MINE_TRIGGER_RADIUS,
};
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{IRect, IVec2};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Mine {
    pub pos: IVec2,
    pub owner: u8,
    pub arm_ticks: u32,
    pub fuse: Option<u32>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrateKind {
    Health,
    Ammo(WeaponKind),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SupplyCrate {
    pub pos: IVec2,
    pub kind: CrateKind,
    pub fall_clock: u32,
    pub grounded: bool,
}

impl SupplyCrate {
    pub fn rect(&self) -> IRect {
        IRect::from_pos_size(self.pos.x, self.pos.y, CRATE_SIZE, CRATE_SIZE)
    }

    pub fn center(&self) -> IVec2 {
        IVec2 {
            x: self.pos.x + CRATE_SIZE / 2,
            y: self.pos.y + CRATE_SIZE / 2,
        }
    }
}

fn squared_distance(a: IVec2, b: IVec2) -> i64 {
    let dx = i64::from(a.x) - i64::from(b.x);
    let dy = i64::from(a.y) - i64::from(b.y);
    dx * dx + dy * dy
}

fn within(a: IVec2, b: IVec2, radius: i32) -> bool {
    squared_distance(a, b) <= i64::from(radius) * i64::from(radius)
}

impl Game {
    pub fn mines(&self) -> &[Mine] {
        &self.mines
    }

    pub fn crates(&self) -> &[SupplyCrate] {
        &self.crates
    }

    pub fn place_mine(&mut self, at: IVec2, owner: u8) {
        self.mines.push(Mine {
            pos: at,
            owner,
            arm_ticks: MINE_ARM_TICKS,
            fuse: None,
        });
    }

    pub fn spawn_crate(&mut self, top_left: IVec2, kind: CrateKind) {
        self.crates.push(SupplyCrate {
            pos: top_left,
            kind,
            fall_clock: 0,
            grounded: false,
        });
    }

    pub(crate) fn drop_crate(&mut self) -> Option<u64> {
        let (num, den) = self.settings.crates.chance();
        if num == 0 || self.rng.range_i32(0, den as i32 - 1) >= num as i32 {
            return None;
        }
        let kind = self.draw_crate_kind();
        if self.settings.is_underground() {
            self.teleport_crate(kind);
            return None;
        }
        let x = self.supply_column(CRATE_MARGIN, CRATE_SIZE);
        self.launch_from_nearest_edge(FlyoverKind::Supply, vec![Cargo::Crate { kind, x }]);
        let width = self.world.width();
        self.flyovers
            .last()
            .map(|plane| plane.release_tick(width, x + CRATE_SIZE / 2) - plane.started)
    }

    pub(crate) fn supply_column(&mut self, margin: i32, width: i32) -> i32 {
        let (first, last) = self.play_bounds();
        let (lowest, highest) = land_bounds(&self.world, first + margin, last - margin - width);
        if self.settings.terrain == TerrainMode::Drawn {
            self.rng.range_i32(lowest, highest)
        } else {
            dry_column(&self.world, (lowest, highest), width, &mut self.rng)
        }
    }

    fn teleport_crate(&mut self, kind: CrateKind) {
        let mut spots = hall_spots(&self.world, self.play_bounds(), (CRATE_SIZE, CRATE_SIZE));
        spots.retain(|spot| {
            let rect = IRect::from_pos_size(spot.x, spot.y, CRATE_SIZE, CRATE_SIZE);
            self.units
                .iter()
                .filter(|unit| unit.alive)
                .all(|unit| unit.rect().intersect(&rect).is_empty())
                && self
                    .crates
                    .iter()
                    .all(|supply| supply.rect().intersect(&rect).is_empty())
        });
        if spots.is_empty() {
            return;
        }
        let spot = spots[self.rng.range_i32(0, spots.len() as i32 - 1) as usize];
        self.crates.push(SupplyCrate {
            pos: spot,
            kind,
            fall_clock: 0,
            grounded: true,
        });
        let center = IVec2 {
            x: spot.x + CRATE_SIZE / 2,
            y: spot.y + CRATE_SIZE / 2,
        };
        self.events.push(GameEvent::CrateArrived {
            x: center.x,
            y: center.y,
            kind,
        });
    }

    fn draw_crate_kind(&mut self) -> CrateKind {
        if self.rng.range_i32(0, 1) == 0 {
            CrateKind::Health
        } else {
            self.draw_ammo_kind()
        }
    }

    pub(crate) fn bury_crates(&mut self, spots: &[(i32, i32)]) {
        for &(x, y) in spots {
            let kind = self.draw_crate_kind();
            self.spawn_crate(IVec2 { x, y }, kind);
        }
    }

    fn draw_ammo_kind(&mut self) -> CrateKind {
        let stocked: Vec<WeaponKind> = WeaponKind::ALL
            .into_iter()
            .filter(|&weapon| {
                self.settings.allows(weapon) && self.settings.ammo[weapon.index()] >= 0
            })
            .collect();
        if stocked.is_empty() {
            return CrateKind::Health;
        }
        let pick = self.rng.range_i32(0, stocked.len() as i32 - 1);
        CrateKind::Ammo(stocked[pick as usize])
    }

    pub(crate) fn disturb_objects(&mut self, at: IVec2, radius: i32) {
        for mine in &mut self.mines {
            if within(mine.pos, at, radius + 2) && mine.fuse.is_none_or(|fuse| fuse > 1) {
                mine.fuse = Some(1);
            }
        }
        let crates = std::mem::take(&mut self.crates);
        for supply in crates {
            if within(supply.center(), at, radius + CRATE_SIZE) {
                let center = supply.center();
                self.events.push(GameEvent::CrateDestroyed {
                    x: center.x,
                    y: center.y,
                });
            } else {
                self.crates.push(supply);
            }
        }
    }

    pub(crate) fn step_mines(&mut self) {
        let height = self.world.height();
        let mines = std::mem::take(&mut self.mines);
        let mut blasts = Vec::new();
        for mut mine in mines {
            if mine.pos.y + 1 >= height {
                continue;
            }
            if !self.world.is_blocking(mine.pos.x, mine.pos.y + 1) {
                mine.pos.y += 1;
            }
            match mine.fuse {
                Some(fuse) if fuse <= 1 => {
                    blasts.push((mine.pos, mine.owner));
                    continue;
                }
                Some(fuse) => mine.fuse = Some(fuse - 1),
                None => {
                    mine.arm_ticks = mine.arm_ticks.saturating_sub(1);
                    if mine.arm_ticks == 0
                        && (self.unit_near(mine.pos)
                            || self.vehicle_near(mine.pos, MINE_TRIGGER_RADIUS))
                    {
                        mine.fuse = Some(MINE_FUSE_TICKS);
                        self.events.push(GameEvent::MineTriggered {
                            x: mine.pos.x,
                            y: mine.pos.y,
                        });
                    }
                }
            }
            self.mines.push(mine);
        }
        let spec = WeaponKind::Mine.spec();
        for (at, owner) in blasts {
            let by = Some(owner);
            self.explode_at(at, spec.radius, spec.damage, spec.knockback, by);
        }
    }

    fn unit_near(&self, at: IVec2) -> bool {
        self.units.iter().any(|unit| {
            unit.alive && unit.exposed() && within(unit.center(), at, MINE_TRIGGER_RADIUS)
        })
    }

    pub(crate) fn step_crates(&mut self) {
        let height = self.world.height();
        let crates = std::mem::take(&mut self.crates);
        for mut supply in crates {
            let rect = supply.rect();
            if rect.max_y + 1 >= height {
                continue;
            }
            let below = IRect::new(rect.min_x, rect.max_y + 1, rect.max_x, rect.max_y + 1);
            let supported = self.world.rect_blocked(below);
            if supply.grounded && !supported {
                supply.grounded = false;
                supply.fall_clock = 0;
            }
            if !supply.grounded {
                supply.fall_clock += 1;
                if supply.fall_clock >= CRATE_FALL_TICKS {
                    supply.fall_clock = 0;
                    if supported {
                        supply.grounded = true;
                    } else {
                        supply.pos.y += 1;
                    }
                }
            }
            if !self.pick_up(&supply) {
                self.crates.push(supply);
            }
        }
    }

    fn pick_up(&mut self, supply: &SupplyCrate) -> bool {
        let rect = supply.rect();
        let Some(index) = self.units.iter().position(|unit| {
            unit.alive && unit.exposed() && !unit.rect().intersect(&rect).is_empty()
        }) else {
            return false;
        };
        self.give_crate(index, supply);
        true
    }

    pub(crate) fn collect_crates_aboard(&mut self) {
        let crates = std::mem::take(&mut self.crates);
        for supply in crates {
            let rect = supply.rect();
            let rider = self
                .vehicles
                .iter()
                .filter(|vehicle| !vehicle.rect().intersect(&rect).is_empty())
                .find_map(|vehicle| vehicle.driver);
            match rider {
                Some(unit) => self.give_crate(usize::from(unit), &supply),
                None => self.crates.push(supply),
            }
        }
    }

    fn give_crate(&mut self, index: usize, supply: &SupplyCrate) {
        let max_hp = self.settings.unit_hp;
        let unit = &mut self.units[index];
        let id = unit.id;
        match supply.kind {
            CrateKind::Health => unit.hp = (unit.hp + CRATE_HEAL).min(max_hp),
            CrateKind::Ammo(weapon) => {
                let count = &mut self.ammo[usize::from(id)][weapon.index()];
                if *count >= 0 {
                    *count = (*count + CRATE_AMMO).min(MAX_AMMO);
                }
            }
        }
        self.events.push(GameEvent::CratePicked {
            unit: id,
            kind: supply.kind,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::CrateKind;
    use crate::Game;
    use crate::flyover::Cargo;
    use crate::mapgen::generate;
    use crate::settings::{CrateRate, GameSettings, TerrainMode};
    use crate::spawn::land_span;
    use crate::weapon::WeaponKind;

    const SEEDS: u64 = 6;
    const ATTEMPTS: u32 = 40;

    #[test]
    fn crates_hold_every_new_weapon() {
        let settings = GameSettings::default();
        let world = generate(&settings, 2, 0);
        let mut game = Game::new(settings, 2, &world, 0);
        let mut drawn = Vec::new();
        for _ in 0..500 {
            if let CrateKind::Ammo(weapon) = game.draw_ammo_kind() {
                drawn.push(weapon);
            }
        }
        for weapon in [
            WeaponKind::Grapple,
            WeaponKind::TimePill,
            WeaponKind::AtomicBomb,
            WeaponKind::XRay,
            WeaponKind::Clone,
            WeaponKind::FragGrenade,
            WeaponKind::Bubble,
        ] {
            assert!(drawn.contains(&weapon), "{weapon:?}");
        }
    }

    #[test]
    fn crates_drop_over_land() {
        for seed in 0..SEEDS {
            let settings = GameSettings {
                terrain: TerrainMode::Generated,
                crates: CrateRate::Frequent,
                ..GameSettings::default()
            };
            let world = generate(&settings, 2, seed);
            let (first, last) = land_span(&world);
            let mut game = Game::new(settings, 2, &world, seed);
            for _ in 0..ATTEMPTS {
                game.drop_crate();
            }
            let mut dropped = 0;
            for flyover in game.flyovers() {
                for cargo in &flyover.cargo {
                    if let Cargo::Crate { x, .. } = *cargo {
                        dropped += 1;
                        assert!(
                            x >= first && x <= last,
                            "{seed}: {x} outside {first}..{last}"
                        );
                    }
                }
            }
            assert!(dropped > 0, "{seed}");
        }
    }
}
