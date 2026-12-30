use crate::app::{JOIN_TEXT_CAPACITY, NAME_TEXT_CAPACITY};
use crate::hotseat::{HotSeatBuild, KeptBuild, LocalMatch};
use crate::screens::Screen;
use crate::setup::{LocalSetup, MAX_SEATS, MIN_SEATS, Seat};
use crate::tutorial_layout::TutorialTab;
use serde::{Deserialize, Serialize};
use sf_core::StateHasher;
use sf_game::Game;
use sf_game::tutorial::{Level, Subject};
use sf_sim::Material;

const VERSION: &[u8] = env!("CARGO_PKG_VERSION").as_bytes();
const LARGEST_STATE: usize = 32 << 20;
const PREFIX_BYTES: usize = 4;
const CHECKSUM_BYTES: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptMatch {
    pub save: Vec<u8>,
    pub seats: Vec<Seat>,
    pub round_summary: Option<(u32, Option<u8>)>,
    pub match_winner: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    #[serde(with = "flat_screen")]
    pub screen: Screen,
    pub setup: LocalSetup,
    pub join_code: String,
    pub join_name: String,
    pub tutorial_tab: Option<TutorialTab>,
    pub build: Option<KeptBuild>,
    pub game: Option<KeptMatch>,
}

pub enum Play {
    None,
    Mission(Subject, Level),
    Lesson(Material),
    Build(Box<HotSeatBuild>),
    Match(Box<LocalMatch>),
}

pub struct Revival {
    pub screen: Screen,
    pub setup: LocalSetup,
    pub join_code: String,
    pub join_name: String,
    pub tutorial_tab: Option<TutorialTab>,
    pub round_summary: Option<(u32, Option<u8>)>,
    pub match_winner: Option<u8>,
    pub play: Play,
}

fn checksum(bytes: &[u8]) -> [u8; CHECKSUM_BYTES] {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(bytes);
    hasher.finish().to_le_bytes()
}

impl Kept {
    pub fn encode(&self) -> Vec<u8> {
        let body = postcard::to_allocvec(self).unwrap_or_default();
        let plain = [VERSION, &checksum(&body), &body].concat();
        lz4_flex::compress_prepend_size(&plain)
    }

    pub fn decode(bytes: &[u8]) -> Option<Kept> {
        let prefix: [u8; PREFIX_BYTES] = bytes.get(..PREFIX_BYTES)?.try_into().ok()?;
        if u32::from_le_bytes(prefix) as usize > LARGEST_STATE {
            return None;
        }
        let plain = lz4_flex::decompress_size_prepended(bytes).ok()?;
        let rest = plain.strip_prefix(VERSION)?;
        let (sum, body) = rest.split_at_checked(CHECKSUM_BYTES)?;
        if sum != checksum(body) {
            return None;
        }
        let (kept, left) = postcard::take_from_bytes::<Kept>(body).ok()?;
        left.is_empty().then_some(kept)
    }

    pub fn revive(self) -> Option<Revival> {
        let coherent = keepable(&self.screen).as_ref() == Some(&self.screen)
            && nests(&self.screen)
            && (MIN_SEATS..=MAX_SEATS).contains(&self.setup.seats.len())
            && self.join_code.len() < JOIN_TEXT_CAPACITY
            && self.join_name.len() < NAME_TEXT_CAPACITY;
        if !coherent {
            return None;
        }
        let mut round_summary = None;
        let mut match_winner = None;
        let play = match (base(&self.screen), self.build, self.game) {
            (Screen::Build, Some(build), None) => {
                Play::Build(Box::new(HotSeatBuild::resume(&self.setup, build)?))
            }
            (Screen::Battle | Screen::RoundEnd | Screen::MatchEnd, None, Some(kept)) => {
                round_summary = kept.round_summary;
                match_winner = kept.match_winner;
                let game = Game::load(&kept.save).ok()?;
                Play::Match(Box::new(LocalMatch::resume(game, kept.seats)?))
            }
            (Screen::Build | Screen::Battle | Screen::RoundEnd | Screen::MatchEnd, _, _) => {
                return None;
            }
            (Screen::Mission(subject, level), None, None) => Play::Mission(*subject, *level),
            (Screen::Lesson(element), None, None) => Play::Lesson(*element),
            (_, None, None) => Play::None,
            _ => return None,
        };
        Some(Revival {
            screen: self.screen,
            setup: self.setup,
            join_code: self.join_code,
            join_name: self.join_name,
            tutorial_tab: self.tutorial_tab,
            round_summary,
            match_winner,
            play,
        })
    }
}

pub fn base(screen: &Screen) -> &Screen {
    match screen {
        Screen::Paused(previous) | Screen::Settings(previous) | Screen::Skins(_, previous) => {
            base(previous)
        }
        _ => screen,
    }
}

fn nests(screen: &Screen) -> bool {
    match screen {
        Screen::Paused(previous) => matches!(
            **previous,
            Screen::Build
                | Screen::Battle
                | Screen::RoundEnd
                | Screen::Mission(..)
                | Screen::Lesson(_)
        ),
        Screen::Settings(previous) => match &**previous {
            Screen::Menu => true,
            paused @ Screen::Paused(_) => nests(paused),
            _ => false,
        },
        Screen::Skins(_, previous) => {
            matches!(**previous, Screen::LocalSetup | Screen::JoinForm)
        }
        _ => true,
    }
}

