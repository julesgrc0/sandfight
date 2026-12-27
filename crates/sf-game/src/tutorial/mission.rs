use crate::mapgen::arena::{self, Block};
use crate::settings::{AimGuide, CrateRate, GameSettings, MapSize, TerrainMode};
use crate::weapon::WeaponKind;
use sf_core::IRect;
use sf_sim::{Material, World};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tip {
    Move,
    Jump,
    Aim,
    Fire,
    Fuse,
    Point,
    Dig,
    Swing,
    Reel,
    Release,
    Compare,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    MinePlaced,
    PillTaken,
    FirstFutureSeen,
    SecondFutureSeen,
    ShieldHeld,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Destroy,
    Reach(IRect),
    AtLeast(IRect, Material, u32),
    See(Signal, Option<IRect>),
}

impl Goal {
    pub(crate) fn area(self) -> Option<IRect> {
        match self {
            Goal::Destroy => None,
            Goal::Reach(area) | Goal::AtLeast(area, ..) => Some(area),
            Goal::See(_, area) => area,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub text: &'static str,
    pub goal: Goal,
    pub tips: &'static [Tip],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Target,
    Walker { ticks: u32 },
    Guide,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    pub spot: Spot,
    pub hp: i32,
    pub role: Role,
}

pub struct Mission {
    pub weapon: WeaponKind,
    pub title: &'static str,
    pub steps: &'static [Step],
    pub unhurt: bool,
    pub landmark: IRect,
    pub(crate) also: Option<WeaponKind>,
    pub(crate) start: Spot,
    pub(crate) others: &'static [Actor],
    pub(crate) relief: &'static [(i32, i32)],
    pub(crate) blocks: &'static [Block],
    pub(crate) mines: &'static [Spot],
}

impl Mission {
    pub fn of(weapon: WeaponKind) -> &'static Mission {
        &super::weapons::MISSIONS[weapon.index()]
    }

    pub(crate) fn settings(&self) -> GameSettings {
        let mut ammo = [0; WeaponKind::COUNT];
        ammo[self.weapon.index()] = -1;
        if let Some(weapon) = self.also {
            ammo[weapon.index()] = -1;
        }
        GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            max_players: 4,
            units_per_player: 1,
            turn_seconds: 180,
            wind: false,
            rounds_to_win: 1,
            crates: CrateRate::Off,
            sudden_death_turn: None,
            aim_guide: AimGuide::Full,
            ammo,
            ..GameSettings::default()
        }
    }

    pub(crate) fn world(&self) -> World {
        arena::build(&self.settings(), self.relief, self.blocks)
    }
}
