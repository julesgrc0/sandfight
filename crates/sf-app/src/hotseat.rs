use crate::setup::{LocalSetup, MAX_SEATS, MIN_SEATS, Seat};
#[cfg(any(debug_assertions, feature = "profile"))]
use crate::showcase_scene::{SceneRequest, SceneState, Stage};
use serde::{Deserialize, Serialize};
use sf_core::IRect;
use sf_game::launch::LaunchStep;
use sf_game::mapgen::{generate_scene, generate_shaped};
use sf_game::stress::Script;
use sf_game::{
    Bot, Brains, BuildCanvas, Game, Personality, Phase, Skyline, TerrainMode, TickInput, ZoneData,
    assemble_world, bot_zone_data,
};
use std::sync::Arc;

const TICKS_PER_SECOND: u32 = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptBuild {
    pub seed: u64,
    pub zones: Vec<ZoneData>,
    pub next_seat: usize,
    pub current: Option<usize>,
    pub ticks_left: u32,
    pub drawing: Option<ZoneData>,
}

pub struct HotSeatBuild {
    setup: LocalSetup,
    seed: u64,
    zones: Vec<ZoneData>,
    next_seat: usize,
    current: Option<usize>,
    canvas: Option<BuildCanvas>,
    ticks_left: u32,
}

impl HotSeatBuild {
    pub fn new(setup: &LocalSetup, seed: u64) -> HotSeatBuild {
        let mut build = HotSeatBuild {
            setup: setup.clone(),
            seed,
            zones: Vec::new(),
            next_seat: 0,
            current: None,
            canvas: None,
            ticks_left: 0,
        };
        match setup.settings.terrain {
            TerrainMode::Drawn | TerrainMode::Shaped => build.advance(),
            TerrainMode::Generated => build.next_seat = setup.seats.len(),
        }
        build
    }

    pub fn keep(&self) -> KeptBuild {
        KeptBuild {
            seed: self.seed,
            zones: self.zones.clone(),
            next_seat: self.next_seat,
            current: self.current,
            ticks_left: self.ticks_left,
            drawing: self.canvas.as_ref().map(BuildCanvas::submit),
        }
    }

    pub fn resume(setup: &LocalSetup, kept: KeptBuild) -> Option<HotSeatBuild> {
        let count = setup.seats.len();
        if !(MIN_SEATS..=MAX_SEATS).contains(&count) {
            return None;
        }
        let drawn = setup.settings.terrain.is_handmade();
        let longest = setup.settings.sanitized().build_seconds * TICKS_PER_SECOND;
        let finished = match kept.current {
            Some(index) => {
                let coherent = drawn
                    && setup.seats.get(index) == Some(&Seat::Human)
                    && kept.next_seat == index + 1
                    && (1..=longest).contains(&kept.ticks_left);
                if !coherent {
                    return None;
                }
                index
            }
            None => {
                if kept.next_seat != count || kept.ticks_left != 0 || kept.drawing.is_some() {
                    return None;
                }
                if drawn { count } else { 0 }
            }
        };
        let canvas_of = |index: usize, data: &ZoneData| {
            let zone_seed = kept.seed ^ index as u64;
            let mut canvas = BuildCanvas::new(&setup.settings, count, index, zone_seed);
            canvas.redraw(data).then_some(canvas)
        };
        let zones_fit = kept.zones.len() == finished
            && kept
                .zones
                .iter()
                .enumerate()
                .all(|(index, zone)| canvas_of(index, zone).is_some());
        if !zones_fit {
            return None;
        }
        let canvas = match kept.current {
            Some(index) => Some(canvas_of(index, kept.drawing.as_ref()?)?),
            None => None,
        };
        Some(HotSeatBuild {
            setup: setup.clone(),
            seed: kept.seed,
            zones: kept.zones,
            next_seat: kept.next_seat,
            current: kept.current,
            canvas,
            ticks_left: kept.ticks_left,
        })
    }

