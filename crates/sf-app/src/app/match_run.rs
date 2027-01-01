use super::*;
use crate::ambience::Ambience;
use crate::button_reminder::ButtonReminder;
use crate::cloud::Wake;
use crate::fine_aim::FineAim;
use crate::foliage::Foliage;

const FOLIAGE_SEED_SALT: u32 = 0x1EAF_5EED;
const AMBIENCE_SEED_SALT: u32 = 0xA1B1_E4CE;

pub(super) struct MatchRun {
    pub(super) mission: Option<MissionRun>,
    pub(super) seats: Vec<Seat>,
    pub(super) teams: Vec<Team>,
    pub(super) settings: GameSettings,
    pub(super) build: Option<HotSeatBuild>,
    pub(super) source: Option<MatchSource>,
    pub(super) build_ends_ms: u64,
    pub(super) grid: GridView,
    pub(super) scenery: Option<Scenery>,
    pub(super) weather: Weather,
    pub(super) foliage: Foliage,
    pub(super) ambience: Ambience,
    pub(super) wakes: Vec<Wake>,
    pub(super) wake_tick: u64,
    pub(super) camera: Camera,
    pub(super) brush: Brush,
    pub(super) material: Material,
    pub(super) timestep: Timestep,
    pub(super) controls: BattleControls,
    pub(super) haptics: Haptics,
    pub(super) follow: Follow,
    pub(super) effects: Effects,
    pub(super) aim_guide: AimGuideCache,
    pub(super) wall_preview: WallPreviewCache,
    pub(super) power_marks: PowerMarks,
    pub(super) vehicle_hum: VehicleHum,
    pub(super) gun_rattle: GunRattle,
    pub(super) fine_aim: FineAim,
    pub(super) button_reminder: ButtonReminder,
    pub(super) particles: Particles,
    pub(super) ripples: Ripples,
    pub(super) season_banner: Option<(Season, f32)>,
    pub(super) motion: Motion,
    pub(super) tracker: UnitTracker,
    pub(super) reactions: Reactions,
    pub(super) chat: QuickChat,
    pub(super) acknowledged: Option<usize>,
    pub(super) card_for: Option<usize>,
    pub(super) clock: f32,
    pub(super) pan_idle: f32,
    pub(super) spectator: Spectator,
    pub(super) fast_forward: FastForward,
    pub(super) bar_presses: BarPresses,
    pub(super) drag: DragTracker,
    pub(super) intent: CameraIntent,
    pub(super) auto_zoom: AutoZoom,
    pub(super) director: Director,
    pub(super) pointer: PointerGesture,
    pub(super) hud_anim: HudAnim,
    pub(super) seen_round: u32,
    pub(super) scene: MapScene,
    pub(super) scene_round: u32,
    pub(super) whole_scene: MapScene,
    pub(super) stale_view: bool,
    pub(super) rewound: bool,
    pub(super) round_summary: Option<(u32, Option<u8>)>,
    pub(super) match_winner: Option<u8>,
}

pub(super) struct WorldPass<'a> {
    pub(super) sky: Rgba,
    pub(super) grid: &'a GridView,
    pub(super) battle: &'a BattleView,
    pub(super) ui: &'a UiResources,
    pub(super) frame: WorldFrame<'a>,
    pub(super) scenery: Option<(&'a SceneryView, &'a Scenery)>,
}

impl WorldPass<'_> {
    pub(super) fn draw(&self, d: &mut impl RaylibDraw) {
        let camera = self.frame.camera;
        let viewport = self.frame.viewport;
        d.clear_background(color(self.sky));
        draw_stats::section(Category::World);
        self.grid.draw(d, camera, &viewport);
        self.battle.draw_world(d, self.ui, &self.frame);
        if let Some((scenery_view, scenery)) = self.scenery {
            draw_stats::section(Category::Scenery);
            let origin = (viewport.x, viewport.y);
            scenery_view.draw_foreground(d, scenery, camera.zoom, &|cell| {
                let point = camera.cell_to_screen(cell, (viewport.w, viewport.h));
                (point.0 + origin.0, point.1 + origin.1)
            });
        }
    }
}

pub(super) fn canvas_of<'a>(
    build: &'a mut Option<HotSeatBuild>,
    source: &'a mut Option<MatchSource>,
) -> Option<&'a mut BuildCanvas> {
    match build {
        Some(build) => build.canvas_mut(),
        None => source.as_mut()?.canvas_mut(),
    }
}

