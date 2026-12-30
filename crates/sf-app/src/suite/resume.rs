use crate::hotseat::{HotSeatBuild, LocalMatch};
use crate::resume::{Kept, KeptMatch, Play, keepable, waits_for_shot};
use crate::screens::{Screen, SkinTarget};
use crate::setup::{LocalSetup, MAX_SEATS, Seat, SetupField, SetupTab};
use crate::tutorial_layout::TutorialTab;
use sf_core::IVec2;
use sf_game::tutorial::{Level, Subject};
use sf_game::{BotLevel, Landform, MapSize, Phase, TerrainMode, TickInput, WeaponKind};
use sf_sim::Material;

fn setup(seats: Vec<Seat>, terrain: TerrainMode) -> LocalSetup {
    let mut setup = LocalSetup::new();
    setup.set_seat_count(seats.len());
    setup.seats = seats;
    setup.settings.map_size = MapSize::Small;
    setup.settings.terrain = terrain;
    setup.seed = 42;
    setup.tab = SetupTab::Rules;
    setup
}

fn humans() -> Vec<Seat> {
    vec![Seat::Human, Seat::Human]
}

fn bots(level: BotLevel) -> Vec<Seat> {
    vec![Seat::Bot(level), Seat::Bot(level)]
}

fn nested(screen: Screen) -> Screen {
    Screen::Settings(Box::new(Screen::Paused(Box::new(screen))))
}

fn kept(screen: Screen) -> Kept {
    Kept {
        screen,
        setup: setup(humans(), TerrainMode::Drawn),
        join_code: "ABCDEF".to_string(),
        join_name: "Zoé".to_string(),
        tutorial_tab: Some(TutorialTab::Elements),
        build: None,
        game: None,
    }
}

fn with_build(screen: Screen) -> Kept {
    let mut state = kept(screen);
    state.build = Some(HotSeatBuild::new(&state.setup, 7).keep());
    state
}

fn played(seats: Vec<Seat>, ticks: u32) -> LocalMatch {
    let mut local = HotSeatBuild::new(&setup(seats, TerrainMode::Generated), 7).into_match();
    for _ in 0..ticks {
        local.tick(TickInput::default());
    }
    local
}

fn with_game(screen: Screen) -> Kept {
    let mut state = kept(screen);
    let local = played(humans(), 200);
    state.setup = setup(humans(), TerrainMode::Generated);
    state.game = Some(KeptMatch {
        save: local.game().save(),
        seats: local.seats().to_vec(),
        round_summary: Some((1, Some(0))),
        match_winner: Some(1),
    });
    state
}

fn states() -> Vec<Kept> {
    let plain = [
        Screen::Menu,
        Screen::PlayMenu,
        Screen::OnlineMenu,
        Screen::LocalSetup,
        Screen::Tutorial,
        Screen::JoinForm,
        Screen::Mission(Subject::Weapon(WeaponKind::Rocket), Level::Hard),
        Screen::Lesson(Material::Sand),
        Screen::Settings(Box::new(Screen::Menu)),
        Screen::Skins(SkinTarget::Seat(1), Box::new(Screen::LocalSetup)),
        Screen::Skins(SkinTarget::Online, Box::new(Screen::JoinForm)),
        nested(Screen::Mission(
            Subject::Weapon(WeaponKind::Mine),
            Level::Hard,
        )),
        Screen::Paused(Box::new(Screen::Lesson(Material::Rock))),
    ];
    let mut states: Vec<Kept> = plain.into_iter().map(kept).collect();
    states.push(with_build(Screen::Build));
    states.push(with_build(nested(Screen::Build)));
    for screen in [
        Screen::Battle,
        Screen::RoundEnd,
        Screen::MatchEnd,
        Screen::Paused(Box::new(Screen::Battle)),
        nested(Screen::Battle),
        nested(Screen::RoundEnd),
    ] {
        states.push(with_game(screen));
    }
    states
}

#[test]
fn every_kept_screen_survives_the_round_trip() {
    for state in states() {
        let decoded = Kept::decode(&state.encode()).expect("readable");
        assert_eq!(decoded, state, "{:?}", state.screen);
        let revival = decoded.revive().expect("coherent");
        assert_eq!(revival.screen, state.screen);
        assert_eq!(revival.setup, state.setup);
        assert_eq!(revival.join_code, "ABCDEF");
        assert_eq!(revival.join_name, "Zoé");
        assert_eq!(revival.tutorial_tab, Some(TutorialTab::Elements));
    }
}

