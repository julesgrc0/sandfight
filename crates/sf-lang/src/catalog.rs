use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::{self, Display, Write};
use std::sync::{PoisonError, RwLock};

use crate::Lang;

type Catalog<'a> = HashMap<&'a str, &'a str>;

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::Fr) };
}

static INSTALLED: [RwLock<Option<&'static Catalog<'static>>>; Lang::ALL.len()] =
    [const { RwLock::new(None) }; Lang::ALL.len()];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CatalogErrorKind {
    Incomplete,
    Duplicate,
    Placeholders,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CatalogError {
    pub line: usize,
    pub kind: CatalogErrorKind,
}

impl Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cause = match self.kind {
            CatalogErrorKind::Incomplete => "bloc incomplet",
            CatalogErrorKind::Duplicate => "clé en double",
            CatalogErrorKind::Placeholders => "repères différents",
        };
        write!(f, "ligne {} : {cause}", self.line)
    }
}

impl std::error::Error for CatalogError {}

pub fn set(lang: Lang) {
    CURRENT.set(lang);
}

pub fn current() -> Lang {
    CURRENT.get()
}

pub fn tr(key: &str) -> &str {
    let lang = current();
    if lang == Lang::Fr {
        return key;
    }
    let installed = *INSTALLED[lang as usize]
        .read()
        .unwrap_or_else(PoisonError::into_inner);
    installed
        .or_else(|| embedded(lang))
        .and_then(|catalog| catalog.get(key).copied())
        .unwrap_or(key)
}

pub fn install(lang: Lang, text: &str) -> Result<(), CatalogError> {
    parse(text)?;
    let catalog = parse(String::from(text).leak())?;
    *INSTALLED[lang as usize]
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(Box::leak(Box::new(catalog)));
    Ok(())
}

pub fn fill(pattern: &str, values: &[&dyn Display]) -> String {
    let mut filled = String::with_capacity(pattern.len());
    let _ = fill_into(&mut filled, pattern, values);
    filled
}

pub fn fill_into(out: &mut dyn Write, pattern: &str, values: &[&dyn Display]) -> fmt::Result {
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        out.write_str(&rest[..open])?;
        rest = &rest[open..];
        let found = placeholder(rest)
            .and_then(|(index, length)| values.get(index).map(|value| (value, length)));
        let length = match found {
            Some((value, length)) => {
                write!(out, "{value}")?;
                length
            }
            None => {
                out.write_char('{')?;
                1
            }
        };
        rest = &rest[length..];
    }
    out.write_str(rest)
}

fn placeholder(text: &str) -> Option<(usize, usize)> {
    let close = text.find('}')?;
    let digits = text.get(1..close)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, close + 1))
}

fn placeholders(text: &str) -> Vec<usize> {
    let mut found: Vec<usize> = text
        .match_indices('{')
        .filter_map(|(open, _)| placeholder(&text[open..]))
        .map(|(index, _)| index)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn parse(text: &str) -> Result<Catalog<'_>, CatalogError> {
    let mut catalog = Catalog::new();
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line));
    let blank = |line: &str| line.trim().is_empty();
    while let Some((number, key)) = lines.next() {
        if blank(key) {
            continue;
        }
        let fail = |line, kind| Err(CatalogError { line, kind });
        let Some((below, translation)) = lines.next().filter(|(_, line)| !blank(line)) else {
            return fail(number, CatalogErrorKind::Incomplete);
        };
        if let Some((extra, _)) = lines.next().filter(|(_, line)| !blank(line)) {
            return fail(extra, CatalogErrorKind::Incomplete);
        }
        if placeholders(key) != placeholders(translation) {
            return fail(below, CatalogErrorKind::Placeholders);
        }
        if catalog.insert(key, translation).is_some() {
            return fail(number, CatalogErrorKind::Duplicate);
        }
    }
    Ok(catalog)
}

#[cfg(not(target_os = "emscripten"))]
fn embedded(lang: Lang) -> Option<&'static Catalog<'static>> {
    use std::sync::OnceLock;

    static EMBEDDED: [OnceLock<Catalog<'static>>; Lang::ALL.len()] =
        [const { OnceLock::new() }; Lang::ALL.len()];
    let text = match lang {
        Lang::En => include_str!("../data/en.lang"),
        Lang::Es => include_str!("../data/es.lang"),
        Lang::Pt => include_str!("../data/pt.lang"),
        Lang::Ru => include_str!("../data/ru.lang"),
        Lang::Id => include_str!("../data/id.lang"),
        _ => return None,
    };
    Some(EMBEDDED[lang as usize].get_or_init(|| parse(text).unwrap_or_default()))
}

#[cfg(target_os = "emscripten")]
fn embedded(_lang: Lang) -> Option<&'static Catalog<'static>> {
    None
}
