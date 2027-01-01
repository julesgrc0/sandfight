use crate::bindings::{ALL_ACTIONS, Action, Bindings};
use crate::brief_tap::BriefTap;
use crate::brush::{MAX_RADIUS, MIN_RADIUS};
use crate::compact_plan::{screen_title_scale, screen_titles};
use crate::fit::{FittedText, fit_text};
use crate::gamepad::{NO_PAD_HINT, PadBindings, STICK_HINT};
use crate::general_settings::{GENERAL_OPTIONS, GeneralOption, value_room};
use crate::gfx::{color, faded};
use crate::graphics::{GraphicsOption, PRESETS, Preset, options};
use crate::key_names::KeyNames;
use crate::layout::{
    Insets, Layout, PAD, Rect as ViewRect, SWATCH_INSET, fitted_material_label,
    material_label_rect, safe_area,
};
use crate::list_scroll::thumb_rect;
use crate::menu_plan::{
    Item, MenuMetrics, MenuPlan, card_within, client_items, join_code_row, join_items, named_items,
    noted_items, result_items, titled_items,
};
use crate::nav::{Dir, NavInput, NavState, ScrollWindow, Zone};
use crate::online::{CONNECT_HINT_TEXT, NEARBY_HINT_TEXT};
use crate::reveal::Reveal;
use crate::settings::Settings;
use crate::settings_screen::{SETTINGS_TABS, SettingsLayout, SettingsTab, cycle_preset};
use crate::setup::{
    LocalSetup, MISSING_CODE_HINT, RULE_FIELDS, SetupAction, SetupTab, WAITING_PLAYER_HINT,
};
use crate::setup_layout::{FieldList, client_names};
use crate::sprite_atlas::{Sprite, SpriteAtlas};
use crate::stats::{FrameBars, HISTORY};
use crate::theme::{raygui_color, theme};
use crate::touch::TouchPoint;
use crate::widget_style::{
    ButtonLook, Emphasis, SHADOW, WidgetState, border, button_look, card_shadow, handle_position,
};
use crate::zoom_sensitivity::{ZoomSensitivity, knob_side, slider_parts};
use raylib::prelude::*;
use sf_assets::{Catalog, Icon, IconSet, Rgba, RgbaImage, SpriteId, Team};
use sf_game::TerrainMode;
use sf_lang::{fill, tr};
use sf_profile::Name;
use sf_sim::{Material, World, cell_rgba};
use std::cell::{Cell, RefCell};

mod lesson;
#[cfg(not(target_os = "emscripten"))]
mod nearby;
mod setup;
mod skins;
mod skyline;
mod tutorial;

const BAR_HEIGHT: i32 = 24;
const TIMELY_BAR: u32 = 0x338ced;
const LATE_BAR: u32 = 0xdc3c3d;

pub use lesson::{BarAction, BarView};
#[cfg(not(target_os = "emscripten"))]
pub use nearby::{NearbyListAction, NearbyListView};
pub use setup::{LobbyView, SetupView};
use skins::SeatRow;
pub use skins::{SkinAction, SkinView};
pub use skyline::SkylineGuides;
pub use tutorial::{MarkView, PanelPress, PanelView, TutorialAction, TutorialDrawn, TutorialView};

const SLIDER_GAP: i32 = 2;
const TITLE_ICON: i32 = 16;
const TITLE_ICON_GAP: i32 = 8;
const FOCUS_THICKNESS: f32 = 2.0;
const TOP_COUNTS: usize = 3;
const LABEL_BRUSH: &str = "Pinceau";
const LABEL_EXPLOSION: &str = "Explosion";
const WIDEST_VALUE: &str = "88";

pub struct UiResources {
    font: Font,
    icons: Vec<Sprite>,
    swatches: Vec<(Material, Color)>,
    samples: Vec<(Material, Sprite)>,
    styled_scale: i32,
    coarse: bool,
    reveal: Reveal,
    insets: Insets,
    alpha: Cell<f32>,
    nav: RefCell<NavState>,
    pointer: Cell<(f32, f32, bool)>,
    tap: BriefTap,
    dense: Cell<bool>,
    inert: Cell<bool>,
    stars: [Sprite; 2],
    arrow: (Sprite, [Sprite; 4]),
    clip: Cell<Option<ViewRect>>,
    focused_at: Cell<Option<ViewRect>>,
}

const NATIVE_FIELD_INSET: i32 = 8;

fn fitting_tail(text: &str, fits: impl Fn(&str) -> bool) -> &str {
    text.char_indices()
        .map(|(start, _)| &text[start..])
        .find(|tail| fits(tail))
        .unwrap_or_default()
}

fn bounds(rect: &ViewRect) -> Rectangle {
    Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

pub(crate) fn paint_button_body(
    d: &mut impl RaylibDraw,
    rect: &ViewRect,
    look: &ButtonLook,
    scale: i32,
    alpha: f32,
) -> ViewRect {
    let tint = |rgba| color(faded(rgba, alpha));
    let edge = border(scale);
    if look.shadow > 0 {
        d.draw_rectangle(
            rect.x + look.shadow,
            rect.y + look.shadow,
            rect.w,
            rect.h,
            tint(SHADOW),
        );
    }
    let body = ViewRect {
        x: rect.x + look.offset,
        y: rect.y + look.offset,
        ..*rect
    };
    d.draw_rectangle(body.x, body.y, body.w, body.h, tint(look.border));
    d.draw_rectangle(
        body.x + edge,
        body.y + edge,
        (body.w - 2 * edge).max(0),
        (body.h - 2 * edge).max(0),
        tint(look.fill),
    );
    body
}

pub(crate) fn paint_card(d: &mut impl RaylibDraw, rect: &ViewRect, scale: i32, alpha: f32) {
    let colors = theme();
    let tint = |rgba| color(faded(rgba, alpha));
    let edge = border(scale);
    let shadow = card_shadow(scale);
    d.draw_rectangle(
        rect.x + shadow,
        rect.y + shadow,
        rect.w,
        rect.h,
        tint(SHADOW),
    );
    d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, tint(colors.button_hover));
    d.draw_rectangle(
        rect.x + edge,
        rect.y + edge,
        (rect.w - 2 * edge).max(0),
        (rect.h - 2 * edge).max(0),
        tint(colors.panel),
    );
}

fn material_swatch(material: Material) -> Color {
    let mut world = World::new(1, 1, 0);
    world.place(0, 0, material);
    let [r, g, b, a] = cell_rgba(world.get(0, 0));
    Color::new(r, g, b, a)
}

const SAMPLE_SIDE: u32 = 12;