#[test]
fn the_local_setup_comes_back_with_every_choice() {
    let mut state = kept(Screen::LocalSetup);
    let mut seats = bots(BotLevel::Fort);
    seats.resize(MAX_SEATS, Seat::Human);
    state.setup = setup(seats, TerrainMode::Generated);
    state.setup.settings.vehicles = true;
    state.setup.settings.map.landform = Landform::Twins;
    state.setup.settings.map.great_bridge = true;
    state.setup.tab = SetupTab::Players;
    state.setup.open = Some(SetupField::Seat(MAX_SEATS - 1));
    let chosen = state.setup.clone();
    let revived = Kept::decode(&state.encode()).and_then(Kept::revive);
    assert_eq!(revived.map(|revival| revival.setup), Some(chosen));
}

#[test]
fn the_nested_pause_keeps_its_way_back() {
    let state = with_game(nested(Screen::Battle));
    let revival = Kept::decode(&state.encode()).unwrap().revive().unwrap();
    assert_eq!(revival.screen, nested(Screen::Battle));
    let Play::Match(local) = revival.play else {
        panic!("a match");
    };
    assert_eq!(local.seats(), humans());
    assert_eq!(revival.round_summary, Some((1, Some(0))));
    assert_eq!(revival.match_winner, Some(1));
}

#[test]
fn screens_that_cannot_come_back_are_refused_or_reduced_to_the_menu() {
    for screen in [
        Screen::HostLobby,
        Screen::ClientLobby,
        Screen::Failed("Salon plein".to_string()),
        Screen::Skins(SkinTarget::Online, Box::new(Screen::HostLobby)),
        Screen::Skins(SkinTarget::Online, Box::new(Screen::ClientLobby)),
    ] {
        assert_eq!(keepable(&screen), None, "{screen:?}");
    }
    for screen in [
        Screen::Dev,
        Screen::DevSprites,
        Screen::DevSounds,
        Screen::DevChat,
        Screen::DevBots,
        nested(Screen::Dev),
    ] {
        assert_eq!(keepable(&screen), Some(Screen::Menu), "{screen:?}");
    }
    assert_eq!(
        keepable(&Screen::MissionEnd(
            Subject::Weapon(WeaponKind::Rocket),
            Level::Hard
        )),
        Some(Screen::Mission(
            Subject::Weapon(WeaponKind::Rocket),
            Level::Hard
        ))
    );
    assert_eq!(
        keepable(&Screen::LessonEnd(Material::Sand)),
        Some(Screen::Lesson(Material::Sand))
    );
}

#[test]
fn damaged_data_is_rejected_without_panicking() {
    assert_eq!(Kept::decode(&[]), None);
    for state in [kept(Screen::JoinForm), with_game(Screen::Battle)] {
        let bytes = state.encode();
        assert_eq!(Kept::decode(&bytes).as_ref(), Some(&state));
        let stride = bytes.len() / 100 + 1;
        for length in (0..bytes.len()).step_by(stride) {
            assert_eq!(Kept::decode(&bytes[..length]), None, "{length}");
        }
        for index in (0..bytes.len()).step_by(stride) {
            let mut flipped = bytes.clone();
            flipped[index] ^= 0xFF;
            assert!(
                Kept::decode(&flipped).is_none_or(|decoded| decoded == state),
                "{index}"
            );
        }
        let mut huge = bytes.clone();
        huge[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Kept::decode(&huge), None);
    }
}

#[test]
fn another_version_is_rejected() {
    let bytes = kept(Screen::Menu).encode();
    let mut plain = lz4_flex::decompress_size_prepended(&bytes).unwrap();
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    let at = plain
        .windows(version.len())
        .position(|window| window == version)
        .unwrap();
    plain[at] = b'9';
    assert_eq!(Kept::decode(&lz4_flex::compress_prepend_size(&plain)), None);
}

