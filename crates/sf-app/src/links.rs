use crate::screens::Screen;
use sf_net::{JoinLink, RoomCode, SignalingServer};

pub type Room = (RoomCode, SignalingServer);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkChoice {
    Nothing,
    Join,
    Prefill,
    Ask,
}

pub fn link_busy(screen: &Screen, has_run: bool, has_online: bool) -> bool {
    !matches!(screen, Screen::Failed(_)) && (has_run || has_online)
}

fn server_of(link: &JoinLink, default: &SignalingServer) -> Option<SignalingServer> {
    match &link.signaling {
        Some(spec) => SignalingServer::parse(spec).ok(),
        None => Some(default.clone()),
    }
}

pub fn link_entry(link: &JoinLink, default: &SignalingServer) -> LinkChoice {
    if server_of(link, default).as_ref() == Some(default) {
        LinkChoice::Join
    } else {
        LinkChoice::Prefill
    }
}

pub fn link_choice(
    link: &JoinLink,
    room: Option<&Room>,
    busy: bool,
    default: &SignalingServer,
) -> LinkChoice {
    if !busy {
        return link_entry(link, default);
    }
    let same_room = room.is_some_and(|(code, server)| {
        *code == link.code && server_of(link, default).as_ref() == Some(server)
    });
    if same_room {
        LinkChoice::Nothing
    } else {
        LinkChoice::Ask
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> JoinLink {
        JoinLink::parse(text).unwrap()
    }

    fn room(code: &str, server: SignalingServer) -> Room {
        (RoomCode::parse(code).unwrap(), server)
    }

    fn public() -> SignalingServer {
        SignalingServer::public_cloud()
    }

    #[test]
    fn a_player_is_busy_in_a_room_or_a_match() {
        assert!(!link_busy(&Screen::Menu, false, false));
        assert!(!link_busy(&Screen::LocalSetup, false, false));
        assert!(!link_busy(&Screen::JoinForm, false, false));
        assert!(link_busy(&Screen::HostLobby, false, true));
        assert!(link_busy(&Screen::ClientLobby, false, true));
        assert!(link_busy(&Screen::Build, true, false));
        assert!(link_busy(&Screen::Battle, true, false));
        assert!(link_busy(
            &Screen::Paused(Box::new(Screen::Battle)),
            true,
            false
        ));
        assert!(!link_busy(&Screen::Failed("x".to_string()), false, true));
    }

    #[test]
    fn a_free_player_joins_the_usual_server_at_once() {
        assert_eq!(
            link_choice(&link("sf://join/K7Q2PX"), None, false, &public()),
            LinkChoice::Join
        );
    }

    #[test]
    fn another_signaling_server_only_fills_the_form() {
        let custom = link("sf://join/K7Q2PX?s=signal.example.org:9000");
        assert_eq!(
            link_choice(&custom, None, false, &public()),
            LinkChoice::Prefill
        );
        assert_eq!(link_entry(&custom, &public()), LinkChoice::Prefill);
        let chosen = SignalingServer::parse("signal.example.org:9000").unwrap();
        assert_eq!(link_choice(&custom, None, false, &chosen), LinkChoice::Join);
    }

    #[test]
    fn a_busy_player_is_asked_whatever_the_server() {
        for text in [
            "sf://join/K7Q2PX",
            "sf://join/K7Q2PX?s=signal.example.org:9000",
        ] {
            let current = room("ABCDEF", public());
            assert_eq!(
                link_choice(&link(text), Some(&current), true, &public()),
                LinkChoice::Ask
            );
            assert_eq!(
                link_choice(&link(text), None, true, &public()),
                LinkChoice::Ask
            );
        }
    }

    #[test]
    fn the_link_of_the_current_room_changes_nothing() {
        let current = room("K7Q2PX", public());
        assert_eq!(
            link_choice(&link("sf://join/K7Q2PX"), Some(&current), true, &public()),
            LinkChoice::Nothing
        );
        assert_eq!(
            link_choice(&link("sf://join/K7Q2PX"), Some(&current), false, &public()),
            LinkChoice::Join
        );
        let elsewhere = link("sf://join/K7Q2PX?s=signal.example.org:9000");
        assert_eq!(
            link_choice(&elsewhere, Some(&current), true, &public()),
            LinkChoice::Ask
        );
    }
}