fn sample_image(element: Material) -> RgbaImage {
    let shades = element
        .props()
        .colors
        .map(|[r, g, b, a]| Rgba { r, g, b, a });
    let edge = shades
        .into_iter()
        .min_by_key(|shade| shade.luma())
        .unwrap_or(shades[0]);
    let mut image = RgbaImage::new(SAMPLE_SIDE, SAMPLE_SIDE);
    for y in 0..SAMPLE_SIDE {
        for x in 0..SAMPLE_SIDE {
            let border = x == 0 || y == 0 || x == SAMPLE_SIDE - 1 || y == SAMPLE_SIDE - 1;
            let shade = shades[(sf_core::hash32(x, y, element as u32) % 4) as usize];
            image.set(x, y, if border { edge } else { shade });
        }
    }
    image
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
    let clear = 0;
    let transparent = [
        GuiControlProperty::BASE_COLOR_NORMAL,
        GuiControlProperty::BASE_COLOR_FOCUSED,
        GuiControlProperty::BASE_COLOR_PRESSED,
        GuiControlProperty::BORDER_COLOR_NORMAL,
        GuiControlProperty::BORDER_COLOR_FOCUSED,
        GuiControlProperty::BORDER_COLOR_PRESSED,
        GuiControlProperty::TEXT_COLOR_NORMAL,
        GuiControlProperty::TEXT_COLOR_FOCUSED,
        GuiControlProperty::TEXT_COLOR_PRESSED,
    ];
    for control in [GuiControl::BUTTON, GuiControl::TOGGLE, GuiControl::SLIDER] {
        for property in transparent {
            rl.gui_set_style(control, property, clear);
        }
    }
    let field = [
        (GuiControlProperty::BASE_COLOR_NORMAL, colors.background),
        (GuiControlProperty::BASE_COLOR_FOCUSED, colors.background),
        (GuiControlProperty::BASE_COLOR_PRESSED, colors.background),
        (GuiControlProperty::BORDER_COLOR_NORMAL, colors.text_dim),
        (GuiControlProperty::BORDER_COLOR_FOCUSED, colors.accent),
        (GuiControlProperty::BORDER_COLOR_PRESSED, colors.accent),
        (GuiControlProperty::TEXT_COLOR_NORMAL, colors.text),
        (GuiControlProperty::TEXT_COLOR_FOCUSED, colors.text),
        (GuiControlProperty::TEXT_COLOR_PRESSED, colors.text),
    ];
    for (property, value) in field {
        rl.gui_set_style(GuiControl::TEXTBOX, property, raygui_color(value));
    }
}

pub fn overlay_lines(
    fps: f32,
    sim_ms: f32,
    chunks: usize,
    counts: &[u32; Material::COUNT],
) -> Vec<String> {
    let mut lines = vec![
        fill(tr("Images/s : {0}"), &[&format_args!("{fps:.0}")]),
        fill(tr("Simulation : {0} ms"), &[&format_args!("{sim_ms:.2}")]),
        fill(tr("Chunks actifs : {0}"), &[&chunks]),
    ];
    let mut present: Vec<(Material, u32)> = Material::ALL
        .iter()
        .filter(|material| **material != Material::Empty)
        .map(|material| (*material, counts[*material as usize]))
        .filter(|(_, count)| *count > 0)
        .collect();
    sf_core::sort_by_rank(&mut present, |entry| [-i64::from(entry.1), 0, 0, 0]);
    lines.extend(
        present.iter().take(TOP_COUNTS).map(|(material, count)| {
            fill(tr("{0} : {1}"), &[&tr(material.props().name_fr), &count])
        }),
    );
    lines
}

pub(crate) fn load_icons(atlas: &mut SpriteAtlas) -> Vec<Sprite> {
    let white = Rgba::hex(0xffffff);
    let set = IconSet::load();
    Icon::ALL
        .iter()
        .map(|icon| atlas.insert(&set.render(*icon, white)))
        .collect()
}

pub(crate) fn load_samples(atlas: &mut SpriteAtlas) -> Vec<(Material, Sprite)> {
    Material::paintable()
        .map(|element| (element, atlas.insert(&sample_image(element))))
        .collect()
}

fn load_stars(atlas: &mut SpriteAtlas, catalog: &Catalog) -> [Sprite; 2] {
    [0, 1].map(|frame| atlas.insert(&catalog.render(SpriteId::UiStar, frame, Team::Red)))
}

fn load_arrow(atlas: &mut SpriteAtlas, catalog: &Catalog) -> (Sprite, [Sprite; 4]) {
    let disc = atlas.insert(&catalog.render(SpriteId::MarkTarget, 0, Team::Red));
    let mut tip = catalog.render(SpriteId::MarkTargetTip, 0, Team::Red);
    let tips = [(); 4].map(|()| {
        let sprite = atlas.insert(&tip);
        tip = tip.turned();
        sprite
    });
    (disc, tips)
}

impl UiResources {
    pub fn load(rl: &mut RaylibHandle, font: Font, atlas: &mut SpriteAtlas) -> Self {
        apply_style(rl, &font);
        atlas.share_with_shapes();
        let icons = load_icons(atlas);
        let swatches = Material::paintable()
            .map(|material| (material, material_swatch(material)))
            .collect();
        let samples = load_samples(atlas);
        let catalog = Catalog::load();
        let stars = load_stars(atlas, &catalog);
        let arrow = load_arrow(atlas, &catalog);
        Self {
            stars,
            arrow,
            clip: Cell::new(None),
            focused_at: Cell::new(None),
            font,
            icons,
            swatches,
            samples,
            styled_scale: 0,
            coarse: false,
            insets: Insets::default(),
            reveal: Reveal::DONE,
            alpha: Cell::new(1.0),
            nav: RefCell::new(NavState::default()),
            pointer: Cell::new((-1.0, -1.0, false)),
            tap: BriefTap::default(),
            dense: Cell::new(false),
            inert: Cell::new(false),
        }
    }

    pub fn set_insets(&mut self, insets: Insets) {
        self.insets = insets;
    }

    pub fn menu_area(&self, screen: (i32, i32)) -> ViewRect {
        safe_area(screen, self.insets.balanced())
    }

    pub(crate) fn menu_size(&self, screen: (i32, i32)) -> (i32, i32) {
        let area = self.menu_area(screen);
        (area.w, area.h)
    }

    fn menu_plan(&self, screen: (i32, i32), metrics: &MenuMetrics, items: &[Item]) -> MenuPlan {
        MenuPlan::new(self.menu_size(screen), metrics, items).shifted(self.menu_area(screen))
    }

    pub fn set_reveal(&mut self, reveal: Reveal) {
        self.reveal = reveal;
    }

    pub fn begin_nav(&self, input: NavInput) {
        self.nav.borrow_mut().begin_frame(input);
    }

    pub fn watch_scroll(&self, window: ScrollWindow) {
        self.nav.borrow_mut().watch(window);
    }

    pub fn take_nav_scroll(&self) -> Option<Dir> {
        self.nav.borrow_mut().take_scroll()
    }

    pub fn reset_nav(&self) {
        self.nav.borrow_mut().reset();
    }

    pub fn nav_visible(&self) -> bool {
        self.nav.borrow().visible()
    }

    pub fn nav_activating(&self) -> bool {
        self.nav.borrow().activating()
    }

    pub fn nav_focus(&self) -> usize {
        self.nav.borrow().focus()
    }

    pub fn refocus(&self, index: usize) {
        self.nav.borrow_mut().refocus(index);
    }

    pub fn set_pointer(&self, position: (f32, f32), down: bool) {
        self.pointer.set((position.0, position.1, down));
    }

    pub fn observe_taps(&self, downs: &[TouchPoint], live: &[TouchPoint]) {
        self.tap.observe(downs, live);
    }

    fn tapped(&self, rect: &ViewRect) -> bool {
        self.under_clip() && self.tap.take_in(rect)
    }

    fn scale(&self) -> i32 {
        self.styled_scale.max(1)
    }

    fn nav_zone(&self, rect: Rectangle) -> (bool, bool) {
        let zone = Zone {
            x: rect.x,
            y: rect.y,
            w: rect.width,
            h: rect.height,
        };
        self.nav.borrow_mut().claim(zone)
    }

    fn pointer_state(&self, rect: Rectangle) -> WidgetState {
        let (x, y, down) = self.pointer.get();
        let inside =
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;
        match (inside && self.under_clip(), down) {
            (false, _) => WidgetState::Idle,
            (true, false) => WidgetState::Hover,
            (true, true) => WidgetState::Pressed,
        }
    }

    fn under_clip(&self) -> bool {
        let (x, y, _) = self.pointer.get();
        self.clip.get().is_none_or(|clip| clip.contains((x, y)))
    }

    fn look_of(&self, state: WidgetState, emphasis: Emphasis) -> ButtonLook {
        let mut look = button_look(state, emphasis, self.scale(), &theme());
        if self.dense.get() {
            look.shadow = 0;
            look.offset = 0;
        }
        look
    }

