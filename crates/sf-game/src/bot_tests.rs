use crate::bot::{
    Bot, BotLevel, BotState, FORECAST_MAX_DELAY_TICKS, FORECAST_STEPS_PER_TICK, HURRY_FACTOR,
    HURRY_TICKS, MAX_SIM_TICKS, PLAN_OVERRUN_TICKS, SALVO_PATIENCE_TICKS, ShotPlan,
    THINK_DELAY_TICKS, THINK_STEPS_PER_TICK, TURN_PATIENCE_TICKS, TurnPlan, extended_delay,
    simulated_ticks_last_plan,
};
use crate::bot_forecast::{FORECAST_MAX_TICKS, Run};
use crate::bot_memory::{BASE_PRIORITY, Memory, TRACKED_PLAYERS};
use crate::bot_persona::Personality;
use crate::bot_pilot::Survey;
use crate::bot_planner::{
    Draft, KEPT_PER_DESTINATION, PlanJob, PlanOptions, Planner, Scouting, lowest_danger,
    shot_is_safe,
};
use crate::bot_reach::RetreatSearch;
use crate::bot_terrain::{Environment, Posture, Threat, distance, flood_outlook};
use crate::bot_time::{avoid_repeat, future_value, outlook};
use crate::bot_weapons::{Blast, SCARCE_AMMO_VALUE, SHARD_PLAN_REACH, vehicle_rival_score};
use crate::brain_graph::Policy;
use crate::event::GameEvent;
use crate::game::{Game, Phase, launch_projectile};
use crate::input::{Buttons, Command, TickInput};
use crate::mapgen::generate;
use crate::settings::{CrateRate, GameSettings, MapSize, TerrainMode};
use crate::time_split::TimeStage;
use crate::tuning::{
    BURN_TICKS, CLONE_MAX_TICKS, EXPLOSION_FALLOFF_MARGIN, UNIT_HEIGHT, UNIT_WIDTH, WIND_MAX,
};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::{VehicleKind, VehicleMotion};
use crate::weapon::WeaponKind;
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_sim::{Material, World};

const FLOOR: i32 = 200;
const WIDTH: i32 = 480;
const HEIGHT: i32 = 270;
const PHASE_LIMIT: u32 = 5000;
const TURN_LIMIT: u32 = 20_000;
const LEVELS: [BotLevel; 3] = [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort];
const SEEDS: [u64; 4] = [1, 2, 3, 4];

fn fill(world: &mut World, rect: IRect, material: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, material);
        }
    }
}

fn flat() -> World {
    let mut world = World::new(WIDTH, HEIGHT, 11);
    fill(
        &mut world,
        IRect::new(0, FLOOR, WIDTH - 1, HEIGHT - 1),
        Material::Rock,
    );
    world
}

fn ammo_of(entries: &[(WeaponKind, i8)]) -> [i8; WeaponKind::COUNT] {
    let mut ammo = [0; WeaponKind::COUNT];
    for &(weapon, count) in entries {
        ammo[weapon.index()] = count;
    }
    ammo
}

fn basic_ammo() -> [i8; WeaponKind::COUNT] {
    ammo_of(&[
        (WeaponKind::Rocket, -1),
        (WeaponKind::Grenade, -1),
        (WeaponKind::Rifle, -1),
        (WeaponKind::Fist, -1),
    ])
}

fn settings(ammo: [i8; WeaponKind::COUNT], unit_hp: i32) -> GameSettings {
    GameSettings {
        units_per_player: 1,
        wind: false,
        unit_hp,
        ammo,
        crates: CrateRate::Off,
        rounds_to_win: 1,
        ..GameSettings::default()
    }
}

fn to_action(game: &mut Game) {
    for _ in 0..PHASE_LIMIT {
        if game.phase() == Phase::Action {
            return;
        }
        game.step(&TickInput::default());
    }
    panic!("never reached the action phase");
}

fn active(game: &Game) -> u8 {
    game.active_player().expect("active player")
}

struct Duel {
    game: Game,
    subject: u8,
}

fn duel(
    map: &World,
    subject: IVec2,
    other: IVec2,
    ammo: [i8; WeaponKind::COUNT],
    unit_hp: i32,
) -> Duel {
    duel_with(map, subject, other, settings(ammo, unit_hp))
}

fn duel_with(map: &World, subject: IVec2, other: IVec2, settings: GameSettings) -> Duel {
    let build = |spawns: &[IVec2]| {
        let mut game = Game::with_spawns(settings.clone(), 2, map, 1, spawns);
        to_action(&mut game);
        game
    };
    let first = usize::from(active(&build(&[subject, other])));
    let mut spawns = [other, other];
    spawns[first] = subject;
    let game = build(&spawns);
    let subject = active(&game);
    Duel { game, subject }
}

impl Duel {
    fn weaken_subject(&mut self, hp: i32) {
        let subject = self.subject;
        for unit in self.game.units.iter_mut().filter(|u| u.player == subject) {
            unit.hp = hp;
        }
    }

    fn skip_opponent_turn(&mut self) {
        for _ in 0..TURN_LIMIT {
            if self.game.active_player() == Some(self.subject) {
                return;
            }
            let input = match self.game.phase() {
                Phase::Action => TickInput {
                    commands: vec![Command::SkipTurn],
                    ..TickInput::default()
                },
                _ => TickInput::default(),
            };
            self.game.step(&input);
        }
        panic!("the opponent turn never ended");
    }

    fn hp(&self, player: u8) -> i32 {
        self.game
            .units()
            .iter()
            .filter(|unit| unit.player == player)
            .map(|unit| unit.hp)
            .sum()
    }

    fn plan(&self, level: BotLevel, seed: u64) -> Option<crate::bot::TurnPlan> {
        Bot::new(self.subject, level, seed)
            .with_personality(Personality::Artilleur)
            .plan_turn(&self.game)
    }

    fn play_turn(&mut self, level: BotLevel, seed: u64, mut observe: impl FnMut(&Game)) {
        let mut bot = Bot::new(self.subject, level, seed).with_personality(Personality::Artilleur);
        let turn = self.game.turns_played();
        for _ in 0..TURN_LIMIT {
            if self.game.turns_played() != turn || self.game.phase() == Phase::MatchOver {
                return;
            }
            let input = match self.game.active_player() {
                Some(player) if player == self.subject => bot.input(&self.game),
                _ => TickInput::default(),
            };
            self.game.step(&input);
            observe(&self.game);
        }
        panic!("turn never ended");
    }
}

fn artillery_options() -> PlanOptions {
    PlanOptions {
        policy: Policy::default(),
        wind_known: true,
        allow_moves: true,
        grapple_allowed: true,
        drill_allowed: true,
        stagnation: 0,
        priorities: [BASE_PRIORITY; TRACKED_PLAYERS],
        spotted: false,
        posture: Posture::default(),
        recent: [0; WeaponKind::COUNT],
        banned: Default::default(),
    }
}

fn artillery_job(game: &Game, level: BotLevel) -> Option<PlanJob> {
    let options = artillery_options();
    let mut scouting = Scouting::new(game, level, Personality::Artilleur, options)?;
    let mut unlimited = u32::MAX;
    assert!(scouting.advance(&mut unlimited));
    Some(scouting.finish(game))
}

fn submerged(game: &Game, unit_player: u8) -> bool {
    game.units()
        .iter()
        .filter(|unit| unit.player == unit_player && unit.alive)
        .any(|unit| {
            let rect = unit.rect();
            let head = IRect::new(rect.min_x, rect.min_y, rect.max_x, rect.min_y);
            game.world()
                .count_in_rect(head, |material| material == Material::Water)
                > 0
        })
}

#[test]
fn bot_never_takes_a_self_lethal_shot() {
    for level in LEVELS {
        for seed in SEEDS {
            let mut duel = duel(
                &flat(),
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 162, y: 0 },
                basic_ammo(),
                100,
            );
            duel.weaken_subject(15);
            let subject = duel.subject;
            duel.play_turn(level, seed, |_| {});
            assert!(duel.hp(subject) > 0, "{level:?} seed {seed} killed itself");
        }
    }
}

#[test]
fn bot_does_not_fire_into_a_wall_at_point_blank() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(154, FLOOR - 70, 159, FLOOR - 1),
        Material::Rock,
    );
    for level in LEVELS {
        for seed in SEEDS {
            let mut duel = duel(
                &map,
                IVec2 { x: 148, y: 0 },
                IVec2 { x: 260, y: 0 },
                basic_ammo(),
                100,
            );
            let subject = duel.subject;
            let before = duel.hp(subject);
            duel.play_turn(level, seed, |_| {});
            assert_eq!(
                duel.hp(subject),
                before,
                "{level:?} seed {seed} hurt itself"
            );
        }
    }
}

#[test]
fn bot_does_not_walk_into_deep_water() {
    let mut map = flat();
    let basin = IRect::new(180, FLOOR, 260, FLOOR + 30);
    fill(&mut map, basin, Material::Empty);
    fill(&mut map, basin, Material::Water);
    for level in LEVELS {
        for seed in SEEDS {
            let mut duel = duel(
                &map,
                IVec2 { x: 168, y: 0 },
                IVec2 { x: 340, y: 0 },
                basic_ammo(),
                100,
            );
            let subject = duel.subject;
            let mut drowned = false;
            duel.play_turn(level, seed, |game| {
                drowned |= submerged(game, subject);
            });
            assert!(!drowned, "{level:?} seed {seed} went under water");
        }
    }
}

#[test]
fn bot_does_not_walk_off_a_lethal_cliff() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(0, FLOOR - 100, 199, FLOOR - 1),
        Material::Rock,
    );
    for level in LEVELS {
        for seed in SEEDS {
            let mut duel = duel(
                &map,
                IVec2 { x: 190, y: 0 },
                IVec2 { x: 330, y: 0 },
                basic_ammo(),
                60,
            );
            let subject = duel.subject;
            duel.play_turn(level, seed, |_| {});
            assert_eq!(duel.hp(subject), 60, "{level:?} seed {seed} took a fall");
        }
    }
}

#[test]
fn bot_does_not_teleport_into_a_hazard() {
    let mut map = flat();
    let flood = IRect::new(0, FLOOR - 20, WIDTH - 1, FLOOR - 1);
    fill(&mut map, flood, Material::Water);
    let island = IRect::new(126, FLOOR - 24, 179, FLOOR - 1);
    fill(&mut map, island, Material::Empty);
    fill(
        &mut map,
        IRect::new(126, FLOOR - 24, 127, FLOOR - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(178, FLOOR - 24, 179, FLOOR - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(140, FLOOR - 3, 165, FLOOR - 1),
        Material::Lava,
    );
    let ammo = ammo_of(&[(WeaponKind::Teleporter, 1), (WeaponKind::Fist, -1)]);
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut duel = duel(
            &map,
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 300, y: 0 },
            ammo,
            100,
        );
        let subject = duel.subject;
        let planned = duel.plan(level, 1).and_then(|plan| plan.shot);
        assert!(
            planned.is_none_or(|shot| shot.weapon != WeaponKind::Teleporter),
            "{level:?} planned a teleport into a hazard"
        );
        let mut drowned = false;
        duel.play_turn(level, 1, |game| {
            drowned |= submerged(game, subject);
        });
        assert!(!drowned, "{level:?} ended under water");
    }
}

#[test]
fn bots_never_choose_the_open_sea() {
    const SEA_WIDTH: i32 = 800;
    let mut map = World::new(SEA_WIDTH, HEIGHT, 11);
    fill(
        &mut map,
        IRect::new(0, FLOOR, SEA_WIDTH - 1, HEIGHT - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(78, FLOOR - 2, 721, FLOOR - 1),
        Material::Lava,
    );
    let plateaus = [
        IRect::new(0, FLOOR - 60, 77, FLOOR - 1),
        IRect::new(722, FLOOR - 60, SEA_WIDTH - 1, FLOOR - 1),
        IRect::new(388, FLOOR - 10, 396, FLOOR - 1),
    ];
    for plateau in plateaus {
        fill(&mut map, plateau, Material::Rock);
    }
    for left in [299, 499] {
        fill(
            &mut map,
            IRect::new(left, FLOOR - 40, left + 8, FLOOR - 1),
            Material::Rock,
        );
        fill(
            &mut map,
            IRect::new(left + 2, FLOOR - 40, left + 6, FLOOR - 1),
            Material::Empty,
        );
    }
    let ammo = ammo_of(&[(WeaponKind::Teleporter, 1), (WeaponKind::Fist, -1)]);
    let config = GameSettings {
        terrain: TerrainMode::Generated,
        ..settings(ammo, 100)
    };
    let spawns = [IVec2 { x: 301, y: 0 }, IVec2 { x: 501, y: 0 }];
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        for seed in SEEDS {
            let mut game = Game::with_spawns(config.clone(), 2, &map, 1, &spawns);
            to_action(&mut game);
            let (first, last) = game.play_bounds();
            assert_eq!((first, last), (80, 719));
            let target = Bot::new(active(&game), level, seed)
                .with_personality(Personality::Artilleur)
                .plan_turn(&game)
                .and_then(|turn| turn.shot)
                .and_then(|shot| shot.target)
                .expect("a teleport");
            assert!(
                (first..=last).contains(&target.x),
                "{level:?} seed {seed} teleports to {}",
                target.x
            );
        }
    }
}

