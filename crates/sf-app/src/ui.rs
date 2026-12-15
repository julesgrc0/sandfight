use crate::actions::{Selection, ToolKind, UiAction};
use crate::atlas::{ATLAS_KEY, FIRST_CHAR, font_atlas, to_png};
use crate::bindings::{ALL_ACTIONS, Action, Bindings};
use crate::brush::{MAX_EXPLOSION_RADIUS, MAX_RADIUS, MIN_EXPLOSION_RADIUS, MIN_RADIUS, Tool};
use crate::gamepad::{NO_PAD_HINT, PadBindings, STICK_HINT};
use crate::gfx::{color, faded};
use crate::graphics::{GraphicsOption, GraphicsSettings, PRESETS, Preset, options};
use crate::key_names::KeyNames;
use crate::layout::{Layout, ROW, Rect as ViewRect};
use crate::nav::{NavInput, NavState, Zone};
use crate::online::CONNECT_HINT_TEXT;
use crate::reveal::Reveal;
use crate::sandbox::{SandboxSize, Scene};
use crate::settings_screen::{SETTINGS_TABS, SettingsLayout, SettingsTab, thumb_rect};
use crate::setup::{
    LocalSetup, MAX_SEATS, MIN_SEATS, SetupAction, TURN_SECONDS_CHOICES, UNIT_CHOICES, seat_label,
};
use crate::theme::{raygui_color, theme};
use crate::touch_settings::{TOUCH_OPTIONS, TouchOption, TouchSettings};
use raylib::prelude::*;
use sf_assets::{Font as PixelFont, Icon, IconSet, Rgba, RgbaImage};
use sf_game::{GameSettings, MapSize, TerrainMode};
use sf_sim::{Material, World, cell_rgba};
use std::cell::{Cell, RefCell};

const SLIDER_GAP: i32 = 2;
const FOCUS_THICKNESS: f32 = 2.0;
pub(crate) const SWATCH_INSET: i32 = 2;
pub(crate) const SWATCH_MARGIN: i32 = 4;
const TOP_COUNTS: usize = 3;
const LABEL_BRUSH: &str = "Pinceau";
const LABEL_EXPLOSION: &str = "Explosion";
const WIDEST_VALUE: &str = "88";

#[derive(Clone, Copy, Debug)]
pub struct PanelState {
    pub selection: Selection,
    pub tool: Tool,
    pub radius: i32,
    pub explosion_radius: i32,
    pub paused: bool,
}

pub struct UiResources {
    font: Font,
    icons: Vec<Texture2D>,
    swatches: Vec<(Material, Color)>,
    styled_scale: i32,
    reveal: Reveal,
    alpha: Cell<f32>,
    nav: RefCell<NavState>,
}

