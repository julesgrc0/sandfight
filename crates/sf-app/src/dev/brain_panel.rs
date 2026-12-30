use sf_game::{Block, Compare, Fact, Personality, SourceRef};

use crate::dev::brain_editor::{BrainEditor, Field};
use crate::dev::brain_text;

const TEST_VALUES: std::ops::RangeInclusive<i32> = -1000..=5000;
const PERCENT_STEP: i32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Tuning(String, i64),
    Character(Personality, String, i64),
    Block(u16, Block),
    OpenSource(SourceRef),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub selected: bool,
    pub op: Op,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Title(String),
    Text(String),
    Header(String),
    Stepper { shown: String, down: Op, up: Op },
    Choices(Vec<Choice>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    pub fixed: Vec<Row>,
    pub list: Vec<Row>,
}

pub struct Width<'a> {
    pub pixels: i32,
    pub measure: &'a dyn Fn(&str) -> i32,
}

impl Width<'_> {
    pub fn wrap(&self, text: &str) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match lines.last_mut() {
                Some(line) if (self.measure)(&format!("{line} {word}")) <= self.pixels => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_string()),
            }
        }
        lines
    }

    fn title(&self, rows: &mut Vec<Row>, text: &str) {
        rows.extend(self.wrap(text).into_iter().map(Row::Title));
    }

    fn text(&self, rows: &mut Vec<Row>, text: &str) {
        rows.extend(self.wrap(text).into_iter().map(Row::Text));
    }

    fn header(&self, rows: &mut Vec<Row>, text: &str) {
        rows.extend(self.wrap(text).into_iter().map(Row::Header));
    }
}

fn field_rows(
    rows: &mut Vec<Row>,
    width: &Width,
    fields: &[Field],
    op: impl Fn(&Field, i64) -> Op,
) {
    let mut group = "";
    for field in fields {
        let now = brain_text::group_name(&field.name);
        if now != group {
            group = now;
            width.header(rows, group);
        }
        width.text(rows, &field.label);
        rows.push(if field.toggle {
            let on = field.value != 0;
            Row::Choices(vec![Choice {
                label: brain_text::switch_name(on).to_string(),
                selected: on,
                op: op(field, i64::from(!on)),
            }])
        } else {
            Row::Stepper {
                shown: field.value.to_string(),
                down: op(field, field.value - field.step),
                up: op(field, field.value + field.step),
            }
        });
    }
}

fn level_sheet(editor: &BrainEditor, width: &Width) -> Sheet {
    let mut sheet = Sheet::default();
    width.title(&mut sheet.fixed, "Réglages du niveau");
    field_rows(
        &mut sheet.list,
        width,
        &editor.tuning_fields(),
        |field, value| Op::Tuning(field.name.clone(), value),
    );
    sheet
}

pub fn character_sheet(editor: &BrainEditor, personality: Personality, width: &Width) -> Sheet {
    let mut sheet = Sheet::default();
    width.title(&mut sheet.fixed, brain_text::personality_name(personality));
    field_rows(
        &mut sheet.list,
        width,
        &editor.character_fields(personality),
        |field, value| Op::Character(personality, field.name.clone(), value),
    );
    sheet
}

pub fn block_sheet(editor: &BrainEditor, width: &Width) -> Sheet {
    let Some(node) = editor.selected().and_then(|id| editor.node(id)) else {
        return level_sheet(editor, width);
    };
    let id = node.id;
    let mut sheet = Sheet::default();
    match node.block {
        Block::Code(step) => {
            let source = step.source();
            width.title(&mut sheet.fixed, brain_text::code_name(step));
            width.text(&mut sheet.fixed, brain_text::code_role(step));
            width.header(&mut sheet.fixed, source.file);
            width.header(&mut sheet.fixed, source.item);
            sheet.fixed.push(Row::Choices(vec![Choice {
                label: brain_text::OPEN_SOURCE.to_string(),
                selected: false,
                op: Op::OpenSource(source),
            }]));
        }
        Block::Test {
            fact,
            compare,
            value,
        } => {
            let test = |fact, compare, value| {
                Op::Block(
                    id,
                    Block::Test {
                        fact,
                        compare,
                        value,
                    },
                )
            };
            width.title(&mut sheet.fixed, "Test");
            width.text(
                &mut sheet.fixed,
                &brain_text::sentence(fact, compare, value),
            );
            sheet.fixed.push(Row::Choices(
                [Compare::Below, Compare::AtLeast]
                    .map(|held| Choice {
                        label: brain_text::compare_name(held).to_string(),
                        selected: held == compare,
                        op: test(fact, held, value),
                    })
                    .into(),
            ));
            let step = brain_text::value_step(fact);
            let stepped = |to: i32| {
                test(
                    fact,
                    compare,
                    to.clamp(*TEST_VALUES.start(), *TEST_VALUES.end()),
                )
            };
            sheet.fixed.push(Row::Stepper {
                shown: value.to_string(),
                down: stepped(value.saturating_sub(step)),
                up: stepped(value.saturating_add(step)),
            });
            width.header(&mut sheet.list, "Fait");
            let mut ammunition = false;
            for held in editor.allowed_facts(id) {
                if !ammunition && matches!(held, Fact::Ammo(_)) {
                    ammunition = true;
                    width.header(&mut sheet.list, "Munitions");
                }
                sheet.list.push(Row::Choices(vec![Choice {
                    label: brain_text::fact_name(held),
                    selected: held == fact,
                    op: test(held, compare, value),
                }]));
            }
        }
        Block::Adjust { dial, percent } => {
            let adjust = |dial, percent| Op::Block(id, Block::Adjust { dial, percent });
            width.title(&mut sheet.fixed, "Réglage");
            width.text(
                &mut sheet.fixed,
                &brain_text::adjust_sentence(dial, percent),
            );
            sheet.fixed.push(Row::Stepper {
                shown: format!("{percent} %"),
                down: adjust(dial, percent - PERCENT_STEP),
                up: adjust(dial, percent + PERCENT_STEP),
            });
            width.header(&mut sheet.list, "Cadran");
            sheet
                .list
                .extend(editor.allowed_dials(id).into_iter().map(|held| {
                    Row::Choices(vec![Choice {
                        label: brain_text::dial_name(held),
                        selected: held == dial,
                        op: adjust(held, percent),
                    }])
                }));
        }
    }
    sheet
}

