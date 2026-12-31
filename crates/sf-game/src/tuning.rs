use sf_core::{Fx, FxVec2};
use std::ops::RangeInclusive;

pub const TICKS_PER_SECOND: u32 = 60;
pub const UNIT_WIDTH: i32 = 5;
pub const UNIT_HEIGHT: i32 = 9;
pub const GRAVITY: Fx = Fx::from_ratio(15, 100);
pub const MAX_FALL_SPEED: Fx = Fx::from_int(6);
pub const WALK_TICKS_PER_CELL: u32 = 5;
pub const LIQUID_WALK_TICKS_PER_CELL: u32 = 10;
pub const SHORE_SLIP_TICKS: u32 = 4;
pub const MAX_STEP_UP: i32 = 3;
pub const CLIMB_TICKS_PER_CELL: u32 = 8;
pub const CLIMB_RELEASE_JUMP: FxVec2 = FxVec2::new(Fx::from_ratio(3, 5), Fx::from_ratio(-16, 10));
pub const JUMP_FORWARD: FxVec2 = FxVec2::new(Fx::from_ratio(9, 10), Fx::from_ratio(-16, 10));
pub const AIR_JUMPS: u8 = 1;
pub const AIR_JUMP: FxVec2 = FxVec2::new(Fx::from_ratio(1, 2), Fx::from_ratio(-17, 10));
pub const JUMP_BACK: FxVec2 = FxVec2::new(Fx::from_ratio(-1, 5), Fx::from_ratio(-24, 10));
pub const PARACHUTE_FALL_SPEED: Fx = Fx::HALF;
pub const PARACHUTE_DRIFT_PER_WIND: Fx = Fx::from_ratio(1, 50);
pub const LIQUID_FALL_SPEED: Fx = Fx::from_ratio(6, 10);
pub const SAFE_FALL_SPEED: Fx = Fx::from_ratio(27, 10);
pub const FALL_DAMAGE_PER_SPEED: i32 = 20;
pub const HAZARD_INTERVAL_TICKS: u32 = 15;
pub const LAVA_DAMAGE: i32 = 5;
pub const ACID_DAMAGE: i32 = 3;
pub const FIRE_DAMAGE: i32 = 2;
pub const DROWN_DAMAGE: i32 = 1;
pub const LIQUID_RISE_SPEED: Fx = Fx::HALF;
pub const BURIED_NUDGE: i32 = 2;
pub const BURIED_RISE_TICKS: u32 = 4;
pub const SUFFOCATION_TICKS: u32 = 20;
pub const SUFFOCATION_DAMAGE: i32 = 4;
pub const SUFFOCATION_CELLS: u32 = 23;
pub const SEA_MARGIN: i32 = 160;
pub const CAVERN_MARGIN: i32 = 48;
pub const OUTSIDE_DAMAGE: i32 = 2;
pub const OUTSIDE_DAMAGE_TICKS: u32 = 30;
pub const OUTSIDE_PULL: Fx = Fx::HALF;
pub const SINK_TICKS: u32 = 60;
pub const LAVA_SPLASH_CELLS: u32 = 4;
pub const LAVA_LAKE_CELLS: u32 = 20;
pub const LAVA_SPLASH_DAMAGE: i32 = 1;
pub const LAVA_POOL_DAMAGE: i32 = 3;
pub const BURN_TICKS: u32 = 90;
pub const BURN_DAMAGE: i32 = 1;
pub const ESCAPE_HOP_TICKS: u32 = 20;
pub const ESCAPE_HOP: FxVec2 = FxVec2::new(Fx::from_ratio(2, 5), Fx::from_ratio(-13, 10));
pub const ESCAPE_RADIUS: i32 = 48;
pub const AIM_MIN_DEGREES: i32 = -90;
pub const AIM_MAX_DEGREES: i32 = 90;
pub const PRECISE_AIM_TICKS: u32 = 4;
pub const POWER_TICKS: u32 = 90;
pub const MAX_LAUNCH_SPEED: Fx = Fx::from_int(6);
pub const PROJECTILE_MAX_SPEED: Fx = Fx::from_int(8);
pub const LAUNCH_OFFSET: i32 = 5;
pub const OWNER_GRACE_TICKS: u32 = 6;
pub const PROJECTILE_MAX_TICKS: u32 = 1200;
pub const WIND_MAX: i32 = 10;
pub const WIND_ACCEL_PER_UNIT: Fx = Fx::from_ratio(4, 1000);
pub const EXPLOSION_FALLOFF_MARGIN: i32 = 4;
pub const MIN_KNOCKBACK_LIFT: Fx = Fx::HALF;
pub const SIM_EXPLOSION_DAMAGE_PER_RADIUS: i32 = 5;
pub const TURN_INTRO_TICKS: u32 = 90;
pub const SUPPLY_INTRO_TICKS: u32 = 420;
pub const RESOLVE_MIN_TICKS: u32 = 30;
pub const RESOLVE_MAX_TICKS: u32 = 420;
pub const CALM_TICKS: u32 = 90;
pub const BLESSING_TICKS: u32 = 60;
pub const BANANA_PIECES: [(i32, i32); 5] = [
    (-170, -260),
    (-85, -340),
    (0, -380),
    (85, -340),
    (170, -260),
];
pub const BANANA_PIECE_RADIUS: i32 = 9;
pub const BANANA_PIECE_DAMAGE: i32 = 35;
pub const BANANA_PIECE_KNOCKBACK: Fx = Fx::from_int(2);
pub const NAPALM_OIL_RADIUS: i32 = 4;
pub const NAPALM_FIRE_RADIUS: i32 = 2;
pub const SETTLE_MAX_TICKS: u32 = 300;
pub const DROP_MAX_TICKS: u32 = 1500;
pub const ROUND_OVER_TICKS: u32 = 240;
pub const MAX_DRAWN_ROUNDS: u32 = 3;
pub const DROP_MIN_SPACING: i32 = 16;
pub const ARRIVAL_FIRST: u32 = 30;
pub const ARRIVAL_STEP: u32 = 14;
pub const SKY_FRACTION: i32 = 5;
pub const MAX_HP: i32 = 200;
pub const GRENADE_RESTITUTION: Fx = Fx::HALF;
pub const REST_SPEED: Fx = Fx::from_ratio(1, 10);
pub const DYNAMITE_FUSE_TICKS: u32 = 300;
pub const PLACE_OFFSET: i32 = 3;
pub const RIFLE_RANGE: i32 = 240;
pub const FIST_REACH: i32 = 6;
pub const FIST_LIFT: Fx = Fx::from_ratio(3, 2);
pub const XRAY_RANGE: i32 = 2000;
pub const FRAGMENTS: [(i32, i32); 8] = [
    (-220, -160),
    (-150, -190),
    (-90, -210),
    (-40, -220),
    (40, -220),
    (90, -210),
    (150, -190),
    (220, -160),
];
pub const SHARD_RADIUS: i32 = 5;
pub const SHARD_DAMAGE: i32 = 20;
pub const SHARD_KNOCKBACK: Fx = Fx::ONE;
pub const SHARD_GRACE_TICKS: u32 = 8;
pub const WALL_THICKNESS: i32 = 2;
pub const LAUNCHER_SALVO: [(i32, i32); 6] = [
    (-60, 92),
    (-35, 104),
    (-12, 96),
    (12, 108),
    (35, 94),
    (60, 102),
];
pub const BURST_INTERVAL_TICKS: u32 = 4;
pub const BURST_SPREAD_TENTHS: [i32; 8] = [0, 12, -8, 18, -15, 6, -20, 10];
pub const GIRDER_LENGTH: i32 = 28;
pub const GIRDER_THICKNESS: i32 = 4;
pub const GIRDER_RANGE: i32 = 120;
pub const GIRDER_THROW_SPEED: i32 = 3;
pub const GIRDER_MIN_FLIGHT_TICKS: u32 = 14;
pub const GIRDER_MAX_FLIGHT_TICKS: u32 = 45;
pub const GIRDER_UNFOLD_TICKS: u32 = 8;
pub const AIRSTRIKE_MISSILES: i32 = 5;
pub const AIRSTRIKE_SPACING: i32 = 6;
pub const AIRSTRIKE_SPEED: Fx = Fx::from_int(3);
pub const PLANE_MARGIN: i32 = 32;
pub const PLANE_APPROACH_MIN: i32 = 192;
pub const PLANE_RAMP_TICKS: i64 = 45;
pub const PLANE_BRAKE_CELLS: i32 = 120;
pub const PLANE_RECOVER_CELLS: i32 = 48;
pub const BOMBER_HEIGHT: i32 = 20;
pub const ATOMIC_FALL_SPEED: Fx = Fx::from_int(1);
pub const ATOMIC_ACID_RADIUS: i32 = 12;
pub const ATOMIC_FALLOUT: [i32; 6] = [-44, -30, -16, 16, 30, 44];
pub const ATOMIC_FALLOUT_RISE: i32 = 24;
pub const ATOMIC_FALLOUT_RADIUS: i32 = 4;
pub const JET_TOP: i32 = 2;
pub const JET_HEIGHT: i32 = 12;
pub const CARGO_HEIGHT: i32 = 18;
pub const PLANE_GAP: i32 = 2;
pub const CARGO_TOP: i32 = JET_TOP + JET_HEIGHT + PLANE_GAP;
pub const AIRSTRIKE_START_Y: i32 = JET_TOP + JET_HEIGHT;
pub const PLANE_ALTITUDE_PERCENT: i32 = 4;
pub const RELEASE_OPEN_TICKS: u32 = 20;
pub const PARACHUTE_OPEN_TICKS: u32 = 8;

