use super::{MAX_HISTORY, SpriteEditor};
use sf_assets::SheetSprite;
use sf_core::IRect;
use std::collections::VecDeque;

pub(super) struct Step {
    file: usize,
    sprite: usize,
    before: SheetSprite,
    selection: Option<IRect>,
}

pub(super) struct Stroke {
    pub(super) before: SheetSprite,
    pub(super) selection: Option<IRect>,
}

#[derive(Default)]
pub(super) struct History {
    past: VecDeque<Step>,
    future: Vec<Step>,
}

impl SpriteEditor {
    pub fn history_len(&self) -> usize {
        self.history.past.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.history.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.history.future.is_empty()
    }

    pub fn is_stroking(&self) -> bool {
        self.stroke.is_some()
    }

    pub fn begin_stroke(&mut self) {
        self.end_stroke();
        self.stroke = Some(Stroke {
            before: self.sprite().clone(),
            selection: self.selection,
        });
    }

    pub fn end_stroke(&mut self) {
        let Some(stroke) = self.stroke.take() else {
            return;
        };
        if stroke.before != *self.sprite() {
            self.push_step(stroke.before, stroke.selection);
        }
    }

    pub(super) fn change(&mut self, edit: impl FnOnce(&mut SheetSprite)) -> bool {
        let before = self.sprite().clone();
        let selection = self.selection;
        edit(&mut self.files[self.file].sprites[self.sprite]);
        if before == *self.sprite() {
            return false;
        }
        if self.stroke.is_none() {
            self.push_step(before, selection);
        }
        self.revision += 1;
        true
    }

    pub(super) fn push_step(&mut self, before: SheetSprite, selection: Option<IRect>) {
        self.history.future.clear();
        self.history.past.push_back(Step {
            file: self.file,
            sprite: self.sprite,
            before,
            selection,
        });
        while self.history.past.len() > MAX_HISTORY {
            self.history.past.pop_front();
        }
    }

    fn apply(&mut self, step: Step) -> Step {
        self.file = step.file;
        self.sprite = step.sprite;
        let replaced =
            std::mem::replace(&mut self.files[step.file].sprites[step.sprite], step.before);
        let selection = std::mem::replace(&mut self.selection, step.selection);
        self.frame = self.frame.min(self.frame_count() - 1);
        self.revision += 1;
        Step {
            before: replaced,
            selection,
            ..step
        }
    }

    pub fn undo(&mut self) -> bool {
        self.end_stroke();
        let Some(step) = self.history.past.pop_back() else {
            return false;
        };
        let inverse = self.apply(step);
        self.history.future.push(inverse);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.end_stroke();
        let Some(step) = self.history.future.pop() else {
            return false;
        };
        let inverse = self.apply(step);
        self.history.past.push_back(inverse);
        true
    }
}
