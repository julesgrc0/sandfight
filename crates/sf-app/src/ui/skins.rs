use super::*;
use crate::setup_layout::seat_parts;
use crate::skin_screen::{
    OptionRow, SHUFFLE_LABEL, SkinEdit, SkinLayout, icon_side_label, option_captions, skin_layout,
};
use sf_assets::Team;
use sf_assets::skin::Skin;
use sf_lang::tr;

pub struct SkinView<'a> {
    pub skin: Skin,
    pub frames: &'a [Sprite],
    pub frame: usize,
}

pub(crate) struct SeatRow<'a> {
    pub value: &'a str,
    pub icon: Icon,
    pub preview: Option<&'a Sprite>,
    pub open: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SkinAction {
    Edit(SkinEdit),
    Shuffle,
    Confirm,
    Back,
}

const WHITE: Rgba = Rgba::hex(0xffffff);
const SWATCH_FRAME: i32 = 3;

fn raised(rect: &ViewRect, rise: i32) -> ViewRect {
    ViewRect {
        y: rect.y + rise,
        ..*rect
    }
}

impl UiResources {
    fn draw_unit_preview(
        &self,
        d: &mut impl RaylibDraw,
        frames: &[Sprite],
        frame: usize,
        area: &ViewRect,
        zoom: i32,
    ) {
        let Some(sprite) = frames.get(frame % frames.len().max(1)) else {
            return;
        };
        let size = (sprite.width() * zoom, sprite.height() * zoom);
        let position = Vector2::new(
            (area.x + (area.w - size.0) / 2) as f32,
            (area.y + (area.h - size.1) / 2) as f32,
        );
        sprite.draw_scaled(d, position, zoom as f32, self.tint(WHITE));
    }

    pub(crate) fn draw_seat_row(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        row: SeatRow,
        scale: i32,
    ) -> (bool, bool) {
        let colors = theme();
        let parts = seat_parts(rect, self.metrics(scale));
        let emphasis = if row.open {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        let label = parts.cell.label;
        let (choose, body, text) = self.pressed_box(d, bounds(&label), emphasis, true);
        let moved = |part: &ViewRect| part.shifted(body.x - label.x, body.y - label.y);
        let lead = moved(&parts.cell.preview);
        match row.preview {
            Some(sprite) => {
                self.draw_unit_preview(d, std::slice::from_ref(sprite), 0, &lead, scale);
            }
            None => self.draw_glyph(d, &lead, row.icon, text, scale),
        }
        let tint = if row.open { text } else { colors.accent };
        self.draw_label(d, row.value, &moved(&parts.value), scale, tint);
        let tint = if row.open { text } else { colors.text_dim };
        self.draw_glyph(d, &moved(&parts.mark), Icon::ChevronDown, tint, scale);
        let skin = parts.cell.skin_button;
        let skin_clicked = self.icon_button(d, &skin, Icon::Shirt, false, scale);
        (choose, skin_clicked)
    }

    fn draw_swatches(
        &self,
        d: &mut impl RaylibDraw,
        layout: &SkinLayout,
        selected: Team,
        rise: i32,
        actions: &mut Vec<SkinAction>,
    ) {
        for (team, rect) in Team::ALL.into_iter().zip(&layout.swatches) {
            let rect = raised(rect, rise);
            let emphasis = if team == selected {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            if self.press(d, bounds(&rect), ("", None), emphasis, true) {
                actions.push(SkinAction::Edit(SkinEdit::Color(team)));
            }
            let inset = SWATCH_FRAME * self.scale();
            d.draw_rectangle(
                rect.x + inset,
                rect.y + inset,
                (rect.w - 2 * inset).max(1),
                (rect.h - 2 * inset).max(1),
                self.tint(team.colors().base),
            );
        }
    }

    fn draw_option_rows(
        &self,
        d: &mut impl RaylibDraw,
        layout: &SkinLayout,
        skin: &Skin,
        rise: i32,
        scale: i32,
        actions: &mut Vec<SkinAction>,
    ) {
        let captions = option_captions(skin);
        let edits: [fn(i32) -> SkinEdit; 4] = [
            SkinEdit::Headgear,
            SkinEdit::Visor,
            SkinEdit::Outfit,
            SkinEdit::Canopy,
        ];
        for ((row, caption), edit) in layout.rows.iter().zip(&captions).zip(edits) {
            let OptionRow {
                previous,
                label,
                next,
            } = *row;
            if self.icon_button(d, &raised(&previous, rise), Icon::ChevronLeft, false, scale) {
                actions.push(SkinAction::Edit(edit(-1)));
            }
            let label = raised(&label, rise);
            self.draw_card(d, &label);
            self.draw_centered(d, caption, &label, scale, theme().text);
            if self.icon_button(d, &raised(&next, rise), Icon::ChevronRight, false, scale) {
                actions.push(SkinAction::Edit(edit(1)));
            }
        }
    }

    pub fn draw_skins(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: &SkinView,
    ) -> Vec<SkinAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let metrics = self.metrics(scale);
        let area = self.menu_area(screen);
        let layout = skin_layout((area.w, area.h), metrics).shifted(area.x, area.y);
        let rise = self.begin_row(d, 0, scale);
        let mut actions = Vec::new();
        if let Some(card) = &layout.card {
            self.draw_card(d, &raised(card, rise));
        }
        let size = self.title_size((area.w, area.h), scale);
        self.draw_title(
            d,
            tr("Apparence"),
            &raised(&layout.title, rise),
            size,
            colors.accent,
        );
        let preview = raised(&layout.preview, rise);
        d.draw_rectangle(
            preview.x,
            preview.y,
            preview.w,
            preview.h,
            self.tint(colors.button),
        );
        self.draw_unit_preview(d, view.frames, view.frame, &preview, layout.zoom);
        self.draw_swatches(d, &layout, view.skin.color, rise, &mut actions);
        self.draw_option_rows(d, &layout, &view.skin, rise, scale, &mut actions);
        let shuffle_text = tr(SHUFFLE_LABEL);
        let label = icon_side_label(
            shuffle_text,
            &layout.shuffle,
            self.metrics(scale),
            self.text_width(shuffle_text, scale),
        );
        let shuffle = MenuButton::new(label).icon(Icon::Shuffle);
        if self.menu_button(d, &raised(&layout.shuffle, rise), &shuffle) {
            actions.push(SkinAction::Shuffle);
        }
        let back = MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft);
        if self.menu_button(d, &raised(&layout.back, rise), &back) {
            actions.push(SkinAction::Back);
        }
        let confirm = MenuButton::new(tr("Valider")).icon(Icon::Check).primary();
        if self.menu_button(d, &raised(&layout.confirm, rise), &confirm) {
            actions.push(SkinAction::Confirm);
        }
        self.end_reveal(d);
        actions
    }
}
