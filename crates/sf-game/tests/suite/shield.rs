use crate::support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_game::{
    Bot, BotLevel, Buttons, Command, CrateRate, Game, GameEvent, GameSettings, Motion, Phase,
    TickInput, TimeStage, Unit, UnitControl, WeaponCategory, WeaponKind, damage_units, step_unit,
};
use sf_sim::{Material, World};

const GROUND_TOP: i32 = 200;

fn settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        ..calm_settings()
    }
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn started(settings: GameSettings, xs: &[i32]) -> Game {
    let spawns: Vec<IVec2> = xs.iter().map(|&x| IVec2 { x, y: 0 }).collect();
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

fn skip_to_unit(game: &mut Game, unit: u8) {
    for _ in 0..game.units().len() {
        if game.active_unit() == Some(unit) && game.phase() == Phase::Action {
            return;
        }
        let current = game.active_unit();
        game.step(&command(Command::SkipTurn));
        assert!(step_until(game, 5000, |game| {
            game.phase() == Phase::Action && game.active_unit() != current
        }));
    }
    assert_eq!(game.active_unit(), Some(unit));
}

fn select(game: &mut Game, weapon: WeaponKind) {
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
}

fn raise_bubble(game: &mut Game, unit: u8) {
    skip_to_unit(game, unit);
    select(game, WeaponKind::Bubble);
    game.step(&held(Buttons::FIRE));
    assert!(unit_of(game, unit).shielded);
    let current = game.active_unit();
    assert!(step_until(game, 5000, |game| {
        game.phase() == Phase::Action && game.active_unit() != current
    }));
    game.drain_events();
}

fn unit_of(game: &Game, id: u8) -> &Unit {
    &game.units()[usize::from(id)]
}

fn advance(game: &mut Game, ticks: u32) -> Vec<GameEvent> {
    let mut events = game.drain_events();
    for _ in 0..ticks {
        game.step(&idle());
        events.extend(game.drain_events());
    }
    events
}

fn until_next_turn(game: &mut Game) -> Vec<GameEvent> {
    let turn = game.turns_played();
    let mut events = game.drain_events();
    for _ in 0..5000 {
        if game.turns_played() > turn || game.phase() == Phase::RoundOver {
            return events;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    panic!("the turn never ended");
}

struct Attack {
    weapon: WeaponKind,
    attacker: i32,
    victim: i32,
    blows: usize,
    strike: fn(&mut Game),
}

fn press_fire(game: &mut Game) {
    game.step(&held(Buttons::FIRE));
}

fn lob_flat(game: &mut Game) {
    for _ in 0..10 {
        game.step(&held(Buttons::FIRE));
    }
    game.step(&idle());
}

fn shoot_twice(game: &mut Game) {
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
    game.step(&held(Buttons::FIRE));
}

fn drop_on_victim(game: &mut Game) {
    let target = unit_of(game, 1).center();
    game.step(&command(Command::SetTarget(target)));
    game.step(&held(Buttons::FIRE));
}

fn send_clone(game: &mut Game) {
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
}

fn lay_mine_under_victim(game: &mut Game) {
    let victim = unit_of(game, 1);
    let at = IVec2 {
        x: victim.center().x,
        y: victim.rect().max_y,
    };
    game.place_mine(at, 0);
}

fn attacks() -> [Attack; 8] {
    let attack = |weapon, attacker, victim, blows, strike| Attack {
        weapon,
        attacker,
        victim,
        blows,
        strike,
    };
    [
        attack(WeaponKind::Rocket, 200, 214, 1, lob_flat as fn(&mut Game)),
        attack(WeaponKind::Dynamite, 200, 210, 1, press_fire),
        attack(WeaponKind::Fist, 200, 208, 1, press_fire),
        attack(WeaponKind::Rifle, 200, 260, 2, shoot_twice),
        attack(WeaponKind::XRay, 200, 260, 1, press_fire),
        attack(WeaponKind::AtomicBomb, 100, 319, 1, drop_on_victim),
        attack(WeaponKind::Clone, 200, 214, 1, send_clone),
        attack(WeaponKind::Mine, 100, 320, 1, lay_mine_under_victim),
    ]
}

fn attacked(attack: &Attack, shielded: bool) -> (Game, Vec<GameEvent>, FxVec2) {
    let mut game = started(settings(), &[attack.attacker, attack.victim]);
    if shielded {
        raise_bubble(&mut game, 1);
    }
    skip_to_unit(&mut game, 0);
    game.drain_events();
    if attack.weapon != WeaponKind::Mine {
        select(&mut game, attack.weapon);
    }
    let stood = unit_of(&game, 1).pos;
    (attack.strike)(&mut game);
    let events = until_next_turn(&mut game);
    (game, events, stood)
}

fn blows_stopped(events: &[GameEvent], victim: u8) -> usize {
    events
        .iter()
        .filter(|event| **event == GameEvent::ShieldHit { unit: victim })
        .count()
}

fn harmed(events: &[GameEvent], victim: u8) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            GameEvent::UnitDamaged { unit, .. } | GameEvent::UnitDied { unit, .. }
                if *unit == victim
        )
    })
}

