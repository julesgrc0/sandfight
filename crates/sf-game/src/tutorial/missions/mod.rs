mod buildings;
mod explosives;
mod materials;
mod shots;
mod support;
mod tools;
mod vehicles;

use super::level::{Level, Subject};
use super::mission::{Actor, Goal, Mission, Role, Spot, Step, Tip};
use super::stars::Par;
use crate::mapgen::arena::Block;
use crate::weapon::WeaponKind;
use sf_core::IRect;
use sf_sim::Material;

const FLAT: &[(i32, i32)] = &[(0, 130)];

const fn spot(x: i32, y: i32) -> Spot {
    Spot { x, y }
}

const fn target(x: i32, y: i32, hp: i32) -> Actor {
    Actor {
        spot: spot(x, y),
        hp,
        role: Role::Target,
    }
}

const fn guide(x: i32, y: i32) -> Actor {
    Actor {
        spot: spot(x, y),
        hp: 100,
        role: Role::Guide,
    }
}

const AIM_AND_FIRE: &[Tip] = &[Tip::Aim, Tip::Fire];
const THROW: &[Tip] = &[Tip::Aim, Tip::Fire, Tip::Fuse];
const POINT: &[Tip] = &[Tip::Point, Tip::Fire];
const APPROACH: &[Tip] = &[Tip::Move, Tip::Fire];
const TRAVEL: &[Tip] = &[Tip::Move, Tip::Jump];

const fn step(text: &'static str, goal: Goal, tips: &'static [Tip]) -> Step {
    Step { text, goal, tips }
}

const fn area(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> IRect {
    IRect::new(min_x, min_y, max_x, max_y)
}

const fn hole(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Empty)
}

const fn rock(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Rock)
}

const fn wood(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Wood)
}

const fn bedrock(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Bedrock)
}

const fn lava(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Lava)
}

const fn water(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Block {
    Block::new(area(min_x, min_y, max_x, max_y), Material::Water)
}

const fn shots(three: u8) -> Par {
    Par::Shots {
        three,
        two: three + 1,
    }
}

const fn seconds(three: u16) -> Par {
    Par::Seconds {
        three,
        two: 2 * three,
    }
}

const PLAIN: Mission = Mission {
    subject: Subject::Weapon(WeaponKind::Rocket),
    title: "",
    hint: "",
    steps: &[],
    unhurt: false,
    landmark: IRect::EMPTY,
    ammo: -1,
    turns: None,
    wind: 0,
    seconds: 180,
    par: seconds(15),
    vehicle: None,
    also: None,
    health: None,
    start: spot(280, 0),
    others: &[],
    relief: FLAT,
    blocks: &[],
    mines: &[],
    buildings: &[],
};

const fn levels(easy: Mission, medium: Mission, hard: Mission) -> (Subject, [Mission; 3]) {
    (easy.subject, [easy, medium, hard])
}

pub(super) fn find(subject: Subject, level: Level) -> &'static Mission {
    let tables: [&'static [(Subject, [Mission; 3])]; 7] = [
        &shots::SHOTS,
        &explosives::EXPLOSIVES,
        &materials::MATERIALS,
        &support::SUPPORT,
        &tools::TOOLS,
        &vehicles::VEHICLES,
        &buildings::BUILDINGS,
    ];
    let levels = tables
        .into_iter()
        .flatten()
        .find(|(known, _)| *known == subject)
        .map_or(&shots::SHOTS[0].1, |(_, levels)| levels);
    &levels[level as usize]
}
