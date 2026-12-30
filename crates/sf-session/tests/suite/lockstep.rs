use crate::support::{Checksums, RawPeer, Rig};
use sf_core::IVec2;
use sf_game::{
    Aiming, Behavior, Buttons, Command, Game, GameSettings, MapSize, Phase, TerrainMode, TickInput,
    TimeStage, WeaponCategory, WeaponKind, mapgen, tuning::GIRDER_UNFOLD_TICKS, wall_preview,
};
use sf_net::{LinkProfile, MAX_REASSEMBLED, compress};
use sf_session::{
    Beat, CHECKSUM_INTERVAL, MAX_CATCH_UP_TICKS, MAX_MESSAGE, Message, decode, encode,
};
use std::collections::BTreeSet;

const SAMPLE_INTERVAL: u64 = 30;

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 2,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn scripted(tick: u32) -> TickInput {
    let mut buttons = Buttons::empty();
    match (tick / 20) % 5 {
        0 => buttons |= Buttons::RIGHT,
        1 => buttons |= Buttons::LEFT | Buttons::JUMP,
        2 => buttons |= Buttons::UP,
        3 => buttons |= Buttons::FIRE,
        _ => {}
    }
    let commands = if tick.is_multiple_of(97) {
        vec![Command::SetFuse(3)]
    } else {
        Vec::new()
    };
    TickInput { buttons, commands }
}

fn client_tick(rig: &Rig, index: usize) -> u64 {
    rig.clients[index].game().unwrap().tick()
}

fn run_scripted(rig: &mut Rig, ticks: u32) -> u32 {
    let mut checksums = Checksums::default();
    let mut compared = 0;
    let mut counter = 0u32;
    for _ in 0..ticks {
        rig.play_scripted(1, |_, _| {
            counter += 1;
            scripted(counter)
        });
        compared += checksums.compare(rig, SAMPLE_INTERVAL);
    }
    compared
}

fn assert_same_state(rig: &Rig) {
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
}

#[test]
fn all_peers_stay_identical() {
    let mut rig = Rig::new(settings());
    rig.network.set_latency(50, 30);
    rig.start_match(2);
    let compared = run_scripted(&mut rig, 3000);
    assert!(compared >= 20, "{compared}");
    rig.pump(1000);
    assert_same_state(&rig);
    for client in &mut rig.clients {
        assert!(!client.take_resynced());
    }
}

#[test]
fn eight_players_play_in_step() {
    let mut rig = Rig::new(GameSettings {
        max_players: 8,
        ..settings()
    });
    rig.start_match(7);
    assert_eq!(rig.host.players().len(), 8);
    let compared = run_scripted(&mut rig, 1200);
    assert!(compared >= 8 * 7, "{compared}");
    rig.pump(1000);
    assert_same_state(&rig);
    for client in &mut rig.clients {
        assert!(!client.take_resynced());
    }
}

#[test]
fn all_peers_stay_identical_over_a_bad_link() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    for peer in [1, 2] {
        rig.network
            .set_link(peer, LinkProfile::new(150.0, 30.0, 0.05));
    }
    let compared = run_scripted(&mut rig, 900);
    assert!(compared >= 20, "{compared}");
    for peer in [1, 2] {
        rig.network.set_link(peer, LinkProfile::default());
    }
    rig.pump(3000);
    assert_same_state(&rig);
    assert_eq!(rig.host.desynced_peers(), 0);
}

#[test]
fn late_client_catches_up() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    rig.muted.push(0);
    rig.tick_n(120);
    rig.muted.clear();
    let mut peak_behind = 0;
    let mut previous = client_tick(&rig, 0);
    for _ in 0..80 {
        rig.tick();
        let now = client_tick(&rig, 0);
        assert!(now - previous <= u64::from(MAX_CATCH_UP_TICKS));
        assert!(now <= rig.host.game().unwrap().tick());
        previous = now;
        peak_behind = peak_behind.max(rig.clients[0].frames_behind());
    }
    assert!(peak_behind > MAX_CATCH_UP_TICKS, "{peak_behind}");
    let behind = rig.clients[0].frames_behind();
    assert!(behind <= 10, "{behind}");
    rig.pump(500);
    assert_eq!(client_tick(&rig, 0), rig.host.game().unwrap().tick());
    assert_eq!(rig.clients[0].frames_behind(), 0);
}