#[test]
fn incoherent_states_are_not_revived() {
    assert!(kept(Screen::Battle).revive().is_none());
    assert!(kept(Screen::Build).revive().is_none());
    assert!(with_game(Screen::Menu).revive().is_none());
    assert!(with_build(Screen::Battle).revive().is_none());
    let mut broken = with_game(Screen::Battle);
    broken.game.as_mut().unwrap().save.truncate(10);
    assert!(broken.revive().is_none());
    let mut crowded = with_game(Screen::Battle);
    crowded.game.as_mut().unwrap().seats.push(Seat::Human);
    assert!(crowded.revive().is_none());
    let mut seatless = kept(Screen::LocalSetup);
    seatless.setup.seats.clear();
    assert!(seatless.revive().is_none());
    let mut wordy = kept(Screen::JoinForm);
    wordy.join_name = "a".repeat(200);
    assert!(wordy.revive().is_none());
    let mut misplaced = with_build(Screen::Build);
    misplaced.build.as_mut().unwrap().current = Some(5);
    assert!(misplaced.revive().is_none());
    assert!(
        kept(Screen::Paused(Box::new(Screen::Menu)))
            .revive()
            .is_none()
    );
}

fn scribble(build: &mut HotSeatBuild) {
    let canvas = build.canvas_mut().expect("a canvas");
    let zone = canvas.zone();
    let middle = (zone.min_x + zone.max_x) / 2;
    let low = zone.max_y - 30;
    canvas.stroke(
        IVec2 {
            x: middle - 40,
            y: low,
        },
        IVec2 {
            x: middle + 40,
            y: low + 10,
        },
        8,
        Material::Dirt,
    );
}

#[test]
fn a_resumed_drawing_builds_the_same_world() {
    let setup = setup(
        vec![Seat::Human, Seat::Bot(BotLevel::Moyen), Seat::Human],
        TerrainMode::Drawn,
    );
    let mut original = HotSeatBuild::new(&setup, 9);
    scribble(&mut original);
    original.finish_current();
    scribble(&mut original);
    for _ in 0..100 {
        original.tick();
    }
    let mut resumed = HotSeatBuild::resume(&setup, original.keep()).expect("coherent");
    assert_eq!(resumed.current(), Some(2));
    assert_eq!(resumed.ticks_left(), original.ticks_left());
    assert_eq!(
        resumed.canvas_mut().unwrap().filled_cells(),
        original.canvas_mut().unwrap().filled_cells()
    );
    assert_eq!(
        resumed.into_match().game().checksum(),
        original.into_match().game().checksum()
    );
}

#[test]
fn a_resumed_match_plays_on_like_the_original() {
    let mut original = played(humans(), 900);
    let game = sf_game::Game::load(&original.game().save()).unwrap();
    let mut resumed = LocalMatch::resume(game, humans()).expect("seats");
    assert_eq!(resumed.game().checksum(), original.game().checksum());
    for tick in 0..600u32 {
        let input = TickInput {
            buttons: match tick % 200 {
                0..60 => sf_game::Buttons::RIGHT,
                100..130 => sf_game::Buttons::FIRE,
                _ => sf_game::Buttons::empty(),
            },
            commands: Vec::new(),
        };
        original.tick(input.clone());
        resumed.tick(input);
        assert_eq!(
            resumed.game().checksum(),
            original.game().checksum(),
            "{tick}"
        );
    }
    assert!(
        LocalMatch::resume(
            sf_game::Game::load(&original.game().save()).unwrap(),
            bots(BotLevel::Fort).repeat(2)
        )
        .is_none()
    );
}

#[test]
fn a_bot_match_resumed_mid_turn_reaches_its_end() {
    let mut setup = setup(bots(BotLevel::Fort), TerrainMode::Generated);
    setup.settings.units_per_player = 1;
    let mut original = HotSeatBuild::new(&setup, 9).into_match();
    for _ in 0..5000 {
        if original.game().phase() == Phase::Action {
            break;
        }
        original.tick(TickInput::default());
    }
    for _ in 0..30 {
        original.tick(TickInput::default());
    }
    assert_eq!(original.game().phase(), Phase::Action);
    let game = sf_game::Game::load(&original.game().save()).unwrap();
    let mut resumed = LocalMatch::resume(game, setup.seats.clone()).unwrap();
    for _ in 0..150_000 {
        if resumed.game().phase() == Phase::MatchOver {
            break;
        }
        resumed.tick(TickInput::default());
    }
    assert_eq!(resumed.game().phase(), Phase::MatchOver);
}

#[test]
fn only_a_running_battle_waits_for_the_charged_shot() {
    assert!(waits_for_shot(&Screen::Battle, true));
    assert!(!waits_for_shot(&Screen::Battle, false));
    assert!(!waits_for_shot(
        &Screen::Paused(Box::new(Screen::Battle)),
        true
    ));
}