#[test]
fn the_bubble_stops_every_attack() {
    for attack in attacks() {
        let weapon = attack.weapon;
        let (_, bare, _) = attacked(&attack, false);
        assert!(harmed(&bare, 1), "{weapon:?} misses a bare unit");
        let (game, events, stood) = attacked(&attack, true);
        assert!(!harmed(&events, 1), "{weapon:?}");
        assert_eq!(blows_stopped(&events, 1), attack.blows, "{weapon:?}");
        let victim = unit_of(&game, 1);
        assert_eq!(victim.hp, game.settings().unit_hp, "{weapon:?}");
        assert!(victim.alive, "{weapon:?}");
        assert_eq!(victim.pos.x, stood.x, "{weapon:?} pushed the unit");
    }
}

#[test]
fn a_shielded_unit_is_not_knocked_back() {
    let mut units = [Unit::new(0, 0, IVec2 { x: 100, y: 100 }, 100)];
    units[0].shielded = true;
    units[0].motion = Motion::Grounded;
    let at = IVec2 { x: 96, y: 105 };
    let outcome = damage_units(&mut units, at, 10, 45, Fx::from_int(3), Some(1));
    assert_eq!(units[0].vel, FxVec2::ZERO);
    assert_eq!(units[0].motion, Motion::Grounded);
    assert_eq!(units[0].hp, 100);
    assert!(outcome.hits.is_empty() && outcome.kills.is_empty());
    assert_eq!(outcome.blocked, [0]);
    assert!(!units[0].apply_damage(500));
    assert_eq!(units[0].hp, 100);
}

fn hazard_world(prepare: impl Fn(&mut World)) -> World {
    let mut world = flat_map();
    prepare(&mut world);
    world
}

fn hurt_by(world: &World, top_left: IVec2, shielded: bool) -> (Unit, i32) {
    let mut unit = Unit::new(0, 0, top_left, 100);
    unit.motion = Motion::Airborne;
    unit.shielded = shielded;
    let mut damage = 0;
    for _ in 0..600 {
        let step = step_unit(&mut unit, world, UnitControl::default(), 0, true);
        damage += step.damage;
        assert!(!(shielded && step.died));
    }
    (unit, damage)
}

#[test]
fn the_bubble_stops_the_hazards() {
    let pool = |material| {
        hazard_world(move |world| {
            fill(
                world,
                IRect::new(190, GROUND_TOP - 4, 230, GROUND_TOP - 1),
                material,
            );
            fill(
                world,
                IRect::new(189, GROUND_TOP - 4, 189, GROUND_TOP - 1),
                Material::Rock,
            );
            fill(
                world,
                IRect::new(231, GROUND_TOP - 4, 231, GROUND_TOP - 1),
                Material::Rock,
            );
        })
    };
    let deep = hazard_world(|world| {
        fill(
            world,
            IRect::new(190, GROUND_TOP - 40, 230, GROUND_TOP - 1),
            Material::Water,
        );
        fill(
            world,
            IRect::new(189, GROUND_TOP - 40, 189, GROUND_TOP - 1),
            Material::Rock,
        );
        fill(
            world,
            IRect::new(231, GROUND_TOP - 40, 231, GROUND_TOP - 1),
            Material::Rock,
        );
        fill(
            world,
            IRect::new(189, GROUND_TOP - 41, 231, GROUND_TOP - 41),
            Material::Rock,
        );
    });
    let standing = IVec2 {
        x: 205,
        y: GROUND_TOP - 14,
    };
    let cases = [
        ("lave", pool(Material::Lava), standing),
        ("acide", pool(Material::Acid), standing),
        ("feu", pool(Material::Fire), standing),
        ("chute", flat_map(), IVec2 { x: 205, y: 20 }),
        (
            "noyade",
            deep,
            IVec2 {
                x: 205,
                y: GROUND_TOP - 12,
            },
        ),
    ];
    for (name, world, at) in cases {
        let (_, bare) = hurt_by(&world, at, false);
        assert!(bare > 0, "{name} harms nobody");
        let (unit, damage) = hurt_by(&world, at, true);
        assert_eq!(damage, 0, "{name}");
        assert_eq!(unit.hp, 100, "{name}");
        assert!(unit.alive && !unit.burning(), "{name}");
    }
}

#[test]
fn the_bubble_fades_when_its_owner_plays_again() {
    let mut game = started(settings(), &[100, 320]);
    raise_bubble(&mut game, 1);
    assert_eq!(game.active_unit(), Some(0));
    assert!(unit_of(&game, 1).shielded);
    game.step(&command(Command::SkipTurn));
    let events = until_next_turn(&mut game);
    assert_eq!(game.active_unit(), Some(1));
    assert!(!unit_of(&game, 1).shielded);
    assert!(events.contains(&GameEvent::ShieldFaded { unit: 1 }));
}

