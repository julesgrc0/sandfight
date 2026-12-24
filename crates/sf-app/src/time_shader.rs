use crate::gfx::{color, mixed};
use crate::graphics::IS_WEB;
use crate::platform::IS_MOBILE;
use raylib::prelude::*;
use sf_assets::{Rgba, TIME_SHADER};
use sf_game::{TimeSplit, TimeStage};

const DESKTOP_HEADER: &str = "#version 330\n";
const EMBEDDED_HEADER: &str = "#version 300 es\nprecision highp float;\n";
const FADE_SECONDS: f32 = 0.3;
const FALLBACK_STRENGTH: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeLook {
    pub tint: [f32; 3],
    pub label: &'static str,
}

const FIRST_FUTURE: TimeLook = TimeLook {
    tint: [0.35, 0.85, 0.95],
    label: "Futur 1",
};

const SECOND_FUTURE: TimeLook = TimeLook {
    tint: [0.98, 0.62, 0.25],
    label: "Futur 2",
};

pub fn time_look(split: Option<&TimeSplit>) -> Option<TimeLook> {
    let split = split?;
    let shown = match split.stage {
        TimeStage::First => 0,
        TimeStage::Second => 1,
        TimeStage::Choice => split.shown,
    };
    Some(if shown == 0 {
        FIRST_FUTURE
    } else {
        SECOND_FUTURE
    })
}

impl TimeLook {
    pub fn color(&self) -> Rgba {
        let [red, green, blue] = self.tint.map(|part| (part * 255.0).round() as u32);
        Rgba::hex((red << 16) | (green << 8) | blue)
    }
}

pub fn shader_source(body: &str, embedded: bool) -> String {
    let header = if embedded {
        EMBEDDED_HEADER
    } else {
        DESKTOP_HEADER
    };
    format!("{header}{body}")
}

