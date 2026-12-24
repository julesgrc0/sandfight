mod support;

use sf_core::IVec2;
use sf_game::{
    Aiming, Buttons, Command, Game, GameSettings, MapSize, Phase, TerrainMode, TickInput,
    TimeStage, WeaponKind, mapgen,
};
use sf_net::{MAX_REASSEMBLED, compress};
use sf_session::{CHECKSUM_INTERVAL, MAX_CATCH_UP_TICKS, MAX_MESSAGE, Message, decode, encode};
use std::collections::HashMap;
use support::Rig;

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

#[test]
fn all_peers_stay_identical() {
    let mut rig = Rig::new(settings());
    rig.network.set_latency(50, 30);
    rig.start_match(2);
    let mut host_checksums: HashMap<u64, u64> = HashMap::new();
    let mut counter = 0u32;
    for _ in 0..3000 {
        rig.play_scripted(1, |_, _| {
            counter += 1;
            scripted(counter)
        });
        let game = rig.host.game().unwrap();
        if game.tick().is_multiple_of(SAMPLE_INTERVAL) {
            host_checksums.insert(game.tick(), game.checksum());
        }
        for client in &rig.clients {
            let game = client.game().unwrap();
            if game.tick().is_multiple_of(SAMPLE_INTERVAL)
                && let Some(expected) = host_checksums.get(&game.tick())
            {
                assert_eq!(game.checksum(), *expected, "tick {}", game.tick());
            }
        }
    }
    rig.pump(1000);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
    for client in &mut rig.clients {
        assert!(!client.take_resynced());
    }
}

#[test]
fn late_client_catches_up() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    rig.muted.push(0);
    rig.tick_n(60);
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
    assert!(peak_behind > MAX_CATCH_UP_TICKS);
    rig.pump(500);
    assert_eq!(client_tick(&rig, 0), rig.host.game().unwrap().tick());
    assert_eq!(rig.clients[0].frames_behind(), 0);
}

#[test]
fn inactive_client_inputs_are_ignored() {
    let settings = settings();
    let mut spammed = Rig::new(settings.clone());
    let mut control = Rig::new(settings.clone());
    let mut raw = spammed.start_match_with_raw(0, &settings);
    control.start_match_with_raw(0, &settings);
    let hostile = TickInput {
        buttons: Buttons::RIGHT | Buttons::FIRE,
        commands: vec![Command::SkipTurn, Command::SetFuse(5)],
    };
    for _ in 0..600 {
        let active = spammed.host.game().unwrap().active_player();
        if active != Some(1) {
            raw.send(&Message::Input {
                tick: 0,
                input: hostile.clone(),
            });
        }
        spammed.tick();
        control.tick();
    }
    spammed.pump(300);
    control.pump(300);
    let left = spammed.host.game().unwrap();
    let right = control.host.game().unwrap();
    assert_eq!(left.tick(), right.tick());
    assert_eq!(left.checksum(), right.checksum());
}

#[test]
fn commands_apply_once() {
    let settings = settings();
    let mut rig = Rig::new(settings.clone());
    let mut raw = rig.start_match_with_raw(0, &settings);
    for _ in 0..4000 {
        if rig.host.game().unwrap().active_player() == Some(1) {
            break;
        }
        rig.tick();
    }
    assert_eq!(rig.host.game().unwrap().active_player(), Some(1));
    raw.collect();
    raw.inbox.clear();
    raw.send(&Message::Input {
        tick: 0,
        input: TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SetFuse(4)],
        },
    });
    for _ in 0..120 {
        rig.tick();
        raw.collect();
    }
    let carrying = raw
        .inbox
        .iter()
        .filter(|message| match message {
            Message::Frame { input, .. } => input.commands.contains(&Command::SetFuse(4)),
            _ => false,
        })
        .count();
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

