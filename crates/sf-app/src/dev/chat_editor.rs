use crate::reactions::Emote;
use sf_assets::{
    ChatData, ChatLine, MAX_COOLDOWN, MAX_LINES_PER_POOL, MAX_QUICK_MESSAGES, MAX_WEIGHT,
    POOL_NAMES, QuickEntry, valid_text, write_chat,
};

const NEW_MESSAGE_TEXT: &str = "Nouveau message";
const NEW_LINE_TEXT: &str = "Nouvelle réplique";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorError {
    InvalidText,
    DuplicateText,
    Full,
    LastItem,
    OutOfRange,
}

impl EditorError {
    pub fn message(self) -> &'static str {
        match self {
            EditorError::InvalidText => "Texte invalide (vide, trop long ou glyphe absent)",
            EditorError::DuplicateText => "Ce texte existe déjà",
            EditorError::Full => "Limite atteinte",
            EditorError::LastItem => "Il doit en rester au moins un",
            EditorError::OutOfRange => "Sélection invalide",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChatEditor {
    data: ChatData,
    saved: ChatData,
}

impl ChatEditor {
    pub fn new(data: ChatData) -> ChatEditor {
        ChatEditor {
            saved: data.clone(),
            data,
        }
    }

    pub fn data(&self) -> &ChatData {
        &self.data
    }

    pub fn is_dirty(&self) -> bool {
        self.data != self.saved
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.data.clone();
    }

    pub fn file_text(&self) -> String {
        write_chat(&self.data)
    }

    pub fn quick_len(&self) -> usize {
        self.data.quick.len()
    }

    pub fn quick(&self, index: usize) -> Option<&QuickEntry> {
        self.data.quick.get(index)
    }

    pub fn pool_len(&self, pool: usize) -> usize {
        self.data
            .pools
            .get(pool)
            .map_or(0, |found| found.lines.len())
    }

    pub fn pool_count(&self) -> usize {
        self.data.pools.len()
    }

    pub fn pool_name(&self, pool: usize) -> &str {
        self.data
            .pools
            .get(pool)
            .map_or("", |found| found.name.as_str())
    }

    pub fn line(&self, pool: usize, index: usize) -> Option<&ChatLine> {
        self.data.pools.get(pool)?.lines.get(index)
    }

    fn quick_text_taken(&self, text: &str, except: Option<usize>) -> bool {
        self.data
            .quick
            .iter()
            .enumerate()
            .any(|(index, entry)| Some(index) != except && entry.text == text)
    }

    fn fresh_id(&self) -> String {
        (1..)
            .map(|number| format!("message_{number}"))
            .find(|id| self.data.quick.iter().all(|entry| entry.id != *id))
            .unwrap_or_default()
    }

    fn fresh_quick_text(&self) -> String {
        std::iter::once(NEW_MESSAGE_TEXT.to_string())
            .chain((2..).map(|number| format!("{NEW_MESSAGE_TEXT} {number}")))
            .find(|text| !self.quick_text_taken(text, None))
            .unwrap_or_default()
    }

    pub fn add_quick(&mut self) -> Result<usize, EditorError> {
        if self.data.quick.len() >= MAX_QUICK_MESSAGES {
            return Err(EditorError::Full);
        }
        let entry = QuickEntry {
            id: self.fresh_id(),
            emote: Emote::Heart.name().to_string(),
            text: self.fresh_quick_text(),
        };
        self.data.quick.push(entry);
        Ok(self.data.quick.len() - 1)
    }

    pub fn rename_quick(&mut self, index: usize, text: &str) -> Result<(), EditorError> {
        if index >= self.data.quick.len() {
            return Err(EditorError::OutOfRange);
        }
        if !valid_text(text) {
            return Err(EditorError::InvalidText);
        }
        if self.quick_text_taken(text, Some(index)) {
            return Err(EditorError::DuplicateText);
        }
        self.data.quick[index].text = text.to_string();
        Ok(())
    }

    pub fn cycle_emote(&mut self, index: usize, step: i32) -> Result<(), EditorError> {
        let entry = self
            .data
            .quick
            .get_mut(index)
            .ok_or(EditorError::OutOfRange)?;
        let current = Emote::from_name(&entry.emote).map_or(0, |emote| emote as i32);
        let count = Emote::ALL.len() as i32;
        let next = (current + step).rem_euclid(count) as usize;
        entry.emote = Emote::ALL[next].name().to_string();
        Ok(())
    }

    pub fn move_quick(&mut self, index: usize, step: i32) -> Result<usize, EditorError> {
        let target = index as i32 + step;
        if index >= self.data.quick.len() || target < 0 || target >= self.data.quick.len() as i32 {
            return Err(EditorError::OutOfRange);
        }
        self.data.quick.swap(index, target as usize);
        Ok(target as usize)
    }

    pub fn delete_quick(&mut self, index: usize) -> Result<(), EditorError> {
        if index >= self.data.quick.len() {
            return Err(EditorError::OutOfRange);
        }
        if self.data.quick.len() == 1 {
            return Err(EditorError::LastItem);
        }
        self.data.quick.remove(index);
        Ok(())
    }

    fn line_text_taken(&self, pool: usize, text: &str, except: Option<usize>) -> bool {
        self.data.pools.get(pool).is_some_and(|found| {
            found
                .lines
                .iter()
                .enumerate()
                .any(|(index, line)| Some(index) != except && line.text == text)
        })
    }

    pub fn add_line(&mut self, pool: usize) -> Result<usize, EditorError> {
        let count = self.pool_len(pool);
        if pool >= self.data.pools.len() {
            return Err(EditorError::OutOfRange);
        }
        if count >= MAX_LINES_PER_POOL {
            return Err(EditorError::Full);
        }
        let text = std::iter::once(NEW_LINE_TEXT.to_string())
            .chain((2..).map(|number| format!("{NEW_LINE_TEXT} {number}")))
            .find(|text| !self.line_text_taken(pool, text, None))
            .unwrap_or_default();
        self.data.pools[pool].lines.push(ChatLine::plain(&text));
        Ok(count)
    }

    pub fn edit_line(&mut self, pool: usize, index: usize, text: &str) -> Result<(), EditorError> {
        if self.line(pool, index).is_none() {
            return Err(EditorError::OutOfRange);
        }
        if !valid_text(text) {
            return Err(EditorError::InvalidText);
        }
        if self.line_text_taken(pool, text, Some(index)) {
            return Err(EditorError::DuplicateText);
        }
        self.data.pools[pool].lines[index].text = text.to_string();
        Ok(())
    }

    pub fn adjust_weight(
        &mut self,
        pool: usize,
        index: usize,
        step: i32,
    ) -> Result<(), EditorError> {
        let line = self.line_mut(pool, index)?;
        line.weight = (i32::from(line.weight) + step).clamp(1, i32::from(MAX_WEIGHT)) as u8;
        Ok(())
    }

    pub fn adjust_cooldown(
        &mut self,
        pool: usize,
        index: usize,
        step: i32,
    ) -> Result<(), EditorError> {
        let line = self.line_mut(pool, index)?;
        line.cooldown = (i32::from(line.cooldown) + step).clamp(0, i32::from(MAX_COOLDOWN)) as u8;
        Ok(())
    }

    fn line_mut(&mut self, pool: usize, index: usize) -> Result<&mut ChatLine, EditorError> {
        self.data
            .pools
            .get_mut(pool)
            .and_then(|found| found.lines.get_mut(index))
            .ok_or(EditorError::OutOfRange)
    }

    pub fn delete_line(&mut self, pool: usize, index: usize) -> Result<(), EditorError> {
        if self.line(pool, index).is_none() {
            return Err(EditorError::OutOfRange);
        }
        if self.pool_len(pool) == 1 {
            return Err(EditorError::LastItem);
        }
        self.data.pools[pool].lines.remove(index);
        Ok(())
    }

    pub fn pool_index(name: &str) -> Option<usize> {
        POOL_NAMES.iter().position(|pool| *pool == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::{chat_data, parse_chat};

    fn editor() -> ChatEditor {
        ChatEditor::new(chat_data().clone())
    }

    #[test]
    fn chat_editor_adds_renames_reorders_and_deletes() {
        let mut editor = editor();
        assert!(!editor.is_dirty());
        let first = editor.quick(0).unwrap().text.clone();
        let second = editor.quick(1).unwrap().text.clone();

        let added = editor.add_quick().unwrap();
        assert_eq!(added, 8);
        assert!(editor.is_dirty());
        editor.rename_quick(added, "Bien vu !").unwrap();
        assert_eq!(editor.quick(added).unwrap().text, "Bien vu !");
        assert_eq!(
            editor.rename_quick(added, &first),
            Err(EditorError::DuplicateText)
        );
        assert_eq!(
            editor.rename_quick(added, ""),
            Err(EditorError::InvalidText)
        );
        assert_eq!(
            editor.rename_quick(added, "\u{2014}"),
            Err(EditorError::InvalidText)
        );

        editor.cycle_emote(added, 1).unwrap();
        let emote = editor.quick(added).unwrap().emote.clone();
        assert_ne!(emote, "Heart");
        editor.cycle_emote(added, -1).unwrap();
        assert_eq!(editor.quick(added).unwrap().emote, "Heart");

        assert_eq!(editor.move_quick(0, 1), Ok(1));
        assert_eq!(editor.quick(0).unwrap().text, second);
        assert_eq!(editor.quick(1).unwrap().text, first);
        assert_eq!(editor.move_quick(0, -1), Err(EditorError::OutOfRange));

        editor.delete_quick(added).unwrap();
        assert_eq!(editor.quick_len(), 8);

        let text = editor.file_text();
        assert_eq!(parse_chat(&text).unwrap(), *editor.data());
        editor.mark_saved();
        assert!(!editor.is_dirty());
    }

    #[test]
    fn quick_messages_stop_at_sixteen_and_keep_one() {
        let mut editor = editor();
        while editor.quick_len() < MAX_QUICK_MESSAGES {
            editor.add_quick().unwrap();
        }
        assert_eq!(editor.add_quick(), Err(EditorError::Full));
        assert!(parse_chat(&editor.file_text()).is_ok());
        while editor.quick_len() > 1 {
            editor.delete_quick(0).unwrap();
        }
        assert_eq!(editor.delete_quick(0), Err(EditorError::LastItem));
    }

    #[test]
    fn pool_lines_are_added_edited_weighted_and_deleted() {
        let mut editor = editor();
        let pool = ChatEditor::pool_index("hurt").unwrap();
        let count = editor.pool_len(pool);
        let added = editor.add_line(pool).unwrap();
        assert_eq!(editor.pool_len(pool), count + 1);
        editor.edit_line(pool, added, "Aïe aïe aïe !").unwrap();
        assert_eq!(
            editor.edit_line(pool, added, "Outch !"),
            Err(EditorError::DuplicateText)
        );
        editor.adjust_weight(pool, added, 20).unwrap();
        editor.adjust_cooldown(pool, added, 5).unwrap();
        let line = editor.line(pool, added).unwrap();
        assert_eq!((line.weight, line.cooldown), (MAX_WEIGHT, 5));
        editor.adjust_weight(pool, added, -50).unwrap();
        assert_eq!(editor.line(pool, added).unwrap().weight, 1);
        assert_eq!(
            parse_chat(&editor.file_text()).unwrap().pools[pool].lines[added].text,
            "Aïe aïe aïe !"
        );
        editor.delete_line(pool, added).unwrap();
        assert_eq!(editor.pool_len(pool), count);
        assert_eq!(editor.delete_line(pool, 99), Err(EditorError::OutOfRange));
    }
}
