use super::*;
use sf_assets::parse_sprites;
use sf_core::IRect;

const W: Ink = Ink::Key('w');

fn editor() -> SpriteEditor {
    let sprites =
        parse_sprites("sprite dot 5 4 2\n1....\n.2...\n.....\n.....\n.....\n.....\n.....\n.....\n")
            .unwrap();
    let mut editor = SpriteEditor::new(vec![SpriteFile {
        path: "data/sprites/test.sfs",
        sprites,
    }]);
    editor.set_ink(W);
    editor
}

fn art(editor: &SpriteEditor) -> String {
    let sprite = editor.sprite();
    sprite.frames[editor.frame()]
        .chunks(sprite.width as usize)
        .map(|row| {
            row.iter()
                .map(|pixel| match pixel {
                    Pixel::Clear => '.',
                    Pixel::TeamLight => '1',
                    Pixel::TeamBase => '2',
                    Pixel::TeamDark => '3',
                    Pixel::Color(color) => palette_key(*color).unwrap_or('?'),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

const START: &str = "1..../.2.../...../.....";

fn one_step(editor: &mut SpriteEditor, expected: &str) {
    assert_eq!(art(editor), expected);
    assert_eq!(editor.history_len(), 1);
    assert!(editor.undo());
    assert_eq!(art(editor), START);
    assert!(editor.can_redo());
    assert!(editor.redo());
    assert_eq!(art(editor), expected);
    assert!(!editor.can_redo());
}

#[test]
fn drawing_after_an_undo_empties_the_redo_stack() {
    let mut editor = editor();
    assert!(editor.stamp(&[(4, 3)]));
    assert!(editor.undo());
    editor.begin_stroke();
    editor.paint(3, 3);
    editor.end_stroke();
    assert!(!editor.can_redo());
    assert!(!editor.redo());
}

#[test]
fn redo_is_capped_with_the_history() {
    let mut editor = editor();
    for index in 0..MAX_HISTORY + 6 {
        editor.set_ink(if index % 2 == 0 { W } else { Ink::Clear });
        editor.stamp(&[(4, 3)]);
    }
    let mut undone = 0;
    while editor.undo() {
        undone += 1;
    }
    let mut redone = 0;
    while editor.redo() {
        redone += 1;
    }
    assert_eq!((undone, redone), (MAX_HISTORY, MAX_HISTORY));
}

#[test]
fn a_stamp_is_one_step() {
    let mut editor = editor();
    assert!(editor.stamp(&[(2, 0), (3, 0), (9, 9)]));
    one_step(&mut editor, "1.ww./.2.../...../.....");
}

#[test]
fn the_brush_size_and_symmetry_widen_a_stamp() {
    let mut editor = editor();
    editor.set_brush(Brush {
        size: 2,
        symmetry: Symmetry::Both,
        outline_only: true,
    });
    assert!(editor.stamp(&[(0, 0)]));
    one_step(&mut editor, "ww.ww/ww.ww/ww.ww/ww.ww");
}

#[test]
fn a_single_axis_mirrors_one_way() {
    let mut editor = editor();
    editor.set_brush(Brush {
        symmetry: Symmetry::Vertical,
        ..Brush::default()
    });
    editor.stamp(&[(1, 3)]);
    assert_eq!(art(&editor), "1..../.2.../...../.w.w.");
    editor.undo();
    editor.set_brush(Brush {
        symmetry: Symmetry::Horizontal,
        ..Brush::default()
    });
    editor.stamp(&[(2, 3)]);
    assert_eq!(art(&editor), "1.w../.2.../...../..w..");
}

#[test]
fn fill_stops_at_the_four_neighbour_border() {
    let mut editor = editor();
    editor.stamp(&[(0, 2), (1, 2), (2, 1), (2, 0)]);
    assert!(editor.fill(1, 0));
    assert_eq!(art(&editor), "1ww../.2w../ww.../.....");
    assert!(editor.undo());
    assert_eq!(art(&editor), "1.w../.2w../ww.../.....");
    assert!(editor.redo());
    assert_eq!(art(&editor), "1ww../.2w../ww.../.....");
    assert!(!editor.fill(1, 0));
    assert!(!editor.fill(9, 0));
}

#[test]
fn replacing_an_ink_covers_one_frame_or_all_of_them() {
    let mut editor = editor();
    assert!(editor.replace_ink(Ink::Clear, Ink::TeamDark));
    one_step(&mut editor, "13333/32333/33333/33333");
    editor.set_frame(1);
    assert_eq!(art(&editor), "...../...../...../.....");
    editor.set_all_frames(true);
    assert!(editor.replace_ink(Ink::Clear, W));
    assert_eq!(art(&editor), "wwwww/wwwww/wwwww/wwwww");
    assert!(editor.undo());
    assert_eq!(art(&editor), "...../...../...../.....");
}

#[test]
fn shapes_follow_the_tool_and_the_outline_option() {
    let mut editor = editor();
    editor.set_tool(Tool::Line);
    assert!(editor.draw_shape((2, 0), (4, 2), false));
    one_step(&mut editor, "1.w../.2.w./....w/.....");
    editor.undo();
    editor.set_tool(Tool::Rectangle);
    editor.draw_shape((2, 0), (4, 2), false);
    assert_eq!(art(&editor), "1.www/.2w.w/..www/.....");
    editor.undo();
    editor.set_brush(Brush {
        outline_only: false,
        size: 3,
        ..Brush::default()
    });
    editor.draw_shape((2, 0), (4, 2), false);
    assert_eq!(art(&editor), "1.www/.2www/..www/.....");
}

#[test]
fn a_shape_preview_changes_nothing() {
    let mut editor = editor();
    editor.set_tool(Tool::Ellipse);
    assert!(!editor.shape_cells((0, 0), (4, 3), false).is_empty());
    assert_eq!(art(&editor), START);
    assert_eq!(editor.history_len(), 0);
}

#[test]
fn a_selection_is_clipped_to_the_sprite() {
    let mut editor = editor();
    editor.select(IRect::new(-3, -3, 1, 9));
    assert_eq!(editor.selection(), Some(IRect::new(0, 0, 1, 3)));
    editor.select(IRect::new(7, 0, 9, 1));
    assert_eq!(editor.selection(), None);
    assert!(!editor.copy());
    assert!(!editor.cut());
    assert!(!editor.erase());
}

#[test]
fn cut_is_one_step_and_paste_skips_clear_pixels() {
    let mut editor = editor();
    editor.select(IRect::new(0, 0, 1, 1));
    assert!(editor.cut());
    one_step(&mut editor, "...../...../...../.....");
    editor.stamp(&[(4, 3)]);
    assert!(editor.paste((3, 2)));
    assert_eq!(art(&editor), "...../...../...1./....2");
    assert_eq!(editor.selection(), Some(IRect::new(3, 2, 4, 3)));
    assert!(editor.undo());
    assert_eq!(art(&editor), "...../...../...../....w");
    assert!(editor.redo());
    assert_eq!(art(&editor), "...../...../...1./....2");
}

#[test]
fn paste_is_cut_at_the_edges_and_reaches_other_frames_and_sprites() {
    let mut editor = editor();
    assert!(!editor.paste((0, 0)));
    editor.select(IRect::new(0, 0, 4, 3));
    assert!(editor.copy());
    assert_eq!(editor.clipboard_origin(), Some((0, 0)));
    editor.set_frame(1);
    assert!(editor.paste((4, 3)));
    assert_eq!(art(&editor), "...../...../...../....1");
    assert!(editor.paste((-1, -1)));
    assert_eq!(art(&editor), "2..../...../...../....1");
    assert!(!editor.paste((20, 20)));

    let mut files = sf_assets::sprite_files();
    files.truncate(2);
    let mut editor = SpriteEditor::new(files);
    let width = editor.sprite().width as i32;
    let height = editor.sprite().height as i32;
    editor.select(IRect::new(0, 0, width - 1, height - 1));
    editor.copy();
    editor.open(1, 0);
    assert_eq!(editor.selection(), None);
    editor.paste((0, 0));
    assert!(editor.history_len() <= 1);
}

#[test]
fn erasing_clears_the_selection_in_one_step() {
    let mut editor = editor();
    editor.select(IRect::new(1, 0, 4, 3));
    assert!(editor.erase());
    one_step(&mut editor, "1..../...../...../.....");
}

#[test]
fn nudging_a_selection_keeps_it_inside_the_sprite() {
    let mut editor = editor();
    editor.select(IRect::new(1, 1, 1, 1));
    assert!(editor.nudge(9, 1));
    assert_eq!(editor.selection(), Some(IRect::new(4, 2, 4, 2)));
    one_step(&mut editor, "1..../...../....2/.....");
    assert!(!editor.nudge(1, 0));
}

#[test]
fn nudging_without_a_selection_moves_the_image_in_all_frames_on_demand() {
    let mut editor = editor();
    editor.set_frame(1);
    editor.stamp(&[(0, 0)]);
    editor.set_frame(0);
    editor.set_all_frames(true);
    assert!(editor.nudge(1, 0));
    assert_eq!(art(&editor), ".1.../..2../...../.....");
    editor.set_frame(1);
    assert_eq!(art(&editor), ".w.../...../...../.....");
    assert!(editor.undo());
    assert_eq!(art(&editor), "w..../...../...../.....");
    assert!(editor.redo());
    assert_eq!(art(&editor), ".w.../...../...../.....");
}

#[test]
fn flipping_mirrors_the_selection_or_the_frame() {
    let mut editor = editor();
    assert!(editor.flip(Axis::Horizontal));
    one_step(&mut editor, "....1/...2./...../.....");
    editor.undo();
    assert!(editor.flip(Axis::Vertical));
    assert_eq!(art(&editor), "...../...../.2.../1....");
    editor.undo();
    editor.select(IRect::new(0, 0, 1, 1));
    assert!(editor.flip(Axis::Horizontal));
    assert_eq!(art(&editor), ".1.../2..../...../.....");
}

#[test]
fn dragging_a_selection_is_one_step_and_restores_what_it_crossed() {
    let mut editor = editor();
    editor.stamp(&[(2, 0)]);
    editor.select(IRect::new(0, 0, 0, 0));
    editor.begin_stroke();
    editor.drag_selection(2, 0);
    editor.drag_selection(4, 0);
    editor.end_stroke();
    assert_eq!(art(&editor), "..w.1/.2.../...../.....");
    assert_eq!(editor.history_len(), 2);
    assert!(editor.undo());
    assert_eq!(art(&editor), "1.w../.2.../...../.....");
    assert_eq!(editor.selection(), Some(IRect::new(0, 0, 0, 0)));
}

fn frames_marked() -> SpriteEditor {
    let mut editor = editor();
    for (frame, key) in ['w', 'k'].into_iter().enumerate() {
        editor.set_frame(frame);
        editor.set_ink(Ink::Key(key));
        editor.stamp(&[(0, 0)]);
    }
    editor.set_frame(0);
    editor
}

fn corner(editor: &mut SpriteEditor) -> Vec<char> {
    let kept = editor.frame();
    let keys = (0..editor.frame_count())
        .map(|frame| {
            editor.set_frame(frame);
            match editor.pixel_at(0, 0) {
                Some(Pixel::Color(color)) => palette_key(color).unwrap_or('?'),
                _ => '.',
            }
        })
        .collect();
    editor.set_frame(kept);
    keys
}

#[test]
fn durations_start_at_the_usual_cadence_and_stay_unwritten() {
    let mut editor = editor();
    assert_eq!(editor.durations(), [8, 8]);
    assert!(editor.sprite().timing.is_empty());
    assert!(!editor.set_duration(0, 8));
    assert!(editor.set_duration(1, 20));
    assert_eq!(editor.sprite().timing, [8, 20]);
    assert!(editor.set_duration(1, 8));
    assert!(editor.sprite().timing.is_empty());
    assert!(!editor.is_dirty());
}

#[test]
fn a_duration_stays_between_1_and_120_and_can_be_given_to_every_frame() {
    let mut editor = editor();
    assert!(editor.set_duration(0, 0));
    assert_eq!(editor.duration(0), 1);
    assert!(editor.set_duration(0, 250));
    assert_eq!(editor.duration(0), 120);
    assert!(editor.set_all_durations(5));
    assert_eq!(editor.sprite().timing, [5, 5]);
    assert!(editor.undo());
    assert_eq!(editor.durations(), [120, 8]);
    assert!(editor.redo());
    assert_eq!(editor.durations(), [5, 5]);
}

#[test]
fn a_dragged_duration_is_one_undo_step() {
    let mut editor = editor();
    editor.begin_stroke();
    editor.set_duration(0, 10);
    editor.set_duration(0, 14);
    assert!(editor.is_stroking());
    editor.end_stroke();
    assert_eq!(editor.history_len(), 1);
    editor.undo();
    assert!(editor.sprite().timing.is_empty());
}

#[test]
fn frame_operations_keep_the_durations_aligned() {
    let mut editor = frames_marked();
    editor.set_duration(0, 3);
    editor.set_duration(1, 30);
    assert!(editor.duplicate_frame());
    assert_eq!(editor.durations(), [3, 3, 30]);
    assert!(editor.add_frame());
    editor.set_duration(2, 9);
    assert_eq!(editor.durations(), [3, 3, 9, 30]);
    assert!(editor.delete_frame());
    assert_eq!(editor.durations(), [3, 3, 30]);
    editor.set_frame(2);
    assert!(editor.move_frame(-1));
    assert_eq!(editor.durations(), [3, 30, 3]);
    assert_eq!(corner(&mut editor), ['w', 'k', 'w']);
    while editor.undo() {}
    assert!(editor.sprite().timing.is_empty());
    assert_eq!(editor.frame_count(), 2);
}

#[test]
fn a_frame_moves_to_any_place_with_its_duration() {
    let mut editor = frames_marked();
    editor.set_duration(1, 30);
    editor.duplicate_frame();
    assert_eq!(corner(&mut editor), ['w', 'w', 'k']);
    assert!(editor.move_frame_to(2, 0));
    assert_eq!(corner(&mut editor), ['k', 'w', 'w']);
    assert_eq!(editor.durations(), [30, 8, 8]);
    assert_eq!(editor.frame(), 0);
    assert!(!editor.move_frame_to(1, 1));
    assert!(!editor.move_frame_to(0, 3));
    assert!(editor.undo());
    assert_eq!(editor.durations(), [8, 8, 30]);
}