pub fn cargo_top(world_height: i32) -> i32 {
    CARGO_TOP + world_height * PLANE_ALTITUDE_PERCENT / 100
}

pub fn jet_top(world_height: i32) -> i32 {
    JET_TOP + world_height * PLANE_ALTITUDE_PERCENT / 100
}

pub fn cargo_bay_row(world_height: i32) -> i32 {
    cargo_top(world_height) + CARGO_HEIGHT
}

pub fn airstrike_start_y(world_height: i32) -> i32 {
    jet_top(world_height) + JET_HEIGHT
}
pub const DRILL_MIN_TICKS: u32 = 600;
pub const DRILL_TICKS_PER_CELL: u32 = 4;
pub const DRILL_GRIP: i32 = 2;
pub const DRILL_IDLE_TICKS: u32 = 180;
pub const BOT_DRILL_DEPTH: i32 = 30;
pub const BOT_DRILL_TICKS: u32 = 120;
pub const MINE_ARM_TICKS: u32 = 120;
pub const MINE_TRIGGER_RADIUS: i32 = 6;
pub const MINE_FUSE_TICKS: u32 = 30;
pub const CRATE_SIZE: i32 = 5;
pub const CRATE_FALL_TICKS: u32 = 2;
pub const CRATE_MARGIN: i32 = 8;
pub const CRATE_HEAL: i32 = 25;
pub const MAX_AMMO: i8 = 9;
pub const CRATE_AMMO: i8 = 1;
pub const SUDDEN_DEATH_RISE: i32 = 4;
pub const SEASON_TURNS: u32 = 3;
pub const SEASON_COLUMNS_PER_TICK: u32 = 4;
pub const WINTER_SNOWFALL: u32 = 8;
pub const SNOW_DEPTH_CAP: i32 = 3;
pub const SPRING_GRASS_GROWTH: u32 = 8;
pub const SUMMER_MELT: u32 = 4;
pub const AUTUMN_LEAF_FALL: u32 = 16;
pub const GRAPPLE_RANGE: i32 = 240;
pub const ROPE_MIN: Fx = Fx::from_int(8);
pub const ROPE_MAX: Fx = Fx::from_int(260);
pub const ROPE_SLACK_MAX: Fx = Fx::from_int(4);
pub const ROPE_CLIMB: Fx = Fx::from_ratio(3, 4);
pub const ROPE_SWING: Fx = Fx::from_ratio(6, 100);
pub const ROPE_DAMPING: Fx = Fx::from_ratio(995, 1000);
pub const ROPE_MAX_SPEED: Fx = Fx::from_int(4);
pub const ROPE_BOUNCE: Fx = Fx::from_ratio(1, 4);
pub const ROPE_FRICTION: Fx = Fx::from_ratio(9, 10);
pub const ROPE_MAX_ANCHORS: usize = 24;
pub const GRAPPLE_RETREAT_TICKS: u32 = 600;
pub const CLONE_MIN_TICKS: u32 = 60;
pub const CLONE_MAX_TICKS: u32 = 480;
pub const CLONE_STUCK_TICKS: u32 = 20;
pub const MAX_WALKERS: usize = 4;
pub const SHEEP_TICKS: u32 = 600;
pub const SHEEP_STUCK_TICKS: u32 = 12;
pub const HOMING_FREE_TICKS: u32 = 30;
pub const HOMING_GUIDED_TICKS: u32 = 150;
pub const HOMING_TURN_DEGREES: i32 = 4;
pub const HOMING_SPEED: Fx = Fx::from_int(4);
pub const VEHICLE_HP: i32 = 120;
pub const MAX_VEHICLES: usize = 3;
pub const VEHICLE_DROP_ODDS: i32 = 5;
pub const VEHICLE_REACH: i32 = 10;
pub const EJECT_VELOCITY: FxVec2 = FxVec2::new(Fx::from_ratio(12, 10), Fx::from_int(-2));
pub const TANK_WIDTH: i32 = 24;
pub const TANK_HEIGHT: i32 = 13;
pub const HELICOPTER_WIDTH: i32 = 28;
pub const HELICOPTER_HEIGHT: i32 = 14;
pub const SUBMARINE_WIDTH: i32 = 28;
pub const SUBMARINE_HEIGHT: i32 = 12;
pub const SUBMARINE_HP: i32 = 90;
pub const SUBMARINE_DRAFT: i32 = 14;
pub const SUBMARINE_WATERLINE: i32 = 8;
pub const SUBMARINE_SHORE_REACH: i32 = 12;
pub const SUBMARINE_SHORE_CLIMB: i32 = 16;
pub const SUBMARINE_MISSILES: u8 = 3;
pub const SUBMARINE_DIVE_TICKS: u32 = 1200;
pub const SUBMARINE_LEAST: Fx = Fx::from_ratio(1, 76);
pub const SUBMARINE_RATE: Fx = Fx::from_ratio(1, 36);
pub const SUBMARINE_MAX_X: Fx = Fx::from_ratio(12, 10);
pub const SUBMARINE_MAX_Y: Fx = Fx::from_ratio(8, 10);
pub const SUBMARINE_RISE_TICKS: u64 = 2;
pub const SUBMARINE_FUSE_TICKS: u32 = 1800;
pub const SUBMARINE_BLAST_RADIUS: i32 = 18;
pub const SUBMARINE_BLAST_DAMAGE: i32 = 35;
pub const CRUISE_SPEED: i32 = 3;
pub const CRUISE_ALTITUDE_PERCENT: i32 = 12;
pub const CRUISE_RADIUS: i32 = 12;
pub const CRUISE_DAMAGE: i32 = 30;
pub const FLIGHT_TICKS: u32 = 900;
pub const HELICOPTER_LEAST: Fx = Fx::from_ratio(1, 100);
pub const HELICOPTER_RATE: Fx = Fx::from_ratio(1, 11);
pub const HELICOPTER_MAX_X: Fx = Fx::from_ratio(18, 10);
pub const HELICOPTER_MAX_Y: Fx = Fx::from_ratio(11, 10);
pub const HELICOPTER_LANDING_SPEED: Fx = Fx::from_ratio(8, 10);
pub const HELICOPTER_FLARE_SPEED: Fx = Fx::from_ratio(1, 4);
pub const HELICOPTER_FLARE_ROWS: i32 = 12;
pub const HELICOPTER_ROUNDS: u8 = 60;
pub const BULLET_TICKS: u32 = 7;
pub const BULLET_SPEED: Fx = Fx::from_int(6);
pub const BULLET_RADIUS: i32 = 2;
pub const BULLET_DAMAGE: i32 = 5;
pub const BULLET_KNOCKBACK: Fx = Fx::from_ratio(4, 10);
pub const LANDING_DAMAGE: i32 = 25;
pub const TANK_SPEED: Fx = Fx::from_ratio(1, 3);
pub const TANK_LEAST: Fx = Fx::from_ratio(1, 360);
pub const TANK_RATE: Fx = Fx::from_ratio(1, 8);
pub const CLIMB_KEEPS: Fx = Fx::from_ratio(88, 100);
pub const SLOPE_DROP: i32 = 3;
pub const SLOPE_PUSH: Fx = Fx::from_ratio(5, 100);
pub const SLOPE_TOP: Fx = Fx::from_ratio(115, 100);
pub const TANK_STEP_UP: i32 = 5;
pub const EXIT_RISE: i32 = 6;
pub const EXIT_SHIFT: i32 = 4;
pub const BORER_WIDTH: i32 = 22;
pub const BORER_HEIGHT: i32 = 13;
pub const BORER_SPEED: Fx = Fx::from_ratio(1, 4);
pub const BORER_LEAST: Fx = Fx::from_ratio(1, 360);
pub const BORER_RATE: Fx = Fx::from_ratio(1, 10);
pub const BORE_TICKS: u32 = 600;
pub const BORE_DAMAGE: i32 = 10;
pub const BORE_DAMAGE_TICKS: u32 = 15;
pub const BORE_CLOCK: u32 = 60;
pub const BORE_BITES: u8 = 5;
pub const BORE_REACH: i32 = 6;
pub const BORE_KNOCKBACK: Fx = Fx::from_ratio(12, 10);
pub const BORE_LIFT: Fx = Fx::from_ratio(10, 10);
pub const TRACK_DEPTH: i32 = 3;
pub const TRACK_SHADES: [u8; 3] = [0, 0, 3];
pub const TOPPLE_THICKNESS: i32 = 4;
pub const TOPPLE_CELLS: usize = 700;
pub const TOPPLE_REACH: i32 = 12;
pub const SHELL_SPEED: Fx = Fx::from_int(9);
pub const SHELL_GRAVITY: Fx = Fx::from_ratio(3, 100);
pub const SHELL_RADIUS: i32 = 18;
pub const SHELL_DAMAGE: i32 = 22;
pub const SHELL_KNOCKBACK: Fx = Fx::from_int(2);
pub const SHELL_FIRE_RADIUS: i32 = 6;
pub const VEHICLE_DROWN_DAMAGE: i32 = 2;
pub const VEHICLE_CORROSION_DAMAGE: i32 = 5;
pub const WRECK_RADIUS: i32 = 14;
pub const WRECK_DAMAGE: i32 = 30;
pub const WRECK_KNOCKBACK: Fx = Fx::from_int(2);
pub const CRUSH_DAMAGE: i32 = 8;
pub const CRUSH_TICKS: u32 = 360;
pub const TURRET_ROW: i32 = 1;
pub const BARREL_LENGTH: i32 = 14;
pub const TANK_AIM_MIN: i32 = -10;
pub const TANK_AIM_MAX: i32 = 70;
pub const TANK_FINE_TICKS: u8 = 15;
pub const TANK_COARSE_TENTHS: i32 = 10;
pub const TANK_SWING_TICKS: u8 = 30;
pub const VERTICAL_DEGREES: i32 = 90;
pub const VEHICLE_MAX_SPEED: Fx = Fx::from_int(16);

