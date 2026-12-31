use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use sf_assets::{CHAT_FILE, SOUNDS_FILE, Sfx, SynthParams, chat_data, write_sounds};
use sf_game::{BrainError, Brains, SourceRef};

use crate::chat_table;
use crate::dev::brain_duel::{DUEL_MATCHES, DuelRun};
use crate::dev::brain_editor::BrainEditor;
use crate::dev::brain_input::BrainView;
use crate::dev::brain_trial::BrainTrial;
use crate::dev::chat_editor::ChatEditor;
use crate::dev::chat_view::ChatView;

use crate::dev::sound_editor::SoundEditor;
use crate::dev::sound_view::SoundView;
use crate::dev::source::SpriteSource;
use crate::dev::source_link;
use crate::dev::sprite_editor::SpriteEditor;
use crate::dev::sprite_view::SpriteView;

const TRIAL_SEED: u64 = 1;
const SPRITES_DIR: &str = "data/sprites";
const BOTS_FILE: &str = "crates/sf-game/data/bots.json";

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

pub fn save_sounds(
    editor: &mut SoundEditor,
    root: &Path,
) -> Result<Vec<(Sfx, SynthParams)>, String> {
    if !root.join("data").is_dir() {
        return Err(format!(
            "Dossier des assets introuvable : {}",
            root.display()
        ));
    }
    let changed: Vec<(Sfx, SynthParams)> = editor
        .modified()
        .into_iter()
        .map(|index| editor.table()[index].clone())
        .collect();
    std::fs::write(root.join(SOUNDS_FILE), write_sounds(editor.table()))
        .map_err(|error| format!("Erreur d'écriture de {SOUNDS_FILE} : {error}"))?;
    editor.mark_saved();
    Ok(changed)
}

pub fn save_chat(editor: &mut ChatEditor, root: &Path) -> Result<(), String> {
    if !root.join("data").is_dir() {
        return Err(format!(
            "Dossier des assets introuvable : {}",
            root.display()
        ));
    }
    std::fs::write(root.join(CHAT_FILE), editor.file_text())
        .map_err(|error| format!("Erreur d'écriture de {CHAT_FILE} : {error}"))?;
    editor.mark_saved();
    Ok(())
}

fn repository(assets: &Path) -> Result<PathBuf, String> {
    source_link::repository_root(assets)
        .ok_or_else(|| format!("Dépôt introuvable : {}", assets.display()))
}

fn load_brains(assets: &Path) -> Result<Brains, String> {
    let text = std::fs::read_to_string(repository(assets)?.join(BOTS_FILE))
        .map_err(|error| format!("Erreur de lecture de bots.json : {error}"))?;
    Brains::parse(&text).map_err(|error| match error {
        BrainError::Syntax(_) => error.to_string(),
        BrainError::Field { .. } => format!("bots.json : {error}"),
    })
}

pub fn save_brains(editor: &mut BrainEditor, assets: &Path) -> Result<(), String> {
    let path = repository(assets)?.join(BOTS_FILE);
    if let Some(problem) = editor.problem() {
        return Err(format!("Enregistrement refusé : {problem}"));
    }
    std::fs::write(&path, editor.file_text())
        .map_err(|error| format!("Erreur d'écriture de bots.json : {error}"))?;
    std::fs::write(path.with_extension("bin"), editor.file_bytes())
        .map_err(|error| format!("Erreur d'écriture de bots.bin : {error}"))?;
    editor.mark_saved();
    Ok(())
}

const DUEL_SEED_SPAN: u64 = 1_000_000;

fn first_duel_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |elapsed| elapsed.as_secs() % DUEL_SEED_SPAN)
}

#[derive(Default)]
pub struct DevSession {
    pub trial: Option<BrainTrial>,
    pub duel: Option<DuelRun>,
    next_duel_seed: Option<u64>,
    pub brains: Option<BrainEditor>,
    pub brain_view: BrainView,
    pub chat: Option<ChatEditor>,
    pub chat_view: ChatView,
    pub chat_saved: bool,
    pub editor: Option<SpriteEditor>,
    pub view: SpriteView,
    pub sounds: Option<SoundEditor>,
    pub sound_view: SoundView,
    pub sound_table: Option<Vec<(Sfx, SynthParams)>>,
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

    pub fn open_sounds(&mut self) {
        if self.sounds.is_none() {
            let table = self
                .sound_table
                .clone()
                .unwrap_or_else(|| Sfx::ALL.iter().map(|sfx| (*sfx, sfx.params())).collect());
            self.sounds = Some(SoundEditor::new(table));
            self.sound_view = SoundView::default();
            self.status.clear();
        }
    }

