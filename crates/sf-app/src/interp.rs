use sf_game::{Game, Projectile, Unit, Vehicle, VehicleMotion, WeaponKind};

pub const TELEPORT_CELLS: f32 = 24.0;
const WALKER_TELEPORT_CELLS: f32 = 8.0;

pub fn lead(previous: (f32, f32), current: (f32, f32), alpha: f32) -> (f32, f32) {
    let delta = (current.0 - previous.0, current.1 - previous.1);
    if delta.0.abs() > TELEPORT_CELLS || delta.1.abs() > TELEPORT_CELLS {
        return (0.0, 0.0);
    }
    let behind = 1.0 - alpha.clamp(0.0, 1.0);
    (-delta.0 * behind, -delta.1 * behind)
}

pub fn pixel_offset(lead: (f32, f32), zoom: f32) -> (i32, i32) {
    (
        (lead.0 * zoom).round() as i32,
        (lead.1 * zoom).round() as i32,
    )
}

pub fn mean(points: &[(f32, f32)]) -> (f32, f32) {
    let count = points.len().max(1) as f32;
    let sum = points
        .iter()
        .fold((0.0, 0.0), |sum, point| (sum.0 + point.0, sum.1 + point.1));
    (sum.0 / count, sum.1 / count)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Flight {
    weapon: WeaponKind,
    owner: u8,
    age: u32,
    pos: (f32, f32),
    vel: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    pub id: u8,
    pub at: (f32, f32),
    pub motion: VehicleMotion,
    pub driver: Option<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
    units: Vec<(f32, f32)>,
    flights: Vec<Flight>,
    walkers: Vec<(f32, f32)>,
    vehicles: Vec<Hull>,
}

fn unit_position(unit: &Unit) -> (f32, f32) {
    (unit.pos.x.to_f32(), unit.pos.y.to_f32())
}

fn vehicle_position(vehicle: &Vehicle) -> (f32, f32) {
    (vehicle.pos.x.to_f32(), vehicle.pos.y.to_f32())
}

fn flight_of(projectile: &Projectile) -> Flight {
    Flight {
        weapon: projectile.weapon,
        owner: projectile.owner,
        age: projectile.age,
        pos: (projectile.pos.x.to_f32(), projectile.pos.y.to_f32()),
        vel: (projectile.vel.x.to_f32(), projectile.vel.y.to_f32()),
    }
}

impl Motion {
    pub fn new() -> Motion {
        Motion::default()
    }

    pub fn clear(&mut self) {
        self.units.clear();
        self.flights.clear();
        self.walkers.clear();
        self.vehicles.clear();
    }

    pub fn capture(&mut self, game: &Game) {
        self.units.clear();
        self.units.extend(game.units().iter().map(unit_position));
        self.flights.clear();
        self.flights
            .extend(game.projectiles().iter().map(flight_of));
        self.walkers.clear();
        self.walkers.extend(
            game.walkers()
                .iter()
                .map(|walker| unit_position(&walker.body)),
        );
        self.vehicles.clear();
        self.vehicles
            .extend(game.vehicles().iter().map(|vehicle| Hull {
                id: vehicle.id,
                at: vehicle_position(vehicle),
                motion: vehicle.motion,
                driver: vehicle.driver,
            }));
    }

    pub fn previous_unit(&self, id: u8) -> Option<(f32, f32)> {
        self.units.get(usize::from(id)).copied()
    }

    pub fn vehicle_lead(&self, vehicle: &Vehicle, alpha: f32) -> (f32, f32) {
        self.previous_vehicle(vehicle.id)
            .map_or((0.0, 0.0), |previous| {
                lead(previous.at, vehicle_position(vehicle), alpha)
            })
    }

    pub fn previous_vehicle(&self, id: u8) -> Option<Hull> {
        self.vehicles.iter().find(|hull| hull.id == id).copied()
    }

    pub fn settle(&mut self, game: &Game) {
        if game.walkers().len() != self.walkers.len() {
            self.walkers.clear();
        }
    }

    pub fn walker_lead(&self, index: usize, body: &Unit, alpha: f32) -> (f32, f32) {
        let Some(&previous) = self.walkers.get(index) else {
            return (0.0, 0.0);
        };
        let current = unit_position(body);
        if (current.0 - previous.0).abs() > WALKER_TELEPORT_CELLS
            || (current.1 - previous.1).abs() > WALKER_TELEPORT_CELLS
        {
            return (0.0, 0.0);
        }
        lead(previous, current, alpha)
    }

    pub fn unit_lead(&self, unit: &Unit, alpha: f32) -> (f32, f32) {
        let Some(previous) = self.units.get(usize::from(unit.id)) else {
            return (0.0, 0.0);
        };
        lead(*previous, unit_position(unit), alpha)
    }

    pub fn projectile_lead(&self, projectile: &Projectile, alpha: f32) -> (f32, f32) {
        let current = flight_of(projectile);
        let origin = (current.pos.0 - current.vel.0, current.pos.1 - current.vel.1);
        let gap = |flight: &Flight| (flight.pos.0 - origin.0).hypot(flight.pos.1 - origin.1);
        let previous = self
            .flights
            .iter()
            .filter(|flight| {
                flight.weapon == current.weapon
                    && flight.owner == current.owner
                    && flight.age + 1 == current.age
            })
            .min_by(|a, b| gap(a).total_cmp(&gap(b)));
        match previous {
            Some(previous) => lead(previous.pos, current.pos, alpha),
            None => (0.0, 0.0),
        }
    }

    pub fn focus_lead(&self, game: &Game, alpha: f32) -> (f32, f32) {
        let shards: Vec<(f32, f32)> = game
            .projectiles()
            .iter()
            .filter(|projectile| projectile.load.is_fragment())
            .map(|projectile| self.projectile_lead(projectile, alpha))
            .collect();
        if !shards.is_empty() {
            return mean(&shards);
        }
        if let Some(projectile) = crate::follow::watched_projectiles(game).next_back() {
            return self.projectile_lead(projectile, alpha);
        }
        if let Some((index, walker)) = game.walkers().iter().enumerate().next_back() {
            return self.walker_lead(index, &walker.body, alpha);
        }
        self.active_lead(game, alpha)
    }

    pub fn active_lead(&self, game: &Game, alpha: f32) -> (f32, f32) {
        game.active_unit()
            .and_then(|id| game.units().get(usize::from(id)))
            .map_or((0.0, 0.0), |unit| self.unit_lead(unit, alpha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::game_in_action;
    use sf_core::{FxVec2, IVec2};
    use sf_game::Load;
    use sf_game::{Buttons, TickInput, VehicleKind};

    #[test]
    fn lead_goes_from_previous_to_current() {
        let previous = (10.0, 4.0);
        let current = (12.0, 4.0);
        assert_eq!(lead(previous, current, 0.0), (-2.0, 0.0));
        assert_eq!(lead(previous, current, 0.5), (-1.0, 0.0));
        assert_eq!(lead(previous, current, 1.0), (0.0, 0.0));
    }

    #[test]
    fn lead_never_overshoots() {
        assert_eq!(lead((0.0, 0.0), (1.0, 1.0), 3.0), (0.0, 0.0));
        assert_eq!(lead((0.0, 0.0), (1.0, 1.0), -2.0), (-1.0, -1.0));
    }

    #[test]
    fn teleports_are_not_interpolated() {
        assert_eq!(lead((0.0, 0.0), (60.0, 0.0), 0.0), (0.0, 0.0));
        assert_eq!(lead((0.0, 0.0), (0.0, -30.0), 0.0), (0.0, 0.0));
    }

    #[test]
    fn pixel_offset_scales_with_zoom() {
        assert_eq!(pixel_offset((-1.0, 0.5), 4.0), (-4, 2));
        assert_eq!(pixel_offset((0.0, 0.0), 6.0), (0, 0));
    }

    #[test]
    fn unit_that_fell_one_tick_is_drawn_between_positions() {
        let mut game = game_in_action();
        let mut motion = Motion::new();
        let walk = TickInput {
            buttons: Buttons::RIGHT | Buttons::JUMP,
            commands: Vec::new(),
        };
        for _ in 0..600 {
            motion.capture(&game);
            let before: Vec<_> = game.units().iter().map(unit_position).collect();
            game.step(&walk);
            let moved = game
                .units()
                .iter()
                .zip(&before)
                .find(|(unit, old)| unit_position(unit) != **old);
            if let Some((unit, old)) = moved {
                let now = unit_position(unit);
                let start = motion.unit_lead(unit, 0.0);
                let end = motion.unit_lead(unit, 1.0);
                assert_eq!(end, (0.0, 0.0));
                assert!((now.0 + start.0 - old.0).abs() < 1e-4);
                assert!((now.1 + start.1 - old.1).abs() < 1e-4);
                return;
            }
        }
        panic!("no unit moved");
    }

    #[test]
    fn unknown_unit_or_projectile_has_no_lead() {
        let game = game_in_action();
        let motion = Motion::new();
        let unit = &game.units()[0];
        assert_eq!(motion.unit_lead(unit, 0.0), (0.0, 0.0));
        assert_eq!(motion.focus_lead(&game, 0.3), (0.0, 0.0));
    }

    fn shard(x: i32, vx: i32) -> Projectile {
        Projectile {
            weapon: WeaponKind::FragGrenade,
            owner: 0,
            pos: FxVec2::from_ints(x, 50),
            vel: FxVec2::from_ints(vx, 0),
            age: 2,
            fuse: None,
            load: Load::Shard,
            homing: None,
            hunted: None,
        }
    }

    #[test]
    fn each_shard_follows_its_own_path() {
        let mut motion = Motion::new();
        motion.flights = [shard(98, -2), shard(102, 2)]
            .iter()
            .map(|projectile| Flight {
                age: 1,
                ..flight_of(projectile)
            })
            .collect();
        assert_eq!(motion.projectile_lead(&shard(104, 2), 0.0), (-2.0, 0.0));
        assert_eq!(motion.projectile_lead(&shard(96, -2), 0.0), (2.0, 0.0));
    }

    #[test]
    fn clear_forgets_positions() {
        let game = game_in_action();
        let mut motion = Motion::new();
        motion.capture(&game);
        assert_eq!(motion.units.len(), game.units().len());
        motion.clear();
        assert!(motion.units.is_empty() && motion.flights.is_empty());
    }

    fn game_with_a_clone() -> Game {
        let mut game = game_in_action();
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::Clone)],
        });
        for _ in 0..30 {
            game.step(&TickInput {
                buttons: Buttons::FIRE,
                commands: Vec::new(),
            });
        }
        game.step(&TickInput::default());
        assert_eq!(game.walkers().len(), 1);
        game
    }

    #[test]
    fn a_vehicle_is_drawn_between_its_two_positions() {
        let mut game = game_in_action();
        game.spawn_vehicle(VehicleKind::Tank, IVec2 { x: 40, y: 10 });
        let mut motion = Motion::new();
        let vehicle = game.vehicles()[0].clone();
        assert_eq!(motion.vehicle_lead(&vehicle, 0.0), (0.0, 0.0));
        motion.capture(&game);
        let mut moved = vehicle.clone();
        moved.pos.x += sf_core::Fx::from_int(2);
        assert_eq!(motion.vehicle_lead(&moved, 0.0), (-2.0, 0.0));
        assert_eq!(motion.vehicle_lead(&moved, 0.5), (-1.0, 0.0));
    }

    #[test]
    fn walker_lead_ignores_a_changed_list() {
        let game = game_with_a_clone();
        let body = &game.walkers()[0].body;
        let now = unit_position(body);
        let mut motion = Motion::new();
        assert_eq!(motion.walker_lead(0, body, 0.0), (0.0, 0.0));
        motion.capture(&game);
        motion.settle(&game);
        motion.walkers[0] = (now.0 - 2.0, now.1);
        assert_eq!(motion.walker_lead(0, body, 0.0), (-2.0, 0.0));
        assert_eq!(motion.walker_lead(0, body, 0.5), (-1.0, 0.0));
        motion.walkers[0] = (now.0 - 9.0, now.1);
        assert_eq!(motion.walker_lead(0, body, 0.0), (0.0, 0.0));
        motion.walkers = vec![(now.0 - 2.0, now.1); 2];
        motion.settle(&game);
        assert_eq!(motion.walker_lead(0, body, 0.0), (0.0, 0.0));
    }
}
