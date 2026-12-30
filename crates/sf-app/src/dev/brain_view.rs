use raylib::prelude::*;
use sf_assets::{Icon, Rgba};
use sf_game::{BotLevel, Personality};

use crate::dev::brain_duel::{DuelRun, DuelState, seeded_text};
use crate::dev::brain_editor::{BrainEditor, EditorNode};
use crate::dev::brain_input::{Added, BrainEvent, BrainView, Drag, Tab};
use crate::dev::brain_layout::{
    Area, BrainLayout, Camera, FONT_UNITS, Link, LinkAspect, Outlet, PANEL_WIDTH, Panels, Point,
    Shape, TextLine, area_of, block_size, block_text, brain_layout, code_badge, duel_cells,
    faulty_block, link_aspect, pixel_size, row_height, shape, trial_layout, value_box,
};
use crate::dev::brain_panel::{Row, Sheet, Width, apply, block_sheet, character_sheet};
use crate::dev::brain_text;
use crate::dev::brain_trial::{BrainTrial, Speed, Trace};
use crate::dev::sprite_view::{FrameContext, bounds, split_row, stepper};
use crate::gfx::{color, faded};
use crate::input::FrameInput;
use crate::layout::Rect;
use crate::list_scroll::scrolled;
use crate::theme::theme;
use crate::ui::UiResources;
use crate::widget_style::Emphasis;

const PANEL_PAD: i32 = 4;
const BUTTON_PAD: i32 = 8;
const NAMES_WIDTH: i32 = 100;
const ARROW: f32 = 8.0;
const HANDLE: f32 = 3.5;
const EDGE: f32 = 2.0;
const QUIET_ALPHA: f32 = 0.45;
const FADED_ALPHA: f32 = 0.18;
const CURRENT_FRAME: f32 = 7.0;
const VALUE_SIZE: f32 = 10.0;

pub fn panel_text_width(scale: i32) -> i32 {
    (PANEL_WIDTH - 2 * PANEL_PAD - 2 * BUTTON_PAD) * scale
}

struct CharacterLayout {
    names: [Rect; 5],
    fields: Rect,
}

fn character_layout(content: Rect, scale: i32, row: i32) -> CharacterLayout {
    let gap = 2 * scale;
    let names = [0, 1, 2, 3, 4].map(|index| Rect {
        x: content.x,
        y: content.y + index * (row + gap),
        w: NAMES_WIDTH * scale,
        h: row,
    });
    let fields = Rect {
        x: content.x + NAMES_WIDTH * scale + 2 * gap,
        y: content.y,
        w: PANEL_WIDTH * scale,
        h: content.h,
    };
    CharacterLayout { names, fields }
}

fn vector(p: Point) -> Vector2 {
    Vector2::new(p.0, p.1)
}

fn triangle(d: &mut impl RaylibDraw, a: Point, b: Point, c: Point, tint: Rgba) {
    let turn = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let (b, c) = if turn > 0.0 { (c, b) } else { (b, c) };
    d.draw_triangle(vector(a), vector(b), vector(c), color(tint));
}

struct Canvas<'a> {
    ui: &'a UiResources,
    camera: Camera,
    scale: i32,
}