#[test]
fn bot_repositions_when_no_shot_is_safe() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(130, FLOOR - 40, 230, FLOOR - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(130, FLOOR - 12, 199, FLOOR - 1),
        Material::Empty,
    );
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut duel = duel(
            &map,
            IVec2 {
                x: 170,
                y: FLOOR - 12,
            },
            IVec2 { x: 330, y: 0 },
            basic_ammo(),
            100,
        );
        let subject = duel.subject;
        let plan = duel.plan(level, 1).expect("a plan");
        assert!(!plan.moves.is_empty(), "{level:?} stayed in the tunnel");
        assert_eq!(plan.state, BotState::Reposition);
        let before = duel.hp(subject);
        duel.play_turn(level, 1, |_| {});
        assert_eq!(duel.hp(subject), before, "{level:?} blasted its own tunnel");
    }
}

#[test]
fn bot_retreats_when_it_cannot_win_the_trade() {
    let mut map = flat();
    for x in 100..=149 {
        let depth = (149 - x).min(12);
        fill(
            &mut map,
            IRect::new(x, FLOOR, x, FLOOR + depth - 1),
            Material::Empty,
        );
    }
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut duel = duel(
            &map,
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 250, y: 0 },
            basic_ammo(),
            100,
        );
        duel.weaken_subject(20);
        let plan = duel.plan(level, 1).expect("a plan");
        assert_eq!(plan.state, BotState::Retreat, "{level:?}");
        assert!(
            plan.destination.x <= 140,
            "{level:?} {:?}",
            plan.destination
        );
    }
}

#[test]
fn bot_state_follows_the_turn() {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 270, y: 0 },
        basic_ammo(),
        100,
    );
    let mut bot =
        Bot::new(duel.subject, BotLevel::Moyen, 1).with_personality(Personality::Artilleur);
    assert_eq!(bot.state(), BotState::Assess);
    let mut seen: Vec<BotState> = Vec::new();
    let turn = duel.game.turns_played();
    for _ in 0..TURN_LIMIT {
        if duel.game.turns_played() != turn {
            break;
        }
        let input = match duel.game.active_player() {
            Some(player) if player == duel.subject => bot.input(&duel.game),
            _ => TickInput::default(),
        };
        duel.game.step(&input);
        if seen.last() != Some(&bot.state()) {
            seen.push(bot.state());
        }
    }
    assert_eq!(seen.first(), Some(&BotState::Assess));
    assert!(seen.contains(&BotState::Aim), "{seen:?}");
    assert!(seen.contains(&BotState::Fire), "{seen:?}");
    assert!(seen.contains(&BotState::Retreat), "{seen:?}");
}

fn sudden_death(limit: Option<u32>) -> GameSettings {
    GameSettings {
        sudden_death_turn: limit,
        ..settings(basic_ammo(), 100)
    }
}

fn stairs() -> World {
    let mut world = flat();
    for step in 0..12 {
        let left = 190 + step * 12;
        let right = if step == 11 { WIDTH - 1 } else { left + 11 };
        fill(
            &mut world,
            IRect::new(left, FLOOR - 3 * (step + 1), right, FLOOR - 1),
            Material::Rock,
        );
    }
    world
}

#[test]
fn the_outlook_counts_every_turn_until_the_unit_plays_again() {
    let mut duel = duel_with(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        sudden_death(Some(3)),
    );
    for (turns_played, lava_level, expected) in [(1, 0, 0), (3, 0, 8), (6, 12, 20)] {
        duel.game.turns_played = turns_played;
        duel.game.lava_level = lava_level;
        assert_eq!(
            flood_outlook(&duel.game),
            expected,
            "turn {turns_played} lava {lava_level}"
        );
    }
    let mut squads = duel_with(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        GameSettings {
            units_per_player: 2,
            ..sudden_death(Some(3))
        },
    );
    for (turns_played, lava_level, expected) in [(1, 0, 8), (3, 0, 16), (6, 12, 28)] {
        squads.game.turns_played = turns_played;
        squads.game.lava_level = lava_level;
        assert_eq!(
            flood_outlook(&squads.game),
            expected,
            "two units, turn {turns_played} lava {lava_level}"
        );
    }
    let mut calm = duel_with(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        sudden_death(None),
    );
    calm.game.turns_played = 9;
    calm.game.lava_level = 12;
    assert_eq!(flood_outlook(&calm.game), 12);
}

#[test]
fn bots_climb_ahead_of_the_rising_lava() {
    let map = stairs();
    for level in LEVELS {
        for seed in [1, 2] {
            let mut duel = duel_with(
                &map,
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 420, y: 0 },
                sudden_death(Some(1)),
            );
            duel.game.lava_level = 60;
            let subject = duel.subject;
            for _ in 0..3 {
                duel.skip_opponent_turn();
                duel.play_turn(level, seed, |_| {});
            }
            let unit = duel
                .game
                .units()
                .iter()
                .find(|unit| unit.player == subject)
                .expect("subject unit");
            assert!(unit.alive, "{level:?} seed {seed} drowned in lava");
            assert!(
                unit.center().y <= FLOOR - 20,
                "{level:?} seed {seed} stayed low at {:?}",
                unit.center()
            );
        }
    }
}

#[test]
fn bots_turn_away_from_the_enemy_to_escape_the_lava() {
    let mut map = stairs();
    fill(
        &mut map,
        IRect::new(0, FLOOR - 40, 60, FLOOR - 1),
        Material::Rock,
    );
    for level in LEVELS {
        for seed in [1, 2] {
            let mut duel = duel_with(
                &map,
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 40, y: 0 },
                sudden_death(Some(1)),
            );
            duel.game.lava_level = 60;
            let subject = duel.subject;
            for _ in 0..3 {
                duel.skip_opponent_turn();
                duel.play_turn(level, seed, |_| {});
            }
            let unit = duel
                .game
                .units()
                .iter()
                .find(|unit| unit.player == subject)
                .expect("subject unit");
            assert!(unit.alive, "{level:?} seed {seed} drowned in lava");
            assert!(
                unit.center().y <= FLOOR - 20,
                "{level:?} seed {seed} stayed low at {:?}",
                unit.center()
            );
        }
    }
}

const PIT_SEEDS: [u64; 4] = [1, 2, 3, 4];

fn pit() -> World {
    let mut map = flat();
    for left in [134, 162] {
        fill(
            &mut map,
            IRect::new(left, FLOOR - 40, left + 5, FLOOR - 1),
            Material::Rock,
        );
    }
    fill(
        &mut map,
        IRect::new(300, FLOOR - 100, WIDTH - 1, FLOOR - 1),
        Material::Rock,
    );
    map
}

fn pit_duel(map: &World, enemy_x: i32, lava_level: i32) -> Duel {
    let mut ammo = basic_ammo();
    ammo[WeaponKind::Teleporter.index()] = 1;
    let mut duel = duel_with(
        map,
        IVec2 { x: 146, y: 0 },
        IVec2 { x: enemy_x, y: 0 },
        GameSettings {
            sudden_death_turn: Some(1),
            ..settings(ammo, 100)
        },
    );
    duel.game.lava_level = lava_level;
    duel
}

impl Duel {
    fn subject_unit(&self) -> &Unit {
        self.game
            .units()
            .iter()
            .find(|unit| unit.player == self.subject)
            .expect("subject unit")
    }

    fn subject_ammo(&self, weapon: WeaponKind) -> i8 {
        self.game.ammo(self.subject_unit().id, weapon)
    }
}

#[test]
fn a_trapped_bot_teleports_before_drowning() {
    let map = pit();
    for level in LEVELS {
        for seed in PIT_SEEDS {
            let mut duel = pit_duel(&map, 400, 52);
            let start = duel.subject_unit().center();
            duel.play_turn(level, seed, |_| {});
            assert_eq!(
                duel.subject_ammo(WeaponKind::Teleporter),
                0,
                "{level:?} seed {seed} kept its teleporter"
            );
            let end = duel.subject_unit().center();
            assert!(
                end.y <= start.y - 20,
                "{level:?} seed {seed} went from {start:?} to {end:?}"
            );
        }
    }
}

#[test]
fn faible_saves_its_teleporter_until_the_last_call() {
    let map = pit();
    for seed in PIT_SEEDS {
        let mut duel = pit_duel(&map, 400, 23);
        duel.play_turn(BotLevel::Faible, seed, |_| {});
        assert_eq!(
            duel.subject_ammo(WeaponKind::Teleporter),
            1,
            "seed {seed} wasted its teleporter"
        );
    }
}

#[test]
fn the_last_kill_beats_the_teleporter() {
    let map = pit();
    for level in LEVELS {
        for seed in PIT_SEEDS {
            let mut duel = pit_duel(&map, 153, 52);
            let subject = duel.subject;
            for unit in duel.game.units.iter_mut().filter(|u| u.player != subject) {
                unit.hp = 1;
            }
            duel.play_turn(level, seed, |_| {});
            assert_eq!(
                duel.subject_ammo(WeaponKind::Teleporter),
                1,
                "{level:?} seed {seed} fled a sure win"
            );
            assert!(
                duel.game
                    .units()
                    .iter()
                    .all(|unit| unit.player == subject || !unit.alive),
                "{level:?} seed {seed} missed the last enemy"
            );
        }
    }
}

#[test]
fn bots_do_not_drill_while_the_lava_rises() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(140, FLOOR - 30, 170, FLOOR - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(150, FLOOR - 20, 155, FLOOR - 1),
        Material::Empty,
    );
    let ammo = ammo_of(&[(WeaponKind::Drill, 2), (WeaponKind::Fist, -1)]);
    for (limit, drills_left) in [(None, 1), (Some(1), 2)] {
        let mut duel = duel_with(
            &map,
            IVec2 {
                x: 150,
                y: FLOOR - 12,
            },
            IVec2 { x: 300, y: 0 },
            GameSettings {
                sudden_death_turn: limit,
                ..settings(ammo, 100)
            },
        );
        duel.play_turn(BotLevel::Fort, 1, |_| {});
        assert_eq!(
            duel.subject_ammo(WeaponKind::Drill),
            drills_left,
            "sudden death {limit:?}"
        );
    }
}

#[test]
fn bots_keep_their_height_while_the_lava_rises() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(0, FLOOR - 36, 149, FLOOR - 1),
        Material::Rock,
    );
    for step in 0..11 {
        let left = 150 + step * 12;
        fill(
            &mut map,
            IRect::new(left, FLOOR - 33 + 3 * step, left + 11, FLOOR - 1),
            Material::Rock,
        );
    }
    for level in LEVELS {
        for seed in [1, 2] {
            let mut duel = duel_with(
                &map,
                IVec2 { x: 140, y: 0 },
                IVec2 { x: 420, y: 0 },
                GameSettings {
                    sudden_death_turn: Some(1),
                    ..settings(ammo_of(&[(WeaponKind::Fist, -1)]), 100)
                },
            );
            duel.game.lava_level = 39;
            let start = duel.subject_unit().center();
            duel.play_turn(level, seed, |_| {});
            let end = duel.subject_unit().center();
            assert!(
                end.y <= start.y + 12,
                "{level:?} seed {seed} went from {start:?} to {end:?}"
            );
        }
    }
}

fn gentle_slope(plateau: i32) -> World {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(0, plateau, 99, FLOOR - 1),
        Material::Rock,
    );
    for x in 100..WIDTH {
        let top = plateau + (x - 100) / 4;
        if top < FLOOR {
            fill(&mut map, IRect::new(x, top, x, FLOOR - 1), Material::Rock);
        }
    }
    map
}

fn descent_on_a_slope(plateau: i32, level: BotLevel, seed: u64) -> i32 {
    let mut duel = duel_with(
        &gentle_slope(plateau),
        IVec2 { x: 90, y: 0 },
        IVec2 { x: 440, y: 0 },
        GameSettings {
            sudden_death_turn: Some(1),
            ..settings(ammo_of(&[(WeaponKind::Fist, -1)]), 100)
        },
    );
    duel.game.lava_level = 39;
    let start = duel.subject_unit().center();
    duel.play_turn(level, seed, |_| {});
    duel.subject_unit().center().y - start.y
}

#[test]
fn bots_do_not_walk_down_a_long_slope_toward_the_lava() {
    for level in LEVELS {
        for seed in [1, 2] {
            let descent = descent_on_a_slope(FLOOR - 40, level, seed);
            assert!(descent <= 12, "{level:?} seed {seed} went down {descent}");
        }
    }
}

