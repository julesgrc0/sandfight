use sf_core::{IRect, IVec2};
use sf_game::{
    Bot, BotLevel, Buttons, Command, Game, GameEvent, GameSettings, Memory, Personality, Phase,
    Posture, Rival, TickInput, TimeStage, TurnPlan, WeaponKind,
};
use sf_sim::{Material, World};

const SEED: u64 = 7;
const PHASE_LIMIT: u32 = 20_000;

fn fill(world: &mut World, rect: IRect) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, Material::Rock);
        }
    }
}

fn flat_map() -> World {
    let mut world = World::new(480, 270, 11);
    fill(&mut world, IRect::new(0, 200, 479, 269));
    world
}

fn step_until(game: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..PHASE_LIMIT {
        if done(game) {
            return;
        }
        game.step(&TickInput::default());
    }
    panic!("never reached: {:?}", game.phase());
}

fn settings_with(weapons: &[(WeaponKind, i8)]) -> GameSettings {
    let mut ammo = [0; WeaponKind::COUNT];
    for &(weapon, count) in weapons {
        ammo[weapon.index()] = count;
    }
    GameSettings {
        units_per_player: 1,
        rounds_to_win: 2,
        wind: false,
        ammo,
        ..GameSettings::default()
    }
}

fn active_player(game: &Game) -> u8 {
    game.active_player().expect("active player")
}

fn at(x: i32) -> IVec2 {
    IVec2 { x, y: 0 }
}

fn armed_arena(map: &World, spots: &[i32], weapons: &[(WeaponKind, i8)]) -> Game {
    let spawns: Vec<IVec2> = spots.iter().map(|&x| at(x)).collect();
    let mut game = Game::with_spawns(settings_with(weapons), spots.len(), map, 1, &spawns);
    step_until(&mut game, |game| game.phase() == Phase::Action);
    game
}

fn arena(map: &World, spots: &[i32]) -> Game {
    armed_arena(
        map,
        spots,
        &[(WeaponKind::Rocket, -1), (WeaponKind::Fist, -1)],
    )
}

fn duel_game() -> Game {
    arena(&flat_map(), &[100, 250, 400])
}

fn unit_of(game: &Game, player: u8) -> u8 {
    game.units()
        .iter()
        .find(|unit| unit.player == player)
        .expect("a unit")
        .id
}

fn hit(game: &Game, victim: u8, author: u8, amount: i32) -> GameEvent {
    GameEvent::UnitDamaged {
        unit: unit_of(game, victim),
        amount,
        by: Some(unit_of(game, author)),
    }
}

fn shot(game: &Game, player: u8, weapon: WeaponKind) -> GameEvent {
    GameEvent::WeaponFired {
        unit: unit_of(game, player),
        weapon,
    }
}

fn turn_of(player: u8) -> GameEvent {
    GameEvent::TurnStarted {
        player,
        unit: 0,
        wind: 0,
    }
}

fn memory_of(game: &Game, events: &[GameEvent]) -> Memory {
    let mut memory = Memory::default();
    memory.observe(0, events, game);
    memory
}

#[test]
fn a_bot_remembers_who_hurt_it() {
    let game = duel_game();
    let memory = memory_of(&game, &[hit(&game, 0, 1, 30)]);
    assert_eq!(memory.rival(1).hurt_me, 30);
    assert_eq!(memory.rival(1).dealt, 30);
    assert_eq!(memory.rival(2).hurt_me, 0);
    let ignored = memory_of(
        &game,
        &[
            GameEvent::UnitDamaged {
                unit: unit_of(&game, 0),
                amount: 30,
                by: None,
            },
            hit(&game, 0, 0, 30),
            hit(&game, 1, 1, 30),
        ],
    );
    for player in 0..3 {
        assert_eq!(ignored.rival(player), Rival::default());
    }
}