pub fn apply(editor: &mut BrainEditor, op: &Op) -> Option<SourceRef> {
    match op {
        Op::Tuning(name, value) => {
            editor.set_tuning(name, *value);
        }
        Op::Character(personality, name, value) => {
            editor.set_character(*personality, name, *value);
        }
        Op::Block(id, block) => {
            editor.set_block(*id, *block);
        }
        Op::OpenSource(source) => return Some(*source),
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::{Brains, CodeStep};

    fn measure(text: &str) -> i32 {
        text.chars().count() as i32 * 6
    }

    const WIDTH: Width = Width {
        pixels: 172,
        measure: &measure,
    };

    fn editor() -> BrainEditor {
        BrainEditor::new(Brains::shipped().as_ref().clone())
    }

    fn choices(rows: &[Row]) -> Vec<&Choice> {
        rows.iter()
            .filter_map(|row| match row {
                Row::Choices(choices) => Some(choices),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn wrapping_keeps_every_word() {
        let text = "Vérifie que le tir ne blesse pas son camp, jamais, vraiment jamais.";
        let lines = WIDTH.wrap(text);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), text);
        assert!(lines.iter().all(|line| measure(line) <= WIDTH.pixels));
    }

    #[test]
    fn without_a_selection_the_level_tuning_is_listed_by_group() {
        let editor = editor();
        let sheet = block_sheet(&editor, &WIDTH);
        let steppers = sheet
            .list
            .iter()
            .filter(|row| matches!(row, Row::Stepper { .. }))
            .count();
        let switches = choices(&sheet.list).len();
        assert_eq!(steppers + switches, editor.tuning_fields().len());
        let headers = sheet
            .list
            .iter()
            .filter(|row| matches!(row, Row::Header(_)))
            .count();
        assert!(headers >= 4);
    }

    #[test]
    fn a_code_block_only_offers_its_source() {
        let mut editor = editor();
        assert!(editor.select(1));
        let sheet = block_sheet(&editor, &WIDTH);
        assert!(sheet.list.is_empty());
        let offered = choices(&sheet.fixed);
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].op, Op::OpenSource(CodeStep::Assess.source()));
        let op = offered[0].op.clone();
        assert_eq!(apply(&mut editor, &op), Some(CodeStep::Assess.source()));
        assert!(!editor.is_dirty());
    }

    #[test]
    fn a_test_offers_only_the_allowed_facts_and_edits_its_block() {
        let mut editor = editor();
        let test = editor.add_test((0, 0)).unwrap();
        assert!(editor.insert_on_link(1, 0, test));
        let sheet = block_sheet(&editor, &WIDTH);
        assert_eq!(choices(&sheet.list).len(), editor.allowed_facts(test).len());
        let danger = choices(&sheet.list)
            .into_iter()
            .find(|choice| choice.label == brain_text::fact_name(Fact::Danger))
            .unwrap()
            .op
            .clone();
        apply(&mut editor, &danger);
        let sheet = block_sheet(&editor, &WIDTH);
        let up = sheet
            .fixed
            .iter()
            .find_map(|row| match row {
                Row::Stepper { up, .. } => Some(up.clone()),
                _ => None,
            })
            .unwrap();
        apply(&mut editor, &up);
        assert_eq!(
            editor.node(test).unwrap().block,
            Block::Test {
                fact: Fact::Danger,
                compare: Compare::Below,
                value: 55
            }
        );
    }

    #[test]
    fn a_dial_offers_only_the_allowed_dials() {
        let mut editor = editor();
        let adjust = editor.add_adjust((0, 0)).unwrap();
        assert!(editor.insert_on_link(3, 0, adjust));
        let sheet = block_sheet(&editor, &WIDTH);
        assert_eq!(
            choices(&sheet.list).len(),
            editor.allowed_dials(adjust).len()
        );
    }

    #[test]
    fn each_character_lists_its_fields() {
        let mut editor = editor();
        for personality in Personality::ALL {
            let sheet = character_sheet(&editor, personality, &WIDTH);
            let steppers: Vec<&Row> = sheet
                .list
                .iter()
                .filter(|row| matches!(row, Row::Stepper { .. }))
                .collect();
            assert_eq!(steppers.len(), editor.character_fields(personality).len());
            let Row::Stepper { up, .. } = steppers[0] else {
                unreachable!()
            };
            let up = up.clone();
            apply(&mut editor, &up);
        }
        assert!(editor.is_dirty());
    }
}