    fn paint_box(&self, d: &mut impl RaylibDraw, rect: &ViewRect, look: &ButtonLook) -> ViewRect {
        paint_button_body(d, rect, look, self.scale(), self.alpha.get())
    }

    fn paint_face(
        &self,
        d: &mut impl RaylibDraw,
        body: &ViewRect,
        label: &str,
        icon: Option<Icon>,
        tint: Rgba,
    ) {
        let scale = self.scale();
        if let Some(icon) = icon {
            let side = self.icons[icon as usize].width() * scale;
            let slot = if label.is_empty() {
                *body
            } else {
                ViewRect {
                    x: body.x + 3 * scale,
                    y: body.y,
                    w: side,
                    h: body.h,
                }
            };
            self.draw_icon(d, &slot, icon, tint, scale);
        }
        if !label.is_empty() {
            let mut inset = self.metrics(scale).text_pad() * scale;
            if let Some(icon) = icon {
                inset = inset.max(6 * scale + self.icons[icon as usize].width() * scale);
            }
            let text_area = ViewRect {
                x: body.x + inset,
                w: (body.w - 2 * inset).max(0),
                ..*body
            };
            self.draw_centered(d, label, &text_area, scale, tint);
        }
    }

    fn focus_ring(&self, d: &mut impl RaylibDraw, body: &ViewRect) {
        let thickness = FOCUS_THICKNESS * self.scale() as f32;
        let rect = Rectangle::new(body.x as f32, body.y as f32, body.w as f32, body.h as f32);
        d.draw_rectangle_lines_ex(rect, thickness, self.tint(theme().accent));
    }

    fn focusable_row(&self, d: &mut impl RaylibDraw, rect: &ViewRect) {
        if !self.inert.get() && self.nav_zone(bounds(rect)).0 {
            self.focus_ring(d, rect);
        }
    }

    pub(crate) fn press(
        &self,
        d: &mut impl RaylibDraw,
        rect: Rectangle,
        face: (&str, Option<Icon>),
        emphasis: Emphasis,
        enabled: bool,
    ) -> bool {
        let (clicked, body, tint) = self.pressed_box(d, rect, emphasis, enabled);
        self.paint_face(d, &body, face.0, face.1, tint);
        clicked
    }

    fn pressed_box(
        &self,
        d: &mut impl RaylibDraw,
        rect: Rectangle,
        emphasis: Emphasis,
        enabled: bool,
    ) -> (bool, ViewRect, Rgba) {
        self.shaded_box(d, (rect, rect), emphasis, (enabled, false))
    }

    fn dimmed_box(&self, d: &mut impl RaylibDraw, rect: Rectangle) -> (bool, ViewRect, Rgba) {
        self.shaded_box(d, (rect, rect), Emphasis::Normal, (true, true))
    }

    fn shaded_box(
        &self,
        d: &mut impl RaylibDraw,
        (rect, tap): (Rectangle, Rectangle),
        emphasis: Emphasis,
        (enabled, dimmed): (bool, bool),
    ) -> (bool, ViewRect, Rgba) {
        let view = ViewRect {
            x: rect.x as i32,
            y: rect.y as i32,
            w: rect.width as i32,
            h: rect.height as i32,
        };
        let live = enabled && !self.inert.get();
        let (focused, activated) = if live {
            self.nav_zone(rect)
        } else {
            (false, false)
        };
        let mut state = match (enabled, live) {
            (false, _) => WidgetState::Disabled,
            (true, false) => WidgetState::Idle,
            (true, true) => self.pointer_state(tap),
        };
        if focused && state == WidgetState::Idle {
            state = WidgetState::Hover;
        }
        if dimmed {
            state = WidgetState::Disabled;
        }
        let look = self.look_of(state, emphasis);
        let body = self.paint_box(d, &view, &look);
        let tap_view = ViewRect {
            x: tap.x as i32,
            y: tap.y as i32,
            w: tap.width as i32,
            h: tap.height as i32,
        };
        let clicked =
            live && (d.gui_button(tap, "") && self.under_clip() || self.tapped(&tap_view));
        if focused {
            self.focused_at.set(Some(view));
            self.focus_ring(d, &body);
        }
        (activated || clicked, body, look.text)
    }

    fn button(&self, d: &mut impl RaylibDraw, rect: Rectangle, label: &str) -> bool {
        self.press(d, rect, (label, None), Emphasis::Normal, true)
    }

    fn toggled(
        &self,
        d: &mut impl RaylibDraw,
        rect: Rectangle,
        label: &str,
        active: &mut bool,
    ) -> bool {
        let before = *active;
        let view = ViewRect {
            x: rect.x as i32,
            y: rect.y as i32,
            w: rect.width as i32,
            h: rect.height as i32,
        };
        let inert = self.inert.get();
        let (focused, activated) = if inert {
            (false, false)
        } else {
            self.nav_zone(rect)
        };
        let mut state = if inert {
            WidgetState::Idle
        } else {
            self.pointer_state(rect)
        };
        if focused && state == WidgetState::Idle {
            state = WidgetState::Hover;
        }
        let emphasis = if before {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        let look = self.look_of(state, emphasis);
        let body = self.paint_box(d, &view, &look);
        self.paint_face(d, &body, label, None, look.text);
        if !inert {
            d.gui_toggle(rect, "", active);
            if self.tapped(&view) {
                *active = !before;
            }
        }
        if focused {
            self.focus_ring(d, &body);
        }
        if activated {
            *active = !before;
        }
        *active != before
    }

    pub fn set_coarse(&mut self, coarse: bool) {
        self.coarse = coarse;
    }

    fn metrics(&self, scale: i32) -> MenuMetrics {
        MenuMetrics {
            scale,
            coarse: self.coarse,
        }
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

    pub(crate) fn title_size(&self, area: (i32, i32), scale: i32) -> i32 {
        let titles = screen_titles();
        let widest = |texts: &[String]| {
            let widths = texts.iter().map(|title| self.text_width(title, 1));
            widths.max().unwrap_or(0)
        };
        let (bar, menu) = (widest(&titles.bar), widest(&titles.menu));
        screen_title_scale(area, self.metrics(scale), bar, menu)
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
        let _text = sf_profile::span(Name::Text);
        d.draw_text_ex(
            &self.font,
            text,
            Vector2::new(position.0 as f32, position.1 as f32),
            self.text_size(scale) as f32,
            0.0,
            self.tint(tint),
        );
    }

    pub(crate) fn text_width_sized(&self, text: &str, size: f32) -> f32 {
        self.font.measure_text(text, size, 0.0).x
    }

    pub(crate) fn draw_text_sized(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        position: (f32, f32),
        size: f32,
        tint: Rgba,
    ) {
        let _text = sf_profile::span(Name::Text);
        d.draw_text_ex(
            &self.font,
            text,
            Vector2::new(position.0.round(), position.1.round()),
            size,
            0.0,
            self.tint(tint),
        );
    }

    pub(crate) fn draw_glyph_sized(
        &self,
        d: &mut impl RaylibDraw,
        center: (f32, f32),
        side: f32,
        icon: Icon,
        tint: Rgba,
    ) {
        let sprite = &self.icons[icon as usize];
        let scale = side / sprite.width() as f32;
        let position = Vector2::new(
            (center.0 - side / 2.0).round(),
            (center.1 - sprite.height() as f32 * scale / 2.0).round(),
        );
        sprite.draw_scaled(d, position, scale, self.tint(tint));
    }

    pub(crate) fn fit_label<'a>(
        &self,
        text: &'a str,
        max_width: i32,
        scale: i32,
    ) -> FittedText<'a> {
        fit_text(text, max_width, 2, |part| self.text_width(part, scale))
    }

