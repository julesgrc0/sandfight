use sf_game::bot_terrain::distance;
use sf_game::mapgen::generate;
use sf_game::{
    Bot, BotLevel, Game, GameEvent, GameSettings, MapSize, Phase, TerrainMode, Unit, WeaponKind,
};
use sf_sim::Material;
use std::collections::BTreeMap;

const MAX_TURNS: u32 = 60;
const MAX_TICKS: u32 = 400_000;
const HAZARD_REACH: i32 = 2;
const PAYLOAD_REACH: i32 = 90;
const PAYLOAD_MEMORY_TICKS: u64 = 3000;
const NEGLECT_DAMAGE: i32 = 30;
const DIAGNOSTIC_SEEDS: u64 = 20;
const FIGHT_SEEDS: u64 = 6;
const FIGHTS_REQUIRED: usize = 5;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    OwnShot,
    OwnPayload,
    EnemyPayload,
    Drowned,
    Lava,
    Acid,
    Fall,
    OutOfMap,
    Mine,
    Opponent,
}

impl Cause {
    fn name(self) -> &'static str {
        match self {
            Cause::OwnShot => "tir ou explosion de son camp",
            Cause::OwnPayload => "lave ou acide lance par son camp",
            Cause::EnemyPayload => "lave ou acide lance par l'adversaire",
            Cause::Drowned => "noyade",
            Cause::Lava => "lave",
            Cause::Acid => "acide",
            Cause::Fall => "chute",
            Cause::OutOfMap => "sortie de carte",
            Cause::Mine => "mine",
            Cause::Opponent => "adversaire",
        }
    }
}

#[derive(Clone, Debug)]
struct Death {
    victim: u8,
    cause: Cause,
    own_turn: bool,
    own_action_damage: i32,
    started_in_hazard: bool,
}

impl Death {
    fn self_inflicted(&self) -> bool {
        match self.cause {
            Cause::OwnShot | Cause::OwnPayload => true,
            Cause::Opponent => false,
            Cause::EnemyPayload => self.own_action_damage >= NEGLECT_DAMAGE,
            _ => {
                self.own_turn
                    && (!self.started_in_hazard || self.own_action_damage >= NEGLECT_DAMAGE)
            }
        }
    }
}

#[derive(Clone, Debug)]
struct TurnLog {
    player: u8,
    unit: u8,
    start_gap: i32,
    end_gap: i32,
    damage_dealt: i32,
    damage_taken_own_side: i32,
    weapons: Vec<WeaponKind>,
    own_action_damage: i32,
    started_in_hazard: bool,
}

impl TurnLog {
    fn fought(&self) -> bool {
        !self.weapons.is_empty()
    }
}

struct DuelReport {
    seed: u64,
    turns: Vec<TurnLog>,
    deaths: Vec<Death>,
    finished: bool,
    winner: Option<u8>,
}

impl DuelReport {
    fn winner_killed_the_other(&self) -> bool {
        let Some(winner) = self.winner else {
            return false;
        };
        self.finished
            && !self.deaths.is_empty()
            && self
                .deaths
                .iter()
                .all(|death| death.victim != winner && !death.self_inflicted())
    }
}

fn duel_settings(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        units_per_player: 1,
        rounds_to_win: 1,
        ..GameSettings::default()
    }
}

fn unit_of(units: &[Unit], id: u8) -> Option<&Unit> {
    units.iter().find(|unit| unit.id == id)
}

fn gap_between(units: &[Unit], player: u8, unit: u8) -> i32 {
    let Some(me) = unit_of(units, unit) else {
        return 0;
    };
    units
        .iter()
        .filter(|other| other.alive && other.player != player)
        .map(|other| distance(me.center(), other.center()))
        .min()
        .unwrap_or(0)
}

fn burning(game: &Game, unit: &Unit) -> bool {
    game.world().count_in_rect(unit.rect().expand(1), |cell| {
        matches!(cell, Material::Lava | Material::Acid | Material::Fire)
    }) > 0
}

