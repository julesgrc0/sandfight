use crate::access::{Access, AccessWatch};
use crate::aim_guide::{AimGuideCache, PowerMarks, WallPreviewCache, crate_message};
use crate::anim::{INSTANT_SECONDS, motion_dt};
use crate::audio::SoundBank;
use crate::backdrop::{self, Backdrop};
use crate::battle_view::{
    BattleView, Blend, ChatMenuView, HudFrame, WorldFrame, plane_spots, world_text_scale,
};
use crate::battle_zoom::{ZoomSource, zoom_camera};
use crate::bench::{BenchProbe, FrameSample, MenuProbe};
use crate::bindings::Action;
use crate::brush::{Brush, Stroke, Tool};
use crate::camera::{Camera, PanMotion};
use crate::camera_mode::{CameraIntent, PointerGesture, Tracking, TurnFacts};
use crate::chat_table::QuickMessage;
use crate::controls::BattleControls;
use crate::cues::{VehicleHum, cues_for_tick, match_end_cue, timer_cue};
use crate::dev::DEV_TOOLS;
use crate::dev::chat_view::ChatEvent;
use crate::dev::playground::Playground;
use crate::dev::playground_view::{OverlayFrame, draw_overlays, draw_panel, playground_layout};
use crate::dev::session::DevSession;
use crate::dev::sound_view::SoundEvent;
use crate::dev::source::SpriteSource;
use crate::dev::sprite_view::{FrameContext, LeaveChoice, ViewEvent, draw_leave_dialog};
#[cfg(any(debug_assertions, feature = "profile"))]
use crate::dev::{
    room::{LocalRole, RoomPlan, SimulatedRoom},
    room_view::{draw_room_panel, room_layout},
};
use crate::dialog::{
    LINK_QUESTION, LINK_QUESTION_JOIN, LINK_QUESTION_STAY, draw_choice_dialog, link_question_layout,
};
use crate::director::Director;
use crate::draw_stats::{self, Category, CountingDraw};
use crate::effects::Effects;
use crate::effects::WRECK_SHAKE;
use crate::escape::EscapeLatch;
use crate::fast_forward::{FastForward, out_of_budget};
use crate::follow::{Follow, active_unit_center, on_the_move, shot_in_flight, transport_in_view};
use crate::framing::{AutoZoom, plane_framing};
use crate::gamepad::{
    Capture, Gamepad, PadFrame, PadState, PadTracker, captured_button, cursor_step, pause_requested,
};
use crate::gfx::{GridView, battle_grid, color, faded, rgba_texture};
use crate::graphics::{FpsLimit, GraphicsSettings, IS_WEB, ParticleLevel, Preset};
use crate::hardware::{Hardware, KeyboardPresence};
use crate::hints::{Controls, Device, hatch_action};
use crate::hotseat::{HotSeatBuild, LocalMatch};
use crate::hud::{
    player_name, round_title, score_lines, team_totals, timer_is_urgent, timer_seconds,
    winner_label,
};
use crate::hud_anim::HudAnim;
use crate::input::{ALL_KEYS, ARROW_PAN_CELLS, Command, FrameInput, commands};
use crate::interp::Motion;
use crate::key_names::{KeyNames, read_layout};
use crate::keymap::keyboard_key;
use crate::layout::{
    GestureStep, Insets, Layout, PanelGesture, PanelView, Rect as ViewRect, ScrollbarGrab,
    inset_layout, layout, ui_scale, wheel_scroll,
};
use crate::links::{LinkChoice, Room, link_busy, link_choice, link_entry};
use crate::liquids::LiquidTints;
use crate::list_scroll::{ListFrame, ListScroll, ScrollInput};
use crate::look::Look;
use crate::map_preview::{MapPreview, PreviewKey, fitted, shown_columns};
use crate::match_source::MatchSource;
use crate::menu_plan::MenuMetrics;
use crate::mission_framing::chip_size;
use crate::mission_layout::hatch_chip;
use crate::nav::{Dir, NavInput};
use crate::nearby;
#[cfg(not(target_os = "emscripten"))]
use crate::nearby::NearbyBrowser;
use crate::net_backend::{self, AppTransport};
use crate::online::{
    Invite, OnlineMatch, OnlinePhase, connect_hint_due, join_form_state, lobby_rows, lobby_skins,
    paste_invitation, paste_offered,
};
use crate::pad_needs::{PadMoment, PadNeeds, pad_show};
use crate::particles::{DUST_COLORS, FLAME_COLORS};
use crate::particles::{Particles, XorShift, palette_from_rgba};
use crate::platform::{self, IS_MOBILE};
use crate::profile::{self, NetPlan, RecordPlan};
use crate::quick_chat::{MenuInput, QuickChat, hotseat_sender, message_count, row_text};
use crate::reactions::{Reactions, surroundings};
use crate::reveal::{MENU_STAGGER_SECONDS, Reveal, RevealStyle, screen_fade_alpha};
use crate::ripples::{RippleMode, Ripples, Swimmer, blast_surface, surface_row};
use crate::safe_layout::SafeScreen;
use crate::scene_view::{draw_bridge, draw_decor, dust_palette};
use crate::scenery::{Scenery, SceneryConfig, SceneryInput, open_sea_runs};
use crate::scenery_view::SceneryView;
use crate::screens::{
    DEV_ITEMS, MenuItem, Screen, ScreenEvent, SkinTarget, menu_items, next_screen, online_items,
    play_focus, play_items, resume_event,
};
use crate::season_view::{BANNER_SECONDS, draw_banner};
use crate::settings::{self, Settings};
use crate::settings_screen::{
    SettingsState, SettingsTab, captured, released_notice, settings_layout, zoom_slider_track,
};
use crate::setup::{LocalSetup, Seat, SetupAction, SetupTab};
use crate::setup_layout::{SetupContent, SetupLayout, setup_layout};
use crate::sharp_shader::SharpShader;
use crate::skin_preview::{Pose, SkinPreviews};
use crate::skin_screen::{apply_edit, random_skin, shows_canopy};
use crate::skins::{player_color, resolved_skins, winner_color};
use crate::spectator::{
    BarHit, BarView, CameraMode, DragTracker, Spectator, living_players, local_can_act, watching,
};
use crate::sprite_atlas::{Sprite, SpriteAtlas};
use crate::sprites::UnitTracker;
use crate::stage_camera::StageMode;
use crate::stats::{Census, FrameStats, battle_lines, frame_bars};
use crate::text_bridge::{encode_fields, form_fields, merge_fields};
use crate::theme::theme;
use crate::time_shader::{TimeFrame, TimeScreen, time_look};
use crate::time_view::{TimeOverlay, TimeOverlayView, Transients, draw_time_overlay, visible_from};
use crate::timestep::Timestep;
use crate::touch::{PadControl, PadPart, pad_parts};
use crate::touch_view::{BarPresses, PadSpec, PadView, TouchRuntime, draw_beacons, draw_pad};
use crate::tutorial_layout::TutorialTab;
use crate::ui::{
    BuildAction, BuildPanelState, ClientLobbyAction, ClientLobbyView, JoinFormAction, JoinFormView,
    LobbyView, MarkView, MenuButton, ResultCard, SettingsAction, SettingsView, SetupView,
    SkinAction, SkinView, TextEntry, UiResources, overlay_lines,
};
#[cfg(not(target_os = "emscripten"))]
use crate::ui::{NearbyListAction, NearbyListView};
use crate::vehicle_view::damage_anchor;
use crate::vehicle_view::shell_blast;
use crate::volume::Volume;
use crate::waiting_view::draw_waiting;
use crate::weather::{Weather, WeatherKind};
#[cfg(target_os = "emscripten")]
use crate::web::Picked;
use crate::widget_style::Emphasis;
use crate::zoom_sensitivity::{ZoomAccumulator, zoom_amount};
use raylib::prelude::*;
use sf_assets::skin::{Skin, SkinCode};
use sf_assets::{Icon, Rgba, RgbaImage, Sfx, Team};
use sf_core::{IRect, IVec2};
use sf_game::BuildCanvas;
use sf_game::stress::{self, Script};
use sf_game::tutorial::PUPIL;
use sf_game::{
    Buttons, Game, GameEvent, GameSettings, MapScene, Phase, Season, TerrainMode, TickInput,
    TimeStage, VehicleKind, WIND_MAX,
};
use sf_game::{Load, SHELL_FIRE_RADIUS};
use sf_net::SignalingServer;
use sf_profile::{Name, Recording};
use sf_sim::{Material, World};

const NO_BLUETOOTH: &str = "Bluetooth indisponible";
const WINDOW_SIZE: (i32, i32) = (1280, 720);
const SEED: u64 = 1;
const STATS_HEIGHT: i32 = 76;
const STRESS_SEED: u64 = 7;
const WEATHER_WIND: f32 = 6.0;
const WEATHER_GAME_DENSITY: usize = 50;
const MANUAL_PAN_SECONDS: f32 = 2.0;
const GLIDE_ARRIVAL_CELLS: f32 = 1.5;
const MAX_ANIMATION_STEP: f32 = 0.1;
const LINK_COPIED_SECONDS: f64 = 2.0;
pub(crate) const JOIN_TEXT_CAPACITY: usize = 160;
pub(crate) const NAME_TEXT_CAPACITY: usize = 33;
const DEFAULT_PLAYER_NAME: &str = "Joueur";
const NOTICE_SECONDS: f64 = 2.5;
const PALETTE_MARGIN: i32 = 3;
const PAD_CURSOR_SPEED: f32 = 500.0;
const PROFILE_NOTICE_SECONDS: f64 = 4.0;
const RECORDING_WAIT_FACTOR: u32 = 4;
const RECORDING_WAIT_MARGIN_SECONDS: u32 = 30;
const PROFILE_FAILURE_CODE: i32 = 2;
#[cfg(any(debug_assertions, feature = "profile"))]
const DEV_ROOM_LINK: &str = "bon";
const END_OF_IMAGE: Name = if IS_WEB {
    Name::Present
} else {
    Name::ScreenWait
};

fn read_input(rl: &RaylibHandle) -> FrameInput {
    let mouse = rl.get_mouse_position();
    let delta = rl.get_mouse_delta();
    FrameInput {
        mouse: (mouse.x, mouse.y),
        mouse_delta: (delta.x, delta.y),
        wheel: rl.get_mouse_wheel_move(),
        left_down: rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT),
        left_pressed: rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT),
        right_down: rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_RIGHT),
        right_pressed: rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_RIGHT),
        right_released: rl.is_mouse_button_released(MouseButton::MOUSE_BUTTON_RIGHT),
        pressed: ALL_KEYS
            .iter()
            .copied()
            .filter(|key| rl.is_key_pressed(keyboard_key(*key)))
            .collect(),
        down: ALL_KEYS
            .iter()
            .copied()
            .filter(|key| rl.is_key_down(keyboard_key(*key)))
            .collect(),
        ..FrameInput::default()
    }
}

#[cfg(target_os = "emscripten")]
fn launch_timings_requested() -> bool {
    crate::launch_log::timings_requested(&crate::web::page_search())
}

#[cfg(not(target_os = "emscripten"))]
fn launch_timings_requested() -> bool {
    false
}

#[cfg(target_os = "emscripten")]
fn launch_stress_requested() -> bool {
    crate::launch_log::stress_requested(&crate::web::page_search())
}

#[cfg(not(target_os = "emscripten"))]
fn launch_stress_requested() -> bool {
    false
}

#[cfg(target_os = "emscripten")]
fn launch_record_plan() -> Result<Option<RecordPlan>, String> {
    if !sf_profile::ENABLED {
        return Ok(None);
    }
    RecordPlan::from_pairs(&profile::query_pairs(&crate::web::page_search()))
}

#[cfg(not(target_os = "emscripten"))]
fn launch_record_plan() -> Result<Option<RecordPlan>, String> {
    Ok(None)
}

#[cfg(not(target_os = "emscripten"))]
fn timed<T>(_rl: &RaylibHandle, run: impl FnOnce() -> T) -> (T, f32) {
    let start = std::time::Instant::now();
    let result = run();
    (result, start.elapsed().as_secs_f32() * 1000.0)
}

#[cfg(target_os = "emscripten")]
fn timed<T>(rl: &RaylibHandle, run: impl FnOnce() -> T) -> (T, f32) {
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

fn record_setup(size: sf_game::MapSize) -> LocalSetup {
    let mut setup = LocalSetup::new();
    setup.set_seat_count(stress::PLAYERS);
    setup.seats = vec![Seat::Bot(sf_game::BotLevel::Fort); stress::PLAYERS];
    setup.settings = stress::settings(size);
    setup
}

struct Record {
    plan: RecordPlan,
    started: f64,
    graphics: GraphicsSettings,
    setup: LocalSetup,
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

fn terrain_palette(world: &World, center: (i32, i32), radius: i32) -> Vec<Rgba> {
    let reach = radius + PALETTE_MARGIN;
    let area = IRect::new(
        center.0 - reach,
        center.1 - reach,
        center.0 + reach,
        center.1 + reach,
    );
    let mut pixels = Vec::new();
    world.write_rgba(area, &mut pixels);
    palette_from_rgba(&pixels)
}

fn viewport_screen(layout: &Layout) -> (i32, i32) {
    (layout.viewport.w, layout.viewport.h)
}

fn any_key_used(rl: &RaylibHandle) -> bool {
    ALL_KEYS.iter().any(|key| {
        let key = keyboard_key(*key);
        rl.is_key_down(key) || rl.is_key_pressed(key)
    })
}

#[cfg(target_os = "emscripten")]
fn user_has_gestured() -> bool {
    crate::web::user_has_gestured()
}

#[cfg(not(target_os = "emscripten"))]
fn user_has_gestured() -> bool {
    true
}

fn screen_size(rl: &RaylibHandle) -> (i32, i32) {
    (rl.get_screen_width(), rl.get_screen_height())
}

struct MatchRun {
    mission: Option<MissionRun>,
    seats: Vec<Seat>,
    teams: Vec<Team>,
    settings: GameSettings,
    build: Option<HotSeatBuild>,
    source: Option<MatchSource>,
    build_ends_ms: u64,
    grid: GridView,
    scenery: Option<Scenery>,
    weather: Weather,
    camera: Camera,
    brush: Brush,
    material: Material,
    timestep: Timestep,
    controls: BattleControls,
    follow: Follow,
    effects: Effects,
    aim_guide: AimGuideCache,
    wall_preview: WallPreviewCache,
    power_marks: PowerMarks,
    vehicle_hum: VehicleHum,
    particles: Particles,
    ripples: Ripples,
    season_banner: Option<(Season, f32)>,
    motion: Motion,
    tracker: UnitTracker,
    reactions: Reactions,
    chat: QuickChat,
    acknowledged: Option<usize>,
    card_for: Option<usize>,
    clock: f32,
    pan_idle: f32,
    spectator: Spectator,
    fast_forward: FastForward,
    bar_presses: BarPresses,
    drag: DragTracker,
    intent: CameraIntent,
    auto_zoom: AutoZoom,
    director: Director,
    pointer: PointerGesture,
    hud_anim: HudAnim,
    seen_round: u32,
    scene: MapScene,
    scene_round: u32,
    whole_scene: MapScene,
    stale_view: bool,
    rewound: bool,
    round_summary: Option<(u32, Option<u8>)>,
    match_winner: Option<u8>,
}

const ANNOUNCE_LIFT: i32 = 6;
const DECOR_DUST_RADIUS: i32 = 2;

fn backdrop_color(look: Look, underground: bool) -> Rgba {
    if underground {
        theme().background
    } else {
        look.sky()
    }
}

fn announce_anchor(rect: IRect) -> (i32, i32) {
    ((rect.min_x + rect.max_x) / 2, rect.min_y - ANNOUNCE_LIFT)
}

fn starts_second_action(events: &[GameEvent]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            GameEvent::TimeRewound {
                stage: TimeStage::Second
            }
        )
    })
}

fn local_human_turn(seats: &[Seat], source: &MatchSource, game: &Game) -> bool {
    let Some(active) = game.active_player() else {
        return false;
    };
    let human = seats.get(usize::from(active)) == Some(&Seat::Human);
    match source {
        MatchSource::Local(_) => human,
        MatchSource::Online(online) => human && online.local_index() == Some(active),
        MatchSource::Course(_) => human && active == PUPIL,
    }
}

fn local_players(seats: &[Seat], source: &MatchSource) -> Vec<u8> {
    match source {
        MatchSource::Local(_) => seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| **seat == Seat::Human)
            .map(|(index, _)| index as u8)
            .collect(),
        MatchSource::Online(online) => online.local_index().into_iter().collect(),
        MatchSource::Course(_) => vec![PUPIL],
    }
}

fn chat_sender(run: &MatchRun) -> Option<u8> {
    match run.source.as_ref()? {
        MatchSource::Online(online) => online.local_index(),
        MatchSource::Course(_) => None,
        MatchSource::Local(local) => {
            let game = local.game();
            hotseat_sender(&run.seats, game.active_player(), game.units())
        }
    }
}

fn player_label(source: &MatchSource, teams: &[Team], player: u8) -> String {
    if let MatchSource::Online(online) = source
        && let Some(found) = online.players().iter().find(|found| found.index == player)
    {
        return found.name.clone();
    }
    teams.get(usize::from(player)).map_or_else(
        || format!("Joueur {}", u32::from(player) + 1),
        |team| team.name().to_string(),
    )
}

fn watching_now(run: &MatchRun) -> bool {
    let Some(source) = run.source.as_ref() else {
        return false;
    };
    let Some(game) = source.game() else {
        return false;
    };
    if source.course().is_some() {
        return false;
    }
    watching(
        local_human_turn(&run.seats, source, game),
        game.active_player().is_some(),
        local_can_act(game, &local_players(&run.seats, source)),
        run.spectator.is_watching(),
    )
}

struct WorldPass<'a> {
    sky: Rgba,
    grid: &'a GridView,
    battle: &'a BattleView,
    ui: &'a UiResources,
    frame: WorldFrame<'a>,
    scenery: Option<(&'a SceneryView, &'a Scenery)>,
}

impl WorldPass<'_> {
    fn draw(&self, d: &mut impl RaylibDraw) {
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

fn canvas_of<'a>(
    build: &'a mut Option<HotSeatBuild>,
    source: &'a mut Option<MatchSource>,
) -> Option<&'a mut BuildCanvas> {
    match build {
        Some(build) => build.canvas_mut(),
        None => source.as_mut()?.canvas_mut(),
    }
}

impl MatchRun {
    fn enter_battle(&mut self, screen: (i32, i32)) {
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
        self.reactions.clear();
        self.chat.reset();
        self.season_banner = None;
    }

    fn reset_view(&mut self) {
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
        let Some(game) = self.source.as_ref().and_then(MatchSource::game) else {
            return;
        };
        if self.scene_round != game.round() {
            self.scene_round = game.round();
            self.whole_scene = game.scene().clone();
        }
        self.scene = self.whole_scene.clone();
        let _ = self.scene.prune(game.world(), game.world().bounds());
    }