fn watch_and_acknowledge(raw: &mut RawPeer) {
    raw.collect();
    raw.acknowledge();
}

#[test]
fn inactive_client_inputs_are_ignored() {
    let settings = settings();
    let mut spammed = Rig::new(settings.clone());
    let mut control = Rig::new(settings.clone());
    let mut hostile_raw = spammed.start_match_with_raw(0, &settings);
    let mut quiet_raw = control.start_match_with_raw(0, &settings);
    let hostile = TickInput {
        buttons: Buttons::RIGHT | Buttons::FIRE,
        commands: vec![Command::SkipTurn, Command::SetFuse(5)],
    };
    for _ in 0..2000 {
        if spammed.host.game().unwrap().active_player() == Some(1) {
            break;
        }
        watch_and_acknowledge(&mut hostile_raw);
        watch_and_acknowledge(&mut quiet_raw);
        hostile_raw.report(&[Beat::Step(hostile.clone())]);
        spammed.tick();
        control.tick();
    }
    spammed.pump(300);
    control.pump(300);
    let left = spammed.host.game().unwrap();
    let right = control.host.game().unwrap();
    assert_eq!(left.tick(), right.tick());
    assert_eq!(left.checksum(), right.checksum());
    assert!(spammed.host.repairs() >= 2, "{}", spammed.host.repairs());
    assert_eq!(control.host.repairs(), 0);
}

fn watched_client_turn() -> (Rig, RawPeer) {
    let settings = settings();
    let mut rig = Rig::new(settings.clone());
    let mut spectator = rig.start_match_with_raw(1, &settings);
    for _ in 0..4000 {
        if rig.controller() == Some(1) && rig.game_of(1).phase() == Phase::Action {
            return (rig, spectator);
        }
        watch_and_acknowledge(&mut spectator);
        rig.tick();
    }
    panic!("the client never played");
}

fn watched_ticks(rig: &mut Rig, spectator: &mut RawPeer, ticks: u32) {
    for _ in 0..ticks {
        watch_and_acknowledge(spectator);
        rig.tick();
    }
}

fn steps_matching(spectator: &RawPeer, matches: impl Fn(&TickInput) -> bool) -> usize {
    spectator
        .journal
        .values()
        .filter(|beat| matches!(beat, Beat::Step(input) if matches(input)))
        .count()
}

#[test]
fn commands_apply_once() {
    let (mut rig, mut spectator) = watched_client_turn();
    rig.give(
        1,
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SetFuse(4)],
        },
    );
    watched_ticks(&mut rig, &mut spectator, 120);
    let carrying = steps_matching(&spectator, |input| {
        input.commands.contains(&Command::SetFuse(4))
    });
    assert_eq!(carrying, 1);
}

#[test]
fn a_brief_remote_press_reaches_exactly_one_step() {
    let (mut rig, mut spectator) = watched_client_turn();
    rig.give(
        1,
        TickInput {
            buttons: Buttons::LEFT,
            commands: Vec::new(),
        },
    );
    watched_ticks(&mut rig, &mut spectator, 1);
    rig.give(1, TickInput::default());
    watched_ticks(&mut rig, &mut spectator, 30);
    let carrying = steps_matching(&spectator, |input| input.buttons.contains(Buttons::LEFT));
    assert_eq!(carrying, 1);
}

#[test]
fn desync_is_detected_and_repaired() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    while rig.host.game().unwrap().phase() != Phase::Action {
        rig.tick();
    }
    rig.tick_n(5);
    rig.clients[0].corrupt_for_test();
    rig.tick_n(2 * CHECKSUM_INTERVAL as u32);
    assert_eq!(rig.host.desynced_peers(), 1);
    rig.pump(500);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
    assert!(rig.clients[0].take_resynced());
    assert!(!rig.clients[0].take_resynced());
    assert!(!rig.clients[1].take_resynced());
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum BallStage {
    Gone,
    Flying,
    Unfolding,
}

