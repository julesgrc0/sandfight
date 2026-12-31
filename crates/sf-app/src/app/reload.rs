use super::*;
use crate::resume::{Kept, KeptMatch, Play, base, keepable, waits_for_shot};

impl App {
    pub(super) fn keep_for_reload(&mut self) -> bool {
        if !platform::resume_wanted() {
            self.resume_refused = false;
            return false;
        }
        if self.resume_refused {
            return false;
        }
        let Some(state) = self.keep() else {
            return false;
        };
        let kept = platform::keep_resume(&state.encode());
        self.resume_refused = !kept;
        kept
    }

    fn keep(&self) -> Option<Kept> {
        let source = self.run.as_ref().and_then(|run| run.source.as_ref());
        if self.online.is_some()
            || self.playground.is_some()
            || self.record.is_some()
            || matches!(source, Some(MatchSource::Online(_)))
        {
            return None;
        }
        let charging = matches!(source, Some(MatchSource::Local(local)) if local.game().charging());
        if waits_for_shot(&self.screen, charging) {
            return None;
        }
        let screen = keepable(&self.screen)?;
        let mut build = None;
        let mut game = None;
        match base(&screen) {
            Screen::Build => build = Some(self.run.as_ref()?.build.as_ref()?.keep()),
            Screen::Battle | Screen::RoundEnd | Screen::MatchEnd => {
                let run = self.run.as_ref()?;
                let MatchSource::Local(local) = run.source.as_ref()? else {
                    return None;
                };
                game = Some(KeptMatch {
                    save: local.game().save(),
                    seats: local.seats().to_vec(),
                    round_summary: run.round_summary,
                    match_winner: run.match_winner,
                });
            }
            _ => {}
        }
        Some(Kept {
            screen,
            setup: self.setup.clone(),
            join_code: self.join_code.clone(),
            join_name: self.join_name.clone(),
            tutorial_offset: self.tutorial_scroll.offset(),
            build,
            game,
        })
    }

    pub fn resume(&mut self) -> bool {
        platform::take_resume()
            .and_then(|bytes| Kept::decode(&bytes))
            .is_some_and(|kept| self.restore(kept))
    }

    fn restore(&mut self, kept: Kept) -> bool {
        let Some(revival) = kept.revive() else {
            return false;
        };
        let window = screen_size(&self.rl);
        self.insets = platform::safe_insets(window).clamped(window);
        self.ui.set_insets(self.insets);
        self.setup = revival.setup;
        self.join_code.clear();
        self.join_code.push_str(&revival.join_code);
        self.join_name.clear();
        self.join_name.push_str(&revival.join_name);
        match revival.play {
            Play::None => {}
            Play::Mission(subject, level) => self.start_mission(subject, level),
            Play::Lesson(element) => self.start_lesson(element),
            Play::Build(build) => {
                let settings = self.setup.settings.sanitized();
                let seats = self.setup.seats.clone();
                self.revive_run(seats, settings, Some(*build), None);
            }
            Play::Match(local) => {
                let settings = local.game().settings().clone();
                let seats = local.seats().to_vec();
                let round = local.game().round();
                self.revive_run(seats, settings, None, Some(MatchSource::Local(local)));
                if let Some(run) = self.run.as_mut() {
                    run.seen_round = round;
                    run.round_summary = revival.round_summary;
                    run.match_winner = revival.match_winner;
                    run.enter_battle(window);
                }
            }
        }
        self.tutorial_scroll = PageScroll::at(revival.tutorial_offset);
        match revival.screen {
            Screen::Skins(target, _) => self.begin_skin_edit(target),
            Screen::Settings(_) => self.key_names = read_layout(&self.rl),
            _ => {}
        }
        self.screen = revival.screen;
        self.restart_screen_clock();
        self.stress_pending = false;
        #[cfg(any(debug_assertions, feature = "profile"))]
        {
            self.scene_pending = None;
            self.level_pending = None;
        }
        self.record_pending = Ok(None);
        true
    }

    fn revive_run(
        &mut self,
        seats: Vec<Seat>,
        settings: GameSettings,
        build: Option<HotSeatBuild>,
        source: Option<MatchSource>,
    ) {
        let skins = resolved_skins(&self.seat_skins(seats.len()));
        self.new_run(seats, skins, settings, build, source, 0);
    }
}
