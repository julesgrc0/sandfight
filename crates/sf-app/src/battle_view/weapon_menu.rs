use super::*;
use sf_lang::tr;

impl BattleView {
    pub(crate) fn draw_card(
        &self,
        d: &mut impl RaylibDraw,
        weapon: WeaponKind,
        rect: &ViewRect,
        shade: Option<u8>,
        alpha: f32,
    ) {
        let card = card_rect(rect);
        let target = Rectangle::new(card.x as f32, card.y as f32, card.w as f32, card.h as f32);
        let tint = color(faded(Rgba::hex(0xffffff), alpha));
        self.frames(card_sprite(weapon), 0)[0].draw(d, target, false, tint);
        if let Some(strength) = shade {
            let veil = Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: strength,
            };
            d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(faded(veil, alpha)));
        }
    }

    pub(super) fn draw_weapon_menu(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
    ) {
        let progress = frame.anim.menu_progress();
        let rise = ((1.0 - progress) * (MENU_RISE * frame.scale) as f32).round() as i32;
        let slide = |rect: &ViewRect| ViewRect {
            y: rect.y + rise,
            ..*rect
        };
        paint_card(d, &slide(&frame.layout.weapon_menu), frame.scale, progress);
        for (category, label) in WeaponCategory::ALL
            .into_iter()
            .zip(&frame.layout.weapon_labels)
        {
            Self::draw_category(d, ui, frame, category, &slide(label));
        }
        for (slot, cell) in frame.layout.weapon_cells.iter().enumerate() {
            if let Some(weapon) = menu_weapon(slot) {
                self.draw_menu_cell(d, ui, frame, (slot, weapon), &slide(cell));
            }
        }
        Self::draw_locked_label(d, ui, frame, &slide);
    }

    fn draw_locked_label(
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        slide: &impl Fn(&ViewRect) -> ViewRect,
    ) {
        let cells = &frame.layout.weapon_cells;
        let pointed = cells
            .iter()
            .position(|cell| cell.contains(frame.pointer))
            .or(frame.menu_cursor);
        let Some((cell, label)) = pointed.and_then(|slot| {
            let weapon = menu_weapon(slot)?;
            let label = locked_label(frame.game.settings(), weapon)?;
            Some((slide(&cells[slot]), label))
        }) else {
            return;
        };
        let scale = frame.scale;
        let pad = scale * BADGE_PADDING;
        let width = ui.text_width(label, scale) + 2 * pad;
        let height = ui.text_size(scale) + 2 * pad;
        let panel = slide(&frame.layout.weapon_menu);
        let x = (cell.x + cell.w / 2 - width / 2).clamp(panel.x, panel.x + panel.w - width);
        let y = cell.y - height;
        let progress = frame.anim.menu_progress();
        let edge = border(scale);
        d.draw_rectangle(
            x - edge,
            y - edge,
            width + 2 * edge,
            height + 2 * edge,
            color(faded(theme().danger, progress)),
        );
        d.draw_rectangle(
            x,
            y,
            width,
            height,
            color(faded(theme().background, progress)),
        );
        ui.draw_text(
            d,
            label,
            (x + pad, y + pad),
            scale,
            faded(theme().text, progress),
        );
    }

    fn draw_category(
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        category: WeaponCategory,
        label: &ViewRect,
    ) {
        let tint = faded(theme().text_dim, frame.anim.menu_progress());
        if frame.layout.weapon_label_icons {
            ui.draw_glyph(d, label, category_icon(category), tint, frame.scale);
        } else {
            let top = label.y + (label.h - ui.text_size(frame.scale)) / 2;
            ui.draw_text(d, tr(category.name_fr()), (label.x, top), frame.scale, tint);
        }
    }

    fn draw_menu_cell(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        (slot, weapon): (usize, WeaponKind),
        cell: &ViewRect,
    ) {
        let colors = theme();
        let game = frame.game;
        let scale = frame.scale;
        let progress = frame.anim.menu_progress();
        let ammo = game
            .active_unit()
            .map_or(-1, |unit| game.ammo(unit, weapon));
        let state = menu_cell_state(
            &frame.layout.weapon_cells[slot],
            ammo == 0,
            frame.menu_cursor == Some(slot),
            (frame.pointer, frame.pointer_down),
        );
        let emphasis = if weapon == game.selected_weapon() {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        let look = button_look(state, emphasis, scale, &colors);
        let body = paint_button_body(d, cell, &look, scale, progress);
        let edge = border(scale);
        let inner = ViewRect {
            x: body.x + edge,
            y: body.y + edge,
            w: body.w - 2 * edge,
            h: body.h - 2 * edge,
        };
        let locked = locked_label(game.settings(), weapon).is_some();
        let cover = cell_cover(ammo == 0, locked);
        self.draw_card(d, weapon, &inner, cover.shade, progress);
        if let Some(icon) = cover.icon {
            let shadow = ViewRect {
                x: inner.x + scale,
                y: inner.y + scale,
                ..inner
            };
            let ink = faded(colors.background, progress);
            ui.draw_glyph(d, &shadow, icon, ink, scale);
            ui.draw_glyph(d, &inner, icon, faded(colors.danger, progress), scale);
        }
        if ammo >= 0 && !locked {
            let label = StackText::<12>::of(format_args!("{ammo}"));
            let label = label.as_str();
            let badge = ammo_badge(
                &inner,
                ui.text_width(label, scale),
                ui.text_size(scale),
                scale,
            );
            let fill = color(faded(colors.background, progress));
            d.draw_rectangle(badge.x, badge.y, badge.w, badge.h, fill);
            let position = (badge.x + scale * BADGE_PADDING, badge.y);
            ui.draw_text(d, label, position, scale, faded(colors.text, progress));
        }
    }
}