#[test]
fn bots_still_advance_downhill_far_above_the_lava() {
    for level in LEVELS {
        for seed in [1, 2] {
            let descent = descent_on_a_slope(FLOOR - 140, level, seed);
            assert!(descent > 12, "{level:?} seed {seed} went down {descent}");
        }
    }
}

#[test]
fn a_bot_that_is_not_standing_still_teleports_at_the_last_call() {
    let map = pit();
    for level in LEVELS {
        for seed in PIT_SEEDS {
            let mut duel = pit_duel(&map, 400, 52);
            let subject = duel.subject;
            for unit in duel.game.units.iter_mut().filter(|u| u.player == subject) {
                unit.pos.y -= Fx::from_int(3);
                unit.motion = Motion::Airborne;
            }
            duel.play_turn(level, seed, |_| {});
            assert_eq!(
                duel.subject_ammo(WeaponKind::Teleporter),
                0,
                "{level:?} seed {seed} kept its teleporter"
            );
        }
    }
}

#[test]
fn an_xray_aimed_at_a_teammate_is_never_fired() {
    let settings = GameSettings {
        units_per_player: 2,
        ..settings(ammo_of(&[(WeaponKind::XRay, 2)]), 100)
    };
    let spawns = [100, 160, 220, 280].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &flat(), 1, &spawns);
    to_action(&mut game);
    let id = game.active_unit().expect("active unit");
    let shooter = game.units()[usize::from(id)].clone();
    let mate = game
        .units()
        .iter()
        .find(|unit| unit.player == shooter.player && unit.id != id)
        .expect("teammate");
    let (toward, away) = if mate.center().x > shooter.center().x {
        (Facing::Right, Facing::Left)
    } else {
        (Facing::Left, Facing::Right)
    };
    let beam = |facing, aim_degrees| ShotPlan {
        weapon: WeaponKind::XRay,
        facing,
        aim_degrees,
        power_ticks: 0,
        fuse_seconds: 3,
        target: None,
        swing: None,
        score: 0,
    };
    assert!(!shot_is_safe(&game, &beam(toward, 0)));
    assert!(shot_is_safe(&game, &beam(away, 80)));
}

fn shaft() -> World {
    let mut map = pit();
    fill(
        &mut map,
        IRect::new(172, FLOOR - 60, 220, FLOOR - 55),
        Material::Rock,
    );
    map
}

fn shaft_duel(map: &World, lava_level: i32) -> Duel {
    let mut ammo = basic_ammo();
    ammo[WeaponKind::Grapple.index()] = 2;
    let mut duel = duel_with(
        map,
        IVec2 { x: 146, y: 0 },
        IVec2 { x: 400, y: 0 },
        GameSettings {
            sudden_death_turn: Some(1),
            ..settings(ammo, 100)
        },
    );
    fill(
        &mut duel.game.world,
        IRect::new(100, FLOOR - 100, 260, FLOOR - 95),
        Material::Rock,
    );
    duel.game.lava_level = lava_level;
    duel
}

#[test]
fn a_trapped_bot_without_teleporter_swings_out_before_drowning() {
    let map = shaft();
    for level in LEVELS {
        for seed in PIT_SEEDS {
            let mut duel = shaft_duel(&map, 52);
            let start = duel.subject_unit().center();
            duel.play_turn(level, seed, |_| {});
            assert_eq!(
                duel.subject_ammo(WeaponKind::Grapple),
                1,
                "{level:?} seed {seed} kept its hook"
            );
            let end = duel.subject_unit().center();
            assert!(
                end.y <= start.y - 20,
                "{level:?} seed {seed} went from {start:?} to {end:?}"
            );
        }
    }
}

#[test]
fn a_missed_hook_does_not_block_the_turn() {
    let map = shaft();
    for level in LEVELS {
        let mut duel = shaft_duel(&map, 52);
        let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
        let turn = duel.game.turns_played();
        let mut missed = 0;
        let mut selections = 0;
        let mut emptied = false;
        let mut removed = None;
        let mut time_left = 0;
        for _ in 0..TURN_LIMIT {
            if duel.game.turns_played() != turn {
                break;
            }
            let input = match duel.game.active_player() {
                Some(player) if player == duel.subject => bot.input(&duel.game),
                _ => TickInput::default(),
            };
            duel.game.step(&input);
            if duel.game.phase() == Phase::Action {
                time_left = duel.game.phase_ticks_left();
            }
            for event in duel.game.drain_events() {
                match event {
                    GameEvent::RopeMissed { .. } => {
                        missed += 1;
                        if let Some(world) = removed.take() {
                            duel.game.world = world;
                        }
                    }
                    GameEvent::WeaponSelected {
                        weapon: WeaponKind::Grapple,
                    } => selections += 1,
                    _ => {}
                }
            }
            if selections > 0 && !emptied {
                emptied = true;
                removed = Some(duel.game.world.clone());
                fill(
                    &mut duel.game.world,
                    IRect::new(0, 0, WIDTH - 1, FLOOR - 45),
                    Material::Empty,
                );
            }
        }
        assert_ne!(duel.game.turns_played(), turn, "{level:?} turn stuck");
        assert!(time_left > 0, "{level:?} ran out of time");
        assert_eq!(selections, 1, "{level:?}");
        assert_eq!(missed, 1, "{level:?}");
        assert_eq!(duel.subject_ammo(WeaponKind::Grapple), 2, "{level:?}");
    }
}

#[test]
fn a_swing_is_tried_once_a_turn() {
    let map = shaft();
    for level in LEVELS {
        let mut duel = shaft_duel(&map, 52);
        let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
        let turn = duel.game.turns_played();
        let id = duel.subject_unit().id;
        let start = duel.subject_unit().pos;
        let mut hooked = 0;
        let mut released = false;
        let mut put_back = false;
        for _ in 0..TURN_LIMIT {
            if duel.game.turns_played() != turn {
                break;
            }
            let input = match duel.game.active_player() {
                Some(player) if player == duel.subject => bot.input(&duel.game),
                _ => TickInput::default(),
            };
            duel.game.step(&input);
            for event in duel.game.drain_events() {
                match event {
                    GameEvent::RopeHooked { .. } => hooked += 1,
                    GameEvent::RopeReleased { .. } => released = true,
                    _ => {}
                }
            }
            let unit = &mut duel.game.units[usize::from(id)];
            if released && !put_back && unit.motion == Motion::Grounded {
                put_back = true;
                unit.pos = start;
                unit.vel = FxVec2::ZERO;
            }
        }
        assert_ne!(duel.game.turns_played(), turn, "{level:?} turn stuck");
        assert!(put_back, "{level:?} never landed from a swing");
        assert_eq!(hooked, 1, "{level:?}");
        assert_eq!(duel.subject_ammo(WeaponKind::Grapple), 1, "{level:?}");
    }
}

#[test]
fn planning_after_a_swing_is_spread_over_ticks() {
    let map = shaft();
    for level in LEVELS {
        let mut duel = shaft_duel(&map, 52);
        let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
        let turn = duel.game.turns_played();
        let mut released = false;
        let mut restarted = false;
        let mut done = 0;
        let mut shares = Vec::new();
        for _ in 0..TURN_LIMIT {
            if duel.game.turns_played() != turn {
                break;
            }
            let input = match duel.game.active_player() {
                Some(player) if player == duel.subject => bot.input(&duel.game),
                _ => TickInput::default(),
            };
            let (planned, ticks) = bot.planning_progress();
            restarted |= released && !planned;
            if restarted {
                if ticks > done {
                    shares.push(ticks - done);
                    done = ticks;
                }
                if planned {
                    break;
                }
            }
            duel.game.step(&input);
            released |= duel
                .game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::RopeReleased { .. }));
        }
        let largest = shares
            .iter()
            .copied()
            .max()
            .expect("a plan after the swing");
        assert!(
            shares.len() > 1,
            "{level:?} planned in one tick: {shares:?}"
        );
        assert!(
            largest <= level.tick_budget() / shares.len() as u32 + PLAN_OVERRUN_TICKS,
            "{level:?} spent {largest} in one tick: {shares:?}"
        );
    }
}

#[test]
fn a_hook_that_is_not_sought_takes_no_budget_share() {
    let duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 250, y: 0 },
        basic_ammo(),
        100,
    );
    let mut terrain = duel.game.world().clone();
    terrain.clear_bodies();
    let env = Environment::new(&duel.game, &terrain);
    for standing in [true, false] {
        for limit in [1_000, 3_000, 9_000] {
            let collected = |hooks: i8| {
                let mut planner = planner_for(&env, &duel, limit, None);
                planner.level = BotLevel::Fort;
                planner.grapple_allowed = true;
                planner.advancing = !standing;
                planner.ammo[WeaponKind::Grapple.index()] = hooks;
                planner.collect(standing);
                let (shots, fallback) = planner.finish();
                (shots, fallback, planner.simulated_ticks)
            };
            assert_eq!(collected(2), collected(0), "{standing} {limit}");
        }
    }
}

fn planner_for<'a>(
    env: &'a Environment<'a>,
    duel: &Duel,
    limit: u32,
    last_call: Option<i32>,
) -> Planner<'a> {
    let id = duel.game.active_unit().expect("active unit");
    let shooter = duel.game.units()[usize::from(id)].clone();
    let mut ammo = [0; WeaponKind::COUNT];
    for weapon in WeaponKind::ALL {
        ammo[weapon.index()] = duel.game.ammo(shooter.id, weapon);
    }
    Planner {
        env,
        draft: Draft {
            ammo,
            limit,
            weapon_limit: limit,
            time_left: duel.game.phase_ticks_left(),
            last_call,
            drill_allowed: true,
            ..Draft::new(
                duel.game.units().to_vec(),
                shooter,
                BotLevel::Faible,
                Personality::Artilleur,
            )
        },
    }
}

fn passes_its_turn_alight(brains: crate::brain::Brains, hp: i32) -> bool {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        ammo_of(&[(WeaponKind::Rifle, -1)]),
        100,
    );
    let id = duel.game.active_unit().expect("a unit");
    let unit = &mut duel.game.units[usize::from(id)];
    unit.hp = hp;
    unit.burning_ticks = crate::tuning::BURN_TICKS;
    let mut bot =
        Bot::new(duel.subject, BotLevel::Moyen, 1).with_brains(std::sync::Arc::new(brains));
    for _ in 0..600 {
        let input = bot.input(&duel.game);
        if input.commands.contains(&Command::SkipTurn) {
            return true;
        }
        if !input.commands.is_empty() {
            return false;
        }
        duel.game.step(&input);
    }
    false
}

#[test]
fn a_bot_about_to_burn_to_death_passes_its_turn() {
    let shipped = || crate::brain::Brains::shipped().as_ref().clone();
    assert!(passes_its_turn_alight(shipped(), 20));
    assert!(!passes_its_turn_alight(shipped(), 60));
    let mut reckless = shipped();
    reckless.moyen.tuning.burning_skip_health = 0;
    assert!(!passes_its_turn_alight(reckless, 20));
}

#[test]
fn a_shot_the_aim_noise_would_miss_is_worth_less() {
    let duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        ammo_of(&[(WeaponKind::Rifle, -1)]),
        100,
    );
    let mut terrain = duel.game.world().clone();
    terrain.clear_bodies();
    let environment = Environment::new(&duel.game, &terrain);
    let mut planner = planner_for(&environment, &duel, u32::MAX, None);
    planner.draft.brains = {
        let mut brains = crate::brain::Brains::shipped().as_ref().clone();
        brains.faible.tuning.aim_noise = 3;
        std::sync::Arc::new(brains)
    };
    let toward = if planner.draft.shooter.center().x < 225 {
        Facing::Right
    } else {
        Facing::Left
    };
    let aimed = planner.shot(WeaponKind::Rifle, toward, 0, 20);
    assert_eq!(planner.steadied_score(&aimed), 10);
    let killing = ShotPlan { score: 80, ..aimed };
    assert_eq!(planner.steadied_score(&killing), 41);
    let called = ShotPlan {
        weapon: WeaponKind::Airstrike,
        ..aimed
    };
    assert_eq!(planner.steadied_score(&called), 20);
}

fn bare_terrain(duel: &Duel) -> World {
    let mut terrain = duel.game.world().clone();
    terrain.clear_bodies();
    terrain
}

fn noisy_planner<'a>(env: &'a Environment<'a>, duel: &Duel, enemy_x: i32) -> Planner<'a> {
    let mut planner = planner_for(env, duel, u32::MAX, None);
    let mut brains = crate::brain::Brains::shipped().as_ref().clone();
    brains.faible.tuning.aim_noise = 3;
    planner.draft.brains = std::sync::Arc::new(brains);
    arranged(&mut planner, (20, FLOOR), (enemy_x, FLOOR));
    planner
}

