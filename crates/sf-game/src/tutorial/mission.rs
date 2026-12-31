use super::level::{Level, Subject};
use super::stars::Par;
use crate::building::BuildingKind;
use crate::mapgen::arena::{self, Block};
use crate::settings::{AimGuide, CrateRate, GameSettings, MapSize, TerrainMode};
use crate::vehicle::VehicleKind;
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
    Board,
    Drive,
    Fly,
    Leave,
    Switch,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    MinePlaced,
    PillTaken,
    FirstFutureSeen,
    SecondFutureSeen,
    ShieldHeld,
    BuildingWrecked,
    Boarded,
    Landed,
    Scuttled,
    BuildingRaised,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Destroy,
    Reach(IRect),
    AtLeast(IRect, Material, u32),
    See(Signal, Option<IRect>),
    Outlast,
}

impl Goal {
    pub(crate) fn area(self) -> Option<IRect> {
        match self {
            Goal::Destroy | Goal::Outlast => None,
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
    Gunner(Salvo),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Salvo {
    Rocket { degrees: i32, charge: u32 },
    Strike,
}

impl Salvo {
    pub(crate) fn weapon(self) -> WeaponKind {
        match self {
            Salvo::Rocket { .. } => WeaponKind::Rocket,
            Salvo::Strike => WeaponKind::Airstrike,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    pub spot: Spot,
    pub hp: i32,
    pub role: Role,
}

#[derive(Copy, Clone)]
pub struct Mission {
    pub subject: Subject,
    pub title: &'static str,
    pub hint: &'static str,
    pub steps: &'static [Step],
    pub unhurt: bool,
    pub landmark: IRect,
    pub ammo: i8,
    pub turns: Option<u8>,
    pub wind: i32,
    pub seconds: u32,
    pub par: Par,
    pub(crate) vehicle: Option<(VehicleKind, Spot)>,
    pub(crate) also: Option<WeaponKind>,
    pub(crate) health: Option<i32>,
    pub(crate) start: Spot,
    pub(crate) others: &'static [Actor],
    pub(crate) relief: &'static [(i32, i32)],
    pub(crate) blocks: &'static [Block],
    pub(crate) mines: &'static [Spot],
    pub(crate) buildings: &'static [(BuildingKind, Spot)],
}

impl Mission {
    pub fn of(subject: Subject, level: Level) -> &'static Mission {
        super::missions::find(subject, level)
    }

    pub fn swaps_weapons(&self) -> bool {
        self.steps
            .iter()
            .any(|step| step.tips.contains(&Tip::Switch))
    }

    pub fn weapon(&self) -> WeaponKind {
        match self.subject {
            Subject::Weapon(weapon) => weapon,
            Subject::Vehicle(_) => WeaponKind::Rocket,
        }
    }

    pub(crate) fn settings(&self) -> GameSettings {
        let mut ammo = [0; WeaponKind::COUNT];
        ammo[self.weapon().index()] = self.ammo;
        if let Some(weapon) = self.also {
            ammo[weapon.index()] = self.ammo;
        }
        GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            max_players: u8::try_from(self.others.len() + 1).map_or(4, |players| players.max(4)),
            units_per_player: 1,
            turn_seconds: self.seconds,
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
