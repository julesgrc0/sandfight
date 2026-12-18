use std::borrow::Cow;

const ELLIPSIS: &str = "...";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FittedText<'a> {
    pub first: Cow<'a, str>,
    pub second: Option<Cow<'a, str>>,
    pub truncated: bool,
}

impl FittedText<'_> {
    pub fn line_count(&self) -> usize {
        1 + usize::from(self.second.is_some())
    }

    pub fn is_whole(&self) -> bool {
        !self.truncated
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.first.as_ref()).chain(self.second.as_deref())
    }
}

pub fn fit_text<'a>(
    text: &'a str,
    max_width: i32,
    max_lines: usize,
    measure: impl Fn(&str) -> i32,
) -> FittedText<'a> {
    if measure(text) <= max_width {
        return whole(text);
    }
    if let Some(wrapped) = wrap(text, max_width, &measure).filter(|_| max_lines >= 2) {
        return wrapped;
    }
    FittedText {
        first: ellipsize(text, max_width, &measure),
        second: None,
        truncated: true,
    }
}

fn whole(text: &str) -> FittedText<'_> {
    FittedText {
        first: Cow::Borrowed(text),
        second: None,
        truncated: false,
    }
}

fn wrap<'a>(
    text: &'a str,
    max_width: i32,
    measure: &impl Fn(&str) -> i32,
) -> Option<FittedText<'a>> {
    let split = text
        .match_indices(' ')
        .map(|(index, _)| index)
        .filter(|&index| index > 0 && measure(&text[..index]) <= max_width)
        .last()?;
    let rest = text[split + 1..].trim_start();
    if rest.is_empty() {
        return None;
    }
    let truncated = measure(rest) > max_width;
    let second = if truncated {
        ellipsize(rest, max_width, measure)
    } else {
        Cow::Borrowed(rest)
    };
    Some(FittedText {
        first: Cow::Borrowed(&text[..split]),
        second: Some(second),
        truncated,
    })
}

fn ellipsize<'a>(text: &'a str, max_width: i32, measure: &impl Fn(&str) -> i32) -> Cow<'a, str> {
    let by_word = text
        .match_indices(' ')
        .map(|(index, _)| index)
        .filter(|&index| index > 0)
        .filter(|&index| measure(&format!("{}{ELLIPSIS}", &text[..index])) <= max_width)
        .last();
    if let Some(index) = by_word {
        return Cow::Owned(format!("{}{ELLIPSIS}", &text[..index]));
    }
    let mut kept = String::new();
    for character in text.chars() {
        kept.push(character);
        if measure(&format!("{kept}{ELLIPSIS}")) > max_width {
            kept.pop();
            break;
        }
    }
    kept.push_str(ELLIPSIS);
    Cow::Owned(kept)
}

pub fn choices_fit_side_by_side(
    labels: &[String],
    cell_width: i32,
    gap: i32,
    inset: i32,
    measure: impl Fn(&str) -> i32,
) -> bool {
    let count = labels.len() as i32;
    let each = (cell_width - gap * (count - 1)) / count.max(1);
    labels
        .iter()
        .all(|label| measure(label) <= each - 2 * inset)
}

pub fn selector_value_width(cell_width: i32, button_height: i32, gap: i32) -> i32 {
    cell_width - 2 * (button_height + gap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(text: &str) -> i32 {
        text.chars().count() as i32 * 6
    }

    #[test]
    fn fit_label_keeps_wraps_or_ellipsizes() {
        let kept = fit_text("Jouer", 60, 2, chars);
        assert_eq!(kept.first, "Jouer");
        assert!(kept.second.is_none());
        assert!(kept.is_whole());
        assert!(matches!(kept.first, Cow::Borrowed(_)));

        let wrapped = fit_text("Partie locale rapide", 13 * 6, 2, chars);
        assert_eq!(wrapped.first, "Partie locale");
        assert_eq!(wrapped.second.as_deref(), Some("rapide"));
        assert!(wrapped.is_whole());

        let single = fit_text("Partie locale rapide", 15 * 6, 1, chars);
        assert_eq!(single.first, "Partie...");
        assert!(single.second.is_none());
        assert!(!single.is_whole());
        assert!(!fit_text("Connexion...", 80 * 6, 1, chars).truncated);
        assert!(chars(&single.first) <= 15 * 6);

        let clipped = fit_text("un deux trois quatre cinq six sept huit", 12 * 6, 2, chars);
        assert_eq!(clipped.first, "un deux");
        let second = clipped.second.expect("second line");
        assert!(second.ends_with("..."));
        assert!(chars(&second) <= 12 * 6);

        let long_word = fit_text("Anticonstitutionnellement", 10 * 6, 2, chars);
        assert!(long_word.first.ends_with("..."));
        assert!(chars(&long_word.first) <= 10 * 6);
        assert!(long_word.second.is_none());
    }
}