fn bounds(rect: &ViewRect) -> Rectangle {
    Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

pub(crate) fn rgba_texture(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    image: &RgbaImage,
) -> Texture2D {
    let blank = Image::gen_image_color(image.width as i32, image.height as i32, Color::BLANK);
    let mut texture = rl.load_texture_from_image(thread, &blank).expect("texture");
    texture
        .update_texture(&image.pixels)
        .expect("update_texture");
    texture.set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
    texture
}

fn material_swatch(material: Material) -> Color {
    let mut world = World::new(1, 1, 0);
    world.place(0, 0, material);
    let [r, g, b, a] = cell_rgba(world.get(0, 0));
    Color::new(r, g, b, a)
}

fn apply_style(rl: &mut RaylibHandle, font: &Font) {
    let colors = theme();
    rl.gui_set_font(font);
    let styles = [
        (GuiControlProperty::BASE_COLOR_NORMAL, colors.button),
        (GuiControlProperty::BASE_COLOR_FOCUSED, colors.button_hover),
        (
            GuiControlProperty::BASE_COLOR_PRESSED,
            colors.button_pressed,
        ),
        (GuiControlProperty::TEXT_COLOR_NORMAL, colors.text),
        (GuiControlProperty::TEXT_COLOR_FOCUSED, colors.text),
        (GuiControlProperty::TEXT_COLOR_PRESSED, colors.background),
        (GuiControlProperty::BORDER_COLOR_NORMAL, colors.panel),
        (GuiControlProperty::BORDER_COLOR_FOCUSED, colors.accent),
        (GuiControlProperty::BORDER_COLOR_PRESSED, colors.accent),
    ];
    for (property, value) in styles {
        rl.gui_set_style(GuiControl::DEFAULT, property, raygui_color(value));
    }
    rl.gui_set_style(
        GuiControl::DEFAULT,
        GuiDefaultProperty::BACKGROUND_COLOR,
        raygui_color(colors.panel),
    );
}

pub fn overlay_lines(
    fps: f32,
    sim_ms: f32,
    chunks: usize,
    counts: &[u32; Material::COUNT],
) -> Vec<String> {
    let mut lines = vec![
        format!("Images/s : {fps:.0}"),
        format!("Simulation : {sim_ms:.2} ms"),
        format!("Chunks actifs : {chunks}"),
    ];
    let mut present: Vec<(Material, u32)> = Material::ALL
        .iter()
        .filter(|material| **material != Material::Empty)
        .map(|material| (*material, counts[*material as usize]))
        .filter(|(_, count)| *count > 0)
        .collect();
    present.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    lines.extend(
        present
            .iter()
            .take(TOP_COUNTS)
            .map(|(material, count)| format!("{} : {count}", material.props().name_fr)),
    );
    lines
}

impl UiResources {
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Self {
        let atlas = font_atlas(&PixelFont::load());
        let image = Image::load_image_from_mem(".png", &to_png(&atlas.image)).expect("atlas png");
        let font = rl
            .load_font_from_image(thread, &image, color(ATLAS_KEY), FIRST_CHAR as i32)
            .expect("pixel font");
        font.texture()
            .set_texture_filter(thread, TextureFilter::TEXTURE_FILTER_POINT);
        apply_style(rl, &font);
        let white = Rgba::hex(0xffffff);
        let set = IconSet::load();
        let icons = Icon::ALL
            .iter()
            .map(|icon| rgba_texture(rl, thread, &set.render(*icon, white)))
            .collect();
        let swatches = Material::paintable()
            .map(|material| (material, material_swatch(material)))
            .collect();
        Self {
            font,
            icons,
            swatches,
            styled_scale: 0,
            reveal: Reveal::DONE,
            alpha: Cell::new(1.0),
            nav: RefCell::new(NavState::default()),
        }
    }

    pub fn set_reveal(&mut self, reveal: Reveal) {
        self.reveal = reveal;
    }

    pub fn begin_nav(&self, input: NavInput) {
        self.nav.borrow_mut().begin_frame(input);
    }

    pub fn reset_nav(&self) {
        self.nav.borrow_mut().reset();
    }

    pub fn nav_visible(&self) -> bool {
        self.nav.borrow().visible()
    }

    fn nav_claim(&self, d: &mut impl RaylibDraw, rect: Rectangle) -> bool {
        let zone = Zone {
            x: rect.x,
            y: rect.y,
            w: rect.width,
            h: rect.height,
        };
        let (focused, activated) = self.nav.borrow_mut().claim(zone);
        if focused {
            d.draw_rectangle_lines_ex(rect, FOCUS_THICKNESS, self.tint(theme().accent));
        }
        activated
    }

    fn button(&self, d: &mut impl RaylibDraw, rect: Rectangle, label: &str) -> bool {
        let pressed = d.gui_button(rect, label);
        self.nav_claim(d, rect) || pressed
    }

    fn toggled(
        &self,
        d: &mut impl RaylibDraw,
        rect: Rectangle,
        label: &str,
        active: &mut bool,
    ) -> bool {
        let before = *active;
        d.gui_toggle(rect, label, active);
        if self.nav_claim(d, rect) {
            *active = !before;
        }
        *active != before
    }

    fn begin_row(&self, d: &mut impl RaylibDraw, row: usize, scale: i32) -> i32 {
        let state = self.reveal.row(row, scale);
        self.alpha.set(state.alpha);
        d.gui_set_alpha(state.alpha);
        state.offset
    }

    fn end_reveal(&self, d: &mut impl RaylibDraw) {
        self.alpha.set(1.0);
        d.gui_set_alpha(1.0);
    }

    fn tint(&self, rgba: Rgba) -> Color {
        color(faded(rgba, self.alpha.get()))
    }

    pub(crate) fn text_size(&self, scale: i32) -> i32 {
        self.font.base_size() * scale
    }

    pub(crate) fn text_width(&self, text: &str, scale: i32) -> i32 {
        self.font
            .measure_text(text, self.text_size(scale) as f32, 0.0)
            .x as i32
    }

    pub(crate) fn draw_text(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        position: (i32, i32),
        scale: i32,
        tint: Rgba,
    ) {
        d.draw_text_ex(
            &self.font,
            text,
            Vector2::new(position.0 as f32, position.1 as f32),
            self.text_size(scale) as f32,
            0.0,
            self.tint(tint),
        );
    }

    fn draw_label(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let y = rect.y + (rect.h - self.text_size(scale)) / 2;
        self.draw_text(d, text, (rect.x, y), scale, tint);
    }

    fn icon_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        icon: Icon,
        highlighted: bool,
        scale: i32,
    ) -> bool {
        let colors = theme();
        let pressed = self.button(d, bounds(rect), "");
        let tint = if highlighted {
            colors.accent
        } else {
            colors.text
        };
        self.draw_icon(d, rect, icon, tint, scale);
        pressed
    }

    fn draw_icon(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        icon: Icon,
        tint: Rgba,
        scale: i32,
    ) {
        let texture = &self.icons[icon as usize];
        let side = texture.width * scale;
        let position = Vector2::new(
            (rect.x + (rect.w - side) / 2) as f32,
            (rect.y + (rect.h - texture.height * scale) / 2) as f32,
        );
        d.draw_texture_ex(texture, position, 0.0, scale as f32, self.tint(tint));
    }

    fn slider(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        label: &str,
        value: i32,
        range: (i32, i32),
        scale: i32,
    ) -> Option<i32> {
        let colors = theme();
        let gap = SLIDER_GAP * scale;
        let label_width = self.text_width(LABEL_EXPLOSION, scale);
        let value_width = self.text_width(WIDEST_VALUE, scale);
        self.draw_label(d, label, rect, scale, colors.text);
        let bar = ViewRect {
            x: rect.x + label_width + gap,
            y: rect.y,
            w: (rect.w - label_width - value_width - 2 * gap).max(1),
            h: rect.h,
        };
        let value_rect = ViewRect {
            x: rect.x + rect.w - value_width,
            ..*rect
        };
        self.draw_label(d, &value.to_string(), &value_rect, scale, colors.text);
        let mut current = value as f32;
        d.gui_slider_bar(
            bounds(&bar),
            "",
            "",
            &mut current,
            range.0 as f32,
            range.1 as f32,
        );
        let changed = current.round() as i32;
        (changed != value).then_some(changed)
    }

    fn update_text_size(&mut self, d: &mut impl RaylibDraw, scale: i32) {
        if self.styled_scale != scale {
            d.gui_set_style(
                GuiControl::DEFAULT,
                GuiDefaultProperty::TEXT_SIZE,
                self.text_size(scale),
            );
            self.styled_scale = scale;
        }
    }

    pub fn draw_panel(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &PanelState,
    ) -> Vec<UiAction> {
        let colors = theme();
        let scale = layout.scale;
        self.update_text_size(d, scale);
        d.draw_rectangle(
            layout.panel.x,
            layout.panel.y,
            layout.panel.w,
            layout.panel.h,
            color(colors.panel),
        );
        let mut actions = Vec::new();
        self.draw_materials(d, layout, state, &mut actions);
        self.draw_tools(d, layout, state, &mut actions);
        let sliders = [
            (
                &layout.brush_slider,
                LABEL_BRUSH,
                state.radius,
                (MIN_RADIUS, MAX_RADIUS),
            ),
            (
                &layout.explosion_slider,
                LABEL_EXPLOSION,
                state.explosion_radius,
                (MIN_EXPLOSION_RADIUS, MAX_EXPLOSION_RADIUS),
            ),
        ];
        for (index, (rect, label, value, range)) in sliders.into_iter().enumerate() {
            if let Some(changed) = self.slider(d, rect, label, value, range, scale) {
                actions.push(if index == 0 {
                    UiAction::SetBrush(changed)
                } else {
                    UiAction::SetExplosion(changed)
                });
            }
        }
        for (rect, scene) in layout.scenes.iter().zip(Scene::ALL) {
            let mut active = state.selection.scene == scene;
            if self.toggled(d, bounds(rect), scene.label(), &mut active) {
                actions.push(UiAction::LoadScene(scene));
            }
        }
        for (rect, size) in layout.sizes.iter().zip(SandboxSize::ALL) {
            let mut active = state.selection.size == size;
            if self.toggled(d, bounds(rect), size.label(), &mut active) {
                actions.push(UiAction::SetSize(size));
            }
        }
        self.draw_controls(d, layout, state, &mut actions);
        actions
    }

    fn draw_materials(
        &self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &PanelState,
        actions: &mut Vec<UiAction>,
    ) {
        let colors = theme();
        let scale = layout.scale;
        let side = ROW * scale - 4;
        for (rect, (material, swatch)) in layout.materials.iter().zip(&self.swatches) {
            let selected = state.selection.material == *material;
            let mut active = selected;
            if self.toggled(d, bounds(rect), "", &mut active) {
                actions.push(UiAction::SelectMaterial(*material));
            }
            d.draw_rectangle(
                rect.x + SWATCH_INSET,
                rect.y + SWATCH_INSET,
                side,
                side,
                *swatch,
            );
            let label_rect = ViewRect {
                x: rect.x + SWATCH_INSET + side + SWATCH_MARGIN,
                ..*rect
            };
            let tint = if selected {
                colors.background
            } else {
                colors.text
            };
            self.draw_label(d, material.props().name_fr, &label_rect, scale, tint);
        }
    }

    fn draw_tools(
        &self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &PanelState,
        actions: &mut Vec<UiAction>,
    ) {
        let tools = [
            (ToolKind::Paint, Icon::Paintbrush),
            (ToolKind::Erase, Icon::Eraser),
            (ToolKind::Explode, Icon::Alert),
        ];
        for (rect, (kind, icon)) in layout.tools.iter().zip(tools) {
            let current = match state.tool {
                Tool::Paint(_) => ToolKind::Paint,
                Tool::Erase => ToolKind::Erase,
                Tool::Explode => ToolKind::Explode,
            };
            if self.icon_button(d, rect, icon, current == kind, layout.scale) {
                actions.push(UiAction::SelectTool(kind));
            }
        }
    }

    fn draw_controls(
        &self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &PanelState,
        actions: &mut Vec<UiAction>,
    ) {
        let pause_icon = if state.paused {
            Icon::Play
        } else {
            Icon::Pause
        };
        let controls = [
            (pause_icon, state.paused, UiAction::TogglePause),
            (Icon::ChevronRight, false, UiAction::Step),
            (Icon::Trash, false, UiAction::Clear),
        ];
        for (rect, (icon, highlighted, action)) in layout.controls.iter().zip(controls) {
            if self.icon_button(d, rect, icon, highlighted, layout.scale) {
                actions.push(action);
            }
        }
    }

    pub fn draw_overlay(
        &self,
        d: &mut impl RaylibDraw,
        origin: (i32, i32),
        scale: i32,
        lines: &[String],
    ) {
        let colors = theme();
        let pitch = self.text_size(scale);
        let widest = lines
            .iter()
            .map(|line| self.text_width(line, scale))
            .max()
            .unwrap_or(0);
        let pad = 2 * scale;
        d.draw_rectangle(
            origin.0,
            origin.1,
            widest + 2 * pad,
            lines.len() as i32 * pitch + 2 * pad,
            color(colors.panel),
        );
        for (index, line) in lines.iter().enumerate() {
            let position = (origin.0 + pad, origin.1 + pad + index as i32 * pitch);
            self.draw_text(d, line, position, scale, colors.text);
        }
    }

    pub fn draw_stats(&self, d: &mut impl RaylibDraw, layout: &Layout, lines: &[String]) {
        let colors = theme();
        let rect = layout.stats;
        d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, color(colors.panel));
        let pitch = self.text_size(layout.scale);
        for (index, line) in lines.iter().enumerate() {
            let position = (
                rect.x + 2 * layout.scale,
                rect.y + 4 * layout.scale + index as i32 * pitch,
            );
            self.draw_text(d, line, position, layout.scale, colors.text);
        }
    }
}