pub const MAX_BUILDINGS: usize = 8;
pub const BUILD_RANGE: i32 = 60;
pub const STAIRS_RANGE: i32 = 90;
pub const STAIRS_STEPS: i32 = 12;
pub const STAIRS_STEP_WIDTH: i32 = 3;
pub const STAIRS_STEP_RISE: i32 = 2;
pub const STAIRS_STEP_DEPTH: i32 = 3;
pub const STAIRS_POST_EVERY: i32 = 4;
pub const STAIRS_POST_WIDTH: i32 = 2;
pub const STAIRS_UNFOLD_TICKS: u32 = 8;
pub const FORT_WIDTH: i32 = 27;
pub const FORT_HEIGHT: i32 = 22;
pub const FORT_WALL: i32 = 4;
pub const FORT_POST: i32 = 3;
pub const FORT_CRENEL_ROWS: i32 = 3;
pub const FORT_FLOOR_ROWS: i32 = 3;
pub const FORT_LIFT: i32 = 19;
pub const FORT_HEADROOM: i32 = 2;
pub const FORT_FOOTING: i32 = 12;
pub const BUILD_LIFT_MAX: i32 = 8;
pub const BUILDING_FALL_TICKS: u64 = 2;
pub const BUILDING_CORROSION_DAMAGE: i32 = 5;
pub const TURRET_SIZE: (i32, i32) = (11, 12);
pub const TURRET_HP: i32 = 60;
pub const TURRET_ROUNDS: u16 = 20;
pub const TURRET_RANGE: i32 = 110;
pub const TURRET_INTERVAL_TICKS: u32 = 36;
pub const TURRET_DAMAGE: i32 = 8;
pub const TURRET_ALERT_TICKS: u32 = 90;
pub const TURRET_AIM_TICKS: u32 = 42;
pub const TURRET_SHOT_SPEED: i32 = 4;
pub const TURRET_SHOT_TICKS: RangeInclusive<u32> = 8..=28;
pub const TURRET_MUZZLE: (i32, i32) = (5, 3);
pub const INTERCEPTOR_SIZE: (i32, i32) = (11, 13);
pub const INTERCEPTOR_HP: i32 = 50;
pub const INTERCEPTOR_MISSILES: u16 = 5;
pub const INTERCEPTOR_RADIUS: i32 = 80;
pub const INTERCEPT_TICKS: u32 = 30;
pub const INTERCEPT_SLOWDOWN: i32 = 4;
pub const TESLA_SIZE: (i32, i32) = (9, 20);
pub const TESLA_HP: i32 = 50;
pub const TESLA_TURNS: u8 = 6;
pub const TESLA_RADIUS: i32 = 45;
pub const TESLA_INTERVAL_TICKS: u32 = 8;
pub const TESLA_CHARGE_TICKS: u32 = 48;
pub const TESLA_REST_TICKS: u32 = 30;
pub const TESLA_DAMAGE: i32 = 12;
pub const TESLA_WATER_CELLS: usize = 6000;
pub const TESLA_WATER_SPARKS: usize = 64;
pub const SHOCK_TICKS: u32 = 120;
pub const WIND_MACHINE_SIZE: (i32, i32) = (12, 14);
pub const WIND_MACHINE_HP: i32 = 50;
pub const WIND_MACHINE_TURNS: u8 = 6;
pub const WIND_MACHINE_REACH: i32 = 70;
pub const WIND_MACHINE_BAND: i32 = 10;
pub const WIND_MACHINE_SHOVE: Fx = Fx::from_ratio(1, 4);
pub const WIND_MACHINE_GUST: Fx = Fx::from_ratio(6, 100);