    fn fit_in<'a>(&self, text: &'a str, rect: &ViewRect, scale: i32) -> FittedText<'a> {
        if rect.h >= 2 * self.text_size(scale) + 2 * scale {
            self.fit_label(text, rect.w, scale)
        } else {
            fit_text(text, rect.w, 1, |part| self.text_width(part, scale))
        }
    }

    pub(crate) fn draw_label(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let fitted = self.fit_in(text, rect, scale);
        let size = self.text_size(scale);
        let top = rect.y + (rect.h - size * fitted.line_count() as i32) / 2;
        for (index, line) in fitted.lines().enumerate() {
            self.draw_text(d, line, (rect.x, top + index as i32 * size), scale, tint);
        }
    }

    pub(crate) fn icon_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        icon: Icon,
        highlighted: bool,
        _scale: i32,
    ) -> bool {
        let emphasis = if highlighted {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        self.press(d, bounds(rect), ("", Some(icon)), emphasis, true)
    }

    pub(crate) fn icon_button_within(
        &self,
        d: &mut impl RaylibDraw,
        face: &ViewRect,
        tap: &ViewRect,
        icon: Icon,
    ) -> bool {
        let rects = (bounds(face), bounds(tap));
        let (clicked, body, tint) = self.shaded_box(d, rects, Emphasis::Normal, (true, false));
        self.paint_face(d, &body, "", Some(icon), tint);
        clicked
    }

    pub(crate) fn draw_glyph(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        icon: Icon,
        tint: Rgba,
        scale: i32,
    ) {
        self.draw_icon(d, rect, icon, tint, scale);
    }

    fn draw_icon(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        icon: Icon,
        tint: Rgba,
        scale: i32,
    ) {
        let sprite = &self.icons[icon as usize];
        let position = Vector2::new(
            (rect.x + (rect.w - sprite.width() * scale) / 2) as f32,
            (rect.y + (rect.h - sprite.height() * scale) / 2) as f32,
        );
        sprite.draw_scaled(d, position, scale as f32, self.tint(tint));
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
        let label_width = self.text_width(tr(LABEL_EXPLOSION), scale);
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
        let edge = border(scale);
        d.draw_rectangle(
            bar.x,
            bar.y + (bar.h - edge) / 2,
            bar.w,
            edge,
            self.tint(colors.text_dim),
        );
        let span = (range.1 - range.0).max(1) as f32;
        let fraction = (value - range.0) as f32 / span;
        let side = (bar.h - 2 * edge).max(edge);
        let handle = ViewRect {
            x: handle_position(bar.x, bar.w, side, fraction),
            y: bar.y + (bar.h - side) / 2,
            w: side,
            h: side,
        };
        let state = self.pointer_state(bounds(&bar));
        let look = self.look_of(state, Emphasis::Normal);
        self.paint_box(d, &handle, &look);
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

    pub(crate) fn update_text_size(&mut self, d: &mut impl RaylibDraw, scale: i32) {
        if self.styled_scale != scale {
            d.gui_set_style(
                GuiControl::DEFAULT,
                GuiDefaultProperty::TEXT_SIZE,
                self.text_size(scale),
            );
            d.gui_set_style(
                GuiControl::TEXTBOX,
                GuiControlProperty::BORDER_WIDTH,
                border(scale),
            );
            self.styled_scale = scale;
        }
    }

    pub fn draw_build_floating(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &BuildPanelState,
        locked: bool,
    ) -> Vec<BuildAction> {
        let mut actions = Vec::new();
        let Some(bar) = layout.floating else {
            return actions;
        };
        let colors = theme();
        let scale = layout.scale;
        self.update_text_size(d, scale);
        d.draw_rectangle(
            bar.timer.x,
            bar.timer.y,
            bar.timer.w,
            bar.timer.h,
            self.tint(colors.panel),
        );
        let text = fill(
            tr("{0} : {1} s"),
            &[&crate::hud::player_name(state.player), &state.seconds_left],
        );
        let inner = ViewRect {
            x: bar.timer.x + PAD * scale,
            ..bar.timer
        };
        self.draw_label(d, &text, &inner, scale, colors.accent);
        self.dense.set(true);
        if locked {
            d.gui_lock();
        }
        if self.press(
            d,
            bounds(&bar.done),
            (tr("Terminé"), None),
            Emphasis::Primary,
            true,
        ) {
            actions.push(BuildAction::Done);
        }
        if let Some(rect) = layout.build_pause()
            && self.icon_button(d, &rect, Icon::Pause, false, scale)
        {
            actions.push(BuildAction::Pause);
        }
        d.gui_unlock();
        self.dense.set(false);
        actions
    }

    pub fn draw_panel_chrome(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        locked: bool,
    ) -> bool {
        let colors = theme();
        self.update_text_size(d, layout.scale);
        if let Some(thumb) = layout.scrollbar() {
            d.draw_rectangle(
                thumb.x,
                thumb.y,
                thumb.w,
                thumb.h,
                self.tint(colors.text_dim),
            );
        }
        let Some(fold) = layout.fold else {
            return false;
        };
        let icon = if layout.collapsed {
            Icon::ChevronRight
        } else {
            Icon::ChevronLeft
        };
        self.dense.set(true);
        if locked {
            d.gui_lock();
        }
        let clicked = self.icon_button(d, &fold, icon, layout.collapsed, layout.scale);
        d.gui_unlock();
        self.dense.set(false);
        clicked
    }

    fn draw_side_panel(&self, d: &mut impl RaylibDraw, panel: &ViewRect) {
        let colors = theme();
        let edge = border(self.scale());
        d.draw_rectangle(
            panel.x + panel.w,
            panel.y,
            card_shadow(self.scale()),
            panel.h,
            self.tint(SHADOW),
        );
        d.draw_rectangle(panel.x, panel.y, panel.w, panel.h, self.tint(colors.panel));
        d.draw_rectangle(
            panel.x + panel.w - edge,
            panel.y,
            edge,
            panel.h,
            self.tint(colors.button_hover),
        );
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
            self.overlay_height(lines.len(), scale),
            color(colors.panel),
        );
        for (index, line) in lines.iter().enumerate() {
            let position = (origin.0 + pad, origin.1 + pad + index as i32 * pitch);
            self.draw_text(d, line, position, scale, colors.text);
        }
    }

    pub fn overlay_height(&self, lines: usize, scale: i32) -> i32 {
        lines as i32 * self.text_size(scale) + 4 * scale
    }

    pub fn frame_bars_height(&self, bars: &FrameBars, scale: i32) -> i32 {
        let pad = 2 * scale;
        let graph = BAR_HEIGHT * scale + 2 * pad;
        let note = bars
            .note
            .as_ref()
            .map_or(0, |lines| self.overlay_height(lines.len(), scale));
        graph + note
    }

    pub fn draw_frame_bars(
        &self,
        d: &mut impl RaylibDraw,
        origin: (i32, i32),
        scale: i32,
        bars: &FrameBars,
    ) {
        let colors = theme();
        let pad = 2 * scale;
        let (width, height) = (HISTORY as i32 * scale, BAR_HEIGHT * scale);
        let bottom = origin.1 + pad + height;
        d.draw_rectangle(
            origin.0,
            origin.1,
            width + 2 * pad,
            height + 2 * pad,
            color(colors.panel),
        );
        for (index, bar) in bars.bars.iter().enumerate() {
            let tall = (bar.height * height as f32).round() as i32;
            let tint = if bar.late { LATE_BAR } else { TIMELY_BAR };
            d.draw_rectangle(
                origin.0 + pad + index as i32 * scale,
                bottom - tall,
                scale,
                tall,
                color(Rgba::hex(tint)),
            );
        }
        d.draw_rectangle(
            origin.0 + pad,
            bottom - height / 2,
            width,
            1,
            color(colors.text),
        );
        if let Some(lines) = &bars.note {
            let below = (origin.0, origin.1 + height + 2 * pad);
            self.draw_overlay(d, below, scale, lines);
        }
    }
}

