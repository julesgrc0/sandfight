use std::cell::Cell;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sf_lang::Lang;

use crate::platform;

const AUTO_CODE: &str = "auto";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguageChoice {
    #[default]
    Auto,
    Fixed(Lang),
}

impl LanguageChoice {
    pub fn offered() -> impl Iterator<Item = LanguageChoice> {
        std::iter::once(LanguageChoice::Auto).chain(
            Lang::ALL
                .into_iter()
                .filter(|lang| lang.drawable())
                .map(LanguageChoice::Fixed),
        )
    }

    pub fn code(self) -> &'static str {
        match self {
            LanguageChoice::Auto => AUTO_CODE,
            LanguageChoice::Fixed(lang) => lang.code(),
        }
    }

    pub fn from_code(code: &str) -> LanguageChoice {
        Lang::from_code(code)
            .filter(|lang| lang.drawable())
            .map_or(LanguageChoice::Auto, LanguageChoice::Fixed)
    }

    pub fn stepped(self, direction: i32) -> LanguageChoice {
        let choices: Vec<LanguageChoice> = LanguageChoice::offered().collect();
        let index = choices
            .iter()
            .position(|choice| *choice == self)
            .unwrap_or(0) as i32;
        choices[(index + direction).rem_euclid(choices.len() as i32) as usize]
    }
}

impl Serialize for LanguageChoice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for LanguageChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(value
            .as_str()
            .map_or(LanguageChoice::Auto, LanguageChoice::from_code))
    }
}

thread_local! {
    static SYSTEM: Cell<Lang> = const { Cell::new(Lang::Fr) };
}

pub fn system() -> Lang {
    SYSTEM.get()
}

fn system_choice(tags: &[String]) -> Lang {
    let detected = Lang::detect(tags.iter().map(String::as_str));
    if detected.drawable() {
        detected
    } else {
        Lang::En
    }
}

fn resolve(choice: LanguageChoice, system: Lang) -> Lang {
    match choice {
        LanguageChoice::Fixed(lang) if lang.drawable() => lang,
        _ => system,
    }
}

#[cfg(not(target_os = "emscripten"))]
pub fn apply(choice: LanguageChoice) {
    let system = system_choice(&platform::system_languages());
    SYSTEM.set(system);
    sf_lang::set(resolve(choice, system));
}

#[cfg(not(target_os = "emscripten"))]
pub fn follow() {}

#[cfg(target_os = "emscripten")]
pub use page::{apply, follow};

#[cfg(target_os = "emscripten")]
mod page {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        static REQUESTED: Cell<Option<LanguageChoice>> = const { Cell::new(None) };
        static INSTALLED: RefCell<Installed> = RefCell::default();
    }

    pub fn apply(choice: LanguageChoice) {
        let previous = REQUESTED.replace(Some(choice));
        if previous.is_none() {
            SYSTEM.set(system_choice(&platform::system_languages()));
            follow();
        } else if previous != Some(choice) {
            let wanted = resolve(choice, system());
            if wanted == Lang::Fr || INSTALLED.with_borrow(|installed| installed.holds(wanted)) {
                sf_lang::set(wanted);
            }
            crate::web::request_language(choice.code());
        }
    }

    pub fn follow() {
        let Some(message) = crate::web::take_language() else {
            return;
        };
        let Some(arrival) = Arrival::parse(&message) else {
            return;
        };
        SYSTEM.set(arrival.system);
        let lang = INSTALLED.with_borrow_mut(|installed| {
            installed.accept(arrival.lang, arrival.text, |lang, text| {
                sf_lang::install(lang, text)
                    .inspect_err(|error| log::warn!("langue illisible : {error}"))
                    .is_ok()
            })
        });
        sf_lang::set(lang);
    }
}

#[cfg(any(test, target_os = "emscripten"))]
#[derive(Default)]
struct Installed([bool; Lang::ALL.len()]);

#[cfg(any(test, target_os = "emscripten"))]
impl Installed {
    fn holds(&self, lang: Lang) -> bool {
        self.0[lang as usize]
    }