#[test]
fn the_aim_noise_replays_a_bat_swing_with_the_bat() {
    let duel = armed_duel(WeaponKind::Bat, 2);
    let terrain = bare_terrain(&duel);
    let env = Environment::new(&duel.game, &terrain);
    let mut planner = noisy_planner(&env, &duel, 66);
    let score = planner
        .bat_score(WeaponKind::Bat, Facing::Right, 0)
        .expect("an enemy within reach");
    let swing = planner.shot(WeaponKind::Bat, Facing::Right, 0, score);
    assert!(score > 0);
    assert_eq!(planner.steadied_score(&swing), score);
    arranged(&mut planner, (20, FLOOR), (300, FLOOR));
    assert_eq!(planner.steadied_score(&swing), score / 2);
}

#[test]
fn the_aim_noise_replays_a_burst_with_its_own_rays() {
    let duel = armed_duel(WeaponKind::MachineGun, 3);
    let terrain = bare_terrain(&duel);
    let env = Environment::new(&duel.game, &terrain);
    let mut planner = noisy_planner(&env, &duel, 90);
    let blasts = planner.burst_blasts(Facing::Right, 0);
    let score = planner
        .safe_score(WeaponKind::MachineGun, &blasts)
        .expect("a safe burst");
    let burst = planner.shot(WeaponKind::MachineGun, Facing::Right, 0, score);
    assert!(score > 0);
    assert!(planner.steadied_score(&burst) > score / 2);
}

#[test]
fn a_weapon_without_a_blast_keeps_its_score_despite_the_aim_noise() {
    let duel = armed_duel(WeaponKind::Girder, 2);
    let terrain = bare_terrain(&duel);
    let env = Environment::new(&duel.game, &terrain);
    let mut planner = noisy_planner(&env, &duel, 300);
    for weapon in [WeaponKind::Girder, WeaponKind::Sheep, WeaponKind::RockWall] {
        let plan = planner.shot(weapon, Facing::Right, 0, 20);
        assert_eq!(planner.steadied_score(&plan), 20, "{weapon:?}");
    }
}

#[test]
fn every_simulated_walk_is_counted() {
    for level in LEVELS {
        let duel = duel(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 420, y: 0 },
            ammo_of(&[(WeaponKind::Fist, -1)]),
            100,
        );
        let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
        bot.plan_turn(&duel.game).expect("a plan");
        let walked: u32 = level.walk_lengths(0).iter().sum::<u32>() * 4;
        assert!(
            simulated_ticks_last_plan(&bot) >= walked,
            "{level:?} counted {} of {walked}",
            simulated_ticks_last_plan(&bot)
        );
    }
}

fn hollows() -> World {
    let mut map = stairs();
    for left in [60, 100, 170, 200, 260] {
        fill(
            &mut map,
            IRect::new(left, FLOOR - 40, left + 7, FLOOR + 12),
            Material::Empty,
        );
    }
    map
}

#[test]
fn planning_under_the_flood_stays_within_budget() {
    for level in LEVELS {
        for seed in [1, 2] {
            let mut duel = duel_with(
                &hollows(),
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 420, y: 0 },
                sudden_death(Some(1)),
            );
            duel.game.lava_level = 20;
            let mut bot =
                Bot::new(duel.subject, level, seed).with_personality(Personality::Artilleur);
            let plan = bot.plan_turn(&duel.game).expect("a plan");
            assert!(plan.shot.is_some() || !plan.moves.is_empty());
            let spent = simulated_ticks_last_plan(&bot);
            assert!(
                spent <= level.tick_budget() + PLAN_OVERRUN_TICKS,
                "{level:?} seed {seed} spent {spent}"
            );
            duel.play_turn(level, seed, |_| {});
        }
    }
}

#[test]
fn the_reference_danger_is_taken_from_safe_destinations() {
    assert_eq!(lowest_danger([(false, 0), (true, 30), (true, 50)]), 30);
    assert_eq!(lowest_danger([(false, 70), (false, 40)]), 40);
}

#[test]
fn faible_can_place_dynamite_while_the_lava_rises() {
    let mut duel = duel_with(
        &flat(),
        IVec2 { x: 200, y: 0 },
        IVec2 { x: 210, y: 0 },
        GameSettings {
            sudden_death_turn: Some(1),
            ..settings(ammo_of(&[(WeaponKind::Dynamite, 1)]), 100)
        },
    );
    duel.game.lava_level = 4;
    let env = Environment::new(&duel.game, duel.game.world());
    assert!(env.flood > 0);
    let mut terrain = duel.game.world().clone();
    terrain.clear_bodies();
    let env = Environment::new(&duel.game, &terrain);
    let mut planner = planner_for(&env, &duel, 4_500, None);
    planner.plan_dynamite(WeaponKind::Dynamite);
    assert!(
        planner
            .candidates
            .iter()
            .any(|shot| shot.weapon == WeaponKind::Dynamite),
        "no dynamite after {} ticks",
        planner.simulated_ticks
    );
}

#[test]
fn the_teleport_sweep_stops_at_the_budget_and_tries_high_ground_first() {
    let duel = pit_duel(&pit(), 400, 52);
    let mut terrain = duel.game.world().clone();
    terrain.clear_bodies();
    let env = Environment::new(&duel.game, &terrain);
    let highest = duel.subject_unit().rect().max_y;
    let mut planner = planner_for(&env, &duel, 1, Some(highest));
    planner.plan_teleport(WeaponKind::Teleporter);
    let target = planner
        .escape
        .and_then(|shot| shot.target)
        .expect("an escape");
    assert!(target.x >= 300, "teleports to {target:?}");
    assert!(
        planner.simulated_ticks <= 130,
        "swept for {} ticks",
        planner.simulated_ticks
    );
}

#[test]
fn a_retreat_climbs_while_the_lava_rises() {
    let mut map = flat();
    for x in 0..WIDTH {
        fill(
            &mut map,
            IRect::new(x, FLOOR - x / 4, x, FLOOR),
            Material::Rock,
        );
    }
    for level in LEVELS {
        for seed in [1, 2] {
            let mut duel = duel_with(
                &map,
                IVec2 { x: 180, y: 0 },
                IVec2 { x: 40, y: 0 },
                GameSettings {
                    sudden_death_turn: Some(1),
                    ..settings(ammo_of(&[(WeaponKind::Rocket, -1)]), 100)
                },
            );
            duel.game.lava_level = 65;
            let subject = duel.subject;
            let mut fired_at = None;
            let mut end = 0;
            duel.play_turn(level, seed, |game| {
                let y = game
                    .units()
                    .iter()
                    .find(|unit| unit.player == subject)
                    .map_or(0, |unit| unit.center().y);
                if game.phase() == Phase::Retreat {
                    fired_at.get_or_insert(y);
                    end = y;
                }
            });
            let fired_at = fired_at.expect("a shot");
            assert!(
                end < fired_at,
                "{level:?} seed {seed} retreated from {fired_at} to {end}"
            );
        }
    }
}

fn standing_at(unit: &Unit, x: i32, floor: i32) -> Unit {
    let mut moved = unit.clone();
    moved.pos = FxVec2::from_ints(x - UNIT_WIDTH / 2, floor - UNIT_HEIGHT);
    moved.motion = Motion::Grounded;
    moved
}

fn armed_duel(weapon: WeaponKind, count: i8) -> Duel {
    duel_with(
        &flat(),
        IVec2 { x: 60, y: 0 },
        IVec2 { x: 300, y: 0 },
        GameSettings {
            units_per_player: 2,
            ..settings(ammo_of(&[(weapon, count)]), 100)
        },
    )
}

fn arranged(planner: &mut Planner, mate: (i32, i32), enemy: (i32, i32)) {
    let player = planner.shooter.player;
    let shooter = planner.shooter.id;
    for unit in &mut planner.units {
        let (x, floor) = if unit.id == shooter {
            (60, FLOOR)
        } else if unit.player == player {
            mate
        } else {
            enemy
        };
        *unit = standing_at(unit, x, floor);
    }
    planner.shooter = standing_at(&planner.shooter, 60, FLOOR);
}

#[test]
fn a_frag_grenade_is_refused_when_a_shard_would_reach_a_teammate() {
    let duel = armed_duel(WeaponKind::FragGrenade, 2);
    let env = Environment::new(&duel.game, duel.game.world());
    let mut planner = planner_for(&env, &duel, u32::MAX, None);
    let impact = IVec2 {
        x: 300,
        y: FLOOR - 1,
    };
    let mut refused = 0;
    for mate in 320..=360 {
        arranged(&mut planner, (mate, FLOOR), (300, FLOOR));
        let main = planner.safe_score(
            WeaponKind::FragGrenade,
            &[Blast::of(WeaponKind::FragGrenade, impact)],
        );
        let blasts = planner.blasts_from(WeaponKind::FragGrenade, impact, |_| true);
        let scattered = planner.safe_score(WeaponKind::FragGrenade, &blasts);
        assert!(main.is_some(), "the main blast reaches {mate}");
        refused += u32::from(scattered.is_none());
    }
    assert!(refused > 0, "no shard ever reached the teammate");
}

#[test]
fn an_atomic_bomb_is_refused_near_a_teammate_or_above_one() {
    let duel = armed_duel(WeaponKind::AtomicBomb, 1);
    let env = Environment::new(&duel.game, duel.game.world());
    let mut planner = planner_for(&env, &duel, u32::MAX, None);
    let score = |planner: &Planner, floor: i32| {
        let at = IVec2 {
            x: 300,
            y: floor - 1,
        };
        planner.safe_score(
            WeaponKind::AtomicBomb,
            &[Blast::of(WeaponKind::AtomicBomb, at)],
        )
    };
    arranged(&mut planner, (360, FLOOR), (300, FLOOR));
    assert_eq!(score(&planner, FLOOR), None, "sixty columns away");
    arranged(&mut planner, (340, FLOOR), (300, FLOOR - 120));
    assert_eq!(score(&planner, FLOOR - 120), None, "far below the impact");
    arranged(&mut planner, (380, FLOOR), (300, FLOOR - 120));
    assert!(score(&planner, FLOOR - 120).is_some(), "out of the fallout");
}

#[test]
fn a_frag_grenade_leaves_room_for_its_shards_in_the_share() {
    let duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 260, y: 0 },
        ammo_of(&[(WeaponKind::FragGrenade, 2)]),
        100,
    );
    let env = Environment::new(&duel.game, duel.game.world());
    for limit in (300..4000).step_by(50) {
        let mut planner = planner_for(&env, &duel, limit, None);
        planner.plan_power_weapon(WeaponKind::FragGrenade);
        assert!(
            planner.simulated_ticks <= limit,
            "{} ticks for a share of {limit}",
            planner.simulated_ticks
        );
    }
}

#[test]
fn a_frag_grenade_threatens_the_whole_reach_of_its_shards() {
    let duel = armed_duel(WeaponKind::FragGrenade, 2);
    let env = Environment::new(&duel.game, duel.game.world());
    let unit = duel.subject_unit().clone();
    let grenade = launch_projectile(&unit, WeaponKind::FragGrenade, 30, 3);
    let threats = env.predicted_threats(&[grenade], MAX_SIM_TICKS);
    assert_eq!(threats.len(), 1);
    assert_eq!(threats[0].radius, SHARD_PLAN_REACH);
}

#[test]
fn every_weapon_keeps_its_best_plan() {
    let duel = armed_duel(WeaponKind::Rocket, -1);
    let env = Environment::new(&duel.game, duel.game.world());
    let mut planner = planner_for(&env, &duel, u32::MAX, None);
    for score in [60; KEPT_PER_DESTINATION] {
        planner.keep(planner.shot(WeaponKind::Rocket, Facing::Right, 0, score));
    }
    planner.keep(planner.shot(WeaponKind::Grenade, Facing::Right, 0, 10));
    planner.keep(planner.shot(WeaponKind::Grenade, Facing::Right, 5, 12));
    let (shots, _) = planner.finish();
    let grenades: Vec<i32> = shots
        .iter()
        .filter(|shot| shot.weapon == WeaponKind::Grenade)
        .map(|shot| shot.score)
        .collect();
    assert_eq!(grenades, [12]);
    assert_eq!(shots.len(), KEPT_PER_DESTINATION + 1);
}

#[test]
fn a_wounded_bot_builds_a_wall() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut duel = duel(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 250, y: 0 },
            ammo_of(&[(WeaponKind::RockWall, 2)]),
            100,
        );
        duel.weaken_subject(20);
        duel.game.drain_events();
        let shot = duel.plan(level, 1).and_then(|plan| plan.shot);
        assert_eq!(
            shot.map(|shot| shot.weapon),
            Some(WeaponKind::RockWall),
            "{level:?}"
        );
        let mut built = Vec::new();
        let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
        let turn = duel.game.turns_played();
        for _ in 0..TURN_LIMIT {
            if duel.game.turns_played() != turn {
                break;
            }
            let input = match duel.game.active_player() {
                Some(player) if player == duel.subject => bot.input(&duel.game),
                _ => TickInput::default(),
            };
            duel.game.step(&input);
            built.extend(
                duel.game
                    .drain_events()
                    .into_iter()
                    .filter_map(|event| match event {
                        GameEvent::WallBuilt { cells, .. } => Some(cells),
                        _ => None,
                    }),
            );
        }
        assert_eq!(built.len(), 1, "{level:?}");
        assert!(built[0] >= 12, "{level:?} {built:?}");
    }
}

