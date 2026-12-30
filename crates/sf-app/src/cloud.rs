use sf_assets::{Catalog, SpriteId, Team};
use sf_core::{Angle, FxVec2, IVec2};
use sf_game::{Facing, Load, Projectile};
use sf_sim::World;
use std::sync::LazyLock;

pub const PROJECTILE_WAKE_RADIUS: f32 = 5.0;
pub const BULLET_WAKE_RADIUS: f32 = 3.0;
pub const PLANE_WAKE_RADIUS: f32 = 10.0;
const PUSH_SPEED: f32 = 14.0;
const PUSH_ALONG: f32 = 0.15;
const MAX_PUSHED_LENGTH: f32 = 12.0;
const DRAG: f32 = 1.6;
const RECALL_SECONDS: f32 = 2.5;
const RECALL_RATE: f32 = 0.7;
const HOME_DISTANCE: f32 = 0.4;
const FADE_DISTANCE: f32 = 20.0;
const FADE_MOST: f32 = 0.6;
const MAX_WAKE_TICKS: u64 = 64;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Wake {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub radius: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CloudCell {
    pub source: (i32, i32),
    pub offset: (f32, f32),
    velocity: (f32, f32),
}

impl CloudCell {
    pub fn alpha(&self) -> f32 {
        1.0 - (self.offset.0.hypot(self.offset.1) / FADE_DISTANCE).min(FADE_MOST)
    }

    fn pushed_by(&self, origin: (f32, f32), wake: &Wake) -> Option<(f32, f32)> {
        let along = (wake.to.0 - wake.from.0, wake.to.1 - wake.from.1);
        let squared = along.0 * along.0 + along.1 * along.1;
        if squared <= 0.0 {
            return None;
        }
        let at = (
            origin.0 + self.source.0 as f32 + 0.5 + self.offset.0 - wake.from.0,
            origin.1 + self.source.1 as f32 + 0.5 + self.offset.1 - wake.from.1,
        );
        let progress = (at.0 * along.0 + at.1 * along.1) / squared;
        if !(0.0..1.0).contains(&progress) {
            return None;
        }
        let length = squared.sqrt();
        let across = (at.1 * along.0 - at.0 * along.1) / length;
        let distance = across.abs();
        if distance >= wake.radius {
            return None;
        }
        let side = if across > 0.0 {
            1.0
        } else if across < 0.0 {
            -1.0
        } else if self.source.1 % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        let speed = side * (1.0 - distance / wake.radius) * PUSH_SPEED / length;
        let carry = PUSH_ALONG * length.min(MAX_PUSHED_LENGTH) / length;
        Some((
            -along.1 * speed + along.0 * carry,
            along.0 * speed + along.1 * carry,
        ))
    }
}

#[derive(Clone, Debug)]
pub struct Split {
    cells: Vec<CloudCell>,
    rest: f32,
}

static SHAPES: LazyLock<[Vec<(i32, i32)>; 3]> = LazyLock::new(|| {
    let catalog = Catalog::load();
    [
        SpriteId::CloudSmall,
        SpriteId::CloudMedium,
        SpriteId::CloudLarge,
    ]
    .map(|id| {
        let image = catalog.render(id, 0, Team::Red);
        (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .filter(|&(x, y)| image.get(x, y).a > 0)
            .map(|(x, y)| (x as i32, y as i32))
            .collect()
    })
});

fn shape(id: SpriteId) -> &'static [(i32, i32)] {
    match id {
        SpriteId::CloudSmall => &SHAPES[0],
        SpriteId::CloudMedium => &SHAPES[1],
        SpriteId::CloudLarge => &SHAPES[2],
        _ => &[],
    }
}

impl Split {
    pub fn new(id: SpriteId) -> Split {
        Split {
            cells: shape(id)
                .iter()
                .map(|&source| CloudCell {
                    source,
                    offset: (0.0, 0.0),
                    velocity: (0.0, 0.0),
                })
                .collect(),
            rest: 0.0,
        }
    }

    pub fn cells(&self) -> &[CloudCell] {
        &self.cells
    }

    pub fn touches(&self, origin: (f32, f32), wake: &Wake) -> bool {
        self.cells
            .iter()
            .any(|cell| cell.pushed_by(origin, wake).is_some())
    }

    pub fn push(&mut self, origin: (f32, f32), wake: &Wake) {
        for cell in &mut self.cells {
            if let Some(push) = cell.pushed_by(origin, wake) {
                cell.velocity.0 += push.0;
                cell.velocity.1 += push.1;
                self.rest = 0.0;
            }
        }
    }

    pub fn advance(&mut self, dt: f32) -> bool {
        self.rest += dt;
        let drag = (-DRAG * dt).exp();
        let closing = self.rest > RECALL_SECONDS;
        let recall = if closing {
            (-RECALL_RATE * dt).exp()
        } else {
            1.0
        };
        let mut away = false;
        for cell in &mut self.cells {
            cell.velocity.0 *= drag;
            cell.velocity.1 *= drag;
            cell.offset.0 = (cell.offset.0 + cell.velocity.0 * dt) * recall;
            cell.offset.1 = (cell.offset.1 + cell.velocity.1 * dt) * recall;
            away |= cell.offset.0.hypot(cell.offset.1) >= HOME_DISTANCE;
        }
        !closing || away
    }
}

pub fn projectile_wakes(projectiles: &[Projectile], ticks: u64) -> impl Iterator<Item = Wake> + '_ {
    projectiles.iter().flat_map(move |projectile| {
        let radius = if projectile.load == Load::Bullet {
            BULLET_WAKE_RADIUS
        } else {
            PROJECTILE_WAKE_RADIUS
        };
        let (x, y) = (projectile.pos.x.to_f32(), projectile.pos.y.to_f32());
        let (vx, vy) = (projectile.vel.x.to_f32(), projectile.vel.y.to_f32());
        let ticks = ticks.min(u64::from(projectile.age)).min(MAX_WAKE_TICKS);
        (0..ticks).map(move |tick| {
            let (start, end) = ((tick + 1) as f32, tick as f32);
            Wake {
                from: (x - vx * start, y - vy * start),
                to: (x - vx * end, y - vy * end),
                radius,
            }
        })
    })
}