fn classify(
    game: &Game,
    before: &Unit,
    explosion: bool,
    mine: bool,
    shooter: Option<u8>,
    payload: Option<u8>,
) -> Cause {
    if mine {
        return Cause::Mine;
    }
    if explosion {
        return match shooter {
            Some(player) if player == before.player && game.phase() != Phase::TurnIntro => {
                Cause::OwnShot
            }
            _ => Cause::Opponent,
        };
    }
    let world = game.world();
    let area = before.rect().expand(HAZARD_REACH);
    let count = |material: Material| world.count_in_rect(area, |cell| cell == material);
    if count(Material::Lava) > 0 || count(Material::Acid) > 0 {
        match payload {
            Some(player) if player == before.player => return Cause::OwnPayload,
            Some(_) => return Cause::EnemyPayload,
            None => {}
        }
    }
    if count(Material::Lava) > 0 {
        return Cause::Lava;
    }
    if count(Material::Acid) > 0 {
        return Cause::Acid;
    }
    if count(Material::Water) > 0 {
        return Cause::Drowned;
    }
    let bounds = world.bounds();
    let center = before.center();
    if center.x < bounds.min_x + HAZARD_REACH
        || center.x > bounds.max_x - HAZARD_REACH
        || center.y > bounds.max_y - HAZARD_REACH
    {
        return Cause::OutOfMap;
    }
    Cause::Fall
}

fn close_turn(report: &mut DuelReport, game: &Game, open: &mut Option<TurnLog>) {
    if let Some(mut turn) = open.take() {
        turn.end_gap = gap_between(game.units(), turn.player, turn.unit);
        report.turns.push(turn);
    }
}

fn play(level: BotLevel, size: MapSize, seed: u64) -> DuelReport {
    let settings = duel_settings(size);
    let world = generate(&settings, 2, seed);
    let mut game = Game::new(settings, 2, &world, seed);
    let mut bots = [Bot::new(0, level, seed), Bot::new(1, level, seed ^ 1)];
    let mut report = DuelReport {
        seed,
        turns: Vec::new(),
        deaths: Vec::new(),
        finished: false,
        winner: None,
    };
    let mut open: Option<TurnLog> = None;
    let mut shooter: Option<u8> = None;
    let mut last_payload: Option<(i32, i32, u8, u64)> = None;
    for _ in 0..MAX_TICKS {
        if game.phase() == Phase::MatchOver || report.turns.len() as u32 >= MAX_TURNS {
            break;
        }
        let before: Vec<Unit> = game.units().to_vec();
        let controlled = matches!(
            game.phase(),
            Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::TimeChoice
        );
        let input = match game.active_player() {
            Some(player) if controlled => bots[usize::from(player)].input(&game),
            _ => Default::default(),
        };
        game.step(&input);
        let events = game.drain_events();
        let explosion = events
            .iter()
            .any(|event| matches!(event, GameEvent::Explosion { .. }));
        let mine = events
            .iter()
            .any(|event| matches!(event, GameEvent::MineTriggered { .. }));
        for event in events {
            match event {
                GameEvent::TurnStarted { player, unit, .. } => {
                    close_turn(&mut report, &game, &mut open);
                    let me = unit_of(game.units(), unit);
                    open = Some(TurnLog {
                        player,
                        unit,
                        start_gap: gap_between(game.units(), player, unit),
                        end_gap: 0,
                        damage_dealt: 0,
                        damage_taken_own_side: 0,
                        weapons: Vec::new(),
                        own_action_damage: 0,
                        started_in_hazard: me.is_some_and(|me| burning(&game, me)),
                    });
                }
                GameEvent::WeaponFired { unit, weapon } => {
                    shooter = unit_of(game.units(), unit).map(|unit| unit.player);
                    if let Some(turn) = open.as_mut() {
                        turn.weapons.push(weapon);
                    }
                }
                GameEvent::UnitDamaged { unit, amount, .. } => {
                    let victim = unit_of(game.units(), unit).map(|unit| unit.player);
                    if let Some(turn) = open.as_mut() {
                        if victim == Some(turn.player) {
                            turn.damage_taken_own_side += amount;
                            if game.phase() == Phase::Action {
                                turn.own_action_damage += amount;
                            }
                        } else {
                            turn.damage_dealt += amount;
                        }
                    }
                }
                GameEvent::Payload { x, y, .. } => {
                    last_payload = shooter.map(|by| (x, y, by, game.tick()));
                }
                GameEvent::UnitDied { unit, .. } => {
                    let Some(unit_before) = unit_of(&before, unit) else {
                        continue;
                    };
                    let payload = last_payload
                        .filter(|(x, y, _, tick)| {
                            (x - unit_before.center().x).abs() < PAYLOAD_REACH
                                && (y - unit_before.center().y).abs() < PAYLOAD_REACH
                                && game.tick() - tick < PAYLOAD_MEMORY_TICKS
                        })
                        .map(|(_, _, by, _)| by);
                    report.deaths.push(Death {
                        victim: unit_before.player,
                        cause: classify(&game, unit_before, explosion, mine, shooter, payload),
                        own_turn: game.phase() != Phase::TurnIntro
                            && open
                                .as_ref()
                                .is_some_and(|turn| turn.player == unit_before.player),
                        own_action_damage: open.as_ref().map_or(0, |turn| turn.own_action_damage),
                        started_in_hazard: open.as_ref().is_some_and(|turn| turn.started_in_hazard),
                    });
                }
                GameEvent::MatchOver { winner } | GameEvent::RoundOver { winner } => {
                    report.winner = winner;
                }
                _ => {}
            }
        }
    }
    close_turn(&mut report, &game, &mut open);
    report.finished = game.phase() == Phase::MatchOver;
    report
}

