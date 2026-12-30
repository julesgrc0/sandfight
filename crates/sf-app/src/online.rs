use crate::skins::resolved_skins;
use crate::text_bridge::merge;
use sf_assets::skin::{Skin, SkinCode};
use sf_core::IRect;
use sf_game::{BuildCanvas, Game, GameEvent, GameSettings, TickInput};
use sf_net::{JoinLink, PeerId, RoomCode, Transport};
use sf_session::{
    ClientPhase, ClientSession, Distrust, HostPhase, HostSession, LobbyPlayer, NO_IDENTITY,
    RejectReason, sanitize_name,
};

pub const MAX_ONLINE_PLAYERS: usize = 8;
pub const MAX_NEARBY_PLAYERS: usize = 4;
pub const CONNECT_HINT_MS: u64 = 8_000;

const MIN_ONLINE_PLAYERS: usize = 2;
const HOST_LEFT_TEXT: &str = "L'hôte a quitté la partie";
pub const CONNECT_HINT_TEXT: &str = "Connexion lente : vérifiez le code";
pub const SEARCHING: &str = "Recherche...";
pub const OTHER_VERSION: &str = "Version différente";
pub const VISIBLE_NEARBY: &str = "Visible à proximité";
pub const NEARBY_HINT_TEXT: &str = "Connexion lente : rapprochez-vous";
pub const BAD_KEY_TEXT: &str = "Connexion refusée : identité invalide";
pub const UNTRUSTED_HOST_TEXT: &str = "Hôte non fiable : partie arrêtée";
pub const DISPUTED_HOST_TEXT: &str = "Désaccord répété avec l'hôte";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invite {
    Code(RoomCode),
    Nearby,
}