fn ball_stage(game: &Game) -> BallStage {
    let ball = game
        .projectiles()
        .iter()
        .find(|projectile| projectile.weapon == WeaponKind::Girder);
    match ball.and_then(|ball| ball.fuse) {
        None => BallStage::Gone,
        Some(remaining) if remaining > GIRDER_UNFOLD_TICKS => BallStage::Flying,
        Some(_) => BallStage::Unfolding,
    }
}

fn resync_during_a_girder_throw(lead: u64) -> BallStage {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    while rig.controller() != Some(0) || rig.host.game().unwrap().phase() != Phase::Action {
        rig.tick();
    }
    let game = rig.host.game().unwrap();
    let thrower = &game.units()[usize::from(game.active_unit().unwrap())];
    let centre = thrower.center();
    let towards_the_middle = (game.world().width() / 2 - centre.x).signum();
    let target = IVec2 {
        x: centre.x + 80 * towards_the_middle,
        y: centre.y - 70,
    };
    rig.give(
        0,
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![
                Command::SelectWeapon(WeaponKind::Girder),
                Command::SetTarget(target),
            ],
        },
    );
    rig.tick();
    rig.give(0, TickInput::default());
    while (rig.host.game().unwrap().tick() + lead) % CHECKSUM_INTERVAL != CHECKSUM_INTERVAL - 1 {
        rig.tick();
    }
    rig.clients[0].corrupt_for_test();
    rig.give(
        0,
        TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        },
    );
    rig.tick();
    rig.give(0, TickInput::default());
    assert_ne!(ball_stage(rig.host.game().unwrap()), BallStage::Gone);
    let mut stage_at_resync = None;
    for _ in 0..3 * CHECKSUM_INTERVAL {
        rig.tick();
        if rig.clients[0].take_resynced() {
            stage_at_resync.get_or_insert(ball_stage(rig.clients[0].game().unwrap()));
        }
    }
    rig.pump(1000);
    let host = rig.host.game().unwrap();
    assert_eq!(ball_stage(host), BallStage::Gone);
    for client in &rig.clients {
        let game = client.game().expect("no client gave up");
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
    stage_at_resync.expect("the client was repaired")
}

#[test]
fn a_client_repaired_while_a_girder_flies_or_unfolds_agrees_with_the_host() {
    let stages: BTreeSet<BallStage> = (0..CHECKSUM_INTERVAL)
        .step_by(4)
        .map(resync_during_a_girder_throw)
        .collect();
    assert!(stages.contains(&BallStage::Flying), "{stages:?}");
    assert!(stages.contains(&BallStage::Unfolding), "{stages:?}");
}

#[test]
fn stairs_and_the_fort_round_trip_in_a_lockstep_session() {
    for weapon in [WeaponKind::Stairs, WeaponKind::Fort] {
        let mut rig = Rig::new(settings());
        rig.start_match(2);
        while rig.controller() != Some(0) || rig.host.game().unwrap().phase() != Phase::Action {
            rig.tick();
        }
        rig.give(
            0,
            TickInput {
                buttons: Buttons::empty(),
                commands: vec![Command::SelectWeapon(weapon)],
            },
        );
        rig.tick();
        let game = rig.host.game().unwrap();
        let ammo = game.ammo(game.active_unit().unwrap(), weapon);
        let unit = &game.units()[usize::from(game.active_unit().unwrap())];
        let (x, y) = (unit.center().x, unit.rect().max_y);
        let target = (-60..=60)
            .flat_map(|dx| {
                (-10..=30).map(move |up| IVec2 {
                    x: x + dx,
                    y: y - up,
                })
            })
            .find(|&target| {
                let mut trial = game.clone();
                trial.step(&TickInput {
                    buttons: Buttons::empty(),
                    commands: vec![Command::SetTarget(target)],
                });
                wall_preview(&trial, None).is_some_and(|preview| preview.allowed)
            })
            .expect("a free site");
        rig.give(
            0,
            TickInput {
                buttons: Buttons::empty(),
                commands: vec![Command::SetTarget(target)],
            },
        );
        rig.tick();
        rig.give(
            0,
            TickInput {
                buttons: Buttons::FIRE,
                commands: Vec::new(),
            },
        );
        rig.tick();
        rig.give(0, TickInput::default());
        rig.clients[0].corrupt_for_test();
        for _ in 0..4 * CHECKSUM_INTERVAL {
            rig.tick();
        }
        rig.pump(1000);
        let host = rig.host.game().unwrap();
        let spent = (0..host.units().len() as u8).any(|unit| host.ammo(unit, weapon) < ammo);
        assert!(spent, "{weapon:?}");
        assert_eq!(
            rig.clients[0].game().unwrap().checksum(),
            host.checksum(),
            "{weapon:?}"
        );
    }
}