#[test]
fn rare_weapons_survive_the_shortlist() {
    let duel = duel_with(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 250, y: 0 },
        settings(GameSettings::default().ammo, 100),
    );
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        let mut job = artillery_job(&duel.game, level).expect("a job");
        let mut unlimited = u32::MAX;
        assert!(job.advance(&duel.game, &mut unlimited));
        let weapons: Vec<WeaponKind> = job
            .finish()
            .iter()
            .filter_map(|plan| plan.shot.map(|shot| shot.weapon))
            .collect();
        for weapon in [WeaponKind::SandBomb, WeaponKind::WaterBomb] {
            assert!(weapons.contains(&weapon), "{level:?} lost {weapon:?}");
        }
    }
}

#[test]
fn a_clone_that_would_come_back_on_its_owner_is_never_fired() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(165, 140, 172, FLOOR - 1),
        Material::Rock,
    );
    fill(&mut map, IRect::new(158, 175, 164, 186), Material::Rock);
    let duel = duel(
        &map,
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 60, y: 0 },
        ammo_of(&[(WeaponKind::Clone, 1)]),
        100,
    );
    let clone = |facing| ShotPlan {
        weapon: WeaponKind::Clone,
        facing,
        aim_degrees: 0,
        power_ticks: 30,
        fuse_seconds: 3,
        target: None,
        swing: None,
        score: 0,
    };
    assert!(!shot_is_safe(&duel.game, &clone(Facing::Right)));
    assert!(shot_is_safe(&duel.game, &clone(Facing::Left)));
}

#[test]
fn future_value_prefers_living_units() {
    let duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 300, y: 0 },
        basic_ammo(),
        100,
    );
    let owner = duel.subject;
    let player = duel.game.units()[usize::from(owner)].player;
    let enemy = usize::from(1 - owner);
    let with = |index: usize, hp: i32| {
        let mut game = duel.game.clone();
        game.units[index].hp = hp;
        game.units[index].alive = hp > 0;
        game
    };
    assert_eq!(
        future_value(&duel.game, player),
        2 * (100 + 50) - (100 + 50)
    );
    let killed = with(enemy, 0);
    let grazed = with(enemy, 1);
    assert_eq!(future_value(&killed, player), 2 * (100 + 50));
    assert!(future_value(&killed, player) > future_value(&grazed, player));
    let mut traded = with(enemy, 0);
    traded.units[usize::from(owner)].hp = 0;
    traded.units[usize::from(owner)].alive = false;
    let mut barely = duel.game.clone();
    barely.units[usize::from(owner)].hp = 1;
    assert!(future_value(&traded, player) > future_value(&barely, player));
    assert!(outlook(&barely, owner, player) > outlook(&traded, owner, player));
}

#[test]
fn the_second_stage_avoids_the_first_shot() {
    let shot = |weapon, aim_degrees| ShotPlan {
        weapon,
        facing: Facing::Right,
        aim_degrees,
        power_ticks: 40,
        fuse_seconds: 3,
        target: None,
        swing: None,
        score: 20,
    };
    let plan = |shot: ShotPlan| TurnPlan {
        state: BotState::Aim,
        moves: Vec::new(),
        destination: IVec2 { x: 0, y: 0 },
        shot: Some(shot),
        score: shot.score,
    };
    let kept = |shots: &[ShotPlan]| {
        let mut plans: Vec<TurnPlan> = shots.iter().copied().map(plan).collect();
        avoid_repeat(&mut plans, shot(WeaponKind::Rocket, 10));
        plans.iter().map(|plan| plan.shot).collect::<Vec<_>>()
    };
    let same = shot(WeaponKind::Rocket, 10);
    let tilted = shot(WeaponKind::Rocket, 20);
    let grenade = shot(WeaponKind::Grenade, 10);
    assert_eq!(kept(&[same, tilted, grenade]), vec![Some(grenade)]);
    assert_eq!(kept(&[same, tilted]), vec![Some(tilted)]);
    assert_eq!(kept(&[same]), vec![None]);
}

#[test]
fn a_brawler_fights_where_a_careful_bot_retreats() {
    let mut map = flat();
    for x in 100..=149 {
        let depth = (149 - x).min(12);
        fill(
            &mut map,
            IRect::new(x, FLOOR, x, FLOOR + depth - 1),
            Material::Empty,
        );
    }
    let mut duel = duel(
        &map,
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 250, y: 0 },
        basic_ammo(),
        100,
    );
    duel.weaken_subject(20);
    let state = |personality| {
        Bot::new(duel.subject, BotLevel::Moyen, 1)
            .with_personality(personality)
            .plan_turn(&duel.game)
            .expect("a plan")
            .state
    };
    assert_eq!(state(Personality::Prudent), BotState::Retreat);
    assert_eq!(state(Personality::Artilleur), BotState::Retreat);
    assert_ne!(state(Personality::Fonceur), BotState::Retreat);
}

fn walls_offered(planner: &mut Planner) -> usize {
    planner.candidates.clear();
    planner.plan_wall(WeaponKind::RockWall);
    planner.candidates.len()
}

#[test]
fn a_wall_is_refused_without_reason() {
    let duel = armed_duel(WeaponKind::RockWall, 2);
    let mut terrain = duel.game.world().clone();
    terrain.clear_bodies();
    let env = Environment::new(&duel.game, &terrain);
    let mut planner = planner_for(&env, &duel, u32::MAX, None);
    arranged(&mut planner, (40, FLOOR), (160, FLOOR));
    assert_eq!(walls_offered(&mut planner), 1);
    arranged(&mut planner, (40, FLOOR), (72, FLOOR));
    assert_eq!(walls_offered(&mut planner), 0, "too close");
    arranged(&mut planner, (40, FLOOR), (160, FLOOR));
    planner.stagnation = 1;
    assert_eq!(walls_offered(&mut planner), 0, "healthy and idle");
    planner.shooter.hp = 20;
    assert_eq!(walls_offered(&mut planner), 1, "wounded");
    let mut blocked = flat();
    fill(
        &mut blocked,
        IRect::new(100, 120, 110, FLOOR - 1),
        Material::Rock,
    );
    let env = Environment::new(&duel.game, &blocked);
    let mut planner = planner_for(&env, &duel, u32::MAX, None);
    arranged(&mut planner, (40, FLOOR), (160, FLOOR));
    assert_eq!(walls_offered(&mut planner), 0, "out of sight");
}

#[test]
fn the_clone_planner_rejects_a_returning_clone() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(158, 100, 164, FLOOR - 1),
        Material::Rock,
    );
    let duel = duel(
        &map,
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 168, y: 0 },
        ammo_of(&[(WeaponKind::Clone, 1)]),
        100,
    );
    let env = Environment::new(&duel.game, duel.game.world());
    let mut planner = planner_for(&env, &duel, u32::MAX, None);
    let enemy = planner.enemies().next().expect("an enemy").center();
    let reach = WeaponKind::Clone.spec().radius + EXPLOSION_FALLOFF_MARGIN;
    let path = planner.clone_path(Facing::Right, CLONE_MAX_TICKS);
    assert!(
        path.iter().any(|&at| distance(at, enemy) < reach),
        "{enemy:?}"
    );
    planner.plan_clone(WeaponKind::Clone);
    assert_eq!(planner.candidates, []);
}

#[test]
fn a_winning_future_beats_survival() {
    let duel = armed_duel(WeaponKind::Rocket, -1);
    let owner = duel.game.active_unit().expect("active unit");
    let player = duel.game.units()[usize::from(owner)].player;
    let kill = |game: &mut Game, index: usize| {
        game.units[index].hp = 0;
        game.units[index].alive = false;
    };
    let mut won = duel.game.clone();
    kill(&mut won, usize::from(owner));
    for index in 0..won.units.len() {
        if won.units[index].player != player {
            kill(&mut won, index);
        }
    }
    assert!(outlook(&won, owner, player) > outlook(&duel.game, owner, player));
    let mut drawn = won.clone();
    for index in 0..drawn.units.len() {
        kill(&mut drawn, index);
    }
    assert!(outlook(&duel.game, owner, player) > outlook(&drawn, owner, player));
}

#[test]
fn a_new_round_resets_the_bot() {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 270, y: 0 },
        basic_ammo(),
        100,
    );
    let mut bot = Bot::new(duel.subject, BotLevel::Moyen, 1);
    for _ in 0..TURN_LIMIT {
        if bot.state() == BotState::Fire {
            break;
        }
        let input = bot.input(&duel.game);
        duel.game.step(&input);
    }
    assert_eq!(bot.state(), BotState::Fire);
    assert!(bot.planning_progress().0);
    assert!(bot.awaits_a_result());
    let mut fresh = duel.game.clone();
    fresh.round += 1;
    fresh.phase = Phase::Action;
    bot.input(&fresh);
    assert_eq!(bot.state(), BotState::Assess);
    assert!(!bot.planning_progress().0);
    assert!(!bot.awaits_a_result());
}

fn wall_in_and_lift(game: &mut Game, lift: i32) {
    let id = usize::from(game.active_unit().expect("active unit"));
    let sign = game.units[id].facing.sign();
    let rect = game.units[id].rect();
    let center = game.units[id].center();
    let near = center.x + sign * (UNIT_WIDTH / 2 + 2);
    let far = near + sign * 6;
    fill(
        game.world_mut(),
        IRect::new(
            near.min(far),
            rect.min_y - 30,
            near.max(far),
            rect.max_y - lift,
        ),
        Material::Rock,
    );
    fill(
        game.world_mut(),
        IRect::new(rect.min_x, rect.max_y - lift + 1, rect.max_x, rect.max_y),
        Material::Rock,
    );
    game.units[id].pos.y -= Fx::from_int(lift);
}

#[test]
fn a_lifted_bot_checks_its_shot_again() {
    for level in LEVELS {
        for seed in SEEDS {
            let mut duel = duel(
                &flat(),
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 290, y: 0 },
                ammo_of(&[(WeaponKind::Rocket, -1), (WeaponKind::Fist, -1)]),
                100,
            );
            let subject = duel.subject;
            let before = duel.hp(subject);
            let mut bot = Bot::new(subject, level, seed).with_personality(Personality::Artilleur);
            let turn = duel.game.turns_played();
            let mut lifted = false;
            for _ in 0..TURN_LIMIT {
                if duel.game.turns_played() != turn || duel.game.phase() == Phase::MatchOver {
                    break;
                }
                if !lifted && duel.game.charging() {
                    wall_in_and_lift(&mut duel.game, 3);
                    lifted = true;
                }
                let input = match duel.game.active_player() {
                    Some(player) if player == subject => bot.input(&duel.game),
                    _ => TickInput::default(),
                };
                duel.game.step(&input);
            }
            assert!(lifted, "{level:?} {seed} never charged");
            assert_eq!(duel.hp(subject), before, "{level:?} {seed}");
        }
    }
}

struct Salvo {
    before: usize,
    during: usize,
    after: usize,
    lost: i32,
    ended: bool,
}

fn play_blocked_salvo(first: usize, blocked_ticks: u32) -> Salvo {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 290, y: 0 },
        ammo_of(&[(WeaponKind::Rifle, -1)]),
        200,
    );
    let subject = duel.subject;
    let start = duel.hp(subject);
    let mut bot = Bot::new(subject, BotLevel::Fort, 1).with_personality(Personality::Artilleur);
    let turn = duel.game.turns_played();
    let mut salvo = Salvo {
        before: 0,
        during: 0,
        after: 0,
        lost: 0,
        ended: false,
    };
    let mut clear_world = None;
    let mut waited = 0;
    duel.game.drain_events();
    for _ in 0..TURN_LIMIT {
        if duel.game.turns_played() != turn {
            salvo.ended = true;
            break;
        }
        let ready = bot.state() == BotState::Aim || bot.state() == BotState::Fire;
        if waited == 0 && salvo.before == first && ready {
            clear_world = Some(duel.game.world.clone());
            let unit = &duel.game.units[usize::from(duel.game.active_unit().expect("active"))];
            let rect = unit.rect();
            let near = unit.center().x + unit.facing.sign() * (UNIT_WIDTH / 2 + 2);
            let wall = IRect::new(near, rect.min_y - 8, near + 1, rect.max_y);
            fill(duel.game.world_mut(), wall, Material::Rock);
            waited = 1;
        }
        let blocked = clear_world.is_some();
        let input = match duel.game.active_player() {
            Some(player) if player == subject => bot.input(&duel.game),
            _ => TickInput::default(),
        };
        duel.game.step(&input);
        let shots = duel
            .game
            .drain_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::WeaponFired { .. }))
            .count();
        if blocked {
            salvo.during += shots;
        } else if waited == 0 {
            salvo.before += shots;
        } else {
            salvo.after += shots;
        }
        if blocked {
            waited += 1;
        }
        if waited > blocked_ticks
            && let Some(world) = clear_world.take()
        {
            duel.game.world = world;
        }
    }
    salvo.lost = start - duel.hp(subject);
    salvo
}

