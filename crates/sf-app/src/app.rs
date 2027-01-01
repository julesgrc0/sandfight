use crate::access::{Access, AccessWatch};
use crate::aim_guide::{AimGuideCache, PowerMarks, WallPreviewCache, crate_message};
use crate::anim::{INSTANT_SECONDS, motion_dt};
use crate::audio::{SoundBank, sounds_wait_for_terrain};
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
use crate::cues::{GunRattle, VehicleHum, cues_for_tick, match_end_cue, timer_cue};
use crate::dev::DEV_TOOLS;
use crate::dev::brain_input::BrainEvent;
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
use crate::haptics::{Buzz, Haptics, Hearing, event_buzz};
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
use crate::language;
use crate::layout::{
    GestureStep, Insets, Layout, PanelContent, PanelGesture, PanelView, Rect as ViewRect,
    ScrollbarGrab, content_layout, mission_scale, ui_scale, wheel_scroll,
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
use crate::page_scroll::{PageFrame, PageScroll};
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
use crate::touch::pad_parts;
use crate::touch_view::{BarPresses, PadSpec, PadView, TouchRuntime, draw_beacons, draw_pad};
use crate::tutorial::DefeatStreak;
use crate::tutorial_layout::Entry;
use crate::ui::{
    BuildAction, BuildPanelState, ClientLobbyAction, ClientLobbyView, JoinFormAction, JoinFormView,
    LobbyView, MarkView, MenuButton, ResultCard, SettingsAction, SettingsView, SetupView,
    SkinAction, SkinView, SkylineGuides, TextEntry, UiResources, overlay_lines,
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
use sf_game::mapgen::sea_level;
use sf_game::stress::{self, Script};
use sf_game::tutorial::PUPIL;
use sf_game::{
    Buttons, Game, GameEvent, GameSettings, MapScene, Phase, SHAPE_BOTTOM_PERCENT,
    SHAPE_TOP_PERCENT, Season, TerrainMode, TickInput, TimeStage, VehicleKind, WIND_MAX,
};
use sf_game::{Load, SHELL_FIRE_RADIUS};
use sf_lang::tr;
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

const ANNOUNCE_LIFT: i32 = 6;
const DECOR_DUST_RADIUS: i32 = 2;

fn player_name_buffer() -> String {
    let mut name = String::with_capacity(NAME_TEXT_CAPACITY);
    name.push_str(tr(DEFAULT_PLAYER_NAME));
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

mod battle;
mod battle_frame;
mod brain_stage;
mod dev;
mod input;
mod launch;
mod lesson;
mod match_run;
mod menus;
mod mission;
mod online;
mod profiling;
mod recording;
mod reload;
mod tutorial_page;

#[cfg(any(debug_assertions, feature = "profile"))]
use crate::level_scene::LevelRequest;
#[cfg(any(debug_assertions, feature = "profile"))]
use crate::showcase_scene::SceneRequest;
use crate::touch_view::read_points;
use battle::{
    announce_anchor, backdrop_color, chat_sender, local_human_turn, local_players, player_label,
    starts_second_action, terrain_palette, watching_now,
};
use input::{any_key_used, read_input, screen_size, user_has_gestured};
use launch::record_setup;
#[cfg(any(debug_assertions, feature = "profile"))]
use launch::{launch_level_request, launch_scene_request};
use launch::{launch_record_plan, launch_stress_requested, launch_timings_requested, timed};
pub(crate) use match_run::keep_in_view;
use match_run::{MatchRun, WorldPass, canvas_of, visible_part, zone_camera};
use mission::{CameraSigns, MissionRun, mission_pad};
use recording::Record;

struct MapPicture {
    key: PreviewKey,
    columns: u32,
    size: (u32, u32),
    texture: Texture2D,
}

pub struct App {
    tutorial_scroll: PageScroll,
    tutorial_notice_row: i32,
    tutorial_target: Option<Entry>,
    defeats: DefeatStreak,
    tutorial_focus: usize,
    lesson: Option<Box<lesson::LessonRun>>,
    stats: FrameStats,
    screen: Screen,
    setup: LocalSetup,
    run: Option<MatchRun>,
    online: Option<OnlineMatch<AppTransport>>,
    join_code: String,
    default_name: &'static str,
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
    trial_stage: Option<brain_stage::TrialStage>,
    playground: Option<Playground>,
    launch_theme: crate::calendar::Theme,
    ui: UiResources,
    probe: Option<BenchProbe>,
    launch_timings: bool,
    stress_pending: bool,
    #[cfg(any(debug_assertions, feature = "profile"))]
    scene_pending: Option<SceneRequest>,
    #[cfg(any(debug_assertions, feature = "profile"))]
    level_pending: Option<LevelRequest>,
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
        language::apply(settings.language);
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
            tutorial_scroll: PageScroll::default(),
            tutorial_notice_row: 0,
            tutorial_target: None,
            defeats: DefeatStreak::default(),
            tutorial_focus: 0,
            lesson: None,
            stats: FrameStats::new(),
            screen: Screen::Menu,
            setup: LocalSetup::new(),
            run: None,
            online: None,
            join_code: String::with_capacity(JOIN_TEXT_CAPACITY),
            join_name: player_name_buffer(),
            default_name: tr(DEFAULT_PLAYER_NAME),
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
            trial_stage: None,
            playground: None,
            launch_theme,
            probe: None,
            launch_timings: launch_timings_requested(),
            stress_pending: launch_stress_requested(),
            #[cfg(any(debug_assertions, feature = "profile"))]
            scene_pending: launch_scene_request(),
            #[cfg(any(debug_assertions, feature = "profile"))]
            level_pending: launch_level_request(),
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

    fn follow_default_name(&mut self) {
        let default = tr(DEFAULT_PLAYER_NAME);
        if default == self.default_name {
            return;
        }
        if self.join_name == self.default_name {
            self.join_name.clear();
            self.join_name.push_str(default);
        }
        self.default_name = default;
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

    pub fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    fn fresh_seed(&self) -> u64 {
        SEED ^ (self.rl.get_time() * 1000.0) as u64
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
            Screen::MissionEnd(..) | Screen::LessonEnd(_) => 0.0,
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
            | Screen::MissionEnd(..)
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
        let in_battle = matches!(
            self.screen,
            Screen::Battle | Screen::Mission(..) | Screen::MissionEnd(..)
        );
        let terrain_pending = self
            .run
            .as_ref()
            .is_some_and(|run| run.grid.upload_pending());
        if let Some(bank) = self
            .audio
            .as_mut()
            .filter(|bank| !bank.ready() && !sounds_wait_for_terrain(in_battle, terrain_pending))
        {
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
                    | Screen::Mission(..)
                    | Screen::MissionEnd(..)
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
        language::follow();
        self.follow_default_name();
        self.gather_gestures();
        self.sharp_shader.apply();
        let mut part = sf_profile::phase(Name::Inputs);
        if std::mem::take(&mut self.stress_pending) {
            self.start_stress_match();
        }
        #[cfg(any(debug_assertions, feature = "profile"))]
        if let Some(request) = self.scene_pending.take() {
            self.start_showcase(request);
        }
        #[cfg(any(debug_assertions, feature = "profile"))]
        if let Some(request) = self.level_pending.take() {
            self.open_level(request);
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
        let downs = platform::take_touch_downs();
        self.ui.observe_taps(&downs, &read_points(&self.rl));
        self.touch.gather_taps(downs);
        self.touch
            .set_zoom_sensitivity(self.settings.zoom_sensitivity);
        if !matches!(
            self.screen,
            Screen::Build
                | Screen::Battle
                | Screen::Mission(..)
                | Screen::MissionEnd(..)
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
            Screen::DevBots if DEV_TOOLS => self.frame_dev_bots(),
            Screen::Dev
            | Screen::DevSprites
            | Screen::DevSounds
            | Screen::DevChat
            | Screen::DevBots => {
                self.screen = Screen::Menu;
            }
            Screen::LocalSetup => self.frame_setup(),
            Screen::Paused(_) => self.frame_paused(),
            Screen::Settings(_) => self.frame_settings(),
            Screen::Skins(target, _) => self.frame_skins(target),
            Screen::Build => self.frame_run(Self::build_frame),
            Screen::Battle | Screen::Mission(..) | Screen::MissionEnd(..) => {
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
}