#[test]
fn a_brief_remote_press_reaches_exactly_one_frame() {
    let settings = settings();
    let mut rig = Rig::new(settings.clone());
    let mut raw = rig.start_match_with_raw(0, &settings);
    for _ in 0..4000 {
        if rig.host.game().unwrap().active_player() == Some(1) {
            break;
        }
        rig.tick();
    }
    assert_eq!(rig.host.game().unwrap().active_player(), Some(1));
    rig.pump(300);
    rig.network.set_latency(0, 0);
    raw.collect();
    raw.inbox.clear();
    for buttons in [Buttons::LEFT, Buttons::empty()] {
        raw.send(&Message::Input {
            tick: 0,
            input: TickInput {
                buttons,
                commands: Vec::new(),
            },
        });
    }
    for _ in 0..30 {
        rig.tick();
        raw.collect();
    }
    let carrying = raw
        .inbox
        .iter()
        .filter(|message| {
            matches!(message, Message::Frame { input, .. }
                if input.buttons.contains(Buttons::LEFT))
        })
        .count();
    assert_eq!(carrying, 1);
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

struct Watch {
    rig: Rig,
    host_checksums: HashMap<u64, u64>,
    compared: u32,
}

impl Watch {
    fn start() -> Watch {
        Watch::start_with(settings())
    }

    fn start_with(settings: GameSettings) -> Watch {
        let mut rig = Rig::new(settings);
        rig.start_match(2);
        let mut watch = Watch {
            rig,
            host_checksums: HashMap::new(),
            compared: 0,
        };
        watch.until(|game| game.phase() == Phase::Action);
        watch
    }

    fn host(&self) -> &Game {
        self.rig.host.game().unwrap()
    }

    fn stage(&self) -> Option<TimeStage> {
        self.host().time_split().map(|split| split.stage)
    }

    fn tick(&mut self) {
        self.rig.tick();
        let game = self.rig.host.game().unwrap();
        if game.tick().is_multiple_of(CHECKSUM_INTERVAL) {
            self.host_checksums.insert(game.tick(), game.checksum());
        }
    }

    fn compare(&mut self) {
        for client in &self.rig.clients {
            let game = client.game().unwrap();
            if game.tick().is_multiple_of(CHECKSUM_INTERVAL)
                && let Some(expected) = self.host_checksums.get(&game.tick())
            {
                assert_eq!(game.checksum(), *expected, "tick {}", game.tick());
                self.compared += 1;
            }
        }
    }

    fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.tick();
            self.compare();
        }
    }

    fn until(&mut self, done: impl Fn(&Game) -> bool) {
        for _ in 0..STAGE_LIMIT {
            if done(self.host()) {
                return;
            }
            self.tick();
        }
        panic!("never reached: {:?}", self.host().phase());
    }

    fn send(&mut self, buttons: Buttons, commands: Vec<Command>) {
        let active = self.host().active_player().unwrap();
        let input = TickInput { buttons, commands };
        if active == 0 {
            self.rig.host.set_local_input(input);
        } else {
            self.rig.clients[usize::from(active) - 1].set_local_input(input);
        }
        self.run(10);
    }

    fn press(&mut self, button: Buttons) {
        self.send(button, Vec::new());
        self.send(Buttons::empty(), Vec::new());
    }

    fn open_split(&mut self) {
        self.send(
            Buttons::empty(),
            vec![Command::SelectWeapon(WeaponKind::TimePill)],
        );
        self.press(Buttons::FIRE);
        assert_eq!(self.stage(), Some(TimeStage::First));
    }

    fn end_action(&mut self, next: TimeStage) {
        self.run(70);
        self.send(Buttons::empty(), vec![Command::SkipTurn]);
        self.until(|game| {
            game.time_split().is_some_and(|split| split.stage == next)
                && matches!(game.phase(), Phase::Action | Phase::TimeChoice)
        });
    }

    fn stock(&self, unit: u8, weapon: WeaponKind) -> i8 {
        self.host().ammo(unit, weapon)
    }

    fn select(&mut self, weapon: WeaponKind) {
        self.send(Buttons::empty(), vec![Command::SelectWeapon(weapon)]);
        assert_eq!(self.host().selected_weapon(), weapon);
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
                assert!(self.host().rope().is_some());
                self.send(Buttons::LEFT, Vec::new());
                self.send(Buttons::RIGHT, Vec::new());
                self.press(Buttons::JUMP);
            }
            WeaponKind::Drill => {
                self.press(Buttons::FIRE);
                assert!(self.host().drill().is_some());
                for _ in 0..DRILL_SENDS {
                    self.send(Buttons::DOWN | Buttons::RIGHT, Vec::new());
                }
                self.press(Buttons::FIRE);
            }
            _ => {
                if weapon.spec().aiming == Aiming::Target {
                    let shooter = self.host().active_player().unwrap();
                    let x = self
                        .host()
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

    fn assert_identical(&mut self) {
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
    assert_eq!(watch.host().time_split().unwrap().shown, 0);
    watch.run(70);
    watch.press(Buttons::RIGHT);
    assert_eq!(watch.host().time_split().unwrap().shown, 1);
    watch.run(70);
    watch.press(Buttons::FIRE);
    assert_eq!(watch.stage(), None);
    watch.run(130);
    watch.assert_identical();
    assert!(watch.compared >= 10);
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
        watch.run(10);
        watch.rig.clients[0].corrupt_for_test();
        for _ in 0..2 * CHECKSUM_INTERVAL {
            watch.tick();
        }
        watch.rig.pump(500);
        assert_eq!(watch.rig.host.desynced_peers(), 1);
        assert_eq!(watch.stage(), Some(stage));
        watch.assert_identical();
        watch.host_checksums.clear();
        watch.run(130);
        watch.assert_identical();
    }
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
        tick: game.tick(),
        state: compress(&game.save()),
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
        let unit = watch.host().active_unit().unwrap();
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