    fn scores(&self) -> Vec<u8> {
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

fn zone_camera(zone: IRect, viewport: (i32, i32)) -> Camera {
    let size = (zone.max_x - zone.min_x + 1, zone.max_y - zone.min_y + 1);
    let mut camera = Camera::fit(size, viewport);
    camera.center = (
        (zone.min_x + zone.max_x + 1) as f32 / 2.0,
        (zone.min_y + zone.max_y + 1) as f32 / 2.0,
    );
    camera
}

fn visible_part(rect: (i32, i32, i32, i32), viewport: &ViewRect) -> Option<(i32, i32, i32, i32)> {
    let left = rect.0.max(viewport.x);
    let top = rect.1.max(viewport.y);
    let right = (rect.0 + rect.2).min(viewport.x + viewport.w);
    let bottom = (rect.1 + rect.3).min(viewport.y + viewport.h);
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

fn player_name_buffer() -> String {
    let mut name = String::with_capacity(NAME_TEXT_CAPACITY);
    name.push_str(DEFAULT_PLAYER_NAME);
    name
}

const SOUND_BUDGET: std::time::Duration = std::time::Duration::from_millis(4);

fn sound_bank(volume: Volume) -> Option<SoundBank> {
    let bank = SoundBank::new()?;
    bank.set_volume(volume);
    Some(bank)
}

fn draw_veil(d: &mut impl RaylibDraw, screen: (i32, i32), veil: Color) {
    if veil.a > 0 {
        d.draw_rectangle(0, 0, screen.0, screen.1, veil);
    }
}

mod lesson;
mod mission;
mod reload;
mod tutorial_page;

use mission::{CameraSigns, MissionRun, mission_pad};

struct MapPicture {
    key: PreviewKey,
    columns: u32,
    size: (u32, u32),
    texture: Texture2D,
}

pub struct App {
    tutorial_tab: Option<TutorialTab>,
    lesson: Option<Box<lesson::LessonRun>>,
    stats: FrameStats,
    screen: Screen,
    setup: LocalSetup,
    run: Option<MatchRun>,
    online: Option<OnlineMatch<AppTransport>>,
    join_code: String,
    join_name: String,
    join_editing: Option<usize>,
    room: Option<Room>,
    #[cfg(not(target_os = "emscripten"))]
    browser: Option<NearbyBrowser>,
    link_question: Option<sf_net::JoinLink>,
    native_focus: Option<usize>,
    native_fields: Option<String>,
    skin_previews: SkinPreviews,
    map_preview: MapPreview,
    map_picture: Option<MapPicture>,
    setup_scroll: ListScroll,
    atlas: SpriteAtlas,
    skin_draft: Skin,
    skin_pose: Pose,
    join_started_ms: u64,
    link_copied_until: f64,
    screen_entered_at: f64,
    key_pan: PanMotion,
    battle: BattleView,
    scenery_view: SceneryView,
    time_screen: TimeScreen,
    sharp_shader: SharpShader,
    quit_requested: bool,
    escape: EscapeLatch,
    escape_pressed: bool,
    pad: Gamepad,
    pad_tracker: PadTracker,
    pad_state: PadState,
    pad_frame: PadFrame,
    nav_screen: Option<std::mem::Discriminant<Screen>>,
    access_watch: AccessWatch,
    online_access: Access,
    #[cfg(target_os = "emscripten")]
    picking: bool,
    touch: TouchRuntime,
    keyboard: KeyboardPresence,
    zoom_wheel: ZoomAccumulator,
    device_wheel: f32,
    insets: Insets,
    settings: Settings,
    settings_state: SettingsState,
    audio: Option<SoundBank>,
    audio_pending: bool,
    coarse: bool,
    panel_view: PanelView,
    panel_gesture: PanelGesture,
    panel_grab: ScrollbarGrab,
    backdrop: Backdrop,
    source: SpriteSource,
    dev: DevSession,
    playground: Option<Playground>,
    launch_theme: crate::calendar::Theme,
    ui: UiResources,
    probe: Option<BenchProbe>,
    launch_timings: bool,
    stress_pending: bool,
    bench_scenery: bool,
    menu_probe: Option<MenuProbe>,
    key_names: KeyNames,
    images: u32,
    record: Option<Record>,
    resume_refused: bool,
    #[cfg(any(debug_assertions, feature = "profile"))]
    simulated: Option<SimulatedRoom>,
    #[cfg(any(debug_assertions, feature = "profile"))]
    gestures: profile::Gestures,
    record_pending: Result<Option<RecordPlan>, String>,
    notice: Option<(String, f64)>,
    exit_code: Option<i32>,
    pub(crate) rl: RaylibHandle,
    thread: RaylibThread,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        profile::restart();
        let settings = settings::load();
        let mut builder = raylib::init();
        let size = platform::initial_window_size(WINDOW_SIZE);
        builder
            .size(size.0, size.1)
            .title("Sand Fight")
            .log_level(TraceLogLevel::LOG_WARNING);
        if !IS_WEB && !IS_MOBILE {
            builder.resizable().highdpi();
        }
        if IS_WEB || settings.graphics.vsync {
            builder.vsync();
        }
        let (mut rl, thread) = crate::window_guard::exit_on_panic(|| builder.build());
        rl.set_exit_key(None);
        platform::watch_window();
        #[cfg(not(target_os = "emscripten"))]
        rl.set_window_min_size(640, 360);
        let sharp_shader = SharpShader::load(&mut rl, &thread);
        let (mut atlas, font) = SpriteAtlas::load(&mut rl, &thread);
        let mut ui_resources = UiResources::load(&mut rl, font, &mut atlas);
        let source = SpriteSource::new();
        let battle = BattleView::load(&mut atlas, source.catalog());
        let scenery_view = SceneryView::load(&mut atlas, source.catalog());
        let audio_pending = cfg!(target_os = "emscripten");
        let audio = if audio_pending {
            None
        } else {
            sound_bank(settings.volume)
        };
        let coarse = platform::pointer_coarse();
        ui_resources.set_coarse(coarse);
        let launch_theme = crate::calendar::launch_theme();
        let backdrop = Backdrop::new(
            &mut rl,
            &thread,
            &mut atlas,
            backdrop::launch_seed(),
            launch_theme,
            &source.catalog(),
        );
        let app = Self {
            tutorial_tab: None,
            lesson: None,
            stats: FrameStats::new(),
            screen: Screen::Menu,
            setup: LocalSetup::new(),
            run: None,
            online: None,
            join_code: String::with_capacity(JOIN_TEXT_CAPACITY),
            join_name: player_name_buffer(),
            join_editing: None,
            room: None,
            #[cfg(not(target_os = "emscripten"))]
            browser: None,
            link_question: None,
            native_focus: None,
            native_fields: None,
            skin_previews: SkinPreviews::new(),
            map_preview: MapPreview::new(),
            map_picture: None,
            setup_scroll: ListScroll::default(),
            skin_draft: Skin::default_for(0),
            skin_pose: Pose::Standing,
            join_started_ms: 0,
            link_copied_until: 0.0,
            screen_entered_at: 0.0,
            key_pan: PanMotion::default(),
            battle,
            scenery_view,
            time_screen: TimeScreen::default(),
            sharp_shader,
            quit_requested: false,
            escape: EscapeLatch::default(),
            escape_pressed: false,
            pad: Gamepad,
            pad_tracker: PadTracker::default(),
            pad_state: PadState::default(),
            pad_frame: PadFrame::default(),
            nav_screen: None,
            access_watch: AccessWatch::new(),
            online_access: Access::Internet,
            #[cfg(target_os = "emscripten")]
            picking: false,
            touch: TouchRuntime::new(coarse),
            keyboard: KeyboardPresence::default(),
            zoom_wheel: ZoomAccumulator::default(),
            device_wheel: 0.0,
            insets: Insets::default(),
            settings,
            settings_state: SettingsState::default(),
            audio,
            ui: ui_resources,
            atlas,
            audio_pending,
            coarse,
            panel_view: PanelView::default(),
            panel_gesture: PanelGesture::default(),
            panel_grab: ScrollbarGrab::default(),
            backdrop,
            source,
            dev: DevSession::default(),
            playground: None,
            launch_theme,
            probe: None,
            launch_timings: launch_timings_requested(),
            stress_pending: launch_stress_requested(),
            bench_scenery: true,
            menu_probe: None,
            key_names: KeyNames::default(),
            images: 0,
            record: None,
            resume_refused: false,
            #[cfg(any(debug_assertions, feature = "profile"))]
            simulated: None,
            #[cfg(any(debug_assertions, feature = "profile"))]
            gestures: profile::Gestures::default(),
            record_pending: launch_record_plan(),
            notice: None,
            exit_code: None,
            rl,
            thread,
        };
        #[cfg(not(target_os = "emscripten"))]
        let app = {
            let mut app = app;
            app.apply_graphics();
            app
        };
        app
    }

    pub(crate) fn apply_graphics(&mut self) {
        let graphics = self.settings.graphics.sanitized(IS_WEB);
        self.settings.graphics = graphics;
        #[cfg(not(target_os = "emscripten"))]
        {
            self.rl.set_target_fps(graphics.fps_limit.native_target());
            let vsync = WindowState::default().set_vsync_hint(true);
            if graphics.vsync {
                self.rl.set_window_state(vsync);
            } else {
                self.rl.clear_window_state(vsync);
            }
        }
        #[cfg(target_os = "emscripten")]
        crate::web::set_frame_divisor(graphics.fps_limit.web_frame_divisor());
        let interval = graphics.terrain_interval();
        if let Some(lesson) = self.lesson.as_mut() {
            lesson.set_upload_interval(interval);
        }
        if let Some(run) = self.run.as_mut() {
            run.grid.set_upload_interval(interval);
        }
    }

    fn toggle_stats(&mut self) {
        self.settings.graphics.show_stats = !self.settings.graphics.show_stats;
        self.save_settings();
    }

    fn save_settings(&self) {
        if self.record.is_none() {
            settings::save(&self.settings);
        }
    }

    fn scroll_panel(
        &mut self,
        screen: (i32, i32),
        material_count: usize,
        input: &FrameInput,
    ) -> (Layout, GestureStep) {
        let coarse = self.coarse;
        let insets = self.insets;
        let make = |view: PanelView| inset_layout(screen, insets, material_count, coarse, view);
        let ui = make(self.panel_view);
        let track = self
            .panel_grab
            .step(&ui, input.mouse, input.left_pressed, input.left_down);
        if let Some(scroll) = track.scroll {
            self.panel_view.scroll = scroll;
        }
        let in_panel = ui.panel.contains(input.mouse) && !track.captured;
        let scrolls = ui.max_scroll > 0 && !ui.collapsed;
        let mut step = self.panel_gesture.step(
            input.mouse,
            input.left_pressed,
            input.left_down,
            in_panel,
            scrolls,
        );
        let wheel = if scrolls && in_panel {
            wheel_scroll(input.wheel, ui.scale)
        } else {
            0
        };
        self.panel_view.scroll =
            (self.panel_view.scroll + step.scroll_delta + wheel).clamp(0, ui.max_scroll);
        step.captured |= track.captured;
        (make(self.panel_view), step)
    }

    fn toggle_panel(&mut self) {
        self.panel_view.collapsed = !self.panel_view.collapsed;
        self.panel_gesture = PanelGesture::default();
    }

    fn play_stroke_sound(&self, stroke: Stroke, started: bool) {
        let Some(audio) = &self.audio else {
            return;
        };
        match stroke {
            Stroke::Line { .. } if started => audio.paint(),
            Stroke::Explode { radius, .. } => audio.explosion(radius),
            Stroke::Line { .. } => {}
        }
    }

    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    fn dispatch(&mut self, event: ScreenEvent) {
        let starting_local = event == ScreenEvent::StartLocal;
        let starting_online = matches!(event, ScreenEvent::StartOnline | ScreenEvent::OnlineBuild);
        let opening_host = event == ScreenEvent::Menu(MenuItem::Host);
        let starting_playground = event == ScreenEvent::Menu(MenuItem::DevPlayground);
        let starting_dev_room = event == ScreenEvent::Menu(MenuItem::DevRoom);
        let opening_skins = matches!(event, ScreenEvent::OpenSkins(_));
        let resuming = event == ScreenEvent::Resume;
        let starting_mission = match event {
            ScreenEvent::StartMission(weapon) => Some(weapon),
            _ => None,
        };
        let starting_lesson = match event {
            ScreenEvent::StartLesson(element) => Some(element),
            _ => None,
        };
        let experimenting = event == ScreenEvent::Experiment;
        let opening_settings = matches!(
            event,
            ScreenEvent::OpenSettings | ScreenEvent::Menu(MenuItem::Settings)
        );
        if event == ScreenEvent::Menu(MenuItem::Local) {
            self.open_setup_page(SetupTab::Map);
        }
        if event == ScreenEvent::Menu(MenuItem::Tutorial) {
            self.tutorial_tab = None;
        }
        if let Some(next) = next_screen(&self.screen, &event) {
            if next != self.screen {
                if next == Screen::OnlineMenu || self.screen == Screen::OnlineMenu {
                    self.join_editing = None;
                }
                self.restart_screen_clock();
                if next == Screen::PlayMenu {
                    self.access_watch.refresh(self.now_ms());
                }
            }
            self.screen = next;
        }
        match self.screen {
            Screen::Menu | Screen::PlayMenu | Screen::OnlineMenu => {
                self.lesson = None;
                self.leave_online();
                self.end_playground();
            }
            Screen::Tutorial => {
                self.lesson = None;
                self.leave_online();
                self.end_playground();
            }
            Screen::Mission(_) if let Some(weapon) = starting_mission => self.start_mission(weapon),
            Screen::Lesson(_) if let Some(element) = starting_lesson => self.start_lesson(element),
            Screen::Lesson(_) if experimenting => self.experiment(),
            Screen::Build if starting_playground && DEV_TOOLS => self.start_playground(),
            Screen::Build if starting_dev_room && DEV_TOOLS => self.open_dev_room(),
            Screen::Build if starting_local => self.start_match(),
            Screen::Build if starting_online => self.start_online_match(),
            Screen::HostLobby if opening_host => self.open_host_lobby(),
            Screen::JoinForm => self.join_editing = None,
            Screen::NearbyList => self.open_nearby_list(),
            Screen::Failed(_) => {
                self.close_simulated_room();
                self.close_nearby_list();
            }
            Screen::DevSprites if DEV_TOOLS => self.dev.open(&self.source),
            Screen::DevSounds if DEV_TOOLS => self.dev.open_sounds(),
            Screen::DevChat if DEV_TOOLS => self.dev.open_chat(),
            Screen::Skins(target, _) if opening_skins => self.begin_skin_edit(target),
            Screen::Settings(_) if opening_settings => {
                self.settings_state = SettingsState::default();
                self.key_names = read_layout(&self.rl);
            }
            _ => {}
        }
        if resuming && let Some(event) = self.online_resume_event() {
            self.dispatch(event);
        }
    }

    fn online_resume_event(&self) -> Option<ScreenEvent> {
        let source = self.run.as_ref()?.source.as_ref()?;
        match source {
            MatchSource::Online(online) => resume_event(online.game()?.phase()),
            MatchSource::Local(_) | MatchSource::Course(_) => None,
        }
    }

    fn now_ms(&self) -> u64 {
        (self.rl.get_time() * 1000.0) as u64
    }

    fn leave_online(&mut self) {
        self.close_simulated_room();
        self.close_nearby_list();
        self.room = None;
        if let Some(mut online) = self.online.take() {
            online.leave();
        }
        if let Some(mut source) = self.run.take().and_then(|run| run.source) {
            source.leave();
        }
    }

    fn open_host_lobby(&mut self) {
        if self.online_access == Access::Bluetooth {
            self.open_nearby_lobby();
            return;
        }
        let code = net_backend::new_room_code();
        let server = net_backend::default_server();
        self.room = Some((code.clone(), server.clone()));
        let transport = net_backend::host_transport(code.clone(), server);
        let seed = self.open_setup_page(SetupTab::Players);
        let name = self.player_name();
        self.online = Some(OnlineMatch::host(
            transport,
            self.setup.settings.clone(),
            &name,
            seed,
            code,
            self.settings.skins.online,
        ));
    }

    fn player_name(&self) -> String {
        join_form_state("", &self.join_name).name
    }

    #[cfg(not(target_os = "emscripten"))]
    fn open_nearby_lobby(&mut self) {
        let Some(radio) = nearby::new_radio() else {
            self.dispatch(ScreenEvent::Failed(NO_BLUETOOTH.to_string()));
            return;
        };
        let name = self.player_name();
        let transport = net_backend::nearby_host_transport(radio, &name);
        let seed = self.open_setup_page(SetupTab::Players);
        self.online = Some(OnlineMatch::host_nearby(
            transport,
            self.setup.settings.clone(),
            &name,
            seed,
            self.settings.skins.online,
        ));
    }

    #[cfg(not(target_os = "emscripten"))]
    fn open_nearby_list(&mut self) {
        if self.browser.is_some() {
            return;
        }
        let Some(radio) = nearby::new_radio() else {
            self.dispatch(ScreenEvent::Failed(NO_BLUETOOTH.to_string()));
            return;
        };
        self.browser = Some(NearbyBrowser::new(radio));
        self.setup_scroll.reset();
    }

    #[cfg(not(target_os = "emscripten"))]
    fn close_nearby_list(&mut self) {
        self.browser = None;
    }

    #[cfg(not(target_os = "emscripten"))]
    fn join_nearby(&mut self, place: &str) {
        let Some(browser) = self.browser.take() else {
            return;
        };
        self.enter_nearby(browser.into_radio(), place);
    }

    #[cfg(target_os = "emscripten")]
    fn join_nearby(&mut self, place: &str) {
        match nearby::new_radio() {
            Some(radio) => self.enter_nearby(radio, place),
            None => self.dispatch(ScreenEvent::PickFailed(NO_BLUETOOTH.to_string())),
        }
    }

    fn enter_nearby(&mut self, radio: nearby::AppRadio, place: &str) {
        let transport = net_backend::nearby_join_transport(radio, place);
        self.online = Some(OnlineMatch::join_nearby(
            transport,
            &self.player_name(),
            self.settings.skins.online,
        ));
        self.join_started_ms = self.now_ms();
        self.setup_scroll.reset();
        self.dispatch(ScreenEvent::JoinOnline);
    }

    #[cfg(not(target_os = "emscripten"))]
    fn frame_nearby_list(&mut self) {
        let Some(browser) = self.browser.as_mut() else {
            self.blank_frame();
            self.dispatch(ScreenEvent::Back);
            return;
        };
        let before = browser.poll();
        if let Some(reason) = browser.failure() {
            let reason = reason.to_string();
            self.blank_frame();
            self.dispatch(ScreenEvent::Failed(reason));
            return;
        }
        let places = browser.places().to_vec();
        if let Some(before) = before
            && self.ui.nav_visible()
        {
            let (first_row, focus) = nearby::follow_place(
                &before,
                &places,
                self.setup_scroll.first_row,
                self.ui.nav_focus(),
            );
            self.setup_scroll.first_row = first_row;
            self.ui.refocus(focus);
        }
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let list = self.ui.nearby_name_list(screen, scale, places.len());
        let dragged = self.scroll_frame(list.frame(scale));
        let view = NearbyListView {
            places: &places,
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let action = self.ui.draw_nearby_list(&mut d, screen, scale, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape || action == Some(NearbyListAction::Back) {
            self.play_click();
            self.dispatch(ScreenEvent::Back);
        } else if action == Some(NearbyListAction::Skin) {
            self.play_click();
            self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
        } else if let Some(NearbyListAction::Choose(index)) = action
            && let Some(place) = places.get(index)
        {
            self.play_click();
            self.join_nearby(&place.id);
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    fn choose_nearby(&mut self) {
        self.dispatch(ScreenEvent::BrowseNearby);
    }

    #[cfg(not(target_os = "emscripten"))]
    fn follow_pick(&mut self) {}

    #[cfg(not(target_os = "emscripten"))]
    fn forget_pick(&mut self) {}

    #[cfg(not(target_os = "emscripten"))]
    fn awaits_pick(&self) -> bool {
        false
    }

    #[cfg(target_os = "emscripten")]
    fn choose_nearby(&mut self) {
        if !self.picking {
            self.picking = true;
            crate::web::radio_pick();
        }
    }

    #[cfg(target_os = "emscripten")]
    fn follow_pick(&mut self) {
        if !self.picking {
            return;
        }
        match crate::web::radio_picked() {
            Picked::Waiting => {}
            Picked::Chosen => {
                self.picking = false;
                self.join_nearby("");
            }
            Picked::Abandoned | Picked::Nothing => self.picking = false,
            Picked::Refused => {
                self.dispatch(ScreenEvent::PickFailed(NO_BLUETOOTH.to_string()));
            }
        }
    }

    #[cfg(target_os = "emscripten")]
    fn forget_pick(&mut self) {
        self.picking = false;
    }

    #[cfg(target_os = "emscripten")]
    fn awaits_pick(&self) -> bool {
        self.picking
    }

    #[cfg(target_os = "emscripten")]
    fn open_nearby_lobby(&mut self) {}

    #[cfg(target_os = "emscripten")]
    fn open_nearby_list(&mut self) {}

    #[cfg(target_os = "emscripten")]
    fn close_nearby_list(&mut self) {}

    #[cfg(target_os = "emscripten")]
    fn frame_nearby_list(&mut self) {
        self.screen = Screen::OnlineMenu;
    }

    fn fresh_seed(&self) -> u64 {
        SEED ^ (self.rl.get_time() * 1000.0) as u64
    }

    fn open_setup_page(&mut self, tab: SetupTab) -> u64 {
        let seed = self.fresh_seed();
        self.setup.open_page(tab, seed);
        self.setup_scroll.reset();
        seed
    }

    fn restart_screen_clock(&mut self) {
        self.screen_entered_at = self.rl.get_time();
    }

    fn screen_age(&self) -> f32 {
        if !self.settings.graphics.animations {
            return INSTANT_SECONDS;
        }
        (self.rl.get_time() - self.screen_entered_at) as f32
    }

    fn veil(&self) -> Color {
        let background = theme().background;
        let alpha = match self.screen {
            Screen::MissionEnd(_) | Screen::LessonEnd(_) => 0.0,
            _ => screen_fade_alpha(self.screen_age()),
        };
        color(faded(background, alpha))
    }

    fn reveal(&self) -> Reveal {
        let age = self.screen_age();
        match self.screen {
            Screen::Menu
            | Screen::PlayMenu
            | Screen::OnlineMenu
            | Screen::Tutorial
            | Screen::Dev => Reveal {
                age,
                stagger: MENU_STAGGER_SECONDS,
                style: RevealStyle::Cubic,
            },
            Screen::Build
            | Screen::RoundEnd
            | Screen::MatchEnd
            | Screen::MissionEnd(_)
            | Screen::LessonEnd(_)
            | Screen::Failed(_) => Reveal {
                age,
                stagger: 0.0,
                style: RevealStyle::Back,
            },
            _ => Reveal {
                age,
                stagger: 0.0,
                style: RevealStyle::Cubic,
            },
        }
    }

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

    fn enter_link(&mut self, link: &sf_net::JoinLink, choice: LinkChoice) {
        self.link_question = None;
        self.lesson = None;
        self.leave_online();
        self.end_playground();
        if choice == LinkChoice::Prefill {
            self.fill_join_form(link);
        } else {
            self.open_join_link(link);
        }
    }

    fn fill_join_form(&mut self, link: &sf_net::JoinLink) {
        self.restart_screen_clock();
        self.screen = Screen::JoinForm;
        self.join_editing = None;
        self.join_code.clear();
        self.join_code.push_str(&link.to_sf_url());
    }

    pub fn open_join_link(&mut self, link: &sf_net::JoinLink) {
        self.fill_join_form(link);
        if self.start_join() {
            self.dispatch(ScreenEvent::JoinOnline);
        }
    }

    fn start_join(&mut self) -> bool {
        let state = join_form_state(&self.join_code, &self.join_name);
        let Some(link) = state.link else {
            return false;
        };
        self.setup_scroll.reset();
        let server = link
            .signaling
            .as_deref()
            .and_then(|spec| SignalingServer::parse(spec).ok())
            .unwrap_or_else(net_backend::default_server);
        self.room = Some((link.code.clone(), server));
        let transport = net_backend::join_transport(&link, &state.name);
        self.online = Some(OnlineMatch::join(
            transport,
            &state.name,
            self.settings.skins.online,
        ));
        self.join_started_ms = self.now_ms();
        true
    }

    fn copy_link(&mut self, code: &str) {
        let Ok(code) = sf_net::RoomCode::parse(code) else {
            return;
        };
        let link = net_backend::shared_link(code, &net_backend::default_server());
        let url = platform::invite_url(&link, platform::share_base().as_deref());
        if platform::copy_text(&url) {
            self.link_copied_until = self.rl.get_time() + LINK_COPIED_SECONDS;
        }
    }

    fn start_stress_match(&mut self) {
        self.setup = stress_setup();
        self.run = None;
        self.screen = Screen::Build;
        self.start_match_seeded(STRESS_SEED);
    }

    pub(crate) fn start_recording(&mut self, plan: RecordPlan) {
        let previous = self.settings.graphics;
        let mut graphics = GraphicsSettings::for_preset(plan.preset, IS_WEB);
        graphics.vsync = false;
        graphics.fps_limit = FpsLimit::Fps60;
        graphics.show_stats = false;
        self.settings.graphics = graphics;
        self.apply_graphics();
        let previous_setup = std::mem::replace(&mut self.setup, record_setup(plan.size));
        self.run = None;
        self.screen = Screen::Build;
        let (seed, size, net) = (plan.seed, plan.size, plan.net);
        self.record = Some(Record {
            plan,
            started: self.rl.get_time(),
            graphics: previous,
            setup: previous_setup,
        });
        let Some(net) = net else {
            self.start_match_seeded(seed);
            return;
        };
        if let Err(reason) = self.open_recorded_room(net, size, seed) {
            self.report_recording_failure(&reason);
            if let Some(record) = self.record.take() {
                self.leave_recording(record);
            }
        }
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    fn follow_recording(&mut self) {
        let Some(record) = self.record.as_ref() else {
            return;
        };
        let limit = record.plan.seconds * RECORDING_WAIT_FACTOR + RECORDING_WAIT_MARGIN_SECONDS;
        let game = self
            .run
            .as_ref()
            .and_then(|run| run.source.as_ref())
            .and_then(MatchSource::game);
        let shortfall = record.plan.shortfall(
            game.map_or(0, |game| game.tick()),
            game.map(|game| game.phase()),
        );
        if shortfall.is_none() || self.rl.get_time() - record.started >= f64::from(limit) {
            self.finish_recording(shortfall);
        }
    }

    fn finish_recording(&mut self, shortfall: Option<String>) {
        let Some(record) = self.record.take() else {
            return;
        };
        let plan = &record.plan;
        let scenario = plan.scenario.name();
        let mut stem = format!("{scenario}-{}", plan.size.name_fr()).to_lowercase();
        if let Some(net) = plan.net {
            stem = format!("{stem}-{}-{}", net.name, net.role());
        }
        let name = if IS_WEB {
            format!("{stem}.sfprof")
        } else {
            format!("natif-{stem}.sfprof")
        };
        let kept = sf_profile::stop()
            .ok_or_else(|| "aucun enregistrement en cours".to_string())
            .and_then(|mut recording| {
                self.describe_recording(&mut recording, plan.size, plan.seed, scenario);
                if let Some(net) = plan.net {
                    recording.set("reseau", net.name);
                    recording.set("role", net.role());
                }
                if let Some(shortfall) = &shortfall {
                    recording.set("incomplet", shortfall);
                }
                profile::keep(&recording, &name, plan.out.as_deref())
            });
        match kept {
            Ok(path) => println!("profil : {path}"),
            Err(reason) => self.report_recording_failure(&reason),
        }
        self.leave_recording(record);
    }

    fn report_recording_failure(&mut self, reason: &str) {
        println!("profil : erreur : {reason}");
        self.exit_code = Some(PROFILE_FAILURE_CODE);
    }

    fn leave_recording(&mut self, record: Record) {
        self.settings.graphics = record.graphics;
        self.setup = record.setup;
        if IS_WEB {
            self.apply_graphics();
            self.leave_online();
            self.screen = Screen::Menu;
            self.restart_screen_clock();
            profile::restart();
        } else {
            self.quit_requested = true;
        }
    }

    fn describe_recording(
        &self,
        recording: &mut Recording,
        size: sf_game::MapSize,
        seed: u64,
        scenario: &str,
    ) {
        let (width, height) = screen_size(&self.rl);
        recording.set("jeu", env!("CARGO_PKG_VERSION"));
        recording.set("plateforme", if IS_WEB { "web" } else { "natif" });
        recording.set("taille", size.name_fr());
        recording.set("graine", &seed.to_string());
        recording.set("ecran", &format!("{width}x{height}"));
        recording.set("graphismes", self.settings.graphics.preset.label());
        recording.set("horloge_ns", &profile::clock_step_ns().to_string());
        recording.set("scenario", scenario);
    }

    fn save_black_box(&mut self, run: &MatchRun) {
        if !sf_profile::ENABLED {
            return;
        }
        let Some(game) = run.source.as_ref().and_then(MatchSource::game) else {
            return;
        };
        let Some(mut recording) = sf_profile::snapshot() else {
            return;
        };
        let size = game.settings().map_size;
        self.describe_recording(&mut recording, size, game.world().seed(), "jeu");
        let since_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let name = format!("jeu-{since_epoch}.sfprof");
        let text = match profile::keep(&recording, &name, None) {
            Ok(path) => format!("Profil enregistré : {path}"),
            Err(reason) => reason,
        };
        self.notice = Some((text, self.rl.get_time() + PROFILE_NOTICE_SECONDS));
    }

    fn live_notice(&self) -> Option<String> {
        self.notice
            .as_ref()
            .filter(|(_, until)| self.rl.get_time() < *until)
            .map(|(text, _)| text.clone())
    }

    fn begin_recorded_match(&mut self, local: Option<&mut LocalMatch>) {
        let now = self.rl.get_time();
        let Some(record) = self.record.as_mut() else {
            return;
        };
        if record.plan.scenario != stress::Scenario::FullMatch
            && let Some(local) = local
        {
            local.play_script(Script::new(record.plan.scenario, record.plan.seed));
        }
        record.started = now;
        profile::restart();
    }

    fn start_match(&mut self) {
        self.start_match_seeded(self.setup.seed);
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

    fn record_menu_frame(&mut self) {
        let seconds = self.rl.get_frame_time();
        if let Some(probe) = self.menu_probe.as_mut() {
            let (update_ms, draw_ms) = self.backdrop.timings_ms();
            probe.record(seconds, update_ms, draw_ms);
        }
    }

    fn logs_launch(&self) -> bool {
        self.launch_timings || self.probe.is_some() || self.settings.graphics.show_stats
    }

    fn log_launch_since(&self, label: &str, started: f64) {
        if self.logs_launch() {
            crate::launch_log::report(label, (self.rl.get_time() - started) * 1000.0);
        }
    }

    fn start_match_seeded(&mut self, seed: u64) {
        let settings = self.setup.settings.sanitized();
        let seats = self.setup.seats.clone();
        let build = HotSeatBuild::new(&self.setup, seed);
        let skins = self.seat_skins(seats.len());
        let skins = resolved_skins(&skins);
        self.new_run(seats, skins, settings, Some(build), None, 0);
    }

    fn start_playground(&mut self) {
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

    fn end_playground(&mut self) {
        if DEV_TOOLS && let Some(playground) = self.playground.take() {
            self.setup = playground.restore_setup;
            self.launch_theme = playground.restore_theme;
        }
    }

    fn start_online_match(&mut self) {
        let Some(online) = self.online.take() else {
            self.screen = Screen::Menu;
            return;
        };
        let settings = online.settings().unwrap_or_default().sanitized();
        let seats = vec![Seat::Human; online.players().len()];
        let skins = lobby_skins(online.players());
        let now_ms = self.now_ms();
        let source = MatchSource::Online(Box::new(online));
        let skins = resolved_skins(&skins);
        self.new_run(seats, skins, settings, None, Some(source), now_ms);
    }

    fn seat_skins(&self, seats: usize) -> Vec<Skin> {
        self.settings
            .skins
            .seats
            .iter()
            .take(seats)
            .map(|code| Skin::from_code(*code))
            .collect()
    }

    fn new_run(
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
            camera,
            brush,
            material,
            timestep: Timestep::new(),
            controls: BattleControls::with_bindings(self.settings.bindings.clone()),
            follow: Follow::new(),
            effects: Effects::new(),
            aim_guide: AimGuideCache::default(),
            wall_preview: WallPreviewCache::default(),
            power_marks: PowerMarks::default(),
            vehicle_hum: VehicleHum::default(),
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

    fn blank_frame(&mut self) {
        let screen = screen_size(&self.rl);
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        draw_veil(&mut d, screen, veil);
        let _end = sf_profile::span(END_OF_IMAGE);
        drop(d);
    }

    fn unlock_audio(&mut self) {
        if self.audio_pending && user_has_gestured() {
            self.audio_pending = false;
            let _sounds = sf_profile::span(Name::Sounds);
            self.audio = sound_bank(self.settings.volume);
        }
        if let Some(bank) = self.audio.as_mut().filter(|bank| !bank.ready()) {
            let _sounds = sf_profile::span(Name::Sounds);
            bank.prepare(SOUND_BUDGET);
        }
    }

    fn update_backdrop(&mut self) {
        let shown = self.link_question.is_some()
            || !matches!(
                self.screen,
                Screen::Build
                    | Screen::Battle
                    | Screen::Mission(_)
                    | Screen::MissionEnd(_)
                    | Screen::Lesson(_)
                    | Screen::LessonEnd(_)
            );
        if shown {
            let graphics = self.settings.graphics;
            let frame_seconds = self.rl.get_frame_time();
            self.backdrop.update(
                &mut self.rl,
                &self.thread,
                &mut self.atlas,
                frame_seconds,
                graphics.animations,
                graphics.preset == Preset::Economy,
            );
        }
    }

    fn open_image(&mut self) -> Option<sf_profile::Span> {
        if self.screen != Screen::Battle || self.link_question.is_some() {
            return None;
        }
        self.images = self.images.wrapping_add(1);
        Some(sf_profile::frame(self.images))
    }

    pub fn frame(&mut self) {
        if self.keep_for_reload() {
            return;
        }
        if sf_profile::ENABLED {
            self.follow_recording();
        }
        let _image = self.open_image();
        self.gather_gestures();
        self.sharp_shader.apply();
        let mut part = sf_profile::phase(Name::Inputs);
        if std::mem::take(&mut self.stress_pending) {
            self.start_stress_match();
        }
        if sf_profile::ENABLED {
            match std::mem::replace(&mut self.record_pending, Ok(None)) {
                Ok(Some(plan)) => self.start_recording(plan),
                Ok(None) => {}
                Err(reason) => println!("profil : erreur : {reason}"),
            }
        }
        self.unlock_audio();
        if IS_MOBILE {
            self.follow_launch_link();
        }
        part.next(Name::Backdrop);
        self.update_backdrop();
        part.next(Name::Inputs);
        let window = screen_size(&self.rl);
        self.insets = platform::safe_insets(window).clamped(window);
        self.ui.set_insets(self.insets);
        self.device_wheel = platform::wheel_delta(self.rl.get_mouse_wheel_move());
        let reveal = self.reveal();
        self.ui.set_reveal(reveal);
        let back = platform::take_back_press();
        if back && self.screen == Screen::Menu {
            platform::leave();
        }
        self.escape_pressed = self
            .escape
            .update(self.rl.is_key_down(KeyboardKey::KEY_ESCAPE))
            || back;
        self.poll_pad();
        self.follow_access();
        self.detect_hardware();
        self.touch.gather_taps(platform::take_touch_downs());
        self.touch
            .set_zoom_sensitivity(self.settings.zoom_sensitivity);
        if !matches!(
            self.screen,
            Screen::Build
                | Screen::Battle
                | Screen::Mission(_)
                | Screen::MissionEnd(_)
                | Screen::Lesson(_)
                | Screen::LessonEnd(_)
        ) {
            self.zoom_wheel.reset();
        }
        if !matches!(self.screen, Screen::Settings(_)) && self.settings_state.slider.release() {
            self.commit_settings();
        }
        drop(part);
        match self.screen.clone() {
            _ if self.link_question.is_some() => self.frame_link_question(),
            Screen::Menu => self.frame_menu(),
            Screen::PlayMenu => self.frame_play_menu(),
            Screen::OnlineMenu => self.frame_online_menu(),
            Screen::Dev if DEV_TOOLS => self.frame_dev(),
            Screen::DevSprites if DEV_TOOLS => self.frame_dev_sprites(),
            Screen::DevSounds if DEV_TOOLS => self.frame_dev_sounds(),
            Screen::DevChat if DEV_TOOLS => self.frame_dev_chat(),
            Screen::Dev | Screen::DevSprites | Screen::DevSounds | Screen::DevChat => {
                self.screen = Screen::Menu;
            }
            Screen::LocalSetup => self.frame_setup(),
            Screen::Paused(_) => self.frame_paused(),
            Screen::Settings(_) => self.frame_settings(),
            Screen::Skins(target, _) => self.frame_skins(target),
            Screen::Build => self.frame_run(Self::build_frame),
            Screen::Battle | Screen::Mission(_) | Screen::MissionEnd(_) => {
                self.frame_run(Self::battle_frame)
            }
            Screen::Tutorial => self.frame_tutorial(),
            Screen::Lesson(_) | Screen::LessonEnd(_) => self.frame_lesson(),
            Screen::RoundEnd => self.frame_run(Self::round_end_frame),
            Screen::MatchEnd => self.frame_run(Self::match_end_frame),
            Screen::HostLobby => self.frame_host_lobby(),
            Screen::JoinForm => self.frame_join_form(),
            Screen::NearbyList => self.frame_nearby_list(),
            Screen::ClientLobby => self.frame_client_lobby(),
            Screen::Failed(reason) => self.frame_failed(&reason),
        }
        if !self.shows_text_fields() || self.link_question.is_some() {
            self.hide_native_fields();
            platform::set_keyboard(None);
        }
        self.record_menu_frame();
        platform::report_ready();
    }

    fn poll_pad(&mut self) {
        let dt = self.rl.get_frame_time();
        let mut state = self.pad.poll(&self.rl);
        if !platform::gamepad_present(state.connected) {
            state = PadState::default();
        }
        let asking = self.link_question.is_some();
        let battle = matches!(self.screen, Screen::Battle | Screen::Mission(_)) && !asking;
        let build = matches!(self.screen, Screen::Build | Screen::Lesson(_)) && !asking;
        let menu_open = battle
            && self
                .run
                .as_ref()
                .is_some_and(|run| run.controls.menu_open() || run.chat.is_open());
        let frame = self
            .pad_tracker
            .frame(&state, &self.settings.gamepad, menu_open, !build, dt);
        let capturing =
            matches!(self.screen, Screen::Settings(_)) && self.settings_state.capture.is_some();
        let cancels = matches!(
            self.screen,
            Screen::LocalSetup
                | Screen::PlayMenu
                | Screen::OnlineMenu
                | Screen::Tutorial
                | Screen::MissionEnd(_)
                | Screen::LessonEnd(_)
                | Screen::Dev
                | Screen::DevSprites
                | Screen::DevSounds
                | Screen::DevChat
                | Screen::Paused(_)
                | Screen::Settings(_)
                | Screen::Skins(..)
                | Screen::HostLobby
                | Screen::JoinForm
                | Screen::NearbyList
                | Screen::ClientLobby
                | Screen::Failed(_)
        );
        self.escape_pressed |=
            pause_requested(&frame) || (frame.cancel && (cancels || asking) && !capturing);
        let discriminant = std::mem::discriminant(&self.screen);
        if self.nav_screen != Some(discriminant) {
            self.nav_screen = Some(discriminant);
            self.ui.reset_nav();
        }
        let delta = self.rl.get_mouse_delta();
        let mouse_active = delta.x != 0.0
            || delta.y != 0.0
            || self.touch.frame().touching
            || self
                .rl
                .is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT);
        let navigating = asking
            || (!battle
                && !capturing
                && !matches!(
                    self.screen,
                    Screen::DevSprites | Screen::DevSounds | Screen::DevChat
                ));
        let pointer = self.rl.get_mouse_position();
        self.ui.set_pointer(
            (pointer.x, pointer.y),
            self.rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT),
        );
        let keyboard_navigates = asking || (navigating && !build && self.join_editing.is_none());
        let key_direction = keyboard_navigates
            .then(|| self.keyboard_direction())
            .flatten();
        let key_activate = keyboard_navigates && self.keyboard_confirms();
        self.ui.begin_nav(
            NavInput {
                direction: frame.step.filter(|_| navigating),
                activate: frame.confirm && navigating && (!build || self.ui.nav_visible()),
                mouse_active,
            }
            .with_keyboard(key_direction, key_activate),
        );
        self.pad_state = state;
        self.pad_frame = frame;
    }

    fn follow_access(&mut self) {
        if self.screen != Screen::OnlineMenu {
            self.forget_pick();
        }
        let watching = matches!(
            self.screen,
            Screen::Menu | Screen::PlayMenu | Screen::OnlineMenu
        ) && self.record.is_none()
            && self.probe.is_none()
            && self.menu_probe.is_none();
        self.access_watch.update(self.now_ms(), watching);
        let access = self.access_watch.access();
        if !watching
            || self.awaits_pick()
            || access == self.online_access
            || (self.screen == Screen::OnlineMenu
                && (access == Access::Nothing
                    || self.join_editing.is_some()
                    || self.native_focus.is_some()))
        {
            return;
        }
        if self.screen == Screen::PlayMenu && self.link_question.is_none() {
            let pressing = self.ui.nav_activating()
                || self.rl.is_mouse_button_down(MouseButton::MOUSE_BUTTON_LEFT)
                || self
                    .rl
                    .is_mouse_button_released(MouseButton::MOUSE_BUTTON_LEFT);
            if pressing {
                return;
            }
            let before = play_items(self.online_access);
            let after = play_items(access);
            self.ui
                .refocus(play_focus(&before, &after, self.ui.nav_focus()));
        }
        if self.screen == Screen::OnlineMenu {
            let before = online_items(self.online_access, platform::CAN_HOST_NEARBY);
            let after = online_items(access, platform::CAN_HOST_NEARBY);
            self.ui
                .refocus(play_focus(&before, &after, self.ui.nav_focus()));
        }
        self.online_access = access;
    }

    fn detect_hardware(&mut self) {
        let key_used = any_key_used(&self.rl) && !platform::typing();
        let attached = platform::hardware();
        let touched = self.rl.get_touch_point_count() > 0;
        let keyboard = self.keyboard.update(attached.keyboard, key_used, touched);
        self.touch.set_hardware(Hardware {
            gamepad: self.pad_state.connected || attached.gamepad,
            keyboard,
        });
    }

    fn keyboard_direction(&self) -> Option<Dir> {
        [
            (KeyboardKey::KEY_UP, Dir::Up),
            (KeyboardKey::KEY_DOWN, Dir::Down),
            (KeyboardKey::KEY_LEFT, Dir::Left),
            (KeyboardKey::KEY_RIGHT, Dir::Right),
        ]
        .into_iter()
        .find(|(key, _)| self.rl.is_key_pressed(*key) || self.rl.is_key_pressed_repeat(*key))
        .map(|(_, direction)| direction)
    }

    fn keyboard_confirms(&self) -> bool {
        [
            KeyboardKey::KEY_ENTER,
            KeyboardKey::KEY_KP_ENTER,
            KeyboardKey::KEY_SPACE,
        ]
        .into_iter()
        .any(|key| self.rl.is_key_pressed(key))
    }

    fn read_frame_input(&self) -> FrameInput {
        let mut input = read_input(&self.rl);
        input.actions_down = self.pad_frame.actions_down.clone();
        input.actions_pressed = self.pad_frame.actions_pressed.clone();
        input
    }

    fn move_pad_cursor(&mut self, screen: (i32, i32), dt: f32) {
        let stick = self.pad_frame.stick;
        let position = self.rl.get_mouse_position();
        let next = cursor_step(
            (position.x, position.y),
            stick,
            dt,
            PAD_CURSOR_SPEED,
            (screen.0 as f32, screen.1 as f32),
        );
        if next != (position.x, position.y) {
            self.rl.set_mouse_position(Vector2::new(next.0, next.1));
        }
    }

    fn pump_lobby(&mut self) -> Option<OnlinePhase> {
        let now_ms = self.now_ms();
        let online = self.online.as_mut()?;
        online.update(now_ms);
        let phase = online.phase();
        if let OnlinePhase::Failed(reason) = &phase {
            let reason = reason.clone();
            self.dispatch(ScreenEvent::Failed(reason));
            return None;
        }
        Some(phase)
    }

    fn frame_link_question(&mut self) {
        if self.online.is_some() {
            if self.pump_lobby().is_none() {
                self.blank_frame();
                return;
            }
        } else if self.pump_paused() {
            return;
        }
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let metrics = MenuMetrics {
            scale,
            coarse: self.coarse,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        draw_veil(&mut d, screen, veil);
        self.ui.update_text_size(&mut d, scale);
        let layout = link_question_layout(screen, &metrics, self.ui.text_size(scale));
        let answer = draw_choice_dialog(
            &mut d,
            &mut self.ui,
            screen,
            scale,
            &layout,
            LINK_QUESTION,
            &[
                (LINK_QUESTION_JOIN, true, Emphasis::Primary),
                (LINK_QUESTION_STAY, false, Emphasis::Normal),
            ],
        );
        drop(d);
        match answer {
            Some(true) if !escape => {
                self.play_click();
                if let Some(link) = self.link_question.take() {
                    let choice = link_entry(&link, &net_backend::default_server());
                    self.enter_link(&link, choice);
                }
            }
            Some(false) => {
                self.play_click();
                self.link_question = None;
                self.nav_screen = None;
            }
            _ if escape => {
                self.link_question = None;
                self.nav_screen = None;
            }
            _ => {}
        }
    }

    fn prepare_setup_page(&mut self, players: usize, lobby: Option<usize>) -> (SetupLayout, bool) {
        let screen = screen_size(&self.rl);
        let now = self.rl.get_time();
        let key = PreviewKey::of(&self.setup.settings, players, self.setup.seed);
        self.map_preview.request(key, now);
        self.map_preview.update(now);
        let metrics = MenuMetrics {
            scale: ui_scale(screen, self.coarse),
            coarse: self.coarse,
        };
        let content = SetupContent {
            tab: self.setup.tab,
            lobby,
            drawn: self.setup.settings.terrain == TerrainMode::Drawn,
            tabs: SetupTab::ALL.map(|tab| self.ui.text_width(tab.label(), metrics.scale)),
            seats: self.setup.seats.len(),
        };
        let area = self.ui.menu_area(screen);
        let layout = setup_layout((area.w, area.h), metrics, &content).shifted(area.x, area.y);
        let dragged = self.scroll_setup_list(&layout);
        self.refresh_map_picture(&layout);
        (layout, dragged)
    }

    fn scroll_setup_list(&mut self, layout: &SetupLayout) -> bool {
        let frame = layout
            .scrolling(self.setup.tab)
            .filter(|_| self.setup.open.is_none())
            .and_then(|list| list.frame(layout.scale));
        self.scroll_frame(frame)
    }

    fn scroll_frame(&mut self, frame: Option<ListFrame>) -> bool {
        let focus_step = self.ui.take_nav_scroll();
        let Some(frame) = frame else {
            return false;
        };
        let input = read_input(&self.rl);
        let pad_wheel = self.pad_wheel();
        if let Some(direction) = focus_step {
            self.setup_scroll.follow(&frame, direction);
        }
        let dragged = self.setup_scroll.step(
            &frame,
            &ScrollInput {
                pointer: input.mouse,
                pressed: input.left_pressed,
                down: input.left_down,
                wheel: input.wheel,
                pad_wheel,
                touch: self.coarse,
                locked: false,
            },
        );
        self.ui.watch_scroll(self.setup_scroll.window(&frame));
        dragged
    }

    fn pad_wheel(&self) -> f32 {
        if self.pad_frame.pressed.contains(&crate::gamepad::Button::L1) {
            1.0
        } else if self.pad_frame.pressed.contains(&crate::gamepad::Button::R1) {
            -1.0
        } else {
            0.0
        }
    }

    fn refresh_map_picture(&mut self, layout: &SetupLayout) {
        let Some(map) = &layout.map else {
            return;
        };
        let (Some(image), Some(key)) = (self.map_preview.image(), self.map_preview.shown_key())
        else {
            self.map_picture = None;
            return;
        };
        let edge = 2 * layout.scale;
        let room = (map.preview.w - 2 * edge, map.preview.h - 2 * edge);
        let island = key.size.dimensions().0 as u32;
        let columns = shown_columns((island, image.height), room);
        let size = fitted((columns, image.height), room);
        if self.map_picture.as_ref().is_some_and(|picture| {
            (picture.key, picture.columns, picture.size) == (key, columns, size)
        }) {
            return;
        }
        let resized = image.middle(columns).resized(size.0, size.1);
        let pixels = RgbaImage {
            width: resized.width,
            height: resized.height,
            pixels: resized.rgba,
        };
        let texture = rgba_texture(&mut self.rl, &self.thread, &pixels);
        self.map_picture = Some(MapPicture {
            key,
            columns,
            size,
            texture,
        });
    }

    fn follow_setup_tab(&mut self, action: SetupAction) {
        if matches!(action, SetupAction::Tab(tab) if tab != self.setup.tab) {
            self.setup_scroll.reset();
        }
    }

    fn frame_host_lobby(&mut self) {
        let Some(_) = self.pump_lobby() else {
            self.blank_frame();
            return;
        };
        let now_ms = self.now_ms();
        let escape = self.escape_pressed;
        let copied = self.rl.get_time() < self.link_copied_until;
        let screen = screen_size(&self.rl);
        let Some(online) = self.online.as_ref() else {
            self.blank_frame();
            return;
        };
        let rows = lobby_rows(online.players(), online.local_index());
        let Some(invite) = online.invite().cloned() else {
            self.blank_frame();
            return;
        };
        let can_start = online.can_start();
        let players = online.players().len().max(2);
        let (layout, dragged) = self.prepare_setup_page(players, Some(rows.len()));
        let layout = match invite {
            Invite::Code(_) => layout,
            Invite::Nearby => layout.without_copy_link(),
        };
        let veil = self.veil();
        let view = SetupView {
            setup: &self.setup,
            lobby: Some(LobbyView {
                invite: &invite,
                rows: &rows,
                can_start,
                copied,
            }),
            previews: &[],
            map: self.map_picture.as_ref().map(|picture| &picture.texture),
            map_ready: self.map_preview.is_current(),
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let actions = self.ui.draw_setup(&mut d, &layout, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            if !self.setup.close() {
                self.dispatch(ScreenEvent::Back);
            }
            return;
        }
        for action in actions {
            self.play_click();
            match action {
                SetupAction::CopyLink => {
                    if let Invite::Code(code) = &invite {
                        self.copy_link(code.as_str());
                    }
                }
                SetupAction::Skin(_) => {
                    self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
                    return;
                }
                SetupAction::Start => {
                    if let Some(online) = self.online.as_mut() {
                        online.start_build(now_ms);
                    }
                    self.dispatch(ScreenEvent::StartOnline);
                    return;
                }
                SetupAction::Back => {
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
                setting => self.apply_lobby_setting(setting),
            }
        }
    }

    fn apply_lobby_setting(&mut self, action: SetupAction) {
        self.follow_setup_tab(action);
        let settings = self.setup.settings.clone();
        let seed = self.setup.seed;
        self.setup.apply(action);
        let Some(online) = self.online.as_mut() else {
            return;
        };
        if self.setup.settings != settings {
            online.set_settings(self.setup.settings.clone());
        }
        if self.setup.seed != seed {
            online.set_seed(self.setup.seed);
        }
    }

    fn shows_text_fields(&self) -> bool {
        match self.screen {
            Screen::JoinForm => true,
            Screen::OnlineMenu => self.online_access == Access::Bluetooth,
            _ => false,
        }
    }

    fn follow_text_fields(&mut self) -> bool {
        if platform::take_keyboard_dismissed() {
            self.join_editing = None;
        }
        let native = self.coarse && platform::text_fields_available();
        if native {
            self.join_editing = None;
            self.read_native_fields();
        }
        native
    }

    fn place_text_entry(&mut self, native: bool, rects: &[ViewRect]) {
        if native {
            self.publish_native_fields(rects);
        }
        platform::set_keyboard(
            self.join_editing
                .and_then(|index| rects.get(index).copied()),
        );
    }

    fn read_native_fields(&mut self) {
        let Some(text) = platform::read_text_fields() else {
            return;
        };
        let previous = std::mem::replace(&mut self.native_focus, text.focused);
        merge_fields(
            (&mut self.join_code, JOIN_TEXT_CAPACITY - 1),
            (&mut self.join_name, NAME_TEXT_CAPACITY - 1),
            &text,
            previous,
        );
    }

    fn publish_native_fields(&mut self, rects: &[ViewRect]) {
        let fields = form_fields(
            rects,
            (&self.join_code, JOIN_TEXT_CAPACITY - 1),
            (&self.join_name, NAME_TEXT_CAPACITY - 1),
        );
        let encoded = encode_fields(&fields);
        if self.native_fields.as_ref() != Some(&encoded) {
            platform::show_text_fields(&fields);
            self.native_fields = Some(encoded);
        }
    }

    fn hide_native_fields(&mut self) {
        if self.native_fields.take().is_some() {
            self.native_focus = None;
            platform::hide_text_fields();
        }
    }

    fn frame_join_form(&mut self) {
        let native = self.follow_text_fields();
        let escape = self.escape_pressed && self.join_editing.is_none();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let can_join = join_form_state(&self.join_code, &self.join_name)
            .link
            .is_some();
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let drawn = self.ui.draw_join_form(
            &mut d,
            screen,
            scale,
            JoinFormView {
                code: &mut self.join_code,
                name: &mut self.join_name,
                editing: &mut self.join_editing,
                can_join,
                native,
                native_focus: self.native_focus,
                paste: paste_offered(platform::IS_MOBILE, platform::text_fields_available()),
            },
        );
        draw_veil(&mut d, screen, veil);
        drop(d);
        self.place_text_entry(native, &drawn.fields);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        match drawn.action {
            Some(JoinFormAction::Join) => {
                self.play_click();
                if self.start_join() {
                    self.dispatch(ScreenEvent::JoinOnline);
                }
            }
            Some(JoinFormAction::Paste) => {
                self.play_click();
                self.paste_join_code();
            }
            Some(JoinFormAction::Skin) => {
                self.play_click();
                self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
            }
            Some(JoinFormAction::Back) => {
                self.play_click();
                self.dispatch(ScreenEvent::Back);
            }
            None => {}
        }
    }

    fn paste_join_code(&mut self) {
        if let Some(clipboard) = platform::paste_text() {
            paste_invitation(&mut self.join_code, &clipboard, JOIN_TEXT_CAPACITY - 1);
            self.join_editing = None;
        }
    }

    fn frame_client_lobby(&mut self) {
        let Some(phase) = self.pump_lobby() else {
            self.blank_frame();
            return;
        };
        if matches!(phase, OnlinePhase::Build | OnlinePhase::Playing) {
            self.dispatch(ScreenEvent::OnlineBuild);
            return;
        }
        let now_ms = self.now_ms();
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let rows = self
            .online
            .as_ref()
            .map(|online| lobby_rows(online.players(), online.local_index()))
            .unwrap_or_default();
        let list = self.ui.client_name_list(screen, scale, rows.len().max(1));
        let dragged = self.scroll_frame(list.frame(scale));
        let view = ClientLobbyView {
            connecting: phase == OnlinePhase::Connecting,
            slow: connect_hint_due(self.join_started_ms, now_ms),
            nearby: self.online.as_ref().is_some_and(OnlineMatch::is_nearby),
            rows: &rows,
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let action = self.ui.draw_client_lobby(&mut d, screen, scale, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape || action == Some(ClientLobbyAction::Back) {
            self.play_click();
            self.dispatch(ScreenEvent::Back);
        } else if action == Some(ClientLobbyAction::Skin) {
            self.play_click();
            self.dispatch(ScreenEvent::OpenSkins(SkinTarget::Online));
        }
    }

    fn frame_failed(&mut self, reason: &str) {
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let lines = [reason.to_string()];
        let card = ResultCard {
            title: "Erreur",
            headline: ("", theme().text),
            lines: &lines,
            button: "Retour",
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if clicked || escape {
            self.play_click();
            self.dispatch(ScreenEvent::Back);
        }
    }

    fn frame_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let items = menu_items(DEV_TOOLS, platform::CAN_QUIT);
        let labels: Vec<MenuButton> = items
            .iter()
            .map(|(item, label)| {
                let button = MenuButton::new(label).icon(item.icon());
                if *item == MenuItem::Play {
                    button.primary()
                } else {
                    button
                }
            })
            .collect();
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw_lively(&mut d, screen);
        let clicked = self.ui.draw_menu(&mut d, screen, scale, &labels);
        draw_veil(&mut d, screen, veil);
        drop(d);
        let Some(index) = clicked else {
            return;
        };
        if let Some(audio) = &self.audio {
            audio.click();
        }
        match items[index].0 {
            MenuItem::Quit => {
                platform::leave();
                self.quit_requested = !IS_WEB && !IS_MOBILE;
            }
            item => self.dispatch(ScreenEvent::Menu(item)),
        }
    }

    fn frame_play_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let escape = self.escape_pressed;
        let items = play_items(self.online_access);
        let mut labels: Vec<MenuButton> = items
            .iter()
            .map(|(item, label)| {
                let button = MenuButton::new(label).icon(item.icon());
                if *item == MenuItem::Local {
                    button.primary()
                } else {
                    button
                }
            })
            .collect();
        labels.push(MenuButton::new("Retour").icon(Icon::ArrowLeft));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self
            .ui
            .draw_buttons(&mut d, screen, scale, "Jouer", &labels);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(index) = clicked else {
            return;
        };
        self.play_click();
        match items.get(index) {
            Some((item, _)) => self.dispatch(ScreenEvent::Menu(*item)),
            None => self.dispatch(ScreenEvent::Back),
        }
    }

    fn frame_dev(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let escape = self.escape_pressed;
        let mut labels: Vec<MenuButton> = DEV_ITEMS
            .iter()
            .map(|(item, label)| MenuButton::new(label).icon(item.icon()))
            .collect();
        labels.push(MenuButton::new("Retour").icon(Icon::ArrowLeft));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self
            .ui
            .draw_buttons(&mut d, screen, scale, "Développement", &labels);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(index) = clicked else {
            return;
        };
        self.play_click();
        match DEV_ITEMS.get(index) {
            Some((item, _)) => self.dispatch(ScreenEvent::Menu(*item)),
            None => self.dispatch(ScreenEvent::Back),
        }
    }

    fn frame_dev_sprites(&mut self) {
        self.dev.open(&self.source);
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        let (events, choice) = {
            let DevSession {
                editor,
                view,
                status,
                ..
            } = &mut self.dev;
            let Some(editor) = editor.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let events = view.frame(&mut d, &mut self.ui, editor, &context);
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.save_sprites();
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = escape;
            for event in events {
                match event {
                    ViewEvent::Save => self.save_sprites(),
                    ViewEvent::Back => back = true,
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    fn frame_dev_sounds(&mut self) {
        self.dev.open_sounds();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        let (events, choice) = {
            let DevSession {
                sounds,
                sound_view,
                status,
                ..
            } = &mut self.dev;
            let Some(editor) = sounds.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let events = sound_view.frame(&mut d, &mut self.ui, editor, &context);
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.save_sounds();
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = escape;
            for event in events {
                match event {
                    SoundEvent::Play => self.preview_sound(),
                    SoundEvent::Save => self.save_sounds(),
                    SoundEvent::Back => back = true,
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    fn frame_dev_chat(&mut self) {
        self.dev.open_chat();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let input = read_input(&self.rl);
        let seconds = self.rl.get_frame_time();
        let escape = self.escape_pressed;
        let confirming = self.dev.confirm_leave;
        let (events, choice) = {
            let DevSession {
                chat,
                chat_view,
                status,
                ..
            } = &mut self.dev;
            let Some(editor) = chat.as_mut() else {
                return;
            };
            let context = FrameContext {
                input: &input,
                screen,
                scale,
                seconds,
                status,
                locked: confirming,
            };
            let mut d = self.rl.begin_drawing(&self.thread);
            let events = chat_view.frame(&mut d, &mut self.ui, &self.battle, editor, &context);
            let choice = if confirming {
                draw_leave_dialog(&mut d, &mut self.ui, screen, scale)
            } else {
                None
            };
            (events, choice)
        };
        let mut leave = false;
        if confirming {
            match choice {
                Some(LeaveChoice::Save) => {
                    self.dev.save_chat(&sf_assets::source_dir());
                    leave = !self.dev.is_dirty();
                    self.dev.confirm_leave = false;
                }
                Some(LeaveChoice::Discard) => leave = true,
                Some(LeaveChoice::Cancel) => self.dev.confirm_leave = false,
                None if escape => self.dev.confirm_leave = false,
                None => {}
            }
        } else {
            let mut back = escape;
            for event in events {
                match event {
                    ChatEvent::Save => {
                        self.dev.save_chat(&sf_assets::source_dir());
                    }
                    ChatEvent::Back => back = true,
                }
            }
            if back {
                leave = self.dev.request_leave();
            }
        }
        if leave {
            self.dev.close();
            self.dispatch(ScreenEvent::Back);
        }
    }

    fn preview_sound(&mut self) {
        let Some(params) = self
            .dev
            .sounds
            .as_ref()
            .map(|editor| editor.params().clone())
        else {
            return;
        };
        if let Some(bank) = self.audio.as_mut() {
            bank.preview(&params);
        }
    }

    fn save_sounds(&mut self) {
        let changed = self.dev.save_sounds(&sf_assets::source_dir());
        if let Some(bank) = self.audio.as_mut() {
            for (sfx, params) in &changed {
                bank.replace(*sfx, params);
            }
        }
    }

    fn save_sprites(&mut self) {
        if self.dev.save(&mut self.source, &sf_assets::source_dir()) {
            let catalog = self.source.catalog();
            self.scenery_view
                .reload(&mut self.atlas, self.source.catalog());
            self.battle.reload(&mut self.atlas, catalog);
            self.backdrop
                .reload_sprites(&mut self.atlas, &self.source.catalog());
        }
    }

    fn frame_online_menu(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let nearby = self.online_access == Access::Bluetooth;
        let native = nearby && self.follow_text_fields();
        let editing = self.join_editing.is_some();
        let escape = self.escape_pressed && !editing;
        if self.escape_pressed && editing {
            self.join_editing = None;
        }
        let items = online_items(self.online_access, platform::CAN_HOST_NEARBY);
        let mut labels: Vec<MenuButton> = items
            .iter()
            .map(|(item, label)| MenuButton::new(label).icon(item.icon()))
            .collect();
        labels.push(MenuButton::new("Retour").icon(Icon::ArrowLeft));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let (clicked, field) = if nearby {
            let title = ("Bluetooth", Icon::Bluetooth);
            let entry = TextEntry {
                editing: &mut self.join_editing,
                native,
                native_focus: self.native_focus,
            };
            let name = (&mut self.join_name, entry);
            let (clicked, field) = self
                .ui
                .draw_named_menu(&mut d, screen, scale, title, name, &labels);
            (clicked, Some(field))
        } else {
            let clicked = self
                .ui
                .draw_buttons(&mut d, screen, scale, "En ligne", &labels);
            (clicked, None)
        };
        draw_veil(&mut d, screen, veil);
        drop(d);
        if let Some(field) = field {
            self.place_text_entry(native, &[field]);
        }
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(index) = clicked else {
            self.follow_pick();
            return;
        };
        self.play_click();
        match items.get(index) {
            Some((MenuItem::Join, _)) if nearby => self.choose_nearby(),
            Some((item, _)) => self.dispatch(ScreenEvent::Menu(*item)),
            None => self.dispatch(ScreenEvent::Back),
        }
    }

    fn frame_setup(&mut self) {
        let screen = screen_size(&self.rl);
        let escape = self.escape_pressed;
        let seat_skins = self.seat_skins(self.setup.seats.len());
        let look = self.preview_look();
        self.skin_previews
            .prepare(&mut self.atlas, look, &seat_skins);
        let (layout, dragged) = self.prepare_setup_page(self.setup.seats.len(), None);
        let veil = self.veil();
        let previews: Vec<Option<&Sprite>> = seat_skins
            .iter()
            .map(|skin| {
                self.skin_previews
                    .frames(skin)
                    .and_then(|frames| frames.first())
            })
            .collect();
        let view = SetupView {
            setup: &self.setup,
            lobby: None,
            previews: &previews,
            map: self.map_picture.as_ref().map(|picture| &picture.texture),
            map_ready: self.map_preview.is_current(),
            first_row: self.setup_scroll.first_row,
            dragged,
        };
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let actions = self.ui.draw_setup(&mut d, &layout, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            if !self.setup.close() {
                self.dispatch(ScreenEvent::Back);
            }
            return;
        }
        for action in actions {
            self.play_click();
            self.follow_setup_tab(action);
            if let Some(event) = self.setup.apply(action) {
                self.dispatch(event);
            }
        }
    }

    fn pump_paused(&mut self) -> bool {
        let Some(mut run) = self.run.take() else {
            return false;
        };
        let event = self.pump_online(&mut run, true);
        self.run = Some(run);
        let Some(event) = event else {
            return false;
        };
        self.blank_frame();
        self.dispatch(event);
        true
    }

    fn preview_look(&self) -> Option<sf_assets::look::Look> {
        Some(Look::resolve(None, self.launch_theme).sprites())
    }

    fn skin_code_of(&self, target: SkinTarget) -> SkinCode {
        match target {
            SkinTarget::Seat(seat) => self
                .settings
                .skins
                .seats
                .get(seat)
                .copied()
                .unwrap_or_else(|| Skin::default_for(seat).to_code()),
            SkinTarget::Online => self.settings.skins.online,
        }
    }

    fn begin_skin_edit(&mut self, target: SkinTarget) {
        self.skin_draft = Skin::from_code(self.skin_code_of(target));
        self.skin_pose = Pose::Standing;
    }

    fn commit_skin(&mut self, target: SkinTarget) {
        let code = self.skin_draft.to_code();
        match target {
            SkinTarget::Seat(seat) => {
                if let Some(slot) = self.settings.skins.seats.get_mut(seat) {
                    *slot = code;
                }
            }
            SkinTarget::Online => {
                self.settings.skins.online = code;
                if let Some(online) = self.online.as_mut() {
                    online.set_skin(code);
                }
            }
        }
        self.save_settings();
    }

    fn frame_skins(&mut self, target: SkinTarget) {
        if target == SkinTarget::Online && self.online.is_some() {
            let Some(phase) = self.pump_lobby() else {
                self.blank_frame();
                return;
            };
            if matches!(phase, OnlinePhase::Build | OnlinePhase::Playing) {
                self.screen = Screen::ClientLobby;
                self.dispatch(ScreenEvent::OnlineBuild);
                return;
            }
        }
        let escape = self.escape_pressed;
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let draft = self.skin_draft;
        let look = self.preview_look();
        let pose = self.skin_pose;
        self.skin_previews
            .prepare_pose(&mut self.atlas, look, &[draft], pose);
        let frame = if self.settings.graphics.animations {
            (self.rl.get_time() * 2.0) as usize % 2
        } else {
            0
        };
        let veil = self.veil();
        let frames = self.skin_previews.pose_frames(&draft, pose).unwrap_or(&[]);
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let view = SkinView {
            skin: draft,
            frames,
            frame,
        };
        let actions = self.ui.draw_skins(&mut d, screen, scale, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        for action in actions {
            self.play_click();
            match action {
                SkinAction::Edit(edit) => {
                    self.skin_draft = apply_edit(self.skin_draft, edit);
                    self.skin_pose = if shows_canopy(edit) {
                        Pose::Falling
                    } else {
                        Pose::Standing
                    };
                }
                SkinAction::Shuffle => {
                    let mut rng = XorShift::new((self.rl.get_time() * 1000.0) as u32);
                    self.skin_draft = random_skin(self.skin_draft, &mut rng);
                    self.skin_pose = Pose::Standing;
                }
                SkinAction::Confirm => {
                    self.commit_skin(target);
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
                SkinAction::Back => {
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
            }
        }
    }

    fn commit_settings(&mut self) {
        self.save_settings();
        if let Some(run) = self.run.as_mut() {
            run.controls.set_bindings(self.settings.bindings.clone());
        }
        self.apply_graphics();
        if let Some(audio) = &self.audio {
            audio.set_volume(self.settings.volume);
        }
    }

    fn frame_settings(&mut self) {
        if self.pump_paused() {
            return;
        }
        let now = self.rl.get_time();
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let keyboard_tab = !IS_MOBILE || platform::hardware().keyboard;
        if !keyboard_tab && self.settings_state.tab == SettingsTab::Keyboard {
            self.settings_state.tab = SettingsTab::General;
        }
        let tab = self.settings_state.tab;
        let area = self.ui.menu_area(screen);
        let mut layout = settings_layout(tab, (area.w, area.h), scale, self.coarse, IS_WEB)
            .shifted(area.x, area.y);
        if !keyboard_tab {
            layout = layout.without_tab(SettingsTab::Keyboard);
        }
        let input = read_input(&self.rl);
        let mut typed = Vec::new();
        while let Some(character) = self.rl.get_char_pressed() {
            typed.push(character);
        }
        if self.escape_pressed {
            if self.settings_state.capture.take().is_none() {
                self.blank_frame();
                self.dispatch(ScreenEvent::Back);
                return;
            }
        } else if let Some((action, slot)) = self.settings_state.capture {
            let released = match tab {
                SettingsTab::Gamepad => match captured_button(&self.pad_frame.pressed) {
                    Capture::Bind(button) => {
                        Some(self.settings.gamepad.assign(action, slot, button))
                    }
                    Capture::Nothing | Capture::Cancel => None,
                },
                _ => captured(&input.pressed, &typed)
                    .map(|(key, glyph)| self.settings.bindings.assign(action, slot, key, glyph)),
            };
            if let Some(released) = released {
                self.settings_state.capture = None;
                self.settings_state.notice =
                    released_notice(&released).map(|text| (text, now + NOTICE_SECONDS));
                self.commit_settings();
            }
        }
        let total = layout.total_rows;
        let visible = layout.visible_rows;
        let frame = ListFrame {
            list: layout.list,
            bar: layout.bar,
            bar_hit: layout.bar_hit,
            pitch: layout.row_pitch,
            total,
            visible,
        };
        let pad_wheel = self.pad_wheel();
        let scroll_input = ScrollInput {
            pointer: input.mouse,
            pressed: input.left_pressed,
            down: input.left_down,
            wheel: input.wheel,
            pad_wheel,
            touch: false,
            locked: false,
        };
        let mut before_drag = self.settings_state.scroll;
        before_drag.step(&frame, &scroll_input);
        let zoom_track = zoom_slider_track(tab, &layout, before_drag.first_row);
        let slider = self.settings_state.slider.step(
            zoom_track.as_ref(),
            input.mouse,
            input.left_pressed,
            input.left_down,
        );
        let sliding = self.settings_state.slider.held() || slider.released;
        let list_dragged = self.settings_state.scroll.step(
            &frame,
            &ScrollInput {
                touch: self.coarse,
                locked: sliding,
                ..scroll_input
            },
        );
        let view = SettingsView {
            layout: &layout,
            tab: self.settings_state.tab,
            bindings: &self.settings.bindings,
            key_names: &self.key_names,
            pad: &self.settings.gamepad,
            pad_connected: self.pad_state.connected,
            capture: self.settings_state.capture,
            first_row: self.settings_state.scroll.first_row,
            notice: self.settings_state.notice_at(now),
            mouse: input.mouse,
            right_pressed: input.right_pressed,
            settings: &self.settings,
            web: IS_WEB,
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        if list_dragged || sliding {
            d.gui_lock();
        }
        let mut actions = self.ui.draw_settings(&mut d, screen, scale, &view);
        d.gui_unlock();
        draw_veil(&mut d, screen, veil);
        drop(d);
        actions.extend(
            slider
                .value
                .filter(|&value| value != self.settings.zoom_sensitivity)
                .map(SettingsAction::SetZoomSensitivity),
        );
        for action in actions {
            if !matches!(action, SettingsAction::SetZoomSensitivity(_)) {
                self.play_click();
            }
            match action {
                SettingsAction::SetZoomSensitivity(value) => {
                    self.settings.zoom_sensitivity = value;
                }
                SettingsAction::Tab(tab) => {
                    self.settings_state.tab = tab;
                    self.settings_state.scroll.reset();
                    self.settings_state.capture = None;
                }
                SettingsAction::ChoosePreset(preset) => {
                    self.settings.graphics.choose_preset(preset, IS_WEB);
                    self.commit_settings();
                }
                SettingsAction::StepOption(option, direction) => {
                    self.settings.graphics.step(option, direction, IS_WEB);
                    self.commit_settings();
                }
                SettingsAction::StepGeneral(option, direction) => {
                    self.settings.step_general(option, direction);
                    self.commit_settings();
                }
                SettingsAction::Capture(action, slot) => {
                    self.settings_state.capture = Some((action, slot));
                    self.settings_state.notice = None;
                }
                SettingsAction::Clear(action, slot) => {
                    match tab {
                        SettingsTab::Gamepad => self.settings.gamepad.clear(action, slot),
                        _ => self.settings.bindings.clear(action, slot),
                    }
                    self.settings_state.capture = None;
                    self.commit_settings();
                }
                SettingsAction::Defaults => {
                    match tab {
                        SettingsTab::General => self.settings.reset_general(),
                        SettingsTab::Graphics => self.settings.reset_graphics(),
                        SettingsTab::Keyboard => self.settings.bindings.reset(),
                        SettingsTab::Gamepad => self.settings.gamepad.reset(),
                    }
                    self.settings_state.capture = None;
                    self.settings_state.notice = None;
                    self.commit_settings();
                }
                SettingsAction::Back => {
                    self.dispatch(ScreenEvent::Back);
                    return;
                }
            }
        }
        if slider.released {
            self.commit_settings();
        }
    }

    fn frame_paused(&mut self) {
        if self.pump_paused() {
            return;
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let escape = self.escape_pressed;
        let veil = self.veil();
        let lesson = matches!(
            &self.screen,
            Screen::Paused(previous) if matches!(**previous, Screen::Lesson(_))
        );
        let mission = match &self.screen {
            Screen::Paused(previous) => match **previous {
                Screen::Mission(weapon) => Some(weapon),
                _ => None,
            },
            _ => None,
        };
        let mut buttons = vec![MenuButton::new("Reprendre").icon(Icon::Play).primary()];
        let mut events = vec![ScreenEvent::Resume];
        if let Some(weapon) = mission {
            buttons.push(MenuButton::new("Recommencer").icon(Icon::Refresh));
            events.push(ScreenEvent::StartMission(weapon));
        }
        buttons.push(MenuButton::new("Réglages").icon(Icon::Settings));
        events.push(ScreenEvent::OpenSettings);
        let quit = if mission.is_some() {
            "Quitter la mission"
        } else if lesson {
            "Quitter la leçon"
        } else {
            "Abandonner"
        };
        buttons.push(MenuButton::new(quit).icon(Icon::LogOut));
        events.push(ScreenEvent::Abandon);
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self
            .ui
            .draw_buttons(&mut d, screen, scale, "Pause", &buttons);
        draw_veil(&mut d, screen, veil);
        drop(d);
        let chosen = clicked.and_then(|index| events.get(index).cloned());
        if let Some(event) = chosen.or(escape.then_some(ScreenEvent::Resume)) {
            self.dispatch(event);
        }
    }
}

impl App {
    fn frame_run(&mut self, step: fn(&mut Self, &mut MatchRun) -> Option<ScreenEvent>) {
        let Some(mut run) = self.run.take() else {
            self.blank_frame();
            return;
        };
        let ticking = self.screen == Screen::RoundEnd;
        let event = match self.pump_online(&mut run, ticking) {
            Some(event) => {
                self.blank_frame();
                Some(event)
            }
            None => step(self, &mut run),
        };
        self.run = Some(run);
        if let Some(event) = event {
            self.dispatch(event);
        }
    }

    fn pump_online(&mut self, run: &mut MatchRun, ticking: bool) -> Option<ScreenEvent> {
        let now_ms = self.now_ms();
        let frame_seconds = self.rl.get_frame_time();
        let Some(MatchSource::Online(online)) = run.source.as_mut() else {
            return None;
        };
        self.step_simulated_room(now_ms);
        online.update(now_ms);
        if online.take_resynced() {
            run.stale_view = true;
            if let Some(game) = online.game()
                && game.phase() == Phase::MatchOver
            {
                run.match_winner = game.winner();
                if let Some(audio) = &self.audio {
                    audio.play(match_end_cue(run.match_winner, &run.seats));
                }
                return Some(ScreenEvent::MatchOver);
            }
        }
        let local = online.local_index();
        for (from, text) in online.drain_chat() {
            if Some(from) != local
                && usize::from(from) < run.seats.len()
                && let Some(message) = QuickMessage::from_text(&text)
            {
                run.chat.post(from, message);
            }
        }
        if let OnlinePhase::Failed(reason) = online.phase() {
            return Some(ScreenEvent::Failed(reason));
        }
        if !ticking {
            return None;
        }
        for _ in 0..run.timestep.advance(frame_seconds, false) {
            online.tick_idle();
        }
        let round = online.game()?.round();
        let mut outcome = None;
        let events = online.drain_game_events();
        run.stale_view |= visible_from(&events) > 0;
        run.rewound |= starts_second_action(&events);
        for event in events {
            match event {
                GameEvent::RoundOver { winner } => run.round_summary = Some((round, winner)),
                GameEvent::MatchOver { winner } => {
                    run.match_winner = winner;
                    outcome = Some(ScreenEvent::MatchOver);
                }
                _ => {}
            }
        }
        outcome
    }

    fn wheel_steps(&mut self, wheel: f32, dt: f32) -> i32 {
        let amount = zoom_amount(wheel, self.device_wheel);
        self.zoom_wheel
            .push(amount, self.settings.zoom_sensitivity, dt)
    }

    fn play_click(&self) {
        if let Some(audio) = &self.audio {
            audio.click();
        }
    }

    fn turn_card(&mut self, teams: &[Team], player: usize) -> bool {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let tint = player_color(teams, player as u8);
        let title = format!("Au tour de {}", player_name(player as u8));
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_titled(
            &mut d,
            screen,
            scale,
            (&title, tint),
            &[MenuButton::new("Prêt").primary()],
        );
        draw_veil(&mut d, screen, veil);
        drop(d);
        if clicked.is_some() {
            self.play_click();
        }
        clicked.is_some()
    }

    fn build_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.escape_pressed {
            self.blank_frame();
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let ui = layout(
            screen,
            run.settings.materials.len(),
            self.coarse,
            self.panel_view,
        );
        let viewport_size = viewport_screen(&ui);
        let now_ms = self.now_ms();
        let online_phase = match run.source.as_ref() {
            Some(MatchSource::Online(online)) => Some((online.phase(), online.local_index())),
            _ => None,
        };
        let is_online = online_phase.is_some();
        let current = if let Some((phase, index)) = online_phase {
            match phase {
                OnlinePhase::Build => usize::from(index?),
                OnlinePhase::Playing => {
                    if sf_profile::ENABLED {
                        self.begin_recorded_match(None);
                    }
                    run.enter_battle(screen);
                    self.blank_frame();
                    return Some(ScreenEvent::BuildDone);
                }
                _ => {
                    self.blank_frame();
                    return None;
                }
            }
        } else {
            let Some(current) = run.build.as_ref().and_then(HotSeatBuild::current) else {
                let started = self.rl.get_time();
                let mut clock = || self.rl.get_time();
                let (mut local, steps) = run.build.take()?.into_match_timed(&mut clock);
                if self.logs_launch() {
                    for step in &steps {
                        crate::launch_log::report(
                            &format!("into_match {}", step.name),
                            step.millis,
                        );
                    }
                }
                self.log_launch_since("into_match", started);
                if sf_profile::ENABLED {
                    self.begin_recorded_match(Some(&mut local));
                }
                run.source = Some(MatchSource::Local(Box::new(local)));
                run.enter_battle(screen);
                self.blank_frame();
                return Some(ScreenEvent::BuildDone);
            };
            current
        };
        if run.acknowledged != Some(current) {
            self.zoom_wheel.reset();
            if run.card_for != Some(current) {
                run.card_for = Some(current);
                self.panel_view = PanelView::default();
                self.panel_gesture = PanelGesture::default();
                self.restart_screen_clock();
            }
            if is_online || self.turn_card(&run.teams, current) {
                let first_zone = run.acknowledged.is_none();
                run.acknowledged = Some(current);
                run.timestep = Timestep::new();
                run.grid.invalidate();
                let zone = canvas_of(&mut run.build, &mut run.source)?.zone();
                let framing = zone_camera(zone, viewport_size);
                if first_zone {
                    run.camera = framing;
                } else {
                    run.camera.glide_to(framing.center, framing.level);
                }
            }
            return None;
        }
        let dt = self.rl.get_frame_time().min(MAX_ANIMATION_STEP);
        run.clock += dt;
        self.move_pad_cursor(screen, dt);
        let mut input = self.read_frame_input();
        self.touch
            .read(&self.rl, &mut input, self.settings.touch.controls, None);
        if !self.ui.nav_visible() {
            input.left_down |= input.actions_down.contains(&Action::Fire);
            input.left_pressed |= input.actions_pressed.contains(&Action::Fire);
        }
        let (ui, gesture) = self.scroll_panel(screen, run.settings.materials.len(), &input);
        let viewport_size = viewport_screen(&ui);
        let over_ui = ui.over_ui(input.mouse) || ui.over_floating(input.mouse) || gesture.captured;
        let viewport_mouse = (
            input.mouse.0 - ui.viewport.x as f32,
            input.mouse.1 - ui.viewport.y as f32,
        );
        let mut wheel = 0.0;
        let mut pinch = None;
        for command in commands(&input, over_ui) {
            match command {
                Command::Zoom(amount) => wheel = amount,
                Command::Pinch(ratio) => pinch = Some(ratio),
                Command::PanScreen(dx, dy) => run.camera.pan_screen((dx, dy)),
                Command::ToggleStats => self.toggle_stats(),
                _ => {}
            }
        }
        let wheel_steps = self.wheel_steps(wheel, dt);
        if wheel_steps != 0 {
            run.camera
                .zoom_by(wheel_steps, viewport_mouse, viewport_size);
        }
        if let Some(ratio) = pinch {
            run.camera.pinch(ratio, viewport_mouse, viewport_size);
        }
        let key_zoom = run.controls.zoom_steps(&input);
        if key_zoom != 0 {
            run.camera.zoom_by(key_zoom, viewport_mouse, viewport_size);
        }
        let graphics = self.settings.graphics;
        run.camera
            .step(motion_dt(dt, graphics.animations), viewport_size);
        run.camera.clamp_to(run.settings.grid_size());
        let cell = run.camera.cell_at(viewport_mouse, viewport_size);
        let stroke = run.brush.stroke(
            cell,
            input.left_down && !over_ui,
            input.left_pressed && !over_ui,
        );
        let ticks = run.timestep.advance(self.rl.get_frame_time(), false);
        if let (
            Some(Stroke::Line {
                from,
                to,
                radius,
                mat,
            }),
            Some(canvas),
        ) = (stroke, canvas_of(&mut run.build, &mut run.source))
        {
            canvas.stroke(
                IVec2 {
                    x: from.0,
                    y: from.1,
                },
                IVec2 { x: to.0, y: to.1 },
                radius,
                mat,
            );
            if input.left_pressed
                && let Some(audio) = &self.audio
            {
                audio.paint();
            }
        }
        if let Some(build) = run.build.as_mut() {
            for _ in 0..ticks {
                build.tick();
            }
            if build.current() != Some(current) {
                self.blank_frame();
                return None;
            }
        }
        let seconds_left = match run.build.as_ref() {
            Some(build) => build.ticks_left().div_ceil(60),
            None => run.build_ends_ms.saturating_sub(now_ms).div_ceil(1000) as u32,
        };
        let canvas = canvas_of(&mut run.build, &mut run.source)?;
        let zone = canvas.zone();
        let dirty = canvas.take_render_dirty();
        run.grid.set_cave_wall(false);
        run.grid.set_look(Look::resolve(None, self.launch_theme));
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, canvas.world(), dirty, dt);
        let budget = canvas.remaining_budget();
        run.grid.render(
            &mut self.rl,
            &self.thread,
            &run.camera,
            &ui.viewport,
            theme().background,
        );
        let state = BuildPanelState {
            material: run.material,
            erasing: run.brush.tool == Tool::Erase,
            radius: run.brush.radius(),
            player: current as u8,
            seconds_left,
            budget,
        };
        let zoom = run.camera.zoom;
        let origin = run
            .camera
            .cell_to_screen((zone.min_x, zone.min_y), viewport_size);
        let far_corner = run
            .camera
            .cell_to_screen((zone.max_x + 1, zone.max_y + 1), viewport_size);
        let zone_pixels = (
            origin.0 + ui.viewport.x,
            origin.1 + ui.viewport.y,
            far_corner.0 - origin.0,
            far_corner.1 - origin.1,
        );
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        d.clear_background(color(theme().background));
        let fog_seconds = if graphics.animated_fog {
            run.clock
        } else {
            0.0
        };
        self.battle
            .draw_fog(&mut d, &ui.viewport, zoom, fog_seconds);
        if let Some((x, y, w, h)) = visible_part(zone_pixels, &ui.viewport) {
            let mut clipped = d.begin_scissor_mode(x, y, w, h);
            run.grid.draw(&mut clipped, &run.camera, &ui.viewport);
        }
        let actions = self.ui.draw_build_panel(
            &mut d,
            &ui,
            &state,
            &run.settings.materials,
            gesture.dragged,
        );
        let floating = self
            .ui
            .draw_build_floating(&mut d, &ui, &state, gesture.dragged);
        let fold_clicked = self.ui.draw_panel_chrome(&mut d, &ui, gesture.dragged);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if fold_clicked {
            self.toggle_panel();
        }
        for action in actions.into_iter().chain(floating) {
            self.play_click();
            match action {
                BuildAction::Select(material) => {
                    run.material = material;
                    run.brush.tool = Tool::Paint(material);
                }
                BuildAction::Paint => run.brush.tool = Tool::Paint(run.material),
                BuildAction::Erase => run.brush.tool = Tool::Erase,
                BuildAction::SetBrush(radius) => run.brush.set_radius(radius),
                BuildAction::Pause => return Some(ScreenEvent::Pause),
                BuildAction::Done => match run.source.as_mut() {
                    Some(MatchSource::Online(online)) => online.submit_zone(),
                    _ => run.build.as_mut()?.finish_current(),
                },
            }
        }
        None
    }

    fn battle_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        let mut part = sf_profile::phase(Name::Inputs);
        let ending = matches!(self.screen, Screen::MissionEnd(_));
        if self.escape_pressed && !run.chat.is_open() {
            run.controls.forget_taps();
            self.blank_frame();
            return Some(if ending {
                ScreenEvent::Back
            } else {
                ScreenEvent::Pause
            });
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let viewport = ViewRect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        };
        let watching = watching_now(run);
        run.spectator.update_watching(watching);
        run.controls.set_watching(watching);
        let bots: Vec<_> = match run.source.as_ref() {
            Some(MatchSource::Local(local)) => (0..run.seats.len() as u8)
                .filter_map(|player| Some((player, local.personality(player)?)))
                .collect(),
            _ => Vec::new(),
        };
        run.reactions.set_bots(&bots);
        run.reactions.set_teams(&run.teams);
        run.reactions.set_player_bubbles(
            self.settings.player_bubbles || (DEV_TOOLS && self.playground.is_some()),
        );
        let mut input = self.read_frame_input();
        self.note_device(run);
        let scene = self.mission_scene(run, screen);
        let (safe, hud) = match &scene {
            Some(scene) => (scene.safe, scene.hud.clone()),
            None => {
                let safe =
                    SafeScreen::new(screen, self.insets, scale).with_players(run.seats.len());
                (safe, safe.hud())
            }
        };
        let speed_offered = run.source.as_ref().is_some_and(|source| {
            let online = matches!(source, MatchSource::Online(_));
            source.course().is_none()
                && source
                    .game()
                    .is_some_and(|game| FastForward::offered(game, &run.seats, online))
        });
        run.fast_forward.update(speed_offered);
        let bar = safe.bar(speed_offered);
        let mut playground_click = None;
        let playground_layout = self.playground.as_ref().filter(|_| DEV_TOOLS).map(|play| {
            playground_layout(
                screen,
                scale,
                self.ui.text_size(scale),
                play.tab,
                hud.top_bar.y + hud.top_bar.h,
            )
        });
        if let (Some(play), Some(layout)) = (self.playground.as_ref(), playground_layout.as_ref()) {
            if layout.panel.contains(input.mouse) {
                input.left_pressed = false;
                input.left_down = false;
                input.wheel = 0.0;
            } else if play.tool.is_some()
                && input.left_pressed
                && !hud.top_bar.contains(input.mouse)
            {
                playground_click = Some(run.camera.cell_at(input.mouse, screen));
                input.left_pressed = false;
                input.left_down = false;
            }
        }
        let below_top_bar = hud.top_bar.y + hud.top_bar.h;
        let over_room = self.shield_room_panel(&mut input, screen, scale, below_top_bar);
        run.controls.set_layout(hud.clone());
        let choosing = run
            .source
            .as_ref()
            .and_then(|source| Some((source, source.game()?)))
            .filter(|(source, game)| {
                game.phase() == Phase::TimeChoice && local_human_turn(&run.seats, source, game)
            })
            .map(|_| safe.choices());
        run.controls.set_choice_buttons(choosing);
        run.controls.pad_menu_step(self.pad_frame.step);
        let mut pad = safe.pad();
        if let Some(source) = run.source.as_ref()
            && let Some(game) = source.game()
        {
            let show = pad_show(&PadNeeds::of(
                game,
                PadMoment {
                    local_turn: local_human_turn(&run.seats, source, game),
                    menu_open: run.controls.menu_open(),
                    chat_available: chat_sender(run).is_some(),
                    zoom: run.camera.level,
                    zoom_range: run.camera.levels(),
                    choosing: choosing.is_some(),
                },
            ));
            pad.shown = show.shown;
            pad.idle = show.idle;
        }
        let allowed = pad_parts(self.settings.touch.controls);
        pad.shown = pad.shown.intersection(allowed);
        pad.idle = pad.idle.intersection(allowed);
        if scene.is_some() {
            mission_pad(&mut pad);
        }
        pad.absorbing = self.touch.absorbing(self.rl.get_time(), pad.shown);
        let label_width = (0..message_count())
            .map(|index| self.ui.text_width(&row_text(index), scale))
            .max()
            .unwrap_or(0);
        let chat_layout = safe.chat(self.coarse, label_width);
        let blocked = if run.chat.is_open() {
            Some(chat_layout.panel)
        } else {
            run.controls.menu_open().then_some(hud.weapon_menu)
        };
        let fuse_seconds = run
            .source
            .as_ref()
            .and_then(|source| source.game())
            .map_or(3, |game| game.fuse_seconds());
        let digging = run.source.as_ref().is_some_and(|source| {
            source.game().is_some_and(|game| {
                game.drill().is_some() && local_human_turn(&run.seats, source, game)
            })
        });
        let pause_touched = self
            .touch
            .read(
                &self.rl,
                &mut input,
                self.settings.touch.controls,
                (!ending).then_some(PadSpec {
                    layout: &pad,
                    blocked,
                    fuse_seconds,
                    digging,
                }),
            )
            .pause_requested();
        if ending {
            input = FrameInput::default();
        }
        if pause_touched {
            run.controls.forget_taps();
            self.blank_frame();
            return Some(ScreenEvent::Pause);
        }
        let sender = chat_sender(run);
        let chat_was_open = run.chat.is_open();
        let picked = run.chat.update(
            &MenuInput {
                frame: &input,
                bindings: &self.settings.bindings,
                step: self.pad_frame.step,
                escape: self.escape_pressed,
                rows: &chat_layout.rows,
            },
            sender.is_some(),
        );
        if let (Some(message), Some(player)) = (picked, sender)
            && run.chat.post(player, message)
            && let Some(MatchSource::Online(online)) = run.source.as_mut()
        {
            online.send_chat(message.text);
        }
        run.controls.set_chat_open(run.chat.is_open());
        let graphics = self.settings.graphics;
        let frame_seconds = self.rl.get_frame_time();
        let dt = frame_seconds.min(MAX_ANIMATION_STEP);
        run.chat.advance(dt);
        let anim_dt = motion_dt(dt, graphics.animations);
        self.touch.animate(anim_dt);
        self.stats.push_frame(frame_seconds);
        run.clock += dt;
        run.pan_idle += dt;
        let mut panned = false;
        let mut wheel = 0.0;
        let mut pinch = None;
        self.zoom_wheel
            .follow_menu(run.controls.menu_open() || run.chat.is_open());
        for command in commands(&input, false) {
            match command {
                Command::Zoom(amount) => wheel = amount,
                Command::Pinch(ratio) => pinch = Some(ratio),
                Command::PanScreen(dx, dy) => {
                    run.camera.pan_screen((dx, dy));
                    run.pan_idle = 0.0;
                    panned = true;
                    if watching {
                        run.spectator.free();
                    }
                }
                Command::ToggleStats => self.toggle_stats(),
                Command::SaveProfile => self.save_black_box(run),
                _ => {}
            }
        }
        let wheel_steps = self.wheel_steps(wheel, dt);
        let mut zoomed = wheel_steps != 0;
        let source = ZoomSource::Wheel;
        if zoom_camera(&mut run.camera, wheel_steps, source, input.mouse, screen) {
            run.pan_idle = 0.0;
        }
        let over_playground = playground_layout
            .as_ref()
            .is_some_and(|layout| layout.panel.contains(input.mouse));
        if let Some(ratio) = pinch.filter(|_| !over_playground && !over_room) {
            run.camera.pinch(ratio, input.mouse, screen);
            zoomed = true;
            run.pan_idle = 0.0;
        }
        let over_bar = bar.contains(input.mouse) || chat_was_open;
        let drag = run
            .drag
            .update(input.left_pressed, input.left_down, input.mouse, over_bar);
        let living_count = run
            .source
            .as_ref()
            .and_then(MatchSource::game)
            .map_or(0, |game| living_players(game).len());
        let offered_bar = bar.offering(living_count, run.spectator.mode());
        if watching && !chat_was_open {
            let clicked = offered_bar.hit(input.mouse).filter(|_| input.left_pressed);
            let keys = run
                .controls
                .held_bar_buttons(&input, run.fast_forward.chosen());
            run.bar_presses
                .update(clicked, input.left_down, &keys, anim_dt);
        } else {
            run.bar_presses = BarPresses::default();
        }
        if watching
            && !chat_was_open
            && let Some(game) = run.source.as_ref().and_then(MatchSource::game)
        {
            let living = living_players(game);
            run.spectator.drop_dead(&living);
            let mut step = run.controls.spectator_step(&input);
            let mut auto = run.controls.spectator_auto(&input);
            if let Some(rate) = run.controls.speed_choice(&input) {
                run.fast_forward.choose(rate);
            }
            run.fast_forward.step(run.controls.speed_step(&input));
            if input.left_pressed {
                match offered_bar.hit(input.mouse) {
                    Some(BarHit::Previous) => step = -1,
                    Some(BarHit::Next) => step = 1,
                    Some(BarHit::Auto) => auto = true,
                    Some(BarHit::Speed(rate)) => run.fast_forward.choose(rate),
                    None => {}
                }
            }
            if step != 0 {
                run.spectator
                    .cycle(&living, game.active_player(), step.signum());
            }
            if auto {
                run.spectator.auto();
            }
            if let Some(delta) = drag {
                run.camera.pan_screen(delta);
                run.spectator.free();
                run.pan_idle = 0.0;
            }
        }
        let mut control_input = input.clone();
        if watching {
            run.pointer = PointerGesture::default();
        } else {
            let over_hud = chat_was_open
                || choosing.is_some_and(|buttons| {
                    buttons.iter().any(|button| button.contains(input.mouse))
                })
                || run.controls.menu_open()
                || hud.top_bar.contains(input.mouse)
                || hud.weapon_card.contains(input.mouse);
            let gesture =
                run.pointer
                    .update(input.left_down, input.mouse, over_hud, input.right_down);
            if let Some(delta) = gesture.pan {
                run.camera.pan_screen(delta);
                panned = true;
            }
            control_input.left_pressed = gesture.click.is_some();
            if let Some(point) = gesture.click {
                control_input.mouse = point;
            }
        }
        let recenter = run.controls.center_requested(&input);
        let key_zoom = run.controls.zoom_steps(&input);
        zoomed |= key_zoom != 0;
        zoom_camera(
            &mut run.camera,
            key_zoom,
            ZoomSource::Keys,
            input.mouse,
            screen,
        );
        run.camera.step(anim_dt, screen);
        if std::mem::take(&mut run.stale_view) {
            run.reset_view();
        }
        let mut source = run.source.as_mut()?;
        let cell = run.camera.cell_at(control_input.mouse, screen);
        let mouse_cell = Some(IVec2 {
            x: cell.0,
            y: cell.1,
        });
        let mut human = run
            .controls
            .input(&control_input, mouse_cell, source.game()?);

        if DEV_TOOLS
            && let (Some(play), MatchSource::Local(local)) =
                (self.playground.as_mut(), &mut *source)
        {
            if let Some(cell) = playground_click {
                play.click(cell);
            }
            for command in play.take_commands() {
                local.game_mut().apply_dev(command);
            }
            if let Some(mood) = play.take_mood() {
                let game = local.game();
                let target = game
                    .active_unit()
                    .and_then(|id| game.units().get(usize::from(id)))
                    .filter(|unit| unit.alive)
                    .or_else(|| game.units().iter().find(|unit| unit.alive));
                if let Some(unit) = target {
                    run.reactions.trigger(unit, mood);
                }
            }
            if let Some(theme) = play.take_theme() {
                self.launch_theme = theme;
            }
        }
        let speed = self
            .playground
            .as_ref()
            .filter(|_| DEV_TOOLS)
            .map_or(1.0, Playground::speed);
        let rate = source
            .game()
            .map_or(1, |game| run.fast_forward.rate(game.phase()));
        let ticks = run.timestep.advance_scaled(frame_seconds * speed, rate);
        let interpolate = graphics.interpolation;
        let mut outcome = None;
        let mut sim_seconds = 0.0;
        let walking = human.buttons.intersects(Buttons::LEFT | Buttons::RIGHT);
        let mut blasts: Vec<(f32, f32)> = Vec::new();
        let mut rewound = std::mem::take(&mut run.rewound);
        run.controls
            .queue_commands(std::mem::take(&mut human.commands));
        part.next(Name::Ticks);
        let ticks_started = self.rl.get_time();
        let mut ran = 0;
        for _ in 0..ticks {
            let elapsed = self.rl.get_time() - ticks_started;
            if ran > 0 && out_of_budget(rate, elapsed, source.game()?.phase()) {
                break;
            }
            ran += 1;
            let commands = run.controls.tick_commands();
            run.motion.capture(source.game()?);
            let started = self.rl.get_time();
            let mut given = TickInput {
                buttons: run.controls.tick_buttons(human.buttons),
                commands,
            };
            if sf_profile::ENABLED {
                given = self.simulated_input(source.game()?, given);
            }
            if ending {
                given = TickInput::default();
            }
            let tick_before = source.game()?.tick();
            let shelled = source
                .game()?
                .projectiles()
                .iter()
                .any(|projectile| projectile.load == Load::Shell);
            source.advance(given);
            sim_seconds += self.rl.get_time() - started;
            let game = source.game()?;
            run.motion.settle(game);
            if let Some(probe) = self.probe.as_mut() {
                probe.observe_tick(game.tick(), || game.world().checksum());
            }
            if game.tick() != tick_before
                && let Some(cue) = timer_cue(game.phase(), game.phase_ticks_left())
                && let Some(audio) = &self.audio
            {
                audio.play(cue);
            }
            run.power_marks.observe(game);
            let tick = game.tick();
            let round = game.round();
            let events = source.drain_events();
            if sf_profile::ENABLED {
                self.observe_simulated(&events, source.game()?);
            }
            let hum = run.vehicle_hum.observe(source.game()?);
            if let Some(audio) = &self.audio {
                for cue in cues_for_tick(&events, source.game()?.vehicles())
                    .into_iter()
                    .chain(hum)
                {
                    audio.play(cue);
                }
            }
            let visible = visible_from(&events);
            if visible > 0 {
                run.reset_view();
                blasts.clear();
                source = run.source.as_mut()?;
                rewound |= starts_second_action(&events);
            }
            run.reactions.observe(&events[visible..], source.game()?);
            run.director.observe(&events[visible..], source.game()?);
            let events = &events[visible..];
            for event in events.iter().cloned() {
                if let Some(at) = shell_blast(&event, shelled) {
                    run.particles
                        .burst(at, SHELL_FIRE_RADIUS, &FLAME_COLORS, graphics.particles);
                }
                match event {
                    GameEvent::Toppled { x, y, cells } => {
                        let radius = cells.isqrt().clamp(4, 14) as i32;
                        run.particles
                            .burst((x, y), radius, &DUST_COLORS, graphics.particles);
                    }
                    GameEvent::VehicleDestroyed { .. } => run.effects.jolt(WRECK_SHAKE),
                    GameEvent::VehicleDamaged { vehicle, amount } => {
                        if let Some((x, y)) = damage_anchor(source.game()?, events, vehicle) {
                            run.effects.hurt_vehicle(vehicle, x, y, amount);
                        }
                    }
                    GameEvent::VehicleFired { vehicle, .. } => {
                        let fired = source.game()?.vehicles().iter().find(|v| v.id == vehicle);
                        if fired.is_some_and(|v| v.kind == VehicleKind::Tank) {
                            run.effects.recoil(vehicle);
                        }
                    }
                    GameEvent::Beam { from, to, .. } => {
                        run.effects.beam((from.x, from.y), (to.x, to.y));
                    }
                    GameEvent::AtomicImpact { .. } => run.effects.flash(),
                    GameEvent::ShieldRaised { unit } => run.effects.raise_bubble(unit),
                    GameEvent::ShieldHit { unit } => run.effects.strike_bubble(unit),
                    GameEvent::ShieldFaded { unit } => {
                        if let Some(faded) = source.game()?.units().get(usize::from(unit)) {
                            let center = faded.center();
                            run.effects.pop_bubble(unit, center.x, center.y);
                        }
                    }
                    GameEvent::Teleported { unit } | GameEvent::Arrived { unit } => {
                        if let Some(arrived) = source.game()?.units().get(usize::from(unit)) {
                            let rect = arrived.rect();
                            let x = (rect.min_x + rect.max_x) / 2;
                            run.effects
                                .teleport(Some(unit), x, rect.max_y, graphics.animations);
                        }
                    }
                    GameEvent::CrateArrived { x, y, .. } => {
                        run.effects.teleport(
                            None,
                            x,
                            y + sf_game::CRATE_SIZE / 2,
                            graphics.animations,
                        );
                    }
                    GameEvent::RopeHooked { .. } if graphics.animations => {
                        run.effects.throw_rope();
                    }
                    GameEvent::Explosion { x, y, radius } => {
                        blasts.push((x as f32, y as f32));
                        run.effects.explode(x, y, radius);
                        if let Some(row) = blast_surface(source.game()?.world(), x, y, radius) {
                            run.ripples.splash(
                                x as f32,
                                row as f32,
                                RippleMode {
                                    animated: graphics.animations,
                                    level: graphics.particles,
                                },
                            );
                        }
                        if graphics.particles != ParticleLevel::None {
                            let palette = terrain_palette(source.game()?.world(), (x, y), radius);
                            run.particles
                                .burst((x, y), radius, &palette, graphics.particles);
                        }
                    }
                    GameEvent::UnitDamaged { unit, amount, .. } => {
                        run.tracker.mark_hurt(unit, tick);
                        if let Some(hurt) = source.game()?.units().get(usize::from(unit)) {
                            let (x, y) = announce_anchor(hurt.rect());
                            run.effects.hurt(unit, x, y, amount);
                        }
                    }
                    GameEvent::SeasonChanged { season } => {
                        run.season_banner = Some((season, BANNER_SECONDS));
                    }
                    GameEvent::WeaponSelected { .. } | GameEvent::TurnStarted { .. } => {
                        run.tracker.mark_drawn(tick);
                    }
                    GameEvent::WeaponFired { unit, weapon } => {
                        run.tracker.mark_fired(unit, tick);
                        if weapon.spec().aiming.charges()
                            && let Some(shooter) = source.game()?.units().get(usize::from(unit))
                        {
                            run.power_marks.fired(shooter.player);
                        }
                    }
                    GameEvent::CratePicked { unit, kind } => {
                        if let Some(picker) = source.game()?.units().get(usize::from(unit)) {
                            let (x, y) = announce_anchor(picker.rect());
                            run.effects.announce(x, y, crate_message(kind));
                        }
                    }
                    GameEvent::RoundOver { winner } => {
                        run.round_summary = Some((round, winner));
                        if !sf_profile::ENABLED || self.record.is_none() {
                            outcome = Some(ScreenEvent::RoundOver);
                        }
                    }
                    GameEvent::MatchOver { winner } => {
                        run.match_winner = winner;
                        if let Some(audio) = &self.audio {
                            audio.play(match_end_cue(winner, &run.seats));
                        }
                        outcome = Some(ScreenEvent::MatchOver);
                    }
                    _ => {}
                }
            }
            if outcome.is_some() {
                break;
            }
        }
        if ran > 0 {
            self.stats
                .push_sim(sim_seconds as f32 * 1000.0 / ran as f32);
        }
        sf_profile::counter(Name::TicksPerFrame, ran);
        part.next(Name::Effects);
        let dirty = source.take_render_dirty();
        let dirty_overlay = self
            .playground
            .as_ref()
            .filter(|play| DEV_TOOLS && play.overlays.dirty_rects)
            .map(|_| dirty.clone())
            .unwrap_or_default();
        let game = source.game()?;
        if run.scene_round != game.round() {
            run.scene_round = game.round();
            run.whole_scene = game.scene().clone();
            run.scene = run.whole_scene.clone();
        }
        for rect in &dirty {
            for sprite in run.scene.prune(game.world(), *rect) {
                if graphics.particles != ParticleLevel::None {
                    run.particles.burst(
                        (sprite.x, sprite.y - 1),
                        DECOR_DUST_RADIUS,
                        &dust_palette(&sprite, game.season()),
                        graphics.particles,
                    );
                }
            }
        }
        run.tracker.observe(game.units(), game.tick());
        run.reactions.sense(game, frame_seconds);
        let chat_bubbles = run
            .chat
            .bubbles(game.units(), game.active_player().zip(game.active_unit()));
        let feed_lines = run.chat.feed(game.units(), |player| {
            player_label(source, &run.teams, player)
        });
        let late_frames =
            (sf_profile::ENABLED && graphics.show_stats).then(|| frame_bars(&sf_profile::recent()));
        let feed_rise = if graphics.show_stats {
            let bars_rise = late_frames
                .as_ref()
                .map_or(0, |bars| self.ui.frame_bars_height(bars, scale) + 2 * scale);
            (STATS_HEIGHT + 2) * scale + bars_rise
        } else {
            0
        };
        let world_dt = dt * rate as f32;
        let follow_dt = anim_dt * rate as f32;
        run.effects.advance(world_dt);
        run.particles.advance(world_dt);
        run.ripples.advance(world_dt);
        let ripple_mode = RippleMode {
            animated: graphics.animations,
            level: graphics.particles,
        };
        for unit in game.units() {
            let rect = unit.rect();
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let surface = surface_row(game.world(), center_x, rect.max_y);
            let wet = unit.alive && surroundings(game.world(), rect).in_water;
            run.ripples.observe(
                Swimmer {
                    unit: unit.id,
                    wet,
                    floating: unit.floating(),
                    moving: run.tracker.is_moving(unit.id, game.tick()),
                    x: center_x as f32,
                    surface: surface.unwrap_or(rect.max_y) as f32,
                },
                ripple_mode,
                world_dt,
            );
        }
        run.particles.ignite(
            world_dt,
            graphics.particles,
            game.units()
                .iter()
                .filter(|unit| unit.alive && unit.burning())
                .map(|unit| {
                    let rect = unit.rect();
                    (
                        ((rect.min_x + rect.max_x + 1) / 2) as f32,
                        rect.min_y as f32 - 1.0,
                    )
                }),
        );
        run.season_banner = run
            .season_banner
            .map(|(season, left)| (season, left - dt))
            .filter(|&(_, left)| left > 0.0);
        part.next(Name::Camera);
        let alpha = if game.phase() == Phase::TimeChoice {
            0.0
        } else {
            run.timestep.alpha()
        };
        let interpolated = interpolate && game.phase() != Phase::TimeChoice;
        sf_profile::counter(Name::Lag, profile::lag_us(alpha, interpolated));
        let world_size = (game.world().width(), game.world().height());
        let bounded = game.settings().sea_margin() > 0;
        let advanced = self.follow_mission(run, dt);
        outcome = outcome.or(advanced);
        let stage = Self::stage_mode(
            run,
            screen,
            CameraSigns {
                by_hand: zoomed || panned,
                recenter: recenter || rewound,
            },
        );
        let mission = scene
            .as_ref()
            .and_then(|scene| self.mission_frame(run, scene, dt));
        let source = run.source.as_ref()?;
        let game = source.game()?;
        let own_turn = !watching && game.active_player().is_some();
        let unit_center = active_unit_center(game);
        let facts = TurnFacts {
            own_turn,
            active: game.active_player().zip(game.active_unit()),
            shot_in_flight: shot_in_flight(game),
            transport: transport_in_view(game),
            panned,
            recenter: recenter || rewound,
            settled: unit_center
                .is_none_or(|center| run.follow.at_focus(center, GLIDE_ARRIVAL_CELLS)),
            walking: on_the_move(game, walking),
            unit_at: unit_center.map(|(x, y)| (x as i32, y as i32)),
        };
        if let Some(view) = scene
            .as_ref()
            .map(|scene| scene.view)
            .filter(|_| stage == Some(StageMode::Stage))
        {
            if view.level != run.camera.level {
                run.camera.set_level(view.level);
            }
            run.camera.center = run.follow.update_to(view.center, follow_dt);
            let held = TurnFacts {
                panned: true,
                ..facts
            };
            run.intent.update(held, dt);
        } else {
            let tracking = if own_turn {
                let tracking = run.intent.update(facts, dt);
                if run.intent.glide_started() {
                    run.follow.restart_from(run.camera.center);
                }
                tracking
            } else {
                run.intent.update(TurnFacts::default(), dt);
                Tracking::Free
            };
            let manual_pan = if own_turn {
                tracking == Tracking::Free
            } else {
                run.pan_idle < MANUAL_PAN_SECONDS
                    || (watching && run.spectator.mode() == CameraMode::Free)
            };
            let lead = if interpolate {
                run.motion.focus_lead(game, alpha)
            } else {
                (0.0, 0.0)
            };
            let watched = watching.then(|| run.spectator.focus(game)).flatten();
            let on_unit = own_turn && matches!(tracking, Tracking::Glide | Tracking::Walk);
            let auto_view = match run.spectator.mode() {
                CameraMode::Auto => true,
                CameraMode::Free => run.auto_zoom.is_framing(),
                CameraMode::Player(_) => false,
            };
            let reframes = auto_view && !on_unit;
            run.director.update(
                game,
                if graphics.animations {
                    follow_dt
                } else {
                    world_dt
                },
            );
            let directing = watching && run.spectator.mode() == CameraMode::Auto;
            let lowest = Camera::lowest_level(world_size, screen, bounded);
            let preferred = run.auto_zoom.preferred(run.camera.level);
            let wanted = reframes
                .then(|| {
                    plane_framing(game, screen, preferred, lowest).or_else(|| {
                        run.director
                            .damage_framing(game, screen, preferred, lowest)
                            .filter(|_| directing)
                    })
                })
                .flatten()
                .map(|framing| framing.level);
            if let Some(level) = run.auto_zoom.update(wanted, run.camera.level, zoomed)
                && level != run.camera.level
            {
                run.camera.set_level(level);
            }
            let framed = (reframes && !manual_pan)
                .then(|| plane_framing(game, screen, run.camera.level, run.camera.level))
                .flatten();
            let damage = (directing && !manual_pan && framed.is_none())
                .then(|| {
                    run.director
                        .damage_framing(game, screen, run.camera.level, run.camera.level)
                })
                .flatten();
            let focus = match (watched, framed) {
                _ if on_unit => {
                    let target = unit_center.unwrap_or(run.camera.center);
                    let lead = if interpolate {
                        run.motion.active_lead(game, alpha)
                    } else {
                        (0.0, 0.0)
                    };
                    run.follow
                        .update_to((target.0 + lead.0, target.1 + lead.1), follow_dt)
                }
                (Some(target), _) if !manual_pan => run.follow.update_to(target, follow_dt),
                (_, Some(framing)) => run.follow.frame(game, framing, follow_dt),
                _ if let Some(framing) = damage => run.follow.update_to(framing.focus, follow_dt),
                _ => run
                    .follow
                    .update(game, follow_dt, manual_pan, run.camera.center, lead),
            };
            if !manual_pan {
                run.camera.center = focus;
            }
        }
        let limits = scene.as_ref().map_or(world_size, |scene| {
            scene.view.reach(world_size, run.camera.zoom)
        });
        keep_in_view(&mut run.camera, limits, screen, bounded);
        let mut view_camera = run.camera;
        let shake = if graphics.screen_shake {
            run.effects.shake()
        } else {
            (0.0, 0.0)
        };
        view_camera.center.0 += shake.0;
        view_camera.center.1 += shake.1;
        if bounded {
            view_camera.clamp_inside(limits, screen);
        }
        if game.round() != run.seen_round {
            run.seen_round = game.round();
            run.hud_anim.snap();
            run.grid.invalidate();
            run.scenery = None;
            run.motion.clear();
            run.ripples.clear();
            run.reactions.clear();
            run.director.reset();
        }
        if !graphics.animations {
            run.hud_anim.snap();
        }
        let players = game.scores().len().max(1);
        run.hud_anim.update(
            world_dt,
            &team_totals(game.units(), players),
            game.wind(),
            timer_is_urgent(game.phase_ticks_left()),
            run.controls.menu_open(),
        );
        part.next(Name::Terrain);
        let upload_started = self.rl.get_time();
        run.grid
            .prepare_battle(battle_grid(game.settings(), self.bench_scenery));
        run.grid
            .sync_dirty(&mut self.rl, &self.thread, game.world(), dirty, dt);
        let upload_ms = ((self.rl.get_time() - upload_started) * 1000.0) as f32;
        part.next(Name::Scenery);
        let look = Look::resolve(game.season(), self.launch_theme);
        run.grid.set_look(look);
        self.battle.set_look(&mut self.atlas, look.sprites());
        self.battle.set_liquids(LiquidTints::of(look));
        let underground = game.settings().is_underground();
        let sky = backdrop_color(look, underground);
        let screen_cells = (viewport.w, viewport.h);
        let view_origin = view_camera.target_origin_cell(screen_cells);
        let view_size = view_camera.covering_size(screen_cells);
        let (world_width, world_height) = world_size;
        if self.bench_scenery && !underground && run.scenery.is_none() {
            let seed = game.world().seed() ^ u64::from(game.round());
            if self.logs_launch() {
                crate::launch_log::report("first upload", f64::from(upload_ms));
            }
            let started = self.rl.get_time();
            self.scenery_view.set_seed(&mut self.atlas, seed);
            self.log_launch_since("scenery set_seed", started);
            let started = self.rl.get_time();
            let config = SceneryConfig::of_map(game.settings(), seed);
            let mut scenery = Scenery::new(config, look.sprites(), graphics.particles);
            self.log_launch_since("scenery new", started);
            let started = self.rl.get_time();
            let runs = open_sea_runs(game.world(), config.sea_level);
            self.log_launch_since("open_sea_runs", started);
            let started = self.rl.get_time();
            scenery.place_floaters(&runs);
            self.log_launch_since("place_floaters", started);
            run.scenery = Some(scenery);
        }
        if run.scenery.is_some() {
            run.weather.set_kind(WeatherKind::of_look(look));
            run.weather.advance(
                dt,
                game.wind() as f32 / WIND_MAX as f32 * WEATHER_WIND,
                (view_size.0 as f32, view_size.1 as f32),
                if graphics.animations {
                    graphics.particles
                } else {
                    ParticleLevel::None
                },
                WEATHER_GAME_DENSITY,
            );
        }
        let measure = crate::bench::measures_scenery(self.probe.is_some());
        let mut advance = || {
            let Some(scenery) = run.scenery.as_mut() else {
                return;
            };
            scenery.advance(&SceneryInput {
                dt,
                wind: game.wind() as f32 / WIND_MAX as f32,
                planes: &plane_spots(
                    game.flyovers(),
                    game.tick(),
                    world_width,
                    world_height,
                    if interpolate { alpha } else { 0.0 },
                ),
                blasts: &blasts,
                view: (
                    view_origin.0 as f32,
                    view_origin.1 as f32,
                    view_size.0 as f32,
                    view_size.1 as f32,
                ),
                look: look.sprites(),
                level: graphics.particles,
                animated: graphics.animations,
            });
        };
        let advance_ms = if measure {
            timed(&self.rl, advance).1
        } else {
            advance();
            0.0
        };
        self.scenery_view
            .set_look(&mut self.atlas, look.sprites(), look.water());
        let scenery_seconds = if graphics.animations { run.clock } else { 0.0 };
        let scenery_view = &self.scenery_view;
        let scenery = run.scenery.as_ref();
        let map_scene = &run.scene;
        let match_season = game.season();
        let weather = &run.weather;
        let mut draw_ms = 0.0;
        let base_row = scene.is_some().then_some(world_height);
        draw_stats::begin_frame();
        run.grid.render_with(
            &mut self.rl,
            &self.thread,
            &view_camera,
            &viewport,
            sky,
            (
                |mode, mapping| {
                    draw_stats::section(Category::Scenery);
                    let mut counted = CountingDraw::new(mode);
                    if let Some(scenery) = scenery {
                        let started = measure.then(std::time::Instant::now);
                        scenery_view.draw(&mut counted, scenery, &mapping, scenery_seconds);
                        draw_stats::section(Category::Particles);
                        weather.draw(
                            &mut counted,
                            &|x, y| (x - mapping.origin_cell.0, y - mapping.origin_cell.1),
                            1,
                        );
                        draw_stats::section(Category::Scenery);
                        if let Some(started) = started {
                            draw_ms = started.elapsed().as_secs_f32() * 1000.0;
                        }
                    }
                    let mut blended = mode.begin_blend_mode(BlendMode::BLEND_ALPHA_PREMULTIPLY);
                    draw_bridge(&mut CountingDraw::new(&mut blended), &mapping, map_scene);
                },
                |mode, mapping| {
                    draw_stats::section(Category::Scenery);
                    let mut counted = CountingDraw::new(mode);
                    if let Some(row) = base_row {
                        scenery_view.draw_base(&mut counted, &mapping, row);
                    }
                    let mut blended = mode.begin_blend_mode(BlendMode::BLEND_ALPHA_PREMULTIPLY);
                    draw_decor(
                        &mut CountingDraw::new(&mut blended),
                        scenery_view,
                        &mapping,
                        map_scene,
                        match_season,
                    );
                },
            ),
        );
        if let Some(probe) = self.probe.as_mut() {
            probe.record(FrameSample {
                seconds: frame_seconds,
                sim_ms: (ran > 0).then(|| sim_seconds as f32 * 1000.0 / ran as f32),
                upload_ms,
                scenery_ms: advance_ms + draw_ms,
                particles: run.particles.len(),
                camera_px: (
                    run.camera.center.0 * run.camera.zoom,
                    run.camera.center.1 * run.camera.zoom,
                ),
                draw: draw_stats::last_frame(),
            });
        }
        draw_stats::report();
        part.next(Name::WorldDraw);
        let local_turn = local_human_turn(&run.seats, source, game);
        let guide = run
            .aim_guide
            .refresh(game, game.settings().aim_guide, local_turn);
        let wall_preview = run.wall_preview.refresh(game, local_turn);
        let veil = self.veil();
        let future = time_look(game.time_split());
        self.time_screen.advance(future.is_some(), dt);
        let world = WorldPass {
            sky,
            grid: &run.grid,
            battle: &self.battle,
            ui: &self.ui,
            frame: WorldFrame {
                game,
                camera: &view_camera,
                viewport,
                effects: &run.effects,
                tracker: &run.tracker,
                particles: &run.particles,
                blend: interpolate.then_some(Blend {
                    motion: &run.motion,
                    alpha,
                }),
                light: graphics.explosion_light,
                seconds: run.clock,
                guide,
                wall_preview,
                palette: run.grid.palette(),
                marks: &run.power_marks,
                reactions: &run.reactions,
                chat_bubbles: &chat_bubbles,
                animations: graphics.animations,
                ripples: &run.ripples,
                scale,
            },
            scenery: scenery.map(|scenery| (scenery_view, scenery)),
        };
        if future.is_some() {
            let target = self.time_screen.prepare(&mut self.rl, &self.thread, screen);
            let mut texture = self.rl.begin_texture_mode(&self.thread, target);
            world.draw(&mut CountingDraw::new(&mut texture));
        }
        let notice = if sf_profile::ENABLED {
            self.live_notice()
        } else {
            None
        };
        let mut raw = self.rl.begin_drawing(&self.thread);
        let mut d = CountingDraw::new(&mut raw);
        match future {
            None => world.draw(&mut d),
            Some(look) => {
                d.clear_background(color(sky));
                self.time_screen.present(
                    &mut d,
                    &TimeFrame {
                        look,
                        screen,
                        scale,
                        clock: run.clock,
                        animated: graphics.animations,
                    },
                );
                self.sharp_shader.apply();
            }
        }
        draw_stats::report();
        part.next(Name::Hud);
        draw_stats::section(Category::Effects);
        let flash = run
            .effects
            .flash_alpha(graphics.screen_shake && graphics.animations);
        if flash > 0.0 {
            let white = Color::new(255, 255, 255, (flash * 255.0).round() as u8);
            d.draw_rectangle(0, 0, screen.0, screen.1, white);
        }
        draw_stats::section(Category::Hud);
        let mut pause_clicked = false;
        if let Some(mission) = &mission {
            let pause_button = (self.touch.shown() && !ending)
                .then(|| {
                    pad.parts()
                        .into_iter()
                        .find(|(part, _)| *part == PadPart::Button(PadControl::Options))
                        .map(|(_, rect)| rect)
                })
                .flatten();
            self.ui.update_text_size(&mut d, scale);
            self.ui.draw_marks(
                &mut d,
                &MarkView {
                    marks: &mission.marks,
                    labels: &self.battle.hp_labels(),
                    origin: (0, 0),
                    camera: &view_camera,
                    screen: (viewport.w, viewport.h),
                    area: safe.area,
                    panel: hud.top_bar,
                    pause: pause_button,
                    clock: run.clock,
                    animated: graphics.animations,
                    scale,
                },
            );
            pause_clicked = mission.draw_overlay(&mut d, &self.ui, &self.battle, scale);
        } else {
            self.battle.draw_hud(
                &mut d,
                &self.ui,
                &HudFrame {
                    game,
                    layout: &hud,
                    screen,
                    scale,
                    anim: &run.hud_anim,
                    menu_cursor: run.controls.menu_cursor(),
                    pointer: input.mouse,
                    pointer_down: input.left_down,
                    spectator: watching.then(|| BarView {
                        layout: bar.offering(living_players(game).len(), run.spectator.mode()),
                        mode: run.spectator.mode(),
                        speed: run.fast_forward.chosen(),
                        presses: run.bar_presses,
                        opacity: self.settings.touch.opacity,
                    }),
                    chat: run.chat.is_open().then(|| ChatMenuView {
                        layout: &chat_layout,
                        cursor: run.chat.cursor(),
                    }),
                    feed: &feed_lines,
                    feed_origin: (
                        safe.area.x + scale * 2,
                        hud.top_bar.y + hud.top_bar.h + scale * 2 + feed_rise,
                    ),
                },
            );
        }
        if let Some(play) = self.playground.as_mut().filter(|_| DEV_TOOLS) {
            draw_overlays(
                &mut d,
                play.overlays,
                &OverlayFrame {
                    game,
                    camera: &view_camera,
                    viewport: (viewport.w, viewport.h),
                    origin: (viewport.x, viewport.y),
                    dirty: &dirty_overlay,
                },
            );
            if let Some(layout) = playground_layout.as_ref() {
                draw_panel(&mut d, &self.ui, play, layout, scale);
            }
        }
        #[cfg(any(debug_assertions, feature = "profile"))]
        if DEV_TOOLS
            && self.record.is_none()
            && let Some(room) = self.simulated.as_mut()
            && let MatchSource::Online(online) = source
        {
            let text = self.ui.text_size(scale);
            let layout = room_layout(screen, scale, text, room.links(), below_top_bar);
            draw_room_panel(&mut d, &self.ui, room, online, &layout, scale);
        }
        if let Some((season, left)) = run.season_banner {
            draw_banner(
                &mut d,
                &self.ui,
                screen,
                hud.top_bar.y + hud.top_bar.h,
                season,
                left,
                scale,
            );
        }
        if !run.controls.menu_open() && !run.chat.is_open() {
            let time_overlay = future.map(|look| {
                let overlay = match game.time_split() {
                    Some(split) if game.phase() == Phase::TimeChoice => {
                        if local_turn {
                            TimeOverlay::Choosing {
                                shown: split.shown,
                                seconds: timer_seconds(game.phase_ticks_left()),
                            }
                        } else {
                            TimeOverlay::Waiting
                        }
                    }
                    _ => TimeOverlay::Playing,
                };
                (look, overlay)
            });
            let choosing = matches!(time_overlay, Some((_, TimeOverlay::Choosing { .. })));
            let awaited = match source {
                MatchSource::Online(online) if !choosing => online.waiting_for(),
                _ => None,
            };
            if let Some(player) = awaited {
                let name = player_label(source, &run.teams, player);
                draw_waiting(&mut d, &self.ui, &safe.prompt(), &name, scale);
            } else if let Some((look, overlay)) = time_overlay {
                draw_time_overlay(
                    &mut d,
                    &self.ui,
                    &TimeOverlayView {
                        overlay,
                        look,
                        area: safe.area,
                        prompt: safe.prompt(),
                        choices: safe.choices(),
                        scale,
                    },
                );
            }
        }
        let hatch = hatch_action(game)
            .filter(|_| local_turn && !ending && !run.controls.menu_open() && !run.chat.is_open());
        if let Some(hatch) = hatch {
            let device = if self.touch.shown() {
                Device::Touch
            } else if self.pad_state.connected {
                Device::Gamepad
            } else {
                Device::Keyboard
            };
            let hint = Controls {
                device,
                keys: &self.settings.bindings,
                names: &self.key_names,
                pad: &self.settings.gamepad,
            }
            .hatch(hatch);
            let top = hud.top_bar.y + hud.top_bar.h;
            let zone = ViewRect {
                x: safe.area.x,
                y: top,
                w: safe.area.w,
                h: safe.notice(0, false).1 - top,
            };
            let measure = |line: &str| self.ui.text_width(line, scale);
            let size = chip_size(&hint, None, &self.ui.text_metrics(scale, &measure));
            let label_height = 2 * self.ui.text_size(world_text_scale(scale));
            let bodies = self
                .battle
                .hatch_bodies(game, &view_camera, &viewport, label_height);
            let buttons: Vec<ViewRect> = self
                .touch
                .shown()
                .then(|| pad.parts())
                .into_iter()
                .flatten()
                .filter(|(part, _)| matches!(part, PadPart::Button(_)))
                .map(|(_, rect)| rect)
                .collect();
            let raised_top = top + 2 * scale;
            let chips = hatch_chip(&zone, scale, size, &bodies, raised_top, &buttons);
            self.ui.draw_hints(&mut d, &[hint], &chips, 1.0, scale);
        }
        if self.touch.shown() && !ending {
            draw_pad(
                &mut d,
                &self.ui,
                &PadView {
                    layout: &pad,
                    anim: self.touch.anim(),
                    blocked,
                    opacity: self.settings.touch.opacity,
                    fuse_seconds: game.fuse_seconds(),
                    hatch,
                    scale,
                },
            );
            if let Some(mission) = &mission {
                draw_beacons(
                    &mut d,
                    &pad,
                    mission.beacons,
                    run.clock,
                    graphics.animations,
                    scale,
                );
            }
        }
        if graphics.show_stats {
            let mut lines = battle_lines(
                self.stats.fps(),
                self.stats.frame_ms(),
                self.stats.sim_ms(),
                run.particles.len(),
            );
            lines.extend(draw_stats::last_frame().lines());
            let origin = (
                safe.area.x + scale * 2,
                hud.top_bar.y + hud.top_bar.h + scale * 2,
            );
            self.ui.draw_overlay(&mut d, origin, scale, &lines);
            if let Some(bars) = &late_frames {
                let panel = self.ui.overlay_height(lines.len(), scale);
                let below = (origin.0, origin.1 + panel + 2 * scale);
                self.ui.draw_frame_bars(&mut d, below, scale, bars);
            }
        }
        if let Some(text) = &notice {
            let origin = safe.notice(self.ui.overlay_height(1, scale), speed_offered);
            self.ui
                .draw_overlay(&mut d, origin, scale, std::slice::from_ref(text));
        }
        let end_action = mission
            .as_ref()
            .and_then(|mission| mission.draw_end(&mut d, &mut self.ui, &self.battle, scale));
        draw_veil(&mut d, screen, veil);
        draw_stats::report();
        part.next(Name::Batches);
        if sf_profile::ENABLED {
            drop(raw.begin_scissor_mode(0, 0, screen.0, screen.1));
        }
        part.next(END_OF_IMAGE);
        drop(raw);
        self.close_gestures(ran);
        if pause_clicked {
            self.play_click();
            run.controls.forget_taps();
            outcome = Some(ScreenEvent::Pause);
        }
        if let Some(action) = end_action {
            outcome = Some(self.follow_end_card(run, action));
        }
        outcome
    }

    fn round_end_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        if self.escape_pressed {
            self.blank_frame();
            return Some(ScreenEvent::Pause);
        }
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let (round, winner) = run.round_summary.unwrap_or((1, None));
        let lines = score_lines(&run.scores());
        let headline = winner_label(winner);
        let card = ResultCard {
            title: &round_title(round),
            headline: (&headline, winner_color(&run.teams, winner)),
            lines: &lines,
            button: "Continuer",
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if !clicked {
            return None;
        }
        self.play_click();
        run.controls.reset();
        run.timestep = Timestep::new();
        Some(ScreenEvent::Continue)
    }

    fn match_end_frame(&mut self, run: &mut MatchRun) -> Option<ScreenEvent> {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let lines = score_lines(&run.scores());
        let headline = winner_label(run.match_winner);
        let card = ResultCard {
            title: "Fin de la partie",
            headline: (&headline, winner_color(&run.teams, run.match_winner)),
            lines: &lines,
            button: "Menu principal",
        };
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let clicked = self.ui.draw_result(&mut d, screen, scale, &card);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if !clicked {
            return None;
        }
        self.play_click();
        Some(ScreenEvent::Continue)
    }
}

#[cfg(any(debug_assertions, feature = "profile"))]
impl App {
    fn open_simulated_room(&mut self, plan: &RoomPlan) -> Result<(), String> {
        let (room, online) = SimulatedRoom::open(plan, self.now_ms())?;
        self.online = Some(online);
        self.start_online_match();
        self.simulated = Some(room);
        Ok(())
    }

    fn open_recorded_room(
        &mut self,
        net: NetPlan,
        size: sf_game::MapSize,
        seed: u64,
    ) -> Result<(), String> {
        self.open_simulated_room(&RoomPlan {
            role: if net.host {
                LocalRole::Host
            } else {
                LocalRole::Guest
            },
            players: stress::PLAYERS,
            size,
            seed,
            link: net.link,
        })
    }

    fn open_dev_room(&mut self) {
        self.end_playground();
        self.run = None;
        let plan = RoomPlan {
            role: LocalRole::Guest,
            players: stress::PLAYERS,
            size: sf_game::MapSize::Medium,
            seed: self.fresh_seed(),
            link: sf_net::LinkProfile::named(DEV_ROOM_LINK).unwrap_or_default(),
        };
        if let Err(reason) = self.open_simulated_room(&plan) {
            self.dispatch(ScreenEvent::Failed(reason));
        }
    }

    fn shield_room_panel(
        &self,
        input: &mut FrameInput,
        screen: (i32, i32),
        scale: i32,
        top: i32,
    ) -> bool {
        let Some(room) = self.simulated.as_ref() else {
            return false;
        };
        if !DEV_TOOLS || self.record.is_some() {
            return false;
        }
        let text = self.ui.text_size(scale);
        let layout = room_layout(screen, scale, text, room.links(), top);
        let over = layout.panel.contains(input.mouse);
        if over {
            input.left_pressed = false;
            input.left_down = false;
            input.wheel = 0.0;
        }
        over
    }

    fn close_simulated_room(&mut self) {
        self.simulated = None;
    }

    fn step_simulated_room(&mut self, now_ms: u64) {
        if let Some(room) = self.simulated.as_mut() {
            room.update(now_ms);
        }
    }

    fn gather_gestures(&mut self) {
        let playing = self.screen == Screen::Battle && self.link_question.is_none();
        let ages = profile::input_ages();
        if let Some(now) = sf_profile::now() {
            self.gestures.gather(playing, &ages, now);
        }
    }

    fn close_gestures(&mut self, ticks: u32) {
        let starts = self.gestures.answered(ticks);
        if let Some(now) = sf_profile::now() {
            for start in starts {
                sf_profile::interval(sf_profile::Track::IMAGE, Name::Reaction, start, now);
            }
        }
    }

    fn simulated_input(&mut self, game: &Game, given: TickInput) -> TickInput {
        match self.simulated.as_mut() {
            Some(room) if self.record.is_some() => room.local_input(game),
            _ => given,
        }
    }

    fn observe_simulated(&mut self, events: &[GameEvent], game: &Game) {
        if let Some(room) = self.simulated.as_mut()
            && self.record.is_some()
        {
            room.local_events(events, game);
        }
    }
}

#[cfg(not(any(debug_assertions, feature = "profile")))]
impl App {
    fn gather_gestures(&mut self) {}

    fn close_gestures(&mut self, _ticks: u32) {}

    fn open_recorded_room(
        &mut self,
        _net: NetPlan,
        _size: sf_game::MapSize,
        _seed: u64,
    ) -> Result<(), String> {
        Ok(())
    }

    fn open_dev_room(&mut self) {}

    fn shield_room_panel(
        &self,
        _input: &mut FrameInput,
        _screen: (i32, i32),
        _scale: i32,
        _top: i32,
    ) -> bool {
        false
    }

    fn close_simulated_room(&mut self) {}

    fn step_simulated_room(&mut self, _now_ms: u64) {}

    fn simulated_input(&mut self, _game: &Game, given: TickInput) -> TickInput {
        given
    }

    fn observe_simulated(&mut self, _events: &[GameEvent], _game: &Game) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_second_departure_recenters_the_camera() {
        let rewound = |stage| GameEvent::TimeRewound { stage };
        assert!(starts_second_action(&[
            GameEvent::UnitJumped { unit: 0 },
            rewound(TimeStage::Second),
        ]));
        assert!(!starts_second_action(&[rewound(TimeStage::Choice)]));
        assert!(!starts_second_action(&[]));
    }
}
