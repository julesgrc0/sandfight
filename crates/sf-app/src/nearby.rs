#[cfg(not(target_os = "emscripten"))]
use sf_net::{Finder, Place};

#[cfg(not(target_os = "emscripten"))]
use crate::list_scroll::clamp_first_row;
#[cfg(not(target_os = "emscripten"))]
use crate::menu_plan::SHOWN_NAMES;

#[cfg(test)]
pub type AppRadio = sf_net::MemoryRadio;

#[cfg(all(
    not(test),
    any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios"
    )
))]
pub type AppRadio = sf_bluetooth::BluetoothRadio;

#[cfg(all(
    not(test),
    not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_os = "emscripten"
    ))
))]
pub type AppRadio = no_radio::NoRadio;

#[cfg(all(not(test), target_os = "android"))]
pub type AppRadio = crate::platform::AndroidRadio;

#[cfg(all(not(test), target_os = "emscripten"))]
pub type AppRadio = crate::platform::WebRadio;

#[cfg(all(
    not(test),
    not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_os = "emscripten"
    ))
))]
mod no_radio {
    use sf_net::{Radio, RadioCommand, RadioEvent};

    pub enum NoRadio {}

    impl Radio for NoRadio {
        fn execute(&mut self, _command: RadioCommand) {
            match *self {}
        }

        fn poll(&mut self, _out: &mut Vec<RadioEvent>) {
            match *self {}
        }

        fn now_ms(&self) -> u64 {
            match *self {}
        }
    }
}

#[cfg(test)]
pub fn new_radio() -> Option<AppRadio> {
    Some(sf_net::MemoryRadios::new(0).radio("essai"))
}

#[cfg(all(
    not(test),
    any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios"
    )
))]
pub fn new_radio() -> Option<AppRadio> {
    Some(sf_bluetooth::BluetoothRadio::new())
}

#[cfg(all(not(test), target_os = "android"))]
pub fn new_radio() -> Option<AppRadio> {
    Some(crate::platform::AndroidRadio::new())
}

#[cfg(all(not(test), target_os = "emscripten"))]
pub fn new_radio() -> Option<AppRadio> {
    Some(crate::platform::WebRadio::new())
}

#[cfg(all(
    not(test),
    not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android",
        target_os = "emscripten"
    ))
))]
pub fn new_radio() -> Option<AppRadio> {
    None
}

#[cfg(not(target_os = "emscripten"))]
pub struct NearbyBrowser {
    finder: Finder<AppRadio>,
    places: Vec<Place>,
}

#[cfg(not(target_os = "emscripten"))]
impl NearbyBrowser {
    pub fn new(radio: AppRadio) -> NearbyBrowser {
        NearbyBrowser {
            finder: Finder::new(radio),
            places: Vec::new(),
        }
    }

    pub fn poll(&mut self) -> Option<Vec<Place>> {
        self.finder.poll();
        if self.finder.places() == self.places {
            return None;
        }
        Some(std::mem::replace(
            &mut self.places,
            self.finder.places().to_vec(),
        ))
    }

    pub fn places(&self) -> &[Place] {
        &self.places
    }

    pub fn failure(&self) -> Option<&str> {
        self.finder.failure()
    }

    pub fn into_radio(self) -> AppRadio {
        self.finder.into_radio()
    }
}

#[cfg(not(target_os = "emscripten"))]
pub fn follow_place(
    before: &[Place],
    after: &[Place],
    first_row: usize,
    focus: usize,
) -> (usize, usize) {
    let shown_before = before.len().min(SHOWN_NAMES);
    let shown = after.len().min(SHOWN_NAMES);
    let first_row = clamp_first_row(first_row, before.len(), shown_before);
    let kept_row = clamp_first_row(first_row, after.len(), shown);
    if focus >= shown_before {
        return (kept_row, shown + focus - shown_before);
    }
    let found = before
        .get(first_row + focus)
        .and_then(|focused| after.iter().position(|place| place.id == focused.id));
    let Some(position) = found else {
        return (kept_row, focus.min(shown.saturating_sub(1)));
    };
    let lowest = (position + 1).saturating_sub(shown);
    let row = kept_row.clamp(lowest, position);
    (row, position - row)
}

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use super::*;
    use crate::online::MAX_NEARBY_PLAYERS;

    fn places(ids: &str) -> Vec<Place> {
        ids.chars()
            .map(|id| Place {
                id: id.to_string(),
                name: id.to_string(),
                compatible: true,
            })
            .collect()
    }

    fn follow(before: &str, after: &str, first_row: usize, focus: usize) -> (usize, usize) {
        follow_place(&places(before), &places(after), first_row, focus)
    }

    #[test]
    fn the_focus_stays_on_its_game_when_the_list_changes() {
        assert_eq!(follow("abc", "bc", 0, 1), (0, 0));
        assert_eq!(follow("abc", "xabc", 0, 1), (0, 2));
        assert_eq!(follow("abcd", "xyabcd", 0, 3), (2, 3));
        assert_eq!(follow("abcdef", "cdef", 2, 0), (0, 0));
        assert_eq!(follow("abc", "ac", 0, 1), (0, 1));
        assert_eq!(follow("abc", "ab", 0, 2), (0, 1));
        assert_eq!(follow("ab", "abc", 3, 0), (0, 0));
    }

    #[test]
    fn the_focus_on_the_buttons_under_the_list_stays_there() {
        assert_eq!(follow("", "a", 0, 0), (0, 1));
        assert_eq!(follow("a", "", 0, 1), (0, 0));
        assert_eq!(follow("a", "", 0, 2), (0, 1));
        assert_eq!(follow("ab", "abcdef", 0, 3), (0, 5));
    }

    #[test]
    fn the_session_limit_matches_the_radio() {
        assert_eq!(MAX_NEARBY_PLAYERS, sf_net::MAX_NEARBY_GUESTS + 1);
    }
}