    fn accept(&mut self, lang: Lang, text: &str, install: impl FnOnce(Lang, &str) -> bool) -> Lang {
        if lang == Lang::Fr {
            return lang;
        }
        if !self.holds(lang) {
            self.0[lang as usize] = !text.is_empty() && install(lang, text);
        }
        if self.holds(lang) { lang } else { Lang::Fr }
    }
}

#[cfg(any(test, target_os = "emscripten"))]
struct Arrival<'a> {
    lang: Lang,
    system: Lang,
    text: &'a str,
}

#[cfg(any(test, target_os = "emscripten"))]
impl<'a> Arrival<'a> {
    fn parse(message: &'a str) -> Option<Arrival<'a>> {
        let (lang, rest) = message.split_once('\n')?;
        let (system, text) = rest.split_once('\n')?;
        Some(Arrival {
            lang: Lang::from_code(lang)?,
            system: Lang::from_code(system)?,
            text,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|tag| tag.to_string()).collect()
    }

    #[test]
    fn an_undrawable_or_unknown_system_language_reads_english() {
        assert_eq!(system_choice(&tags(&["pt_PT.UTF-8"])), Lang::Pt);
        assert_eq!(system_choice(&tags(&["C", "in-ID"])), Lang::Id);
        assert_eq!(system_choice(&tags(&["zh-Hans-CN", "fr"])), Lang::En);
        assert_eq!(system_choice(&tags(&["de-DE"])), Lang::En);
        assert_eq!(system_choice(&tags(&["", "C"])), Lang::En);
        assert_eq!(system_choice(&[]), Lang::En);
    }

    #[test]
    fn the_setting_wins_over_the_system_when_it_can_be_drawn() {
        assert_eq!(resolve(LanguageChoice::Auto, Lang::Es), Lang::Es);
        let fixed = LanguageChoice::Fixed(Lang::Ru);
        assert_eq!(resolve(fixed, Lang::Es), Lang::Ru);
        let undrawable = LanguageChoice::Fixed(Lang::Ar);
        assert_eq!(resolve(undrawable, Lang::Es), Lang::Es);
    }

    #[test]
    fn a_missing_language_file_leaves_french() {
        let mut installed = Installed::default();
        let refuse = |_: Lang, _: &str| false;
        assert_eq!(installed.accept(Lang::Es, "", refuse), Lang::Fr);
        assert_eq!(installed.accept(Lang::Es, "<html>", refuse), Lang::Fr);
    }

    #[test]
    fn a_language_is_installed_once_per_run() {
        let mut installed = Installed::default();
        let mut count = 0;
        let mut install = |_: Lang, _: &str| {
            count += 1;
            true
        };
        assert_eq!(installed.accept(Lang::Es, "a", &mut install), Lang::Es);
        assert_eq!(installed.accept(Lang::Ru, "b", &mut install), Lang::Ru);
        assert_eq!(installed.accept(Lang::Es, "a", &mut install), Lang::Es);
        assert_eq!(installed.accept(Lang::Es, "", &mut install), Lang::Es);
        assert_eq!(installed.accept(Lang::Fr, "", &mut install), Lang::Fr);
        assert_eq!(count, 2);
    }

    #[test]
    fn the_page_answer_carries_both_languages_and_the_file() {
        let arrival = Arrival::parse("es\nru\nOui\nSi\n").unwrap();
        assert_eq!((arrival.lang, arrival.system), (Lang::Es, Lang::Ru));
        assert_eq!(arrival.text, "Oui\nSi\n");
        assert_eq!(Arrival::parse("fr\nfr\n").unwrap().text, "");
        assert!(Arrival::parse("xx\nfr\n").is_none());
        assert!(Arrival::parse("es").is_none());
    }

    #[test]
    fn the_page_draws_the_same_languages_as_the_game() {
        let page = include_str!("../../../web/src/lib/play/language.ts");
        let list = page
            .split_once("DRAWABLE_LANGS: readonly Lang[] = [")
            .and_then(|(_, rest)| rest.split_once(']'))
            .unwrap()
            .0;
        for lang in Lang::ALL {
            let listed = list.contains(&format!("'{}'", lang.code()));
            assert_eq!(listed, lang.drawable(), "{}", lang.code());
        }
    }
}
