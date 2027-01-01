use super::*;
use crate::map_preview::{SKY, fitted};
use crate::online::{Invite, VISIBLE_NEARBY};
use crate::setup::{SetupField, offers_add_seat};
use crate::setup_layout::{
    Adornments, FieldList, MapPanel, PeoplePanel, RulesPanel, SWITCH_WIDTH, SetupLayout,
    choice_width, icons_fit, list_adornments, popup_layout, row_parts, seat_parts,
};
use sf_lang::tr;

const PREVIEW_FRAME: i32 = 2;
const STALE_ALPHA: f32 = 0.35;
const MODE_ICON_FROM: i32 = 96;
const RAIL_HEIGHT: i32 = 10;
const KNOB: i32 = 8;
const KNOB_MARGIN: i32 = 1;
const GENERATING_TEXT: &str = "Génération...";
const DRAW_TEXT: &str = "À vous de dessiner";
const WHITE: Rgba = Rgba::hex(0xffffff);

pub struct LobbyView<'a> {
    pub invite: &'a Invite,
    pub rows: &'a [(String, bool)],
    pub can_start: bool,
    pub copied: bool,
}

pub struct SetupView<'a> {
    pub setup: &'a LocalSetup,
    pub lobby: Option<LobbyView<'a>>,
    pub previews: &'a [Option<&'a Sprite>],
    pub map: Option<&'a Texture2D>,
    pub map_ready: bool,
    pub first_row: usize,
    pub dragged: bool,
}

fn inflated(rect: &ViewRect, by: i32) -> ViewRect {
    ViewRect {
        x: rect.x - by,
        y: rect.y - by,
        w: rect.w + 2 * by,
        h: rect.h + 2 * by,
    }
}

fn centered(area: &ViewRect, width: i32, height: i32) -> ViewRect {
    ViewRect {
        x: area.x + (area.w - width) / 2,
        y: area.y + (area.h - height) / 2,
        w: width,
        h: height,
    }
}

impl UiResources {
    pub fn draw_setup(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &SetupLayout,
        view: &SetupView,
    ) -> Vec<SetupAction> {
        let scale = layout.scale;
        self.update_text_size(d, scale);
        let rise = self.begin_row(d, 0, scale);
        let layout = layout.clone().shifted(0, rise);
        let mut actions = Vec::new();
        self.inert.set(view.setup.open.is_some() || view.dragged);
        self.draw_setup_bar(d, &layout, view, &mut actions);
        self.draw_setup_tabs(d, &layout, view.setup.tab, &mut actions);
        if let Some(map) = &layout.map {
            self.draw_map_panel(d, map, view, scale, &mut actions);
        }
        if let Some(people) = &layout.people {
            self.draw_people_panel(d, people, view, scale, &mut actions);
        }
        if let Some(rules) = &layout.rules {
            self.draw_rules_panel(d, rules, view, scale, &mut actions);
        }
        self.inert.set(false);
        if let Some(field) = view.setup.open {
            self.draw_choices(d, &layout, view, field, &mut actions);
        }
        self.end_reveal(d);
        actions
    }

