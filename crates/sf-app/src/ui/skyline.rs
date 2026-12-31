use super::*;
use crate::layout::SkylinePanel;

const HINT_TEXT: &str = "Tracez l'horizon de votre zone";
const SEA_TEXT: &str = "Mer";
const DASH: i32 = 6;
const DASH_GAP: i32 = 4;
const SEA_LINE: i32 = 2;
const LIMIT_ALPHA: f32 = 0.25;
const SEA_LABEL_WIDTH: i32 = 40;
const SEA_LABEL_HEIGHT: i32 = 12;

pub struct SkylineGuides {
    pub left: i32,
    pub width: i32,
    pub sea: i32,
    pub limits: [i32; 2],
}

impl UiResources {
    pub(super) fn draw_skyline_tools(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
    ) -> Vec<BuildAction> {
        let SkylinePanel {
            hint,
            reshape,
            level,
        } = layout.skyline();
        self.draw_centered(d, tr(HINT_TEXT), &hint, layout.scale, theme().text);
        let buttons = [
            (reshape, tr("Au hasard"), Icon::Dices, BuildAction::Reshape),
            (level, tr("Effacer"), Icon::Eraser, BuildAction::Level),
        ];
        let mut actions = Vec::new();
        for (rect, label, icon, action) in buttons {
            if self.press(
                d,
                bounds(&rect),
                (label, Some(icon)),
                Emphasis::Normal,
                true,
            ) {
                actions.push(action);
            }
        }
        actions
    }

    pub fn draw_skyline_guides(
        &mut self,
        d: &mut impl RaylibDraw,
        guides: &SkylineGuides,
        scale: i32,
    ) {
        let colors = theme();
        self.update_text_size(d, scale);
        let faint = color(faded(colors.text, LIMIT_ALPHA));
        for y in guides.limits {
            d.draw_rectangle(guides.left, y, guides.width, scale, faint);
        }
        let step = (DASH + DASH_GAP) * scale;
        for offset in (0..guides.width).step_by(step.max(1) as usize) {
            let length = (DASH * scale).min(guides.width - offset);
            d.draw_rectangle(
                guides.left + offset,
                guides.sea,
                length,
                SEA_LINE * scale,
                color(colors.text),
            );
        }
        let label = ViewRect {
            x: guides.left,
            y: guides.sea - SEA_LABEL_HEIGHT * scale,
            w: SEA_LABEL_WIDTH * scale,
            h: SEA_LABEL_HEIGHT * scale,
        };
        self.draw_centered(d, tr(SEA_TEXT), &label, scale, colors.text);
    }
}