impl MatchRun {
    pub(super) fn enter_battle(&mut self, screen: (i32, i32)) {
        let grid = self.settings.grid_size();
        let bounded = self.settings.sea_margin() > 0;
        self.camera.set_level(Camera::fit_level(grid, screen));
        keep_in_view(&mut self.camera, grid, screen, bounded);
        self.follow.restart_from(self.camera.center);
        self.pan_idle = MANUAL_PAN_SECONDS;
        self.spectator = Spectator::new();
        self.fast_forward = FastForward::default();
        self.bar_presses = BarPresses::default();
        self.drag = DragTracker::default();
        self.intent = CameraIntent::default();
        self.auto_zoom = AutoZoom::default();
        self.director.reset();
        self.pointer = PointerGesture::default();
        self.hud_anim.snap();
        self.grid.invalidate();
        self.timestep = Timestep::new();
        self.controls.reset();
        self.motion.clear();
        self.particles.clear();
        self.ripples.clear();
        self.ambience.clear();
        self.reactions.clear();
        self.chat.reset();
        self.season_banner = None;
    }

    pub(super) fn reset_view(&mut self) {
        Transients {
            motion: &mut self.motion,
            particles: &mut self.particles,
            ripples: &mut self.ripples,
            reactions: &mut self.reactions,
            effects: &mut self.effects,
            tracker: &mut self.tracker,
            aim_guide: &mut self.aim_guide,
            wall_preview: &mut self.wall_preview,
            power_marks: &mut self.power_marks,
            hud_anim: &mut self.hud_anim,
        }
        .clear();
        self.director.reset();
        self.grid.invalidate();
        self.wakes.clear();
        self.ambience.clear();
        let Some(game) = self.source.as_ref().and_then(MatchSource::game) else {
            return;
        };
        if self.scene_round != game.round() {
            self.scene_round = game.round();
            self.whole_scene = game.scene().clone();
        }
        self.foliage.rebuild(game.world());
        self.scene = self.whole_scene.clone();
        let _ = self.scene.prune(game.world(), game.world().bounds());
    }

    pub(super) fn scores(&self) -> Vec<u8> {
        self.source
            .as_ref()
            .and_then(MatchSource::game)
            .map(|game| game.scores().to_vec())
            .unwrap_or_default()
    }
}

pub(crate) fn keep_in_view(
    camera: &mut Camera,
    grid: (i32, i32),
    screen: (i32, i32),
    bounded: bool,
) {
    camera.set_lowest(Camera::lowest_level(grid, screen, bounded));
    if bounded {
        camera.clamp_inside(grid, screen);
    } else {
        camera.clamp_to(grid);
    }
}

pub(super) fn zone_camera(zone: IRect, viewport: (i32, i32)) -> Camera {
    let size = (zone.max_x - zone.min_x + 1, zone.max_y - zone.min_y + 1);
    let mut camera = Camera::fit(size, viewport);
    camera.center = (
        (zone.min_x + zone.max_x + 1) as f32 / 2.0,
        (zone.min_y + zone.max_y + 1) as f32 / 2.0,
    );
    camera
}

