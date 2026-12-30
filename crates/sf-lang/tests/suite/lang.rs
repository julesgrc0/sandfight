use sf_lang::Lang;

#[test]
fn tags_find_their_language() {
    let cases = [
        ("pt_PT.UTF-8", Some(Lang::Pt)),
        ("zh-Hans-CN", Some(Lang::Zh)),
        ("es-419", Some(Lang::Es)),
        ("in-ID", Some(Lang::Id)),
        ("id", Some(Lang::Id)),
        ("FR_fr@euro", Some(Lang::Fr)),
        ("C", None),
        ("POSIX", None),
        ("", None),
        ("-", None),
        ("\u{e9}", None),
    ];
    for (tag, expected) in cases {
        assert_eq!(Lang::from_tag(tag), expected, "{tag:?}");
    }
}

#[test]
fn unknown_systems_get_english() {
    assert_eq!(Lang::detect(["de-DE"]), Lang::En);
    assert_eq!(Lang::detect(["de-DE", "ru-RU"]), Lang::Ru);
    assert_eq!(Lang::detect([]), Lang::En);
}

#[test]
fn every_language_has_its_code_and_name() {
    let codes: Vec<&str> = Lang::ALL.iter().map(|lang| lang.code()).collect();
    assert_eq!(
        codes,
        ["en", "zh", "hi", "es", "ar", "fr", "bn", "pt", "ru", "id"]
    );
    for lang in Lang::ALL {
        assert_eq!(Lang::from_code(lang.code()), Some(lang));
        assert!(!lang.native_name().is_empty(), "{lang:?}");
    }
    assert_eq!(Lang::Fr.native_name(), "Français");
    assert_eq!(Lang::from_code("auto"), None);
    assert_eq!(Lang::from_code("EN"), None);
}

#[test]
fn only_latin_and_cyrillic_languages_are_drawable() {
    let hidden: Vec<Lang> = Lang::ALL
        .into_iter()
        .filter(|lang| !lang.drawable())
        .collect();
    assert_eq!(hidden, [Lang::Zh, Lang::Hi, Lang::Ar, Lang::Bn]);
}