pub fn effect_amount(age: f32, animated: bool) -> f32 {
    if animated {
        (age / FADE_SECONDS).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

pub fn effect_seconds(clock: f32, animated: bool) -> f32 {
    if animated { clock } else { 0.0 }
}

struct TimeShader {
    shader: Shader,
    tint: i32,
    amount: i32,
    seconds: i32,
    size: i32,
}

impl TimeShader {
    fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Option<TimeShader> {
        let source = shader_source(TIME_SHADER, IS_WEB || IS_MOBILE);
        let shader = rl.load_shader_from_memory(thread, None, Some(&source));
        let tint = shader.get_shader_location("tint");
        if !shader.is_shader_valid() || tint < 0 {
            log::warn!("shader temporel indisponible, teinte simple");
            return None;
        }
        Some(TimeShader {
            tint,
            amount: shader.get_shader_location("amount"),
            seconds: shader.get_shader_location("seconds"),
            size: shader.get_shader_location("size"),
            shader,
        })
    }
}

pub struct TimeFrame {
    pub look: TimeLook,
    pub screen: (i32, i32),
    pub scale: i32,
    pub clock: f32,
    pub animated: bool,
}

#[derive(Default)]
pub struct TimeScreen {
    age: f32,
    shader: Option<Option<TimeShader>>,
    target: Option<((i32, i32), RenderTexture2D)>,
}

impl TimeScreen {
    pub fn advance(&mut self, split: bool, dt: f32) {
        if !split {
            self.target = None;
        }
        self.age = if split {
            (self.age + dt).min(FADE_SECONDS)
        } else {
            0.0
        };
    }

    pub fn prepare(
        &mut self,
        rl: &mut RaylibHandle,
        thread: &RaylibThread,
        screen: (i32, i32),
    ) -> &mut RenderTexture2D {
        self.shader
            .get_or_insert_with(|| TimeShader::load(rl, thread));
        let stale = self.target.take().filter(|(size, _)| *size == screen);
        let (_, target) = self.target.insert(stale.unwrap_or_else(|| {
            let target = rl
                .load_render_texture(thread, screen.0 as u32, screen.1 as u32)
                .expect("render texture");
            target
                .texture()
                .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
            (screen, target)
        }));
        target
    }

    pub fn present(&mut self, d: &mut impl RaylibDraw, frame: &TimeFrame) {
        let Some((_, target)) = &self.target else {
            return;
        };
        let (width, height) = (frame.screen.0 as f32, frame.screen.1 as f32);
        let source = Rectangle::new(0.0, 0.0, width, -height);
        let destination = Rectangle::new(0.0, 0.0, width, height);
        let Some(Some(effect)) = &mut self.shader else {
            let white = Rgba::hex(0xffffff);
            let tint = color(mixed(white, frame.look.color(), FALLBACK_STRENGTH));
            d.clear_background(Color::BLACK);
            let mut added = d.begin_blend_mode(BlendMode::BLEND_ADD_COLORS);
            added.draw_texture_pro(target, source, destination, Vector2::zero(), 0.0, tint);
            return;
        };
        let [red, green, blue] = frame.look.tint;
        let scale = frame.scale.max(1) as f32;
        effect
            .shader
            .set_shader_value(effect.tint, Vector3::new(red, green, blue));
        effect
            .shader
            .set_shader_value(effect.amount, effect_amount(self.age, frame.animated));
        effect
            .shader
            .set_shader_value(effect.seconds, effect_seconds(frame.clock, frame.animated));
        effect
            .shader
            .set_shader_value(effect.size, Vector2::new(width / scale, height / scale));
        let mut shaded = d.begin_shader_mode(&mut effect.shader);
        shaded.draw_texture_pro(
            target,
            source,
            destination,
            Vector2::zero(),
            0.0,
            Color::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::{game_in_first_future, game_in_second_future, game_in_time_choice};
    use sf_assets::TIME_SHADER;
    use sf_game::{Buttons, Game, TickInput};

    fn look_of(game: &Game) -> Option<TimeLook> {
        time_look(game.time_split())
    }

    #[test]
    fn shader_source_matches_the_platform() {
        let body = "void main() {}\n";
        assert_eq!(shader_source(body, false), "#version 330\nvoid main() {}\n");
        assert_eq!(
            shader_source(body, true),
            "#version 300 es\nprecision highp float;\nvoid main() {}\n"
        );
        assert!(!TIME_SHADER.contains("#version"));
        assert!(!TIME_SHADER.contains("precision"));
    }

    #[test]
    fn each_future_has_its_own_look() {
        assert_eq!(time_look(None), None);
        let first = look_of(&game_in_first_future()).expect("first");
        assert_eq!(first.tint, [0.35, 0.85, 0.95]);
        assert_eq!(first.label, "Futur 1");
        let second = look_of(&game_in_second_future()).expect("second");
        assert_eq!(second.tint, [0.98, 0.62, 0.25]);
        assert_eq!(second.label, "Futur 2");
        let mut choice = game_in_time_choice();
        assert_eq!(look_of(&choice), Some(second));
        choice.step(&TickInput::default());
        choice.step(&TickInput {
            buttons: Buttons::LEFT,
            commands: Vec::new(),
        });
        assert_eq!(look_of(&choice), Some(first));
    }

    #[test]
    fn spectators_see_the_same_future() {
        for game in [
            game_in_first_future(),
            game_in_second_future(),
            game_in_time_choice(),
        ] {
            let peer = Game::load(&game.save()).expect("peer");
            assert!(look_of(&game).is_some());
            assert_eq!(look_of(&peer), look_of(&game));
        }
    }

    #[test]
    fn the_effect_fades_in_unless_animations_are_off() {
        assert_eq!(effect_amount(0.0, true), 0.0);
        assert!((effect_amount(0.15, true) - 0.5).abs() < 1e-4);
        assert_eq!(effect_amount(2.0, true), 1.0);
        assert_eq!(effect_amount(0.0, false), 1.0);
        assert_eq!(effect_seconds(12.0, true), 12.0);
        assert_eq!(effect_seconds(12.0, false), 0.0);
    }
}
