use crate::building::BuildingKind;
use serde::{Deserialize, Serialize};
use sf_core::Fx;
use sf_sim::Material;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WeaponKind {
    Rocket,
    Grenade,
    Rifle,
    Dynamite,
    Drill,
    Airstrike,
    SandBomb,
    WaterBomb,
    LavaCocktail,
    AcidFlask,
    Teleporter,
    Mine,
    RockWall,
    Fist,
    Grapple,
    TimePill,
    AtomicBomb,
    XRay,
    Clone,
    FragGrenade,
    Bubble,
    Bat,
    MachineGun,
    Girder,
    BlessedGrenade,
    Banana,
    Napalm,
    Sheep,
    HomingMissile,
    GrenadeLauncher,
    Turret,
    Stairs,
    Fort,
    Interceptor,
    Tesla,
    Fan,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeaponCategory {
    Shots,
    Explosives,
    Materials,
    Support,
    Tools,
    Buildings,
}

impl WeaponCategory {
    pub const ALL: [WeaponCategory; 6] = [
        WeaponCategory::Shots,
        WeaponCategory::Explosives,
        WeaponCategory::Materials,
        WeaponCategory::Support,
        WeaponCategory::Tools,
        WeaponCategory::Buildings,
    ];

    pub fn name_fr(self) -> &'static str {
        match self {
            WeaponCategory::Shots => "Tirs",
            WeaponCategory::Explosives => "Explosifs",
            WeaponCategory::Materials => "Matières",
            WeaponCategory::Support => "Renforts",
            WeaponCategory::Tools => "Outils",
            WeaponCategory::Buildings => "Bâtiments",
        }
    }

    pub fn weapons(self) -> &'static [WeaponKind] {
        use WeaponKind as W;
        match self {
            WeaponCategory::Shots => &[
                W::Rocket,
                W::Rifle,
                W::MachineGun,
                W::GrenadeLauncher,
                W::HomingMissile,
                W::XRay,
            ],
            WeaponCategory::Explosives => &[
                W::Grenade,
                W::FragGrenade,
                W::BlessedGrenade,
                W::Banana,
                W::Dynamite,
                W::Mine,
            ],
            WeaponCategory::Materials => &[
                W::SandBomb,
                W::WaterBomb,
                W::LavaCocktail,
                W::AcidFlask,
                W::RockWall,
                W::Girder,
            ],
            WeaponCategory::Support => &[
                W::Airstrike,
                W::Napalm,
                W::AtomicBomb,
                W::Sheep,
                W::Clone,
                W::Bubble,
            ],
            WeaponCategory::Tools => &[
                W::Fist,
                W::Bat,
                W::Drill,
                W::Grapple,
                W::Teleporter,
                W::TimePill,
            ],
            WeaponCategory::Buildings => &[
                W::Turret,
                W::Stairs,
                W::Fort,
                W::Interceptor,
                W::Tesla,
                W::Fan,
            ],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Behavior {
    Explosive,
    Bouncing,
    Payload(Material),
    Hitscan,
    Melee,
    Placed,
    Mine,
    Drill,
    Wall,
    Teleport,
    Airstrike,
    Grapple,
    TimePill,
    Atomic,
    Beam,
    Clone,
    Shield,
    Bat,
    Burst,
    Girder,
    Napalm,
    Sheep,
    Homing,
    Launcher,
    Build(BuildingKind),
    Stairs,
    Fort,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Aiming {
    None,
    Angle,
    AngleAndPower,
    Target,
    TargetAndPower,
    Power,
}

impl Aiming {
    pub fn charges(self) -> bool {
        matches!(
            self,
            Aiming::AngleAndPower | Aiming::TargetAndPower | Aiming::Power
        )
    }

    pub fn needs_target(self) -> bool {
        matches!(self, Aiming::Target | Aiming::TargetAndPower)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WeaponSpec {
    pub name_fr: &'static str,
    pub aiming: Aiming,
    pub uses_fuse: bool,
    pub shots: u8,
    pub default_ammo: i8,
    pub radius: i32,
    pub damage: i32,
    pub knockback: Fx,
    pub wind: bool,
}

const fn spec(
    name_fr: &'static str,
    aiming: Aiming,
    uses_fuse: bool,
    shots: u8,
    default_ammo: i8,
    (radius, damage, knockback): (i32, i32, Fx),
    wind: bool,
) -> WeaponSpec {
    WeaponSpec {
        name_fr,
        aiming,
        uses_fuse,
        shots,
        default_ammo,
        radius,
        damage,
        knockback,
        wind,
    }
}

static SPECS: [WeaponSpec; WeaponKind::COUNT] = [
    spec(
        "Roquette",
        Aiming::AngleAndPower,
        false,
        1,
        -1,
        (10, 45, Fx::from_ratio(5, 2)),
        true,
    ),
    spec(
        "Grenade",
        Aiming::AngleAndPower,
        true,
        1,
        -1,
        (9, 40, Fx::from_ratio(11, 5)),
        false,
    ),
    spec(
        "Fusil",
        Aiming::Angle,
        false,
        2,
        -1,
        (2, 20, Fx::ONE),
        false,
    ),
    spec(
        "Dynamite",
        Aiming::None,
        false,
        1,
        1,
        (18, 70, Fx::from_ratio(7, 2)),
        false,
    ),
    spec(
        "Perceuse",
        Aiming::None,
        false,
        1,
        -1,
        (4, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Frappe aérienne",
        Aiming::Target,
        false,
        1,
        1,
        (8, 30, Fx::from_ratio(3, 2)),
        true,
    ),
    spec(
        "Bombe de sable",
        Aiming::AngleAndPower,
        false,
        1,
        2,
        (12, 0, Fx::ZERO),
        true,
    ),
    spec(
        "Bombe d'eau",
        Aiming::AngleAndPower,
        false,
        1,
        2,
        (12, 0, Fx::ZERO),
        true,
    ),
    spec(
        "Cocktail de lave",
        Aiming::AngleAndPower,
        false,
        1,
        1,
        (7, 0, Fx::ZERO),
        true,
    ),
    spec(
        "Fiole d'acide",
        Aiming::AngleAndPower,
        false,
        1,
        1,
        (8, 0, Fx::ZERO),
        true,
    ),
    spec(
        "Téléporteur",
        Aiming::Target,
        false,
        1,
        1,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Mine",
        Aiming::None,
        false,
        1,
        2,
        (10, 40, Fx::from_int(2)),
        false,
    ),
    spec(
        "Mur de roche",
        Aiming::Angle,
        false,
        1,
        2,
        (20, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Coup de poing",
        Aiming::None,
        false,
        1,
        -1,
        (0, 30, Fx::from_int(3)),
        false,
    ),
    spec(
        "Grappin",
        Aiming::Angle,
        false,
        1,
        2,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Pilule temporelle",
        Aiming::None,
        false,
        1,
        1,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Bombe atomique",
        Aiming::Target,
        false,
        1,
        1,
        (48, 150, Fx::from_int(5)),
        false,
    ),
    spec(
        "Rayon X",
        Aiming::Angle,
        false,
        1,
        2,
        (0, 35, Fx::ZERO),
        false,
    ),
    spec(
        "Clone zombie",
        Aiming::Power,
        false,
        1,
        1,
        (12, 50, Fx::from_ratio(5, 2)),
        false,
    ),
    spec(
        "Grenade à fragmentation",
        Aiming::AngleAndPower,
        true,
        1,
        2,
        (6, 30, Fx::from_ratio(3, 2)),
        false,
    ),
    spec(
        "Bulle de protection",
        Aiming::None,
        false,
        1,
        1,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Batte",
        Aiming::Angle,
        false,
        1,
        2,
        (0, 20, Fx::from_int(7)),
        false,
    ),
    spec(
        "Mitraillette",
        Aiming::Angle,
        false,
        40,
        3,
        (1, 2, Fx::from_ratio(1, 4)),
        false,
    ),
    spec(
        "Poutre",
        Aiming::Target,
        false,
        1,
        2,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Grenade bénie",
        Aiming::AngleAndPower,
        true,
        1,
        1,
        (26, 90, Fx::from_int(4)),
        false,
    ),
    spec(
        "Banane explosive",
        Aiming::AngleAndPower,
        true,
        1,
        1,
        (9, 45, Fx::from_ratio(5, 2)),
        false,
    ),
    spec(
        "Frappe au napalm",
        Aiming::Target,
        false,
        1,
        1,
        (6, 10, Fx::HALF),
        true,
    ),
    spec(
        "Mouton explosif",
        Aiming::None,
        false,
        1,
        1,
        (14, 60, Fx::from_int(3)),
        false,
    ),
    spec(
        "Missile guidé",
        Aiming::TargetAndPower,
        false,
        1,
        1,
        (10, 45, Fx::from_ratio(5, 2)),
        false,
    ),
    spec(
        "Lance-grenades",
        Aiming::AngleAndPower,
        false,
        1,
        2,
        (5, 14, Fx::ONE),
        true,
    ),
    spec(
        "Tourelle",
        Aiming::Target,
        false,
        1,
        1,
        (0, 2, Fx::ZERO),
        false,
    ),
    spec(
        "Escalier",
        Aiming::Target,
        false,
        1,
        2,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec("Fort", Aiming::None, false, 1, 1, (0, 0, Fx::ZERO), false),
    spec(
        "Missile de défense",
        Aiming::Target,
        false,
        1,
        1,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Tesla",
        Aiming::Target,
        false,
        1,
        1,
        (0, 0, Fx::ZERO),
        false,
    ),
    spec(
        "Soufflerie",
        Aiming::Target,
        false,
        1,
        1,
        (0, 0, Fx::ZERO),
        false,
    ),
];

impl WeaponKind {
    pub const COUNT: usize = 36;
    pub const ALL: [WeaponKind; 36] = [
        WeaponKind::Rocket,
        WeaponKind::Grenade,
        WeaponKind::Rifle,
        WeaponKind::Dynamite,
        WeaponKind::Drill,
        WeaponKind::Airstrike,
        WeaponKind::SandBomb,
        WeaponKind::WaterBomb,
        WeaponKind::LavaCocktail,
        WeaponKind::AcidFlask,
        WeaponKind::Teleporter,
        WeaponKind::Mine,
        WeaponKind::RockWall,
        WeaponKind::Fist,
        WeaponKind::Grapple,
        WeaponKind::TimePill,
        WeaponKind::AtomicBomb,
        WeaponKind::XRay,
        WeaponKind::Clone,
        WeaponKind::FragGrenade,
        WeaponKind::Bubble,
        WeaponKind::Bat,
        WeaponKind::MachineGun,
        WeaponKind::Girder,
        WeaponKind::BlessedGrenade,
        WeaponKind::Banana,
        WeaponKind::Napalm,
        WeaponKind::Sheep,
        WeaponKind::HomingMissile,
        WeaponKind::GrenadeLauncher,
        WeaponKind::Turret,
        WeaponKind::Stairs,
        WeaponKind::Fort,
        WeaponKind::Interceptor,
        WeaponKind::Tesla,
        WeaponKind::Fan,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<WeaponKind> {
        WeaponKind::ALL.get(index).copied()
    }

    pub fn category(self) -> WeaponCategory {
        match self {
            WeaponKind::Rocket
            | WeaponKind::Rifle
            | WeaponKind::MachineGun
            | WeaponKind::HomingMissile
            | WeaponKind::GrenadeLauncher
            | WeaponKind::XRay => WeaponCategory::Shots,
            WeaponKind::Grenade
            | WeaponKind::FragGrenade
            | WeaponKind::Dynamite
            | WeaponKind::Mine
            | WeaponKind::BlessedGrenade
            | WeaponKind::Banana => WeaponCategory::Explosives,
            WeaponKind::SandBomb
            | WeaponKind::WaterBomb
            | WeaponKind::LavaCocktail
            | WeaponKind::AcidFlask
            | WeaponKind::RockWall
            | WeaponKind::Girder => WeaponCategory::Materials,
            WeaponKind::Airstrike
            | WeaponKind::Napalm
            | WeaponKind::AtomicBomb
            | WeaponKind::Sheep
            | WeaponKind::Clone
            | WeaponKind::Bubble => WeaponCategory::Support,
            WeaponKind::Fist
            | WeaponKind::Bat
            | WeaponKind::Drill
            | WeaponKind::Grapple
            | WeaponKind::Teleporter
            | WeaponKind::TimePill => WeaponCategory::Tools,
            WeaponKind::Turret
            | WeaponKind::Stairs
            | WeaponKind::Fort
            | WeaponKind::Interceptor
            | WeaponKind::Tesla
            | WeaponKind::Fan => WeaponCategory::Buildings,
        }
    }

    pub fn spec(self) -> &'static WeaponSpec {
        &SPECS[self.index()]
    }

    pub fn behavior(self) -> Behavior {
        match self {
            WeaponKind::Rocket => Behavior::Explosive,
            WeaponKind::Grenade => Behavior::Bouncing,
            WeaponKind::Rifle => Behavior::Hitscan,
            WeaponKind::Dynamite => Behavior::Placed,
            WeaponKind::Drill => Behavior::Drill,
            WeaponKind::Airstrike => Behavior::Airstrike,
            WeaponKind::SandBomb => Behavior::Payload(Material::Sand),
            WeaponKind::WaterBomb => Behavior::Payload(Material::Water),
            WeaponKind::LavaCocktail => Behavior::Payload(Material::Lava),
            WeaponKind::AcidFlask => Behavior::Payload(Material::Acid),
            WeaponKind::Teleporter => Behavior::Teleport,
            WeaponKind::Mine => Behavior::Mine,
            WeaponKind::RockWall => Behavior::Wall,
            WeaponKind::Fist => Behavior::Melee,
            WeaponKind::Grapple => Behavior::Grapple,
            WeaponKind::TimePill => Behavior::TimePill,
            WeaponKind::AtomicBomb => Behavior::Atomic,
            WeaponKind::XRay => Behavior::Beam,
            WeaponKind::Clone => Behavior::Clone,
            WeaponKind::FragGrenade => Behavior::Bouncing,
            WeaponKind::Bubble => Behavior::Shield,
            WeaponKind::Bat => Behavior::Bat,
            WeaponKind::MachineGun => Behavior::Burst,
            WeaponKind::Girder => Behavior::Girder,
            WeaponKind::BlessedGrenade | WeaponKind::Banana => Behavior::Bouncing,
            WeaponKind::Napalm => Behavior::Napalm,
            WeaponKind::Sheep => Behavior::Sheep,
            WeaponKind::HomingMissile => Behavior::Homing,
            WeaponKind::GrenadeLauncher => Behavior::Launcher,
            WeaponKind::Turret => Behavior::Build(BuildingKind::Turret),
            WeaponKind::Stairs => Behavior::Stairs,
            WeaponKind::Fort => Behavior::Fort,
            WeaponKind::Interceptor => Behavior::Build(BuildingKind::Interceptor),
            WeaponKind::Tesla => Behavior::Build(BuildingKind::Tesla),
            WeaponKind::Fan => Behavior::Build(BuildingKind::Fan),
        }
    }
}
