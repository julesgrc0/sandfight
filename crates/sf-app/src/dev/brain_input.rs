use sf_game::{BotLevel, Personality, SourceRef};

use crate::dev::brain_editor::{BrainEditor, EditorNode};
use crate::dev::brain_layout::{
    BrainLayout, Camera, HANDLE_REACH, LINK_REACH, Point, Shape, Wiring, block_at, bounding,
    center_of, faulty_block, link_at, outlet_at, shape, wiring,
};
use crate::dev::shortcuts::command_held;
use crate::input::{FrameInput, Key};

const DRAG_START: f32 = 4.0;
const SNAP: f32 = 10.0;
const WHEEL_ZOOM: f32 = 1.1;
pub const CODE_NOT_DELETED: &str = "Un bloc de code ne s'efface pas";
pub const LINK_REFUSED: &str = "Ce bloc ne peut pas recevoir ce lien";
pub const TOO_MANY_BLOCKS: &str = "Le diagramme est plein";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Faible,
    Moyen,
    Fort,
    Characters,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Faible, Tab::Moyen, Tab::Fort, Tab::Characters];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Faible => "Faible",
            Tab::Moyen => "Moyen",
            Tab::Fort => "Fort",
            Tab::Characters => "Caractères",
        }
    }

    pub fn level(self) -> Option<BotLevel> {
        match self {
            Tab::Faible => Some(BotLevel::Faible),
            Tab::Moyen => Some(BotLevel::Moyen),
            Tab::Fort => Some(BotLevel::Fort),
            Tab::Characters => None,
        }
    }

    fn of(level: BotLevel) -> Tab {
        match level {
            BotLevel::Faible => Tab::Faible,
            BotLevel::Moyen => Tab::Moyen,
            BotLevel::Fort => Tab::Fort,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Test,
    Adjust,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    Pan {
        from: Point,
        pan: Point,
        moved: bool,
    },
    Block {
        id: u16,
        from: Point,
        grab: Point,
        loose: bool,
        moved: bool,
    },
    Link {
        from: u16,
        outlet: usize,
    },
    New(Added),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrainEvent {
    Save,
    Back,
    OpenSource(SourceRef),
    ToggleTrial,
    ToggleDuel,
    StopDuel,
}

pub struct BrainView {
    pub tab: Tab,
    pub drag: Option<Drag>,
    pub pointer: Point,
    pub personality: Personality,
    pub first_row: usize,
    pub notice: &'static str,
    cameras: [Option<Camera>; 3],
    wired: Vec<EditorNode>,
    wiring: Wiring,
    listed: (Tab, Option<u16>, Personality),
}

impl Default for BrainView {
    fn default() -> BrainView {
        BrainView {
            tab: Tab::default(),
            drag: None,
            pointer: (0.0, 0.0),
            personality: Personality::Fonceur,
            first_row: 0,
            notice: "",
            cameras: [None; 3],
            wired: Vec::new(),
            wiring: Wiring::default(),
            listed: (Tab::default(), None, Personality::Fonceur),
        }
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn snapped(p: Point) -> (i32, i32) {
    (
        ((p.0 / SNAP).round() * SNAP) as i32,
        ((p.1 / SNAP).round() * SNAP) as i32,
    )
}

fn loose(nodes: &[EditorNode], id: u16) -> bool {
    nodes.iter().any(|node| {
        node.id == id && shape(node.block) != Shape::Code && node.next.iter().all(Option::is_none)
    }) && nodes.iter().all(|node| !node.next.contains(&Some(id)))
}

impl BrainView {
    fn slot(&self) -> usize {
        match self.tab {
            Tab::Faible | Tab::Characters => 0,
            Tab::Moyen => 1,
            Tab::Fort => 2,
        }
    }

    pub fn wiring(&self) -> &Wiring {
        &self.wiring
    }

    pub fn sync(&mut self, editor: &BrainEditor) {
        let carried = match self.drag {
            Some(Drag::Block {
                id,
                loose: true,
                moved: true,
                ..
            }) => Some(id),
            _ => None,
        };
        let routed = || {
            editor
                .nodes()
                .iter()
                .filter(|node| carried != Some(node.id))
        };
        if !self.wired.iter().eq(routed()) {
            self.wired = routed().cloned().collect();
            self.wiring = wiring(&self.wired);
        }
        let listed = (self.tab, editor.selected(), self.personality);
        if self.listed != listed {
            self.listed = listed;
            self.first_row = 0;
        }
    }

    pub fn camera(&mut self, layout: &BrainLayout, scale: i32) -> Camera {
        let slot = self.slot();
        *self.cameras[slot].get_or_insert_with(|| {
            Camera::fitting(bounding(&self.wired, &self.wiring), &layout.canvas, scale)
        })
    }

    pub fn refit(&mut self) {
        self.cameras = [None; 3];
    }

    pub fn show_all(&mut self) {
        let slot = self.slot();
        self.cameras[slot] = None;
    }

    pub fn set_tab(&mut self, editor: &mut BrainEditor, tab: Tab) {
        self.cancel(editor);
        self.tab = tab;
        match tab.level() {
            Some(level) if level != editor.level() => editor.set_level(level),
            Some(_) => {}
            None => editor.clear_selection(),
        }
        self.notice = "";
        self.sync(editor);
    }

    pub fn cancel(&mut self, editor: &mut BrainEditor) {
        self.drag = None;
        editor.end_gesture();
    }

    pub fn escape(&mut self, editor: &mut BrainEditor) -> bool {
        if self.drag.is_some() {
            self.cancel(editor);
            true
        } else if editor.selected().is_some() {
            editor.clear_selection();
            true
        } else {
            false
        }
    }

    pub fn show_problem(&mut self, editor: &mut BrainEditor, layout: &BrainLayout, scale: i32) {
        let Some((level, id)) = editor.problem().as_deref().and_then(faulty_block) else {
            return;
        };
        self.set_tab(editor, Tab::of(level));
        if !editor.select(id) {
            return;
        }
        let zoom = self.camera(layout, scale).zoom;
        if let Some(node) = editor.node(id) {
            let slot = self.slot();
            self.cameras[slot] = Some(Camera::centered(
                zoom,
                center_of(node),
                &layout.canvas,
                scale,
            ));
        }
    }

    pub fn keys(&mut self, editor: &mut BrainEditor, input: &FrameInput) -> Option<BrainEvent> {
        let command = command_held(&input.down);
        let shift = input.down.contains(&Key::LeftShift) || input.down.contains(&Key::RightShift);
        let mut event = None;
        for key in &input.pressed {
            match key {
                Key::Delete | Key::Backspace if self.drag.is_none() => {
                    if editor.selected().is_some() && !editor.delete_selected() {
                        self.notice = CODE_NOT_DELETED;
                    }
                }
                Key::Z if command && shift => self.redo(editor),
                Key::Z if command => self.undo(editor),
                Key::S if command => event = Some(BrainEvent::Save),
                _ => {}
            }
        }
        event
    }

    fn drop_on_link(&self, p: Point) -> Option<(u16, usize)> {
        let without = match self.drag {
            Some(Drag::Block {
                id,
                loose: true,
                moved: true,
                ..
            }) => Some(id),
            Some(Drag::New(_)) => None,
            _ => return None,
        };
        link_at(&self.wiring.links, p, LINK_REACH, without)
    }

    pub fn highlighted(&mut self, layout: &BrainLayout, scale: i32) -> Option<(u16, usize)> {
        if !layout.canvas.contains(self.pointer) {
            return None;
        }
        let p = self.camera(layout, scale).to_graph(self.pointer, scale);
        self.drop_on_link(p)
    }

    pub fn focus(&mut self, editor: &BrainEditor, layout: &BrainLayout, scale: i32) -> Option<u16> {
        let hovered = layout
            .canvas
            .contains(self.pointer)
            .then(|| self.camera(layout, scale).to_graph(self.pointer, scale))
            .and_then(|p| block_at(&self.wired, p));
        hovered.or(editor.selected())
    }

    pub fn undo(&mut self, editor: &mut BrainEditor) {
        self.cancel(editor);
        let touched = editor.undo_touching();
        self.reveal(editor, &touched);
    }

    pub fn redo(&mut self, editor: &mut BrainEditor) {
        self.cancel(editor);
        let touched = editor.redo_touching();
        self.reveal(editor, &touched);
    }

    fn reveal(&mut self, editor: &mut BrainEditor, touched: &[Option<BotLevel>]) {
        if touched.contains(&self.tab.level()) {
            return;
        }
        if let Some(&first) = touched.first() {
            self.set_tab(editor, first.map_or(Tab::Characters, Tab::of));
        }
    }

    pub fn pointer_input(
        &mut self,
        editor: &mut BrainEditor,
        layout: &BrainLayout,
        input: &FrameInput,
        scale: i32,
    ) -> bool {
        self.pointer = input.mouse;
        let captured = self.drag.is_some() && !input.left_pressed;
        if self.tab.level().is_none() {
            return captured;
        }
        self.sync(editor);
        let camera = self.camera(layout, scale);
        let over = layout.canvas.contains(input.mouse);
        if over && input.wheel != 0.0 {
            let slot = self.slot();
            self.cameras[slot] =
                Some(camera.zoomed(input.mouse, WHEEL_ZOOM.powf(input.wheel), scale));
        }
        if input.left_pressed {
            self.press(editor, layout, input.mouse, scale);
        } else if input.left_down {
            self.hold(editor, input.mouse, scale);
        } else if self.drag.is_some() {
            self.release(editor, layout, input.mouse, scale);
        }
        self.sync(editor);
        captured
    }

    fn press(&mut self, editor: &mut BrainEditor, layout: &BrainLayout, mouse: Point, scale: i32) {
        self.cancel(editor);
        let camera = self.camera(layout, scale);
        if !layout.canvas.contains(mouse) {
            self.drag = [
                (layout.add_test, Added::Test),
                (layout.add_adjust, Added::Adjust),
            ]
            .into_iter()
            .find(|(button, _)| button.contains(mouse))
            .map(|(_, added)| Drag::New(added));
            return;
        }
        self.notice = "";
        let p = camera.to_graph(mouse, scale);
        let reach = HANDLE_REACH.max(6.0 * scale as f32 / camera.unit(scale));
        if let Some((from, outlet)) = outlet_at(&self.wiring.outlets, p, reach) {
            self.drag = Some(Drag::Link { from, outlet });
        } else if let Some(node) = block_at(&self.wired, p).and_then(|id| editor.node(id)) {
            let center = center_of(node);
            let id = node.id;
            let loose = loose(&self.wired, id);
            editor.select(id);
            self.drag = Some(Drag::Block {
                id,
                from: mouse,
                grab: (p.0 - center.0, p.1 - center.1),
                loose,
                moved: false,
            });
        } else {
            self.drag = Some(Drag::Pan {
                from: mouse,
                pan: camera.pan,
                moved: false,
            });
        }
    }

    fn hold(&mut self, editor: &mut BrainEditor, mouse: Point, scale: i32) {
        let slot = self.slot();
        let Some(mut camera) = self.cameras[slot] else {
            return;
        };
        let threshold = DRAG_START * scale as f32;
        match &mut self.drag {
            Some(Drag::Pan { from, pan, moved }) => {
                *moved |= distance(*from, mouse) > threshold;
                if *moved {
                    camera.pan = (pan.0 + mouse.0 - from.0, pan.1 + mouse.1 - from.1);
                    self.cameras[slot] = Some(camera);
                }
            }
            Some(Drag::Block {
                id,
                from,
                grab,
                moved,
                ..
            }) => {
                if !*moved && distance(*from, mouse) > threshold {
                    *moved = true;
                    editor.begin_gesture();
                }
                if *moved {
                    let p = camera.to_graph(mouse, scale);
                    editor.move_node(*id, snapped((p.0 - grab.0, p.1 - grab.1)));
                }
            }
            _ => {}
        }
    }

    fn release(
        &mut self,
        editor: &mut BrainEditor,
        layout: &BrainLayout,
        mouse: Point,
        scale: i32,
    ) {
        let camera = self.camera(layout, scale);
        let over = layout.canvas.contains(mouse);
        let p = camera.to_graph(mouse, scale);
        let link = if over { self.drop_on_link(p) } else { None };
        match self.drag.take() {
            Some(Drag::Pan { moved: false, .. }) => editor.clear_selection(),
            Some(Drag::Block {
                id, moved: true, ..
            }) => {
                if let Some((from, outlet)) = link {
                    editor.insert_on_link(from, outlet, id);
                }
            }
            Some(Drag::Link { from, outlet }) if over => {
                if let Some(to) = block_at(&self.wired, p) {
                    let held = editor
                        .node(from)
                        .and_then(|node| node.next.get(outlet).copied().flatten());
                    if held != Some(to) && !editor.link(from, outlet, to) {
                        self.notice = LINK_REFUSED;
                    }
                }
            }
            Some(Drag::New(added)) => {
                let button = match added {
                    Added::Test => layout.add_test,
                    Added::Adjust => layout.add_adjust,
                };
                let middle = (
                    layout.canvas.x as f32 + layout.canvas.w as f32 / 2.0,
                    layout.canvas.y as f32 + layout.canvas.h as f32 / 2.0,
                );
                let at = if over {
                    Some(p)
                } else {
                    button
                        .contains(mouse)
                        .then(|| camera.to_graph(middle, scale))
                };
                if let Some(at) = at {
                    self.add(editor, added, snapped(at), link);
                }
            }
            _ => {}
        }
        editor.end_gesture();
    }

    fn add(
        &mut self,
        editor: &mut BrainEditor,
        added: Added,
        at: (i32, i32),
        link: Option<(u16, usize)>,
    ) {
        editor.begin_gesture();
        let id = match added {
            Added::Test => editor.add_test(at),
            Added::Adjust => editor.add_adjust(at),
        };
        match (id, link) {
            (None, _) => self.notice = TOO_MANY_BLOCKS,
            (Some(id), Some((from, outlet))) => {
                editor.insert_on_link(from, outlet, id);
            }
            (Some(_), None) => {}
        }
        editor.end_gesture();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::brain_layout::{Panels, brain_layout};
    use sf_game::{Block, Brains};

    const SCALE: i32 = 2;

    struct Page {
        view: BrainView,
        editor: BrainEditor,
        layout: BrainLayout,
    }

    impl Page {
        fn new() -> Page {
            let editor = BrainEditor::new(Brains::shipped().as_ref().clone());
            let layout = brain_layout((1280, 720), SCALE, 22, Panels::default());
            let mut view = BrainView::default();
            view.sync(&editor);
            view.camera(&layout, SCALE);
            Page {
                view,
                editor,
                layout,
            }
        }

        fn screen(&mut self, graph: Point) -> Point {
            self.view
                .camera(&self.layout, SCALE)
                .to_screen(graph, SCALE)
        }

        fn frame(&mut self, mouse: Point, down: bool, pressed: bool) -> bool {
            let input = FrameInput {
                mouse,
                left_down: down,
                left_pressed: pressed,
                ..FrameInput::default()
            };
            self.view
                .pointer_input(&mut self.editor, &self.layout, &input, SCALE)
        }

        fn drag(&mut self, from: Point, to: Point) {
            self.frame(from, true, true);
            self.frame(to, true, false);
            self.frame(to, false, false);
        }

        fn button(&self, added: Added) -> Point {
            let rect = match added {
                Added::Test => self.layout.add_test,
                Added::Adjust => self.layout.add_adjust,
            };
            (rect.x as f32 + 4.0, rect.y as f32 + 4.0)
        }

        fn link_middle(&self, from: u16) -> Point {
            let link = self
                .view
                .wiring()
                .links
                .iter()
                .find(|link| link.from == from)
                .unwrap();
            let (a, b) = (link.points[0], link.points[1]);
            ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
        }

        fn key(&mut self, key: Key, held: &[Key]) -> Option<BrainEvent> {
            let input = FrameInput {
                pressed: vec![key],
                down: held.to_vec(),
                ..FrameInput::default()
            };
            let event = self.view.keys(&mut self.editor, &input);
            self.view.sync(&self.editor);
            event
        }

        fn at(&self, id: u16) -> Point {
            center_of(self.editor.node(id).unwrap())
        }
    }

    #[test]
    fn dropping_a_new_block_on_a_link_inserts_it_in_one_step() {
        let mut page = Page::new();
        let middle = page.link_middle(1);
        let target = page.screen(middle);
        let button = page.button(Added::Test);
        page.frame(button, true, true);
        page.frame(target, true, false);
        assert_eq!(page.view.highlighted(&page.layout, SCALE), Some((1, 0)));
        page.frame(target, false, false);
        assert_eq!(page.editor.nodes().len(), 12);
        assert_eq!(page.editor.problem(), None);
        assert_eq!(page.editor.node(1).unwrap().next, vec![Some(12)]);
        assert!(page.editor.undo());
        assert!(!page.editor.is_dirty());
    }

    #[test]
    fn a_click_on_an_add_button_leaves_a_loose_block() {
        let mut page = Page::new();
        let button = page.button(Added::Adjust);
        page.drag(button, button);
        assert_eq!(page.editor.nodes().len(), 12);
        assert!(page.editor.problem().is_some());
        let elsewhere = (page.layout.panel.x as f32 + 5.0, 300.0);
        page.drag(button, elsewhere);
        assert_eq!(page.editor.nodes().len(), 12);
    }

    #[test]
    fn a_drag_from_the_diagram_keeps_the_pointer_until_released() {
        let mut page = Page::new();
        let empty = (
            page.layout.canvas.x as f32 + 3.0,
            page.layout.canvas.y as f32 + 3.0,
        );
        let button = (
            page.layout.save.x as f32 + 4.0,
            page.layout.save.y as f32 + 4.0,
        );
        assert!(!page.frame(empty, true, true));
        assert!(page.frame(button, true, false));
        assert!(page.frame(button, false, false));
        assert!(!page.frame(button, false, false));
        assert!(!page.frame(button, true, true));
        assert!(!page.frame(button, false, false));
    }

    #[test]
    fn hovering_a_block_focuses_it_before_the_selected_one() {
        let mut page = Page::new();
        assert_eq!(page.view.focus(&page.editor, &page.layout, SCALE), None);
        page.editor.select(1);
        assert_eq!(page.view.focus(&page.editor, &page.layout, SCALE), Some(1));
        let at = page.at(2);
        let target = page.screen(at);
        page.frame(target, false, false);
        assert_eq!(page.view.focus(&page.editor, &page.layout, SCALE), Some(2));
    }

    #[test]
    fn undo_and_redo_show_the_level_they_change() {
        let mut page = Page::new();
        page.view.set_tab(&mut page.editor, Tab::Fort);
        assert!(page.editor.set_tuning("destinations", 1));
        page.view.set_tab(&mut page.editor, Tab::Faible);
        page.key(Key::Z, &[Key::LeftControl]);
        assert_eq!(page.view.tab, Tab::Fort);
        assert_eq!(page.editor.level(), BotLevel::Fort);
        page.view.set_tab(&mut page.editor, Tab::Moyen);
        page.view.redo(&mut page.editor);
        assert_eq!(page.view.tab, Tab::Fort);
        assert!(page.editor.set_character(Personality::Prudent, "cover", 3));
        page.view.undo(&mut page.editor);
        assert_eq!(page.view.tab, Tab::Characters);
        page.view.undo(&mut page.editor);
        assert_eq!(page.view.tab, Tab::Fort);
    }

    #[test]
    fn a_loose_block_dragged_onto_a_link_is_inserted() {
        let mut page = Page::new();
        let id = page.editor.add_adjust((330, 380)).unwrap();
        page.view.sync(&page.editor);
        page.view.show_all();
        let from = page.screen(page.at(id));
        let middle = page.link_middle(2);
        let to = page.screen(middle);
        page.drag(from, to);
        assert_eq!(page.editor.node(2).unwrap().next, vec![Some(id)]);
        assert_eq!(page.editor.problem(), None);
    }

    #[test]
    fn dragging_a_block_moves_it_and_a_click_only_selects_it() {
        let mut page = Page::new();
        let from = page.screen(page.at(1));
        page.drag(from, (from.0 + 1.0, from.1));
        assert_eq!(page.editor.selected(), Some(1));
        assert!(!page.editor.is_dirty());
        let to = (from.0 + 40.0, from.1 + 40.0);
        page.drag(from, to);
        assert_ne!(page.at(1), (0.0, 0.0));
        assert_eq!(page.view.wiring(), &wiring(page.editor.nodes()));
        assert!(page.editor.undo());
        assert!(!page.editor.is_dirty());
    }

    #[test]
    fn dragging_an_outlet_links_it_or_says_why_not() {
        let mut page = Page::new();
        let id = page.editor.add_adjust((330, 380)).unwrap();
        page.view.sync(&page.editor);
        page.view.show_all();
        let handle = page
            .view
            .wiring()
            .outlets
            .iter()
            .find(|outlet| outlet.from == id)
            .unwrap()
            .at;
        let from = page.screen(handle);
        let code = page.screen(page.at(2));
        page.drag(from, code);
        assert_eq!(page.editor.node(id).unwrap().next, vec![Some(2)]);
        let handle = page
            .view
            .wiring()
            .outlets
            .iter()
            .find(|outlet| outlet.from == 1)
            .unwrap()
            .at;
        let from = page.screen(handle);
        let code = page.screen(page.at(4));
        page.drag(from, code);
        assert_eq!(page.view.notice, LINK_REFUSED);
        assert_eq!(page.editor.node(1).unwrap().next, vec![Some(2)]);
    }

    #[test]
    fn dragging_the_background_pans_and_the_wheel_zooms() {
        let mut page = Page::new();
        page.editor.select(1);
        let corner = (
            page.layout.canvas.x as f32 + 3.0,
            page.layout.canvas.y as f32 + 3.0,
        );
        let before = page.view.camera(&page.layout, SCALE);
        page.drag(corner, (corner.0 + 50.0, corner.1 + 20.0));
        let after = page.view.camera(&page.layout, SCALE);
        assert_eq!(after.pan, (before.pan.0 + 50.0, before.pan.1 + 20.0));
        assert_eq!(page.editor.selected(), Some(1));
        page.drag(corner, corner);
        assert_eq!(page.editor.selected(), None);
        let input = FrameInput {
            mouse: corner,
            wheel: 3.0,
            ..FrameInput::default()
        };
        page.view
            .pointer_input(&mut page.editor, &page.layout, &input, SCALE);
        assert!(page.view.camera(&page.layout, SCALE).zoom > after.zoom);
        page.view.show_all();
        assert_eq!(page.view.camera(&page.layout, SCALE), before);
    }

    #[test]
    fn keys_delete_undo_redo_and_save() {
        for delete in [Key::Delete, Key::Backspace] {
            let mut page = Page::new();
            let id = page.editor.add_test((0, 0)).unwrap();
            page.editor.select(id);
            assert_eq!(page.key(delete, &[]), None);
            assert!(page.editor.node(id).is_none());
            page.key(Key::Z, &[Key::LeftControl]);
            assert!(page.editor.node(id).is_some());
            page.key(Key::Z, &[Key::LeftControl, Key::LeftShift]);
            assert!(page.editor.node(id).is_none());
            assert_eq!(
                page.key(Key::S, &[Key::LeftControl]),
                Some(BrainEvent::Save)
            );
            page.editor.select(1);
            page.key(delete, &[]);
            assert_eq!(page.view.notice, CODE_NOT_DELETED);
        }
    }

    #[test]
    fn nothing_is_deleted_during_a_drag() {
        let mut page = Page::new();
        let id = page.editor.add_adjust((330, 380)).unwrap();
        page.view.sync(&page.editor);
        page.view.show_all();
        let from = page.screen(page.at(id));
        page.frame(from, true, true);
        page.key(Key::Delete, &[]);
        assert!(page.editor.node(id).is_some());
    }

    #[test]
    fn escape_unselects_before_leaving() {
        let mut page = Page::new();
        page.editor.select(1);
        assert!(page.view.escape(&mut page.editor));
        assert_eq!(page.editor.selected(), None);
        assert!(!page.view.escape(&mut page.editor));
    }

    #[test]
    fn the_problem_leads_to_the_faulty_block() {
        let mut page = Page::new();
        page.view.set_tab(&mut page.editor, Tab::Fort);
        let id = page.editor.add_test((900, 900)).unwrap();
        page.view.set_tab(&mut page.editor, Tab::Characters);
        page.view
            .show_problem(&mut page.editor, &page.layout, SCALE);
        assert_eq!(page.view.tab, Tab::Fort);
        assert_eq!(page.editor.selected(), Some(id));
        let middle = (
            page.layout.canvas.x as f32 + page.layout.canvas.w as f32 / 2.0,
            page.layout.canvas.y as f32 + page.layout.canvas.h as f32 / 2.0,
        );
        let shown = page.screen((900.0, 900.0));
        assert!(distance(shown, middle) < 1.0);
    }

    #[test]
    fn each_tab_edits_its_own_level() {
        let mut page = Page::new();
        for tab in Tab::ALL {
            page.view.set_tab(&mut page.editor, tab);
            if let Some(level) = tab.level() {
                assert_eq!(page.editor.level(), level);
            }
        }
        let block = page.editor.nodes()[0].block;
        assert!(matches!(block, Block::Code(_)));
    }
}
