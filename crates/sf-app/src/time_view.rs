use crate::aim_guide::{AimGuideCache, PowerMarks, WallPreviewCache};
use crate::effects::Effects;
use crate::gfx::color;
use crate::hud_anim::HudAnim;
use crate::interp::Motion;
use crate::layout::Rect;
use crate::particles::Particles;
use crate::reactions::Reactions;
use crate::ripples::Ripples;
use crate::sprites::UnitTracker;
use crate::theme::theme;
use crate::time_shader::TimeLook;
use crate::touch::options_rect;
use crate::ui::UiResources;
use raylib::prelude::*;
use sf_assets::Rgba;
use sf_game::GameEvent;
use sf_lang::{fill, tr};

const GAP: i32 = 4;
const PROMPT_WIDTH: i32 = 228;
const PROMPT_HEIGHT: i32 = 30;
const PANEL_EDGE: i32 = 2;
const BUTTON_WIDTH: i32 = 52;
const BUTTON_HEIGHT: i32 = 22;
pub(crate) const BUTTON_LABELS: [&str; 3] = ["Futur 1", "Futur 2", "Garder"];
pub(crate) const PROMPT: &str = "Choisissez le futur : gauche ou droite, feu pour valider";
pub(crate) const WAITING: &str = "Un joueur choisit son futur";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeOverlay {
    Playing,
    Choosing { shown: u8, seconds: u32 },
    Waiting,
}

pub fn prompt_rect(screen: (i32, i32), scale: i32, top: i32) -> Rect {
    let options = options_rect(screen, top);
    let width = (PROMPT_WIDTH * scale).min(screen.0 - 2 * GAP * scale);
    Rect {
        x: (screen.0 - width) / 2,
        y: options.y + options.h + GAP * scale,
        w: width,
        h: PROMPT_HEIGHT * scale,
    }
}

pub fn choice_buttons(screen: (i32, i32), scale: i32, top: i32) -> [Rect; 3] {
    let prompt = prompt_rect(screen, scale, top);
    let width = BUTTON_WIDTH * scale;
    let step = width + GAP * scale;
    let left = (screen.0 - 3 * width - 2 * GAP * scale) / 2;
    std::array::from_fn(|index| Rect {
        x: left + step * index as i32,
        y: prompt.y + prompt.h + GAP * scale,
        w: width,
        h: BUTTON_HEIGHT * scale,
    })
}

pub fn panel_text_area(rect: &Rect, scale: i32) -> Rect {
    Rect {
        h: rect.h - scale * PANEL_EDGE,
        ..*rect
    }
}

pub fn draw_panel(d: &mut impl RaylibDraw, rect: &Rect, edge: Rgba, scale: i32) {
    d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(theme().panel));
    d.draw_rectangle(
        rect.x,
        rect.y + rect.h - scale * PANEL_EDGE,
        rect.w,
        scale * PANEL_EDGE,
        color(edge),
    );
}

pub struct TimeOverlayView {
    pub overlay: TimeOverlay,
    pub look: TimeLook,
    pub area: Rect,
    pub prompt: Rect,
    pub choices: [Rect; 3],
    pub scale: i32,
}

pub fn draw_time_overlay(d: &mut impl RaylibDraw, ui: &UiResources, view: &TimeOverlayView) {
    let TimeOverlayView {
        overlay,
        look,
        area,
        prompt,
        choices,
        scale,
    } = *view;
    match overlay {
        TimeOverlay::Playing => {
            let width = ui.text_width(tr(look.label), scale * 2) + scale * 16;
            let banner = Rect {
                x: area.x + (area.w - width) / 2,
                y: prompt.y,
                w: width,
                h: ui.text_size(scale * 2) + scale * 8,
            };
            draw_panel(d, &banner, look.color(), scale);
            let area = panel_text_area(&banner, scale);
            ui.draw_centered(d, tr(look.label), &area, scale * 2, theme().text);
        }
        TimeOverlay::Waiting => {
            draw_panel(d, &prompt, look.color(), scale);
            let text = fill(tr("{0} : {1}"), &[&tr(WAITING), &tr(look.label)]);
            let area = panel_text_area(&prompt, scale);
            ui.draw_centered(d, &text, &area, scale, theme().text);
        }
        TimeOverlay::Choosing { shown, seconds } => {
            draw_panel(d, &prompt, look.color(), scale);
            let text = fill(tr("{0} ({1} s)"), &[&tr(PROMPT), &seconds]);
            let area = panel_text_area(&prompt, scale);
            ui.draw_centered(d, &text, &area, scale, theme().text);
            let colors = theme();
            for (index, button) in choices.iter().enumerate() {
                let selected = index == usize::from(shown);
                let body = if selected {
                    colors.button_pressed
                } else {
                    colors.button
                };
                d.draw_rectangle(button.x, button.y, button.w, button.h, color(body));
                if selected {
                    d.draw_rectangle_lines(
                        button.x,
                        button.y,
                        button.w,
                        button.h,
                        color(colors.accent),
                    );
                }
                ui.draw_centered(d, tr(BUTTON_LABELS[index]), button, scale, colors.text);
            }
        }
    }
}