#[test]
fn a_salvo_waits_for_debris_to_clear() {
    let shots = usize::from(WeaponKind::Rifle.spec().shots);
    let cleared = play_blocked_salvo(1, SALVO_PATIENCE_TICKS / 2);
    assert_eq!(cleared.before, 1);
    assert_eq!(cleared.during, 0);
    assert_eq!(cleared.after, shots - 1);
    assert_eq!(cleared.lost, 0);
    assert!(cleared.ended);
}

#[test]
fn a_salvo_that_stays_blocked_ends_the_turn() {
    let blocked = play_blocked_salvo(1, TURN_LIMIT);
    assert_eq!(blocked.before, 1);
    assert_eq!(blocked.during, 0);
    assert_eq!(blocked.lost, 0);
    assert!(blocked.ended);
}

#[test]
fn a_salvo_blocked_before_its_first_shot_is_not_fired() {
    let blocked = play_blocked_salvo(0, TURN_LIMIT);
    assert_eq!(blocked.before, 0);
    assert_eq!(blocked.lost, 0);
    assert!(blocked.ended);
}

#[test]
fn a_bot_that_never_lands_still_ends_its_turn() {
    for level in LEVELS {
        let mut duel = duel(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 290, y: 0 },
            basic_ammo(),
            100,
        );
        let subject = duel.subject;
        let mut bot = Bot::new(subject, level, 1).with_personality(Personality::Artilleur);
        let turn = duel.game.turns_played();
        let id = usize::from(duel.game.active_unit().expect("active unit"));
        let mut fired = false;
        for _ in 0..TURN_LIMIT {
            if duel.game.turns_played() != turn || duel.game.phase() == Phase::MatchOver {
                break;
            }
            if duel.game.phase() == Phase::Action {
                duel.game.units[id].motion = Motion::Airborne;
            }
            let input = bot.input(&duel.game);
            duel.game.step(&input);
            fired |= duel
                .game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::WeaponFired { .. }));
        }
        assert_ne!(duel.game.turns_played(), turn, "{level:?}");
        assert!(fired, "{level:?}");
    }
}

fn roomy_duel(ammo: [i8; WeaponKind::COUNT], gap: i32) -> Duel {
    duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 150 + gap, y: 0 },
        ammo,
        200,
    )
}

#[test]
fn a_bot_gets_tired_of_the_same_weapon() {
    let ammo = ammo_of(&[(WeaponKind::Rocket, -1), (WeaponKind::Grenade, -1)]);
    let duel = roomy_duel(ammo, 130);
    let chosen = |recent: &[WeaponKind]| {
        let mut brains = crate::brain::Brains::shipped().as_ref().clone();
        brains.moyen.tuning.expects_noise = false;
        let mut bot = Bot::new(duel.subject, BotLevel::Moyen, 1)
            .with_personality(Personality::Prudent)
            .with_brains(std::sync::Arc::new(brains));
        for &weapon in recent {
            bot.remember_shot(weapon);
        }
        bot.plan_turn(&duel.game)
            .and_then(|plan| plan.shot)
            .map(|shot| shot.weapon)
    };
    assert_eq!(chosen(&[]), Some(WeaponKind::Rocket));
    assert_eq!(chosen(&[WeaponKind::Rocket; 3]), Some(WeaponKind::Grenade));
    assert_eq!(
        chosen(&[
            WeaponKind::Rocket,
            WeaponKind::Rocket,
            WeaponKind::Grenade,
            WeaponKind::Grenade,
            WeaponKind::Grenade,
            WeaponKind::Grenade,
        ]),
        Some(WeaponKind::Rocket)
    );
}

#[test]
fn a_short_budget_still_finds_a_grenade_throw() {
    for gap in [90, 130, 170] {
        let duel = roomy_duel(ammo_of(&[(WeaponKind::Grenade, -1)]), gap);
        let mut terrain = duel.game.world().clone();
        terrain.clear_bodies();
        let env = Environment::new(&duel.game, &terrain);
        let mut planner = planner_for(&env, &duel, 2_000, None);
        planner.collect(true);
        let (shots, _) = planner.finish();
        assert!(shots.iter().any(|shot| shot.score > 0), "{gap}");
    }
}

#[test]
fn a_tired_bot_still_takes_the_kill() {
    let ammo = ammo_of(&[(WeaponKind::Rocket, -1), (WeaponKind::Grenade, -1)]);
    let mut duel = roomy_duel(ammo, 130);
    let subject = duel.subject;
    for unit in duel.game.units.iter_mut().filter(|u| u.player != subject) {
        unit.hp = 30;
    }
    let mut bot = Bot::new(subject, BotLevel::Moyen, 1).with_personality(Personality::Prudent);
    for _ in 0..4 {
        bot.remember_shot(WeaponKind::Rocket);
    }
    let shot = bot.plan_turn(&duel.game).and_then(|plan| plan.shot);
    assert_eq!(shot.map(|shot| shot.weapon), Some(WeaponKind::Rocket));
}

#[test]
fn an_airstrike_is_judged_with_the_wind() {
    for wind in [-WIND_MAX, WIND_MAX] {
        let mut duel = roomy_duel(ammo_of(&[(WeaponKind::Airstrike, 1)]), 200);
        duel.game.wind = wind;
        let target = IVec2 {
            x: 250,
            y: FLOOR - 4,
        };
        let mut terrain = duel.game.world().clone();
        terrain.clear_bodies();
        let env = Environment::new(&duel.game, &terrain);
        let mut planner = planner_for(&env, &duel, u32::MAX, None);
        planner.wind = wind;
        let mut planned: Vec<i32> = planner
            .missile_blasts(WeaponKind::Airstrike, target.x)
            .iter()
            .map(|blast| blast.at.x)
            .collect();
        planned.sort_unstable();
        for command in [
            Command::SelectWeapon(WeaponKind::Airstrike),
            Command::SetTarget(target),
        ] {
            duel.game.step(&TickInput {
                commands: vec![command],
                ..TickInput::default()
            });
        }
        duel.game.step(&TickInput {
            buttons: crate::input::Buttons::FIRE,
            ..TickInput::default()
        });
        duel.game.drain_events();
        let mut landed = Vec::new();
        for _ in 0..PHASE_LIMIT {
            duel.game.step(&TickInput::default());
            for event in duel.game.drain_events() {
                if let GameEvent::Explosion { x, .. } = event {
                    landed.push(x);
                }
            }
        }
        landed.sort_unstable();
        assert_eq!(planned, landed, "{wind}");
    }
}

struct Embers {
    deaths: Vec<u8>,
    fired: bool,
    lost: i32,
}

fn set_alight(game: &mut Game, unit: usize, hp: i32) {
    game.units[unit].hp = hp;
    game.units[unit].burning_ticks = BURN_TICKS;
}

fn play_alight(duel: &mut Duel, level: BotLevel, watched: usize) -> Embers {
    let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
    let turn = duel.game.turns_played();
    let start = duel.game.units[watched].hp;
    let mut embers = Embers {
        deaths: Vec::new(),
        fired: false,
        lost: 0,
    };
    let mut after = 0;
    duel.game.drain_events();
    for _ in 0..TURN_LIMIT {
        if duel.game.turns_played() != turn || duel.game.phase() == Phase::RoundOver {
            after += 1;
            if after > 2 * BURN_TICKS {
                break;
            }
        }
        let input = match duel.game.active_player() {
            Some(player) if player == duel.subject && after == 0 => bot.input(&duel.game),
            _ => TickInput::default(),
        };
        duel.game.step(&input);
        for event in duel.game.drain_events() {
            match event {
                GameEvent::UnitDied { unit, .. } => embers.deaths.push(unit),
                GameEvent::WeaponFired { .. } => embers.fired = true,
                _ => {}
            }
        }
    }
    embers.lost = start - duel.game.units[watched].hp;
    embers
}

fn rocket_only() -> [i8; WeaponKind::COUNT] {
    ammo_of(&[(WeaponKind::Rocket, -1)])
}

fn squad_duel(mate_gap: i32) -> (Duel, usize) {
    let mut game_settings = settings(rocket_only(), 100);
    game_settings.units_per_player = 2;
    let build = |spawns: &[IVec2]| {
        let mut game = Game::with_spawns(game_settings.clone(), 2, &flat(), 1, spawns);
        to_action(&mut game);
        game
    };
    let probe: Vec<IVec2> = [60, 140, 300, 420]
        .iter()
        .map(|&x| IVec2 { x, y: 0 })
        .collect();
    let game = build(&probe);
    let shooter = usize::from(game.active_unit().expect("active unit"));
    let player = active(&game);
    let mate = game
        .units()
        .iter()
        .position(|unit| unit.player == player && usize::from(unit.id) != shooter)
        .expect("a mate");
    let mut foe = 0;
    let spawns: Vec<IVec2> = game
        .units()
        .iter()
        .enumerate()
        .map(|(index, unit)| {
            let x = if index == shooter {
                100
            } else if unit.player == player {
                260 - mate_gap
            } else {
                foe += 1;
                if foe == 1 { 260 } else { 440 }
            };
            IVec2 { x, y: 0 }
        })
        .collect();
    let duel = Duel {
        game: build(&spawns),
        subject: player,
    };
    (duel, mate)
}

#[test]
fn a_burning_bot_is_not_finished_off_by_its_own_shot() {
    for level in LEVELS {
        for gap in 12..=24 {
            let mut duel = duel(
                &flat(),
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 150 + gap, y: 0 },
                rocket_only(),
                100,
            );
            let shooter = usize::from(duel.game.active_unit().expect("active unit"));
            set_alight(&mut duel.game, shooter, 9);
            let embers = play_alight(&mut duel, level, shooter);
            assert!(embers.deaths.is_empty(), "{level:?} {gap}");
        }
    }
}

#[test]
fn a_burning_teammate_is_not_finished_off() {
    for level in LEVELS {
        for mate_gap in 11..=16 {
            let (mut duel, mate) = squad_duel(mate_gap);
            set_alight(&mut duel.game, mate, 9);
            let mate_id = duel.game.units[mate].id;
            let embers = play_alight(&mut duel, level, mate);
            assert!(!embers.deaths.contains(&mate_id), "{level:?} {mate_gap}");
        }
    }
}

#[test]
fn a_healthy_teammate_may_be_grazed() {
    let grazed = (11..=16).any(|mate_gap| {
        let (mut duel, mate) = squad_duel(mate_gap);
        let embers = play_alight(&mut duel, BotLevel::Fort, mate);
        embers.fired && embers.lost > 0
    });
    assert!(grazed);
}

fn lob(weapon: WeaponKind, aim_degrees: i32, power_ticks: u32) -> ShotPlan {
    ShotPlan {
        weapon,
        facing: Facing::Right,
        aim_degrees,
        power_ticks,
        fuse_seconds: 3,
        target: None,
        swing: None,
        score: 1,
    }
}

fn aimed(game: &Game, shot: &ShotPlan) -> Game {
    let mut aimed = game.clone();
    let shooter = usize::from(aimed.active_unit().expect("active unit"));
    aimed.units[shooter].facing = shot.facing;
    aimed.units[shooter].aim_degrees = shot.aim_degrees;
    aimed.step(&TickInput {
        commands: vec![Command::SelectWeapon(shot.weapon)],
        ..TickInput::default()
    });
    aimed
}

fn judged_suicidal(duel: &Duel, shot: ShotPlan) -> bool {
    Bot::new(duel.subject, BotLevel::Fort, 1).suicidal(&aimed(&duel.game, &shot), &shot)
}

#[test]
fn a_shot_is_judged_with_its_shards_on_the_blasted_ground() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(158, FLOOR - 14, 160, FLOOR - 1),
        Material::Dirt,
    );
    let mut duel = duel(
        &map,
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 260, y: 0 },
        ammo_of(&[(WeaponKind::FragGrenade, 2)]),
        100,
    );
    let shooter = usize::from(duel.game.active_unit().expect("active unit"));
    duel.game.units[shooter].hp = 3;
    let shot = lob(WeaponKind::FragGrenade, 75, 25);
    assert!(shot_is_safe(&aimed(&duel.game, &shot), &shot));
    assert!(judged_suicidal(&duel, shot));
    let away = ShotPlan {
        facing: Facing::Left,
        ..lob(WeaponKind::FragGrenade, 45, 90)
    };
    assert!(!judged_suicidal(&duel, away));
}

#[test]
fn a_doomed_unit_may_shoot_but_not_finish_itself() {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 280, y: 0 },
        rocket_only(),
        100,
    );
    let shooter = usize::from(duel.game.active_unit().expect("active unit"));
    set_alight(&mut duel.game, shooter, 2);
    assert!(!judged_suicidal(&duel, lob(WeaponKind::Rocket, 45, 60)));
    assert!(judged_suicidal(&duel, lob(WeaponKind::Rocket, -30, 10)));
}