impl Canvas<'_> {
    fn point(&self, p: Point) -> Point {
        self.camera.to_screen(p, self.scale)
    }

    fn unit(&self) -> f32 {
        self.camera.unit(self.scale)
    }

    fn path(&self, d: &mut impl RaylibDraw, points: &[Point], thick: f32, tint: Rgba) {
        for pair in points.windows(2) {
            d.draw_line_ex(
                vector(self.point(pair[0])),
                vector(self.point(pair[1])),
                thick,
                color(tint),
            );
        }
    }

    fn arrow(&self, d: &mut impl RaylibDraw, points: &[Point], tint: Rgba) {
        let [.., from, to] = points else {
            return;
        };
        let (from, to) = (self.point(*from), self.point(*to));
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        if length == 0.0 {
            return;
        }
        let along = ((to.0 - from.0) / length, (to.1 - from.1) / length);
        let size = (ARROW * self.unit()).max(ARROW / 2.0);
        let base = (to.0 - along.0 * size, to.1 - along.1 * size);
        let half = size / 2.0;
        triangle(
            d,
            to,
            (base.0 - along.1 * half, base.1 + along.0 * half),
            (base.0 + along.1 * half, base.1 - along.0 * half),
            tint,
        );
    }

    fn link(&self, d: &mut impl RaylibDraw, link: &Link, target: bool, aspect: LinkAspect) {
        let colors = theme();
        let (tint, thick) = if target {
            (colors.accent, 3.0 * EDGE)
        } else if aspect == LinkAspect::Trail {
            (colors.accent, 2.0 * EDGE)
        } else if aspect == LinkAspect::Lit {
            (colors.text, 1.5 * EDGE)
        } else if aspect == LinkAspect::Faded {
            (faded(colors.text_dim, FADED_ALPHA), EDGE / 2.0)
        } else if link.editable {
            (colors.text, EDGE)
        } else {
            (faded(colors.text_dim, QUIET_ALPHA), EDGE / 2.0)
        };
        self.path(d, &link.points, thick * self.scale as f32 / 2.0, tint);
        self.arrow(d, &link.points, tint);
    }

    fn corners(&self, area: Area, kind: Shape) -> Vec<Point> {
        let center = area.center();
        let graph = if kind == Shape::Test {
            vec![
                (center.0, area.y),
                (area.x + area.w, center.1),
                (center.0, area.y + area.h),
                (area.x, center.1),
            ]
        } else {
            vec![
                (area.x, area.y),
                (area.x + area.w, area.y),
                (area.x + area.w, area.y + area.h),
                (area.x, area.y + area.h),
            ]
        };
        graph.into_iter().map(|p| self.point(p)).collect()
    }

    fn outline(&self, d: &mut impl RaylibDraw, corners: &[Point], thick: f32, tint: Rgba) {
        for (index, &from) in corners.iter().enumerate() {
            let to = corners[(index + 1) % corners.len()];
            d.draw_line_ex(vector(from), vector(to), thick, color(tint));
            d.draw_circle_v(vector(from), thick / 2.0, color(tint));
        }
    }

    fn block(&self, d: &mut impl RaylibDraw, node: &EditorNode, mark: Option<Rgba>) {
        let colors = theme();
        let kind = shape(node.block);
        let area = area_of(node);
        let corners = self.corners(area, kind);
        let (fill, edge) = match kind {
            Shape::Code => (colors.button, colors.text_dim),
            Shape::Test => (colors.button_hover, colors.text),
            Shape::Adjust => (colors.background, colors.accent),
        };
        triangle(d, corners[0], corners[1], corners[2], fill);
        triangle(d, corners[0], corners[2], corners[3], fill);
        let thick = EDGE * self.scale as f32 / 2.0;
        self.outline(d, &corners, thick, edge);
        if let Some(tint) = mark {
            self.outline(d, &corners, 3.0 * thick, tint);
        }
        if kind == Shape::Code {
            let badge = code_badge(node);
            self.ui.draw_glyph_sized(
                d,
                self.point(badge.icon),
                badge.side * self.unit(),
                Icon::Code,
                colors.accent,
            );
        }
        let measure = |text: &str| self.ui.text_width_sized(text, FONT_UNITS) as i32;
        for line in block_text(node, &measure) {
            self.line(d, &line);
        }
    }

    fn walked(&self, d: &mut impl RaylibDraw, node: &EditorNode, trace: &Trace) {
        let colors = theme();
        let kind = shape(node.block);
        let area = area_of(node);
        let thick = EDGE * self.scale as f32 / 2.0;
        if trace.blocks.contains(&node.id) {
            let corners = self.corners(area, kind);
            self.outline(d, &corners, 2.0 * thick, colors.accent);
        }
        if trace.current == Some(node.id) {
            let around = Area::around(
                area.center(),
                (area.w + 2.0 * CURRENT_FRAME, area.h + 2.0 * CURRENT_FRAME),
            );
            let corners = self.corners(around, kind);
            self.outline(d, &corners, 2.0 * thick, colors.text);
        }
    }

    fn value(&self, d: &mut impl RaylibDraw, node: &EditorNode, trace: &Trace) {
        let Some(&(_, value)) = trace.values.iter().find(|(id, _)| *id == node.id) else {
            return;
        };
        let colors = theme();
        let text = brain_text::read_value(value);
        let size = (VALUE_SIZE * self.unit()).max(FONT_UNITS);
        let area = area_of(node);
        let at = self.point((area.x + area.w * 0.68, area.y));
        let held = value_box(at, self.ui.text_width_sized(&text, size), size);
        d.draw_rectangle(held.x, held.y, held.w, held.h, color(colors.background));
        self.ui.draw_text_sized(d, &text, at, size, colors.accent);
    }

    fn line(&self, d: &mut impl RaylibDraw, line: &TextLine) {
        let measured = self.ui.text_width_sized(&line.text, FONT_UNITS);
        let size = pixel_size(line, self.unit(), measured);
        let width = self.ui.text_width_sized(&line.text, size);
        let center = self.point(line.center);
        let tint = if line.dim {
            theme().text_dim
        } else {
            theme().text
        };
        self.ui.draw_text_sized(
            d,
            &line.text,
            (center.0 - width / 2.0, center.1 - size / 2.0),
            size,
            tint,
        );
    }

    fn outlet(&self, d: &mut impl RaylibDraw, outlet: &Outlet) {
        let colors = theme();
        let at = self.point(outlet.at);
        let half = (HANDLE * self.unit()).max(HANDLE);
        let tint = if outlet.linked {
            colors.accent
        } else {
            colors.danger
        };
        d.draw_rectangle(
            (at.0 - half) as i32,
            (at.1 - half) as i32,
            (2.0 * half) as i32,
            (2.0 * half) as i32,
            color(tint),
        );
        if let Some((text, place)) = outlet.label {
            self.line(
                d,
                &TextLine {
                    text: text.to_string(),
                    center: place,
                    size: 9.0,
                    width: 24.0,
                    dim: false,
                    whole: true,
                },
            );
        }
    }
}

