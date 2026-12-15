#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    LocalSetup,
    Build,
    Battle,
    RoundEnd,
    MatchEnd,
    Sandbox,
    Paused(Box<Screen>),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Local,
    Sandbox,
    Host,
    Join,
    Quit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScreenEvent {
    Menu(MenuItem),
    StartLocal,
    BuildDone,
    RoundOver,
    MatchOver,
    Continue,
    Pause,
    Resume,
    Abandon,
    Back,
}

pub const MENU_ITEMS: [(MenuItem, &str, bool); 5] = [
    (MenuItem::Local, "Partie locale", true),
    (MenuItem::Sandbox, "Bac à sable", true),
    (MenuItem::Host, "Héberger", false),
    (MenuItem::Join, "Rejoindre", false),
    (MenuItem::Quit, "Quitter", true),
];

pub fn next_screen(current: &Screen, event: &ScreenEvent) -> Option<Screen> {
    match (current, event) {
        (Screen::Menu, ScreenEvent::Menu(MenuItem::Local)) => Some(Screen::LocalSetup),
        (Screen::Menu, ScreenEvent::Menu(MenuItem::Sandbox)) => Some(Screen::Sandbox),
        (Screen::Sandbox | Screen::LocalSetup, ScreenEvent::Back) => Some(Screen::Menu),
        (Screen::LocalSetup, ScreenEvent::StartLocal) => Some(Screen::Build),
        (Screen::Build, ScreenEvent::BuildDone) => Some(Screen::Battle),
        (Screen::Battle, ScreenEvent::RoundOver) => Some(Screen::RoundEnd),
        (Screen::RoundEnd, ScreenEvent::Continue) => Some(Screen::Battle),
        (Screen::Battle | Screen::RoundEnd, ScreenEvent::MatchOver) => Some(Screen::MatchEnd),
        (Screen::MatchEnd, ScreenEvent::Continue) => Some(Screen::Menu),
        (Screen::Build | Screen::Battle | Screen::RoundEnd, ScreenEvent::Pause) => {
            Some(Screen::Paused(Box::new(current.clone())))
        }
        (Screen::Paused(previous), ScreenEvent::Resume) => Some((**previous).clone()),
        (Screen::Paused(_), ScreenEvent::Abandon) => Some(Screen::Menu),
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
    fn menu_transitions() {
        assert_eq!(
            go(Screen::Menu, ScreenEvent::Menu(MenuItem::Local)),
            Some(Screen::LocalSetup)
        );
        assert_eq!(
            go(Screen::Menu, ScreenEvent::Menu(MenuItem::Sandbox)),
            Some(Screen::Sandbox)
        );
        assert_eq!(go(Screen::Sandbox, ScreenEvent::Back), Some(Screen::Menu));
        assert_eq!(
            go(Screen::LocalSetup, ScreenEvent::Back),
            Some(Screen::Menu)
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
    fn pause_resume_returns_to_the_same_screen() {
        for screen in [Screen::Build, Screen::Battle, Screen::RoundEnd] {
            let paused = go(screen.clone(), ScreenEvent::Pause).unwrap();
            assert_eq!(paused, Screen::Paused(Box::new(screen.clone())));
            assert_eq!(go(paused, ScreenEvent::Resume), Some(screen));
        }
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
    fn invalid_events_are_ignored() {
        assert_eq!(go(Screen::Menu, ScreenEvent::Back), None);
        assert_eq!(go(Screen::Menu, ScreenEvent::Menu(MenuItem::Host)), None);
        assert_eq!(go(Screen::Menu, ScreenEvent::Menu(MenuItem::Quit)), None);
        assert_eq!(go(Screen::Battle, ScreenEvent::BuildDone), None);
        assert_eq!(go(Screen::Menu, ScreenEvent::Pause), None);
        assert_eq!(go(Screen::Sandbox, ScreenEvent::Pause), None);
        assert_eq!(go(Screen::Battle, ScreenEvent::Resume), None);
        assert_eq!(go(Screen::Build, ScreenEvent::Abandon), None);
    }

    #[test]
    fn menu_items_order_and_availability() {
        let items: Vec<(MenuItem, &str, bool)> = MENU_ITEMS.to_vec();
        assert_eq!(
            items,
            vec![
                (MenuItem::Local, "Partie locale", true),
                (MenuItem::Sandbox, "Bac à sable", true),
                (MenuItem::Host, "Héberger", false),
                (MenuItem::Join, "Rejoindre", false),
                (MenuItem::Quit, "Quitter", true),
            ]
        );
    }
}
