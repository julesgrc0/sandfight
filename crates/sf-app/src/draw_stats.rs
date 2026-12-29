use raylib::prelude::*;
use sf_lang::{fill, tr};
use sf_profile::Name;
use std::cell::RefCell;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Category {
    World,
    Scenery,
    Units,
    Effects,
    Particles,
    Hud,
    Text,
}

impl Category {
    pub const COUNT: usize = 7;
    pub const ALL: [Category; Category::COUNT] = [
        Category::World,
        Category::Scenery,
        Category::Units,
        Category::Effects,
        Category::Particles,
        Category::Hud,
        Category::Text,
    ];

    pub fn name_fr(self) -> &'static str {
        match self {
            Category::World => "Monde",
            Category::Scenery => "Décor",
            Category::Units => "Unités",
            Category::Effects => "Effets",
            Category::Particles => "Particules",
            Category::Hud => "Interface",
            Category::Text => "Texte",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Category::World => "world",
            Category::Scenery => "scenery",
            Category::Units => "units",
            Category::Effects => "effects",
            Category::Particles => "particles",
            Category::Hud => "hud",
            Category::Text => "text",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportMark {
    calls: u32,
    flushes: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Batch {
    Texture(u32),
    Lines,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DrawStats {
    calls: [u32; Category::COUNT],
    batches: u32,
    texture_switches: u32,
    state_changes: u32,
    last_texture: Option<u32>,
    open_batch: Option<Batch>,
    category: Category,
    shapes_texture: u32,
}

impl Default for DrawStats {
    fn default() -> Self {
        DrawStats {
            calls: [0; Category::COUNT],
            batches: 0,
            texture_switches: 0,
            state_changes: 0,
            last_texture: None,
            open_batch: None,
            category: Category::World,
            shapes_texture: 0,
        }
    }
}

impl DrawStats {
    pub fn new() -> DrawStats {
        DrawStats::default()
    }

    pub fn begin_frame(&mut self) {
        *self = DrawStats {
            shapes_texture: self.shapes_texture,
            ..DrawStats::default()
        };
    }

    pub fn set_category(&mut self, category: Category) {
        self.category = category;
    }

    pub fn record_shape(&mut self) {
        self.record(self.category, self.shapes_texture);
    }

    pub fn record_texture(&mut self, texture: u32) {
        self.record(self.category, texture);
    }

    pub fn record_text(&mut self, font_texture: u32) {
        self.record(Category::Text, font_texture);
    }

    pub fn record_lines(&mut self) {
        self.calls[self.category as usize] += 1;
        self.continue_batch(Batch::Lines);
    }

    pub fn record_state_change(&mut self) {
        self.state_changes += 1;
        self.open_batch = None;
    }

    fn record(&mut self, category: Category, texture: u32) {
        self.calls[category as usize] += 1;
        if self.last_texture != Some(texture) {
            self.texture_switches += 1;
            self.last_texture = Some(texture);
        }
        self.continue_batch(Batch::Texture(texture));
    }

    fn continue_batch(&mut self, batch: Batch) {
        if self.open_batch != Some(batch) {
            self.batches += 1;
            self.open_batch = Some(batch);
        }
    }

    pub fn calls(&self, category: Category) -> u32 {
        self.calls[category as usize]
    }

    pub fn total_calls(&self) -> u32 {
        self.calls.iter().sum()
    }

    pub fn texture_switches(&self) -> u32 {
        self.texture_switches
    }

    pub fn state_changes(&self) -> u32 {
        self.state_changes
    }

    pub fn estimated_flushes(&self) -> u32 {
        self.batches
    }

    pub fn since(&self, mark: &mut ReportMark) -> (u32, u32) {
        let now = ReportMark {
            calls: self.total_calls(),
            flushes: self.estimated_flushes(),
        };
        let before = std::mem::replace(mark, now);
        (now.calls - before.calls, now.flushes - before.flushes)
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![
            fill(
                tr("Appels de dessin : {0} ({1} lots estimés)"),
                &[&self.total_calls(), &self.estimated_flushes()],
            ),
            fill(
                tr("Changements de texture : {0}"),
                &[&self.texture_switches],
            ),
        ];
        lines.extend(Category::ALL.iter().map(|&category| {
            fill(
                tr("{0} : {1}"),
                &[&tr(category.name_fr()), &self.calls(category)],
            )
        }));
        lines
    }
}

thread_local! {
    static FRAME: RefCell<DrawStats> = RefCell::new(DrawStats::new());
    static LAST_FRAME: RefCell<DrawStats> = RefCell::new(DrawStats::new());
    static REPORTED: RefCell<ReportMark> = RefCell::new(ReportMark::default());
}

pub fn begin_frame() {
    let finished = FRAME.with(|frame| *frame.borrow());
    LAST_FRAME.with(|last| *last.borrow_mut() = finished);
    FRAME.with(|frame| frame.borrow_mut().begin_frame());
    if sf_profile::ENABLED {
        REPORTED.with(|mark| *mark.borrow_mut() = ReportMark::default());
    }
}

pub fn last_frame() -> DrawStats {
    LAST_FRAME.with(|last| *last.borrow())
}

pub fn report() {
    if !sf_profile::ENABLED {
        return;
    }
    let (calls, flushes) =
        REPORTED.with(|mark| FRAME.with(|frame| frame.borrow().since(&mut mark.borrow_mut())));
    if calls > 0 {
        sf_profile::counter(Name::DrawCommands, calls);
    }
    if flushes > 0 {
        sf_profile::counter(Name::DrawBatches, flushes);
    }
}

pub fn section(category: Category) {
    FRAME.with(|frame| frame.borrow_mut().set_category(category));
}

pub fn set_shapes_texture(texture: u32) {
    FRAME.with(|frame| frame.borrow_mut().shapes_texture = texture);
}

pub fn record_shape() {
    FRAME.with(|frame| frame.borrow_mut().record_shape());
}

fn record_lines() {
    FRAME.with(|frame| frame.borrow_mut().record_lines());
}

pub fn record_state_change() {
    FRAME.with(|frame| frame.borrow_mut().record_state_change());
}

fn record_texture(texture: u32) {
    FRAME.with(|frame| frame.borrow_mut().record_texture(texture));
}

fn record_text(font_texture: u32) {
    FRAME.with(|frame| frame.borrow_mut().record_text(font_texture));
}

pub struct CountingDraw<'a, D: RaylibDraw> {
    inner: &'a mut D,
}

impl<'a, D: RaylibDraw> CountingDraw<'a, D> {
    pub fn new(inner: &'a mut D) -> CountingDraw<'a, D> {
        CountingDraw { inner }
    }
}

impl<D: RaylibDraw> RaylibDraw for CountingDraw<'_, D> {
    fn draw_circle(
        &mut self,
        center_x: i32,
        center_y: i32,
        radius: f32,
        color: impl Into<ffi::Color>,
    ) {
        record_shape();
        self.inner.draw_circle(center_x, center_y, radius, color);
    }

    fn draw_circle_lines(
        &mut self,
        center_x: i32,
        center_y: i32,
        radius: f32,
        color: impl Into<ffi::Color>,
    ) {
        record_lines();
        self.inner
            .draw_circle_lines(center_x, center_y, radius, color);
    }

    fn draw_circle_v(
        &mut self,
        center: impl Into<Vector2>,
        radius: f32,
        color: impl Into<ffi::Color>,
    ) {
        record_shape();
        self.inner.draw_circle_v(center, radius, color);
    }

    fn draw_line(
        &mut self,
        start_pos_x: i32,
        start_pos_y: i32,
        end_pos_x: i32,
        end_pos_y: i32,
        color: impl Into<ffi::Color>,
    ) {
        record_lines();
        self.inner
            .draw_line(start_pos_x, start_pos_y, end_pos_x, end_pos_y, color);
    }

    fn draw_line_ex(
        &mut self,
        start_pos: impl Into<Vector2>,
        end_pos: impl Into<Vector2>,
        thick: f32,
        color: impl Into<ffi::Color>,
    ) {
        record_lines();
        self.inner.draw_line_ex(start_pos, end_pos, thick, color);
    }

    fn draw_rectangle(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: impl Into<ffi::Color>,
    ) {
        record_shape();
        self.inner.draw_rectangle(x, y, width, height, color);
    }

    fn draw_rectangle_lines(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: impl Into<ffi::Color>,
    ) {
        record_lines();
        self.inner.draw_rectangle_lines(x, y, width, height, color);
    }

    fn draw_rectangle_lines_ex(
        &mut self,
        rec: impl Into<ffi::Rectangle>,
        line_thick: f32,
        color: impl Into<ffi::Color>,
    ) {
        record_shape();
        self.inner.draw_rectangle_lines_ex(rec, line_thick, color);
    }

    fn draw_triangle(
        &mut self,
        v1: impl Into<Vector2>,
        v2: impl Into<Vector2>,
        v3: impl Into<Vector2>,
        color: impl Into<ffi::Color>,
    ) {
        record_shape();
        self.inner.draw_triangle(v1, v2, v3, color);
    }

    fn draw_triangle_lines(
        &mut self,
        v1: impl Into<Vector2>,
        v2: impl Into<Vector2>,
        v3: impl Into<Vector2>,
        color: impl Into<ffi::Color>,
    ) {
        record_lines();
        self.inner.draw_triangle_lines(v1, v2, v3, color);
    }

    fn draw_ring(
        &mut self,
        center: impl Into<Vector2>,
        inner_radius: f32,
        outer_radius: f32,
        start_angle: f32,
        end_angle: f32,
        segments: i32,
        color: impl Into<ffi::Color>,
    ) {
        record_shape();
        self.inner.draw_ring(
            center,
            inner_radius,
            outer_radius,
            start_angle,
            end_angle,
            segments,
            color,
        );
    }

    fn draw_text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        font_size: i32,
        color: impl Into<ffi::Color>,
    ) {
        record_text(0);
        self.inner.draw_text(text, x, y, font_size, color);
    }

    fn draw_text_ex(
        &mut self,
        font: impl AsRef<ffi::Font>,
        text: &str,
        position: impl Into<Vector2>,
        font_size: f32,
        spacing: f32,
        tint: impl Into<ffi::Color>,
    ) {
        record_text(font.as_ref().texture.id);
        self.inner
            .draw_text_ex(font, text, position, font_size, spacing, tint);
    }

    fn draw_texture(
        &mut self,
        texture: impl AsRef<ffi::Texture2D>,
        x: i32,
        y: i32,
        tint: impl Into<ffi::Color>,
    ) {
        record_texture(texture.as_ref().id);
        self.inner.draw_texture(texture, x, y, tint);
    }

    fn draw_texture_ex(
        &mut self,
        texture: impl AsRef<ffi::Texture2D>,
        position: impl Into<Vector2>,
        rotation: f32,
        scale: f32,
        tint: impl Into<ffi::Color>,
    ) {
        record_texture(texture.as_ref().id);
        self.inner
            .draw_texture_ex(texture, position, rotation, scale, tint);
    }

    fn draw_texture_pro(
        &mut self,
        texture: impl AsRef<ffi::Texture2D>,
        source_rec: impl Into<ffi::Rectangle>,
        dest_rec: impl Into<ffi::Rectangle>,
        origin: impl Into<Vector2>,
        rotation: f32,
        tint: impl Into<ffi::Color>,
    ) {
        record_texture(texture.as_ref().id);
        self.inner
            .draw_texture_pro(texture, source_rec, dest_rec, origin, rotation, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_stats_counts_by_category() {
        let mut stats = DrawStats::new();
        stats.set_category(Category::Units);
        stats.record_texture(7);
        stats.record_texture(7);
        stats.set_category(Category::Hud);
        stats.record_shape();
        stats.record_text(3);
        assert_eq!(stats.calls(Category::Units), 2);
        assert_eq!(stats.calls(Category::Hud), 1);
        assert_eq!(stats.calls(Category::Text), 1);
        assert_eq!(stats.calls(Category::World), 0);
        assert_eq!(stats.total_calls(), 4);
    }

    #[test]
    fn texture_changes_are_counted_once_per_switch() {
        let mut stats = DrawStats::new();
        stats.record_texture(1);
        stats.record_texture(1);
        stats.record_shape();
        stats.record_texture(1);
        assert_eq!(stats.texture_switches(), 3);
        stats.record_state_change();
        stats.record_texture(1);
        assert_eq!(stats.texture_switches(), 3);
        assert_eq!(stats.state_changes(), 1);
    }

    #[test]
    fn a_batch_ends_with_a_new_texture_a_line_or_a_state_change() {
        let mut stats = DrawStats {
            shapes_texture: 1,
            ..DrawStats::new()
        };
        stats.record_state_change();
        stats.record_texture(1);
        stats.record_shape();
        stats.record_text(1);
        assert_eq!(stats.estimated_flushes(), 1);
        stats.record_lines();
        stats.record_lines();
        assert_eq!(stats.estimated_flushes(), 2);
        stats.record_shape();
        stats.record_texture(2);
        assert_eq!(stats.estimated_flushes(), 4);
        stats.record_state_change();
        stats.record_state_change();
        assert_eq!(stats.estimated_flushes(), 4);
        stats.record_texture(2);
        assert_eq!(stats.estimated_flushes(), 5);
    }

    #[test]
    fn draw_stats_reset_each_frame() {
        record_shape();
        record_shape();
        begin_frame();
        assert_eq!(last_frame().total_calls(), 2);
        record_shape();
        begin_frame();
        assert_eq!(last_frame().total_calls(), 1);
        begin_frame();
        assert_eq!(last_frame().total_calls(), 0);
        assert_eq!(last_frame().texture_switches(), 0);
    }

    #[test]
    fn each_report_covers_what_was_drawn_since_the_last_one() {
        let mut stats = DrawStats::new();
        let mut mark = ReportMark::default();
        assert_eq!(stats.since(&mut mark), (0, 0));
        stats.record_texture(1);
        stats.record_texture(1);
        stats.record_state_change();
        assert_eq!(stats.since(&mut mark), (2, 1));
        assert_eq!(stats.since(&mut mark), (0, 0));
        stats.record_texture(2);
        assert_eq!(stats.since(&mut mark), (1, 1));
        stats.begin_frame();
        stats.record_shape();
        assert_eq!(stats.since(&mut ReportMark::default()), (1, 1));
    }

    #[test]
    fn lines_list_total_and_categories() {
        let mut stats = DrawStats::new();
        stats.record_shape();
        let lines = stats.lines();
        assert_eq!(lines.len(), 2 + Category::COUNT);
        assert!(lines[0].starts_with("Appels de dessin : 1"));
        assert!(lines.iter().any(|line| line == "Monde : 1"));
    }
}
