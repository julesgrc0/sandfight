pub mod access;
pub mod aim_guide;
pub mod aim_readout;
pub mod ambience;
pub mod anim;
pub mod app;
pub mod arm_hold;
pub mod atlas;
pub mod audio;
pub mod backdrop;
pub mod battle_view;
pub mod battle_zoom;
pub mod bench;
pub mod bench_checks;
#[cfg(not(target_os = "emscripten"))]
pub mod bench_run;
pub mod bindings;
pub mod brief_tap;
pub mod brush;
mod building_fx;
pub mod building_view;
pub mod button_reminder;
pub mod calendar;
pub mod camera;
pub mod camera_mode;
pub mod chat_table;
pub mod cloud;
pub mod compact_plan;
pub mod controls;
pub mod cues;
pub mod deeplink;
pub mod dev;
pub mod dialog;
pub mod director;
pub mod draw_stats;
pub mod effects;
pub mod escape;
pub mod fast_forward;
pub mod fine_aim;
pub mod fit;
#[cfg(test)]
mod fit_audit;
pub mod foliage;
pub mod follow;
pub mod framing;
pub mod gamepad;
pub mod general_settings;
pub mod gfx;
pub mod graphics;
pub mod haptics;
pub mod hardware;
pub mod head_turn;
pub mod held;
pub mod hint_bulb;
pub mod hints;
pub mod home;
pub mod hotseat;
pub mod hud;
pub mod hud_anim;
pub mod idle;
pub mod input;
pub mod interp;
pub mod key_names;
pub mod keymap;
pub mod language;
pub mod launch_log;
pub mod layout;
pub mod lesson_layout;
#[cfg(any(debug_assertions, feature = "profile"))]
pub mod level_scene;
mod lightning;
pub mod links;
pub mod liquids;
pub mod list_scroll;
mod live_water;
pub mod look;
pub mod map_preview;
pub mod match_source;
pub mod menu_plan;
pub mod mission_framing;
pub mod mission_layout;
pub mod nav;
pub mod nearby;
pub mod net_backend;
pub mod online;
pub mod pad_clearance;
pub mod pad_needs;
#[cfg(any(test, target_os = "emscripten"))]
pub mod pad_report;
pub mod page_scroll;
pub mod parachute;
pub mod particles;
pub mod platform;
pub mod profile;
pub mod quick_chat;
pub mod reactions;
pub mod reactions_view;
pub mod resize;
pub mod resume;
pub mod reveal;
pub mod ripples;
pub mod safe_layout;
pub mod scene_view;
pub mod scenery;
pub mod scenery_view;
pub mod screens;
pub mod season_view;
pub mod settings;
pub mod settings_screen;
pub mod setup;
pub mod setup_layout;
pub mod shade;
pub mod sharp_shader;
pub mod shot_fx;
#[cfg(any(debug_assertions, feature = "profile"))]
pub mod showcase_scene;
pub mod skin_preview;
pub mod skin_screen;
pub mod skins;
pub mod spectator;
pub mod sprite_atlas;
pub mod sprites;
pub mod stack_text;
pub mod stage_camera;
pub mod staging;
pub mod stats;
#[cfg(test)]
mod suite;
pub mod target_arrow;
#[cfg(test)]
mod test_game;
pub mod text_bridge;
pub mod theme;
pub mod time_shader;
pub mod time_view;
pub mod timestep;
pub mod touch;
pub mod touch_settings;
pub mod touch_view;
pub mod tutorial;
pub mod tutorial_layout;
pub mod ui;
pub mod upload;
pub mod vehicle_rest;
pub mod vehicle_sway;
pub mod vehicle_view;
pub mod volume;
pub mod waiting_view;
pub mod weather;
#[cfg(target_os = "emscripten")]
#[allow(unsafe_code)]
pub mod web;
pub mod widget_style;
pub mod window_guard;

#[cfg(not(target_os = "emscripten"))]
fn record_plan(arguments: &[String]) -> Result<Option<profile::RecordPlan>, String> {
    if !sf_profile::ENABLED {
        return Ok(None);
    }
    profile::RecordPlan::from_pairs(&profile::argument_pairs(arguments))
}

pub fn run() {
    #[cfg(not(target_os = "emscripten"))]
    {
        let _ = env_logger::try_init();
        deeplink::register_scheme();
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let plan = match record_plan(&arguments) {
            Ok(plan) => plan,
            Err(reason) => {
                println!("profil : erreur : {reason}");
                std::process::exit(2);
            }
        };
        if let Some(seconds) = bench::parse_seconds(&arguments) {
            bench_run::run(seconds);
            return;
        }
        let mut app = app::App::new();
        match plan {
            Some(plan) => app.start_recording(plan),
            None => {
                if !app.resume() {
                    app.follow_launch_link();
                }
            }
        }
        while !app.rl.window_should_close() && !app.quit_requested() {
            if platform::begin_frame() {
                app.frame();
            }
        }
        let code = app.exit_code();
        drop(app);
        if let Some(code) = code {
            std::process::exit(code);
        }
    }
    #[cfg(target_os = "emscripten")]
    {
        let mut app = app::App::new();
        web::take_canvas_size(&mut app.rl);
        if !app.resume() {
            app.follow_launch_link();
        }
        web::start(app);
    }
}
pub mod zoom_sensitivity;
