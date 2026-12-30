use crate::access::Access;
use serde::{Deserialize, Serialize};
use sf_assets::Icon;
use sf_game::Phase;
use sf_game::tutorial::{Level, Subject};
use sf_sim::Material;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkinTarget {
    Seat(usize),
    Online,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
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
    MissionEnd(Subject, Level),
    Lesson(Material),
    LessonEnd(Material),
    Dev,
    DevSprites,
    DevSounds,
    DevChat,
    DevBots,
    HostLobby,
    JoinForm,
    NearbyList,
    ClientLobby,
    Failed(String),
    Paused(Box<Screen>),
    Settings(Box<Screen>),
    Skins(SkinTarget, Box<Screen>),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Play,
    Local,
    Online,
    Tutorial,
    Host,
    Join,
    Settings,
    Dev,
    DevSprites,
    DevSounds,
    DevChat,
    DevBots,
    DevPlayground,
    DevRoom,
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScreenEvent {
    Menu(MenuItem),
    StartLocal,
    StartOnline,
    JoinOnline,
    BrowseNearby,
    PickFailed(String),
    OnlineBuild,
    Failed(String),
    BuildDone,
    RoundOver,
    MatchOver,
    StartMission(Subject, Level),
    MissionOver,
    StartLesson(Material),
    LessonOver,
    Experiment,
    Continue,
    Pause,
    Resume,
    Abandon,
    OpenSettings,
    OpenSkins(SkinTarget),
    Back,
}

pub const DEV_ITEMS: [(MenuItem, &str); 6] = [
    (MenuItem::DevSprites, "Sprites et animations"),
    (MenuItem::DevSounds, "Sons"),
    (MenuItem::DevChat, "Chat et réactions"),
    (MenuItem::DevBots, "Intelligence des bots"),
    (MenuItem::DevPlayground, "Terrain d'essai"),
    (MenuItem::DevRoom, "Salon simulé"),
];

pub fn menu_items(dev: bool, quit: bool) -> Vec<(MenuItem, &'static str)> {
    let mut items = vec![(MenuItem::Play, "Jouer"), (MenuItem::Settings, "Réglages")];
    if dev {
        items.push((MenuItem::Dev, "Développement"));
    }
    if quit {
        items.push((MenuItem::Quit, "Quitter"));
    }
    items
}

const PLAY_ITEMS: [(MenuItem, &str); 3] = [
    (MenuItem::Local, "Locale"),
    (MenuItem::Online, "En ligne"),
    (MenuItem::Tutorial, "Tutoriel"),
];

pub fn play_items(access: Access) -> Vec<(MenuItem, &'static str)> {
    PLAY_ITEMS
        .into_iter()
        .filter(|(item, _)| *item != MenuItem::Online || access != Access::Nothing)
        .collect()
}

pub fn play_focus(before: &[(MenuItem, &str)], after: &[(MenuItem, &str)], focus: usize) -> usize {
    match before.get(focus) {
        Some((item, _)) => after
            .iter()
            .position(|(other, _)| other == item)
            .unwrap_or_default(),
        None => after.len(),
    }
}

const ONLINE_ITEMS: [(MenuItem, &str); 2] =
    [(MenuItem::Host, "Héberger"), (MenuItem::Join, "Rejoindre")];

pub fn online_items(access: Access, can_host: bool) -> Vec<(MenuItem, &'static str)> {
    ONLINE_ITEMS
        .into_iter()
        .filter(|(item, _)| can_host || access != Access::Bluetooth || *item != MenuItem::Host)
        .collect()
}

impl MenuItem {
    pub fn icon(self) -> Icon {
        match self {
            MenuItem::Play => Icon::Play,
            MenuItem::Local => Icon::Users,
            MenuItem::Online => Icon::Globe,
            MenuItem::Tutorial => Icon::GraduationCap,
            MenuItem::Host => Icon::Server,
            MenuItem::Join => Icon::Wifi,
            MenuItem::Settings => Icon::Settings,
            MenuItem::Dev | MenuItem::DevSprites => Icon::Paintbrush,
            MenuItem::DevSounds => Icon::Volume,
            MenuItem::DevChat => Icon::MessageCircle,
            MenuItem::DevBots => Icon::Bot,
            MenuItem::DevPlayground => Icon::Map,
            MenuItem::DevRoom => Icon::Wifi,
            MenuItem::Quit => Icon::LogOut,
        }
    }
}

pub fn resume_event(phase: Phase) -> Option<ScreenEvent> {
    match phase {
        Phase::RoundOver => Some(ScreenEvent::RoundOver),
        Phase::MatchOver => Some(ScreenEvent::MatchOver),
        _ => None,
    }
}

pub fn next_screen(current: &Screen, event: &ScreenEvent) -> Option<Screen> {
    match (current, event) {
        (Screen::Menu, ScreenEvent::Menu(MenuItem::Play)) => Some(Screen::PlayMenu),
        (Screen::Menu, ScreenEvent::Menu(MenuItem::Dev)) => Some(Screen::Dev),
        (Screen::Dev, ScreenEvent::Menu(MenuItem::DevSprites)) => Some(Screen::DevSprites),
        (Screen::Dev, ScreenEvent::Menu(MenuItem::DevSounds)) => Some(Screen::DevSounds),
        (Screen::Dev, ScreenEvent::Menu(MenuItem::DevChat)) => Some(Screen::DevChat),
        (Screen::Dev, ScreenEvent::Menu(MenuItem::DevBots)) => Some(Screen::DevBots),
        (Screen::Dev, ScreenEvent::Menu(MenuItem::DevPlayground)) => Some(Screen::Build),
        (Screen::Dev, ScreenEvent::Menu(MenuItem::DevRoom)) => Some(Screen::Build),
        (Screen::Dev, ScreenEvent::Back) => Some(Screen::Menu),
        (Screen::DevSprites, ScreenEvent::Back) => Some(Screen::Dev),
        (Screen::DevSounds, ScreenEvent::Back) => Some(Screen::Dev),
        (Screen::DevChat, ScreenEvent::Back) => Some(Screen::Dev),
        (Screen::DevBots, ScreenEvent::Back) => Some(Screen::Dev),
        (Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Local)) => Some(Screen::LocalSetup),
        (Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Online)) => Some(Screen::OnlineMenu),
        (Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Tutorial)) => Some(Screen::Tutorial),
        (Screen::PlayMenu, ScreenEvent::Back) => Some(Screen::Menu),
        (Screen::OnlineMenu, ScreenEvent::Menu(MenuItem::Host)) => Some(Screen::HostLobby),
        (Screen::OnlineMenu, ScreenEvent::Menu(MenuItem::Join)) => Some(Screen::JoinForm),
        (Screen::OnlineMenu, ScreenEvent::BrowseNearby) => Some(Screen::NearbyList),
        (Screen::Menu, ScreenEvent::Menu(MenuItem::Settings)) => {
            Some(Screen::Settings(Box::new(Screen::Menu)))
        }
        (Screen::Paused(_), ScreenEvent::OpenSettings) => {
            Some(Screen::Settings(Box::new(current.clone())))
        }
        (Screen::Settings(previous), ScreenEvent::Back) => Some((**previous).clone()),
        (
            Screen::LocalSetup
            | Screen::HostLobby
            | Screen::JoinForm
            | Screen::NearbyList
            | Screen::ClientLobby,
            ScreenEvent::OpenSkins(target),
        ) => Some(Screen::Skins(*target, Box::new(current.clone()))),
        (Screen::Skins(_, origin), ScreenEvent::Back) => Some((**origin).clone()),
        (
            Screen::HostLobby | Screen::JoinForm | Screen::NearbyList | Screen::ClientLobby,
            ScreenEvent::Back,
        ) => Some(Screen::OnlineMenu),
        (Screen::LocalSetup | Screen::OnlineMenu, ScreenEvent::Back) => Some(Screen::PlayMenu),
        (Screen::Failed(_), ScreenEvent::Back) => Some(Screen::OnlineMenu),
        (Screen::OnlineMenu | Screen::JoinForm | Screen::NearbyList, ScreenEvent::JoinOnline) => {
            Some(Screen::ClientLobby)
        }
        (Screen::OnlineMenu, ScreenEvent::PickFailed(reason)) => {
            Some(Screen::Failed(reason.clone()))
        }
        (Screen::HostLobby, ScreenEvent::StartOnline) => Some(Screen::Build),
        (Screen::ClientLobby, ScreenEvent::OnlineBuild) => Some(Screen::Build),
        (Screen::Menu | Screen::OnlineMenu | Screen::Failed(_), ScreenEvent::Failed(_)) => None,
        (_, ScreenEvent::Failed(reason)) => Some(Screen::Failed(reason.clone())),
        (Screen::LocalSetup, ScreenEvent::StartLocal) => Some(Screen::Build),
        (Screen::Build, ScreenEvent::BuildDone) => Some(Screen::Battle),
        (Screen::Battle, ScreenEvent::RoundOver) => Some(Screen::RoundEnd),
        (Screen::RoundEnd, ScreenEvent::Continue) => Some(Screen::Battle),
        (Screen::Battle | Screen::RoundEnd, ScreenEvent::MatchOver) => Some(Screen::MatchEnd),
        (Screen::MatchEnd, ScreenEvent::Continue) => Some(Screen::Menu),
        (Screen::Tutorial, ScreenEvent::Back) => Some(Screen::PlayMenu),
        (Screen::Tutorial | Screen::MissionEnd(..), ScreenEvent::StartMission(subject, level)) => {
            Some(Screen::Mission(*subject, *level))
        }
        (Screen::Paused(previous), ScreenEvent::StartMission(subject, level))
            if matches!(**previous, Screen::Mission(..)) =>
        {
            Some(Screen::Mission(*subject, *level))
        }
        (Screen::Mission(subject, level), ScreenEvent::MissionOver) => {
            Some(Screen::MissionEnd(*subject, *level))
        }
        (Screen::MissionEnd(..) | Screen::LessonEnd(_), ScreenEvent::Back) => {
            Some(Screen::Tutorial)
        }
        (Screen::Tutorial | Screen::LessonEnd(_), ScreenEvent::StartLesson(element)) => {
            Some(Screen::Lesson(*element))
        }
        (Screen::Lesson(element), ScreenEvent::LessonOver) => Some(Screen::LessonEnd(*element)),
        (Screen::LessonEnd(element), ScreenEvent::Experiment) => Some(Screen::Lesson(*element)),
        (
            Screen::Build
            | Screen::Battle
            | Screen::RoundEnd
            | Screen::Mission(..)
            | Screen::Lesson(_),
            ScreenEvent::Pause,
        ) => Some(Screen::Paused(Box::new(current.clone()))),
        (Screen::Paused(previous), ScreenEvent::Resume) => Some((**previous).clone()),
        (Screen::Paused(previous), ScreenEvent::Abandon) => Some(match **previous {
            Screen::Mission(..) | Screen::Lesson(_) => Screen::Tutorial,
            _ => Screen::Menu,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(current: Screen, event: ScreenEvent) -> Option<Screen> {
        next_screen(&current, &event)
    }

    #[test]
    fn a_lesson_goes_from_the_page_to_its_card_and_back() {
        use sf_sim::Material::{Rock, Sand};
        let start = ScreenEvent::StartLesson(Rock);
        assert_eq!(
            go(Screen::Tutorial, start.clone()),
            Some(Screen::Lesson(Rock))
        );
        assert_eq!(
            go(Screen::Lesson(Rock), ScreenEvent::LessonOver),
            Some(Screen::LessonEnd(Rock))
        );
        assert_eq!(
            go(Screen::LessonEnd(Rock), ScreenEvent::Experiment),
            Some(Screen::Lesson(Rock))
        );
        assert_eq!(
            go(Screen::LessonEnd(Rock), ScreenEvent::StartLesson(Sand)),
            Some(Screen::Lesson(Sand))
        );
        assert_eq!(
            go(Screen::LessonEnd(Rock), ScreenEvent::Back),
            Some(Screen::Tutorial)
        );
        let paused = Screen::Paused(Box::new(Screen::Lesson(Rock)));
        assert_eq!(
            go(Screen::Lesson(Rock), ScreenEvent::Pause),
            Some(paused.clone())
        );
        assert_eq!(
            go(paused.clone(), ScreenEvent::Resume),
            Some(Screen::Lesson(Rock))
        );
        assert_eq!(go(paused, ScreenEvent::Abandon), Some(Screen::Tutorial));
    }

    #[test]
    fn menu_transitions() {
        assert_eq!(
            go(Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Local)),
            Some(Screen::LocalSetup)
        );
        assert_eq!(
            go(Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Tutorial)),
            Some(Screen::Tutorial)
        );
        assert_eq!(
            go(Screen::LocalSetup, ScreenEvent::Back),
            Some(Screen::PlayMenu)
        );
        assert_eq!(
            go(Screen::LocalSetup, ScreenEvent::StartLocal),
            Some(Screen::Build)
        );
        assert_eq!(
            go(Screen::Build, ScreenEvent::BuildDone),
            Some(Screen::Battle)
        );
        assert_eq!(
            go(Screen::Battle, ScreenEvent::RoundOver),
            Some(Screen::RoundEnd)
        );
        assert_eq!(
            go(Screen::RoundEnd, ScreenEvent::Continue),
            Some(Screen::Battle)
        );
        assert_eq!(
            go(Screen::Battle, ScreenEvent::MatchOver),
            Some(Screen::MatchEnd)
        );
        assert_eq!(
            go(Screen::RoundEnd, ScreenEvent::MatchOver),
            Some(Screen::MatchEnd)
        );
        assert_eq!(
            go(Screen::MatchEnd, ScreenEvent::Continue),
            Some(Screen::Menu)
        );
    }

    #[test]
    fn online_screen_transitions() {
        assert_eq!(
            go(Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Online)),
            Some(Screen::OnlineMenu)
        );
        assert_eq!(
            go(Screen::OnlineMenu, ScreenEvent::Menu(MenuItem::Host)),
            Some(Screen::HostLobby)
        );
        assert_eq!(
            go(Screen::OnlineMenu, ScreenEvent::Menu(MenuItem::Join)),
            Some(Screen::JoinForm)
        );
        assert_eq!(go(Screen::Menu, ScreenEvent::Menu(MenuItem::Host)), None);
        assert_eq!(go(Screen::Menu, ScreenEvent::Menu(MenuItem::Join)), None);
        assert_eq!(
            go(Screen::OnlineMenu, ScreenEvent::Back),
            Some(Screen::PlayMenu)
        );
        assert_eq!(
            go(Screen::JoinForm, ScreenEvent::JoinOnline),
            Some(Screen::ClientLobby)
        );
        assert_eq!(
            go(Screen::HostLobby, ScreenEvent::StartOnline),
            Some(Screen::Build)
        );
        assert_eq!(
            go(Screen::ClientLobby, ScreenEvent::OnlineBuild),
            Some(Screen::Build)
        );
        assert_eq!(
            go(Screen::Build, ScreenEvent::BuildDone),
            Some(Screen::Battle)
        );
        for screen in [Screen::HostLobby, Screen::JoinForm, Screen::ClientLobby] {
            assert_eq!(go(screen, ScreenEvent::Back), Some(Screen::OnlineMenu));
        }
        let failed = Screen::Failed("Salon plein".to_string());
        for screen in [
            Screen::JoinForm,
            Screen::ClientLobby,
            Screen::HostLobby,
            Screen::Build,
            Screen::Battle,
            Screen::RoundEnd,
        ] {
            assert_eq!(
                go(screen, ScreenEvent::Failed("Salon plein".to_string())),
                Some(failed.clone())
            );
        }
        assert_eq!(go(failed, ScreenEvent::Back), Some(Screen::OnlineMenu));
        assert_eq!(go(Screen::Menu, ScreenEvent::Failed("x".to_string())), None);
        assert_eq!(
            go(Screen::OnlineMenu, ScreenEvent::Failed("x".to_string())),
            None
        );
        assert_eq!(go(Screen::Menu, ScreenEvent::JoinOnline), None);
    }

    #[test]
    fn nearby_screen_transitions() {
        assert_eq!(
            go(Screen::OnlineMenu, ScreenEvent::BrowseNearby),
            Some(Screen::NearbyList)
        );
        assert_eq!(go(Screen::Menu, ScreenEvent::BrowseNearby), None);
        assert_eq!(
            go(Screen::NearbyList, ScreenEvent::Back),
            Some(Screen::OnlineMenu)
        );
        assert_eq!(
            go(Screen::NearbyList, ScreenEvent::JoinOnline),
            Some(Screen::ClientLobby)
        );
        let editor = Screen::Skins(SkinTarget::Online, Box::new(Screen::NearbyList));
        assert_eq!(
            go(
                Screen::NearbyList,
                ScreenEvent::OpenSkins(SkinTarget::Online)
            ),
            Some(editor.clone())
        );
        assert_eq!(go(editor, ScreenEvent::Back), Some(Screen::NearbyList));
        assert_eq!(
            go(
                Screen::NearbyList,
                ScreenEvent::Failed("Bluetooth indisponible".to_string())
            ),
            Some(Screen::Failed("Bluetooth indisponible".to_string()))
        );
    }

    #[test]
    fn pause_resume_returns_to_the_same_screen() {
        for screen in [Screen::Build, Screen::Battle, Screen::RoundEnd] {
            let paused = go(screen.clone(), ScreenEvent::Pause).unwrap();
            assert_eq!(paused, Screen::Paused(Box::new(screen.clone())));
            assert_eq!(go(paused, ScreenEvent::Resume), Some(screen));
        }
    }

    #[test]
    fn resume_routes_finished_rounds_and_matches() {
        assert_eq!(resume_event(Phase::RoundOver), Some(ScreenEvent::RoundOver));
        assert_eq!(resume_event(Phase::MatchOver), Some(ScreenEvent::MatchOver));
        for phase in [
            Phase::Settle,
            Phase::Drop,
            Phase::TurnIntro,
            Phase::Action,
            Phase::Retreat,
            Phase::Resolve,
        ] {
            assert_eq!(resume_event(phase), None);
        }
        assert_eq!(
            go(Screen::Battle, resume_event(Phase::RoundOver).unwrap()),
            Some(Screen::RoundEnd)
        );
        assert_eq!(
            go(Screen::Battle, resume_event(Phase::MatchOver).unwrap()),
            Some(Screen::MatchEnd)
        );
        assert_eq!(
            go(Screen::RoundEnd, resume_event(Phase::MatchOver).unwrap()),
            Some(Screen::MatchEnd)
        );
        assert_eq!(
            go(Screen::RoundEnd, resume_event(Phase::RoundOver).unwrap()),
            None
        );
    }

    #[test]
    fn settings_open_from_menu_and_pause_and_return() {
        let from_menu = go(Screen::Menu, ScreenEvent::Menu(MenuItem::Settings)).unwrap();
        assert_eq!(from_menu, Screen::Settings(Box::new(Screen::Menu)));
        assert_eq!(go(from_menu, ScreenEvent::Back), Some(Screen::Menu));
        for screen in [Screen::Build, Screen::Battle, Screen::RoundEnd] {
            let paused = Screen::Paused(Box::new(screen));
            let settings = go(paused.clone(), ScreenEvent::OpenSettings).unwrap();
            assert_eq!(settings, Screen::Settings(Box::new(paused.clone())));
            assert_eq!(go(settings, ScreenEvent::Back), Some(paused));
        }
    }

    #[test]
    fn skins_screen_returns_to_its_origin() {
        let cases = [
            (Screen::LocalSetup, SkinTarget::Seat(2)),
            (Screen::HostLobby, SkinTarget::Online),
            (Screen::JoinForm, SkinTarget::Online),
            (Screen::ClientLobby, SkinTarget::Online),
        ];
        for (origin, target) in cases {
            let editor = go(origin.clone(), ScreenEvent::OpenSkins(target)).unwrap();
            assert_eq!(editor, Screen::Skins(target, Box::new(origin.clone())));
            assert_eq!(go(editor, ScreenEvent::Back), Some(origin));
        }
        assert_eq!(
            go(Screen::Menu, ScreenEvent::OpenSkins(SkinTarget::Online)),
            None
        );
        assert_eq!(
            go(Screen::Battle, ScreenEvent::OpenSkins(SkinTarget::Online)),
            None
        );
    }

    #[test]
    fn settings_ignore_unrelated_events() {
        let settings = Screen::Settings(Box::new(Screen::Menu));
        assert_eq!(go(settings.clone(), ScreenEvent::Resume), None);
        assert_eq!(go(settings.clone(), ScreenEvent::Abandon), None);
        assert_eq!(go(settings.clone(), ScreenEvent::OpenSettings), None);
        assert_eq!(go(Screen::Battle, ScreenEvent::OpenSettings), None);
        assert_eq!(
            go(settings, ScreenEvent::Failed("x".to_string())),
            Some(Screen::Failed("x".to_string()))
        );
    }

    #[test]
    fn abandon_returns_to_menu() {
        for screen in [Screen::Battle, Screen::Build] {
            assert_eq!(
                go(Screen::Paused(Box::new(screen)), ScreenEvent::Abandon),
                Some(Screen::Menu)
            );
        }
    }

    #[test]
    fn a_mission_starts_ends_and_returns_to_the_tutorial() {
        use sf_game::WeaponKind;
        let rocket = Subject::Weapon(WeaponKind::Rocket);
        let mine = Subject::Weapon(WeaponKind::Mine);
        let start = |subject| ScreenEvent::StartMission(subject, Level::Easy);
        let playing = Screen::Mission(rocket, Level::Easy);
        let ended = Screen::MissionEnd(rocket, Level::Easy);
        assert_eq!(go(Screen::Tutorial, start(rocket)), Some(playing.clone()));
        assert_eq!(
            go(playing.clone(), ScreenEvent::MissionOver),
            Some(ended.clone())
        );
        assert_eq!(
            go(ended.clone(), start(mine)),
            Some(Screen::Mission(mine, Level::Easy))
        );
        assert_eq!(go(ended, ScreenEvent::Back), Some(Screen::Tutorial));
        assert_eq!(
            go(Screen::Tutorial, ScreenEvent::Back),
            Some(Screen::PlayMenu)
        );
        let paused = go(playing.clone(), ScreenEvent::Pause).unwrap();
        assert_eq!(paused, Screen::Paused(Box::new(playing.clone())));
        assert_eq!(
            go(paused.clone(), ScreenEvent::Resume),
            Some(playing.clone())
        );
        assert_eq!(go(paused.clone(), start(rocket)), Some(playing));
        assert_eq!(go(paused, ScreenEvent::Abandon), Some(Screen::Tutorial));
        let battle = Screen::Paused(Box::new(Screen::Battle));
        assert_eq!(go(battle, start(rocket)), None);
    }

    #[test]
    fn invalid_events_are_ignored() {
        assert_eq!(go(Screen::Menu, ScreenEvent::Back), None);
        assert_eq!(go(Screen::Menu, ScreenEvent::Menu(MenuItem::Quit)), None);
        assert_eq!(go(Screen::Battle, ScreenEvent::BuildDone), None);
        assert_eq!(go(Screen::Menu, ScreenEvent::Pause), None);
        assert_eq!(go(Screen::Battle, ScreenEvent::Resume), None);
        assert_eq!(go(Screen::Build, ScreenEvent::Abandon), None);
    }

    #[test]
    fn home_offers_play_settings_quit() {
        assert_eq!(
            menu_items(false, true),
            vec![
                (MenuItem::Play, "Jouer"),
                (MenuItem::Settings, "Réglages"),
                (MenuItem::Quit, "Quitter"),
            ]
        );
    }

    #[test]
    fn menu_items_put_development_before_quit() {
        let items = menu_items(true, true);
        assert_eq!(items.len(), 4);
        assert_eq!(items[2], (MenuItem::Dev, "Développement"));
        assert_eq!(items[3].0, MenuItem::Quit);
        assert_eq!(MenuItem::Dev.icon(), Icon::Paintbrush);
    }

    #[test]
    fn development_screens_chain_and_go_back() {
        assert_eq!(
            go(Screen::Menu, ScreenEvent::Menu(MenuItem::Dev)),
            Some(Screen::Dev)
        );
        assert_eq!(
            go(Screen::Dev, ScreenEvent::Menu(MenuItem::DevSprites)),
            Some(Screen::DevSprites)
        );
        assert_eq!(go(Screen::DevSprites, ScreenEvent::Back), Some(Screen::Dev));
        assert_eq!(
            go(Screen::Dev, ScreenEvent::Menu(MenuItem::DevSounds)),
            Some(Screen::DevSounds)
        );
        assert_eq!(MenuItem::DevSounds.icon(), Icon::Volume);
        assert_eq!(
            go(Screen::Dev, ScreenEvent::Menu(MenuItem::DevRoom)),
            Some(Screen::Build)
        );
        assert_eq!(MenuItem::DevRoom.icon(), Icon::Wifi);
        assert_eq!(
            go(Screen::Dev, ScreenEvent::Menu(MenuItem::DevBots)),
            Some(Screen::DevBots)
        );
        assert_eq!(MenuItem::DevBots.icon(), Icon::Bot);
        assert_eq!(go(Screen::DevBots, ScreenEvent::Back), Some(Screen::Dev));
        assert_eq!(go(Screen::DevSounds, ScreenEvent::Back), Some(Screen::Dev));
        assert_eq!(go(Screen::Dev, ScreenEvent::Back), Some(Screen::Menu));
    }

    #[test]
    fn the_online_button_only_disappears_without_any_access() {
        let without: Vec<MenuItem> = play_items(Access::Nothing)
            .into_iter()
            .map(|(item, _)| item)
            .collect();
        assert_eq!(without, vec![MenuItem::Local, MenuItem::Tutorial]);
        for access in [Access::Internet, Access::Bluetooth] {
            assert_eq!(play_items(access), PLAY_ITEMS.to_vec());
        }
    }

    #[test]
    fn the_focus_stays_on_its_button_when_the_online_button_changes() {
        let all = play_items(Access::Internet);
        let without = play_items(Access::Nothing);
        assert_eq!(play_focus(&all, &without, 0), 0);
        assert_eq!(play_focus(&all, &without, 1), 0);
        assert_eq!(play_focus(&all, &without, 2), 1);
        assert_eq!(play_focus(&all, &without, 3), 2);
        assert_eq!(play_focus(&without, &all, 0), 0);
        assert_eq!(play_focus(&without, &all, 1), 2);
        assert_eq!(play_focus(&without, &all, 2), 3);
    }

    #[test]
    fn play_menu_offers_local_online_tutorial() {
        let items: Vec<(MenuItem, &str)> = PLAY_ITEMS.to_vec();
        assert_eq!(
            items,
            vec![
                (MenuItem::Local, "Locale"),
                (MenuItem::Online, "En ligne"),
                (MenuItem::Tutorial, "Tutoriel"),
            ]
        );
    }

    #[test]
    fn play_menu_transitions() {
        assert_eq!(
            go(Screen::Menu, ScreenEvent::Menu(MenuItem::Play)),
            Some(Screen::PlayMenu)
        );
        assert_eq!(
            go(Screen::Menu, ScreenEvent::Menu(MenuItem::Settings)),
            Some(Screen::Settings(Box::new(Screen::Menu)))
        );
        assert_eq!(
            go(Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Local)),
            Some(Screen::LocalSetup)
        );
        assert_eq!(
            go(Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Online)),
            Some(Screen::OnlineMenu)
        );
        assert_eq!(
            go(Screen::PlayMenu, ScreenEvent::Menu(MenuItem::Tutorial)),
            Some(Screen::Tutorial)
        );
        assert_eq!(MenuItem::Tutorial.icon(), Icon::GraduationCap);
        assert_eq!(go(Screen::PlayMenu, ScreenEvent::Back), Some(Screen::Menu));
        assert_eq!(go(Screen::Menu, ScreenEvent::Menu(MenuItem::Local)), None);
    }

    #[test]
    fn tutorial_back_returns_to_play_menu() {
        let next = go(Screen::Tutorial, ScreenEvent::Back);
        assert_eq!(next, Some(Screen::PlayMenu));
        assert_eq!(
            go(next.unwrap(), ScreenEvent::Menu(MenuItem::Tutorial)),
            Some(Screen::Tutorial)
        );
    }

    #[test]
    fn back_from_play_children_returns_to_play_menu() {
        for screen in [Screen::LocalSetup, Screen::OnlineMenu, Screen::Tutorial] {
            assert_eq!(go(screen, ScreenEvent::Back), Some(Screen::PlayMenu));
        }
    }

    #[test]
    fn a_system_that_keeps_its_apps_open_has_no_quit_item() {
        let labels: Vec<&str> = menu_items(false, false)
            .iter()
            .map(|(_, label)| *label)
            .collect();
        assert_eq!(labels, ["Jouer", "Réglages"]);
        assert!(
            menu_items(true, false)
                .iter()
                .all(|(item, _)| *item != MenuItem::Quit)
        );
    }

    #[test]
    fn online_items_hide_hosting_where_only_joining_is_possible() {
        let both = vec![(MenuItem::Host, "Héberger"), (MenuItem::Join, "Rejoindre")];
        let joining = vec![(MenuItem::Join, "Rejoindre")];
        for (access, can_host, expected) in [
            (Access::Internet, true, &both),
            (Access::Internet, false, &both),
            (Access::Bluetooth, true, &both),
            (Access::Bluetooth, false, &joining),
        ] {
            assert_eq!(
                &online_items(access, can_host),
                expected,
                "{access:?} {can_host}"
            );
        }
    }

    #[test]
    fn a_game_picked_in_the_browser_leads_to_the_lobby_or_to_an_error() {
        assert_eq!(
            go(Screen::OnlineMenu, ScreenEvent::JoinOnline),
            Some(Screen::ClientLobby)
        );
        assert_eq!(
            go(
                Screen::OnlineMenu,
                ScreenEvent::PickFailed("Zut".to_string())
            ),
            Some(Screen::Failed("Zut".to_string()))
        );
        assert_eq!(
            go(Screen::Menu, ScreenEvent::PickFailed("Zut".to_string())),
            None
        );
    }
}