const MENU_ROW: i32 = 16;
const MENU_GAP: i32 = 2;
const MENU_WIDTH: i32 = 200;
const MENU_TITLE: &str = "Sand Fight";

fn menu_cell(
    screen_width: i32,
    scale: i32,
    top: i32,
    columns: i32,
    column: i32,
    span: i32,
) -> ViewRect {
    let total = MENU_WIDTH * scale;
    let gap = MENU_GAP * scale;
    let cell = (total - gap * (columns - 1)) / columns;
    ViewRect {
        x: (screen_width - total) / 2 + column * (cell + gap),
        y: top,
        w: cell * span + gap * (span - 1),
        h: MENU_ROW * scale,
    }
}

impl UiResources {
    pub(crate) fn draw_centered(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let x = rect.x + (rect.w - self.text_width(text, scale)) / 2;
        let y = rect.y + (rect.h - self.text_size(scale)) / 2;
        self.draw_text(d, text, (x, y), scale, tint);
    }

    fn menu_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        label: &str,
        enabled: bool,
        scale: i32,
    ) -> bool {
        let colors = theme();
        if enabled {
            self.button(d, bounds(rect), label)
        } else {
            d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, self.tint(colors.panel));
            self.draw_centered(d, label, rect, scale, colors.text_dim);
            false
        }
    }

    pub fn draw_buttons(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: &str,
        items: &[(&str, bool)],
    ) -> Option<usize> {
        self.draw_titled(d, screen, scale, (title, theme().accent), items)
    }

    pub fn draw_titled(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: (&str, Rgba),
        items: &[(&str, bool)],
    ) -> Option<usize> {
        self.update_text_size(d, scale);
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let rows = items.len() as i32 + 2;
        let mut top = (screen.1 - rows * pitch) / 2;
        let rise = self.begin_row(d, 0, scale);
        let title_rect = menu_cell(screen.0, scale, top + rise, 1, 0, 1);
        self.draw_centered(d, title.0, &title_rect, scale * 2, title.1);
        top += 2 * pitch;
        let mut clicked = None;
        for (index, (label, enabled)) in items.iter().enumerate() {
            let rise = self.begin_row(d, index + 1, scale);
            let rect = menu_cell(screen.0, scale, top + index as i32 * pitch + rise, 1, 0, 1);
            if self.menu_button(d, &rect, label, *enabled, scale) {
                clicked = Some(index);
            }
        }
        self.end_reveal(d);
        clicked
    }

    pub fn draw_menu(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        items: &[(&str, bool)],
    ) -> Option<usize> {
        self.draw_buttons(d, screen, scale, MENU_TITLE, items)
    }

    fn toggle_row<T: Copy + PartialEq>(
        &self,
        d: &mut impl RaylibDraw,
        screen_width: i32,
        scale: i32,
        top: i32,
        current: T,
        options: &[(T, String)],
    ) -> Option<T> {
        let mut chosen = None;
        for (column, (value, label)) in options.iter().enumerate() {
            let rect = menu_cell(
                screen_width,
                scale,
                top,
                options.len() as i32,
                column as i32,
                1,
            );
            let mut active = current == *value;
            if self.toggled(d, bounds(&rect), label.as_str(), &mut active) {
                chosen = Some(*value);
            }
        }
        chosen
    }

    fn settings_rows(
        &self,
        d: &mut impl RaylibDraw,
        screen_width: i32,
        scale: i32,
        mut top: i32,
        settings: &GameSettings,
        actions: &mut Vec<SetupAction>,
    ) -> i32 {
        let colors = theme();
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let label_rect = menu_cell(screen_width, scale, top, 1, 0, 1);
        self.draw_centered(d, "Taille de la carte", &label_rect, scale, colors.text);
        top += pitch;
        let sizes: Vec<(MapSize, String)> = MapSize::ALL
            .iter()
            .map(|size| (*size, size.name_fr().to_string()))
            .collect();
        if let Some(size) = self.toggle_row(d, screen_width, scale, top, settings.map_size, &sizes)
        {
            actions.push(SetupAction::MapSize(size));
        }
        top += pitch;
        let label_rect = menu_cell(screen_width, scale, top, 1, 0, 1);
        self.draw_centered(d, "Terrain", &label_rect, scale, colors.text);
        top += pitch;
        let terrains: Vec<(TerrainMode, String)> = TerrainMode::ALL
            .iter()
            .map(|mode| (*mode, mode.name_fr().to_string()))
            .collect();
        if let Some(mode) =
            self.toggle_row(d, screen_width, scale, top, settings.terrain, &terrains)
        {
            actions.push(SetupAction::Terrain(mode));
        }
        top += pitch;
        let label_rect = menu_cell(screen_width, scale, top, 1, 0, 1);
        self.draw_centered(d, "Unités par joueur", &label_rect, scale, colors.text);
        top += pitch;
        let units: Vec<(u8, String)> = UNIT_CHOICES
            .iter()
            .map(|count| (*count, count.to_string()))
            .collect();
        if let Some(count) = self.toggle_row(
            d,
            screen_width,
            scale,
            top,
            settings.units_per_player,
            &units,
        ) {
            actions.push(SetupAction::Units(count));
        }
        top += pitch;
        let label_rect = menu_cell(screen_width, scale, top, 1, 0, 1);
        self.draw_centered(d, "Temps par tour", &label_rect, scale, colors.text);
        top += pitch;
        let turns: Vec<(u32, String)> = TURN_SECONDS_CHOICES
            .iter()
            .map(|seconds| (*seconds, format!("{seconds} s")))
            .collect();
        if let Some(seconds) =
            self.toggle_row(d, screen_width, scale, top, settings.turn_seconds, &turns)
        {
            actions.push(SetupAction::TurnSeconds(seconds));
        }
        top += pitch;
        let wind = menu_cell(screen_width, scale, top, 2, 0, 1);
        let fall = menu_cell(screen_width, scale, top, 2, 1, 1);
        let mut wind_on = settings.wind;
        if self.toggled(d, bounds(&wind), "Vent", &mut wind_on) {
            actions.push(SetupAction::ToggleWind);
        }
        let mut fall_on = settings.fall_damage;
        if self.toggled(d, bounds(&fall), "Dégâts de chute", &mut fall_on) {
            actions.push(SetupAction::ToggleFallDamage);
        }
        top + pitch
    }

    pub fn draw_setup(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        setup: &LocalSetup,
    ) -> Vec<SetupAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let rows = setup.seats.len() as i32 + 13;
        let mut top = (screen.1 - rows * pitch) / 2 + self.begin_row(d, 0, scale);
        let mut actions = Vec::new();
        let title = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, "Partie locale", &title, scale, colors.accent);
        top += pitch;
        for (index, seat) in setup.seats.iter().enumerate() {
            let rect = menu_cell(screen.0, scale, top, 1, 0, 1);
            if self.button(d, bounds(&rect), seat_label(*seat)) {
                actions.push(SetupAction::CycleSeat(index));
            }
            top += pitch;
        }
        let add = menu_cell(screen.0, scale, top, 2, 0, 1);
        let remove = menu_cell(screen.0, scale, top, 2, 1, 1);
        let can_add = setup.seats.len() < MAX_SEATS;
        let can_remove = setup.seats.len() > MIN_SEATS;
        if self.seat_button(d, &add, Icon::Plus, can_add, scale) {
            actions.push(SetupAction::AddSeat);
        }
        if self.seat_button(d, &remove, Icon::Minus, can_remove, scale) {
            actions.push(SetupAction::RemoveSeat);
        }
        top += pitch;
        top = self.settings_rows(d, screen.0, scale, top, &setup.settings, &mut actions);
        top += pitch;
        let start = menu_cell(screen.0, scale, top, 2, 0, 1);
        let back = menu_cell(screen.0, scale, top, 2, 1, 1);
        if self.button(d, bounds(&start), "Lancer") {
            actions.push(SetupAction::Start);
        }
        if self.button(d, bounds(&back), "Retour") {
            actions.push(SetupAction::Back);
        }
        self.end_reveal(d);
        actions
    }

    fn seat_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        icon: Icon,
        enabled: bool,
        scale: i32,
    ) -> bool {
        let colors = theme();
        if !enabled {
            d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, self.tint(colors.panel));
            self.draw_icon(d, rect, icon, colors.text_dim, scale);
            return false;
        }
        self.icon_button(d, rect, icon, false, scale)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildAction {
    Select(Material),
    Paint,
    Erase,
    SetBrush(i32),
    Done,
}