    pub fn save_sounds(&mut self, root: &Path) -> Vec<(Sfx, SynthParams)> {
        let Some(editor) = self.sounds.as_mut() else {
            return Vec::new();
        };
        match save_sounds(editor, root) {
            Ok(changed) => {
                self.sound_table = Some(editor.table().to_vec());
                self.status = if changed.is_empty() {
                    "Rien à enregistrer".to_string()
                } else {
                    format!("Enregistré : {} son(s)", changed.len())
                };
                changed
            }
            Err(message) => {
                self.status = message;
                Vec::new()
            }
        }
    }

    pub fn open_chat(&mut self) {
        if self.chat.is_none() {
            let data = if self.chat_saved {
                chat_table::current_data()
            } else {
                chat_data().clone()
            };
            self.chat = Some(ChatEditor::new(data));
            self.chat_view = ChatView::default();
            self.status.clear();
        }
    }

    pub fn save_chat(&mut self, root: &Path) -> bool {
        let Some(editor) = self.chat.as_mut() else {
            return false;
        };
        if !editor.is_dirty() {
            self.status = "Rien à enregistrer".to_string();
            return false;
        }
        match save_chat(editor, root) {
            Ok(()) => {
                chat_table::reload(editor.data());
                self.chat_saved = true;
                self.status = "Enregistré : chat.sft".to_string();
                true
            }
            Err(message) => {
                self.status = message;
                false
            }
        }
    }

    pub fn open_brains(&mut self, assets: &Path) {
        if self.brains.is_some() {
            return;
        }
        let (brains, notice) = match load_brains(assets) {
            Ok(brains) => (brains, String::new()),
            Err(message) => (
                Brains::shipped().as_ref().clone(),
                format!("{message}, cerveau embarqué repris"),
            ),
        };
        self.brains = Some(BrainEditor::new(brains));
        self.brain_view = BrainView::default();
        self.status = notice;
    }

    pub fn save_brains(&mut self, assets: &Path) -> bool {
        let Some(editor) = self.brains.as_mut() else {
            return false;
        };
        if !editor.is_dirty() {
            self.status = "Rien à enregistrer".to_string();
            return false;
        }
        match save_brains(editor, assets) {
            Ok(()) => {
                self.status = "Enregistré : bots.json".to_string();
                true
            }
            Err(message) => {
                self.status = message;
                false
            }
        }
    }

    pub fn open_source(&mut self, assets: &Path, source: SourceRef) {
        let opened = repository(assets).and_then(|root| {
            let (path, line) = source_link::locate(&root, source).ok_or_else(|| {
                format!("Source introuvable : {} dans {}", source.item, source.file)
            })?;
            source_link::open(&path, line)
        });
        if let Err(message) = opened {
            self.status = message;
        }
    }

    pub fn toggle_trial(&mut self) {
        self.trial = match (self.trial.take(), self.brains.as_ref()) {
            (None, Some(editor)) => editor
                .brains()
                .map(|brains| BrainTrial::new(editor.level(), brains, TRIAL_SEED)),
            _ => None,
        };
        self.brain_view.refit();
    }

    pub fn toggle_duel(&mut self, assets: &Path) {
        if self.duel.take().is_some() {
            return;
        }
        let Some((editor, brains)) = self
            .brains
            .as_ref()
            .and_then(|editor| Some((editor, editor.brains()?)))
        else {
            return;
        };
        let disk = match load_brains(assets) {
            Ok(disk) => disk,
            Err(message) => {
                self.status = format!("{message}, duel contre le cerveau embarqué");
                Brains::shipped().as_ref().clone()
            }
        };
        let level = editor.level();
        let seed = self.next_duel_seed.unwrap_or_else(first_duel_seed);
        self.next_duel_seed = Some(seed + u64::from(DUEL_MATCHES));
        self.duel = Some(DuelRun::start(
            level,
            brains,
            Arc::new(disk),
            DUEL_MATCHES,
            seed,
        ));
        self.brain_view.refit();
    }

    pub fn end_brain_runs(&mut self) {
        self.duel = None;
        self.trial = None;
    }

    pub fn close(&mut self) {
        self.end_brain_runs();
        self.brains = None;
        self.chat = None;
        self.editor = None;
        self.sounds = None;
        self.confirm_leave = false;
    }