impl Invite {
    fn seats(&self) -> usize {
        match self {
            Invite::Code(_) => MAX_ONLINE_PLAYERS,
            Invite::Nearby => MAX_NEARBY_PLAYERS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinFormState {
    pub link: Option<JoinLink>,
    pub name: String,
}

pub fn join_form_state(code_text: &str, name_text: &str) -> JoinFormState {
    JoinFormState {
        link: JoinLink::parse(code_text.trim()).ok(),
        name: sanitize_name(name_text),
    }
}

pub fn lobby_rows(players: &[LobbyPlayer], local_index: Option<u8>) -> Vec<(String, bool)> {
    players
        .iter()
        .map(|player| (player.name.clone(), Some(player.index) == local_index))
        .collect()
}

pub fn lobby_skins(players: &[LobbyPlayer]) -> Vec<Skin> {
    let wanted: Vec<Skin> = players
        .iter()
        .map(|player| Skin::from_code(player.skin))
        .collect();
    resolved_skins(&wanted)
}

pub fn connect_hint_due(started_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(started_ms) >= CONNECT_HINT_MS
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlinePhase {
    Connecting,
    Lobby,
    Build,
    Playing,
    Over,
    Failed(String),
}

enum Session<T: Transport> {
    Host {
        session: Box<HostSession<T>>,
        invite: Invite,
    },
    Client {
        session: Box<ClientSession<T>>,
        nearby: bool,
    },
}

pub struct OnlineMatch<T: Transport> {
    session: Session<T>,
    left: bool,
}

pub fn rejection_text(reason: RejectReason) -> &'static str {
    match reason {
        RejectReason::Full => "Salon plein",
        RejectReason::AlreadyStarted => "Partie déjà commencée",
        RejectReason::BadVersion => "Version différente",
        RejectReason::BadKey => BAD_KEY_TEXT,
    }
}

pub fn distrust_text(why: Distrust) -> &'static str {
    match why {
        Distrust::Disputed => DISPUTED_HOST_TEXT,
        Distrust::Forged | Distrust::Unproven | Distrust::TwoFaced | Distrust::Outvoted => {
            UNTRUSTED_HOST_TEXT
        }
    }
}

fn online_settings(mut settings: GameSettings, invite: &Invite) -> GameSettings {
    settings.max_players = invite.seats() as u8;
    settings
}

impl<T: Transport> OnlineMatch<T> {
    pub fn host(
        transport: T,
        settings: GameSettings,
        name: &str,
        seed: u64,
        code: RoomCode,
        skin: SkinCode,
    ) -> Self {
        Self::open_room(transport, settings, name, seed, Invite::Code(code), skin)
    }

    pub fn host_nearby(
        transport: T,
        settings: GameSettings,
        name: &str,
        seed: u64,
        skin: SkinCode,
    ) -> Self {
        Self::open_room(transport, settings, name, seed, Invite::Nearby, skin)
    }

    fn open_room(
        transport: T,
        settings: GameSettings,
        name: &str,
        seed: u64,
        invite: Invite,
        skin: SkinCode,
    ) -> Self {
        let settings = online_settings(settings, &invite);
        let mut session = HostSession::new(transport, settings, name, seed);
        session.set_skin(skin);
        OnlineMatch {
            session: Session::Host {
                session: Box::new(session),
                invite,
            },
            left: false,
        }
    }

    pub fn join(transport: T, name: &str, skin: SkinCode) -> Self {
        Self::enter_room(transport, name, skin, false)
    }

    pub fn join_nearby(transport: T, name: &str, skin: SkinCode) -> Self {
        Self::enter_room(transport, name, skin, true)
    }

    fn enter_room(transport: T, name: &str, skin: SkinCode, nearby: bool) -> Self {
        let mut session = ClientSession::new(transport, name);
        session.set_skin(skin);
        OnlineMatch {
            session: Session::Client {
                session: Box::new(session),
                nearby,
            },
            left: false,
        }
    }

    pub fn set_skin(&mut self, skin: SkinCode) {
        match &mut self.session {
            Session::Host { session, .. } => session.set_skin(skin),
            Session::Client { session, .. } => session.set_skin(skin),
        }
    }

    pub fn update(&mut self, now_ms: u64) {
        match &mut self.session {
            Session::Host { session, .. } => session.update(now_ms),
            Session::Client { session, .. } => session.update(now_ms),
        }
    }

    pub fn tick(&mut self) {
        match &mut self.session {
            Session::Host { session, .. } => session.tick(),
            Session::Client { session, .. } => session.tick(),
        }
    }

    pub fn tick_idle(&mut self) {
        self.set_local_input(TickInput::default());
        self.tick();
    }

    pub fn round_trip_ms(&self, peer: PeerId) -> Option<u32> {
        match &self.session {
            Session::Host { session, .. } => session.round_trip_ms(peer),
            Session::Client { .. } => None,
        }
    }

    pub fn frames_behind(&self) -> u32 {
        match &self.session {
            Session::Host { session, .. } => session.frames_behind(),
            Session::Client { session, .. } => session.frames_behind(),
        }
    }

    pub fn waiting_for(&self) -> Option<u8> {
        match &self.session {
            Session::Host { session, .. } => session.waiting_for(),
            Session::Client { session, .. } => session.waiting_for(),
        }
    }

    pub fn take_resynced(&mut self) -> bool {
        match &mut self.session {
            Session::Host { .. } => false,
            Session::Client { session, .. } => session.take_resynced(),
        }
    }

    pub fn set_local_input(&mut self, input: TickInput) {
        match &mut self.session {
            Session::Host { session, .. } => session.set_local_input(input),
            Session::Client { session, .. } => session.set_local_input(input),
        }
    }

    pub fn phase(&self) -> OnlinePhase {
        match &self.session {
            Session::Host { session, invite } => match session.phase() {
                HostPhase::Lobby => match session.failure() {
                    Some(reason) if *invite == Invite::Nearby || reason == NO_IDENTITY => {
                        OnlinePhase::Failed(reason.to_string())
                    }
                    _ => OnlinePhase::Lobby,
                },
                HostPhase::Build { .. } => OnlinePhase::Build,
                HostPhase::Playing => OnlinePhase::Playing,
                HostPhase::Over => OnlinePhase::Over,
            },
            Session::Client { session, .. } => match session.phase() {
                ClientPhase::Connecting => OnlinePhase::Connecting,
                ClientPhase::Lobby => OnlinePhase::Lobby,
                ClientPhase::Build => OnlinePhase::Build,
                ClientPhase::Playing => OnlinePhase::Playing,
                ClientPhase::Rejected(reason) => {
                    OnlinePhase::Failed(rejection_text(*reason).to_string())
                }
                ClientPhase::Failed(reason) => OnlinePhase::Failed(reason.clone()),
                ClientPhase::Distrusted(why) => {
                    OnlinePhase::Failed(distrust_text(*why).to_string())
                }
                ClientPhase::Over if self.left || self.client_match_finished(session) => {
                    OnlinePhase::Over
                }
                ClientPhase::Over => OnlinePhase::Failed(HOST_LEFT_TEXT.to_string()),
            },
        }
    }

    pub fn table_code(&self) -> Option<String> {
        match &self.session {
            Session::Host { session, .. } => session.table_code(),
            Session::Client { session, .. } => session.table_code(),
        }
    }

    fn client_match_finished(&self, session: &ClientSession<T>) -> bool {
        session
            .game()
            .is_some_and(|game| game.phase() == sf_game::Phase::MatchOver)
    }

    pub fn is_host(&self) -> bool {
        matches!(self.session, Session::Host { .. })
    }

    pub fn invite(&self) -> Option<&Invite> {
        match &self.session {
            Session::Host { invite, .. } => Some(invite),
            Session::Client { .. } => None,
        }
    }

    pub fn code(&self) -> Option<RoomCode> {
        match self.invite()? {
            Invite::Code(code) => Some(code.clone()),
            Invite::Nearby => None,
        }
    }

    pub fn is_nearby(&self) -> bool {
        match &self.session {
            Session::Host { invite, .. } => *invite == Invite::Nearby,
            Session::Client { nearby, .. } => *nearby,
        }
    }

    pub fn players(&self) -> &[LobbyPlayer] {
        match &self.session {
            Session::Host { session, .. } => session.players(),
            Session::Client { session, .. } => session.players(),
        }
    }

    pub fn local_index(&self) -> Option<u8> {
        match &self.session {
            Session::Host { .. } => Some(0),
            Session::Client { session, .. } => session.index(),
        }
    }

    pub fn can_start(&self) -> bool {
        self.is_host()
            && self.phase() == OnlinePhase::Lobby
            && (MIN_ONLINE_PLAYERS..=MAX_ONLINE_PLAYERS).contains(&self.players().len())
    }

    pub fn start_build(&mut self, now_ms: u64) {
        if !self.can_start() {
            return;
        }
        if let Session::Host { session, .. } = &mut self.session {
            session.start_build(now_ms);
        }
    }

    pub fn set_settings(&mut self, settings: GameSettings) {
        if let Session::Host { session, invite } = &mut self.session {
            session.set_settings(online_settings(settings, invite));
        }
    }

    pub fn set_seed(&mut self, seed: u64) {
        if let Session::Host { session, .. } = &mut self.session {
            session.set_seed(seed);
        }
    }

    pub fn canvas_mut(&mut self) -> Option<&mut BuildCanvas> {
        match &mut self.session {
            Session::Host { session, .. } => session.canvas_mut(),
            Session::Client { session, .. } => session.canvas_mut(),
        }
    }

    pub fn submit_zone(&mut self) {
        match &mut self.session {
            Session::Host { session, .. } => session.submit_zone(),
            Session::Client { session, .. } => session.submit_zone(),
        }
    }

    pub fn game(&self) -> Option<&Game> {
        match &self.session {
            Session::Host { session, .. } => session.game(),
            Session::Client { session, .. } => session.game(),
        }
    }

    pub fn send_chat(&mut self, text: &str) {
        match &mut self.session {
            Session::Host { session, .. } => session.send_chat(text),
            Session::Client { session, .. } => session.send_chat(text),
        }
    }

    pub fn drain_chat(&mut self) -> Vec<(u8, String)> {
        match &mut self.session {
            Session::Host { session, .. } => session.drain_chat(),
            Session::Client { session, .. } => session.drain_chat(),
        }
    }

    pub fn drain_game_events(&mut self) -> Vec<GameEvent> {
        match &mut self.session {
            Session::Host { session, .. } => session.drain_game_events(),
            Session::Client { session, .. } => session.drain_game_events(),
        }
    }

    pub fn take_game_render_dirty(&mut self) -> Vec<IRect> {
        match &mut self.session {
            Session::Host { session, .. } => session.take_game_render_dirty(),
            Session::Client { session, .. } => session.take_game_render_dirty(),
        }
    }

    pub fn settings(&self) -> Option<GameSettings> {
        match &self.session {
            Session::Host { session, .. } => Some(session.settings().clone()),
            Session::Client { session, .. } => session.settings().cloned(),
        }
    }

    pub fn leave(&mut self) {
        self.left = true;
        match &mut self.session {
            Session::Host { session, .. } => session.leave(),
            Session::Client { session, .. } => session.leave(),
        }
    }
}

pub fn paste_offered(mobile: bool, system_fields: bool) -> bool {
    mobile && !system_fields
}

pub fn paste_invitation(code_text: &mut String, clipboard: &str, max_length: usize) -> bool {
    let pasted = clipboard.trim();
    !pasted.is_empty() && merge(code_text, pasted, max_length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::Team;
    use sf_game::{Buttons, Phase};
    use sf_net::{
        Card, LinkProfile, MemoryNetwork, MemoryRadio, MemoryRadios, MemoryTransport,
        NEARBY_VERSION, NearbyTransport, TransportEvent,
    };

    struct FailingTransport {
        reason: String,
    }

    impl Transport for FailingTransport {
        fn poll(&mut self, out: &mut Vec<TransportEvent>) {
            out.push(TransportEvent::Failed(self.reason.clone()));
        }

        fn send(&mut self, _to: PeerId, _payload: &[u8]) {}

        fn send_fast(&mut self, _to: PeerId, _payload: &[u8]) {}

        fn disconnect(&mut self, _peer: PeerId) {}

        fn peers(&self) -> Vec<PeerId> {
            Vec::new()
        }
    }

    const STEP_MS: u32 = 16;

    struct Rig {
        network: MemoryNetwork,
        host: OnlineMatch<MemoryTransport>,
        clients: Vec<OnlineMatch<MemoryTransport>>,
        now: u64,
    }

    impl Rig {
        fn new() -> Rig {
            let network = MemoryNetwork::new(7);
            network.set_latency(30, 10);
            let code = RoomCode::parse("K7Q2PX").unwrap();
            let host = OnlineMatch::host(
                network.host(),
                GameSettings::default(),
                "Hôte",
                99,
                code,
                [0; 5],
            );
            Rig {
                network,
                host,
                clients: Vec::new(),
                now: 0,
            }
        }

        fn add_client(&mut self) {
            let name = format!("Joueur{}", self.clients.len());
            let client = OnlineMatch::join(self.network.join(), &name, [0; 5]);
            self.clients.push(client);
            self.pump(300);
        }

        fn step(&mut self, ticking: bool) {
            self.now += u64::from(STEP_MS);
            self.network.advance(STEP_MS);
            for peer in std::iter::once(&mut self.host).chain(&mut self.clients) {
                peer.update(self.now);
                if ticking || peer.frames_behind() > 0 {
                    peer.tick();
                }
            }
        }

        fn pump(&mut self, ms: u64) {
            for _ in 0..ms.div_ceil(u64::from(STEP_MS)) {
                self.step(false);
            }
        }

        fn play(&mut self, ticks: u32) {
            for _ in 0..ticks {
                self.step(true);
            }
        }

        fn start_match(&mut self, client_count: usize) {
            for _ in 0..client_count {
                self.add_client();
            }
            self.host.start_build(self.now);
            self.pump(200);
            self.host.submit_zone();
            for client in &mut self.clients {
                client.submit_zone();
            }
            self.pump(1000);
        }
    }

    #[test]
    fn the_paste_button_is_only_for_phones_without_system_fields() {
        assert!(paste_offered(true, false));
        assert!(!paste_offered(true, true));
        assert!(!paste_offered(false, false));
        assert!(!paste_offered(false, true));
    }

    #[test]
    fn a_pasted_invitation_replaces_the_code() {
        for pasted in [
            "K7Q2PX",
            "  sf://join/K7Q2PX\n",
            "https://julesgrc0.github.io/sandfight/play#join=K7Q2PX\r\n",
        ] {
            let mut code = String::from("ancien");
            assert!(paste_invitation(&mut code, pasted, 159), "{pasted:?}");
            assert_eq!(code, pasted.trim());
            assert!(join_form_state(&code, "Ana").link.is_some(), "{pasted:?}");
        }
    }

    #[test]
    fn an_empty_clipboard_keeps_the_code_and_a_long_one_is_cut() {
        let mut code = String::from("K7Q2PX");
        assert!(!paste_invitation(&mut code, " \n", 159));
        assert_eq!(code, "K7Q2PX");
        assert!(paste_invitation(&mut code, "éééé", 5));
        assert_eq!(code, "éé");
    }

    #[test]
    fn host_and_client_reach_playing_in_sync() {
        let mut rig = Rig::new();
        rig.start_match(1);
        assert_eq!(rig.host.phase(), OnlinePhase::Playing);
        assert_eq!(rig.clients[0].phase(), OnlinePhase::Playing);
        rig.play(600);
        rig.pump(500);
        let host_game = rig.host.game().unwrap();
        let client_game = rig.clients[0].game().unwrap();
        assert_eq!(host_game.tick(), client_game.tick());
        assert_eq!(host_game.checksum(), client_game.checksum());
    }

    fn controls_in_action(client: &OnlineMatch<MemoryTransport>) -> bool {
        client.game().is_some_and(|game| {
            game.phase() == Phase::Action && game.active_player() == client.local_index()
        })
    }

    fn active_position(client: &OnlineMatch<MemoryTransport>) -> (i32, i32) {
        let game = client.game().unwrap();
        let unit = usize::from(game.active_unit().unwrap());
        let center = game.units()[unit].center();
        (center.x, center.y)
    }

    #[test]
    fn a_paused_player_stops_moving() {
        let mut rig = Rig::new();
        rig.start_match(1);
        for _ in 0..6000 {
            if controls_in_action(&rig.clients[0]) {
                break;
            }
            rig.play(1);
        }
        assert!(controls_in_action(&rig.clients[0]));
        let start = active_position(&rig.clients[0]);
        for _ in 0..20 {
            rig.clients[0].set_local_input(TickInput {
                buttons: Buttons::RIGHT,
                commands: Vec::new(),
            });
            rig.play(1);
        }
        assert_ne!(active_position(&rig.clients[0]), start);
        let mut positions = Vec::new();
        for _ in 0..60 {
            rig.clients[0].tick_idle();
            positions.push(active_position(&rig.clients[0]));
        }
        assert_eq!(positions[19], positions[59]);
    }

    #[test]
    fn a_silent_player_is_named_to_the_others() {
        let mut rig = Rig::new();
        rig.start_match(2);
        for _ in 0..6000 {
            if controls_in_action(&rig.clients[0]) {
                break;
            }
            rig.play(1);
        }
        assert!(controls_in_action(&rig.clients[0]));
        assert_eq!(rig.clients[0].local_index(), Some(1));
        rig.network.set_link(1, LinkProfile::default().cut());
        let mut seen_by_host = Vec::new();
        let mut seen_by_bystander = Vec::new();
        for _ in 0..90 {
            rig.play(1);
            seen_by_host.extend(rig.host.waiting_for());
            seen_by_bystander.extend(rig.clients[1].waiting_for());
        }
        for seen in [seen_by_host, seen_by_bystander] {
            assert!(!seen.is_empty());
            assert!(seen.iter().all(|&player| player == 1), "{seen:?}");
        }
        rig.play(150);
        assert_eq!(rig.host.waiting_for(), None);
        assert_eq!(rig.clients[1].waiting_for(), None);
    }

    #[test]
    fn online_matches_carry_chat_both_ways() {
        let mut rig = Rig::new();
        rig.start_match(1);
        rig.clients[0].send_chat("Bravo !");
        rig.host.send_chat("Merci !");
        rig.pump(300);
        assert_eq!(rig.host.drain_chat(), [(1, "Bravo !".to_string())]);
        assert_eq!(rig.clients[0].drain_chat(), [(0, "Merci !".to_string())]);
    }

    #[test]
    fn client_sees_host_departure() {
        let mut rig = Rig::new();
        rig.start_match(1);
        rig.play(30);
        rig.network.sever(1);
        rig.pump(500);
        assert_eq!(
            rig.clients[0].phase(),
            OnlinePhase::Failed("L'hôte a quitté la partie".to_string())
        );
    }

    #[test]
    fn host_leaving_the_lobby_fails_the_client() {
        let mut rig = Rig::new();
        rig.add_client();
        rig.host.leave();
        rig.pump(500);
        assert_eq!(
            rig.clients[0].phase(),
            OnlinePhase::Failed("L'hôte a quitté la partie".to_string())
        );
    }

    #[test]
    fn leaving_client_is_over_not_failed() {
        let mut rig = Rig::new();
        rig.add_client();
        rig.clients[0].leave();
        rig.pump(200);
        assert_eq!(rig.clients[0].phase(), OnlinePhase::Over);
    }

    #[test]
    fn host_survives_client_departure() {
        let mut rig = Rig::new();
        rig.start_match(2);
        assert_eq!(rig.host.phase(), OnlinePhase::Playing);
        rig.network.sever(1);
        rig.play(120);
        assert_eq!(rig.host.phase(), OnlinePhase::Playing);
        assert!(rig.host.game().unwrap().tick() > 100);
        assert_eq!(rig.clients[1].phase(), OnlinePhase::Playing);
    }

    #[test]
    fn rejections_map_to_french_reasons() {
        let mut rig = Rig::new();
        for _ in 0..8 {
            rig.add_client();
        }
        assert_eq!(MAX_ONLINE_PLAYERS, 8);
        assert_eq!(rig.host.players().len(), MAX_ONLINE_PLAYERS);
        assert_eq!(
            rig.clients[7].phase(),
            OnlinePhase::Failed("Salon plein".to_string())
        );
        assert_eq!(rig.clients[6].phase(), OnlinePhase::Lobby);
        assert_eq!(
            rejection_text(RejectReason::BadVersion),
            "Version différente"
        );
        assert_eq!(
            rejection_text(RejectReason::BadKey),
            "Connexion refusée : identité invalide"
        );
    }

    #[test]
    fn distrust_maps_to_two_french_reasons() {
        for why in [
            Distrust::Forged,
            Distrust::Unproven,
            Distrust::TwoFaced,
            Distrust::Outvoted,
        ] {
            assert_eq!(distrust_text(why), "Hôte non fiable : partie arrêtée");
        }
        assert_eq!(
            distrust_text(Distrust::Disputed),
            "Désaccord répété avec l'hôte"
        );
    }

    #[test]
    fn the_host_and_the_clients_read_the_same_table_code() {
        let mut rig = Rig::new();
        assert_eq!(rig.host.table_code(), None);
        rig.start_match(2);
        let code = rig.host.table_code().expect("table code");
        for client in &rig.clients {
            assert_eq!(client.table_code(), Some(code.clone()));
        }
    }

    #[test]
    fn an_online_lobby_has_room_for_eight_whatever_the_local_seats() {
        let local = GameSettings {
            max_players: 2,
            ..GameSettings::default()
        };
        let code = RoomCode::parse("K7Q2PX").unwrap();
        let invite = Invite::Code(code);
        assert_eq!(online_settings(local, &invite).max_players, 8);
    }

    #[test]
    fn late_joiner_sees_started_match() {
        let mut rig = Rig::new();
        rig.start_match(1);
        rig.add_client();
        assert_eq!(
            rig.clients[1].phase(),
            OnlinePhase::Failed("Partie déjà commencée".to_string())
        );
    }

    #[test]
    fn join_form_accepts_codes_and_links() {
        for accepted in [" k7q2mx ", "sf://join/K7Q2MX", "https://x.y/#join=K7Q2MX"] {
            let state = join_form_state(accepted, "Zoé");
            assert_eq!(
                state.link.map(|link| link.code.as_str().to_string()),
                Some("K7Q2MX".to_string()),
                "{accepted}"
            );
            assert_eq!(state.name, "Zoé");
        }
        for refused in ["", "K7Q2", "hello world"] {
            assert!(join_form_state(refused, "").link.is_none(), "{refused}");
        }
        assert_eq!(join_form_state("K7Q2MX", "  ").name, "Joueur");
    }

    #[test]
    fn drain_game_events_hands_over_events_once() {
        let mut rig = Rig::new();
        rig.start_match(1);
        rig.play(120);
        assert!(!rig.host.drain_game_events().is_empty());
        assert!(rig.host.drain_game_events().is_empty());
        rig.pump(300);
        assert!(!rig.clients[0].drain_game_events().is_empty());
        assert!(rig.clients[0].drain_game_events().is_empty());
    }

    #[test]
    fn lobby_rows_mark_the_local_player() {
        let players = vec![
            LobbyPlayer {
                peer: 0,
                index: 0,
                name: "Hôte".to_string(),
                skin: [0; 5],
                key: [0; 32],
            },
            LobbyPlayer {
                peer: 1,
                index: 1,
                name: "Zoé".to_string(),
                skin: [0; 5],
                key: [0; 32],
            },
        ];
        assert_eq!(
            lobby_rows(&players, Some(1)),
            vec![("Hôte".to_string(), false), ("Zoé".to_string(), true)]
        );
        assert_eq!(
            lobby_rows(&players, None),
            vec![("Hôte".to_string(), false), ("Zoé".to_string(), false)]
        );
    }

    #[test]
    fn host_resolves_duplicate_colors() {
        let mut rig = Rig::new();
        rig.add_client();
        rig.add_client();
        rig.clients[0].set_skin([0, 3, 2, 1, 0]);
        rig.clients[1].set_skin([1, 5, 4, 2, 0]);
        rig.pump(300);
        let teams = |online: &OnlineMatch<MemoryTransport>| -> Vec<Team> {
            lobby_skins(online.players())
                .iter()
                .map(|skin| skin.color)
                .collect()
        };
        let expected = vec![Team::Red, Team::Blue, Team::Green];
        assert_eq!(teams(&rig.host), expected);
        assert_eq!(teams(&rig.clients[0]), expected);
        assert_eq!(teams(&rig.clients[1]), expected);
        assert_eq!(lobby_skins(rig.host.players())[1].headgear.index(), 3);
    }

    #[test]
    fn connect_hint_appears_after_the_delay() {
        assert!(!connect_hint_due(1_000, 1_000 + CONNECT_HINT_MS - 1));
        assert!(connect_hint_due(1_000, 1_000 + CONNECT_HINT_MS));
    }

    #[test]
    fn wrong_code_fails_with_reason() {
        let transport = FailingTransport {
            reason: "salon introuvable".to_string(),
        };
        let mut online = OnlineMatch::join(transport, "Joueur", [0; 5]);
        assert_eq!(online.phase(), OnlinePhase::Connecting);
        online.update(16);
        assert_eq!(
            online.phase(),
            OnlinePhase::Failed("salon introuvable".to_string())
        );
    }

    struct NearbyRig {
        radios: MemoryRadios,
        host: OnlineMatch<NearbyTransport<MemoryRadio>>,
        clients: Vec<OnlineMatch<NearbyTransport<MemoryRadio>>>,
        now: u64,
    }

    impl NearbyRig {
        fn new() -> NearbyRig {
            let radios = MemoryRadios::new(5);
            let card = Card {
                version: NEARBY_VERSION,
                name: "Hôte".to_string(),
            };
            let transport = NearbyTransport::host(radios.radio("hôte"), &card);
            let host =
                OnlineMatch::host_nearby(transport, GameSettings::default(), "Hôte", 99, [0; 5]);
            NearbyRig {
                radios,
                host,
                clients: Vec::new(),
                now: 0,
            }
        }

        fn add_client(&mut self) {
            let name = format!("Joueur{}", self.clients.len());
            let transport = NearbyTransport::join(self.radios.radio(&name), "hôte");
            self.clients
                .push(OnlineMatch::join_nearby(transport, &name, [0; 5]));
            self.pump(1500);
        }

        fn pump(&mut self, ms: u64) {
            for _ in 0..ms.div_ceil(u64::from(STEP_MS)) {
                self.now += u64::from(STEP_MS);
                self.radios.advance(STEP_MS);
                for peer in std::iter::once(&mut self.host).chain(&mut self.clients) {
                    peer.update(self.now);
                    if peer.frames_behind() > 0 {
                        peer.tick();
                    }
                }
            }
        }
    }

    #[test]
    fn a_nearby_host_and_guest_reach_playing_without_a_code() {
        let mut rig = NearbyRig::new();
        rig.add_client();
        assert_eq!(rig.host.phase(), OnlinePhase::Lobby);
        assert_eq!(rig.clients[0].phase(), OnlinePhase::Lobby);
        assert_eq!(rig.host.invite(), Some(&Invite::Nearby));
        assert_eq!(rig.host.code(), None);
        assert_eq!(rig.clients[0].invite(), None);
        assert!(rig.host.is_nearby() && rig.clients[0].is_nearby());
        assert!(rig.host.can_start());
        rig.host.start_build(rig.now);
        rig.pump(1000);
        rig.host.submit_zone();
        rig.clients[0].submit_zone();
        rig.pump(3000);
        assert_eq!(rig.host.phase(), OnlinePhase::Playing);
        assert_eq!(rig.clients[0].phase(), OnlinePhase::Playing);
    }

    #[test]
    fn a_nearby_lobby_holds_four_players_even_after_a_setting_change() {
        let mut rig = NearbyRig::new();
        assert_eq!(rig.host.settings().unwrap().max_players, 4);
        rig.host.set_settings(GameSettings {
            max_players: 8,
            ..GameSettings::default()
        });
        assert_eq!(rig.host.settings().unwrap().max_players, 4);
        for _ in 0..4 {
            rig.add_client();
        }
        assert_eq!(rig.host.players().len(), MAX_NEARBY_PLAYERS);
        assert_eq!(rig.clients[2].phase(), OnlinePhase::Lobby);
        assert_eq!(
            rig.clients[3].phase(),
            OnlinePhase::Failed("Salon plein".to_string())
        );
    }

    #[test]
    fn a_nearby_host_that_cannot_be_seen_fails_in_the_lobby() {
        let transport = FailingTransport {
            reason: "Bluetooth indisponible".to_string(),
        };
        let mut online =
            OnlineMatch::host_nearby(transport, GameSettings::default(), "Hôte", 1, [0; 5]);
        assert_eq!(online.phase(), OnlinePhase::Lobby);
        online.update(16);
        assert_eq!(
            online.phase(),
            OnlinePhase::Failed("Bluetooth indisponible".to_string())
        );
    }

    #[test]
    fn an_internet_host_stays_in_its_lobby_when_signaling_fails() {
        let transport = FailingTransport {
            reason: "serveur perdu".to_string(),
        };
        let code = RoomCode::parse("K7Q2PX").unwrap();
        let mut online = OnlineMatch::host(
            transport,
            GameSettings::default(),
            "Hôte",
            1,
            code.clone(),
            [0; 5],
        );
        online.update(16);
        assert_eq!(online.phase(), OnlinePhase::Lobby);
        assert_eq!(online.invite(), Some(&Invite::Code(code)));
        assert!(!online.is_nearby());
    }

    #[test]
    fn can_start_needs_two_players() {
        let mut rig = Rig::new();
        assert!(!rig.host.can_start());
        rig.add_client();
        assert!(rig.host.can_start());
        assert!(!rig.clients[0].can_start());
        assert_eq!(rig.clients[0].local_index(), Some(1));
        assert_eq!(rig.host.local_index(), Some(0));
        assert_eq!(rig.host.code().unwrap().as_str(), "K7Q2PX");
        assert!(rig.clients[0].code().is_none());
    }
}
