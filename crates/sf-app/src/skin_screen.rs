use crate::compact_plan::{compact_button, compact_plan, is_compact};
use crate::layout::Rect;
use crate::menu_plan::{EDGE, MenuMetrics};
use crate::particles::XorShift;
use sf_assets::Team;
use sf_assets::skin::{Canopy, FALL_HEIGHT, FALL_WIDTH, Headgear, Outfit, Skin, Visor};

pub const WIDE_ZOOM: i32 = 3;
const ICON_SLOT: i32 = 6 + 16;
pub const SHUFFLE_LABEL: &str = "Aléatoire";
pub const COMPACT_SHUFFLE_WIDTH: i32 = 88;
const COMPACT_CAPTION_WIDTH: i32 = 170;
const COMPACT_ZOOM: i32 = 2;
const CARD_WIDTH: i32 = 380;
const PREVIEW_COLUMN: i32 = 64;
const CARD_PAD: i32 = 8;
const SWATCH_COLUMNS: i32 = 8;
pub const SPRITE_COLUMNS: i32 = 8;
pub const SPRITE_ROWS: i32 = 14;
pub const FALL_COLUMNS: i32 = FALL_WIDTH as i32;
pub const FALL_ROWS: i32 = FALL_HEIGHT as i32;
const OPTION_ROWS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptionRow {
    pub previous: Rect,
    pub label: Rect,
    pub next: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkinLayout {
    pub compact: bool,
    pub card: Option<Rect>,
    pub title: Rect,
    pub back: Rect,
    pub preview: Rect,
    pub zoom: i32,
    pub swatches: [Rect; 8],
    pub rows: [OptionRow; OPTION_ROWS],
    pub shuffle: Rect,
    pub confirm: Rect,
}

impl SkinLayout {
    pub fn targets(&self) -> Vec<Rect> {
        let mut targets = vec![self.back, self.shuffle, self.confirm];
        targets.extend(self.swatches);
        for row in &self.rows {
            targets.extend([row.previous, row.next]);
        }
        targets
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatCell {
    pub label: Rect,
    pub skin_button: Rect,
    pub preview: Rect,
}

pub fn seat_cell(cell: Rect, metrics: &MenuMetrics) -> SeatCell {
    let scale = metrics.scale;
    let gap = metrics.gap() * scale;
    let skin_button = Rect {
        x: cell.x + cell.w - cell.h,
        y: cell.y,
        w: cell.h,
        h: cell.h,
    };
    let label = Rect {
        x: cell.x,
        y: cell.y,
        w: (cell.w - cell.h - gap).max(0),
        h: cell.h,
    };
    let preview_height = SPRITE_ROWS * scale;
    let preview = Rect {
        x: label.x + gap,
        y: cell.y + (cell.h - preview_height) / 2,
        w: SPRITE_COLUMNS * scale,
        h: preview_height,
    };
    SeatCell {
        label,
        skin_button,
        preview,
    }
}

fn option_rows(
    x: i32,
    width: i32,
    top: i32,
    button: i32,
    metrics: &MenuMetrics,
) -> [OptionRow; OPTION_ROWS] {
    let scale = metrics.scale;
    let gap = metrics.gap() * scale;
    std::array::from_fn(|index| {
        let y = top + index as i32 * (button + gap);
        OptionRow {
            previous: Rect {
                x,
                y,
                w: button,
                h: button,
            },
            label: Rect {
                x: x + button + gap,
                y,
                w: (width - 2 * (button + gap)).max(0),
                h: button,
            },
            next: Rect {
                x: x + width - button,
                y,
                w: button,
                h: button,
            },
        }
    })
}

fn swatch_row(x: i32, width: i32, y: i32, button: i32, metrics: &MenuMetrics) -> Vec<Rect> {
    let scale = metrics.scale;
    let gap = metrics.gap() * scale;
    let each = (width - gap * (SWATCH_COLUMNS - 1)) / SWATCH_COLUMNS;
    (0..SWATCH_COLUMNS)
        .map(|column| Rect {
            x: x + column * (each + gap),
            y,
            w: each,
            h: button,
        })
        .collect()
}

fn compact_layout(screen: (i32, i32), metrics: MenuMetrics) -> SkinLayout {
    let scale = metrics.scale;
    let button = compact_button(screen, metrics) * scale;
    let gap = metrics.gap() * scale;
    let plan = compact_plan(screen, metrics, false, true);
    let body = plan.body;
    let options = COMPACT_CAPTION_WIDTH * scale + 2 * (button + gap);
    let left = (body.w / 4).max((COMPACT_SHUFFLE_WIDTH * scale).min(body.w - 2 * gap - options));
    let right_x = body.x + left + 2 * gap;
    let right_width = body.w - left - 2 * gap;
    let swatches = swatch_row(right_x, right_width, body.y, button, &metrics);
    SkinLayout {
        compact: true,
        card: None,
        title: plan.title,
        back: plan.back,
        preview: Rect {
            x: body.x,
            y: body.y,
            w: left,
            h: (body.h - button - gap).max(0),
        },
        zoom: COMPACT_ZOOM * scale,
        swatches: std::array::from_fn(|index| swatches[index]),
        rows: option_rows(
            right_x,
            right_width,
            body.y + button + gap,
            button,
            &metrics,
        ),
        shuffle: Rect {
            x: body.x,
            y: body.y + body.h - button,
            w: left,
            h: button,
        },
        confirm: plan.action.unwrap_or(plan.back),
    }
}

fn wide_layout(screen: (i32, i32), metrics: MenuMetrics) -> SkinLayout {
    let scale = metrics.scale;
    let gap = metrics.gap() * scale;
    let pad = CARD_PAD * scale;
    let roomy = metrics.button() * scale;
    let button = if 7 * (roomy + gap) + 2 * pad <= screen.1 {
        roomy
    } else {
        metrics.compact_button() * scale
    };
    let width = (CARD_WIDTH * scale).min(screen.0 - 2 * EDGE * scale);
    let height = 7 * button + 7 * gap + 2 * pad;
    let card = Rect {
        x: (screen.0 - width) / 2,
        y: ((screen.1 - height) / 2).max(0),
        w: width,
        h: height,
    };
    let inner_x = card.x + pad;
    let inner_width = card.w - 2 * pad;
    let preview_width = PREVIEW_COLUMN * scale;
    let right_x = inner_x + preview_width + gap;
    let right_width = inner_width - preview_width - gap;
    let title_y = card.y + pad;
    let first_y = title_y + button + 2 * gap;
    let buttons_y = first_y + 5 * (button + gap);
    let swatches = swatch_row(right_x, right_width, first_y, button, &metrics);
    let buttons_each = (inner_width - 2 * gap) / 3;
    let bottom = |column: i32| Rect {
        x: inner_x + column * (buttons_each + gap),
        y: buttons_y,
        w: if column == 2 {
            inner_width - 2 * (buttons_each + gap)
        } else {
            buttons_each
        },
        h: button,
    };
    SkinLayout {
        compact: false,
        card: Some(card),
        title: Rect {
            x: card.x,
            y: title_y,
            w: card.w,
            h: button,
        },
        back: bottom(1),
        preview: Rect {
            x: inner_x,
            y: first_y,
            w: preview_width,
            h: 5 * (button + gap) - gap,
        },
        zoom: WIDE_ZOOM * scale,
        swatches: std::array::from_fn(|index| swatches[index]),
        rows: option_rows(
            right_x,
            right_width,
            first_y + button + gap,
            button,
            &metrics,
        ),
        shuffle: bottom(0),
        confirm: bottom(2),
    }
}

pub fn icon_side_label<'a>(
    label: &'a str,
    button: &Rect,
    metrics: MenuMetrics,
    text_width: i32,
) -> &'a str {
    let inset = metrics.text_pad().max(ICON_SLOT) * metrics.scale;
    if text_width <= button.w - 2 * inset {
        label
    } else {
        ""
    }
}

impl SkinLayout {
    pub fn shifted(mut self, dx: i32, dy: i32) -> SkinLayout {
        let moved = |rect: Rect| rect.shifted(dx, dy);
        self.card = self.card.map(moved);
        self.title = moved(self.title);
        self.back = moved(self.back);
        self.preview = moved(self.preview);
        self.swatches = self.swatches.map(moved);
        for row in &mut self.rows {
            row.previous = moved(row.previous);
            row.label = moved(row.label);
            row.next = moved(row.next);
        }
        self.shuffle = moved(self.shuffle);
        self.confirm = moved(self.confirm);
        self
    }
}

pub fn skin_layout(screen: (i32, i32), metrics: MenuMetrics) -> SkinLayout {
    if is_compact(screen, metrics) {
        compact_layout(screen, metrics)
    } else {
        wide_layout(screen, metrics)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinEdit {
    Color(Team),
    Headgear(i32),
    Visor(i32),
    Outfit(i32),
    Canopy(i32),
}

pub fn shows_canopy(edit: SkinEdit) -> bool {
    matches!(edit, SkinEdit::Canopy(_))
}

fn stepped<T: Copy + PartialEq>(all: &[T], current: T, delta: i32) -> T {
    let count = all.len() as i32;
    let index = all.iter().position(|value| *value == current).unwrap_or(0) as i32;
    all[(index + delta).rem_euclid(count) as usize]
}

pub fn apply_edit(skin: Skin, edit: SkinEdit) -> Skin {
    match edit {
        SkinEdit::Color(color) => Skin { color, ..skin },
        SkinEdit::Headgear(delta) => Skin {
            headgear: stepped(&Headgear::ALL, skin.headgear, delta),
            ..skin
        },
        SkinEdit::Visor(delta) => Skin {
            visor: stepped(&Visor::ALL, skin.visor, delta),
            ..skin
        },
        SkinEdit::Outfit(delta) => Skin {
            outfit: stepped(&Outfit::ALL, skin.outfit, delta),
            ..skin
        },
        SkinEdit::Canopy(delta) => Skin {
            canopy: stepped(&Canopy::ALL, skin.canopy, delta),
            ..skin
        },
    }
}

fn pick<T: Copy>(all: &[T], rng: &mut XorShift) -> T {
    all[rng.next_u32() as usize % all.len()]
}

pub fn random_skin(current: Skin, rng: &mut XorShift) -> Skin {
    let candidate = Skin {
        color: pick(&Team::ALL, rng),
        headgear: pick(&Headgear::ALL, rng),
        visor: pick(&Visor::ALL, rng),
        outfit: pick(&Outfit::ALL, rng),
        canopy: pick(&Canopy::ALL, rng),
    };
    if candidate == current {
        apply_edit(candidate, SkinEdit::Headgear(1))
    } else {
        candidate
    }
}

pub fn option_captions(skin: &Skin) -> [String; OPTION_ROWS] {
    [
        format!("Couvre-chef : {}", skin.headgear.name_fr()),
        format!("Visière : {}", skin.visor.name_fr()),
        format!("Tenue : {}", skin.outfit.name_fr()),
        format!("Parachute : {}", skin.canopy.name_fr()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::ui_scale;

    const SCREENS: [(i32, i32); 6] = [
        (844, 390),
        (740, 360),
        (667, 375),
        (640, 360),
        (800, 600),
        (1280, 720),
    ];

    fn inside(rect: &Rect, screen: (i32, i32)) -> bool {
        rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= screen.0 && rect.y + rect.h <= screen.1
    }

    fn metrics_for(screen: (i32, i32), coarse: bool) -> MenuMetrics {
        MenuMetrics {
            scale: ui_scale(screen, coarse),
            coarse,
        }
    }

    #[test]
    fn skins_editor_fits_every_screen() {
        for screen in SCREENS {
            for coarse in [false, true] {
                let metrics = metrics_for(screen, coarse);
                let layout = skin_layout(screen, metrics);
                let targets = layout.targets();
                for target in &targets {
                    assert!(inside(target, screen), "{screen:?} {coarse} {target:?}");
                    if coarse {
                        assert!(
                            target.w.min(target.h) >= 22 * metrics.scale,
                            "{screen:?} {target:?}"
                        );
                    }
                }
                for (index, a) in targets.iter().enumerate() {
                    for b in &targets[index + 1..] {
                        assert!(!a.intersects(b), "{screen:?} {coarse} {a:?} {b:?}");
                    }
                }
                for row in &layout.rows {
                    assert!(inside(&row.label, screen), "{screen:?} {:?}", row.label);
                    assert!(!row.label.intersects(&row.previous));
                    assert!(!row.label.intersects(&row.next));
                }
                assert!(inside(&layout.preview, screen), "{screen:?}");
                assert!(inside(&layout.title, screen), "{screen:?}");
                assert!(layout.zoom >= 2 * metrics.scale);
                assert_eq!(layout.rows.len(), 4);
                assert!(
                    FALL_COLUMNS * layout.zoom <= layout.preview.w
                        && FALL_ROWS * layout.zoom <= layout.preview.h,
                    "{screen:?} {coarse} {:?}",
                    layout.preview
                );
            }
        }
    }

    #[test]
    fn compact_editor_is_a_bar_with_a_left_preview() {
        for screen in [(844, 390), (740, 360), (667, 375)] {
            let metrics = metrics_for(screen, true);
            let layout = skin_layout(screen, metrics);
            assert!(layout.compact, "{screen:?}");
            assert!(layout.back.x < screen.0 / 2);
            assert!(layout.confirm.x > screen.0 / 2);
            assert!(layout.preview.x + layout.preview.w <= layout.swatches[0].x);
            assert_eq!(layout.zoom, 4);
        }
    }

    #[test]
    fn captions_fit_their_labels_on_every_screen() {
        let font = sf_assets::Font::load();
        for screen in SCREENS {
            for coarse in [false, true] {
                let metrics = metrics_for(screen, coarse);
                let layout = skin_layout(screen, metrics);
                for headgear in Headgear::ALL {
                    for visor in Visor::ALL {
                        for outfit in Outfit::ALL {
                            for canopy in Canopy::ALL {
                                let skin = Skin {
                                    color: Team::Red,
                                    headgear,
                                    visor,
                                    outfit,
                                    canopy,
                                };
                                let captions = option_captions(&skin);
                                for (caption, row) in captions.iter().zip(&layout.rows) {
                                    let (width, _) = font.measure(caption);
                                    assert!(
                                        width as i32 * metrics.scale <= row.label.w,
                                        "{screen:?} {coarse} {caption} {width} {}",
                                        row.label.w
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn seat_cells_keep_label_preview_and_button_apart() {
        for screen in SCREENS {
            for coarse in [false, true] {
                let metrics = metrics_for(screen, coarse);
                let scale = metrics.scale;
                let cell = Rect {
                    x: 10,
                    y: 10,
                    w: 200 * scale,
                    h: metrics.button() * scale,
                };
                let seat = seat_cell(cell, &metrics);
                assert!(!seat.label.intersects(&seat.skin_button));
                assert!(seat.skin_button.h >= if coarse { 22 * scale } else { 0 });
                assert_eq!(seat.skin_button.w, seat.skin_button.h);
                assert!(seat.preview.x >= seat.label.x);
                assert!(seat.preview.x + seat.preview.w <= seat.label.x + seat.label.w);
                assert!(seat.preview.y >= cell.y);
                assert!(seat.preview.y + seat.preview.h <= cell.y + cell.h);
                assert!(!seat.preview.intersects(&seat.skin_button));
            }
        }
    }

    #[test]
    fn edits_step_and_wrap() {
        let skin = Skin::default_for(0);
        let last = apply_edit(skin, SkinEdit::Headgear(-1));
        assert_eq!(last.headgear, Headgear::Chantier);
        assert_eq!(apply_edit(last, SkinEdit::Headgear(1)), skin);
        assert_eq!(apply_edit(skin, SkinEdit::Visor(1)).visor, Visor::Azur);
        assert_eq!(apply_edit(skin, SkinEdit::Outfit(-1)).outfit, Outfit::Acier);
        assert_eq!(
            apply_edit(skin, SkinEdit::Canopy(-1)).canopy,
            Canopy::Fantome
        );
        assert_eq!(apply_edit(skin, SkinEdit::Canopy(1)).canopy, Canopy::Equipe);
        assert_eq!(
            apply_edit(skin, SkinEdit::Color(Team::Pink)).color,
            Team::Pink
        );
    }

    #[test]
    fn the_fourth_row_names_the_canopy() {
        let skin = Skin::default_for(0);
        assert_eq!(option_captions(&skin)[3], "Parachute : Classique");
    }

    #[test]
    fn only_a_canopy_edit_shows_the_canopy() {
        assert!(shows_canopy(SkinEdit::Canopy(1)));
        for edit in [
            SkinEdit::Color(Team::Red),
            SkinEdit::Headgear(1),
            SkinEdit::Visor(1),
            SkinEdit::Outfit(1),
        ] {
            assert!(!shows_canopy(edit), "{edit:?}");
        }
    }

    #[test]
    fn random_skin_draws_the_canopy() {
        let start = Skin::default_for(0);
        let drawn: std::collections::HashSet<Canopy> = (0..200)
            .map(|seed| random_skin(start, &mut XorShift::new(seed)).canopy)
            .collect();
        assert_eq!(drawn.len(), Canopy::ALL.len());
    }

    #[test]
    fn random_skin_changes_something() {
        let mut current = Skin::default_for(0);
        for seed in 0..200 {
            let mut rng = XorShift::new(seed);
            let next = random_skin(current, &mut rng);
            assert_ne!(next, current, "{seed}");
            current = next;
        }
    }
}