fn draw_diagram(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &mut BrainView,
    editor: &BrainEditor,
    layout: &BrainLayout,
    trace: &Trace,
    scale: i32,
) {
    view.sync(editor);
    let camera = view.camera(layout, scale);
    let target = view.highlighted(layout, scale);
    let focus = view.focus(editor, layout, scale);
    let canvas = Canvas { ui, camera, scale };
    let colors = theme();
    let area = layout.canvas;
    d.draw_rectangle(area.x, area.y, area.w, area.h, color(colors.panel));
    let faulty = editor
        .problem()
        .as_deref()
        .and_then(faulty_block)
        .filter(|(level, _)| *level == editor.level())
        .map(|(_, id)| id);
    let mut clip = d.begin_scissor_mode(area.x, area.y, area.w, area.h);
    let mut links: Vec<&Link> = view.wiring().links.iter().collect();
    links.sort_by_key(|link| (link_aspect(link, focus, &trace.links), link.editable));
    for link in links {
        let dropping = target == Some((link.from, link.outlet));
        let aspect = link_aspect(link, focus, &trace.links);
        canvas.link(&mut clip, link, dropping, aspect);
    }
    for node in editor.nodes() {
        let mark = if editor.selected() == Some(node.id) {
            Some(colors.accent)
        } else if faulty == Some(node.id) {
            Some(colors.danger)
        } else {
            None
        };
        canvas.block(&mut clip, node, mark);
        canvas.walked(&mut clip, node, trace);
    }
    for outlet in &view.wiring().outlets {
        canvas.outlet(&mut clip, outlet);
    }
    for node in editor.nodes() {
        canvas.value(&mut clip, node, trace);
    }
    match view.drag {
        Some(Drag::Link { from, outlet }) => {
            if let Some(held) = view
                .wiring()
                .outlets
                .iter()
                .find(|held| held.from == from && held.outlet == outlet)
            {
                clip.draw_line_ex(
                    vector(canvas.point(held.at)),
                    vector(view.pointer),
                    EDGE * scale as f32,
                    color(colors.accent),
                );
            }
        }
        Some(Drag::New(added)) => {
            let block = match added {
                Added::Test => Shape::Test,
                Added::Adjust => Shape::Adjust,
            };
            let size = block_size(ghost_block(added));
            let area = Area::around(camera.to_graph(view.pointer, scale), size);
            let corners = canvas.corners(area, block);
            canvas.outline(&mut clip, &corners, EDGE * scale as f32, colors.accent);
        }
        _ => {}
    }
}

