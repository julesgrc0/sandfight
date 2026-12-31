use super::*;

#[cfg(target_os = "emscripten")]
pub(super) fn launch_timings_requested() -> bool {
    crate::launch_log::timings_requested(&crate::web::page_search())
}

#[cfg(not(target_os = "emscripten"))]
pub(super) fn launch_timings_requested() -> bool {
    false
}

#[cfg(target_os = "emscripten")]
pub(super) fn launch_stress_requested() -> bool {
    crate::launch_log::stress_requested(&crate::web::page_search())
}

#[cfg(not(target_os = "emscripten"))]
pub(super) fn launch_stress_requested() -> bool {
    false
}

#[cfg(target_os = "emscripten")]
pub(super) fn launch_record_plan() -> Result<Option<RecordPlan>, String> {
    if !sf_profile::ENABLED {
        return Ok(None);
    }
    RecordPlan::from_pairs(&profile::query_pairs(&crate::web::page_search()))
}

#[cfg(not(target_os = "emscripten"))]
pub(super) fn launch_record_plan() -> Result<Option<RecordPlan>, String> {
    Ok(None)
}

#[cfg(all(target_os = "emscripten", any(debug_assertions, feature = "profile")))]
pub(super) fn launch_scene_request() -> Option<SceneRequest> {
    SceneRequest::from_search(&crate::web::page_search()).unwrap_or_else(|reason| {
        println!("{reason}");
        None
    })
}

#[cfg(all(
    not(target_os = "emscripten"),
    any(debug_assertions, feature = "profile")
))]
pub(super) fn launch_scene_request() -> Option<SceneRequest> {
    None
}

#[cfg(all(target_os = "emscripten", any(debug_assertions, feature = "profile")))]
pub(super) fn launch_level_request() -> Option<LevelRequest> {
    LevelRequest::from_search(&crate::web::page_search()).unwrap_or_else(|reason| {
        println!("{reason}");
        None
    })
}

#[cfg(all(
    not(target_os = "emscripten"),
    any(debug_assertions, feature = "profile")
))]
pub(super) fn launch_level_request() -> Option<LevelRequest> {
    None
}

#[cfg(any(debug_assertions, feature = "profile"))]
impl App {
    pub(super) fn open_level(&mut self, request: LevelRequest) {
        self.screen = Screen::Tutorial;
        self.dispatch(match request {
            LevelRequest::Mission(subject, level) => ScreenEvent::StartMission(subject, level),
            LevelRequest::Lesson(element) => ScreenEvent::StartLesson(element),
        });
    }
}

#[cfg(not(target_os = "emscripten"))]
pub(super) fn timed<T>(_rl: &RaylibHandle, run: impl FnOnce() -> T) -> (T, f32) {
    let start = std::time::Instant::now();
    let result = run();
    (result, start.elapsed().as_secs_f32() * 1000.0)
}

#[cfg(target_os = "emscripten")]
pub(super) fn timed<T>(rl: &RaylibHandle, run: impl FnOnce() -> T) -> (T, f32) {
    let start = rl.get_time();
    let result = run();
    (result, ((rl.get_time() - start) * 1000.0) as f32)
}

fn stress_setup() -> LocalSetup {
    let mut setup = LocalSetup::new();
    setup.set_seat_count(4);
    setup.seats = vec![Seat::Bot(sf_game::BotLevel::Fort); 4];
    setup.settings.map_size = sf_game::MapSize::Huge;
    setup.settings.terrain = sf_game::TerrainMode::Generated;
    setup.settings.units_per_player = 4;
    setup
}

pub(super) fn record_setup(size: sf_game::MapSize) -> LocalSetup {
    let mut setup = LocalSetup::new();
    setup.set_seat_count(stress::PLAYERS);
    setup.seats = vec![Seat::Bot(sf_game::BotLevel::Fort); stress::PLAYERS];
    setup.settings = stress::settings(size);
    setup
}

#[cfg(not(target_os = "emscripten"))]
fn bench_setup() -> LocalSetup {
    let mut setup = LocalSetup::new();
    setup.set_seat_count(4);
    setup.seats = vec![Seat::Bot(sf_game::BotLevel::Moyen); 4];
    setup.settings.map_size = sf_game::MapSize::Huge;
    setup.settings.terrain = sf_game::TerrainMode::Drawn;
    setup
}

impl App {
    pub fn follow_launch_link(&mut self) {
        let Some(link) =
            platform::take_launch_link().and_then(|text| sf_net::JoinLink::parse(&text).ok())
        else {
            return;
        };
        platform::report_link();
        if !IS_MOBILE {
            self.enter_link(&link, LinkChoice::Join);
            return;
        }
        let playing = self.run.is_some() || self.lesson.is_some();
        let busy = link_busy(&self.screen, playing, self.online.is_some());
        let server = net_backend::default_server();
        match link_choice(&link, self.room.as_ref(), busy, &server) {
            LinkChoice::Nothing => self.link_question = None,
            LinkChoice::Ask => {
                self.link_question = Some(link);
                self.nav_screen = None;
            }
            choice => self.enter_link(&link, choice),
        }
    }

    pub(super) fn start_stress_match(&mut self) {
        self.setup = stress_setup();
        self.run = None;
        self.screen = Screen::Build;
        self.start_match_seeded(STRESS_SEED);
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn start_bench_match(
        &mut self,
        graphics: GraphicsSettings,
        seed: u64,
        scenery: bool,
    ) {
        self.bench_scenery = scenery;
        self.settings.graphics = graphics;
        self.apply_graphics();
        self.setup = bench_setup();
        self.run = None;
        self.screen = Screen::Build;
        self.probe = Some(BenchProbe::new(crate::bench::WARMUP_SECONDS));
        self.start_match_seeded(seed);
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn bench_elapsed(&self) -> f32 {
        self.probe.as_ref().map_or(0.0, BenchProbe::elapsed)
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn finish_bench_match(&mut self) -> Option<BenchProbe> {
        self.run = None;
        self.screen = Screen::Menu;
        self.bench_scenery = true;
        self.probe.take()
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn start_bench_menu(&mut self, graphics: GraphicsSettings, backdrop_visible: bool) {
        self.settings.graphics = graphics;
        self.apply_graphics();
        self.run = None;
        self.screen = Screen::Menu;
        self.backdrop.configure_bench(backdrop_visible);
        self.menu_probe = Some(MenuProbe::new(crate::bench::WARMUP_SECONDS));
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn bench_menu_elapsed(&self) -> f32 {
        self.menu_probe.as_ref().map_or(0.0, MenuProbe::elapsed)
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn finish_bench_menu(&mut self) -> Option<MenuProbe> {
        self.backdrop.reset_bench();
        self.menu_probe.take()
    }

    pub(super) fn record_menu_frame(&mut self) {
        let seconds = self.rl.get_frame_time();
        if let Some(probe) = self.menu_probe.as_mut() {
            let (update_ms, draw_ms) = self.backdrop.timings_ms();
            probe.record(seconds, update_ms, draw_ms);
        }
    }

    pub(super) fn logs_launch(&self) -> bool {
        self.launch_timings || self.probe.is_some() || self.settings.graphics.show_stats
    }

    pub(super) fn log_launch_since(&self, label: &str, started: f64) {
        if self.logs_launch() {
            crate::launch_log::report(label, (self.rl.get_time() - started) * 1000.0);
        }
    }
}