const MENU_TITLE: &str = "Sand Fight";
const TITLE_PLATE_PAD: i32 = 8;

pub(crate) fn title_plate(rect: &ViewRect, text_width: i32, pad: i32) -> ViewRect {
    let width = (text_width + 2 * pad).min(rect.w);
    ViewRect {
        x: rect.x + (rect.w - width) / 2,
        w: width,
        ..*rect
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
        let fitted = self.fit_in(text, rect, scale);
        self.draw_lines(d, &fitted, rect, scale, tint);
    }

    fn draw_lines(
        &self,
        d: &mut impl RaylibDraw,
        fitted: &FittedText,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let size = self.text_size(scale);
        let top = rect.y + (rect.h - size * fitted.line_count() as i32) / 2;
        for (index, line) in fitted.lines().enumerate() {
            let x = rect.x + (rect.w - self.text_width(line, scale)) / 2;
            self.draw_text(d, line, (x, top + index as i32 * size), scale, tint);
        }
    }

    fn draw_hint(&self, d: &mut impl RaylibDraw, text: &str, rect: &ViewRect, scale: i32) {
        let fitted = self.fit_label(text, rect.w, scale);
        self.draw_lines(d, &fitted, rect, scale, theme().text_dim);
    }

    fn menu_button(&self, d: &mut impl RaylibDraw, rect: &ViewRect, button: &MenuButton) -> bool {
        let emphasis = if button.primary {
            Emphasis::Primary
        } else {
            Emphasis::Normal
        };
        self.press(d, bounds(rect), (button.label, button.icon), emphasis, true)
    }

    pub(crate) fn draw_title(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let offset = scale.max(1);
        let shadow = ViewRect {
            x: rect.x + offset,
            y: rect.y + offset,
            ..*rect
        };
        self.draw_centered(d, text, &shadow, scale, SHADOW);
        self.draw_centered(d, text, rect, scale, tint);
    }

    pub(crate) fn draw_title_plate(
        &self,
        d: &mut impl RaylibDraw,
        text: &str,
        rect: &ViewRect,
        scale: i32,
        tint: Rgba,
    ) {
        let width = self.text_width(text, scale);
        let plate = title_plate(rect, width, TITLE_PLATE_PAD * scale);
        self.draw_card(d, &plate);
        self.draw_title(d, text, rect, scale, tint);
    }

    fn draw_legend(&self, d: &mut impl RaylibDraw, text: &str, rect: &ViewRect, scale: i32) {
        self.draw_centered(d, text, rect, scale, theme().accent);
    }

    pub(crate) fn draw_card(&self, d: &mut impl RaylibDraw, rect: &ViewRect) {
        paint_card(d, rect, self.scale(), self.alpha.get());
    }

    fn draw_cards(
        &self,
        d: &mut impl RaylibDraw,
        plan: &MenuPlan,
        metrics: &MenuMetrics,
        screen: (i32, i32),
        rise: i32,
    ) {
        for card in plan.cards(metrics, screen) {
            let lifted = ViewRect {
                y: card.y + rise,
                ..card
            };
            self.draw_card(d, &lifted);
        }
    }

    pub fn draw_buttons(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: &str,
        items: &[MenuButton],
    ) -> Option<usize> {
        self.draw_titled(d, screen, scale, (title, theme().accent), items)
    }

    pub fn draw_titled(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: (&str, Rgba),
        items: &[MenuButton],
    ) -> Option<usize> {
        let heading = (title.0, title.1, None);
        self.draw_headed(d, screen, scale, heading, Subtitle::Nothing, items)
            .0
    }

    pub fn draw_noted_menu(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: &str,
        note: &str,
        items: &[MenuButton],
    ) -> Option<usize> {
        let heading = (title, theme().accent, None);
        self.draw_headed(d, screen, scale, heading, Subtitle::Note(note), items)
            .0
    }

    pub fn draw_named_menu(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: (&str, Icon),
        name: (&mut String, TextEntry),
        items: &[MenuButton],
    ) -> (Option<usize>, ViewRect) {
        let heading = (title.0, theme().accent, Some(title.1));
        let name = Subtitle::Name(name.0, name.1);
        self.draw_headed(d, screen, scale, heading, name, items)
    }

    fn draw_headed(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        title: (&str, Rgba, Option<Icon>),
        subtitle: Subtitle,
        items: &[MenuButton],
    ) -> (Option<usize>, ViewRect) {
        self.update_text_size(d, scale);
        let metrics = self.metrics(scale);
        let rows = match subtitle {
            Subtitle::Nothing => titled_items(items.len()),
            Subtitle::Note(_) => noted_items(items.len()),
            Subtitle::Name(..) => named_items(items.len()),
        };
        let mut plan = self.menu_plan(screen, &metrics, &rows);
        let rise = self.begin_row(d, 0, scale);
        plan.set_rise(rise);
        self.draw_cards(d, &plan, &metrics, screen, rise);
        let title_rect = plan.take().cell(&metrics, 1, 0, 1);
        let size = self.title_size(self.menu_size(screen), scale);
        self.draw_title(d, title.0, &title_rect, size, title.1);
        if let Some(icon) = title.2 {
            let side = TITLE_ICON * size;
            let text = self.text_width(title.0, size);
            let mark = ViewRect {
                x: title_rect.x + (title_rect.w - text) / 2 - side - TITLE_ICON_GAP * scale,
                y: title_rect.y + (title_rect.h - side) / 2,
                w: side,
                h: side,
            };
            self.draw_glyph(d, &mark, icon, title.1, size);
        }
        let mut field = ViewRect::default();
        match subtitle {
            Subtitle::Nothing => {}
            Subtitle::Note(note) => {
                let label = plan.take().cell(&metrics, 1, 0, 1);
                self.draw_centered(d, note, &label, scale, theme().text);
            }
            Subtitle::Name(text, mut entry) => {
                let label = plan.take().cell(&metrics, 1, 0, 1);
                self.draw_centered(d, tr("Votre nom"), &label, scale, theme().text_dim);
                field = plan.take().cell(&metrics, 1, 0, 1);
                self.text_field(d, &field, text, 0, &mut entry, scale);
            }
        }
        let mut clicked = None;
        for (index, button) in items.iter().enumerate() {
            plan.set_rise(self.begin_row(d, index + 1, scale));
            let rect = plan.take().cell(&metrics, 1, 0, 1);
            if self.menu_button(d, &rect, button) {
                clicked = Some(index);
            }
        }
        self.end_reveal(d);
        (clicked, field)
    }

    pub fn draw_menu(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        items: &[MenuButton],
    ) -> Option<usize> {
        self.draw_buttons(d, screen, scale, MENU_TITLE, items)
    }
}

enum Subtitle<'a, 'b> {
    Nothing,
    Note(&'a str),
    Name(&'a mut String, TextEntry<'b>),
}

pub struct MenuButton<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub primary: bool,
}

