use crate::hotseat::LocalMatch;
use crate::net_backend::AppTransport;
use crate::online::OnlineMatch;
use sf_game::{BuildCanvas, Game, TickInput};

pub enum MatchSource {
    Local(Box<LocalMatch>),
    Online(Box<OnlineMatch<AppTransport>>),
}

impl MatchSource {
    pub fn game(&self) -> Option<&Game> {
        match self {
            MatchSource::Local(local) => Some(local.game()),
            MatchSource::Online(online) => online.game(),
        }
    }

    pub fn game_mut(&mut self) -> Option<&mut Game> {
        match self {
            MatchSource::Local(local) => Some(local.game_mut()),
            MatchSource::Online(online) => online.game_mut(),
        }
    }

    pub fn canvas_mut(&mut self) -> Option<&mut BuildCanvas> {
        match self {
            MatchSource::Local(_) => None,
            MatchSource::Online(online) => online.canvas_mut(),
        }
    }

    pub fn is_remote_client(&self) -> bool {
        matches!(self, MatchSource::Online(online) if !online.is_host())
    }

    pub fn advance(&mut self, human: TickInput) {
        match self {
            MatchSource::Local(local) => local.tick(human),
            MatchSource::Online(online) => {
                let active = online.game().and_then(Game::active_player);
                let mine = active.is_some() && active == online.local_index();
                online.set_local_input(if mine { human } else { TickInput::default() });
                online.tick();
            }
        }
    }

    pub fn leave(&mut self) {
        if let MatchSource::Online(online) = self {
            online.leave();
        }
    }
}
