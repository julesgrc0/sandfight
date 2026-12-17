use std::path::Path;

use crate::dev::source::SpriteSource;
use crate::dev::sprite_editor::SpriteEditor;
use crate::dev::sprite_view::SpriteView;

const SPRITES_DIR: &str = "data/sprites";

#[derive(Debug, PartialEq, Eq)]
pub struct SaveReport {
    pub written: usize,
    pub error: Option<String>,
}

pub fn save_dirty(editor: &mut SpriteEditor, root: &Path) -> SaveReport {
    if !root.join(SPRITES_DIR).is_dir() {
        return SaveReport {
            written: 0,
            error: Some(format!(
                "Dossier des assets introuvable : {}",
                root.display()
            )),
        };
    }
    let mut written = 0;
    for file in editor.dirty_files() {
        let path = editor.files()[file].path;
        let text = match editor.file_text(file) {
            Ok(text) => text,
            Err(error) => {
                return SaveReport {
                    written,
                    error: Some(format!("Erreur : {error}")),
                };
            }
        };
        if let Err(error) = std::fs::write(root.join(path), text) {
            return SaveReport {
                written,
                error: Some(format!("Erreur d'écriture de {path} : {error}")),
            };
        }
        editor.mark_saved(file);
        written += 1;
    }
    SaveReport {
        written,
        error: None,
    }
}

#[derive(Default)]
pub struct DevSession {
    pub editor: Option<SpriteEditor>,
    pub view: SpriteView,
    pub confirm_leave: bool,
    pub status: String,
}

impl DevSession {
    pub fn open(&mut self, source: &SpriteSource) {
        if self.editor.is_none() {
            self.editor = Some(SpriteEditor::new(source.files()));
            self.view = SpriteView::default();
            self.status.clear();
        }
    }

    pub fn close(&mut self) {
        self.editor = None;
        self.confirm_leave = false;
    }

    pub fn request_leave(&mut self) -> bool {
        let dirty = self.editor.as_ref().is_some_and(SpriteEditor::is_dirty);
        self.confirm_leave = dirty;
        !dirty
    }

    pub fn save(&mut self, source: &mut SpriteSource, root: &Path) -> bool {
        let Some(editor) = self.editor.as_mut() else {
            return false;
        };
        let report = save_dirty(editor, root);
        if report.written > 0 {
            source.record(editor.saved_files());
        }
        self.status = match report.error {
            Some(message) => message,
            None if report.written == 0 => "Rien à enregistrer".to_string(),
            None => format!("Enregistré : {} fichier(s)", report.written),
        };
        report.written > 0
    }

    pub fn is_dirty(&self) -> bool {
        self.editor.as_ref().is_some_and(SpriteEditor::is_dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::sprite_editor::Ink;
    use sf_assets::{SpriteFile, parse_sprites, write_sprites};
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("sf_dev_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(SPRITES_DIR)).unwrap();
        root
    }

    fn editor() -> SpriteEditor {
        let sprites = parse_sprites("sprite dot 2 1 1\n..\n").unwrap();
        SpriteEditor::new(vec![SpriteFile {
            path: "data/sprites/test.sfs",
            sprites,
        }])
    }

    fn draw_pixel(editor: &mut SpriteEditor) {
        editor.set_ink(Ink::Key('w'));
        editor.begin_stroke();
        editor.paint(0, 0);
        editor.end_stroke();
    }

    #[test]
    fn leaving_with_unsaved_changes_asks_first() {
        let mut session = DevSession {
            editor: Some(editor()),
            ..DevSession::default()
        };
        assert!(session.request_leave());
        assert!(!session.confirm_leave);
        draw_pixel(session.editor.as_mut().unwrap());
        assert!(!session.request_leave());
        assert!(session.confirm_leave);
    }

    #[test]
    fn saving_writes_dirty_files_and_feeds_the_source() {
        let root = scratch("write");
        let mut session = DevSession {
            editor: Some(editor()),
            ..DevSession::default()
        };
        let mut source = SpriteSource::new();
        draw_pixel(session.editor.as_mut().unwrap());
        assert!(session.save(&mut source, &root));
        let text = std::fs::read_to_string(root.join("data/sprites/test.sfs")).unwrap();
        let expected = write_sprites(&session.editor.as_ref().unwrap().files()[0].sprites);
        assert_eq!(Ok(text), expected);
        assert!(!session.is_dirty());
        assert!(source.has_saved());
        assert!(!session.save(&mut source, &root));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_assets_folder_writes_nothing() {
        let root = std::env::temp_dir().join(format!("sf_dev_{}_missing", std::process::id()));
        let mut session = DevSession {
            editor: Some(editor()),
            ..DevSession::default()
        };
        let mut source = SpriteSource::new();
        draw_pixel(session.editor.as_mut().unwrap());
        assert!(!session.save(&mut source, &root));
        assert_eq!(
            session.status,
            format!("Dossier des assets introuvable : {}", root.display())
        );
        assert!(!root.exists());
        assert!(session.is_dirty());
        assert!(!source.has_saved());
    }
}