impl<'a> MenuButton<'a> {
    pub fn new(label: &'a str) -> Self {
        MenuButton {
            label,
            icon: None,
            primary: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildAction {
    Select(Material),
    Paint,
    Erase,
    Reshape,
    Level,
    SetBrush(i32),
    Pause,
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
    pub skyline: bool,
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
        let metrics = self.metrics(scale);
        let mut plan = self.menu_plan(screen, &metrics, &result_items(card.lines.len()));
        let rise = self.begin_row(d, 0, scale);
        plan.set_rise(rise);
        self.draw_cards(d, &plan, &metrics, screen, rise);
        let title_rect = plan.take().cell(&metrics, 1, 0, 1);
        let size = self.title_size(self.menu_size(screen), scale);
        self.draw_title(d, card.title, &title_rect, size, colors.accent);
        let headline_rect = plan.take().cell(&metrics, 1, 0, 1);
        self.draw_title(
            d,
            card.headline.0,
            &headline_rect,
            scale * 2,
            card.headline.1,
        );
        for line in card.lines {
            let rect = plan.take().cell(&metrics, 1, 0, 1);
            self.draw_centered(d, line, &rect, scale, colors.text);
        }
        let rect = plan.take().cell(&metrics, 1, 0, 1);
        let clicked = self.press(
            d,
            bounds(&rect),
            (card.button, None),
            Emphasis::Primary,
            true,
        );
        self.end_reveal(d);
        clicked
    }

    fn draw_brush_tools(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &BuildPanelState,
        materials: &[Material],
    ) -> Vec<BuildAction> {
        let colors = theme();
        let scale = layout.scale;
        let mut actions = Vec::new();
        let side = layout.row * scale - 4;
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
            let label_rect = material_label_rect(rect, side);
            let tint = if selected {
                colors.background
            } else {
                colors.text
            };
            let room = label_rect.w - 2;
            let name = fitted_material_label(*material, room, |text| self.text_width(text, scale));
            self.draw_label(d, name, &label_rect, scale, tint);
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
            tr(LABEL_BRUSH),
            state.radius,
            (MIN_RADIUS, MAX_RADIUS),
            scale,
        ) {
            actions.push(BuildAction::SetBrush(changed));
        }
        if let Some(budget) = state.budget {
            let text = fill(tr("Matière : {0}"), &[&budget]);
            self.draw_label(d, &text, &layout.budget, scale, colors.text);
        }
        actions
    }

    pub fn draw_build_panel(
        &mut self,
        d: &mut impl RaylibDraw,
        layout: &Layout,
        state: &BuildPanelState,
        materials: &[Material],
        locked: bool,
    ) -> Vec<BuildAction> {
        let colors = theme();
        let scale = layout.scale;
        self.update_text_size(d, scale);
        let mut actions = Vec::new();
        if layout.collapsed {
            return actions;
        }
        self.draw_side_panel(d, &layout.panel);
        self.dense.set(true);
        if locked {
            d.gui_lock();
        }
        if state.skyline {
            actions.extend(self.draw_skyline_tools(d, layout));
        } else {
            actions.extend(self.draw_brush_tools(d, layout, state, materials));
        }
        let text = fill(
            tr("{0} : {1} s"),
            &[&crate::hud::player_name(state.player), &state.seconds_left],
        );
        self.draw_label(d, &text, &layout.timer, scale, colors.accent);
        if self.press(
            d,
            bounds(&layout.done),
            (tr("Terminé"), None),
            Emphasis::Primary,
            true,
        ) {
            actions.push(BuildAction::Done);
        }
        if let Some(rect) = layout.build_pause()
            && self.icon_button(d, &rect, Icon::Pause, false, scale)
        {
            actions.push(BuildAction::Pause);
        }
        d.gui_unlock();
        self.dense.set(false);
        actions
    }
}

pub struct TextEntry<'a> {
    pub editing: &'a mut Option<usize>,
    pub native: bool,
    pub native_focus: Option<usize>,
}

pub struct JoinFormView<'a> {
    pub code: &'a mut String,
    pub name: &'a mut String,
    pub editing: &'a mut Option<usize>,
    pub can_join: bool,
    pub native: bool,
    pub native_focus: Option<usize>,
    pub paste: bool,
}

pub struct JoinFormDrawn {
    pub action: Option<JoinFormAction>,
    pub fields: [ViewRect; 2],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JoinFormAction {
    Join,
    Paste,
    Skin,
    Back,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ClientLobbyAction {
    Skin,
    Back,
}

pub struct ClientLobbyView<'a> {
    pub connecting: bool,
    pub slow: bool,
    pub nearby: bool,
    pub rows: &'a [(String, bool)],
    pub first_row: usize,
    pub dragged: bool,
}

impl UiResources {
    pub fn client_name_list(&self, screen: (i32, i32), scale: i32, players: usize) -> FieldList {
        let metrics = self.metrics(scale);
        let plan = self.menu_plan(screen, &metrics, &client_items(players, false));
        client_names(plan, &metrics, players)
    }

    fn player_rows(
        &self,
        d: &mut impl RaylibDraw,
        list: &FieldList,
        view: &ClientLobbyView,
        scale: i32,
    ) {
        let colors = theme();
        for (index, rect) in list.cells(view.first_row) {
            let Some((name, is_you)) = view.rows.get(index) else {
                continue;
            };
            if list.bar.is_some() {
                self.focusable_row(d, &rect);
            }
            let tint = if *is_you { colors.accent } else { colors.text };
            self.draw_centered(d, name, &rect, scale, tint);
        }
        if let Some(bar) = &list.bar {
            self.paint_scroll_bar(d, bar, view.first_row, list.rows.len(), list.visible);
        }
    }

    pub fn draw_join_form(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: JoinFormView,
    ) -> JoinFormDrawn {
        let colors = theme();
        self.update_text_size(d, scale);
        let metrics = self.metrics(scale);
        let mut plan = self.menu_plan(screen, &metrics, &join_items());
        let rise = self.begin_row(d, 0, scale);
        plan.set_rise(rise);
        self.draw_cards(d, &plan, &metrics, screen, rise);
        let title = plan.take().cell(&metrics, 1, 0, 1);
        let size = self.title_size(self.menu_size(screen), scale);
        self.draw_title(d, tr("Rejoindre"), &title, size, colors.accent);
        let fields = [
            (tr("Code ou lien"), view.code),
            (tr("Votre nom"), view.name),
        ];
        let mut field_rects = [ViewRect::default(); 2];
        let mut action = None;
        for (index, (label, text)) in fields.into_iter().enumerate() {
            let label_rect = plan.take().cell(&metrics, 1, 0, 1);
            self.draw_centered(d, label, &label_rect, scale, colors.text_dim);
            let slot = plan.take();
            let mut rect = slot.cell(&metrics, 1, 0, 1);
            if index == 0 && view.paste {
                let (field, paste) = join_code_row(&slot, &metrics);
                rect = field;
                let paste_button = MenuButton::new(tr("Coller")).icon(Icon::Copy);
                if self.menu_button(d, &paste, &paste_button) {
                    action = Some(JoinFormAction::Paste);
                }
            }
            field_rects[index] = rect;
            let mut entry = TextEntry {
                editing: &mut *view.editing,
                native: view.native,
                native_focus: view.native_focus,
            };
            self.text_field(d, &rect, text, index, &mut entry, scale);
        }
        let skin = plan.take().cell(&metrics, 1, 0, 1);
        let skin_button = MenuButton::new(tr("Apparence")).icon(Icon::Shirt);
        if self.menu_button(d, &skin, &skin_button) {
            action = Some(JoinFormAction::Skin);
        }
        let slot = plan.take();
        let join = slot.cell(&metrics, 2, 0, 1);
        let back = slot.cell(&metrics, 2, 1, 1);
        let join_button = MenuButton::new(tr("Rejoindre")).primary();
        if !view.can_join {
            self.draw_hint(d, tr(MISSING_CODE_HINT), &join, scale);
        } else if self.menu_button(d, &join, &join_button) {
            action = Some(JoinFormAction::Join);
        }
        if self.button(d, bounds(&back), tr("Retour")) {
            action = Some(JoinFormAction::Back);
        }
        self.end_reveal(d);
        JoinFormDrawn {
            action,
            fields: field_rects,
        }
    }

    fn text_field(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        text: &mut String,
        index: usize,
        entry: &mut TextEntry,
        scale: i32,
    ) {
        if entry.native {
            let focused = entry.native_focus == Some(index);
            self.draw_native_field(d, rect, text, focused, scale);
            return;
        }
        let editing = *entry.editing == Some(index);
        if d.gui_text_box(bounds(rect), text, editing) {
            *entry.editing = if editing { None } else { Some(index) };
        }
    }