#[derive(Clone, Copy, Debug)]
pub struct BuildPanelState {
    pub material: Material,
    pub erasing: bool,
    pub radius: i32,
    pub player: u8,
    pub seconds_left: u32,
    pub budget: Option<u32>,
}

fn span(first: &ViewRect, last: &ViewRect) -> ViewRect {
    ViewRect {
        x: first.x,
        y: first.y,
        w: last.x + last.w - first.x,
        h: first.h,
    }
}

pub struct ResultCard<'a> {
    pub title: &'a str,
    pub headline: (&'a str, Rgba),
    pub lines: &'a [String],
    pub button: &'a str,
}

impl UiResources {
    pub fn draw_result(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        card: &ResultCard,
    ) -> bool {
        let colors = theme();
        self.update_text_size(d, scale);
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let rows = card.lines.len() as i32 + 5;
        let mut top = (screen.1 - rows * pitch) / 2 + self.begin_row(d, 0, scale);
        let title_rect = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, card.title, &title_rect, scale * 2, colors.accent);
        top += 2 * pitch;
        let headline_rect = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(
            d,
            card.headline.0,
            &headline_rect,
            scale * 2,
            card.headline.1,
        );
        top += 2 * pitch;
        for line in card.lines {
            let rect = menu_cell(screen.0, scale, top, 1, 0, 1);
            self.draw_centered(d, line, &rect, scale, colors.text);
            top += pitch;
        }
        let rect = menu_cell(screen.0, scale, top, 1, 0, 1);
        let clicked = self.button(d, bounds(&rect), card.button);
        self.end_reveal(d);
        clicked
    }

    pub fn draw_build_panel(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &BuildPanelState,
        materials: &[Material],
    ) -> Vec<BuildAction> {
        let colors = theme();
        let scale = layout.scale;
        self.update_text_size(d, scale);
        d.draw_rectangle(
            layout.panel.x,
            layout.panel.y,
            layout.panel.w,
            layout.panel.h,
            color(colors.panel),
        );
        let mut actions = Vec::new();
        let side = ROW * scale - 4;
        for (rect, material) in layout.materials.iter().zip(materials) {
            let selected = !state.erasing && state.material == *material;
            let mut active = selected;
            if self.toggled(d, bounds(rect), "", &mut active) {
                actions.push(BuildAction::Select(*material));
            }
            if let Some((_, swatch)) = self.swatches.iter().find(|(m, _)| m == material) {
                d.draw_rectangle(
                    rect.x + SWATCH_INSET,
                    rect.y + SWATCH_INSET,
                    side,
                    side,
                    *swatch,
                );
            }
            let label_rect = ViewRect {
                x: rect.x + SWATCH_INSET + side + SWATCH_MARGIN,
                ..*rect
            };
            let tint = if selected {
                colors.background
            } else {
                colors.text
            };
            self.draw_label(d, material.props().name_fr, &label_rect, scale, tint);
        }
        let tools = [
            (Icon::Paintbrush, !state.erasing, BuildAction::Paint),
            (Icon::Eraser, state.erasing, BuildAction::Erase),
        ];
        for (rect, (icon, highlighted, action)) in layout.tools.iter().zip(tools) {
            if self.icon_button(d, rect, icon, highlighted, scale) {
                actions.push(action);
            }
        }
        if let Some(changed) = self.slider(
            d,
            &layout.brush_slider,
            LABEL_BRUSH,
            state.radius,
            (MIN_RADIUS, MAX_RADIUS),
            scale,
        ) {
            actions.push(BuildAction::SetBrush(changed));
        }
        if let Some(budget) = state.budget {
            let text = format!("Matière : {budget}");
            self.draw_label(d, &text, &layout.explosion_slider, scale, colors.text);
        }
        let header = span(&layout.scenes[0], &layout.scenes[1]);
        let text = format!(
            "{} : {} s",
            crate::hud::player_name(state.player),
            state.seconds_left
        );
        self.draw_label(d, &text, &header, scale, colors.accent);
        let done = span(&layout.controls[0], &layout.controls[2]);
        if self.button(d, bounds(&done), "Terminé") {
            actions.push(BuildAction::Done);
        }
        d.draw_rectangle_lines(done.x, done.y, done.w, done.h, color(colors.accent));
        actions
    }
}