#[test]
fn every_building_round_trips_in_a_lockstep_session() {
    let thrown = WeaponCategory::Buildings
        .weapons()
        .iter()
        .filter(|weapon| matches!(weapon.behavior(), Behavior::Build(_)));
    for weapon in thrown {
        let mut rig = Rig::new(settings());
        rig.start_match(2);
        while rig.controller() != Some(0) || rig.host.game().unwrap().phase() != Phase::Action {
            rig.tick();
        }
        let game = rig.host.game().unwrap();
        let builder = &game.units()[usize::from(game.active_unit().unwrap())];
        let feet = IVec2 {
            x: builder.center().x,
            y: builder.rect().max_y,
        };
        let target = (-40..=40)
            .flat_map(|dx| {
                (0..=30).map(move |up| IVec2 {
                    x: feet.x + dx,
                    y: feet.y - up,
                })
            })
            .find(|&target| {
                matches!(weapon.behavior(), Behavior::Build(kind) if game.may_build(builder, kind, target))
            })
            .expect("a free site");
        rig.give(
            0,
            TickInput {
                buttons: Buttons::empty(),
                commands: vec![Command::SelectWeapon(*weapon), Command::SetTarget(target)],
            },
        );
        rig.tick();
        rig.give(
            0,
            TickInput {
                buttons: Buttons::FIRE,
                commands: Vec::new(),
            },
        );
        rig.tick();
        rig.give(0, TickInput::default());
        rig.clients[0].corrupt_for_test();
        let mut built = false;
        for _ in 0..4 * CHECKSUM_INTERVAL {
            rig.tick();
            built |= !rig.host.game().unwrap().buildings().is_empty();
        }
        assert!(built, "{weapon:?}");
        rig.pump(1000);
        assert_eq!(
            rig.clients[0].game().unwrap().buildings(),
            rig.host.game().unwrap().buildings()
        );
        assert_same_state(&rig);
    }
}

const STAGE_LIMIT: u32 = 4000;
const AFTERMATH_TICKS: u32 = 900;
const AIM_UP_SENDS: u32 = 4;
const AIM_DOWN_SENDS: u32 = 5;
const DRILL_SENDS: u32 = 20;
const SYNCHRONISED_WEAPONS: [WeaponKind; 7] = [
    WeaponKind::Grapple,
    WeaponKind::TimePill,
    WeaponKind::AtomicBomb,
    WeaponKind::XRay,
    WeaponKind::Clone,
    WeaponKind::FragGrenade,
    WeaponKind::Drill,
];

pub(crate) struct Watch {
    pub(crate) rig: Rig,
    checksums: Checksums,
    compared: u32,
}

impl Watch {
    pub(crate) fn start() -> Watch {
        Watch::start_with(settings())
    }

    fn start_with(settings: GameSettings) -> Watch {
        let mut rig = Rig::new(settings);
        rig.start_match(2);
        let mut watch = Watch {
            rig,
            checksums: Checksums::default(),
            compared: 0,
        };
        watch.until(|game| game.phase() == Phase::Action);
        watch
    }

    fn front(&self) -> &Game {
        (0..=self.rig.clients.len())
            .map(|peer| self.rig.game_of(peer))
            .max_by_key(|game| game.tick())
            .unwrap()
    }

    fn stage(&self) -> Option<TimeStage> {
        self.front().time_split().map(|split| split.stage)
    }

    fn tick(&mut self) {
        self.rig.tick();
    }