    fn draw_native_field(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        text: &str,
        focused: bool,
        scale: i32,
    ) {
        let mut shown = if focused {
            let room = rect.w - NATIVE_FIELD_INSET * scale;
            fitting_tail(text, |tail| self.text_width(tail, scale) <= room).to_string()
        } else {
            text.to_string()
        };
        d.gui_text_box(bounds(rect), &mut shown, false);
        if focused {
            let tint = color(theme().accent);
            d.draw_rectangle_lines_ex(bounds(rect), border(scale) as f32, tint);
        }
    }

    pub fn draw_client_lobby(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: &ClientLobbyView,
    ) -> Option<ClientLobbyAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let metrics = self.metrics(scale);
        let items = client_items(view.rows.len(), view.connecting);
        let mut plan = self.menu_plan(screen, &metrics, &items);
        let rise = self.begin_row(d, 0, scale);
        plan.set_rise(rise);
        self.draw_cards(d, &plan, &metrics, screen, rise);
        let title = plan.take().cell(&metrics, 1, 0, 1);
        let size = self.title_size(self.menu_size(screen), scale);
        self.draw_title(d, tr("Rejoindre"), &title, size, colors.accent);
        if view.connecting {
            let status = plan.take().cell(&metrics, 1, 0, 1);
            self.draw_centered(d, tr("Connexion..."), &status, scale, colors.text);
            let hint = plan.take().cell(&metrics, 1, 0, 1);
            if view.slow {
                let text = if view.nearby {
                    NEARBY_HINT_TEXT
                } else {
                    CONNECT_HINT_TEXT
                };
                self.draw_centered(d, tr(text), &hint, scale, colors.text_dim);
            }
        } else {
            let players = plan.take().cell(&metrics, 1, 0, 1);
            self.draw_centered(d, tr("Joueurs"), &players, scale, colors.text);
            let list = self
                .client_name_list(screen, scale, view.rows.len())
                .shifted(0, rise);
            self.inert.set(view.dragged);
            self.player_rows(d, &list, view, scale);
            for _ in 0..list.visible {
                plan.take();
            }
            let waiting = plan.take().cell(&metrics, 1, 0, 1);
            self.draw_centered(
                d,
                tr("En attente de l'hôte"),
                &waiting,
                scale,
                colors.text_dim,
            );
        }
        let skin = plan.take().cell(&metrics, 1, 0, 1);
        let skin_button = MenuButton::new(tr("Apparence")).icon(Icon::Shirt);
        let mut action = None;
        if self.menu_button(d, &skin, &skin_button) {
            action = Some(ClientLobbyAction::Skin);
        }
        let back = plan.take().cell(&metrics, 1, 0, 1);
        if self.button(d, bounds(&back), tr("Retour")) {
            action = Some(ClientLobbyAction::Back);
        }
        self.inert.set(false);
        self.end_reveal(d);
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_focused_value_shows_its_end() {
        let fits = |text: &str| text.chars().count() <= 3;
        assert_eq!(fitting_tail("été sable", fits), "ble");
        assert_eq!(fitting_tail("lo", fits), "lo");
        assert_eq!(fitting_tail("", fits), "");
    }