fn card_rect(rect: &ViewRect) -> ViewRect {
    let room = rect.w.min(rect.h);
    let side = room / CARD_PIXELS * CARD_PIXELS;
    if side == 0 || (room - side) * 100 > room * CARD_MAX_LOSS_PERCENT {
        return *rect;
    }
    ViewRect {
        x: rect.x + (rect.w - side) / 2,
        y: rect.y + (rect.h - side) / 2,
        w: side,
        h: side,
    }
}

pub(crate) fn category_icon(category: WeaponCategory) -> Icon {
    match category {
        WeaponCategory::Shots => Icon::Swords,
        WeaponCategory::Explosives => Icon::Alert,
        WeaponCategory::Materials => Icon::Wind,
        WeaponCategory::Support => Icon::Users,
        WeaponCategory::Tools => Icon::Settings,
        WeaponCategory::Buildings => Icon::Home,
    }
}

fn menu_cell_state(
    cell: &ViewRect,
    empty: bool,
    cursor: bool,
    (pointer, down): ((f32, f32), bool),
) -> WidgetState {
    let inside = cell.contains(pointer);
    if empty {
        WidgetState::Disabled
    } else if inside && down {
        WidgetState::Pressed
    } else if inside || cursor {
        WidgetState::Hover
    } else {
        WidgetState::Idle
    }
}

fn ammo_badge(inner: &ViewRect, text_width: i32, text_size: i32, scale: i32) -> ViewRect {
    let w = text_width + 2 * BADGE_PADDING * scale;
    ViewRect {
        x: inner.x + inner.w - w,
        y: inner.y + inner.h - text_size,
        w,
        h: text_size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_sits_on_a_whole_multiple_of_its_pixels() {
        let square = |side| ViewRect {
            x: 10,
            y: 20,
            w: side,
            h: side,
        };
        for (side, drawn) in [(28, 24), (56, 48), (60, 48), (40, 40), (20, 20), (48, 48)] {
            let card = card_rect(&square(side));
            assert_eq!((card.w, card.h), (drawn, drawn), "{side}");
            let inset = (side - drawn) / 2;
            assert_eq!((card.x, card.y), (10 + inset, 20 + inset), "{side}");
        }
    }

    #[test]
    fn menu_cells_follow_the_button_states() {
        let cell = ViewRect {
            x: 10,
            y: 10,
            w: 20,
            h: 20,
        };
        let inside = (15.0, 15.0);
        let outside = (40.0, 40.0);
        let state =
            |empty, cursor, pointer, down| menu_cell_state(&cell, empty, cursor, (pointer, down));
        assert_eq!(state(false, false, outside, false), WidgetState::Idle);
        assert_eq!(state(false, false, outside, true), WidgetState::Idle);
        assert_eq!(state(false, true, outside, false), WidgetState::Hover);
        assert_eq!(state(false, false, inside, false), WidgetState::Hover);
        assert_eq!(state(false, false, inside, true), WidgetState::Pressed);
        assert_eq!(state(true, true, inside, true), WidgetState::Disabled);
    }

    #[test]
    fn the_ammo_badge_sits_in_the_bottom_right_of_the_cell() {
        let inner = ViewRect {
            x: 100,
            y: 50,
            w: 40,
            h: 40,
        };
        let badge = ammo_badge(&inner, 12, 18, 2);
        assert_eq!((badge.w, badge.h), (16, 18));
        assert_eq!((badge.x + badge.w, badge.y + badge.h), (140, 90));
    }

    #[test]
    fn every_category_has_its_own_icon() {
        assert_eq!(
            WeaponCategory::ALL.map(category_icon),
            [
                Icon::Swords,
                Icon::Alert,
                Icon::Wind,
                Icon::Users,
                Icon::Settings,
                Icon::Home
            ]
        );
    }
}