fn ghost_block(added: Added) -> sf_game::Block {
    match added {
        Added::Test => sf_game::Block::Test {
            fact: sf_game::Fact::Danger,
            compare: sf_game::Compare::Below,
            value: 0,
        },
        Added::Adjust => sf_game::Block::Adjust {
            dial: sf_game::Dial::Attack,
            percent: 100,
        },
    }
}

fn draw_row(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    row: &Row,
    rect: Rect,
    scale: i32,
) -> Option<crate::dev::brain_panel::Op> {
    let colors = theme();
    let text_at = (rect.x, rect.y + (rect.h - ui.text_size(scale)) / 2);
    match row {
        Row::Title(text) => ui.draw_text(d, text, text_at, scale, colors.accent),
        Row::Text(text) => ui.draw_text(d, text, text_at, scale, colors.text),
        Row::Header(text) => ui.draw_text(d, text, text_at, scale, colors.text_dim),
        Row::Stepper { shown, down, up } => {
            let [less, value, more] = stepper(rect, 2 * scale);
            ui.draw_centered(d, shown, &value, scale, colors.text);
            if ui.icon_button(d, &less, Icon::Minus, false, scale) {
                return Some(down.clone());
            }
            if ui.icon_button(d, &more, Icon::Plus, false, scale) {
                return Some(up.clone());
            }
        }
        Row::Choices(choices) => {
            let cells = split_row(rect, choices.len() as i32, 2 * scale);
            for (choice, cell) in choices.iter().zip(cells) {
                let emphasis = if choice.selected {
                    Emphasis::Selected
                } else {
                    Emphasis::Normal
                };
                if ui.press(d, bounds(&cell), (&choice.label, None), emphasis, true) {
                    return Some(choice.op.clone());
                }
            }
        }
    }
    None
}

struct Columns {
    top: i32,
    row: i32,
    step: i32,
    visible: usize,
}

fn columns(panel: Rect, fixed: usize, scale: i32, text: i32) -> Columns {
    let row = row_height(scale, text);
    let step = row + scale;
    let top = panel.y + PANEL_PAD * scale;
    let room = panel.y + panel.h - PANEL_PAD * scale - top - fixed as i32 * step;
    Columns {
        top,
        row,
        step,
        visible: (room / step).max(0) as usize,
    }
}

fn draw_sheet(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &mut BrainView,
    sheet: &Sheet,
    panel: Rect,
    input: &FrameInput,
    scale: i32,
) -> Option<crate::dev::brain_panel::Op> {
    let columns = columns(panel, sheet.fixed.len(), scale, ui.text_size(scale));
    let total = sheet.list.len();
    view.first_row = if panel.contains(input.mouse) {
        scrolled(view.first_row, input.wheel, total, columns.visible)
    } else {
        view.first_row.min(total.saturating_sub(columns.visible))
    };
    ui.draw_card(d, &panel);
    let shown = sheet.list.iter().skip(view.first_row).take(columns.visible);
    let mut picked = None;
    for (index, row) in sheet.fixed.iter().chain(shown).enumerate() {
        let rect = Rect {
            x: panel.x + PANEL_PAD * scale,
            y: columns.top + index as i32 * columns.step,
            w: panel.w - 2 * PANEL_PAD * scale,
            h: columns.row,
        };
        picked = draw_row(d, ui, row, rect, scale).or(picked);
    }
    picked
}

fn trial_lines(editor: &BrainEditor, trial: &BrainTrial, level: Option<BotLevel>) -> [String; 4] {
    let player = if trial.is_over() {
        brain_text::MATCH_OVER.to_string()
    } else {
        trial
            .player()
            .map(|(player, personality, step)| brain_text::trial_player(player, personality, step))
            .unwrap_or_default()
    };
    let [first, second] = if editor.problem().is_some() {
        brain_text::STALE_BRAIN.map(str::to_string)
    } else if level != Some(trial.level()) {
        [brain_text::follow_hint(trial.level()), String::new()]
    } else {
        [String::new(), String::new()]
    };
    [
        brain_text::trial_title(trial.level(), trial.turn()),
        player,
        first,
        second,
    ]
}