pub fn bullet_wake(world: &World, from: IVec2, facing: Facing, aim_degrees: i32) -> Wake {
    let aim = Angle::from_degrees(aim_degrees);
    let dir = match facing {
        Facing::Right => aim,
        Facing::Left => aim.mirrored(),
    }
    .dir();
    let start = FxVec2::from_ints(from.x, from.y);
    let mut end = from;
    for step in 1..=world.width() + world.height() {
        let cell = (start + dir.scale(sf_core::Fx::from_int(step))).floor();
        if !world.in_bounds(cell.x, cell.y) {
            break;
        }
        end = cell;
        if world.is_blocking(cell.x, cell.y) {
            break;
        }
    }
    Wake {
        from: (from.x as f32 + 0.5, from.y as f32 + 0.5),
        to: (end.x as f32 + 0.5, end.y as f32 + 0.5),
        radius: BULLET_WAKE_RADIUS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::WeaponKind;
    use sf_sim::{Cell, Material};

    const ID: SpriteId = SpriteId::CloudLarge;
    const ORIGIN: (f32, f32) = (100.0, 50.0);

    fn wake(from: (f32, f32), to: (f32, f32), radius: f32) -> Wake {
        Wake { from, to, radius }
    }

    fn places(split: &Split) -> Vec<(f32, f32)> {
        split
            .cells()
            .iter()
            .map(|cell| {
                (
                    ORIGIN.0 + cell.source.0 as f32 + 0.5 + cell.offset.0,
                    ORIGIN.1 + cell.source.1 as f32 + 0.5 + cell.offset.1,
                )
            })
            .collect()
    }

    fn settle(split: &mut Split, seconds: f32) -> bool {
        let mut open = true;
        for _ in 0..(seconds * 60.0).round() as u32 {
            open = split.advance(1.0 / 60.0);
        }
        open
    }

    #[test]
    fn a_cloud_has_one_cell_per_opaque_pixel() {
        let split = Split::new(ID);
        assert!(split.cells().len() > 80);
        assert!(split.cells().len() < 26 * 8);
        assert!(split.cells().iter().all(|cell| cell.offset == (0.0, 0.0)));
    }

    #[test]
    fn a_vertical_shot_opens_a_gap() {
        let mut split = Split::new(ID);
        let column = ORIGIN.0 + 13.5;
        split.push(
            ORIGIN,
            &wake((column, 90.0), (column, 20.0), PROJECTILE_WAKE_RADIUS),
        );
        settle(&mut split, 0.5);
        let places = places(&split);
        assert!(places.iter().all(|at| (at.0 - column).abs() >= 1.5));
        assert!(places.iter().any(|at| at.0 < column));
        assert!(places.iter().any(|at| at.0 > column));
    }

    #[test]
    fn a_plane_parts_the_cloud_above_and_below() {
        let mut split = Split::new(ID);
        let row = ORIGIN.1 + 4.0;
        split.push(ORIGIN, &wake((80.0, row), (150.0, row), PLANE_WAKE_RADIUS));
        let before = places(&split);
        settle(&mut split, 0.5);
        for (start, at) in before.iter().zip(places(&split)) {
            if start.1 < row {
                assert!(at.1 < start.1, "{start:?} {at:?}");
            } else {
                assert!(at.1 > start.1, "{start:?} {at:?}");
            }
        }
    }

    #[test]
    fn a_miss_leaves_the_cloud_whole() {
        let mut split = Split::new(ID);
        let far = wake((10.0, 90.0), (10.0, 20.0), PROJECTILE_WAKE_RADIUS);
        assert!(!split.touches(ORIGIN, &far));
        split.push(ORIGIN, &far);
        settle(&mut split, 0.5);
        assert!(split.cells().iter().all(|cell| cell.offset == (0.0, 0.0)));
    }

    #[test]
    fn the_cloud_closes_again() {
        let mut split = Split::new(ID);
        let column = ORIGIN.0 + 13.5;
        split.push(
            ORIGIN,
            &wake((column, 90.0), (column, 20.0), PROJECTILE_WAKE_RADIUS),
        );
        assert!(settle(&mut split, 2.0));
        assert!(!settle(&mut split, 12.0));
    }

    #[test]
    fn the_gap_does_not_depend_on_the_frame_rate() {
        let shot = |rate: u32| {
            let mut split = Split::new(ID);
            let velocity = (1.0, -4.0);
            let start = (ORIGIN.0 + 6.0, ORIGIN.1 + 40.0);
            let at = |tick: u32| {
                (
                    start.0 + velocity.0 * tick as f32,
                    start.1 + velocity.1 * tick as f32,
                )
            };
            let mut played = 0;
            for frame in 1..=rate * 3 / 2 {
                let due = frame * 60 / rate;
                for tick in played..due.min(20) {
                    split.push(
                        ORIGIN,
                        &wake(at(tick), at(tick + 1), PROJECTILE_WAKE_RADIUS),
                    );
                }
                played = due;
                split.advance(1.0 / rate as f32);
            }
            places(&split)
        };
        let slow = shot(30);
        let fast = shot(120);
        let gap: f32 = slow
            .iter()
            .zip(&fast)
            .map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1))
            .sum::<f32>()
            / slow.len() as f32;
        assert!(gap < 0.3, "{gap}");
        assert_ne!(slow, places(&Split::new(ID)));
    }

    #[test]
    fn a_long_beam_does_not_drag_the_cloud() {
        let column = ORIGIN.0 + 13.5;
        let shot = |length: f32| {
            let mut split = Split::new(ID);
            let bottom = ORIGIN.1 + 10.0;
            split.push(
                ORIGIN,
                &wake(
                    (column, bottom),
                    (column, bottom - length),
                    PROJECTILE_WAKE_RADIUS,
                ),
            );
            settle(&mut split, 1.0);
            places(&split)
        };
        for (long, short) in shot(400.0).iter().zip(shot(12.0)) {
            assert!(
                (long.0 - short.0).hypot(long.1 - short.1) < 0.01,
                "{long:?} {short:?}"
            );
        }
    }

    #[test]
    fn a_projectile_leaves_one_segment_per_tick_played() {
        let projectile = |age: u32, load: Load| Projectile {
            weapon: WeaponKind::Rocket,
            owner: 0,
            pos: FxVec2::from_ints(100, 40),
            vel: FxVec2::from_ints(3, -2),
            age,
            fuse: None,
            load,
            homing: None,
        };
        let wakes: Vec<Wake> = projectile_wakes(&[projectile(30, Load::Weapon)], 2).collect();
        assert_eq!(
            wakes,
            vec![
                wake((97.0, 42.0), (100.0, 40.0), PROJECTILE_WAKE_RADIUS),
                wake((94.0, 44.0), (97.0, 42.0), PROJECTILE_WAKE_RADIUS),
            ]
        );
        assert_eq!(
            projectile_wakes(&[projectile(30, Load::Weapon)], 0).count(),
            0
        );
        assert_eq!(
            projectile_wakes(&[projectile(1, Load::Weapon)], 8).count(),
            1
        );
        let bullet = projectile_wakes(&[projectile(30, Load::Bullet)], 1).next();
        assert_eq!(bullet.map(|wake| wake.radius), Some(BULLET_WAKE_RADIUS));
    }

    #[test]
    fn a_bullet_path_ends_at_the_first_wall() {
        let mut world = World::new(60, 40, 1);
        world.set(40, 20, Cell::spawn(Material::Rock, 40, 20, 1));
        let wall = bullet_wake(&world, IVec2 { x: 10, y: 20 }, Facing::Right, 0);
        assert_eq!(wall.to, (40.5, 20.5));
        assert_eq!(wall.radius, BULLET_WAKE_RADIUS);
        let open = bullet_wake(&world, IVec2 { x: 10, y: 20 }, Facing::Left, 0);
        assert_eq!(open.to, (0.5, 20.5));
    }
}
