use super::*;

pub(super) struct Record {
    pub(super) plan: RecordPlan,
    pub(super) started: f64,
    pub(super) graphics: GraphicsSettings,
    pub(super) setup: LocalSetup,
}

impl App {
    pub(crate) fn start_recording(&mut self, plan: RecordPlan) {
        let previous = self.settings.graphics;
        let mut graphics = GraphicsSettings::for_preset(plan.preset, IS_WEB);
        graphics.vsync = false;
        graphics.fps_limit = FpsLimit::Fps60;
        graphics.show_stats = false;
        self.settings.graphics = graphics;
        self.apply_graphics();
        let previous_setup = std::mem::replace(&mut self.setup, record_setup(plan.size));
        self.run = None;
        self.screen = Screen::Build;
        let (seed, size, net) = (plan.seed, plan.size, plan.net);
        self.record = Some(Record {
            plan,
            started: self.rl.get_time(),
            graphics: previous,
            setup: previous_setup,
        });
        let Some(net) = net else {
            self.start_match_seeded(seed);
            return;
        };
        if let Err(reason) = self.open_recorded_room(net, size, seed) {
            self.report_recording_failure(&reason);
            if let Some(record) = self.record.take() {
                self.leave_recording(record);
            }
        }
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    pub(super) fn follow_recording(&mut self) {
        let Some(record) = self.record.as_ref() else {
            return;
        };
        let limit = record.plan.seconds * RECORDING_WAIT_FACTOR + RECORDING_WAIT_MARGIN_SECONDS;
        let game = self
            .run
            .as_ref()
            .and_then(|run| run.source.as_ref())
            .and_then(MatchSource::game);
        let shortfall = record.plan.shortfall(
            game.map_or(0, |game| game.tick()),
            game.map(|game| game.phase()),
        );
        if shortfall.is_none() || self.rl.get_time() - record.started >= f64::from(limit) {
            self.finish_recording(shortfall);
        }
    }

    fn finish_recording(&mut self, shortfall: Option<String>) {
        let Some(record) = self.record.take() else {
            return;
        };
        let plan = &record.plan;
        let scenario = plan.scenario.name();
        let mut stem = format!("{scenario}-{}", plan.size.name_fr()).to_lowercase();
        if let Some(net) = plan.net {
            stem = format!("{stem}-{}-{}", net.name, net.role());
        }
        let name = if IS_WEB {
            format!("{stem}.sfprof")
        } else {
            format!("natif-{stem}.sfprof")
        };
        let kept = sf_profile::stop()
            .ok_or_else(|| "aucun enregistrement en cours".to_string())
            .and_then(|mut recording| {
                self.describe_recording(&mut recording, plan.size, plan.seed, scenario);
                if let Some(net) = plan.net {
                    recording.set("reseau", net.name);
                    recording.set("role", net.role());
                }
                if let Some(shortfall) = &shortfall {
                    recording.set("incomplet", shortfall);
                }
                profile::keep(&recording, &name, plan.out.as_deref())
            });
        match kept {
            Ok(path) => println!("profil : {path}"),
            Err(reason) => self.report_recording_failure(&reason),
        }
        self.leave_recording(record);
    }

    fn report_recording_failure(&mut self, reason: &str) {
        println!("profil : erreur : {reason}");
        self.exit_code = Some(PROFILE_FAILURE_CODE);
    }

    fn leave_recording(&mut self, record: Record) {
        self.settings.graphics = record.graphics;
        self.setup = record.setup;
        if IS_WEB {
            self.apply_graphics();
            self.leave_online();
            self.screen = Screen::Menu;
            self.restart_screen_clock();
            profile::restart();
        } else {
            self.quit_requested = true;
        }
    }

    fn describe_recording(
        &self,
        recording: &mut Recording,
        size: sf_game::MapSize,
        seed: u64,
        scenario: &str,
    ) {
        let (width, height) = screen_size(&self.rl);
        recording.set("jeu", env!("CARGO_PKG_VERSION"));
        recording.set("plateforme", if IS_WEB { "web" } else { "natif" });
        recording.set("taille", size.name_fr());
        recording.set("graine", &seed.to_string());
        recording.set("ecran", &format!("{width}x{height}"));
        recording.set("graphismes", self.settings.graphics.preset.label());
        recording.set("horloge_ns", &profile::clock_step_ns().to_string());
        recording.set("scenario", scenario);
    }

    pub(super) fn save_black_box(&mut self, run: &MatchRun) {
        if !sf_profile::ENABLED {
            return;
        }
        let Some(game) = run.source.as_ref().and_then(MatchSource::game) else {
            return;
        };
        let Some(mut recording) = sf_profile::snapshot() else {
            return;
        };
        let size = game.settings().map_size;
        self.describe_recording(&mut recording, size, game.world().seed(), "jeu");
        let since_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let name = format!("jeu-{since_epoch}.sfprof");
        let text = match profile::keep(&recording, &name, None) {
            Ok(path) => format!("Profil enregistré : {path}"),
            Err(reason) => reason,
        };
        self.notice = Some((text, self.rl.get_time() + PROFILE_NOTICE_SECONDS));
    }

    pub(super) fn live_notice(&self) -> Option<String> {
        self.notice
            .as_ref()
            .filter(|(_, until)| self.rl.get_time() < *until)
            .map(|(text, _)| text.clone())
    }

    pub(super) fn begin_recorded_match(&mut self, local: Option<&mut LocalMatch>) {
        let now = self.rl.get_time();
        let Some(record) = self.record.as_mut() else {
            return;
        };
        if record.plan.scenario != stress::Scenario::FullMatch
            && let Some(local) = local
        {
            local.play_script(Script::new(record.plan.scenario, record.plan.seed));
        }
        record.started = now;
        profile::restart();
    }
}