    pub fn request_leave(&mut self) -> bool {
        let dirty = self.is_dirty();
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
            || self.sounds.as_ref().is_some_and(SoundEditor::is_dirty)
            || self.chat.as_ref().is_some_and(ChatEditor::is_dirty)
            || self.brains.as_ref().is_some_and(BrainEditor::is_dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dev::sprite_editor::Ink;
    use sf_assets::{SpriteFile, parse_sprites, write_sprites};
    use std::path::PathBuf;

    use crate::dev::brain_duel::DuelState;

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

    fn sound_editor() -> SoundEditor {
        SoundEditor::new(Sfx::ALL.iter().map(|sfx| (*sfx, sfx.params())).collect())
    }

    #[test]
    fn leaving_a_modified_sound_asks_first() {
        let mut session = DevSession {
            sounds: Some(sound_editor()),
            ..DevSession::default()
        };
        assert!(session.request_leave());
        session.sounds.as_mut().unwrap().set_field("volume", 0.01);
        assert!(!session.request_leave());
        assert!(session.confirm_leave);
    }

    #[test]
    fn saving_sounds_writes_the_table_and_reports_the_changes() {
        let root = scratch("sounds");
        let mut session = DevSession {
            sounds: Some(sound_editor()),
            ..DevSession::default()
        };
        session.sounds.as_mut().unwrap().set_field("volume", 0.01);
        let changed = session.save_sounds(&root);
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].0, Sfx::UiClick);
        let text = std::fs::read_to_string(root.join(SOUNDS_FILE)).unwrap();
        let parsed = sf_assets::parse_sounds(&text).unwrap();
        assert_eq!(parsed[0].1.volume, 0.01);
        assert!(!session.is_dirty());
        assert!(session.save_sounds(&root).is_empty());
        assert_eq!(session.sound_table.as_ref().unwrap()[0].1.volume, 0.01);
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn chat_session() -> DevSession {
        DevSession {
            chat: Some(ChatEditor::new(chat_data().clone())),
            ..DevSession::default()
        }
    }

    #[test]
    fn saving_chat_writes_the_file_and_reloads_the_table() {
        let root = scratch("chat");
        let mut session = chat_session();
        assert!(!session.save_chat(&root));
        assert!(!root.join(CHAT_FILE).exists());
        session
            .chat
            .as_mut()
            .unwrap()
            .adjust_weight(0, 0, 1)
            .unwrap();
        assert!(session.is_dirty());
        assert!(session.save_chat(&root));
        let text = std::fs::read_to_string(root.join(CHAT_FILE)).unwrap();
        assert_eq!(
            sf_assets::parse_chat(&text).unwrap(),
            chat_table::current_data()
        );
        assert!(text.contains("line w=2 "));
        assert!(!session.is_dirty());
        chat_table::reload(chat_data());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_chat_editor_never_writes_without_the_source_tree() {
        let root = std::env::temp_dir().join(format!("sf_dev_{}_nochat", std::process::id()));
        let mut session = chat_session();
        session.chat.as_mut().unwrap().add_quick().unwrap();
        assert!(!session.save_chat(&root));
        assert!(!root.exists());
        assert_eq!(
            session.status,
            format!("Dossier des assets introuvable : {}", root.display())
        );
        assert!(session.is_dirty());
    }

    fn scratch_repository(name: &str) -> (PathBuf, PathBuf) {
        let root = scratch(name);
        std::fs::create_dir_all(root.join("crates/sf-game/data")).unwrap();
        (root.join("crates/sf-assets"), root.join(BOTS_FILE))
    }

    #[test]
    fn saving_the_brains_packs_them_next_to_the_json() {
        let (assets, file) = scratch_repository("packed");
        std::fs::write(&file, Brains::shipped().to_json()).unwrap();
        let mut session = DevSession::default();
        session.open_brains(&assets);
        assert!(session.brains.as_mut().unwrap().set_tuning("aim_noise", 30));
        assert!(session.save_brains(&assets));
        let saved = Brains::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(
            std::fs::read(file.with_extension("bin")).unwrap(),
            saved.packed()
        );
    }

    #[test]
    fn the_trial_opens_and_closes_with_the_page() {
        let (assets, file) = scratch_repository("trial");
        std::fs::write(&file, Brains::shipped().to_json()).unwrap();
        let mut session = DevSession::default();
        session.toggle_trial();
        assert!(session.trial.is_none());
        session.open_brains(&assets);
        session.toggle_trial();
        assert_eq!(
            session.trial.as_ref().map(|trial| trial.level()),
            Some(sf_game::BotLevel::Faible)
        );
        session.toggle_trial();
        assert!(session.trial.is_none());
        session.toggle_trial();
        session.close();
        assert!(session.trial.is_none());
    }

    #[test]
    fn the_duel_compares_with_the_file_and_stops_with_the_page() {
        let (assets, file) = scratch_repository("duel");
        std::fs::write(&file, Brains::shipped().to_json()).unwrap();
        let mut session = DevSession::default();
        session.open_brains(&assets);
        session.toggle_duel(&assets);
        assert_eq!(
            session.duel.as_ref().map(DuelRun::state),
            Some(DuelState::Identical)
        );
        session.toggle_duel(&assets);
        assert!(session.duel.is_none());
        assert!(session.brains.as_mut().unwrap().set_tuning("aim_noise", 30));
        session.toggle_duel(&assets);
        assert_eq!(
            session.duel.as_ref().map(DuelRun::state),
            Some(DuelState::Running)
        );
        session.close();
        assert!(session.duel.is_none());
    }

    #[test]
    fn every_duel_draws_a_new_seed() {
        let (assets, file) = scratch_repository("duel-seed");
        std::fs::write(&file, Brains::shipped().to_json()).unwrap();
        let mut session = DevSession::default();
        session.open_brains(&assets);
        let mut launch = || {
            session.toggle_duel(&assets);
            let seed = session.duel.as_ref().map(DuelRun::seed).unwrap();
            session.toggle_duel(&assets);
            seed
        };
        let (first, second) = (launch(), launch());
        assert_eq!(second, first + u64::from(DUEL_MATCHES));
    }

    #[test]
    fn saving_brains_writes_the_file_only_when_valid() {
        let (assets, file) = scratch_repository("brains");
        std::fs::write(&file, Brains::shipped().to_json()).unwrap();
        let mut session = DevSession::default();
        session.open_brains(&assets);
        assert!(session.status.is_empty());
        assert!(!session.save_brains(&assets));
        assert_eq!(session.status, "Rien à enregistrer");
        let block = session.brains.as_mut().unwrap().add_test((0, 0)).unwrap();
        assert!(!session.request_leave());
        assert!(!session.save_brains(&assets));
        assert_eq!(
            session.status,
            format!("Enregistrement refusé : Faible : bloc {block} : sortie non reliée")
        );
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            Brains::shipped().to_json()
        );
        assert!(session.brains.as_mut().unwrap().insert_on_link(1, 0, block));
        assert!(session.save_brains(&assets));
        assert_eq!(session.status, "Enregistré : bots.json");
        assert!(!session.is_dirty());
        let written = std::fs::read_to_string(&file).unwrap();
        assert_eq!(written, session.brains.as_ref().unwrap().file_text());
        session.close();
        session.open_brains(&assets);
        assert_eq!(session.brains.as_ref().unwrap().file_text(), written);
        std::fs::remove_dir_all(file.ancestors().nth(4).unwrap()).unwrap();
    }

    #[test]
    fn an_invalid_brain_file_is_announced_and_replaced_by_the_shipped_one() {
        let (assets, file) = scratch_repository("broken");
        std::fs::write(&file, "{").unwrap();
        let mut session = DevSession::default();
        session.open_brains(&assets);
        assert!(session.status.starts_with("bots.json illisible : "));
        assert!(session.status.ends_with(", cerveau embarqué repris"));
        assert_eq!(
            session.brains.as_ref().unwrap().file_text(),
            Brains::shipped().to_json()
        );
        std::fs::remove_dir_all(file.ancestors().nth(4).unwrap()).unwrap();
    }

    #[test]
    fn outside_the_repository_brains_are_neither_written_nor_opened() {
        let root = std::env::temp_dir().join(format!("sf_dev_{}_norepo/a/b", std::process::id()));
        let missing = format!("Dépôt introuvable : {}", root.display());
        let mut session = DevSession::default();
        session.open_brains(&root);
        assert_eq!(
            session.status,
            format!("{missing}, cerveau embarqué repris")
        );
        session.brains.as_mut().unwrap().move_node(1, (7, 7));
        assert!(!session.save_brains(&root));
        assert_eq!(session.status, missing);
        session.open_source(&root, sf_game::CodeStep::Aim.source());
        assert_eq!(session.status, missing);
        assert!(!root.exists());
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
