pub mod explosion;
pub mod path;
pub mod projectile;
pub mod settings;
pub mod tuning;
pub mod unit;
pub mod weapon;
pub mod zones;

pub use explosion::{ExplosionOutcome, apply_explosion, damage_units};
pub use projectile::{Projectile, ProjectileStep, step_projectile};
pub use settings::{CrateRate, GameSettings, MapSize};
pub use tuning::*;
pub use unit::{Facing, Motion, Unit, UnitControl, UnitStep, step_unit};
pub use weapon::{Aiming, WeaponKind, WeaponSpec};
pub use zones::{BuildCanvas, ZoneData, assemble_world, zone_rect};