pub struct HostLobbyView<'a> {
    pub code: &'a str,
    pub rows: &'a [(String, bool)],
    pub settings: &'a GameSettings,
    pub can_start: bool,
    pub copied: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HostLobbyAction {
    Setting(SetupAction),
    CopyLink,
    Start,
    Back,
}

pub struct JoinFormView<'a> {
    pub code: &'a mut String,
    pub name: &'a mut String,
    pub editing: &'a mut Option<usize>,
    pub can_join: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JoinFormAction {
    Join,
    Back,
}

pub struct ClientLobbyView<'a> {
    pub connecting: bool,
    pub slow: bool,
    pub rows: &'a [(String, bool)],
}

impl UiResources {
    fn player_rows(
        &self,
        d: &mut impl RaylibDraw,
        screen_width: i32,
        scale: i32,
        mut top: i32,
        rows: &[(String, bool)],
    ) -> i32 {
        let colors = theme();
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        for (name, is_you) in rows {
            let rect = menu_cell(screen_width, scale, top, 1, 0, 1);
            let tint = if *is_you { colors.accent } else { colors.text };
            self.draw_centered(d, name, &rect, scale, tint);
            top += pitch;
        }
        top
    }

    pub fn draw_host_lobby(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: &HostLobbyView,
    ) -> Vec<HostLobbyAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let rows = view.rows.len() as i32 + 17;
        let mut top = (screen.1 - rows * pitch) / 2 + self.begin_row(d, 0, scale);
        let mut actions = Vec::new();
        let title = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, "Héberger", &title, scale, colors.accent);
        top += pitch;
        let label = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, "Code du salon", &label, scale, colors.text);
        top += pitch;
        let code = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, view.code, &code, scale * 2, colors.accent);
        top += 2 * pitch;
        let copy = menu_cell(screen.0, scale, top, 1, 0, 1);
        let copy_label = if view.copied {
            "Lien copié"
        } else {
            "Copier le lien"
        };
        if self.button(d, bounds(&copy), copy_label) {
            actions.push(HostLobbyAction::CopyLink);
        }
        top += pitch;
        let players = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, "Joueurs", &players, scale, colors.text);
        top += pitch;
        top = self.player_rows(d, screen.0, scale, top, view.rows);
        let mut setting_actions = Vec::new();
        top = self.settings_rows(d, screen.0, scale, top, view.settings, &mut setting_actions);
        actions.extend(setting_actions.into_iter().map(HostLobbyAction::Setting));
        let start = menu_cell(screen.0, scale, top, 2, 0, 1);
        let back = menu_cell(screen.0, scale, top, 2, 1, 1);
        if self.menu_button(d, &start, "Lancer la partie", view.can_start, scale) {
            actions.push(HostLobbyAction::Start);
        }
        if self.button(d, bounds(&back), "Retour") {
            actions.push(HostLobbyAction::Back);
        }
        self.end_reveal(d);
        actions
    }

    pub fn draw_join_form(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: JoinFormView,
    ) -> Option<JoinFormAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let mut top = (screen.1 - 7 * pitch) / 2 + self.begin_row(d, 0, scale);
        let title = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, "Rejoindre", &title, scale, colors.accent);
        top += pitch;
        let fields = [("Code ou lien", view.code), ("Votre nom", view.name)];
        for (index, (label, text)) in fields.into_iter().enumerate() {
            let label_rect = menu_cell(screen.0, scale, top, 1, 0, 1);
            self.draw_centered(d, label, &label_rect, scale, colors.text);
            top += pitch;
            let rect = menu_cell(screen.0, scale, top, 1, 0, 1);
            let editing = *view.editing == Some(index);
            if d.gui_text_box(bounds(&rect), text, editing) {
                *view.editing = if editing { None } else { Some(index) };
            }
            top += pitch;
        }
        let join = menu_cell(screen.0, scale, top, 2, 0, 1);
        let back = menu_cell(screen.0, scale, top, 2, 1, 1);
        let mut action = None;
        if self.menu_button(d, &join, "Rejoindre", view.can_join, scale) {
            action = Some(JoinFormAction::Join);
        }
        if self.button(d, bounds(&back), "Retour") {
            action = Some(JoinFormAction::Back);
        }
        self.end_reveal(d);
        action
    }

    pub fn draw_client_lobby(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: &ClientLobbyView,
    ) -> bool {
        let colors = theme();
        self.update_text_size(d, scale);
        let pitch = (MENU_ROW + MENU_GAP) * scale;
        let rows = view.rows.len() as i32 + 5;
        let mut top = (screen.1 - rows * pitch) / 2 + self.begin_row(d, 0, scale);
        let title = menu_cell(screen.0, scale, top, 1, 0, 1);
        self.draw_centered(d, "Rejoindre", &title, scale, colors.accent);
        top += pitch;
        if view.connecting {
            let status = menu_cell(screen.0, scale, top, 1, 0, 1);
            self.draw_centered(d, "Connexion...", &status, scale, colors.text);
            top += pitch;
            if view.slow {
                let hint = menu_cell(screen.0, scale, top, 1, 0, 1);
                self.draw_centered(d, CONNECT_HINT_TEXT, &hint, scale, colors.text_dim);
            }
            top += pitch;
        } else {
            let players = menu_cell(screen.0, scale, top, 1, 0, 1);
            self.draw_centered(d, "Joueurs", &players, scale, colors.text);
            top += pitch;
            top = self.player_rows(d, screen.0, scale, top, view.rows);
            let waiting = menu_cell(screen.0, scale, top, 1, 0, 1);
            self.draw_centered(d, "En attente de l'hôte", &waiting, scale, colors.text_dim);
            top += pitch;
        }
        let back = menu_cell(screen.0, scale, top, 1, 0, 1);
        let clicked = self.button(d, bounds(&back), "Retour");
        self.end_reveal(d);
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_lists_three_largest_non_empty_counts() {
        let mut counts = [0u32; Material::COUNT];
        counts[Material::Empty as usize] = 9000;
        counts[Material::Sand as usize] = 50;
        counts[Material::Water as usize] = 70;
        counts[Material::Oil as usize] = 10;
        counts[Material::Rock as usize] = 5;
        let lines = overlay_lines(59.6, 1.234, 7, &counts);
        assert_eq!(lines[0], "Images/s : 60");
        assert_eq!(lines[1], "Simulation : 1.23 ms");
        assert_eq!(lines[2], "Chunks actifs : 7");
        assert_eq!(lines.len(), 6);
        assert_eq!(
            lines[3],
            format!("{} : 70", Material::Water.props().name_fr)
        );
        assert_eq!(lines[4], format!("{} : 50", Material::Sand.props().name_fr));
        assert_eq!(lines[5], format!("{} : 10", Material::Oil.props().name_fr));
    }
}

