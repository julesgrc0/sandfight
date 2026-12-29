use std::collections::BTreeSet;
use std::path::Path;

use sf_lang::{CatalogError, CatalogErrorKind, Lang, current, fill, install, set, tr};

fn catalog_files() -> Vec<(Lang, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "lang"))
        .map(|path| {
            let code = path.file_stem().unwrap().to_str().unwrap();
            let lang = Lang::from_code(code).unwrap();
            (lang, std::fs::read_to_string(&path).unwrap())
        })
        .collect()
}

fn keys(text: &str) -> BTreeSet<&str> {
    let mut lines = text.lines();
    let mut found = BTreeSet::new();
    while let Some(line) = lines.next() {
        if !line.trim().is_empty() {
            found.insert(line);
            lines.next();
        }
    }
    found
}

#[test]
fn the_game_starts_in_french_and_a_missing_key_stays_french() {
    assert_eq!(current(), Lang::Fr);
    assert_eq!(tr("Jouer"), "Jouer");
    set(Lang::En);
    assert_eq!(current(), Lang::En);
    assert_eq!(tr("Jouer"), "Play");
    assert_eq!(tr("Phrase absente"), "Phrase absente");
    set(Lang::Fr);
}

#[test]
fn an_installed_file_is_used() {
    install(Lang::Id, "Jouer\r\nMain\r\n\r\n\r\nRetour\r\nKembali\r\n").unwrap();
    set(Lang::Id);
    assert_eq!(tr("Jouer"), "Main");
    assert_eq!(tr("Retour"), "Kembali");
    assert_eq!(tr("Quitter"), "Quitter");
    set(Lang::Fr);
}

#[test]
fn the_current_language_belongs_to_its_thread() {
    set(Lang::En);
    let elsewhere = std::thread::spawn(current).join().unwrap();
    assert_eq!(elsewhere, Lang::Fr);
    assert_eq!(current(), Lang::En);
    set(Lang::Fr);
}

#[test]
fn a_composed_key_is_found() {
    set(Lang::En);
    let composed = String::from("Jou") + "er";
    assert_eq!(tr(&composed), "Play");
    set(Lang::Fr);
}

#[test]
fn broken_files_are_refused_with_their_line() {
    let cases = [
        ("a\nb\n\nc\n", 4, CatalogErrorKind::Incomplete),
        ("a\nb\nc\n", 3, CatalogErrorKind::Incomplete),
        ("a\nb\n\na\nc\n", 4, CatalogErrorKind::Duplicate),
    ];
    for (text, line, kind) in cases {
        assert_eq!(
            install(Lang::Ru, text),
            Err(CatalogError { line, kind }),
            "{text:?}"
        );
    }
}

#[test]
fn placeholders_must_match() {
    let broken = Err(CatalogError {
        line: 2,
        kind: CatalogErrorKind::Placeholders,
    });
    assert_eq!(install(Lang::Es, "{0} gagne\ngana\n"), broken);
    assert_eq!(install(Lang::Es, "{0} gagne\n{1} gana\n"), broken);
    assert_eq!(install(Lang::Es, "gagne\n{0} gana\n"), broken);
    assert_eq!(install(Lang::Es, "{0} contre {1}\n{1} vs {0}\n"), Ok(()));
}

#[test]
fn fill_replaces_numbered_placeholders() {
    assert_eq!(fill("{1} puis {0}", &[&1, &"deux"]), "deux puis 1");
    assert_eq!(fill("{0} {0}", &[&"{1}", &2]), "{1} {1}");
    assert_eq!(fill("{2} {x} {", &[&1]), "{2} {x} {");
}

#[test]
fn every_catalog_has_the_same_keys() {
    let files = catalog_files();
    let english = files.iter().find(|(lang, _)| *lang == Lang::En).unwrap();
    for (lang, text) in &files {
        assert_eq!(install(*lang, text), Ok(()), "{lang:?}");
        assert_eq!(keys(text), keys(&english.1), "{lang:?}");
    }
}