#[test]
fn a_bot_turned_around_while_charging_does_not_let_the_shot_go() {
    for level in LEVELS {
        let mut duel = duel(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 280, y: 0 },
            rocket_only(),
            100,
        );
        let shooter = usize::from(duel.game.active_unit().expect("active unit"));
        let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
        for _ in 0..TURN_LIMIT {
            if duel.game.charging() {
                break;
            }
            let input = bot.input(&duel.game);
            duel.game.step(&input);
        }
        assert!(duel.game.charging(), "{level:?}");
        duel.game.units[shooter].facing = match duel.game.units[shooter].facing {
            Facing::Right => Facing::Left,
            Facing::Left => Facing::Right,
        };
        duel.game.drain_events();
        let input = bot.input(&duel.game);
        duel.game.step(&input);
        let released = duel
            .game
            .drain_events()
            .iter()
            .any(|event| matches!(event, GameEvent::WeaponFired { .. }));
        assert!(!released, "{level:?}");
    }
}

#[test]
fn a_bot_short_of_time_never_finishes_its_forecast_in_one_call() {
    for level in LEVELS {
        for left in (20..=200).step_by(6) {
            let mut duel = duel(
                &flat(),
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 280, y: 0 },
                rocket_only(),
                100,
            );
            let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
            let mut most = 0;
            let mut capped = false;
            let turn = duel.game.turns_played();
            for _ in 0..TURN_LIMIT {
                if duel.game.turns_played() != turn {
                    break;
                }
                if !capped && bot.state() == BotState::Aim {
                    capped = true;
                    duel.game.phase_elapsed = duel.game.phase_limit.saturating_sub(left);
                }
                let input = bot.input(&duel.game);
                most = most.max(bot.forecast_steps());
                duel.game.step(&input);
            }
            assert!(most <= FORECAST_STEPS_PER_TICK, "{level:?} {left} {most}");
        }
    }
}

#[test]
fn an_unfinished_forecast_waits_longer_while_the_turn_allows() {
    assert_eq!(extended_delay(30, 1_000), Some(60));
    assert_eq!(extended_delay(120, 1_000), Some(FORECAST_MAX_DELAY_TICKS));
    assert_eq!(extended_delay(FORECAST_MAX_DELAY_TICKS, 1_000), None);
    assert_eq!(extended_delay(30, 40), Some(40));
    assert_eq!(extended_delay(30, 30), None);
}

#[test]
fn the_longest_wait_holds_the_longest_forecast() {
    const { assert!(FORECAST_MAX_DELAY_TICKS * FORECAST_STEPS_PER_TICK >= 2 * FORECAST_MAX_TICKS) }
}

const STUCK_TURN_TICKS: u32 = 600;

struct Turning {
    action_ticks: u32,
    longest_stale: u32,
    fired: bool,
}

fn play_turning(
    duel: &mut Duel,
    level: BotLevel,
    mut meddle: impl FnMut(&mut Game, &Bot),
) -> Turning {
    let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
    let turn = duel.game.turns_played();
    let shooter = usize::from(duel.game.active_unit().expect("active unit"));
    let mut turning = Turning {
        action_ticks: 0,
        longest_stale: 0,
        fired: false,
    };
    let mut stale = 0;
    for _ in 0..TURN_LIMIT {
        if duel.game.turns_played() != turn || duel.game.phase() == Phase::RoundOver {
            break;
        }
        meddle(&mut duel.game, &bot);
        let acting = duel.game.phase() == Phase::Action;
        let input = bot.input(&duel.game);
        let before = (
            duel.game.units[shooter].facing,
            duel.game.units[shooter].pos,
        );
        duel.game.step(&input);
        let against = match before.0 {
            Facing::Right => crate::input::Buttons::LEFT,
            Facing::Left => crate::input::Buttons::RIGHT,
        };
        let after = (
            duel.game.units[shooter].facing,
            duel.game.units[shooter].pos,
        );
        stale = if acting && input.buttons == against && before == after {
            stale + 1
        } else {
            0
        };
        turning.longest_stale = turning.longest_stale.max(stale);
        turning.action_ticks += u32::from(acting);
        turning.fired |= duel
            .game
            .drain_events()
            .iter()
            .any(|event| matches!(event, GameEvent::WeaponFired { .. }));
    }
    turning
}

fn behind_duel() -> Duel {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 280, y: 0 },
        IVec2 { x: 150, y: 0 },
        rocket_only(),
        100,
    );
    let shooter = usize::from(duel.game.active_unit().expect("active unit"));
    duel.game.units[shooter].facing = Facing::Right;
    duel
}

fn shore_duel() -> Duel {
    let left = 150;
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(left + 2, FLOOR, left + 4, FLOOR + 3),
        Material::Water,
    );
    fill(
        &mut map,
        IRect::new(left + 5, FLOOR - 2, left + 5, FLOOR - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(left - 1, FLOOR - 4, left - 1, FLOOR - 1),
        Material::Rock,
    );
    fill(
        &mut map,
        IRect::new(
            left - 1,
            FLOOR - UNIT_HEIGHT - 1,
            left + 4,
            FLOOR - UNIT_HEIGHT - 1,
        ),
        Material::Rock,
    );
    let mut duel = duel(
        &map,
        IVec2 { x: 60, y: 0 },
        IVec2 { x: 300, y: 0 },
        rocket_only(),
        100,
    );
    let shooter = usize::from(duel.game.active_unit().expect("active unit"));
    duel.game.units[shooter].pos = FxVec2::from_ints(left, FLOOR - UNIT_HEIGHT);
    duel.game.units[shooter].facing = Facing::Left;
    duel
}

fn current_duel() -> Duel {
    let mut map = flat();
    for y in FLOOR - 40..HEIGHT {
        for x in 0..48 {
            map.place(x, y, Material::Water);
        }
    }
    let mut game_settings = settings(rocket_only(), 100);
    game_settings.terrain = TerrainMode::Generated;
    let mut duel = duel_with(
        &map,
        IVec2 { x: 200, y: 0 },
        IVec2 { x: 280, y: 0 },
        game_settings,
    );
    let shooter = usize::from(duel.game.active_unit().expect("active unit"));
    duel.game.units[shooter].pos = FxVec2::from_ints(10, FLOOR - 40);
    duel.game.units[shooter].facing = Facing::Left;
    duel
}

#[test]
fn a_burning_bot_does_not_keep_turning_toward_the_enemy_behind_it() {
    for level in LEVELS {
        let mut duel = behind_duel();
        let shooter = usize::from(duel.game.active_unit().expect("active unit"));
        let turning = play_turning(&mut duel, level, |game, _| {
            game.units[shooter].burning_ticks = BURN_TICKS;
        });
        assert!(turning.longest_stale <= TURN_PATIENCE_TICKS, "{level:?}");
        assert!(turning.action_ticks < STUCK_TURN_TICKS, "{level:?}");
    }
}

#[test]
fn a_bot_held_by_a_shore_does_not_keep_turning() {
    for level in LEVELS {
        let turning = play_turning(&mut shore_duel(), level, |_, _| {});
        assert!(turning.longest_stale <= TURN_PATIENCE_TICKS, "{level:?}");
        assert!(turning.action_ticks < STUCK_TURN_TICKS, "{level:?}");
    }
}

#[test]
fn a_bot_in_the_current_does_not_keep_turning() {
    for level in LEVELS {
        let turning = play_turning(&mut current_duel(), level, |_, _| {});
        assert!(turning.longest_stale <= TURN_PATIENCE_TICKS, "{level:?}");
        assert!(turning.action_ticks < STUCK_TURN_TICKS, "{level:?}");
    }
}

#[test]
fn a_turn_that_stops_working_is_given_up_on() {
    for level in LEVELS {
        let mut duel = behind_duel();
        let shooter = usize::from(duel.game.active_unit().expect("active unit"));
        let turning = play_turning(&mut duel, level, |game, bot| {
            if bot.state() == BotState::Aim {
                game.units[shooter].burning_ticks = BURN_TICKS;
                game.units[shooter].facing = Facing::Right;
            }
        });
        assert!(turning.longest_stale <= TURN_PATIENCE_TICKS, "{level:?}");
        assert!(turning.action_ticks < STUCK_TURN_TICKS, "{level:?}");
    }
}

#[test]
fn a_fresh_bot_cancels_a_charge_it_did_not_start() {
    for level in LEVELS {
        let mut duel = behind_duel();
        duel.game.step(&TickInput {
            buttons: crate::input::Buttons::FIRE,
            ..TickInput::default()
        });
        assert!(duel.game.charging());
        duel.game.drain_events();
        let mut bot = Bot::new(duel.subject, level, 1);
        let input = bot.input(&duel.game);
        duel.game.step(&input);
        assert!(!duel.game.charging(), "{level:?}");
        assert!(
            !duel
                .game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::WeaponFired { .. })),
            "{level:?}"
        );
    }
}

#[test]
fn a_fresh_bot_lets_go_of_a_rope_it_did_not_throw() {
    for level in LEVELS {
        let mut duel = duel(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 280, y: 0 },
            ammo_of(&[(WeaponKind::Grapple, -1), (WeaponKind::Rocket, -1)]),
            100,
        );
        fill(
            duel.game.world_mut(),
            IRect::new(100, 120, 200, 124),
            Material::Rock,
        );
        let shooter = usize::from(duel.game.active_unit().expect("active unit"));
        duel.game.units[shooter].aim_degrees = 90;
        duel.game.step(&TickInput {
            commands: vec![Command::SelectWeapon(WeaponKind::Grapple)],
            ..TickInput::default()
        });
        duel.game.step(&TickInput {
            buttons: crate::input::Buttons::FIRE,
            ..TickInput::default()
        });
        for _ in 0..60 {
            duel.game.step(&TickInput::default());
        }
        assert!(duel.game.rope().is_some());
        let mut bot = Bot::new(duel.subject, level, 1);
        for _ in 0..3 {
            let input = bot.input(&duel.game);
            duel.game.step(&input);
        }
        assert!(duel.game.rope().is_none(), "{level:?}");
    }
}

#[test]
fn a_banned_shot_leaves_room_for_another() {
    let duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 260, y: 0 },
        ammo_of(&[(WeaponKind::Rocket, -1), (WeaponKind::Grenade, 3)]),
        100,
    );
    let world = duel.game.world().clone();
    let env = Environment::new(&duel.game, &world);
    let mut planner = planner_for(&env, &duel, 100_000, None);
    planner.banned[WeaponKind::Rocket.index()][Facing::Right as usize] = true;
    planner.collect(true);
    let (shots, _) = planner.finish();
    assert!(shots.iter().any(|shot| shot.weapon == WeaponKind::Grenade));
    assert!(
        shots
            .iter()
            .all(|shot| shot.weapon != WeaponKind::Rocket || shot.facing != Facing::Right)
    );
}

#[test]
fn posture_forgets_the_rivals_that_are_out() {
    let mut duel = duel(
        &flat(),
        IVec2 { x: 150, y: 0 },
        IVec2 { x: 260, y: 0 },
        rocket_only(),
        100,
    );
    let rival = duel
        .game
        .units()
        .iter()
        .position(|unit| unit.player != duel.subject)
        .expect("a rival");
    let fired = GameEvent::WeaponFired {
        unit: duel.game.units()[rival].id,
        weapon: WeaponKind::Rifle,
    };
    let mut memory = Memory::default();
    memory.observe(
        duel.subject,
        &[fired.clone(), fired.clone(), fired],
        &duel.game,
    );
    assert!(memory.posture(0, &duel.game).sight_cover > 0);
    duel.game.units[rival].alive = false;
    assert_eq!(memory.posture(0, &duel.game).sight_cover, 0);
}

#[test]
fn a_wounded_bot_digs_in_rather_than_trade_a_shot() {
    for (hp, expected) in [(100, WeaponKind::Rocket), (5, WeaponKind::Drill)] {
        let mut duel = duel(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 280, y: 0 },
            ammo_of(&[(WeaponKind::Drill, -1), (WeaponKind::Rocket, -1)]),
            100,
        );
        let shooter = usize::from(duel.game.active_unit().expect("active unit"));
        duel.game.units[shooter].hp = hp;
        for level in [BotLevel::Moyen, BotLevel::Fort] {
            let mut bot = Bot::new(duel.subject, level, 1).with_personality(Personality::Artilleur);
            let plan = bot.plan_turn(&duel.game).expect("a plan");
            assert_eq!(
                plan.shot.map(|shot| shot.weapon),
                Some(expected),
                "{level:?} {hp}"
            );
        }
    }
}

const VAULTS: [i32; 2] = [130, 330];
const VAULT_COLUMNS: i32 = 20;

fn vaults() -> World {
    let mut map = World::new(WIDTH, HEIGHT, 11);
    fill(
        &mut map,
        IRect::new(0, 60, WIDTH - 1, HEIGHT - 1),
        Material::Rock,
    );
    for left in VAULTS {
        let hollow = IRect::new(left, FLOOR - 20, left + VAULT_COLUMNS - 1, FLOOR - 1);
        fill(&mut map, hollow, Material::Empty);
    }
    map
}