    pub(crate) fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.tick();
            self.compared += self.checksums.compare(&self.rig, SAMPLE_INTERVAL);
        }
    }

    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..STAGE_LIMIT {
            if done(self.front()) {
                return;
            }
            self.tick();
        }
        panic!("never reached: {:?}", self.front().phase());
    }

    fn send(&mut self, buttons: Buttons, commands: Vec<Command>) {
        let controller = self.rig.controller().expect("controller");
        self.rig.give(controller, TickInput { buttons, commands });
        self.run(10);
    }

    pub(crate) fn press(&mut self, button: Buttons) {
        self.send(button, Vec::new());
        self.send(Buttons::empty(), Vec::new());
    }

    pub(crate) fn open_split(&mut self) {
        self.send(
            Buttons::empty(),
            vec![Command::SelectWeapon(WeaponKind::TimePill)],
        );
        self.press(Buttons::FIRE);
        assert_eq!(self.stage(), Some(TimeStage::First));
    }

    pub(crate) fn end_action(&mut self, next: TimeStage) {
        self.run(70);
        self.send(Buttons::empty(), vec![Command::SkipTurn]);
        self.until(|game| {
            game.time_split().is_some_and(|split| split.stage == next)
                && matches!(game.phase(), Phase::Action | Phase::TimeChoice)
        });
    }

    fn stock(&self, unit: u8, weapon: WeaponKind) -> i8 {
        self.front().ammo(unit, weapon)
    }

    fn select(&mut self, weapon: WeaponKind) {
        self.send(Buttons::empty(), vec![Command::SelectWeapon(weapon)]);
        assert_eq!(self.front().selected_weapon(), weapon);
    }

    fn aim(&mut self, button: Buttons, sends: u32) {
        for _ in 0..sends {
            self.send(button, Vec::new());
        }
        self.send(Buttons::empty(), Vec::new());
    }

    fn use_weapon(&mut self, weapon: WeaponKind) {
        if weapon == WeaponKind::TimePill {
            self.live_a_time_split();
            return;
        }
        self.select(weapon);
        match weapon {
            WeaponKind::Grapple => {
                self.aim(Buttons::DOWN, AIM_DOWN_SENDS);
                self.press(Buttons::FIRE);
                assert!(self.front().rope().is_some());
                self.send(Buttons::LEFT, Vec::new());
                self.send(Buttons::RIGHT, Vec::new());
                self.press(Buttons::JUMP);
            }
            WeaponKind::Drill => {
                self.press(Buttons::FIRE);
                assert!(self.front().drill().is_some());
                for _ in 0..DRILL_SENDS {
                    self.send(Buttons::DOWN | Buttons::RIGHT, Vec::new());
                }
                self.press(Buttons::FIRE);
            }
            _ => {
                if weapon.spec().aiming == Aiming::Target {
                    let shooter = self.front().active_player().unwrap();
                    let x = self
                        .front()
                        .units()
                        .iter()
                        .find(|unit| unit.alive && unit.player != shooter)
                        .unwrap()
                        .center()
                        .x;
                    self.send(
                        Buttons::empty(),
                        vec![Command::SetTarget(IVec2 { x, y: 0 })],
                    );
                } else {
                    self.aim(Buttons::UP, AIM_UP_SENDS);
                }
                self.press(Buttons::FIRE);
            }
        }
    }

    fn live_a_time_split(&mut self) {
        self.open_split();
        self.end_action(TimeStage::Second);
        self.end_action(TimeStage::Choice);
        self.run(70);
        self.press(Buttons::LEFT);
        self.press(Buttons::FIRE);
        assert_eq!(self.stage(), None);
    }

    pub(crate) fn assert_identical(&mut self) {
        self.rig.pump(500);
        let host = self.rig.host.game().unwrap();
        for client in &self.rig.clients {
            let game = client.game().unwrap();
            assert_eq!(game.tick(), host.tick());
            assert_eq!(game.checksum(), host.checksum());
            assert_eq!(game.time_split(), host.time_split());
        }
    }
}