    #[test]
    fn title_plate_wraps_the_text_inside_its_row() {
        let row = ViewRect {
            x: 10,
            y: 20,
            w: 200,
            h: 22,
        };
        let plate = title_plate(&row, 80, 8);
        assert_eq!((plate.x, plate.w, plate.y, plate.h), (62, 96, 20, 22));
        let narrow = title_plate(&row, 300, 8);
        assert_eq!((narrow.x, narrow.w), (10, 200));
    }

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

pub fn option_hint<'a>(view: &SettingsView<'a>) -> Option<&'static str> {
    let hovered = (0..view.layout.visible_rows).find(|index| {
        let rects = view.layout.option_rects(*index);
        let row = ViewRect {
            w: rects.right.x + rects.right.w - rects.label.x,
            ..rects.label
        };
        row.contains(view.mouse)
    })?;
    let index = view.first_row + hovered;
    match view.tab {
        SettingsTab::General => GENERAL_OPTIONS.get(index).map(|option| tr(option.help())),
        SettingsTab::Graphics => options(view.web).get(index).map(|option| tr(option.help())),
        SettingsTab::Keyboard | SettingsTab::Gamepad => None,
    }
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
    pub settings: &'a Settings,
    pub web: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsAction {
    Tab(SettingsTab),
    Capture(Action, usize),
    Clear(Action, usize),
    ChoosePreset(Preset),
    StepOption(GraphicsOption, i32),
    StepGeneral(GeneralOption, i32),
    SetZoomSensitivity(ZoomSensitivity),
    Defaults,
    Back,
}

struct OptionRow<'a> {
    visible_index: usize,
    label: &'a str,
    value: &'a str,
    room: Option<i32>,
    slider: Option<ZoomSensitivity>,
    previous: SettingsAction,
    next: SettingsAction,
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
        screen: (i32, i32),
        scale: i32,
        view: &SettingsView,
    ) -> Vec<SettingsAction> {
        self.update_text_size(d, scale);
        let colors = theme();
        let layout = view.layout;
        let mut actions = Vec::new();
        let compact = layout.compact;
        let hint = match view.tab {
            _ if compact => None,
            SettingsTab::Keyboard => None,
            SettingsTab::Gamepad if view.pad_connected => Some(tr(STICK_HINT)),
            SettingsTab::Gamepad => Some(tr(NO_PAD_HINT)),
            SettingsTab::Graphics | SettingsTab::General => option_hint(view),
        };
        let capture_text = match (view.tab == SettingsTab::Gamepad, compact) {
            (true, true) => tr("Appuyez sur un bouton"),
            (true, false) => tr("Appuyez sur un bouton (Options annule)"),
            (false, _) => tr("Appuyez sur une touche"),
        };
        let status = match (view.capture, view.notice, hint) {
            (Some(_), _, _) => Some((capture_text, colors.accent)),
            (None, Some(text), _) => Some((text, colors.text_dim)),
            (None, None, Some(text)) => Some((text, colors.text_dim)),
            (None, None, None) => None,
        };
        let title_rise = self.begin_row(d, 0, scale);
        if compact {
            let back = MenuButton::new(tr("Retour")).icon(Icon::ArrowLeft);
            if self.menu_button(d, &shifted(&layout.back, title_rise), &back) {
                actions.push(SettingsAction::Back);
            }
            let title = shifted(&layout.title, title_rise);
            match status {
                Some((text, tint)) => self.draw_centered(d, text, &title, scale, tint),
                None => {
                    let size = self.title_size(self.menu_size(screen), scale);
                    self.draw_title(d, tr("Réglages"), &title, size, colors.accent);
                }
            }
            let defaults = MenuButton::new(tr("Par défaut"));
            if self.menu_button(d, &shifted(&layout.defaults, title_rise), &defaults) {
                actions.push(SettingsAction::Defaults);
            }
        } else {
            let card = card_within(
                layout.content(),
                &self.metrics(scale),
                self.menu_area(screen),
            );
            self.draw_card(d, &shifted(&card, title_rise));
            let title = shifted(&layout.title, title_rise);
            let size = self.title_size(self.menu_size(screen), scale);
            self.draw_title(d, tr("Réglages"), &title, size, colors.accent);
        }
        let rise = self.begin_row(d, 1, scale);
        for (tab, rect) in SETTINGS_TABS
            .iter()
            .zip(&layout.tabs)
            .filter(|(_, rect)| rect.w > 0)
        {
            let mut active = *tab == view.tab;
            if self.toggled(
                d,
                bounds(&shifted(rect, rise)),
                tr(tab.label()),
                &mut active,
            ) {
                actions.push(SettingsAction::Tab(*tab));
            }
        }
        match view.tab {
            SettingsTab::Keyboard | SettingsTab::Gamepad => {
                self.draw_controls_rows(d, scale, view, rise, &mut actions)
            }
            SettingsTab::Graphics => self.draw_graphics_rows(d, scale, view, rise, &mut actions),
            SettingsTab::General => self.draw_general_rows(d, scale, view, rise, &mut actions),
        }
        if !compact {
            if let Some((text, tint)) = status {
                self.draw_centered(d, text, &shifted(&layout.notice, rise), scale, tint);
            }
            if self.button(
                d,
                bounds(&shifted(&layout.defaults, rise)),
                tr("Par défaut"),
            ) {
                actions.push(SettingsAction::Defaults);
            }
            if self.button(d, bounds(&shifted(&layout.back, rise)), tr("Retour")) {
                actions.push(SettingsAction::Back);
            }
        }
        self.end_reveal(d);
        actions
    }

    fn value_button(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        label: &str,
        room: i32,
    ) -> bool {
        let (clicked, body, tint) = self.pressed_box(d, bounds(rect), Emphasis::Normal, true);
        let text_area = ViewRect {
            x: body.x + (body.w - room) / 2,
            w: room.max(0),
            ..body
        };
        self.draw_centered(d, label, &text_area, self.scale(), tint);
        clicked
    }

    fn option_row(
        &self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
        rise: i32,
        row: OptionRow,
        actions: &mut Vec<SettingsAction>,
    ) {
        let OptionRow {
            visible_index,
            label: label_text,
            value: value_text,
            room,
            slider,
            previous,
            next,
        } = row;
        let colors = theme();
        let rects = view.layout.option_rects(visible_index);
        let label = shifted(&rects.label, rise);
        let label_area = ViewRect {
            x: label.x + 2 * scale,
            w: (label.w - 2 * scale).max(0),
            ..label
        };
        self.draw_label(d, label_text, &label_area, scale, colors.text);
        let left = shifted(&rects.left, rise);
        let value = shifted(&rects.value, rise);
        let right = shifted(&rects.right, rise);
        if self.icon_button(d, &left, Icon::ChevronLeft, false, scale) {
            actions.push(previous);
        }
        let activated = match slider {
            Some(sensitivity) => self.zoom_slider(d, &value, sensitivity, scale),
            None => match room {
                Some(room) => self.value_button(d, &value, value_text, room),
                None => self.button(d, bounds(&value), value_text),
            },
        };
        if activated {
            actions.push(next);
        }
        if self.icon_button(d, &right, Icon::ChevronRight, false, scale) {
            actions.push(next);
        }
    }

    fn zoom_slider(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        sensitivity: ZoomSensitivity,
        scale: i32,
    ) -> bool {
        let colors = theme();
        let (focused, activated) = self.nav_zone(bounds(rect));
        let (track, text) = slider_parts(rect, scale);
        let edge = border(scale);
        d.draw_rectangle(
            track.x,
            track.y + (track.h - edge) / 2,
            track.w,
            edge,
            self.tint(colors.text_dim),
        );
        let side = knob_side(&track);
        let handle = ViewRect {
            x: handle_position(track.x, track.w, side, sensitivity.fraction()),
            y: track.y + (track.h - side) / 2,
            w: side,
            h: side,
        };
        let mut state = self.pointer_state(bounds(&track));
        if focused && state == WidgetState::Idle {
            state = WidgetState::Hover;
        }
        let look = self.look_of(state, Emphasis::Normal);
        self.paint_box(d, &handle, &look);
        self.draw_centered(d, &sensitivity.label(), &text, scale, colors.text);
        if focused {
            self.focus_ring(d, rect);
        }
        activated
    }

    fn draw_scroll_bar(
        &self,
        d: &mut impl RaylibDraw,
        view: &SettingsView,
        rise: i32,
        total: usize,
    ) {
        let layout = view.layout;
        if total > layout.visible_rows {
            let bar = shifted(&layout.bar, rise);
            self.paint_scroll_bar(d, &bar, view.first_row, total, layout.visible_rows);
        }
    }

    fn paint_scroll_bar(
        &self,
        d: &mut impl RaylibDraw,
        bar: &ViewRect,
        first: usize,
        total: usize,
        visible: usize,
    ) {
        let colors = theme();
        d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, self.tint(colors.button));
        let thumb = thumb_rect(bar, first, total, visible);
        d.draw_rectangle(thumb.x, thumb.y, thumb.w, thumb.h, self.tint(colors.accent));
    }

    fn draw_general_rows(
        &self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
        rise: i32,
        actions: &mut Vec<SettingsAction>,
    ) {
        let rows = GENERAL_OPTIONS
            .iter()
            .skip(view.first_row)
            .take(view.layout.visible_rows);
        for (visible_index, option) in rows.enumerate() {
            let rects = view.layout.option_rects(visible_index);
            let metrics = self.metrics(scale);
            let widest = value_room(&rects.value, metrics, i32::MAX);
            let value = view
                .settings
                .shown_general_value(*option, widest, |text| self.text_width(text, scale));
            let room = value_room(&rects.value, metrics, self.text_width(&value, scale));
            let row = OptionRow {
                visible_index,
                label: tr(option.label()),
                value: value.as_str(),
                room: Some(room),
                slider: (*option == GeneralOption::ZoomSensitivity)
                    .then_some(view.settings.zoom_sensitivity),
                previous: SettingsAction::StepGeneral(*option, -1),
                next: SettingsAction::StepGeneral(*option, 1),
            };
            self.option_row(d, scale, view, rise, row, actions);
        }
        self.draw_scroll_bar(d, view, rise, GENERAL_OPTIONS.len());
    }

    fn draw_graphics_rows(
        &self,
        d: &mut impl RaylibDraw,
        scale: i32,
        view: &SettingsView,
        rise: i32,
        actions: &mut Vec<SettingsAction>,
    ) {
        let layout = view.layout;
        for (preset, rect) in PRESETS.iter().zip(&layout.presets) {
            let mut active = *preset == view.settings.graphics.preset;
            if self.toggled(
                d,
                bounds(&shifted(rect, rise)),
                tr(preset.label()),
                &mut active,
            ) {
                actions.push(SettingsAction::ChoosePreset(*preset));
            }
        }
        let choices = options(view.web);
        let offset = layout.row_offset;
        for visible_index in 0..layout.visible_rows {
            let global = view.first_row + visible_index;
            if global < offset {
                let current = view.settings.graphics.preset;
                let row = OptionRow {
                    visible_index,
                    label: tr("Préréglage"),
                    value: tr(current.label()),
                    room: None,
                    slider: None,
                    previous: SettingsAction::ChoosePreset(cycle_preset(current, -1)),
                    next: SettingsAction::ChoosePreset(cycle_preset(current, 1)),
                };
                self.option_row(d, scale, view, rise, row, actions);
                continue;
            }
            let Some(option) = choices.get(global - offset) else {
                break;
            };
            let value = view.settings.graphics.value_label(*option);
            let row = OptionRow {
                visible_index,
                label: tr(option.label()),
                value: value.as_str(),
                room: None,
                slider: None,
                previous: SettingsAction::StepOption(*option, -1),
                next: SettingsAction::StepOption(*option, 1),
            };
            self.option_row(d, scale, view, rise, row, actions);
        }
        self.draw_scroll_bar(d, view, rise, layout.total_rows);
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
            let label_area = ViewRect {
                x: label.x + 2 * scale,
                w: (label.w - 2 * scale).max(0),
                ..label
            };
            self.draw_label(d, tr(action.label()), &label_area, scale, colors.text);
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
        self.draw_scroll_bar(d, view, rise, total);
    }
}