pub fn performance_hint<'a>(view: &SettingsView<'a>) -> Option<&'a str> {
    let choices = options(view.web);
    let hovered = (0..view.layout.visible_rows).find(|index| {
        let rects = view.layout.option_rects(*index);
        let row = ViewRect {
            w: rects.right.x + rects.right.w - rects.label.x,
            ..rects.label
        };
        row.contains(view.mouse)
    })?;
    choices
        .get(view.first_row + hovered)
        .map(|option| option.help())
}

pub fn touch_hint<'a>(view: &SettingsView<'a>) -> Option<&'static str> {
    let hovered = (0..view.layout.visible_rows.min(TOUCH_OPTIONS.len())).find(|index| {
        let rects = view.layout.option_rects(*index);
        let row = ViewRect {
            w: rects.right.x + rects.right.w - rects.label.x,
            ..rects.label
        };
        row.contains(view.mouse)
    })?;
    TOUCH_OPTIONS.get(hovered).map(|option| option.help())
}

pub struct SettingsView<'a> {
    pub layout: &'a SettingsLayout,
    pub tab: SettingsTab,
    pub bindings: &'a Bindings,
    pub key_names: &'a KeyNames,
    pub pad: &'a PadBindings,
    pub pad_connected: bool,
    pub capture: Option<(Action, usize)>,
    pub first_row: usize,
    pub notice: Option<&'a str>,
    pub mouse: (f32, f32),
    pub right_pressed: bool,
    pub graphics: &'a GraphicsSettings,
    pub touch: &'a TouchSettings,
    pub web: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsAction {
    Tab(SettingsTab),
    Capture(Action, usize),
    Clear(Action, usize),
    ChoosePreset(Preset),
    StepOption(GraphicsOption, i32),
    StepTouch(TouchOption, i32),
    Defaults,
    Back,
}