fn entombed(map: &World, ammo: [i8; WeaponKind::COUNT]) -> Game {
    let endless = GameSettings {
        sudden_death_turn: None,
        ..settings(ammo, 100)
    };
    let columns = VAULTS.map(|left| left + VAULT_COLUMNS / 2);
    let spawns = columns.map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(endless, 2, map, 1, &spawns);
    to_action(&mut game);
    for (unit, x) in game.units.iter_mut().zip(columns) {
        unit.pos = FxVec2::from_ints(x, FLOOR - UNIT_HEIGHT);
    }
    game
}

#[test]
fn bots_sealed_in_distant_caves_tunnel_until_they_hit_each_other() {
    let ammo = ammo_of(&[(WeaponKind::Rifle, -1), (WeaponKind::Drill, -1)]);
    for level in LEVELS {
        let mut game = entombed(&vaults(), ammo);
        let mut bots = [0, 1].map(|seat| {
            Bot::new(seat, level, u64::from(seat) + 1).with_personality(Personality::Artilleur)
        });
        let unhurt = |game: &Game| game.units().iter().all(|unit| unit.hp == 100);
        while unhurt(&game) {
            assert!(game.turns_played() < 20, "{level:?} never met its enemy");
            let input = match game.active_player() {
                Some(player) => bots[usize::from(player)].input(&game),
                None => TickInput::default(),
            };
            game.step(&input);
        }
    }
}

#[test]
fn a_tunnel_goes_around_lava() {
    let mut map = vaults();
    let game = entombed(&map, basic_ammo());
    let digger = &game.units()[0];
    let heading = |map: &World| {
        let mut environment = Environment::new(&game, map);
        environment.player = digger.player;
        environment.tunnel_heading(digger)
    };
    assert_eq!(heading(&map), Some((1, 0)));
    let right = VAULTS[0] + VAULT_COLUMNS;
    fill(
        &mut map,
        IRect::new(right - 3, FLOOR - 14, right + 20, FLOOR - 4),
        Material::Lava,
    );
    assert_eq!(heading(&map), Some((0, 1)));
    fill(
        &mut map,
        IRect::new(VAULTS[0], FLOOR + 2, right, FLOOR + 8),
        Material::Lava,
    );
    assert_eq!(heading(&map), Some((0, -1)));
}

fn bubble_duel(subject_hp: i32, enemy_hp: i32) -> Duel {
    let ammo = ammo_of(&[(WeaponKind::Rifle, -1), (WeaponKind::Bubble, 1)]);
    let mut duel = duel(
        &flat(),
        IVec2 { x: 100, y: 0 },
        IVec2 { x: 320, y: 0 },
        ammo,
        100,
    );
    let subject = duel.subject;
    for unit in &mut duel.game.units {
        unit.hp = if unit.player == subject {
            subject_hp
        } else {
            enemy_hp
        };
    }
    duel
}

fn planned_weapon(duel: &Duel, level: BotLevel) -> Option<WeaponKind> {
    duel.plan(level, 1)
        .and_then(|plan| plan.shot)
        .map(|shot| shot.weapon)
}

#[test]
fn a_wounded_bot_takes_cover_under_its_bubble() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        assert_eq!(
            planned_weapon(&bubble_duel(45, 100), level),
            Some(WeaponKind::Bubble),
            "{level:?}"
        );
        assert_eq!(
            planned_weapon(&bubble_duel(46, 100), level),
            Some(WeaponKind::Rifle),
            "{level:?}"
        );
    }
}

#[test]
fn a_bot_prefers_the_kill_to_the_bubble() {
    for level in [BotLevel::Moyen, BotLevel::Fort] {
        assert_eq!(
            planned_weapon(&bubble_duel(30, 10), level),
            Some(WeaponKind::Rifle),
            "{level:?}"
        );
    }
}

#[test]
fn a_weak_bot_never_raises_a_bubble() {
    assert_ne!(
        planned_weapon(&bubble_duel(30, 100), BotLevel::Faible),
        Some(WeaponKind::Bubble)
    );
}

#[test]
fn a_bot_watched_by_two_enemies_raises_its_bubble() {
    let ammo = ammo_of(&[(WeaponKind::Bubble, 1)]);
    let armed = GameSettings {
        units_per_player: 2,
        ..settings(ammo, 100)
    };
    let spawns = [60, 100, 300, 340].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(armed, 2, &flat(), 1, &spawns);
    to_action(&mut game);
    let subject = active(&game);
    let plan = Bot::new(subject, BotLevel::Fort, 1).plan_turn(&game);
    assert_eq!(
        plan.and_then(|plan| plan.shot).map(|shot| shot.weapon),
        Some(WeaponKind::Bubble)
    );
}

const LONGEST_STEP: u32 = 1_500;

fn varied_games() -> Vec<Game> {
    let mut games = Vec::new();
    for seed in SEEDS {
        for sudden_death_turn in [None, Some(1)] {
            let settings = GameSettings {
                map_size: MapSize::Small,
                terrain: TerrainMode::Generated,
                vehicles: true,
                sudden_death_turn,
                ammo: [3; WeaponKind::COUNT],
                ..GameSettings::default()
            };
            let map = generate(&settings, 3, seed);
            let mut game = Game::new(settings, 3, &map, seed);
            to_action(&mut game);
            let unit = game.units()[usize::from(game.active_unit().expect("active unit"))].rect();
            let kind = VehicleKind::Tank;
            let x = (unit.max_x + 2).min(game.world().width() - kind.size().0);
            let y = unit.max_y + 1 - kind.size().1;
            game.spawn_vehicle(kind, IVec2 { x, y }).expect("a tank");
            game.vehicles[0].motion = VehicleMotion::Grounded;
            games.push(game);
        }
    }
    games
}

#[test]
fn a_sliced_plan_matches_a_whole_plan() {
    for game in varied_games() {
        for level in LEVELS {
            for seed in [1, 2] {
                let mut whole = Bot::new(active(&game), level, seed);
                let expected = whole.plan_turn(&game).expect("a plan");
                let mut sliced = Bot::new(active(&game), level, seed);
                let mut ticks = 0;
                while !sliced.planning_progress().0 {
                    sliced.input(&game);
                    ticks += 1;
                }
                assert!(ticks > 1, "{level:?} planned in one tick");
                assert_eq!(sliced.current_plan(), Some(&expected), "{level:?} {seed}");
                assert_eq!(
                    simulated_ticks_last_plan(&sliced),
                    simulated_ticks_last_plan(&whole),
                    "{level:?} {seed}"
                );
            }
        }
    }
}

#[test]
fn the_size_of_the_slices_does_not_change_the_plans() {
    for game in varied_games() {
        for level in LEVELS {
            let plans = |slice: u32| {
                let options = artillery_options();
                let mut scouting =
                    Scouting::new(&game, level, Personality::Artilleur, options).expect("a unit");
                while !scouting.advance(&mut slice.clone()) {}
                let mut job = scouting.finish(&game);
                while !job.advance(&game, &mut slice.clone()) {}
                let spent = job.simulated_ticks;
                (job.finish(), spent)
            };
            let whole = plans(u32::MAX);
            for slice in [1, 700, THINK_STEPS_PER_TICK] {
                assert_eq!(plans(slice), whole, "{level:?} slices of {slice}");
            }
        }
    }
}

#[test]
fn a_sliced_survey_and_a_sliced_retreat_match_whole_ones() {
    let mut offers = 0;
    for game in varied_games() {
        let mut terrain = game.world().clone();
        terrain.clear_bodies();
        let priorities = [BASE_PRIORITY; TRACKED_PLAYERS];
        let surveyed = |slice: u32| {
            let mut survey = Survey::new(&game, BotLevel::Fort, priorities).expect("a unit");
            while !survey.advance(&game, &terrain, &mut slice.clone()) {}
            let spent = survey.spent();
            let offer = survey.finish();
            (spent, offer.map(|offer| (offer.vehicle, offer.score)))
        };
        let whole = surveyed(u32::MAX);
        offers += u32::from(whole.1.is_some());
        assert_eq!(surveyed(1), whole);
        let env = Environment::new(&game, &terrain);
        let unit = &game.units()[usize::from(game.active_unit().expect("active unit"))];
        let threat = Threat {
            at: unit.center(),
            radius: 12,
        };
        let fled = |slice: u32| {
            let mut search = RetreatSearch::new(&env, unit, 180, vec![threat], false, Vec::new());
            while !search.advance(&env, &mut slice.clone()) {}
            let retreat = search.finish(&env);
            (
                retreat.reach.buttons,
                retreat.safety,
                retreat.simulated_ticks,
            )
        };
        assert_eq!(fled(1), fled(u32::MAX));
    }
    assert!(offers > 0, "no vehicle was worth taking");
}

#[test]
fn no_tick_simulates_more_than_its_share() {
    for game in varied_games() {
        for level in LEVELS {
            for hurried in [false, true] {
                let mut game = game.clone();
                let share = if hurried {
                    game.phase_elapsed = game.phase_limit + 1 - HURRY_TICKS;
                    HURRY_FACTOR * THINK_STEPS_PER_TICK
                } else {
                    THINK_STEPS_PER_TICK
                };
                let mut bot = Bot::new(active(&game), level, 1);
                let mut before = 0;
                let mut planned = false;
                while !planned {
                    bot.input(&game);
                    let (finished, spent) = bot.planning_progress();
                    assert!(
                        spent <= before + share + LONGEST_STEP,
                        "{level:?} {hurried} {before} {spent}"
                    );
                    before = spent;
                    planned = finished;
                }
                assert!(bot.thinking_ticks() <= 90, "{}", bot.thinking_ticks());
            }
        }
    }
}

#[test]
fn a_short_turn_still_gets_a_shot() {
    for level in LEVELS {
        for seed in SEEDS {
            let mut duel = duel_with(
                &flat(),
                IVec2 { x: 150, y: 0 },
                IVec2 { x: 270, y: 0 },
                GameSettings {
                    turn_seconds: 5,
                    ..settings(GameSettings::default().ammo, 100)
                },
            );
            let turn = duel.game.turns_played();
            let mut bot = Bot::new(duel.subject, level, seed);
            let mut fired = false;
            duel.game.drain_events();
            while duel.game.turns_played() == turn && !fired {
                let input = bot.input(&duel.game);
                duel.game.step(&input);
                fired = duel
                    .game
                    .drain_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::WeaponFired { .. }));
            }
            assert!(fired, "{level:?} {seed}");
        }
    }
}

#[test]
fn a_burning_bot_moves_quickly() {
    for level in LEVELS {
        let mut duel = duel_with(
            &flat(),
            IVec2 { x: 150, y: 0 },
            IVec2 { x: 270, y: 0 },
            settings([3; WeaponKind::COUNT], 100),
        );
        let feet = duel.subject_unit().rect();
        fill(
            duel.game.world_mut(),
            IRect::new(feet.min_x - 6, feet.max_y - 1, feet.min_x - 1, feet.max_y),
            Material::Lava,
        );
        let mut bot = Bot::new(duel.subject, level, 1);
        let mut waited = 0;
        while bot.input(&duel.game) == TickInput::default() {
            waited += 1;
            assert!(waited < THINK_DELAY_TICKS, "{level:?} still waiting");
        }
    }
}

#[test]
fn a_forecast_of_the_first_future_does_not_rewind() {
    let mut duel = armed_duel(WeaponKind::TimePill, 1);
    duel.game.step(&TickInput {
        commands: vec![Command::SelectWeapon(WeaponKind::TimePill)],
        ..TickInput::default()
    });
    duel.game.step(&TickInput {
        buttons: Buttons::FIRE,
        ..TickInput::default()
    });
    let split = duel.game.time_split().expect("two futures");
    assert_eq!(split.stage, TimeStage::First);
    let mut run = Run::new(duel.game.clone(), duel.subject);
    let mut unlimited = u32::MAX;
    run.advance(&mut unlimited, |_, _| {
        Some(TickInput {
            commands: vec![Command::SkipTurn],
            ..TickInput::default()
        })
    });
    assert!(run.finished().is_some());
    assert_eq!(run.sim.phase(), Phase::TimeChoice);
}

#[test]
fn a_vehicle_competes_with_what_a_scarce_shot_is_worth_spending() {
    let lethal = 90;
    let score = 60;
    assert_eq!(vehicle_rival_score(score, -1, lethal), score);
    assert_eq!(
        vehicle_rival_score(score, 1, lethal),
        score - SCARCE_AMMO_VALUE
    );
    assert_eq!(
        vehicle_rival_score(score, 2, lethal),
        score - SCARCE_AMMO_VALUE / 2
    );
    assert_eq!(vehicle_rival_score(10, 1, lethal), 0);
    assert_eq!(vehicle_rival_score(lethal, 1, lethal), lethal);
}