#[test]
fn a_grudge_raises_the_priority() {
    let game = duel_game();
    let mut memory = Memory::default();
    assert_eq!(memory.priority(1, 60), 100);
    memory.observe(0, &[hit(&game, 0, 1, 30), hit(&game, 0, 2, 10)], &game);
    assert_eq!(memory.priority(1, 60), 145 + 20);
    assert_eq!(memory.priority(2, 60), 115);
    memory.observe(0, &[hit(&game, 1, 2, 20)], &game);
    assert_eq!(memory.priority(1, 60), 145);
    assert_eq!(memory.priority(2, 60), 115);
    assert_eq!(memory.priority(1, 1000), 200);
    assert_eq!(memory.priority(1, -1000), 60);
}

fn rancunier_shot(game: &Game, culprit: u8) -> IVec2 {
    let me = active_player(game);
    let mut bot = Bot::new(me, BotLevel::Fort, SEED).with_personality(Personality::Rancunier);
    bot.observe(&[hit(game, me, culprit, 60)], game);
    let plan = bot.plan_turn(game).expect("a plan");
    let shot = plan.shot.expect("a shot");
    IVec2 {
        x: shot.facing.sign(),
        y: 0,
    }
}

#[test]
fn a_grudge_changes_the_target() {
    let map = flat_map();
    let probe = arena(&map, &[60, 240, 420]);
    let me = usize::from(active_player(&probe));
    let others: Vec<usize> = (0..3).filter(|&player| player != me).collect();
    let mut spots = [240; 3];
    spots[others[0]] = 140;
    spots[others[1]] = 340;
    let game = arena(&map, &spots);
    assert_eq!(usize::from(active_player(&game)), me);
    assert_eq!(rancunier_shot(&game, others[1] as u8).x, 1);
    assert_eq!(rancunier_shot(&game, others[0] as u8).x, -1);
}

#[test]
fn weapons_shape_the_posture() {
    let game = duel_game();
    let posture = |weapons: &[WeaponKind]| {
        let events: Vec<GameEvent> = weapons
            .iter()
            .map(|&weapon| shot(&game, 1, weapon))
            .collect();
        memory_of(&game, &events).posture(20, &game)
    };
    let base = Posture {
        sight_cover: 20,
        ..Posture::default()
    };
    use WeaponKind::{
        AcidFlask, Airstrike, Clone, Dynamite, Fist, Grapple, Grenade, Mine, Rifle, Rocket, XRay,
    };
    assert_eq!(posture(&[Rifle, Rifle]), base);
    assert_eq!(posture(&[Grapple, Grapple, Grapple]), base);
    assert_eq!(
        posture(&[Rifle, XRay, Rocket]),
        Posture {
            sight_cover: 60,
            ..base
        }
    );
    assert_eq!(
        posture(&[Grenade, Airstrike, AcidFlask]),
        Posture {
            roof_cover: 30,
            ..base
        }
    );
    assert_eq!(
        posture(&[Fist, Dynamite, Grenade, Grenade, Rocket]),
        Posture {
            gap_weight: 1,
            ..base
        }
    );
    assert_eq!(
        posture(&[Clone, Mine, Grenade, Grenade, Grenade, Rocket]),
        Posture {
            roof_cover: 30,
            ..base
        }
    );
    let own = memory_of(&game, &vec![shot(&game, 0, Rifle); 4]);
    assert_eq!(own.posture(0, &game), Posture::default());
}

fn moves_of(plan: &TurnPlan) -> bool {
    plan.moves.iter().any(|pressed| !pressed.is_empty())
}