pub fn waits_for_shot(screen: &Screen, charging: bool) -> bool {
    charging && *screen == Screen::Battle
}

pub fn keepable(screen: &Screen) -> Option<Screen> {
    let wrapped = |previous: &Screen, wrap: &dyn Fn(Box<Screen>) -> Screen| {
        let kept = keepable(previous)?;
        if kept == Screen::Menu && *previous != Screen::Menu {
            return Some(Screen::Menu);
        }
        Some(wrap(Box::new(kept)))
    };
    match screen {
        Screen::HostLobby | Screen::NearbyList | Screen::ClientLobby | Screen::Failed(_) => None,
        Screen::Dev
        | Screen::DevSprites
        | Screen::DevSounds
        | Screen::DevChat
        | Screen::DevBots => Some(Screen::Menu),
        Screen::MissionEnd(subject, level) => Some(Screen::Mission(*subject, *level)),
        Screen::LessonEnd(element) => Some(Screen::Lesson(*element)),
        Screen::Paused(previous) => wrapped(previous, &Screen::Paused),
        Screen::Settings(previous) => wrapped(previous, &Screen::Settings),
        Screen::Skins(target, previous) => wrapped(previous, &|kept| Screen::Skins(*target, kept)),
        _ => Some(screen.clone()),
    }
}

mod flat_screen {
    use crate::screens::{Screen, SkinTarget};
    use serde::de::Error as _;
    use serde::ser::Error as _;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use sf_game::tutorial::{Level, Subject};
    use sf_sim::Material;

    const DEEPEST: usize = 4;

    #[derive(Serialize, Deserialize)]
    enum Layer {
        Paused,
        Settings,
        Skins(SkinTarget),
    }

    #[derive(Serialize, Deserialize)]
    enum Leaf {
        Menu,
        PlayMenu,
        OnlineMenu,
        LocalSetup,
        Build,
        Battle,
        RoundEnd,
        MatchEnd,
        Tutorial,
        Mission(Subject, Level),
        Lesson(Material),
        JoinForm,
    }

    pub fn serialize<S: Serializer>(screen: &Screen, serializer: S) -> Result<S::Ok, S::Error> {
        let mut layers = Vec::new();
        let mut current = screen;
        let leaf = loop {
            let (layer, previous) = match current {
                Screen::Paused(previous) => (Layer::Paused, previous),
                Screen::Settings(previous) => (Layer::Settings, previous),
                Screen::Skins(target, previous) => (Layer::Skins(*target), previous),
                Screen::Menu => break Leaf::Menu,
                Screen::PlayMenu => break Leaf::PlayMenu,
                Screen::OnlineMenu => break Leaf::OnlineMenu,
                Screen::LocalSetup => break Leaf::LocalSetup,
                Screen::Build => break Leaf::Build,
                Screen::Battle => break Leaf::Battle,
                Screen::RoundEnd => break Leaf::RoundEnd,
                Screen::MatchEnd => break Leaf::MatchEnd,
                Screen::Tutorial => break Leaf::Tutorial,
                Screen::Mission(subject, level) => break Leaf::Mission(*subject, *level),
                Screen::Lesson(element) => break Leaf::Lesson(*element),
                Screen::JoinForm => break Leaf::JoinForm,
                _ => return Err(S::Error::custom("screen")),
            };
            layers.push(layer);
            current = previous;
        };
        (layers, leaf).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Screen, D::Error> {
        let (layers, leaf) = <(Vec<Layer>, Leaf)>::deserialize(deserializer)?;
        if layers.len() > DEEPEST {
            return Err(D::Error::custom("screen"));
        }
        let leaf = match leaf {
            Leaf::Menu => Screen::Menu,
            Leaf::PlayMenu => Screen::PlayMenu,
            Leaf::OnlineMenu => Screen::OnlineMenu,
            Leaf::LocalSetup => Screen::LocalSetup,
            Leaf::Build => Screen::Build,
            Leaf::Battle => Screen::Battle,
            Leaf::RoundEnd => Screen::RoundEnd,
            Leaf::MatchEnd => Screen::MatchEnd,
            Leaf::Tutorial => Screen::Tutorial,
            Leaf::Mission(subject, level) => Screen::Mission(subject, level),
            Leaf::Lesson(element) => Screen::Lesson(element),
            Leaf::JoinForm => Screen::JoinForm,
        };
        Ok(layers.into_iter().rev().fold(leaf, |inner, layer| {
            let inner = Box::new(inner);
            match layer {
                Layer::Paused => Screen::Paused(inner),
                Layer::Settings => Screen::Settings(inner),
                Layer::Skins(target) => Screen::Skins(target, inner),
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::SkinTarget;

    #[test]
    fn the_nearby_list_is_not_kept() {
        assert_eq!(keepable(&Screen::NearbyList), None);
        let editor = Screen::Skins(SkinTarget::Online, Box::new(Screen::NearbyList));
        assert_eq!(keepable(&editor), None);
    }
}