fn draw_trial(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    editor: &BrainEditor,
    trial: &mut BrainTrial,
    shown: Option<BotLevel>,
    band: Rect,
    scale: i32,
) {
    let layout = trial_layout(band, scale, ui.text_size(scale));
    let normal = Emphasis::Normal;
    let pause = if trial.paused { "Reprendre" } else { "Pause" };
    if ui.press(d, bounds(&layout.pause), (pause, None), normal, true) {
        trial.paused = !trial.paused;
    }
    if ui.press(
        d,
        bounds(&layout.restart),
        ("Recommencer", None),
        normal,
        true,
    ) {
        trial.restart(shown.unwrap_or(editor.level()));
    }
    for (speed, cell) in Speed::ALL.into_iter().zip(layout.speeds) {
        let emphasis = if trial.speed == speed {
            Emphasis::Selected
        } else {
            normal
        };
        if ui.press(d, bounds(&cell), (speed.label(), None), emphasis, true) {
            trial.speed = speed;
        }
    }
    if ui.press(
        d,
        bounds(&layout.next),
        ("Tour suivant", None),
        normal,
        true,
    ) {
        trial.next_turn();
    }
    let colors = theme();
    for (line, cell) in trial_lines(editor, trial, shown).iter().zip(layout.info) {
        ui.draw_text(d, line, (cell.x, cell.y), scale, colors.text);
    }
}

fn draw_duel(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    duel: &DuelRun,
    line: Rect,
    scale: i32,
) -> Option<BrainEvent> {
    let (text, button) = duel_cells(line, scale);
    let plain = duel.text();
    let full = seeded_text(&plain, duel.seed());
    let shown = if duel.state() != DuelState::Identical && ui.text_width(&full, scale) <= text.w {
        full
    } else {
        plain
    };
    ui.draw_label(d, &shown, &text, scale, theme().text);
    let running = duel.state() == DuelState::Running;
    let (label, event) = if running {
        ("Arrêter", BrainEvent::StopDuel)
    } else {
        ("Fermer", BrainEvent::ToggleDuel)
    };
    ui.press(d, bounds(&button), (label, None), Emphasis::Normal, true)
        .then_some(event)
}

fn draw_top(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &mut BrainView,
    editor: &mut BrainEditor,
    layout: &BrainLayout,
    scale: i32,
) -> Option<BrainEvent> {
    let mut event = None;
    if ui.icon_button(d, &layout.back, Icon::ArrowLeft, false, scale) {
        event = Some(BrainEvent::Back);
    }
    for (tab, cell) in Tab::ALL.into_iter().zip(layout.tabs) {
        let emphasis = if view.tab == tab {
            Emphasis::Selected
        } else {
            Emphasis::Normal
        };
        if ui.press(d, bounds(&cell), (tab.label(), None), emphasis, true) {
            view.set_tab(editor, tab);
        }
    }
    let normal = Emphasis::Normal;
    if ui.press(d, bounds(&layout.undo), ("Annuler", None), normal, true) {
        view.undo(editor);
    }
    if ui.press(d, bounds(&layout.redo), ("Rétablir", None), normal, true) {
        view.redo(editor);
    }
    let trying = if layout.trial.is_some() {
        Emphasis::Selected
    } else {
        normal
    };
    let cell = bounds(&layout.trial_buttons[0]);
    if ui.press(d, cell, ("Essayer", None), trying, true) {
        event = Some(BrainEvent::ToggleTrial);
    }
    let duelling = if layout.duel.is_some() {
        Emphasis::Selected
    } else {
        normal
    };
    let cell = bounds(&layout.trial_buttons[1]);
    if ui.press(d, cell, ("Duel", None), duelling, true) {
        event = Some(BrainEvent::ToggleDuel);
    }
    let save = if editor.is_dirty() {
        Emphasis::Primary
    } else {
        normal
    };
    if ui.press(d, bounds(&layout.save), ("Enregistrer", None), save, true) {
        event = Some(BrainEvent::Save);
    }
    event
}