#[test]
fn a_spotted_bot_moves() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(80, 170, 150, 199));
    let weapons = [(WeaponKind::Airstrike, -1), (WeaponKind::Fist, -1)];
    let probe = armed_arena(&map, &[150, 360], &weapons);
    let me = active_player(&probe);
    let other = 1 - me;
    let mut spots = [360; 2];
    spots[usize::from(me)] = 150;
    let game = armed_arena(&map, &spots, &weapons);
    assert_eq!(active_player(&game), me);
    let plan_of = |bot: &mut Bot| bot.plan_turn(&game).expect("a plan");
    let mut bot = Bot::new(me, BotLevel::Fort, SEED).with_personality(Personality::Artilleur);
    assert!(!moves_of(&plan_of(&mut bot)));
    bot.observe(&[hit(&game, me, other, 10)], &game);
    assert!(bot.memory().spotted());
    assert!(moves_of(&plan_of(&mut bot)));
    bot.observe(&[turn_of(me)], &game);
    assert!(bot.memory().spotted());
    bot.observe(&[turn_of(other)], &game);
    assert!(!bot.memory().spotted());
}

#[test]
fn a_near_miss_on_their_turn_spots_the_bot() {
    let game = duel_game();
    let playing = active_player(&game);
    let me = (playing + 1) % 3;
    let center = game.units()[usize::from(unit_of(&game, me))].center();
    let blast = |offset: i32| GameEvent::Explosion {
        x: center.x + offset,
        y: center.y,
        radius: 8,
    };
    let spotted = |viewer: u8, event: GameEvent| {
        let mut memory = Memory::default();
        memory.observe(viewer, &[event], &game);
        memory.spotted()
    };
    assert!(spotted(me, blast(19)));
    assert!(!spotted(me, blast(20)));
    let own_center = game.units()[usize::from(unit_of(&game, playing))].center();
    let own = GameEvent::Explosion {
        x: own_center.x,
        y: own_center.y,
        radius: 8,
    };
    assert!(!spotted(playing, own));
}

#[test]
fn a_new_round_forgets_the_position_but_not_the_grudge() {
    let mut game = arena(&flat_map(), &[100, 300]);
    let mut memory = memory_of(
        &game,
        &[hit(&game, 0, 1, 30), shot(&game, 1, WeaponKind::Rifle)],
    );
    assert!(memory.spotted());
    let kept = memory.rival(1);
    let round = game.round();
    game.forfeit(1);
    step_until(&mut game, |game| game.round() != round);
    memory.observe(0, &[], &game);
    assert!(!memory.spotted());
    assert_eq!(memory.rival(1), kept);
}

#[test]
fn discarded_futures_teach_nothing() {
    let weapons = [(WeaponKind::TimePill, 1), (WeaponKind::Fist, -1)];
    let mut game = armed_arena(&flat_map(), &[100, 300], &weapons);
    game.step(&TickInput {
        commands: vec![Command::SelectWeapon(WeaponKind::TimePill)],
        ..TickInput::default()
    });
    game.step(&TickInput {
        buttons: Buttons::FIRE,
        ..TickInput::default()
    });
    assert!(game.time_split().is_some());
    let memory = memory_of(
        &game,
        &[hit(&game, 0, 1, 30), shot(&game, 1, WeaponKind::Rifle)],
    );
    assert_eq!(memory.rival(1), Rival::default());
    assert!(!memory.spotted());
}

#[test]
fn only_the_chosen_future_is_remembered() {
    let game = duel_game();
    let split = |chosen: u8| {
        memory_of(
            &game,
            &[
                GameEvent::TimePillTaken {
                    unit: unit_of(&game, 0),
                },
                hit(&game, 0, 1, 30),
                GameEvent::TimeRewound {
                    stage: TimeStage::Second,
                },
                hit(&game, 0, 2, 10),
                GameEvent::TimeRewound {
                    stage: TimeStage::Choice,
                },
                GameEvent::FutureChosen { index: chosen },
            ],
        )
    };
    assert_eq!(split(0).rival(1).hurt_me, 30);
    assert_eq!(split(0).rival(2).hurt_me, 0);
    assert_eq!(split(1).rival(1).hurt_me, 0);
    assert_eq!(split(1).rival(2).hurt_me, 10);
}
