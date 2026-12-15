use crate::actions::{Selection, ToolKind, UiAction};
use crate::atlas::{ATLAS_KEY, FIRST_CHAR, font_atlas, to_png};
use crate::brush::{MAX_EXPLOSION_RADIUS, MAX_RADIUS, MIN_EXPLOSION_RADIUS, MIN_RADIUS, Tool};
use crate::gfx::color;
use crate::layout::{Layout, ROW, Rect as ViewRect};
use crate::sandbox::{SandboxSize, Scene};
use crate::theme::{raygui_color, theme};
use raylib::prelude::*;
use sf_assets::{Font as PixelFont, Icon, IconSet, Rgba, RgbaImage};
use sf_sim::{Material, World, cell_rgba};

const SLIDER_GAP: i32 = 2;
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
}

fn bounds(rect: &ViewRect) -> Rectangle {
    Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

fn rgba_texture(rl: &mut RaylibHandle, thread: &RaylibThread, image: &RgbaImage) -> Texture2D {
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

pub fn overlay_lines(fps: f32, sim_ms: f32, chunks: usize, counts: &[u32; 17]) -> Vec<String> {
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
        }
    }

    fn text_size(&self, scale: i32) -> i32 {
        self.font.base_size() * scale
    }

    fn text_width(&self, text: &str, scale: i32) -> i32 {
        self.font
            .measure_text(text, self.text_size(scale) as f32, 0.0)
            .x as i32
    }

    fn draw_text(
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
            color(tint),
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
        let pressed = d.gui_button(bounds(rect), "");
        let texture = &self.icons[icon as usize];
        let side = texture.width * scale;
        let position = Vector2::new(
            (rect.x + (rect.w - side) / 2) as f32,
            (rect.y + (rect.h - texture.height * scale) / 2) as f32,
        );
        let tint = if highlighted {
            colors.accent
        } else {
            colors.text
        };
        d.draw_texture_ex(texture, position, 0.0, scale as f32, color(tint));
        pressed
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
            if d.gui_toggle(bounds(rect), scene.label(), &mut active) {
                actions.push(UiAction::LoadScene(scene));
            }
        }
        for (rect, size) in layout.sizes.iter().zip(SandboxSize::ALL) {
            let mut active = state.selection.size == size;
            if d.gui_toggle(bounds(rect), size.label(), &mut active) {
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
            if d.gui_toggle(bounds(rect), "", &mut active) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_lists_three_largest_non_empty_counts() {
        let mut counts = [0u32; 17];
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
