pub mod actions;
pub mod app;
pub mod atlas;
pub mod audio;
pub mod battle_view;
pub mod brush;
pub mod camera;
pub mod controls;
pub mod cues;
pub mod effects;
pub mod follow;
pub mod gfx;
pub mod hotseat;
pub mod hud;
pub mod input;
pub mod layout;
pub mod match_source;
pub mod net_backend;
pub mod online;
pub mod sandbox;
pub mod screens;
pub mod setup;
pub mod sprites;
pub mod stats;
#[cfg(test)]
mod test_game;
pub mod theme;
pub mod timestep;
pub mod ui;
pub mod upload;
#[cfg(target_os = "emscripten")]
#[allow(unsafe_code)]
pub mod web;

pub fn run() {
    #[cfg(not(target_os = "emscripten"))]
    {
        env_logger::init();
        let mut app = app::App::new();
        while !app.rl.window_should_close() && !app.quit_requested() {
            app.frame();
        }
    }
    #[cfg(target_os = "emscripten")]
    web::start(app::App::new());
}
