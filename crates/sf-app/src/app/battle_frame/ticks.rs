use super::engine_fx;
use super::*;
use crate::aim_readout::sight_of;

pub(super) struct TickResult {
    pub(super) ran: u32,
    pub(super) sim_seconds: f64,
    pub(super) blasts: Vec<(f32, f32)>,
    pub(super) rewound: bool,
    pub(super) outcome: Option<ScreenEvent>,
}

impl TickResult {
    pub(super) fn sim_ms(&self) -> Option<f32> {
        (self.ran > 0).then(|| self.sim_seconds as f32 * 1000.0 / self.ran as f32)
    }
}

impl App {
    pub(super) fn run_ticks(
        &mut self,
        run: &mut MatchRun,
        inputs: &FrameInputs,
    ) -> Option<TickResult> {
        let (ticks, ending, graphics) = (inputs.pace.ticks, inputs.plan.ending, inputs.graphics);
        let rate = inputs.clock.rate;
        let mut rewound = inputs.pace.rewound;
        let mut outcome = None;
        let mut sim_seconds = 0.0;
        let mut blasts: Vec<(f32, f32)> = Vec::new();
        let mut source = run.source.as_mut()?;
        let ticks_started = self.rl.get_time();
        let mut ran = 0;
        for _ in 0..ticks {
            let elapsed = self.rl.get_time() - ticks_started;
            if ran > 0 && out_of_budget(rate, elapsed, source.game()?.phase()) {
                break;
            }
            ran += 1;
            let commands = run.controls.tick_commands();
            run.motion.capture(source.game()?);
            let started = self.rl.get_time();
            let mut given = TickInput {
                buttons: run.controls.tick_buttons(inputs.pace.buttons),
                commands,
            };
            if sf_profile::ENABLED {
                given = self.simulated_input(source.game()?, given);
            }
            if ending {
                given = TickInput::default();
            }
            let tick_before = source.game()?.tick();
            let shelled = source
                .game()?
                .projectiles()
                .iter()
                .any(|projectile| projectile.load == Load::Shell);
            let fire_held = given.buttons.contains(Buttons::FIRE);
            let game = source.game()?;
            let own_turn = local_human_turn(&run.seats, source, game);
            run.fine_aim.observe(
                given.buttons.contains(Buttons::PRECISE),
                own_turn && sight_of(game).is_some(),
                run.clock,
            );
            source.advance(given);
            sim_seconds += self.rl.get_time() - started;
            let game = source.game()?;
            run.motion.settle(game);
            if game.tick() != tick_before {
                engine_fx::after_tick(
                    game,
                    &run.motion,
                    &mut run.particles,
                    &mut run.effects,
                    &mut run.ripples,
                    graphics,
                );
            }
            if let Some(probe) = self.probe.as_mut() {
                probe.observe_tick(game.tick(), || game.world().checksum());
            }
            if game.tick() != tick_before
                && let Some(cue) = timer_cue(game.phase(), game.phase_ticks_left())
                && let Some(audio) = &self.audio
            {
                audio.play(cue);
            }
            run.power_marks.observe(game);
            let tick = game.tick();
            let round = game.round();
            let events = source.drain_events();
            if let Some(mission) = run.mission.as_mut() {
                mission.aim.observe(source.course(), &events, fire_held);
            }
            if sf_profile::ENABLED {
                self.observe_simulated(&events, source.game()?);
            }
            let hum = run.vehicle_hum.observe(source.game()?);
            if let Some(audio) = &self.audio {
                let voiced = {
                    let game = source.game()?;
                    cues_for_tick(&events, game.vehicles(), game.buildings())
                };
                for cue in run.gun_rattle.spaced(voiced, tick).into_iter().chain(hum) {
                    audio.play(cue);
                }
            }
            let visible = visible_from(&events);
            if visible > 0 {
                run.reset_view();
                blasts.clear();
                source = run.source.as_mut()?;
                rewound |= starts_second_action(&events);
            }
            run.reactions.observe(&events[visible..], source.game()?);
            run.director.observe(&events[visible..], source.game()?);
            let events = &events[visible..];
            let locals = local_players(&run.seats, source);
            let units = source.game()?.units();
            for event in events {
                run.haptics.note(event_buzz(event, own_turn, |unit| {
                    units
                        .get(usize::from(unit))
                        .is_some_and(|unit| locals.contains(&unit.player))
                }));
            }
            let moment = EventMoment {
                game: source.game()?,
                events,
                motion: &run.motion,
                teams: &run.teams,
                tick,
                round,
                shelled,
                round_ends_screen: !sf_profile::ENABLED || self.record.is_none(),
            };
            let mut sinks = EventSinks {
                particles: &mut run.particles,
                effects: &mut run.effects,
                ripples: &mut run.ripples,
                tracker: &mut run.tracker,
                power_marks: &mut run.power_marks,
                season_banner: &mut run.season_banner,
                round_summary: &mut run.round_summary,
                match_winner: &mut run.match_winner,
                blasts: &mut blasts,
                wakes: &mut run.wakes,
                audio: self.audio.as_ref(),
                seats: &run.seats,
                graphics,
            };
            for event in events.iter().cloned() {
                if let Some(ended) = apply_event(&mut sinks, &moment, event) {
                    outcome = Some(ended);
                }
            }
            if outcome.is_some() {
                break;
            }
        }
        let result = TickResult {
            ran,
            sim_seconds,
            blasts,
            rewound,
            outcome,
        };
        if let Some(sim_ms) = result.sim_ms() {
            self.stats.push_sim(sim_ms);
        }
        sf_profile::counter(Name::TicksPerFrame, ran);
        Some(result)
    }
}