fn shifted(rect: &ViewRect, dy: i32) -> ViewRect {
    ViewRect {
        y: rect.y + dy,
        ..*rect
    }
}

impl UiResources {
    pub fn draw_settings(
        &mut self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
    ) -> Vec<SettingsAction> {
        self.update_text_size(d, scale);
        let colors = theme();
        let layout = view.layout;
        let mut actions = Vec::new();
        let title_rise = self.begin_row(d, 0, scale);
        let title = shifted(&layout.title, title_rise);
        self.draw_centered(d, "Réglages", &title, scale * 2, colors.accent);
        let rise = self.begin_row(d, 1, scale);
        for (tab, rect) in SETTINGS_TABS.iter().zip(&layout.tabs) {
            let mut active = *tab == view.tab;
            if self.toggled(d, bounds(&shifted(rect, rise)), tab.label(), &mut active) {
                actions.push(SettingsAction::Tab(*tab));
            }
        }
        match view.tab {
            SettingsTab::Controls | SettingsTab::Gamepad => {
                self.draw_controls_rows(d, scale, view, rise, &mut actions)
            }
            SettingsTab::Performance => {
                self.draw_performance_rows(d, scale, view, rise, &mut actions)
            }
            SettingsTab::Touch => self.draw_touch_rows(d, scale, view, rise, &mut actions),
        }
        let hint = match view.tab {
            SettingsTab::Controls => None,
            SettingsTab::Gamepad if view.pad_connected => Some(STICK_HINT),
            SettingsTab::Gamepad => Some(NO_PAD_HINT),
            SettingsTab::Performance => performance_hint(view),
            SettingsTab::Touch => touch_hint(view),
        };
        let capture_text = if view.tab == SettingsTab::Gamepad {
            "Appuyez sur un bouton (Options annule)"
        } else {
            "Appuyez sur une touche"
        };
        let status = match (view.capture, view.notice, hint) {
            (Some(_), _, _) => Some((capture_text, colors.accent)),
            (None, Some(text), _) => Some((text, colors.text_dim)),
            (None, None, Some(text)) => Some((text, colors.text_dim)),
            (None, None, None) => None,
        };
        if let Some((text, tint)) = status {
            self.draw_centered(d, text, &shifted(&layout.notice, rise), scale, tint);
        }
        if self.button(d, bounds(&shifted(&layout.defaults, rise)), "Par défaut") {
            actions.push(SettingsAction::Defaults);
        }
        if self.button(d, bounds(&shifted(&layout.back, rise)), "Retour") {
            actions.push(SettingsAction::Back);
        }
        self.end_reveal(d);
        actions
    }