#[test]
fn the_bubble_covers_one_unit_only() {
    let squads = GameSettings {
        units_per_player: 2,
        ..settings()
    };
    let mut game = started(squads, &[100, 130, 320, 332]);
    raise_bubble(&mut game, 2);
    assert!(!unit_of(&game, 3).shielded);
    skip_to_unit(&mut game, 0);
    select(&mut game, WeaponKind::AtomicBomb);
    let target = unit_of(&game, 2).center();
    game.step(&command(Command::SetTarget(target)));
    game.step(&held(Buttons::FIRE));
    let events = until_next_turn(&mut game);
    assert!(!harmed(&events, 2));
    assert!(harmed(&events, 3));
}

#[test]
fn raising_the_bubble_uses_the_shot() {
    let mut game = started(settings(), &[100, 320]);
    let unit = game.active_unit().expect("active unit");
    assert_eq!(game.ammo(unit, WeaponKind::Bubble), 1);
    select(&mut game, WeaponKind::Bubble);
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    let events = game.drain_events();
    assert!(events.contains(&GameEvent::ShieldRaised { unit }));
    assert!(events.contains(&GameEvent::WeaponFired {
        unit,
        weapon: WeaponKind::Bubble
    }));
    assert_eq!(game.phase(), Phase::Retreat);
    assert_eq!(game.ammo(unit, WeaponKind::Bubble), 0);
    let stood = unit_of(&game, unit).rect().min_x;
    for _ in 0..60 {
        game.step(&held(Buttons::RIGHT));
    }
    assert!(unit_of(&game, unit).rect().min_x > stood);
}

#[test]
fn the_bubble_is_the_last_tool() {
    assert_eq!(WeaponKind::ALL.last(), Some(&WeaponKind::Bubble));
    assert_eq!(WeaponKind::Bubble.spec().name_fr, "Bulle de protection");
    assert_eq!(WeaponCategory::Tools.weapons().len(), 6);
    assert_eq!(
        WeaponCategory::Tools.weapons().last(),
        Some(&WeaponKind::Bubble)
    );
}

#[test]
fn a_departed_player_loses_his_bubble_and_his_units() {
    let spawns: Vec<IVec2> = [60, 200, 340].map(|x| IVec2 { x, y: 0 }).to_vec();
    let mut game = Game::with_spawns(settings(), 3, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    raise_bubble(&mut game, 1);
    game.forfeit(1);
    let events = game.drain_events();
    assert!(!unit_of(&game, 1).alive);
    assert!(!unit_of(&game, 1).shielded);
    assert!(events.contains(&GameEvent::ShieldFaded { unit: 1 }));
    assert!(events.contains(&GameEvent::UnitDied { unit: 1, by: None }));
    assert!(Game::load(&game.save()).is_ok());
}

#[test]
fn a_bubble_survives_a_save() {
    let mut game = started(settings(), &[100, 320]);
    raise_bubble(&mut game, 1);
    let mut loaded = Game::load(&game.save()).expect("load");
    assert!(unit_of(&loaded, 1).shielded);
    assert_eq!(loaded.checksum(), game.checksum());
    let events = advance(&mut game, 200);
    assert_eq!(advance(&mut loaded, 200), events);
    assert_eq!(loaded.checksum(), game.checksum());
}

#[test]
fn the_time_pill_gives_the_bubble_back_as_it_was() {
    let mut game = started(settings(), &[100, 320]);
    raise_bubble(&mut game, 1);
    let taker = game.active_unit().expect("active unit");
    assert_eq!(taker, 0);
    select(&mut game, WeaponKind::TimePill);
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
    select(&mut game, WeaponKind::Bubble);
    game.step(&held(Buttons::FIRE));
    assert!(unit_of(&game, 0).shielded);
    assert!(step_until(&mut game, 5000, |game| {
        game.phase() == Phase::Action
            && game
                .time_split()
                .is_some_and(|split| split.stage == TimeStage::Second)
    }));
    assert!(!unit_of(&game, 0).shielded);
    assert!(unit_of(&game, 1).shielded);
    assert_eq!(game.ammo(0, WeaponKind::Bubble), 1);
    assert!(Game::load(&game.save()).is_ok());
}

fn planned_against(shielded: bool) -> Option<(WeaponKind, i32)> {
    let mut ammo = [0; WeaponKind::COUNT];
    ammo[WeaponKind::Rifle.index()] = -1;
    ammo[WeaponKind::XRay.index()] = 2;
    ammo[WeaponKind::Bubble.index()] = 1;
    let armed = GameSettings { ammo, ..settings() };
    let mut game = started(armed, &[100, 320]);
    if shielded {
        raise_bubble(&mut game, 1);
    }
    skip_to_unit(&mut game, 0);
    let mut bot = Bot::new(0, BotLevel::Fort, 3);
    let plan = bot.plan_turn(&game).expect("a plan");
    plan.shot.map(|shot| (shot.weapon, shot.score))
}

#[test]
fn bots_do_not_waste_shots_on_a_bubble() {
    let (_, bare) = planned_against(false).expect("a shot at a bare unit");
    assert!(bare > 0);
    let covered = planned_against(true);
    assert!(
        covered.is_none_or(|(weapon, score)| weapon != WeaponKind::XRay && score <= 0),
        "{covered:?}"
    );
}