fn jumps_in_time(event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::TimeRewound { .. }
            | GameEvent::FutureShown { .. }
            | GameEvent::FutureChosen { .. }
    )
}

pub fn visible_from(events: &[GameEvent]) -> usize {
    events
        .iter()
        .rposition(jumps_in_time)
        .map_or(0, |index| index + 1)
}

pub struct Transients<'a> {
    pub motion: &'a mut Motion,
    pub particles: &'a mut Particles,
    pub ripples: &'a mut Ripples,
    pub reactions: &'a mut Reactions,
    pub effects: &'a mut Effects,
    pub tracker: &'a mut UnitTracker,
    pub aim_guide: &'a mut AimGuideCache,
    pub wall_preview: &'a mut WallPreviewCache,
    pub power_marks: &'a mut PowerMarks,
    pub hud_anim: &'a mut HudAnim,
}

impl Transients<'_> {
    pub fn clear(&mut self) {
        self.motion.clear();
        self.particles.clear();
        self.ripples.clear();
        self.reactions.clear();
        self.effects.clear();
        self.tracker.clear();
        *self.aim_guide = AimGuideCache::default();
        *self.wall_preview = WallPreviewCache::default();
        *self.power_marks = PowerMarks::default();
        self.hud_anim.snap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aim_guide::{AimGuideCache, PowerMarks, WallPreviewCache};
    use crate::effects::Effects;
    use crate::graphics::ParticleLevel;
    use crate::hud::{hud_layout, weapon_card_band};
    use crate::hud_anim::HudAnim;
    use crate::interp::Motion;
    use crate::layout::TEXT_ROWS;
    use crate::layout::{Rect, ui_scale};
    use crate::particles::Particles;
    use crate::reactions::{Mood, Reactions};
    use crate::ripples::{RippleMode, Ripples};
    use crate::safe_layout::within;
    use crate::sprites::UnitTracker;
    use crate::test_game::game_in_action;
    use crate::touch::pad_layout;
    use sf_assets::Rgba;
    use sf_core::Fx;
    use sf_game::{AimGuide, GameEvent, TimeStage};

    #[test]
    fn two_lines_keep_equal_margins_inside_the_prompt() {
        for scale in 1..=3 {
            let prompt = prompt_rect((1280, 720), scale, 0);
            let area = panel_text_area(&prompt, scale);
            assert_eq!((area.y, area.h), (prompt.y, prompt.h - 2 * scale));
            let margin = (area.h - 2 * TEXT_ROWS * scale) / 2;
            assert!(margin >= 3 * scale, "{scale} {margin}");
        }
    }

    #[test]
    fn choice_buttons_fit_every_screen() {
        for (screen, coarse) in [
            ((640, 360), false),
            ((1280, 720), false),
            ((2560, 1440), false),
            ((844, 390), true),
            ((740, 360), true),
            ((667, 375), true),
        ] {
            let scale = ui_scale(screen, coarse);
            let hud = hud_layout(screen, scale);
            let top = hud.top_bar.y + hud.top_bar.h;
            let buttons = choice_buttons(screen, scale, top);
            let prompt = prompt_rect(screen, scale, top);
            let window = Rect {
                x: 0,
                y: 0,
                w: screen.0,
                h: screen.1,
            };
            let layout = pad_layout(screen, hud.top_bar.h, weapon_card_band(scale));
            let pad = layout.parts();
            assert!(within(&prompt, &window), "{screen:?}");
            assert!(!prompt.intersects(&hud.top_bar), "{screen:?}");
            for (index, button) in buttons.iter().enumerate() {
                assert!(button.h >= 22 * scale, "{screen:?}");
                assert!(within(button, &window), "{screen:?}");
                assert!(!button.intersects(&hud.top_bar), "{screen:?}");
                assert!(!button.intersects(&prompt), "{screen:?}");
                for other in &buttons[index + 1..] {
                    assert!(!button.intersects(other), "{screen:?}");
                }
                for (part, rect) in &pad {
                    assert!(!button.intersects(rect), "{screen:?} {part:?}");
                }
                for x in button.x..button.x + button.w {
                    for y in button.y..button.y + button.h {
                        let point = (x as f32, y as f32);
                        assert_eq!(layout.hit(point, None, false), None, "{screen:?} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn rewinding_clears_transient_effects() {
        let game = game_in_action();
        let mut motion = Motion::new();
        motion.capture(&game);
        let mut moved = game.units()[0].clone();
        moved.pos.x += Fx::from_int(3);
        let mut particles = Particles::default();
        particles.burst((40, 60), 8, &[Rgba::hex(0xffffff)], ParticleLevel::Many);
        let mut ripples = Ripples::new();
        ripples.splash(
            40.0,
            60.0,
            RippleMode {
                animated: true,
                level: ParticleLevel::Many,
            },
        );
        let mut reactions = Reactions::new(1);
        reactions.trigger(&game.units()[0], Mood::Hurt);
        let mut effects = Effects::new();
        effects.explode(10, 10, 40);
        effects.beam((0, 0), (5, 5));
        effects.flash();
        effects.throw_rope();
        effects.announce(1, 1, "-45".to_string());
        let mut tracker = UnitTracker::new();
        tracker.observe(game.units(), 10);
        tracker.observe(std::slice::from_ref(&moved), 11);
        tracker.mark_hurt(0, 11);
        let mut aim_guide = AimGuideCache::default();
        aim_guide.refresh(&game, AimGuide::Short, true);
        let mut arsenal = crate::test_game::game_in_action();
        arsenal.step(&sf_game::TickInput {
            buttons: sf_game::Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(
                sf_game::WeaponKind::RockWall,
            )],
        });
        let mut wall_preview = WallPreviewCache::default();
        assert!(wall_preview.refresh(&arsenal, true, None).is_some());
        let mut power_marks = PowerMarks::default();
        power_marks.fired(0);
        let mut hud_anim = HudAnim::new();
        hud_anim.update(0.016, &[100], 0, false, false);

        assert_ne!(motion.unit_lead(&moved, 0.0), (0.0, 0.0));
        assert!(!particles.is_empty() && !ripples.waves().is_empty());
        assert!(reactions.of(0).is_some());
        assert!(tracker.is_hurt(0, 11) && tracker.is_moving(0, 11));
        assert!(power_marks.mark(0).is_some());

        let events = [
            GameEvent::UnitJumped { unit: 0 },
            GameEvent::TimeRewound {
                stage: TimeStage::Second,
            },
        ];
        assert_eq!(visible_from(&events), 2);
        Transients {
            motion: &mut motion,
            particles: &mut particles,
            ripples: &mut ripples,
            reactions: &mut reactions,
            effects: &mut effects,
            tracker: &mut tracker,
            aim_guide: &mut aim_guide,
            wall_preview: &mut wall_preview,
            power_marks: &mut power_marks,
            hud_anim: &mut hud_anim,
        }
        .clear();

        assert_eq!(motion.unit_lead(&moved, 0.0), (0.0, 0.0));
        assert!(particles.is_empty() && ripples.waves().is_empty());
        assert!(reactions.of(0).is_none());
        assert!(effects.rings().is_empty() && effects.lights().is_empty());
        assert!(effects.beams().is_empty());
        assert_eq!(effects.floaters().count(), 0);
        assert_eq!(effects.flash_alpha(true), 0.0);
        assert_eq!(effects.rope_progress(), 1.0);
        assert_eq!(effects.shake(), (0.0, 0.0));
        assert!(!tracker.is_hurt(0, 11) && !tracker.is_moving(0, 11));
        assert_eq!(aim_guide.computations(), 0);
        assert_eq!(wall_preview.computations(), 0);
        assert_eq!(power_marks.mark(0), None);
        hud_anim.update(0.016, &[55], 0, false, false);
        assert_eq!(hud_anim.bar(0).map(|bar| bar.shown()), Some(55.0));
    }

    #[test]
    fn only_time_jumps_hide_earlier_events() {
        let jump = GameEvent::UnitJumped { unit: 0 };
        assert_eq!(visible_from(std::slice::from_ref(&jump)), 0);
        assert_eq!(
            visible_from(&[
                GameEvent::FutureShown { index: 0 },
                jump.clone(),
                GameEvent::FutureChosen { index: 0 },
                jump,
            ]),
            3
        );
    }
}