    fn draw_touch_rows(
        &self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
        rise: i32,
        actions: &mut Vec<SettingsAction>,
    ) {
        let colors = theme();
        for (visible_index, option) in TOUCH_OPTIONS
            .iter()
            .enumerate()
            .take(view.layout.visible_rows)
        {
            let rects = view.layout.option_rects(visible_index);
            let label = shifted(&rects.label, rise);
            let text_y = label.y + (label.h - self.text_size(scale)) / 2;
            self.draw_text(
                d,
                option.label(),
                (label.x + 2 * scale, text_y),
                scale,
                colors.text,
            );
            let left = shifted(&rects.left, rise);
            let value = shifted(&rects.value, rise);
            let right = shifted(&rects.right, rise);
            if self.icon_button(d, &left, Icon::ChevronLeft, false, scale) {
                actions.push(SettingsAction::StepTouch(*option, -1));
            }
            if d.gui_button(bounds(&value), view.touch.value_label(*option)) {
                actions.push(SettingsAction::StepTouch(*option, 1));
            }
            if self.icon_button(d, &right, Icon::ChevronRight, false, scale) {
                actions.push(SettingsAction::StepTouch(*option, 1));
            }
        }
    }

    fn draw_performance_rows(
        &self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
        rise: i32,
        actions: &mut Vec<SettingsAction>,
    ) {
        let colors = theme();
        let layout = view.layout;
        for (preset, rect) in PRESETS.iter().zip(&layout.presets) {
            let mut active = *preset == view.graphics.preset;
            if self.toggled(d, bounds(&shifted(rect, rise)), preset.label(), &mut active) {
                actions.push(SettingsAction::ChoosePreset(*preset));
            }
        }
        let choices = options(view.web);
        let rows = choices
            .iter()
            .skip(view.first_row)
            .take(layout.visible_rows);
        for (visible_index, option) in rows.enumerate() {
            let rects = layout.option_rects(visible_index);
            let label = shifted(&rects.label, rise);
            let text_y = label.y + (label.h - self.text_size(scale)) / 2;
            self.draw_text(
                d,
                option.label(),
                (label.x + 2 * scale, text_y),
                scale,
                colors.text,
            );
            let left = shifted(&rects.left, rise);
            let value = shifted(&rects.value, rise);
            let right = shifted(&rects.right, rise);
            if self.icon_button(d, &left, Icon::ChevronLeft, false, scale) {
                actions.push(SettingsAction::StepOption(*option, -1));
            }
            let text = view.graphics.value_label(*option);
            if self.button(d, bounds(&value), &text) {
                actions.push(SettingsAction::StepOption(*option, 1));
            }
            if self.icon_button(d, &right, Icon::ChevronRight, false, scale) {
                actions.push(SettingsAction::StepOption(*option, 1));
            }
        }
        if choices.len() > layout.visible_rows {
            let bar = &shifted(&layout.bar, rise);
            d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, self.tint(colors.button));
            let thumb = thumb_rect(bar, view.first_row, choices.len(), layout.visible_rows);
            d.draw_rectangle(thumb.x, thumb.y, thumb.w, thumb.h, self.tint(colors.accent));
        }
    }

    fn draw_controls_rows(
        &self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
        rise: i32,
        actions: &mut Vec<SettingsAction>,
    ) {
        let colors = theme();
        let layout = view.layout;
        let total = ALL_ACTIONS.len();
        let rows = ALL_ACTIONS
            .iter()
            .skip(view.first_row)
            .take(layout.visible_rows);
        for (visible_index, action) in rows.enumerate() {
            let (label, buttons) = layout.row_rects(visible_index);
            let label = shifted(&label, rise);
            let text_y = label.y + (label.h - self.text_size(scale)) / 2;
            self.draw_text(
                d,
                action.label(),
                (label.x + 2 * scale, text_y),
                scale,
                colors.text,
            );
            for (slot, rect) in buttons.iter().map(|rect| shifted(rect, rise)).enumerate() {
                let rect = &rect;
                let capturing = view.capture == Some((*action, slot));
                let text = if capturing {
                    "...".to_string()
                } else {
                    match view.tab {
                        SettingsTab::Gamepad => view.pad.slot_label(*action, slot),
                        _ => view.bindings.slot(*action, slot).label_in(view.key_names),
                    }
                };
                if capturing {
                    d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, self.tint(colors.accent));
                    self.draw_centered(d, &text, rect, scale, colors.background);
                } else if self.button(d, bounds(rect), &text) {
                    actions.push(SettingsAction::Capture(*action, slot));
                }
                if view.right_pressed && rect.contains(view.mouse) {
                    actions.push(SettingsAction::Clear(*action, slot));
                }
            }
        }
        if total > layout.visible_rows {
            let bar = &shifted(&layout.bar, rise);
            d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, self.tint(colors.button));
            let thumb = thumb_rect(bar, view.first_row, total, layout.visible_rows);
            d.draw_rectangle(thumb.x, thumb.y, thumb.w, thumb.h, self.tint(colors.accent));
        }
    }
}
