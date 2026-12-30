use crate::hotseat::LocalMatch;
use crate::net_backend::AppTransport;
use crate::online::OnlineMatch;
use sf_core::IRect;
use sf_game::tutorial::Course;
use sf_game::{BuildCanvas, Game, GameEvent, TickInput};

pub enum MatchSource {
    Local(Box<LocalMatch>),
    Online(Box<OnlineMatch<AppTransport>>),
    Course(Box<Course>),
}

impl MatchSource {
    pub fn game(&self) -> Option<&Game> {
        match self {
            MatchSource::Local(local) => Some(local.game()),
            MatchSource::Online(online) => online.game(),
            MatchSource::Course(course) => Some(course.game()),
        }
    }

    pub fn course(&self) -> Option<&Course> {
        match self {
            MatchSource::Course(course) => Some(course),
            MatchSource::Local(_) | MatchSource::Online(_) => None,
        }
    }

    pub fn table_code(&self) -> Option<String> {
        match self {
            MatchSource::Online(online) => online.table_code(),
            MatchSource::Local(_) | MatchSource::Course(_) => None,
        }
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        match self {
            MatchSource::Local(local) => local.game_mut().drain_events(),
            MatchSource::Online(online) => online.drain_game_events(),
            MatchSource::Course(course) => course.game_mut().drain_events(),
        }
    }

    pub fn take_render_dirty(&mut self) -> Vec<IRect> {
        match self {
            MatchSource::Local(local) => local.game_mut().take_render_dirty(),
            MatchSource::Online(online) => online.take_game_render_dirty(),
            MatchSource::Course(course) => course.game_mut().take_render_dirty(),
        }
    }

    pub fn canvas_mut(&mut self) -> Option<&mut BuildCanvas> {
        match self {
            MatchSource::Local(_) | MatchSource::Course(_) => None,
            MatchSource::Online(online) => online.canvas_mut(),
        }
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
            MatchSource::Course(course) => course.tick(human),
        }
    }

    pub fn leave(&mut self) {
        if let MatchSource::Online(online) = self {
            online.leave();
        }
    }
}