#[test]
fn peers_agree_through_a_time_split() {
    let mut watch = Watch::start();
    watch.open_split();
    watch.end_action(TimeStage::Second);
    watch.end_action(TimeStage::Choice);
    watch.run(70);
    watch.press(Buttons::LEFT);
    assert_eq!(watch.front().time_split().unwrap().shown, 0);
    watch.run(70);
    watch.press(Buttons::RIGHT);
    assert_eq!(watch.front().time_split().unwrap().shown, 1);
    watch.run(70);
    watch.press(Buttons::FIRE);
    assert_eq!(watch.stage(), None);
    watch.run(130);
    watch.assert_identical();
    assert!(watch.compared >= 20);
    assert_eq!(watch.rig.host.desynced_peers(), 0);
}

#[test]
fn a_peer_resynchronises_during_a_time_split() {
    let mut watch = Watch::start();
    watch.open_split();
    watch.end_action(TimeStage::Second);
    for stage in [TimeStage::Second, TimeStage::Choice] {
        if stage == TimeStage::Choice {
            watch.end_action(TimeStage::Choice);
        }
        watch.run(if stage == TimeStage::Choice { 70 } else { 10 });
        let repairs = watch.rig.host.repairs();
        watch.rig.clients[0].corrupt_for_test();
        for _ in 0..2 * CHECKSUM_INTERVAL {
            watch.tick();
        }
        watch.rig.pump(500);
        assert!(watch.rig.host.repairs() > repairs, "{stage:?}");
        assert_eq!(watch.rig.host.desynced_peers(), 1);
        assert_eq!(watch.stage(), Some(stage));
        watch.assert_identical();
        watch.checksums = Checksums::default();
        watch.run(130);
        watch.assert_identical();
    }
    assert!(watch.compared >= 20, "{}", watch.compared);
}

#[test]
fn the_largest_split_fits_in_a_message() {
    let settings = GameSettings {
        map_size: MapSize::Huge,
        terrain: TerrainMode::Generated,
        max_players: 4,
        ..GameSettings::default()
    };
    let (map, buried) = mapgen::generate_scene(&settings, 4, 7);
    let mut game = Game::new(settings, 4, &map, 7).with_buried_crates(buried);
    let advance = |game: &mut Game, done: &dyn Fn(&Game) -> bool| {
        for _ in 0..STAGE_LIMIT {
            if done(game) {
                return;
            }
            game.step(&TickInput::default());
        }
        panic!("never reached: {:?}", game.phase());
    };
    advance(&mut game, &|game| game.phase() == Phase::Action);
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SelectWeapon(WeaponKind::TimePill)],
    });
    game.step(&TickInput {
        buttons: Buttons::FIRE,
        commands: Vec::new(),
    });
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SkipTurn],
    });
    advance(&mut game, &|game| {
        game.phase() == Phase::Action
            && game
                .time_split()
                .is_some_and(|split| split.stage == TimeStage::Second)
    });
    let message = Message::Resync {
        epoch: u32::MAX,
        seq: game.tick(),
        writer: 3,
        seed: u64::MAX,
        state: compress(&sf_session::delta::describe(&game.save(), &[])),
        digest: [u8::MAX; 32],
    };
    let bytes = encode(&message);
    assert_eq!(MAX_MESSAGE, MAX_REASSEMBLED);
    assert!(bytes.len() <= MAX_MESSAGE, "{}", bytes.len());
    assert_eq!(decode(&bytes), Ok(message));
}

#[test]
fn peers_agree_with_every_new_weapon() {
    for weapon in SYNCHRONISED_WEAPONS {
        let mut watch = Watch::start_with(GameSettings {
            terrain: TerrainMode::Generated,
            ..settings()
        });
        let unit = watch.front().active_unit().unwrap();
        let stock = watch.stock(unit, weapon);
        watch.use_weapon(weapon);
        let spent = if stock < 0 { stock } else { stock - 1 };
        assert_eq!(watch.stock(unit, weapon), spent, "{weapon:?}");
        watch.run(AFTERMATH_TICKS);
        watch.assert_identical();
        assert!(watch.compared >= 20, "{weapon:?}");
        assert_eq!(watch.rig.host.desynced_peers(), 0, "{weapon:?}");
    }
}