fn level_name(level: BotLevel) -> &'static str {
    match level {
        BotLevel::Faible => "Faible",
        BotLevel::Moyen => "Moyen",
        BotLevel::Fort => "Fort",
    }
}

#[test]
fn one_versus_one_bots_fight_to_the_end() {
    let reports: Vec<DuelReport> = (1..=FIGHT_SEEDS)
        .map(|seed| play(BotLevel::Moyen, MapSize::Small, seed))
        .collect();
    for report in &reports {
        assert!(report.finished, "seed {} never ended", report.seed);
    }
    let fights = reports
        .iter()
        .filter(|report| report.winner_killed_the_other())
        .count();
    assert!(
        fights >= FIGHTS_REQUIRED,
        "only {fights} of {FIGHT_SEEDS} duels ended with a kill"
    );
}

#[test]
#[ignore]
fn duel_diagnostic() {
    for size in [MapSize::Small, MapSize::Medium] {
        for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
            let reports: Vec<DuelReport> = (1..=DIAGNOSTIC_SEEDS)
                .map(|seed| play(level, size, seed))
                .collect();
            summarize(level, size, &reports);
        }
    }
}

fn summarize(level: BotLevel, size: MapSize, reports: &[DuelReport]) {
    println!("== {} / {:?} ==", level_name(level), size);
    let mut causes: BTreeMap<Cause, usize> = BTreeMap::new();
    let mut deaths = 0;
    let mut suicides = 0;
    for report in reports {
        for death in &report.deaths {
            *causes.entry(death.cause).or_default() += 1;
            deaths += 1;
            suicides += usize::from(death.self_inflicted());
        }
    }
    let finished = reports.iter().filter(|report| report.finished).count();
    println!("parties terminees {finished}/{}", reports.len());
    println!("morts {deaths}, de son propre fait {suicides}");
    for (cause, count) in &causes {
        println!("  {:<40} {count}", cause.name());
    }
    let turns: Vec<&TurnLog> = reports
        .iter()
        .flat_map(|report| report.turns.iter())
        .collect();
    let count = turns.len().max(1) as i32;
    let idle = turns.iter().filter(|turn| !turn.fought()).count();
    let damage: i32 = turns.iter().map(|turn| turn.damage_dealt).sum();
    let own: i32 = turns.iter().map(|turn| turn.damage_taken_own_side).sum();
    let before: i32 = turns.iter().map(|turn| turn.start_gap).sum();
    let after: i32 = turns.iter().map(|turn| turn.end_gap).sum();
    let mut weapons: BTreeMap<String, usize> = BTreeMap::new();
    for weapon in turns.iter().flat_map(|turn| turn.weapons.iter()) {
        *weapons.entry(format!("{weapon:?}")).or_default() += 1;
    }
    println!(
        "tours {}, sans tir {idle}, degats infliges/tour {}, degats subis par son camp/tour {}, distance avant {} apres {}",
        turns.len(),
        damage / count,
        own / count,
        before / count,
        after / count
    );
    println!("armes {weapons:?}");
    for report in reports {
        let summary: Vec<String> = report
            .deaths
            .iter()
            .map(|death| {
                let mark = if death.self_inflicted() { "*" } else { "" };
                format!("{}:{:?}{mark}", death.victim, death.cause)
            })
            .collect();
        println!(
            "  seed {:>2} tours {:>2} fini {} gagnant {:?} morts {:?}",
            report.seed,
            report.turns.len(),
            report.finished,
            report.winner,
            summary
        );
    }
}
