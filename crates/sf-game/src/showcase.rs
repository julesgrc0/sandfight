use crate::flyover::{Cargo, FlyoverKind};
use crate::game::{Game, Phase};
use crate::input::{Buttons, Command, TickInput};
use crate::mapgen::generate;
use crate::objects::CrateKind;
use crate::path::line_walk;
use crate::rope::hook_point;
use crate::settings::{CrateRate, GameSettings, MapSize, TerrainMode};
use crate::time_split::TimeStage;
use crate::trajectory::aim_trajectory;
use crate::tuning::SUBMARINE_WATERLINE;
use crate::tuning::{
    AIM_MAX_DEGREES, AIM_MIN_DEGREES, DRILL_IDLE_TICKS, POWER_TICKS, SHOCK_TICKS, TANK_AIM_MAX,
    TANK_AIM_MIN, TESLA_CHARGE_TICKS, TESLA_INTERVAL_TICKS, UNIT_HEIGHT, UNIT_WIDTH,
};
use crate::unit::{Facing, Unit};
use crate::vehicle::VehicleKind;
use crate::vehicle::submarine::berths;
use crate::weapon::{Aiming, Behavior, WeaponKind};
use sf_core::{Angle, IRect, IVec2};
use sf_sim::{Material, MaterialKind, World};
use std::collections::VecDeque;