fn draw_foot(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    view: &mut BrainView,
    editor: &BrainEditor,
    layout: &BrainLayout,
    status: &str,
    scale: i32,
) {
    if view.tab.level().is_some() {
        let normal = Emphasis::Normal;
        for (rect, label) in [(layout.add_test, "Test"), (layout.add_adjust, "Réglage")] {
            ui.press(d, bounds(&rect), (label, None), normal, true);
        }
        if ui.press(d, bounds(&layout.fit), ("Tout voir", None), normal, true) {
            view.show_all();
        }
    }
    let colors = theme();
    let notice = if view.notice.is_empty() {
        status
    } else {
        view.notice
    };
    let problem = editor.problem();
    let mut area = layout.status;
    match &problem {
        Some(problem) => ui.draw_label(d, problem, &layout.problem, scale, colors.danger),
        None => {
            area.y = layout.problem.y;
            area.h += layout.problem.h;
        }
    }
    let fits = ui.text_width(notice, scale) <= area.w;
    let size = if fits || problem.is_some() { scale } else { 1 };
    ui.draw_label(d, notice, &area, size, colors.text_dim);
}

pub fn frame(
    d: &mut impl RaylibDraw,
    ui: &mut UiResources,
    view: &mut BrainView,
    editor: &mut BrainEditor,
    mut trial: Option<&mut BrainTrial>,
    duel: Option<&DuelRun>,
    context: &FrameContext,
) -> Vec<BrainEvent> {
    let idle = FrameInput::default();
    let input = if context.locked { &idle } else { context.input };
    let scale = context.scale;
    ui.update_text_size(d, scale);
    let text = ui.text_size(scale);
    let panels = Panels {
        trial: trial.is_some(),
        duel: duel.is_some(),
    };
    let layout = brain_layout(context.screen, scale, text, panels);
    let mut events = Vec::new();
    d.clear_background(color(theme().background));
    if context.locked {
        d.gui_lock();
        view.cancel(editor);
    } else {
        events.extend(view.keys(editor, input));
        if view.pointer_input(editor, &layout, input, scale) {
            d.gui_lock();
        }
        if input.left_pressed && layout.problem.contains(input.mouse) {
            view.show_problem(editor, &layout, scale);
        }
    }
    view.sync(editor);
    let measure = |shown: &str| ui.text_width(shown, scale);
    let width = Width {
        pixels: panel_text_width(scale),
        measure: &measure,
    };
    let level = view.tab.level().is_some();
    let (sheet, panel) = if level {
        (block_sheet(editor, &width), layout.panel)
    } else {
        let fields = character_layout(layout.content, scale, row_height(scale, text)).fields;
        (character_sheet(editor, view.personality, &width), fields)
    };
    let shown = view.tab.level();
    let trace = trial
        .as_deref()
        .filter(|trial| shown == Some(trial.level()))
        .map(|trial| trial.trace(editor.nodes()))
        .unwrap_or_default();
    if level {
        draw_diagram(d, ui, view, editor, &layout, &trace, scale);
    } else {
        let names = character_layout(layout.content, scale, row_height(scale, text)).names;
        for (personality, cell) in Personality::ALL.into_iter().zip(names) {
            let emphasis = if view.personality == personality {
                Emphasis::Selected
            } else {
                Emphasis::Normal
            };
            let name = brain_text::personality_name(personality);
            if ui.press(d, bounds(&cell), (name, None), emphasis, true) {
                view.personality = personality;
            }
        }
    }
    if let Some(op) = draw_sheet(d, ui, view, &sheet, panel, input, scale)
        && let Some(source) = apply(editor, &op)
    {
        events.push(BrainEvent::OpenSource(source));
    }
    events.extend(draw_top(d, ui, view, editor, &layout, scale));
    if let Some((duel, line)) = duel.zip(layout.duel) {
        events.extend(draw_duel(d, ui, duel, line, scale));
    }
    if let Some((trial, band)) = trial.take().zip(layout.trial) {
        draw_trial(d, ui, editor, trial, shown, band, scale);
    }
    draw_foot(d, ui, view, editor, &layout, context.status, scale);
    d.gui_unlock();
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ui_scale;
    use sf_assets::Font;
    use sf_game::{Brains, CodeStep, Dial, Fact};

    const SCREENS: [(i32, i32); 6] = [
        (960, 540),
        (1280, 720),
        (1366, 768),
        (1600, 900),
        (1920, 1080),
        (2560, 1440),
    ];

    fn editor() -> BrainEditor {
        BrainEditor::new(Brains::shipped().as_ref().clone())
    }

    fn texts(sheet: &Sheet) -> Vec<String> {
        sheet
            .fixed
            .iter()
            .chain(&sheet.list)
            .flat_map(|row| match row {
                Row::Title(text) | Row::Text(text) | Row::Header(text) => vec![text.clone()],
                Row::Stepper { shown, .. } => vec![shown.clone()],
                Row::Choices(choices) => {
                    choices.iter().map(|choice| choice.label.clone()).collect()
                }
            })
            .collect()
    }

    #[test]
    fn every_panel_text_fits() {
        let font = Font::load();
        let measure = |text: &str| text.chars().map(|ch| font.advance(ch)).sum::<u32>() as i32;
        let width = Width {
            pixels: panel_text_width(1),
            measure: &measure,
        };
        let mut editor = editor();
        let mut sheets = vec![block_sheet(&editor, &width)];
        for step in CodeStep::ALL {
            let id = editor
                .nodes()
                .iter()
                .find(|node| node.block == sf_game::Block::Code(step))
                .unwrap()
                .id;
            editor.select(id);
            sheets.push(block_sheet(&editor, &width));
        }
        editor.add_test((0, 0)).unwrap();
        sheets.push(block_sheet(&editor, &width));
        editor.add_adjust((0, 300)).unwrap();
        sheets.push(block_sheet(&editor, &width));
        for personality in Personality::ALL {
            sheets.push(character_sheet(&editor, personality, &width));
        }
        let mut shown: Vec<String> = sheets.iter().flat_map(texts).collect();
        shown.extend(Fact::all().into_iter().map(brain_text::fact_name));
        shown.extend(Dial::all().into_iter().map(brain_text::dial_name));
        let long: Vec<&String> = shown
            .iter()
            .filter(|text| measure(text) > width.pixels)
            .collect();
        assert!(long.is_empty(), "{} {long:?}", width.pixels);
    }

    #[test]
    fn every_foot_and_character_label_fits() {
        let font = Font::load();
        let measure = |text: &str| text.chars().map(|ch| font.advance(ch)).sum::<u32>() as i32;
        for screen in SCREENS {
            let scale = ui_scale(screen, false);
            let text = 11 * scale;
            let layout = brain_layout(screen, scale, text, Panels::default());
            for message in [
                crate::dev::brain_input::CODE_NOT_DELETED,
                crate::dev::brain_input::LINK_REFUSED,
                crate::dev::brain_input::TOO_MANY_BLOCKS,
                "Faible : boucle sans bloc de code au bloc 64",
                "Moyen : bloc 64 relié à aucun bloc de code",
                "Faible : bloc 64 : ce fait n'est connu qu'entre Plan et Choose",
            ] {
                assert!(
                    measure(message) * scale <= layout.problem.w,
                    "{screen:?} {message}"
                );
            }
            let characters = character_layout(layout.content, scale, row_height(scale, text));
            for (personality, cell) in Personality::ALL.into_iter().zip(characters.names) {
                let name = brain_text::personality_name(personality);
                assert!(measure(name) * scale <= cell.w - 2 * BUTTON_PAD * scale);
                assert!(!cell.intersects(&characters.fields));
            }
            assert!(characters.fields.x + characters.fields.w <= screen.0);
        }
    }

    #[test]
    fn the_panel_shows_at_least_a_dozen_rows_under_its_header() {
        for screen in SCREENS {
            let scale = ui_scale(screen, false);
            let layout = brain_layout(screen, scale, 11 * scale, Panels::default());
            assert!(
                columns(layout.panel, 6, scale, 11 * scale).visible >= 6,
                "{screen:?}"
            );
            assert!(
                columns(layout.panel, 1, scale, 11 * scale).visible >= 12,
                "{screen:?}"
            );
        }
    }
}