    fn advance(&mut self) {
        self.current = None;
        self.canvas = None;
        self.ticks_left = 0;
        let count = self.setup.seats.len();
        while self.next_seat < count {
            let index = self.next_seat;
            self.next_seat += 1;
            let zone_seed = self.seed ^ index as u64;
            match self.setup.seats[index] {
                Seat::Bot(_) => {
                    let data = bot_zone_data(&self.setup.settings, count, index, zone_seed);
                    self.zones.push(data);
                }
                Seat::Human => {
                    self.canvas = Some(BuildCanvas::new(
                        &self.setup.settings,
                        count,
                        index,
                        zone_seed,
                    ));
                    self.current = Some(index);
                    self.ticks_left =
                        self.setup.settings.sanitized().build_seconds * TICKS_PER_SECOND;
                    return;
                }
            }
        }
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    pub fn canvas_mut(&mut self) -> Option<&mut BuildCanvas> {
        self.canvas.as_mut()
    }

    pub fn ticks_left(&self) -> u32 {
        self.ticks_left
    }

    pub fn tick(&mut self) {
        if self.canvas.is_none() {
            return;
        }
        self.ticks_left = self.ticks_left.saturating_sub(1);
        if self.ticks_left == 0 {
            self.finish_current();
        }
    }

    pub fn finish_current(&mut self) {
        let Some(canvas) = self.canvas.take() else {
            return;
        };
        self.zones.push(canvas.submit());
        self.advance();
    }

    pub fn visible_cells(&self) -> Option<IRect> {
        self.canvas.as_ref().map(BuildCanvas::zone)
    }

    pub fn into_match(self) -> LocalMatch {
        self.into_match_timed(&mut || 0.0).0
    }

    pub fn into_match_timed(
        mut self,
        clock: &mut dyn FnMut() -> f64,
    ) -> (LocalMatch, Vec<LaunchStep>) {
        while self.canvas.is_some() {
            self.finish_current();
        }
        let mut steps = Vec::new();
        let mut record = |name: &str, started: f64, ended: f64| {
            steps.push(LaunchStep {
                name: name.to_string(),
                millis: (ended - started) * 1000.0,
            });
        };
        let seats = self.setup.seats.clone();
        let started = clock();
        let (world, buried) = match self.setup.settings.terrain {
            TerrainMode::Generated => generate_scene(&self.setup.settings, seats.len(), self.seed),
            TerrainMode::Drawn => (
                assemble_world(&self.setup.settings, seats.len(), &self.zones, self.seed),
                Vec::new(),
            ),
            TerrainMode::Shaped => {
                let skyline = Skyline::of_zones(&self.setup.settings, seats.len(), &self.zones);
                generate_shaped(&self.setup.settings, seats.len(), &skyline, self.seed)
            }
        };
        let ended = clock();
        record("world", started, ended);
        let started = clock();
        let game = Game::new(self.setup.settings.clone(), seats.len(), &world, self.seed)
            .with_buried_crates(buried);
        let ended = clock();
        record("Game::new", started, ended);
        let started = clock();
        let bots = bots_of(&seats, self.seed);
        let ended = clock();
        record("bots", started, ended);
        let script = None;
        let local = LocalMatch {
            game,
            seats,
            bots,
            script,
            #[cfg(any(debug_assertions, feature = "profile"))]
            stage: None,
        };
        (local, steps)
    }
}

fn bots_of(seats: &[Seat], seed: u64) -> Vec<Option<Bot>> {
    seats
        .iter()
        .enumerate()
        .map(|(index, seat)| match seat {
            Seat::Bot(level) => Some(Bot::new(index as u8, *level, seed ^ index as u64)),
            Seat::Human => None,
        })
        .collect()
}

pub struct LocalMatch {
    game: Game,
    seats: Vec<Seat>,
    bots: Vec<Option<Bot>>,
    script: Option<Script>,
    #[cfg(any(debug_assertions, feature = "profile"))]
    stage: Option<Stage>,
}

impl LocalMatch {
    #[cfg(any(debug_assertions, feature = "profile"))]
    pub fn showcase(request: SceneRequest) -> LocalMatch {
        let (game, stage) = Stage::open(request);
        let seats = vec![Seat::Human; game.scores().len()];
        let bots = bots_of(&seats, request.seed);
        LocalMatch {
            game,
            seats,
            bots,
            script: None,
            stage: Some(stage),
        }
    }

    pub fn resume(game: Game, seats: Vec<Seat>) -> Option<LocalMatch> {
        if seats.len() != game.scores().len() {
            return None;
        }
        let bots = bots_of(&seats, game.world().seed());
        Some(LocalMatch {
            game,
            seats,
            bots,
            script: None,
            #[cfg(any(debug_assertions, feature = "profile"))]
            stage: None,
        })
    }