const PLAYERS: usize = 2;
const LANDING_UNITS: u8 = 4;
const SHOWCASE_AMMO: i8 = 9;
const SHOOTER: u8 = 0;
const TARGET: u8 = 1;
const MELEE_DISTANCE: i32 = 14;
const RANGED_DISTANCE: i32 = 90;
const MELEE_REACH: i32 = 8;
const MARGIN: i32 = 48;
const VEHICLE_GAP: i32 = 2;
const APPROACH_TICKS: u32 = 120;
const MARCH_TICKS: u32 = 600;
const MARCH_FAR: i32 = 24;
const MARCH_NEAR: i32 = 8;
const JUMP_CHECK_TICKS: u32 = 40;
const TAIL_TICKS: u32 = 60;
const SECOND_PRESS_TICKS: u32 = 120;
const DRILL_DIG_TICKS: u32 = 150;
const SWING_TICKS: u32 = 30;
const ROPE_SHOT_TICKS: u32 = 45;
const CHOICE_WAIT_TICKS: u32 = 25;
const VEHICLE_TICKS: u32 = 240;
const CLIMB_TICKS: u32 = 60;
const GUN_TICKS: u32 = 60;
const RETREAT_WALK_TICKS: u32 = 90;
const SALVO_GAP_TICKS: u32 = 20;
const DEFAULT_AIM: i32 = 45;
const BAT_AIM: i32 = 30;
const TANK_LOFT: i32 = 5;
const CHARGED_ANGLES: [i32; 8] = [10, 20, 30, 40, 45, 55, 65, 75];
const POWER_STEP: usize = 4;
const WEAKEST_POWER: u32 = 10;
const TRAJECTORY_TICKS: u32 = 600;
const HOOK_ANGLES: [i32; 8] = [45, 55, 35, 65, 25, 75, 15, 85];
const HOOK_LENGTH: i32 = 30;
const GIRDER_HEADROOM: i32 = 30;
const DIVE_TICKS: u32 = 60;
const BORE_RUN_TICKS: u32 = 200;
const TELEPORT_HEIGHT: i32 = 2 * UNIT_HEIGHT;
const TELEPORT_ASIDE: i32 = 20;
const BUILD_OFFSETS: [i32; 8] = [14, 18, 22, 28, 34, 40, -14, -22];
const REAR_BUILD_OFFSETS: [i32; 8] = [-14, -18, -22, -28, 14, 18, 22, 28];
const QUAY_BEFORE_MIDDLE: i32 = 80;
const QUAY_HEIGHT: i32 = 10;
const HARBOUR_DEPTH: i32 = 50;
const CRUISE_TICKS: u32 = 300;
const POOL_WIDTH: i32 = 70;
const POOL_DEPTH: i32 = 6;
const POOL_SHOOTER_BACK: i32 = 30;
const POOL_TARGET_AHEAD: i32 = 55;
const POOL_TOWER_BACK: i32 = 6;
const POOL_SHOCK_TICKS: u32 = TESLA_CHARGE_TICKS + TESLA_INTERVAL_TICKS + SHOCK_TICKS;
const VEHICLES: [VehicleKind; 4] = [
    VehicleKind::Tank,
    VehicleKind::Helicopter,
    VehicleKind::Borer,
    VehicleKind::Submarine,
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Exhibit {
    Weapon(WeaponKind),
    Vehicle(VehicleKind),
    Landing,
    Supply,
    Hauler,
    TeslaWater,
}

fn snake_case(name: &str) -> String {
    let mut snake = String::new();
    for letter in name.chars() {
        if letter.is_ascii_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
    }
    snake
}

impl Exhibit {
    pub fn all() -> Vec<Exhibit> {
        WeaponKind::ALL
            .into_iter()
            .map(Exhibit::Weapon)
            .chain(VEHICLES.into_iter().map(Exhibit::Vehicle))
            .chain([
                Exhibit::Landing,
                Exhibit::Supply,
                Exhibit::Hauler,
                Exhibit::TeslaWater,
            ])
            .collect()
    }

    pub fn name(self) -> String {
        match self {
            Exhibit::Weapon(weapon) => snake_case(&format!("{weapon:?}")),
            Exhibit::Vehicle(kind) => snake_case(&format!("{kind:?}")),
            Exhibit::Landing => "landing".to_string(),
            Exhibit::Supply => "supply".to_string(),
            Exhibit::Hauler => "hauler".to_string(),
            Exhibit::TeslaWater => "tesla_water".to_string(),
        }
    }

    pub fn from_name(name: &str) -> Option<Exhibit> {
        Exhibit::all()
            .into_iter()
            .find(|exhibit| exhibit.name() == name)
    }

    fn distance(self) -> i32 {
        match self {
            Exhibit::Weapon(WeaponKind::Fist | WeaponKind::Bat) => MELEE_DISTANCE,
            _ => RANGED_DISTANCE,
        }
    }
}

#[derive(Copy, Clone)]
enum Until {
    Action,
    TurnOver,
    TargetTurn,
    Parked,
    Delivered,
    SecondFuture,
    Choice,
}

#[derive(Clone)]
enum Cue {
    Wait(Until),
    Prepare,
    Mark,
    Hold(Buttons, u32),
    Send(Command),
    Face(u8, IVec2),
    Aim(i32),
    Approach(u32),
    Burst,
    Barrel(i32),
    March(u32),
    ReturnFire,
}

pub struct Showcase {
    exhibit: Exhibit,
    cues: VecDeque<Cue>,
    turn: u32,
    heading: i32,
    last_column: i32,
}

fn standing_row(world: &World, x: i32) -> Option<i32> {
    let ground = (0..world.height())
        .find(|&y| world.rect_blocked(IRect::from_pos_size(x, y, UNIT_WIDTH, 1)))?;
    let columns = x..x + UNIT_WIDTH;
    let planted = columns.clone().any(|column| {
        matches!(
            world.material(column, ground),
            Material::Wood | Material::Leaves
        )
    });
    let wet = columns.clone().any(|column| {
        (0..=ground).any(|y| world.material(column, y).kind() == MaterialKind::Liquid)
    });
    let fiery = columns
        .clone()
        .any(|column| world.material(column, ground) == Material::Lava);
    (ground >= UNIT_HEIGHT && !planted && !wet && !fiery).then(|| ground - UNIT_HEIGHT)
}

fn body_center(x: i32, y: i32) -> IVec2 {
    IVec2 {
        x: x + UNIT_WIDTH / 2,
        y: y + UNIT_HEIGHT / 2,
    }
}

fn clear(world: &World, from: IVec2, to: IVec2) -> bool {
    line_walk(from, to).all(|cell| !world.is_blocking(cell.x, cell.y))
}

fn hook_aim(world: &World, from: IVec2) -> Option<i32> {
    HOOK_ANGLES.into_iter().find(|&degrees| {
        hook_point(world, from, Angle::from_tenths(degrees * 10).dir()).is_some_and(|anchor| {
            let (dx, dy) = (anchor.hook.x - from.x, anchor.hook.y - from.y);
            dx * dx + dy * dy >= HOOK_LENGTH * HOOK_LENGTH
        })
    })
}

fn parking_spread(world: &World, x: i32, kind: VehicleKind) -> Option<i32> {
    let (width, height) = kind.size();
    let left = x - width - VEHICLE_GAP;
    let grounds: Vec<i32> = (left..left + width)
        .map(|column| {
            (0..world.height())
                .find(|&y| world.is_blocking(column, y))
                .unwrap_or(world.height())
        })
        .collect();
    let highest = grounds.iter().copied().min()?;
    let lowest = grounds.iter().copied().max()?;
    (highest >= height && lowest < world.height()).then(|| lowest - highest)
}

fn spawns(exhibit: Exhibit, world: &World) -> Vec<IVec2> {
    let distance = exhibit.distance();
    let middle = world.width() / 2 - distance / 2;
    (MARGIN..world.width() - MARGIN - distance - UNIT_WIDTH)
        .filter_map(|x| {
            let near = standing_row(world, x)?;
            let far = standing_row(world, x + distance)?;
            let from = body_center(x, near);
            let blocked = !clear(world, from, body_center(x + distance, far));
            let awkward = match exhibit {
                Exhibit::Vehicle(kind) => parking_spread(world, x, kind)?,
                Exhibit::Weapon(WeaponKind::Grapple) => i32::from(hook_aim(world, from).is_none()),
                _ => 0,
            };
            let score = (awkward, blocked, (near - far).abs(), (x - middle).abs());
            Some((score, x))
        })
        .min()
        .map(|(_, x)| {
            vec![
                IVec2 { x, y: 0 },
                IVec2 {
                    x: x + distance,
                    y: 0,
                },
            ]
        })
        .unwrap_or_default()
}

fn quay_edge(width: i32) -> i32 {
    width / 2 - QUAY_BEFORE_MIDDLE
}

fn harbour(settings: &GameSettings, seed: u64) -> World {
    let (width, height) = settings.grid_size();
    let mut world = World::new(width, height, seed);
    let surface = height * 2 / 3;
    let bed = surface + HARBOUR_DEPTH;
    for y in surface - QUAY_HEIGHT..height {
        for x in 0..width {
            let material = if y >= bed || x >= quay_edge(width) {
                Material::Rock
            } else if y >= surface {
                Material::Water
            } else {
                Material::Empty
            };
            world.place(x, y, material);
        }
    }
    world
}

fn quayside(world: &World) -> Vec<IVec2> {
    let x = quay_edge(world.width()) + 2;
    vec![
        IVec2 { x, y: 0 },
        IVec2 {
            x: x + RANGED_DISTANCE,
            y: 0,
        },
    ]
}

fn ground_row(height: i32) -> i32 {
    height * 2 / 3
}

fn pool_edge(width: i32) -> i32 {
    (width - POOL_WIDTH) / 2
}

fn pool(settings: &GameSettings, seed: u64) -> World {
    let (width, height) = settings.grid_size();
    let mut world = World::new(width, height, seed);
    let surface = ground_row(height);
    let water = pool_edge(width)..pool_edge(width) + POOL_WIDTH;
    for y in surface..height {
        for x in 0..width {
            let material = if y < surface + POOL_DEPTH && water.contains(&x) {
                Material::Water
            } else {
                Material::Rock
            };
            world.place(x, y, material);
        }
    }
    world
}

fn poolside(world: &World) -> Vec<IVec2> {
    let edge = pool_edge(world.width());
    vec![
        IVec2 {
            x: edge - POOL_SHOOTER_BACK,
            y: 0,
        },
        IVec2 {
            x: edge + POOL_TARGET_AHEAD,
            y: 0,
        },
    ]
}

fn pool_script(game: &Game) -> Vec<Cue> {
    let world = game.world();
    let foot = IVec2 {
        x: pool_edge(world.width()) - POOL_TOWER_BACK,
        y: ground_row(world.height()) - 1,
    };
    let mut cues = vec![
        Cue::Send(Command::SelectWeapon(WeaponKind::Tesla)),
        Cue::Face(SHOOTER, unit(game, TARGET).center()),
        Cue::Send(Command::SetTarget(foot)),
    ];
    press(&mut cues, Buttons::FIRE);
    cues.push(Cue::Hold(Buttons::empty(), POOL_SHOCK_TICKS));
    cues.push(Cue::Hold(Buttons::empty(), TAIL_TICKS));
    cues
}

fn moor(game: &mut Game) {
    let pilot = unit(game, SHOOTER).rect();
    let width = VehicleKind::Submarine.size().0;
    let Some(x) = berths(game.world())
        .into_iter()
        .filter(|&x| x + width <= pilot.min_x)
        .max()
    else {
        return;
    };
    let Some(surface) =
        (0..game.world().height()).find(|&y| game.world().material(x, y) == Material::Water)
    else {
        return;
    };
    let exposed = VehicleKind::Submarine.size().1 - SUBMARINE_WATERLINE;
    let top_left = IVec2 {
        x,
        y: surface - exposed,
    };
    game.add_vehicle(VehicleKind::Submarine, top_left);
}

fn unit(game: &Game, id: u8) -> &Unit {
    &game.units()[usize::from(id)]
}

fn toward(from: i32, to: i32) -> Buttons {
    if to < from {
        Buttons::LEFT
    } else {
        Buttons::RIGHT
    }
}

fn elevation(from: IVec2, to: IVec2) -> i32 {
    let (dx, dy) = (i64::from((to.x - from.x).abs()), i64::from(to.y - from.y));
    (AIM_MIN_DEGREES..=AIM_MAX_DEGREES)
        .max_by_key(|&degrees| {
            let direction = Angle::from_tenths(degrees * 10).dir();
            i64::from(direction.x.raw()) * dx + i64::from(direction.y.raw()) * dy
        })
        .unwrap_or(0)
}

fn best_shot(game: &Game, shooter: u8, weapon: WeaponKind, at: IVec2) -> (i32, u32) {
    let mut probe = unit(game, shooter).clone();
    probe.facing = if at.x < probe.center().x {
        Facing::Left
    } else {
        Facing::Right
    };
    let mut best = (i64::MAX, DEFAULT_AIM, POWER_TICKS / 2);
    for degrees in CHARGED_ANGLES {
        probe.aim_degrees = degrees;
        for power in (WEAKEST_POWER..POWER_TICKS).step_by(POWER_STEP) {
            let Some(impact) = aim_trajectory(game, &probe, weapon, power, TRAJECTORY_TICKS).impact
            else {
                continue;
            };
            let miss = i64::from(impact.x - at.x).pow(2) + i64::from(impact.y - at.y).pow(2);
            if miss < best.0 {
                best = (miss, degrees, power);
            }
        }
    }
    (best.1, best.2)
}

fn press(cues: &mut Vec<Cue>, buttons: Buttons) {
    cues.push(Cue::Hold(buttons, 1));
    cues.push(Cue::Hold(Buttons::empty(), 1));
}

fn charge(cues: &mut Vec<Cue>, ticks: u32) {
    cues.push(Cue::Hold(Buttons::FIRE, ticks));
    cues.push(Cue::Hold(Buttons::empty(), 1));
}

fn foot_of_build(game: &Game, weapon: WeaponKind) -> IVec2 {
    let builder = unit(game, SHOOTER);
    let center = builder.center();
    let offsets = match weapon {
        WeaponKind::Interceptor => REAR_BUILD_OFFSETS,
        _ => BUILD_OFFSETS,
    };
    let width = match weapon.behavior() {
        Behavior::Build(kind) => kind.size().0,
        _ => 1,
    };
    offsets
        .into_iter()
        .filter_map(|offset| {
            let x = center.x + offset;
            let ground = (x - width / 2..x - width / 2 + width)
                .filter_map(|column| {
                    (center.y - GIRDER_HEADROOM..game.world().height())
                        .find(|&y| game.world().is_blocking(column, y))
                })
                .min()?;
            Some(IVec2 { x, y: ground - 1 })
        })
        .find(|&foot| match weapon.behavior() {
            Behavior::Build(kind) => game.may_build(builder, kind, foot),
            _ => game.stairs_of(builder, foot).is_some(),
        })
        .unwrap_or(center)
}

fn is_building(weapon: WeaponKind) -> bool {
    matches!(
        weapon.behavior(),
        Behavior::Build(_) | Behavior::Stairs | Behavior::Fort
    )
}

impl Showcase {
    pub fn settings() -> GameSettings {
        GameSettings {
            map_size: MapSize::Medium,
            terrain: TerrainMode::Generated,
            units_per_player: 1,
            wind: false,
            crates: CrateRate::Off,
            ammo: [SHOWCASE_AMMO; WeaponKind::COUNT],
            ..GameSettings::default()
        }
    }

    pub fn open(exhibit: Exhibit, seed: u64) -> (Game, Showcase) {
        let mut settings = Showcase::settings();
        if exhibit == Exhibit::Landing {
            settings.units_per_player = LANDING_UNITS;
        }
        let harboured = exhibit == Exhibit::Vehicle(VehicleKind::Submarine);
        let world = if harboured {
            harbour(&settings, seed)
        } else if exhibit == Exhibit::TeslaWater {
            pool(&settings, seed)
        } else {
            generate(&settings, PLAYERS, seed)
        };
        let spawns = match exhibit {
            Exhibit::Landing => Vec::new(),
            Exhibit::TeslaWater => poolside(&world),
            _ if harboured => quayside(&world),
            _ => spawns(exhibit, &world),
        };
        let mut game = Game::with_spawns(settings, PLAYERS, &world, seed, &spawns);
        game.last_player = Some(TARGET);
        let mut cues = VecDeque::from([Cue::Wait(Until::Action)]);
        match exhibit {
            Exhibit::Landing => cues.push_back(Cue::Hold(Buttons::empty(), TAIL_TICKS)),
            _ => cues.push_back(Cue::Prepare),
        }
        let showcase = Showcase {
            exhibit,
            cues,
            turn: 0,
            heading: 0,
            last_column: 0,
        };
        (game, showcase)
    }

    pub fn finished(&self) -> bool {
        self.cues.is_empty()
    }

    pub fn input(&mut self, game: &mut Game) -> TickInput {
        while let Some(cue) = self.cues.pop_front() {
            if let Some(input) = self.play(cue, game) {
                return input;
            }
        }
        TickInput::default()
    }

    fn held(buttons: Buttons) -> Option<TickInput> {
        Some(TickInput {
            buttons,
            commands: Vec::new(),
        })
    }

    fn again(&mut self, cue: Cue, buttons: Buttons) -> Option<TickInput> {
        self.cues.push_front(cue);
        Showcase::held(buttons)
    }

    fn play(&mut self, cue: Cue, game: &mut Game) -> Option<TickInput> {
        let over = matches!(game.phase(), Phase::RoundOver | Phase::MatchOver);
        match cue {
            Cue::Wait(until) => {
                if over || self.reached(until, game) {
                    None
                } else {
                    self.again(cue, Buttons::empty())
                }
            }
            Cue::Prepare => {
                for cue in self.script(game).into_iter().rev() {
                    self.cues.push_front(cue);
                }
                None
            }
            Cue::Mark => {
                self.turn = game.turns_played();
                None
            }
            Cue::Hold(_, 0) => None,
            Cue::Hold(buttons, ticks) => {
                self.cues.push_front(Cue::Hold(buttons, ticks - 1));
                Showcase::held(buttons)
            }
            Cue::Send(command) => Some(TickInput {
                buttons: Buttons::empty(),
                commands: vec![command],
            }),
            Cue::Face(id, at) => {
                let shooter = unit(game, id);
                let wanted = toward(shooter.center().x, at.x);
                let facing = match shooter.facing {
                    Facing::Left => Buttons::LEFT,
                    Facing::Right => Buttons::RIGHT,
                };
                if wanted == facing {
                    None
                } else {
                    self.cues.push_front(Cue::Hold(Buttons::empty(), 1));
                    Showcase::held(wanted)
                }
            }
            Cue::Aim(degrees) => {
                let aim = game
                    .active_unit()
                    .map_or(degrees, |id| unit(game, id).aim_degrees);
                if aim == degrees || game.phase() != Phase::Action {
                    Showcase::held(Buttons::empty())
                } else if aim < degrees {
                    self.again(cue, Buttons::UP)
                } else {
                    self.again(cue, Buttons::DOWN)
                }
            }
            Cue::Approach(ticks) => {
                let from = unit(game, SHOOTER).center().x;
                let to = unit(game, TARGET).center().x;
                if ticks == 0 || (to - from).abs() <= MELEE_REACH {
                    Showcase::held(Buttons::empty())
                } else {
                    self.again(Cue::Approach(ticks - 1), toward(from, to))
                }
            }
            Cue::Burst => {
                if game.phase() == Phase::Action {
                    self.again(cue, Buttons::FIRE)
                } else {
                    Showcase::held(Buttons::empty())
                }
            }
            Cue::Barrel(tenths) => {
                let aim = game
                    .vehicle_of(SHOOTER)
                    .map_or(tenths, |tank| tank.aim_tenths);
                if aim >= tenths || game.phase() != Phase::Action {
                    Showcase::held(Buttons::empty())
                } else {
                    self.again(cue, Buttons::UP)
                }
            }
            Cue::March(ticks) => {
                if ticks == 0 || over {
                    None
                } else {
                    let buttons = self.march(game, ticks);
                    self.again(Cue::March(ticks - 1), buttons)
                }
            }
            Cue::ReturnFire => {
                for cue in self.return_fire(game).into_iter().rev() {
                    self.cues.push_front(cue);
                }
                None
            }
        }
    }

    fn reached(&self, until: Until, game: &Game) -> bool {
        let action = game.phase() == Phase::Action;
        match until {
            Until::Action => action,
            Until::TurnOver => {
                game.turns_played() > self.turn
                    && matches!(game.phase(), Phase::TurnIntro | Phase::Action)
            }
            Until::TargetTurn => {
                action && game.turns_played() > self.turn && game.active_unit() == Some(TARGET)
            }
            Until::Parked => game.vehicles_at_rest(),
            Until::Delivered => {
                game.flyovers().is_empty()
                    && game.crates.iter().all(|supply| supply.grounded)
                    && game.vehicles_at_rest()
            }
            Until::SecondFuture => {
                action
                    && game
                        .time_split()
                        .is_some_and(|split| split.stage == TimeStage::Second)
            }
            Until::Choice => game.phase() == Phase::TimeChoice,
        }
    }

    fn march(&mut self, game: &Game, ticks: u32) -> Buttons {
        let walker = unit(game, TARGET).center().x;
        let goal = game
            .buildings()
            .first()
            .map_or_else(|| unit(game, SHOOTER).center().x, |tower| tower.center().x);
        let gap = goal - walker;
        if self.heading == 0 || gap.abs() > MARCH_FAR {
            self.heading = gap.signum();
        } else if gap.abs() < MARCH_NEAR {
            self.heading = -self.heading;
        }
        let mut buttons = toward(0, self.heading);
        if ticks.is_multiple_of(JUMP_CHECK_TICKS) {
            if walker == self.last_column {
                buttons |= Buttons::JUMP;
            }
            self.last_column = walker;
        }
        buttons
    }

    fn return_fire(&mut self, game: &mut Game) -> Vec<Cue> {
        let at = unit(game, SHOOTER).center();
        let (degrees, power) = best_shot(game, TARGET, WeaponKind::Rocket, at);
        let mut cues = vec![
            Cue::Send(Command::SelectWeapon(WeaponKind::Rocket)),
            Cue::Face(TARGET, at),
            Cue::Aim(degrees),
        ];
        charge(&mut cues, power);
        cues
    }

    fn script(&mut self, game: &mut Game) -> Vec<Cue> {
        match self.exhibit {
            Exhibit::Weapon(weapon) => weapon_script(game, weapon),
            Exhibit::Vehicle(kind) => vehicle_script(game, kind),
            Exhibit::Landing => Vec::new(),
            Exhibit::TeslaWater => pool_script(game),
            Exhibit::Supply => {
                let near = unit(game, SHOOTER).center().x + RANGED_DISTANCE / 2;
                let cargo = Cargo::Crate {
                    kind: CrateKind::Health,
                    x: near,
                };
                game.launch_from_nearest_edge(FlyoverKind::Supply, vec![cargo]);
                delivery_script()
            }
            Exhibit::Hauler => {
                let near = unit(game, SHOOTER).center().x + RANGED_DISTANCE / 3;
                let cargo = Cargo::Vehicle {
                    kind: VehicleKind::Tank,
                    x: near,
                };
                game.launch_from_nearest_edge(FlyoverKind::Hauler, vec![cargo]);
                delivery_script()
            }
        }
    }
}

fn delivery_script() -> Vec<Cue> {
    vec![
        Cue::Hold(Buttons::empty(), 1),
        Cue::Wait(Until::Delivered),
        Cue::Hold(Buttons::empty(), TAIL_TICKS),
    ]
}

fn park(game: &mut Game, kind: VehicleKind) {
    let pilot = unit(game, SHOOTER).rect();
    let (width, height) = kind.size();
    let left = (pilot.min_x - width - VEHICLE_GAP).max(0);
    let ground = (left..left + width)
        .filter_map(|x| {
            (pilot.min_y - height..game.world().height())
                .find(|&y| y >= 0 && game.world().is_blocking(x, y))
        })
        .min()
        .unwrap_or(pilot.max_y + 1);
    let top_left = IVec2 {
        x: left,
        y: (ground - height).max(0),
    };
    game.add_vehicle(kind, top_left);
}

fn vehicle_script(game: &mut Game, kind: VehicleKind) -> Vec<Cue> {
    if kind == VehicleKind::Submarine {
        moor(game);
    } else {
        park(game, kind);
    }
    let mut cues = vec![
        Cue::Hold(Buttons::empty(), 1),
        Cue::Wait(Until::Parked),
        Cue::Mark,
    ];
    press(&mut cues, Buttons::BACKFLIP);
    match kind {
        VehicleKind::Tank => {
            let from = unit(game, SHOOTER).center();
            let at = unit(game, TARGET).center();
            let degrees = (elevation(from, at) + TANK_LOFT).clamp(TANK_AIM_MIN, TANK_AIM_MAX);
            cues.push(Cue::Hold(Buttons::RIGHT, VEHICLE_TICKS));
            cues.push(Cue::Hold(Buttons::LEFT, VEHICLE_TICKS));
            press(&mut cues, Buttons::RIGHT);
            cues.push(Cue::Barrel(degrees * 10));
            press(&mut cues, Buttons::FIRE);
        }
        VehicleKind::Helicopter => {
            cues.push(Cue::Hold(Buttons::UP, CLIMB_TICKS));
            cues.push(Cue::Hold(Buttons::RIGHT, VEHICLE_TICKS));
            cues.push(Cue::Hold(Buttons::LEFT, VEHICLE_TICKS));
            cues.push(Cue::Hold(Buttons::RIGHT | Buttons::FIRE, GUN_TICKS));
            press(&mut cues, Buttons::BACKFLIP);
        }
        VehicleKind::Borer => {
            cues.push(Cue::Hold(Buttons::RIGHT, VEHICLE_TICKS));
            cues.push(Cue::Wait(Until::Parked));
            press(&mut cues, Buttons::FIRE);
            let digging = Buttons::FIRE | Buttons::RIGHT;
            cues.push(Cue::Hold(digging | Buttons::DOWN, DIVE_TICKS));
            cues.push(Cue::Hold(digging, BORE_RUN_TICKS));
            cues.push(Cue::Hold(digging | Buttons::UP, DIVE_TICKS));
            cues.push(Cue::Hold(Buttons::empty(), 1));
            cues.push(Cue::Wait(Until::Parked));
            press(&mut cues, Buttons::BACKFLIP);
        }
        VehicleKind::Submarine => {
            let enemy = unit(game, TARGET).center();
            cues.push(Cue::Hold(Buttons::DOWN | Buttons::LEFT, VEHICLE_TICKS));
            cues.push(Cue::Hold(Buttons::UP | Buttons::RIGHT, VEHICLE_TICKS));
            cues.push(Cue::Send(Command::SetTarget(enemy)));
            press(&mut cues, Buttons::FIRE);
            cues.push(Cue::Hold(Buttons::empty(), CRUISE_TICKS));
            press(&mut cues, Buttons::BACKFLIP);
        }
    }
    cues.push(Cue::Wait(Until::TurnOver));
    cues.push(Cue::Hold(Buttons::empty(), TAIL_TICKS));
    cues
}

fn weapon_script(game: &mut Game, weapon: WeaponKind) -> Vec<Cue> {
    let shooter = unit(game, SHOOTER).center();
    let enemy = unit(game, TARGET).center();
    let spec = weapon.spec();
    let mut cues = vec![
        Cue::Mark,
        Cue::Send(Command::SelectWeapon(weapon)),
        Cue::Face(SHOOTER, enemy),
    ];
    let target = spec.aiming.needs_target().then(|| match weapon {
        WeaponKind::Teleporter => IVec2 {
            x: enemy.x + (shooter.x - enemy.x).signum() * TELEPORT_ASIDE,
            y: enemy.y - TELEPORT_HEIGHT,
        },
        WeaponKind::Girder => IVec2 {
            x: (shooter.x + enemy.x) / 2,
            y: shooter.y - GIRDER_HEADROOM,
        },
        _ if is_building(weapon) => foot_of_build(game, weapon),
        _ => enemy,
    });
    if let Some(point) = target {
        cues.push(Cue::Send(Command::SetTarget(point)));
    }
    match weapon.behavior() {
        Behavior::Melee | Behavior::Bat => {
            cues.push(Cue::Approach(APPROACH_TICKS));
            if weapon.behavior() == Behavior::Bat {
                cues.push(Cue::Aim(BAT_AIM));
            }
            press(&mut cues, Buttons::FIRE);
        }
        Behavior::Hitscan | Behavior::Beam => {
            cues.push(Cue::Aim(elevation(shooter, enemy)));
            for _ in 0..spec.shots {
                press(&mut cues, Buttons::FIRE);
                cues.push(Cue::Hold(Buttons::empty(), SALVO_GAP_TICKS));
            }
        }
        Behavior::Burst => {
            cues.push(Cue::Aim(elevation(shooter, enemy)));
            cues.push(Cue::Burst);
        }
        Behavior::Drill => {
            cues.push(Cue::Hold(Buttons::FIRE, 1));
            cues.push(Cue::Hold(Buttons::FIRE | Buttons::DOWN, DRILL_DIG_TICKS));
            cues.push(Cue::Hold(Buttons::empty(), DRILL_IDLE_TICKS));
        }
        Behavior::Grapple => {
            let degrees = hook_aim(game.world(), shooter).unwrap_or(DEFAULT_AIM);
            cues.push(Cue::Aim(degrees));
            press(&mut cues, Buttons::FIRE);
            cues.push(Cue::Hold(Buttons::RIGHT, SWING_TICKS));
            cues.push(Cue::Hold(Buttons::LEFT, SWING_TICKS));
            charge(&mut cues, ROPE_SHOT_TICKS);
            press(&mut cues, Buttons::JUMP);
        }
        Behavior::TimePill => {
            press(&mut cues, Buttons::FIRE);
            cues.push(Cue::Wait(Until::Action));
            cues.push(Cue::Face(SHOOTER, IVec2 { x: 0, y: 0 }));
            cues.push(Cue::Aim(DEFAULT_AIM));
            charge(&mut cues, ROPE_SHOT_TICKS);
            cues.push(Cue::Wait(Until::SecondFuture));
            cues.push(Cue::Face(SHOOTER, enemy));
            cues.push(Cue::Aim(DEFAULT_AIM));
            charge(&mut cues, ROPE_SHOT_TICKS);
            cues.push(Cue::Wait(Until::Choice));
            cues.push(Cue::Hold(Buttons::empty(), CHOICE_WAIT_TICKS));
            press(&mut cues, Buttons::RIGHT);
            press(&mut cues, Buttons::LEFT);
            press(&mut cues, Buttons::FIRE);
        }
        Behavior::Sheep => {
            press(&mut cues, Buttons::FIRE);
            cues.push(Cue::Hold(Buttons::empty(), SECOND_PRESS_TICKS));
            press(&mut cues, Buttons::FIRE);
        }
        Behavior::Clone => {
            cues.push(Cue::Aim(DEFAULT_AIM));
            charge(&mut cues, ROPE_SHOT_TICKS);
            cues.push(Cue::Hold(Buttons::empty(), SECOND_PRESS_TICKS));
            press(&mut cues, Buttons::FIRE);
        }
        Behavior::Placed | Behavior::Mine => {
            press(&mut cues, Buttons::FIRE);
            cues.push(Cue::Hold(toward(enemy.x, shooter.x), RETREAT_WALK_TICKS));
        }
        _ if spec.aiming.charges() => {
            if let Some(point) = target {
                game.target = Some(point);
            }
            let (degrees, power) = best_shot(game, SHOOTER, weapon, enemy);
            game.target = None;
            cues.push(Cue::Aim(degrees));
            charge(&mut cues, power);
        }
        _ => {
            if spec.aiming == Aiming::Angle {
                cues.push(Cue::Aim(DEFAULT_AIM));
            }
            press(&mut cues, Buttons::FIRE);
        }
    }
    if is_building(weapon) {
        cues.push(Cue::Wait(Until::TargetTurn));
        cues.push(Cue::Mark);
        if weapon == WeaponKind::Interceptor {
            cues.push(Cue::ReturnFire);
        } else {
            cues.push(Cue::March(MARCH_TICKS));
            cues.push(Cue::Send(Command::SkipTurn));
        }
    }
    cues.push(Cue::Wait(Until::TurnOver));
    cues.push(Cue::Hold(Buttons::empty(), TAIL_TICKS));
    cues
}