pub(super) fn visible_part(
    rect: (i32, i32, i32, i32),
    viewport: &ViewRect,
) -> Option<(i32, i32, i32, i32)> {
    let left = rect.0.max(viewport.x);
    let top = rect.1.max(viewport.y);
    let right = (rect.0 + rect.2).min(viewport.x + viewport.w);
    let bottom = (rect.1 + rect.3).min(viewport.y + viewport.h);
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

impl App {
    pub(super) fn start_match(&mut self) {
        self.start_match_seeded(self.setup.seed);
    }

    pub(super) fn start_match_seeded(&mut self, seed: u64) {
        let settings = self.setup.settings.sanitized();
        let seats = self.setup.seats.clone();
        let build = HotSeatBuild::new(&self.setup, seed);
        let skins = self.seat_skins(seats.len());
        let skins = resolved_skins(&skins);
        self.new_run(seats, skins, settings, Some(build), None, 0);
    }

    #[cfg(any(debug_assertions, feature = "profile"))]
    pub(super) fn start_showcase(&mut self, request: SceneRequest) {
        let local = LocalMatch::showcase(request);
        let settings = local.game().settings().clone();
        let seats = local.seats().to_vec();
        let skins = resolved_skins(&self.seat_skins(seats.len()));
        let source = MatchSource::Local(Box::new(local));
        self.new_run(seats, skins, settings, None, Some(source), 0);
        let screen = screen_size(&self.rl);
        if let Some(run) = self.run.as_mut() {
            run.enter_battle(screen);
        }
        self.screen = Screen::Battle;
        self.restart_screen_clock();
    }

    pub(super) fn start_playground(&mut self) {
        self.end_playground();
        let mut setup = LocalSetup::new();
        setup.set_seat_count(2);
        setup.seats = vec![Seat::Human, Seat::Human];
        setup.settings.map_size = sf_game::MapSize::Medium;
        setup.settings.terrain = sf_game::TerrainMode::Generated;
        let previous = std::mem::replace(&mut self.setup, setup);
        self.playground = Some(Playground::new(previous, self.launch_theme));
        self.run = None;
        let seed = self.fresh_seed();
        self.start_match_seeded(seed);
    }

    pub(super) fn end_playground(&mut self) {
        if DEV_TOOLS && let Some(playground) = self.playground.take() {
            self.setup = playground.restore_setup;
            self.launch_theme = playground.restore_theme;
        }
    }

    pub(super) fn seat_skins(&self, seats: usize) -> Vec<Skin> {
        self.settings
            .skins
            .seats
            .iter()
            .take(seats)
            .map(|code| Skin::from_code(*code))
            .collect()
    }

    pub(super) fn new_run(
        &mut self,
        seats: Vec<Seat>,
        skins: Vec<Skin>,
        settings: GameSettings,
        build: Option<HotSeatBuild>,
        source: Option<MatchSource>,
        now_ms: u64,
    ) {
        let world_size = settings.grid_size();
        let screen = screen_size(&self.rl);
        let mut camera = Camera::fit(world_size, screen);
        keep_in_view(&mut camera, world_size, screen, settings.sea_margin() > 0);
        let started = self.rl.get_time();
        let mut grid = GridView::new(
            &mut self.rl,
            &self.thread,
            world_size,
            camera.target_size(screen),
        );
        self.log_launch_since("grid create", started);
        grid.set_upload_interval(self.settings.graphics.terrain_interval());
        self.stats = FrameStats::new();
        let material = settings
            .materials
            .first()
            .copied()
            .unwrap_or(Material::Sand);
        let mut brush = Brush::new();
        brush.tool = Tool::Paint(material);
        let started = self.rl.get_time();
        self.battle.set_skins(&mut self.atlas, &skins);
        self.log_launch_since("set skins", started);
        self.run = Some(MatchRun {
            mission: None,
            teams: skins.iter().map(|skin| skin.color).collect(),
            seats,
            build_ends_ms: now_ms + u64::from(settings.build_seconds) * 1000,
            settings,
            build,
            source,
            grid,
            scenery: None,
            weather: Weather::new(WeatherKind::of(self.launch_theme), now_ms),
            foliage: Foliage::new(now_ms as u32 ^ FOLIAGE_SEED_SALT),
            ambience: Ambience::new(now_ms as u32 ^ AMBIENCE_SEED_SALT),
            wakes: Vec::new(),
            wake_tick: 0,
            camera,
            brush,
            material,
            timestep: Timestep::new(),
            controls: BattleControls::with_bindings(self.settings.bindings.clone()),
            haptics: Haptics::default(),
            follow: Follow::new(),
            effects: Effects::new(),
            aim_guide: AimGuideCache::default(),
            wall_preview: WallPreviewCache::default(),
            power_marks: PowerMarks::default(),
            vehicle_hum: VehicleHum::default(),
            gun_rattle: GunRattle::default(),
            fine_aim: FineAim::default(),
            button_reminder: ButtonReminder::default(),
            particles: Particles::default(),
            ripples: Ripples::new(),
            season_banner: None,
            motion: Motion::new(),
            tracker: UnitTracker::new(),
            reactions: Reactions::new((SEED ^ (self.rl.get_time() * 1000.0) as u64) as u32),
            chat: QuickChat::new(),
            acknowledged: None,
            card_for: None,
            clock: 0.0,
            pan_idle: MANUAL_PAN_SECONDS,
            spectator: Spectator::new(),
            fast_forward: FastForward::default(),
            bar_presses: BarPresses::default(),
            drag: DragTracker::default(),
            intent: CameraIntent::default(),
            auto_zoom: AutoZoom::default(),
            director: Director::default(),
            pointer: PointerGesture::default(),
            hud_anim: HudAnim::new(),
            seen_round: 1,
            scene: MapScene::default(),
            scene_round: 0,
            whole_scene: MapScene::default(),
            stale_view: false,
            rewound: false,
            round_summary: None,
            match_winner: None,
        });
    }
}