    pub fn seats(&self) -> &[Seat] {
        &self.seats
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn personality(&self, player: u8) -> Option<Personality> {
        self.bots
            .get(usize::from(player))
            .and_then(Option::as_ref)
            .map(Bot::personality)
    }

    pub fn bot(&self, player: u8) -> Option<&Bot> {
        self.bots.get(usize::from(player)).and_then(Option::as_ref)
    }

    pub fn set_brains(&mut self, brains: Arc<Brains>) {
        for bot in self.bots.iter_mut().flatten() {
            bot.set_brains(brains.clone());
        }
    }

    pub fn active_seat(&self) -> Option<Seat> {
        let player = usize::from(self.game.active_player()?);
        self.seats.get(player).copied()
    }

    pub fn play_script(&mut self, script: Script) {
        self.script = Some(script);
    }

    pub fn tick(&mut self, human: TickInput) {
        self.apply_script();
        let seen = self.game.events().len();
        #[cfg(any(debug_assertions, feature = "profile"))]
        let input = self
            .staged_input()
            .unwrap_or_else(|| self.input_for_tick(human));
        #[cfg(not(any(debug_assertions, feature = "profile")))]
        let input = self.input_for_tick(human);
        self.game.step(&input);
        let added = self.game.events().get(seen..).unwrap_or_default();
        for bot in self.bots.iter_mut().flatten() {
            bot.observe(added, &self.game);
        }
        #[cfg(any(debug_assertions, feature = "profile"))]
        if let Some(stage) = self.stage.as_mut() {
            stage.observe(&self.game, added);
        }
    }

    #[cfg(any(debug_assertions, feature = "profile"))]
    pub fn scene_state(&self) -> Option<SceneState> {
        self.stage.as_ref().map(Stage::state)
    }

    #[cfg(any(debug_assertions, feature = "profile"))]
    fn staged_input(&mut self) -> Option<TickInput> {
        let stage = self.stage.as_mut()?;
        Some(stage.input(&mut self.game))
    }

    fn apply_script(&mut self) {
        if !sf_profile::ENABLED || self.game.phase() == Phase::MatchOver {
            return;
        }
        if let Some(script) = self.script.as_mut() {
            let tick = u32::try_from(self.game.tick()).unwrap_or(u32::MAX);
            script.apply(&mut self.game, tick);
        }
    }

    fn input_for_tick(&mut self, human: TickInput) -> TickInput {
        let controlled = matches!(
            self.game.phase(),
            Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::TimeChoice
        );
        let Some(player) = self.game.active_player().map(usize::from) else {
            return TickInput::default();
        };
        if !controlled {
            return TickInput::default();
        }
        match self.bots.get_mut(player) {
            Some(Some(bot)) => bot.input(&self.game),
            _ => human,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::mapgen::generate;
    use sf_game::stress::{self, PLAYERS, Scenario, StressConfig, observe};
    use sf_game::{BotLevel, Buttons, Command, GameEvent, MapSize, WeaponKind};
    use sf_game::{bot_zone, zone_rect};
    use sf_sim::Material;

    fn setup(seats: Vec<Seat>) -> LocalSetup {
        let mut setup = LocalSetup::new();
        setup.set_seat_count(seats.len());
        setup.seats = seats;
        setup.settings.map_size = MapSize::Small;
        setup.settings.terrain = TerrainMode::Drawn;
        setup
    }

    fn shaped(seats: Vec<Seat>) -> LocalSetup {
        let mut shaped = setup(seats);
        shaped.settings.terrain = TerrainMode::Shaped;
        shaped
    }

    #[test]
    fn bots_and_humans_draw_the_skyline_of_one_natural_map() {
        let setup = shaped(vec![Seat::Bot(BotLevel::Faible), Seat::Human]);
        let mut build = HotSeatBuild::new(&setup, 11);
        assert_eq!(build.current(), Some(1));
        let canvas = build.canvas_mut().expect("canvas");
        assert!(canvas.is_skyline());
        canvas.reshape(3);
        let local = build.into_match();
        assert_eq!(local.game.world().width(), setup.settings.grid_size().0);
        assert!(local.game.world().count(Material::Water) > 0);
    }

    #[test]
    fn a_kept_skyline_is_resumed_as_it_was() {
        let setup = shaped(vec![Seat::Human, Seat::Human]);
        let mut build = HotSeatBuild::new(&setup, 11);
        build.canvas_mut().expect("canvas").reshape(3);
        build.tick();
        let kept = build.keep();
        let resumed = HotSeatBuild::resume(&setup, kept.clone()).expect("resumed");
        assert_eq!(resumed.keep(), kept);
    }

    fn fire() -> TickInput {
        TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        }
    }

    #[test]
    fn bots_build_instantly_and_humans_in_order() {
        let setup = setup(vec![
            Seat::Bot(BotLevel::Faible),
            Seat::Human,
            Seat::Bot(BotLevel::Moyen),
            Seat::Human,
        ]);
        let mut build = HotSeatBuild::new(&setup, 7);
        assert_eq!(build.current(), Some(1));
        build.finish_current();
        assert_eq!(build.current(), Some(3));
        build.finish_current();
        assert_eq!(build.current(), None);
        assert!(build.canvas_mut().is_none());
        let mut local = build.into_match();
        for _ in 0..5000 {
            if local.game().units().len() == 8 {
                break;
            }
            local.tick(TickInput::default());
        }
        assert_eq!(local.game().units().len(), 8);
    }

    #[test]
    fn generated_terrain_skips_every_build() {
        let mut generated = setup(vec![Seat::Human, Seat::Human]);
        generated.settings.terrain = TerrainMode::Generated;
        let mut build = HotSeatBuild::new(&generated, 7);
        assert_eq!(build.current(), None);
        assert!(build.canvas_mut().is_none());
        assert_eq!(build.visible_cells(), None);
        let mut local = build.into_match();
        for _ in 0..5000 {
            if local.game().units().len() == 4 {
                break;
            }
            local.tick(TickInput::default());
        }
        assert_eq!(local.game().units().len(), 4);
        assert!(local.game().world().count(Material::Dirt) > 0);
    }

    #[test]
    fn into_match_reports_its_launch_steps() {
        let mut generated = setup(vec![Seat::Human, Seat::Bot(BotLevel::Moyen)]);
        generated.settings.terrain = TerrainMode::Generated;
        let mut now = 0.0;
        let mut clock = || {
            now += 0.002;
            now
        };
        let (local, steps) = HotSeatBuild::new(&generated, 21).into_match_timed(&mut clock);
        let names: Vec<&str> = steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(names, ["world", "Game::new", "bots"]);
        assert!(steps.iter().all(|step| step.millis > 0.0));
        assert_eq!(
            local.game().checksum(),
            HotSeatBuild::new(&generated, 21)
                .into_match()
                .game()
                .checksum()
        );
    }

    #[test]
    fn generated_matches_are_reproducible_per_seed() {
        let mut generated = setup(vec![Seat::Human, Seat::Bot(BotLevel::Moyen)]);
        generated.settings.terrain = TerrainMode::Generated;
        let first = HotSeatBuild::new(&generated, 21).into_match();
        let second = HotSeatBuild::new(&generated, 21).into_match();
        let other = HotSeatBuild::new(&generated, 22).into_match();
        assert_eq!(first.game().checksum(), second.game().checksum());
        assert_ne!(first.game().checksum(), other.game().checksum());
    }

    #[test]
    fn build_timer_finishes_the_seat() {
        let mut setup = setup(vec![Seat::Human, Seat::Human]);
        setup.settings.build_seconds = 15;
        let mut build = HotSeatBuild::new(&setup, 3);
        assert_eq!(build.ticks_left(), 15 * 60);
        for _ in 0..(15 * 60 - 1) {
            build.tick();
        }
        assert_eq!(build.current(), Some(0));
        assert_eq!(build.ticks_left(), 1);
        build.tick();
        assert_eq!(build.current(), Some(1));
        assert_eq!(build.ticks_left(), 15 * 60);
        for _ in 0..(15 * 60) {
            build.tick();
        }
        assert_eq!(build.current(), None);
        assert_eq!(build.ticks_left(), 0);
    }

    #[test]
    fn build_view_hides_other_zones() {
        let setup = setup(vec![Seat::Human, Seat::Human]);
        let (width, height) = setup.settings.sanitized().map_size.dimensions();
        let mut build = HotSeatBuild::new(&setup, 5);
        assert_eq!(build.visible_cells(), Some(zone_rect(width, height, 2, 0)));
        assert_eq!(
            build.canvas_mut().map(|canvas| canvas.zone()),
            build.visible_cells()
        );
        build.finish_current();
        assert_eq!(build.visible_cells(), Some(zone_rect(width, height, 2, 1)));
        build.finish_current();
        assert_eq!(build.visible_cells(), None);
    }

    fn column_heights(rect: IRect, map_height: i32, seed: u64) -> Vec<i32> {
        let mut tops: Vec<Option<i32>> = vec![None; (rect.max_x - rect.min_x + 1) as usize];
        for (position, _) in bot_zone(rect, map_height, seed) {
            if (rect.min_x..=rect.max_x).contains(&position.x) {
                let top = &mut tops[(position.x - rect.min_x) as usize];
                *top = Some(top.map_or(position.y, |known| known.min(position.y)));
            }
        }
        tops.into_iter()
            .map(|top| map_height - top.unwrap())
            .collect()
    }

    fn drawn_rect() -> IRect {
        IRect {
            min_x: 100,
            min_y: 0,
            max_x: 399,
            max_y: 299,
        }
    }

    #[test]
    fn bot_zone_is_smooth() {
        for seed in 0..40u64 {
            let heights = column_heights(drawn_rect(), 300, seed);
            for pair in heights.windows(2) {
                assert!((pair[0] - pair[1]).abs() <= 2, "seed {seed}");
            }
            for triple in heights.windows(3) {
                let peak = triple[1] - triple[0].max(triple[2]);
                assert!(peak <= 2, "seed {seed}");
            }
        }
    }

    #[test]
    fn bot_zone_is_deterministic() {
        assert_eq!(
            bot_zone(drawn_rect(), 300, 9),
            bot_zone(drawn_rect(), 300, 9)
        );
        assert_ne!(
            bot_zone(drawn_rect(), 300, 9),
            bot_zone(drawn_rect(), 300, 10)
        );
    }

    #[test]
    fn bot_zone_stays_within_its_height_band() {
        for seed in 0..40u64 {
            for height in column_heights(drawn_rect(), 300, seed) {
                assert!((90..=180).contains(&height), "seed {seed} height {height}");
            }
        }
    }

    #[test]
    fn bot_zone_stays_inside_its_rect() {
        let rect = zone_rect(480, 270, 3, 1);
        let cells = bot_zone(rect, 270, 42);
        assert!(!cells.is_empty());
        for (position, _) in &cells {
            assert!(position.x >= rect.min_x && position.x <= rect.max_x);
            assert!(position.y >= rect.min_y && position.y <= rect.max_y);
        }
        assert!(cells.iter().any(|(_, mat)| *mat == Material::Rock));
        assert!(cells.iter().any(|(_, mat)| *mat == Material::Dirt));
        assert_eq!(cells, bot_zone(rect, 270, 42));
    }

    fn match_with(seats: Vec<Seat>, seed: u64) -> LocalMatch {
        HotSeatBuild::new(&setup(seats), seed).into_match()
    }

    #[test]
    fn seats_drive_the_right_inputs() {
        let seats = vec![Seat::Human, Seat::Bot(BotLevel::Moyen)];
        let mut held = match_with(seats.clone(), 11);
        let mut idle = match_with(seats, 11);
        let mut bot_turn_ticks = 0;
        for _ in 0..20_000 {
            if held.active_seat() == Some(Seat::Bot(BotLevel::Moyen))
                && held.game().phase() == Phase::Action
            {
                bot_turn_ticks += 1;
                held.tick(fire());
                idle.tick(TickInput::default());
                assert_eq!(held.game().tick(), idle.game().tick());
                assert_eq!(held.game().projectiles(), idle.game().projectiles());
                assert_eq!(held.game().units(), idle.game().units());
            } else {
                held.tick(TickInput::default());
                idle.tick(TickInput::default());
            }
            if bot_turn_ticks > 0 && held.active_seat() == Some(Seat::Human) {
                break;
            }
        }
        assert!(bot_turn_ticks > 0);
        assert_eq!(held.active_seat(), Some(Seat::Human));
    }

    #[test]
    fn a_human_can_choose_a_future() {
        let mut local = match_with(vec![Seat::Human, Seat::Human], 3);
        let mut ticks = 0;
        while local.game().phase() != Phase::Action && ticks < 5000 {
            local.tick(TickInput::default());
            ticks += 1;
        }
        let order = |command| TickInput {
            buttons: Buttons::empty(),
            commands: vec![command],
        };
        local.tick(order(Command::SelectWeapon(WeaponKind::TimePill)));
        local.tick(fire());
        for _ in 0..2 {
            let stage = local.game().time_split().map(|split| split.stage);
            local.tick(order(Command::SkipTurn));
            let mut ticks = 0;
            while local.game().time_split().map(|split| split.stage) == stage && ticks < 5000 {
                local.tick(TickInput::default());
                ticks += 1;
            }
        }
        assert_eq!(local.game().phase(), Phase::TimeChoice);
        local.tick(TickInput {
            buttons: Buttons::LEFT,
            commands: Vec::new(),
        });
        assert_eq!(local.game().time_split().map(|split| split.shown), Some(0));
    }

    fn counted_shots(local: &LocalMatch) -> u32 {
        let bot = local.bots[1].as_ref().expect("a bot");
        let human = bot.memory().rival(0);
        human.direct + human.lobbed + human.close
    }

    #[test]
    fn bots_watch_the_whole_match() {
        for ticks_per_frame in [1, 4] {
            for drains in [true, false] {
                let mut local = match_with(vec![Seat::Human, Seat::Bot(BotLevel::Faible)], 11);
                let mut events = Vec::new();
                let mut fired_turns = 0;
                let mut held = 0;
                for _ in 0..40_000 {
                    for _ in 0..ticks_per_frame {
                        let human = local.active_seat() == Some(Seat::Human)
                            && local.game().phase() == Phase::Action;
                        held = if human { held + 1 } else { 0 };
                        let input = if (10..30).contains(&held) {
                            fire()
                        } else {
                            TickInput::default()
                        };
                        if held == 10 {
                            fired_turns += 1;
                        }
                        local.tick(input);
                    }
                    if drains {
                        events.extend(local.game_mut().drain_events());
                    }
                    if fired_turns >= 3 || local.game().phase() == Phase::MatchOver {
                        break;
                    }
                }
                for _ in 0..200 {
                    local.tick(TickInput::default());
                }
                events.extend(local.game_mut().drain_events());
                let human_unit = |id: u8| {
                    local
                        .game()
                        .units()
                        .iter()
                        .any(|unit| unit.id == id && unit.player == 0)
                };
                let shots = events
                    .iter()
                    .filter(|event| {
                        matches!(event, GameEvent::WeaponFired { unit, .. } if human_unit(*unit))
                    })
                    .count() as u32;
                assert!(shots >= 2, "{ticks_per_frame} {drains} {shots}");
                assert_eq!(counted_shots(&local), shots, "{ticks_per_frame} {drains}");
            }
        }
    }

    #[test]
    fn a_scripted_match_repeats_the_stress_scenario() {
        if !sf_profile::ENABLED {
            return;
        }
        let config = StressConfig {
            size: MapSize::Small,
            seed: 11,
            ticks: 200,
        };
        let mut expected = 0;
        observe(Scenario::Explosions, config, &mut |game, _| {
            expected = game.checksum();
        });
        let settings = stress::settings(config.size);
        let world = generate(&settings, PLAYERS, config.seed);
        let mut local = LocalMatch {
            game: Game::new(settings, PLAYERS, &world, config.seed),
            seats: vec![Seat::Bot(BotLevel::Moyen); PLAYERS],
            bots: (0..PLAYERS)
                .map(|player| {
                    let seed = config.seed ^ player as u64;
                    Some(Bot::new(player as u8, BotLevel::Moyen, seed))
                })
                .collect(),
            script: None,
            stage: None,
        };
        local.play_script(Script::new(Scenario::Explosions, config.seed));
        for _ in 0..config.ticks {
            local.tick(TickInput::default());
        }
        assert_eq!(local.game().checksum(), expected);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn two_bots_play_a_local_match_to_the_end() {
        let mut local = match_with(
            vec![Seat::Bot(BotLevel::Moyen), Seat::Bot(BotLevel::Moyen)],
            9,
        );
        let mut ticks = 0;
        while local.game().phase() != Phase::MatchOver && ticks < 150_000 {
            local.tick(TickInput::default());
            ticks += 1;
        }
        assert_eq!(local.game().phase(), Phase::MatchOver);
    }
}