    fn draw_setup_bar(
        &self,
        d: &mut impl RaylibDraw,
        layout: &SetupLayout,
        view: &SetupView,
        actions: &mut Vec<SetupAction>,
    ) {
        let scale = layout.scale;
        let back = MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft);
        if self.menu_button(d, &layout.back, &back) {
            actions.push(SetupAction::Back);
        }
        let title = if view.lobby.is_some() {
            tr("Salon")
        } else {
            tr("Partie locale")
        };
        let size = self.title_size((layout.area.w, layout.area.h), scale);
        if self.text_width(title, size) <= layout.title.w {
            self.draw_title_plate(d, title, &layout.title, size, theme().accent);
        }
        if view.lobby.as_ref().is_some_and(|lobby| !lobby.can_start) {
            self.draw_hint(d, tr(WAITING_PLAYER_HINT), &layout.action, scale);
            return;
        }
        let launch = MenuButton::new(tr("Lancer")).icon(Icon::Play).primary();
        if self.menu_button(d, &layout.action, &launch) {
            actions.push(SetupAction::Start);
        }
    }

    fn draw_setup_tabs(
        &self,
        d: &mut impl RaylibDraw,
        layout: &SetupLayout,
        active: SetupTab,
        actions: &mut Vec<SetupAction>,
    ) {
        let faces = SetupTab::ALL.map(|tab| {
            let icon = match tab {
                SetupTab::Map => Icon::Map,
                SetupTab::Players => Icon::Users,
                SetupTab::Rules => Icon::Settings,
            };
            (tab, tr(tab.label()), icon)
        });
        let widths = faces.map(|(_, label, _)| self.text_width(label, layout.scale));
        let iconed = icons_fit(&layout.tabs, &widths, self.metrics(layout.scale));
        for (rect, (tab, label, icon)) in layout.tabs.iter().zip(faces) {
            let mut button = MenuButton::new(label);
            if iconed {
                button = button.icon(icon);
            }
            if tab == active {
                button = button.primary();
            }
            if self.menu_button(d, rect, &button) {
                actions.push(SetupAction::Tab(tab));
            }
        }
    }

    fn draw_map_panel(
        &self,
        d: &mut impl RaylibDraw,
        panel: &MapPanel,
        view: &SetupView,
        scale: i32,
        actions: &mut Vec<SetupAction>,
    ) {
        if let Some(card) = &panel.card {
            self.draw_card(d, card);
        }
        let terrain = view.setup.settings.terrain;
        let modes = [
            (TerrainMode::Generated, tr("Générée"), Icon::Map),
            (view.setup.drawing, tr("Dessinée"), Icon::Paintbrush),
        ];
        for (rect, (mode, label, icon)) in panel.modes.iter().zip(modes) {
            let emphasis = if mode.is_handmade() == terrain.is_handmade() {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            let icon = (rect.w >= MODE_ICON_FROM * scale).then_some(icon);
            if self.press(d, bounds(rect), (label, icon), emphasis, true) {
                actions.push(SetupAction::Terrain(mode));
            }
        }
        if !terrain.is_handmade() {
            let shuffle = MenuButton::new(tr("Nouvelle carte")).icon(Icon::Dices);
            if self.menu_button(d, &panel.shuffle, &shuffle) {
                actions.push(SetupAction::NewMap);
            }
            self.draw_generated_map(d, &panel.preview, view, scale);
        } else {
            self.draw_drawn_map(d, &panel.preview, view, scale);
        }
        self.draw_field_list(
            d,
            view.setup.map_fields(),
            &panel.list,
            view,
            scale,
            actions,
        );
    }

    fn draw_generated_map(
        &self,
        d: &mut impl RaylibDraw,
        preview: &ViewRect,
        view: &SetupView,
        scale: i32,
    ) {
        let colors = theme();
        let edge = PREVIEW_FRAME * scale;
        let shown = view.map.map_or_else(
            || inflated(preview, -edge),
            |texture| centered(preview, texture.width, texture.height),
        );
        let frame = inflated(&shown, edge);
        d.draw_rectangle(
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            self.tint(colors.background),
        );
        if !view.map_ready || view.map.is_none() {
            d.draw_rectangle(shown.x, shown.y, shown.w, shown.h, self.tint(colors.panel));
        }
        if let Some(texture) = view.map {
            let alpha = if view.map_ready { 1.0 } else { STALE_ALPHA };
            let tint = color(faded(WHITE, self.alpha.get() * alpha));
            d.draw_texture(texture, shown.x, shown.y, tint);
        }
        if !view.map_ready {
            self.draw_centered(d, tr(GENERATING_TEXT), &shown, scale, colors.text);
        }
    }

    fn draw_drawn_map(
        &self,
        d: &mut impl RaylibDraw,
        preview: &ViewRect,
        view: &SetupView,
        scale: i32,
    ) {
        let colors = theme();
        let edge = PREVIEW_FRAME * scale;
        let (width, height) = view.setup.settings.map_size.dimensions();
        let room = (preview.w - 2 * edge, preview.h - 2 * edge);
        let (width, height) = fitted((width as u32, height as u32), room);
        let shown = centered(preview, width as i32, height as i32);
        let frame = inflated(&shown, edge);
        d.draw_rectangle(
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            self.tint(colors.background),
        );
        let [red, green, blue, alpha] = SKY;
        let sky = Rgba {
            r: red,
            g: green,
            b: blue,
            a: alpha,
        };
        d.draw_rectangle(shown.x, shown.y, shown.w, shown.h, self.tint(sky));
        let upper = ViewRect {
            h: shown.h * 2 / 3,
            ..shown
        };
        self.draw_glyph(d, &upper, Icon::Paintbrush, colors.background, 2 * scale);
        let lower = ViewRect {
            y: shown.y + upper.h,
            h: shown.h - upper.h,
            ..shown
        };
        self.draw_centered(d, tr(DRAW_TEXT), &lower, scale, colors.background);
    }

    fn draw_people_panel(
        &self,
        d: &mut impl RaylibDraw,
        panel: &PeoplePanel,
        view: &SetupView,
        scale: i32,
        actions: &mut Vec<SetupAction>,
    ) {
        if let Some(card) = &panel.card {
            self.draw_card(d, card);
        }
        if let Some(legend) = &panel.legend {
            let text = if view.lobby.is_some() {
                tr("Salon")
            } else {
                tr("Joueurs")
            };
            self.draw_legend(d, text, legend, scale);
        }
        match &view.lobby {
            Some(lobby) => {
                self.draw_lobby_rows(d, panel, lobby, view.first_row, scale, actions);
            }
            None => self.draw_seats(d, panel, view, scale, actions),
        }
        if let Some(bar) = &panel.list.bar {
            let list = &panel.list;
            self.paint_scroll_bar(d, bar, view.first_row, list.rows.len(), list.visible);
        }
    }

    fn draw_seats(
        &self,
        d: &mut impl RaylibDraw,
        panel: &PeoplePanel,
        view: &SetupView,
        scale: i32,
        actions: &mut Vec<SetupAction>,
    ) {
        let setup = view.setup;
        for (index, rect) in panel.list.cells(view.first_row) {
            let field = SetupField::Seat(index);
            if index < setup.seats.len() {
                let value = setup.value_label(field);
                let row = SeatRow {
                    value: &value,
                    icon: setup.icon(field),
                    preview: view.previews.get(index).copied().flatten(),
                    open: setup.open == Some(field),
                };
                let (choose, skin) = self.draw_seat_row(d, &rect, row, scale);
                if choose {
                    actions.push(SetupAction::Open(field));
                }
                if skin {
                    actions.push(SetupAction::Skin(index));
                }
            } else if offers_add_seat(setup.seats.len(), index) {
                let free = MenuButton::new(tr("Ajouter")).icon(Icon::Plus);
                if self.menu_button(d, &rect, &free) {
                    actions.push(SetupAction::AddSeat);
                }
            }
        }
    }

    fn draw_lobby_rows(
        &self,
        d: &mut impl RaylibDraw,
        panel: &PeoplePanel,
        lobby: &LobbyView,
        first_row: usize,
        scale: i32,
        actions: &mut Vec<SetupAction>,
    ) {
        let colors = theme();
        let tabbed = panel.card.is_none();
        if let Some(code) = &panel.code {
            if tabbed {
                self.draw_card(d, code);
            }
            match lobby.invite {
                Invite::Code(room) => {
                    self.draw_title(d, room.as_str(), code, scale * 2, colors.accent);
                }
                Invite::Nearby => {
                    self.draw_title(d, tr(VISIBLE_NEARBY), code, scale, colors.accent);
                }
            }
        }
        if let Some(copy) = &panel.copy {
            let label = if lobby.copied {
                tr("Lien copié")
            } else {
                tr("Copier le lien")
            };
            if self.button(d, bounds(copy), label) {
                actions.push(SetupAction::CopyLink);
            }
        }
        if let Some(skin) = &panel.skin {
            let button = MenuButton::new(tr("Apparence")).icon(Icon::Shirt);
            if self.menu_button(d, skin, &button) {
                actions.push(SetupAction::Skin(0));
            }
        }
        for (index, rect) in panel.list.cells(first_row) {
            let Some((name, is_you)) = lobby.rows.get(index) else {
                continue;
            };
            if tabbed {
                self.draw_card(d, &rect);
            }
            if panel.list.bar.is_some() {
                self.focusable_row(d, &rect);
            }
            let tint = if *is_you { colors.accent } else { colors.text };
            self.draw_centered(d, name, &rect, scale, tint);
        }
    }

    fn draw_rules_panel(
        &self,
        d: &mut impl RaylibDraw,
        panel: &RulesPanel,
        view: &SetupView,
        scale: i32,
        actions: &mut Vec<SetupAction>,
    ) {
        if let Some(card) = &panel.card {
            self.draw_card(d, card);
        }
        if let Some(legend) = &panel.legend {
            self.draw_legend(d, tr("Règles"), legend, scale);
        }
        self.draw_field_list(d, &RULE_FIELDS, &panel.list, view, scale, actions);
    }

    fn draw_field_list(
        &self,
        d: &mut impl RaylibDraw,
        fields: &[SetupField],
        list: &FieldList,
        view: &SetupView,
        scale: i32,
        actions: &mut Vec<SetupAction>,
    ) {
        let adorn = list_adornments(view.setup, fields, &list.widths(), scale, |text| {
            self.text_width(text, scale)
        });
        for (index, rect) in list.cells(view.first_row) {
            if let Some(&field) = fields.get(index)
                && self.draw_option_row(d, &rect, view.setup, field, adorn, scale)
            {
                actions.push(if field.is_switch() {
                    SetupAction::Switch(field)
                } else {
                    SetupAction::Open(field)
                });
            }
        }
        if let Some(bar) = &list.bar {
            self.paint_scroll_bar(d, bar, view.first_row, list.rows.len(), list.visible);
        }
    }

    fn draw_option_row(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        setup: &LocalSetup,
        field: SetupField,
        adorn: Adornments,
        scale: i32,
    ) -> bool {
        let colors = theme();
        let enabled = setup.enabled(field);
        let open = setup.open == Some(field);
        let emphasis = if open {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        let (clicked, body, text) = self.pressed_box(d, bounds(rect), emphasis, enabled);
        let value = setup.value_label(field);
        let (adorn, width) = if field.is_switch() {
            let adorn = Adornments {
                mark: false,
                ..adorn
            };
            (adorn, SWITCH_WIDTH * scale)
        } else {
            (adorn, self.text_width(&value, scale))
        };
        let parts = row_parts(&body, adorn, width, scale);
        if let Some(icon) = &parts.icon {
            self.draw_glyph(d, icon, setup.icon(field), text, scale);
        }
        self.draw_label(d, tr(field.label()), &parts.label, scale, text);
        if field.is_switch() {
            self.draw_rail(d, &parts.value, setup.switched_on(field), scale);
            return clicked;
        }
        let tint = if enabled && !open {
            colors.accent
        } else {
            text
        };
        self.draw_label(d, &value, &parts.value, scale, tint);
        if let Some(mark) = &parts.mark
            && enabled
        {
            let tint = if open { text } else { colors.text_dim };
            self.draw_glyph(d, mark, Icon::ChevronDown, tint, scale);
        }
        clicked
    }

    fn draw_rail(&self, d: &mut impl RaylibDraw, area: &ViewRect, on: bool, scale: i32) {
        let colors = theme();
        let rail = centered(area, SWITCH_WIDTH * scale, RAIL_HEIGHT * scale);
        let fill = if on { colors.accent } else { colors.text_dim };
        d.draw_rectangle(rail.x, rail.y, rail.w, rail.h, self.tint(fill));
        let (side, margin) = (KNOB * scale, KNOB_MARGIN * scale);
        let x = if on {
            rail.x + rail.w - margin - side
        } else {
            rail.x + margin
        };
        d.draw_rectangle(x, rail.y + margin, side, side, self.tint(colors.background));
    }

    fn anchor_of(
        &self,
        layout: &SetupLayout,
        view: &SetupView,
        field: SetupField,
    ) -> Option<ViewRect> {
        let metrics = self.metrics(layout.scale);
        if let SetupField::Seat(index) = field {
            let people = layout.people.as_ref().filter(|_| view.lobby.is_none())?;
            let (_, row) = people
                .list
                .cells(view.first_row)
                .into_iter()
                .find(|(seat, _)| *seat == index)?;
            return Some(seat_parts(&row, metrics).cell.label);
        }
        let find = |fields: &[SetupField], list: &FieldList| {
            list.cells(view.first_row)
                .into_iter()
                .find(|(index, _)| fields.get(*index) == Some(&field))
                .map(|(_, rect)| rect)
        };
        layout
            .map
            .as_ref()
            .and_then(|map| find(view.setup.map_fields(), &map.list))
            .or_else(|| {
                layout
                    .rules
                    .as_ref()
                    .and_then(|rules| find(&RULE_FIELDS, &rules.list))
            })
    }

    fn draw_choices(
        &self,
        d: &mut impl RaylibDraw,
        layout: &SetupLayout,
        view: &SetupView,
        field: SetupField,
        actions: &mut Vec<SetupAction>,
    ) {
        let choices = view.setup.choices(field);
        let Some(anchor) = self
            .anchor_of(layout, view, field)
            .filter(|_| !choices.is_empty())
        else {
            actions.push(SetupAction::Close);
            return;
        };
        let scale = layout.scale;
        let metrics = self.metrics(scale);
        let widest = choices
            .iter()
            .map(|choice| {
                let text = self.text_width(&choice.label, scale);
                choice_width(metrics, text, choice.icon.is_some())
            })
            .max()
            .unwrap_or(0);
        let popup = popup_layout(&layout.area, &anchor, metrics, choices.len(), widest);
        self.draw_card(d, &popup.frame);
        let selected = view.setup.selected(field);
        let mut chosen = false;
        for (index, (choice, cell)) in choices.iter().zip(&popup.cells).enumerate() {
            let emphasis = if selected == Some(index) {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            let face = (choice.label.as_str(), choice.icon);
            if self.press(d, bounds(cell), face, emphasis, true) {
                actions.push(SetupAction::Choose(field, index));
                chosen = true;
            }
        }
        let released = d.gui_button(bounds(&layout.area), "") || self.tapped(&layout.area);
        let (x, y, _) = self.pointer.get();
        if released && !chosen && !popup.frame.contains((x, y)) {
            actions.push(SetupAction::Close);
        }
    }
}
