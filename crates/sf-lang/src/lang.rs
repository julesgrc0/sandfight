const NAMES: &str = include_str!("../data/languages.txt");

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
    Hi,
    Es,
    Ar,
    Fr,
    Bn,
    Pt,
    Ru,
    Id,
}

impl Lang {
    pub const ALL: [Lang; 10] = [
        Lang::En,
        Lang::Zh,
        Lang::Hi,
        Lang::Es,
        Lang::Ar,
        Lang::Fr,
        Lang::Bn,
        Lang::Pt,
        Lang::Ru,
        Lang::Id,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Zh => "zh",
            Lang::Hi => "hi",
            Lang::Es => "es",
            Lang::Ar => "ar",
            Lang::Fr => "fr",
            Lang::Bn => "bn",
            Lang::Pt => "pt",
            Lang::Ru => "ru",
            Lang::Id => "id",
        }
    }

    pub fn native_name(self) -> &'static str {
        NAMES
            .lines()
            .filter_map(|line| line.split_once(' '))
            .find(|&(code, _)| code == self.code())
            .map_or(self.code(), |(_, name)| name)
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|lang| lang.code() == code)
    }

    pub fn from_tag(tag: &str) -> Option<Lang> {
        let primary = tag.split(['-', '_', '.', '@']).next()?.to_ascii_lowercase();
        match primary.as_str() {
            "in" => Some(Lang::Id),
            code => Lang::from_code(code),
        }
    }

    pub fn detect<'a>(tags: impl IntoIterator<Item = &'a str>) -> Lang {
        tags.into_iter()
            .find_map(Lang::from_tag)
            .unwrap_or(Lang::En)
    }

    pub fn drawable(self) -> bool {
        !matches!(self, Lang::Zh | Lang::Hi | Lang::Ar | Lang::Bn)
    }
}
