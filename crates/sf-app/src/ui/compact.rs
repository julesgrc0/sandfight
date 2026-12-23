use super::*;
use crate::compact_plan::{CompactPlan, compact_plan, grid};
use crate::setup::{rule_cycles, rule_labels};

fn lifted(rect: &ViewRect, rise: i32) -> ViewRect {
    ViewRect {
        y: rect.y + rise,
        ..*rect
    }
}

impl UiResources {
    fn compact_bar(
        &self,
        d: &mut impl RaylibDraw,
        plan: &CompactPlan,
        title: &str,
        action: Option<MenuButton>,
        scale: i32,
        rise: i32,
    ) -> (bool, bool) {
        let back = MenuButton::new("Retour").icon(Icon::ArrowLeft);
        let back_clicked = self.menu_button(d, &lifted(&plan.back, rise), &back);
        let title_rect = lifted(&plan.title, rise);
        self.draw_title_plate(d, title, &title_rect, scale, theme().accent);
        let action_clicked = plan
            .action
            .zip(action)
            .is_some_and(|(rect, action)| self.menu_button(d, &lifted(&rect, rise), &action));
        (back_clicked, action_clicked)
    }

    fn compact_tabs(
        &self,
        d: &mut impl RaylibDraw,
        plan: &CompactPlan,
        active: SetupTab,
        rise: i32,
    ) -> Option<SetupTab> {
        let tabs = plan.tabs?;
        let faces = [
            (SetupTab::Players, "Joueurs", Icon::Users),
            (SetupTab::Rules, "Règles", Icon::Settings),
        ];
        let mut chosen = None;
        for (rect, (tab, label, icon)) in tabs.iter().zip(faces) {
            let mut button = MenuButton::new(label).icon(icon);
            if tab == active {
                button = button.primary();
            }
            if self.menu_button(d, &lifted(rect, rise), &button) {
                chosen = Some(tab);
            }
        }
        chosen
    }

    fn compact_rules(
        &self,
        d: &mut impl RaylibDraw,
        body: ViewRect,
        metrics: MenuMetrics,
        settings: &GameSettings,
        rise: i32,
    ) -> Vec<SetupAction> {
        let labels = rule_labels(settings);
        let cycles = rule_cycles(settings);
        let generated = settings.terrain == TerrainMode::Generated;
        let mut actions = Vec::new();
        for (index, rect) in grid(body, metrics, 2, 4).iter().enumerate() {
            let shown = index != 2 || generated;
            let button = MenuButton::new(&labels[index]);
            if shown && self.menu_button(d, &lifted(rect, rise), &button) {
                actions.push(cycles[index]);
            }
        }
        actions
    }

    pub(super) fn draw_setup_compact(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        setup: &LocalSetup,
        previews: &[Option<&Texture2D>],
    ) -> Vec<SetupAction> {
        let metrics = self.metrics(scale);
        let area = self.menu_area(screen);
        let plan = compact_plan((area.w, area.h), metrics, true, true).shifted(area.x, area.y);
        let mut actions = Vec::new();
        let rise = self.begin_row(d, 0, scale);
        let launch = MenuButton::new("Lancer").icon(Icon::Play).primary();
        let (back, start) = self.compact_bar(d, &plan, "Partie locale", Some(launch), scale, rise);
        if back {
            actions.push(SetupAction::Back);
        }
        if start {
            actions.push(SetupAction::Start);
        }
        let rise = self.begin_row(d, 1, scale);
        if let Some(tab) = self.compact_tabs(d, &plan, setup.tab, rise) {
            actions.push(SetupAction::Tab(tab));
        }
        let rise = self.begin_row(d, 2, scale);
        match setup.tab {
            SetupTab::Players => {
                let cells = grid(plan.body, metrics, 2, 3);
                for (index, cell) in cells.iter().enumerate().take(MAX_SEATS) {
                    let rect = lifted(cell, rise);
                    if let Some(seat) = setup.seats.get(index) {
                        let preview = previews.get(index).copied().flatten();
                        let (cycle, skin) =
                            self.draw_seat_row(d, &rect, seat_label(*seat), preview, scale);
                        if cycle {
                            actions.push(SetupAction::CycleSeat(index));
                        }
                        if skin {
                            actions.push(SetupAction::Skin(index));
                        }
                    } else if offers_add_seat(setup.seats.len(), index) {
                        let free = MenuButton::new("Ajouter").icon(Icon::Plus);
                        if self.menu_button(d, &rect, &free) {
                            actions.push(SetupAction::AddSeat);
                        }
                    }
                }
                let remove = MenuButton::new("Retirer").icon(Icon::Minus);
                if offers_remove_seat(setup.seats.len())
                    && self.menu_button(d, &lifted(&cells[MAX_SEATS], rise), &remove)
                {
                    actions.push(SetupAction::RemoveSeat);
                }
            }
            SetupTab::Rules => {
                actions.extend(self.compact_rules(d, plan.body, metrics, &setup.settings, rise));
            }
        }
        self.end_reveal(d);
        actions
    }

    pub(super) fn draw_host_lobby_compact(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: &HostLobbyView,
    ) -> Vec<HostLobbyAction> {
        let colors = theme();
        let metrics = self.metrics(scale);
        let area = self.menu_area(screen);
        let plan = compact_plan((area.w, area.h), metrics, true, true).shifted(area.x, area.y);
        let mut actions = Vec::new();
        let rise = self.begin_row(d, 0, scale);
        let launch = view
            .can_start
            .then(|| MenuButton::new("Lancer").icon(Icon::Play).primary());
        if launch.is_none()
            && let Some(rect) = plan.action
        {
            self.draw_hint(d, WAITING_PLAYER_HINT, &lifted(&rect, rise), scale);
        }
        let (back, start) = self.compact_bar(d, &plan, "Salon", launch, scale, rise);
        if back {
            actions.push(HostLobbyAction::Back);
        }
        if start {
            actions.push(HostLobbyAction::Start);
        }
        let rise = self.begin_row(d, 1, scale);
        if let Some(tab) = self.compact_tabs(d, &plan, view.tab, rise) {
            actions.push(HostLobbyAction::Setting(SetupAction::Tab(tab)));
        }
        let rise = self.begin_row(d, 2, scale);
        match view.tab {
            SetupTab::Players => {
                let cells = grid(plan.body, metrics, 2, 4);
                for (cell, (name, is_you)) in cells.iter().zip(view.rows) {
                    let rect = lifted(cell, rise);
                    self.draw_card(d, &rect);
                    let tint = if *is_you { colors.accent } else { colors.text };
                    self.draw_centered(d, name, &rect, scale, tint);
                }
                let code = lifted(&cells[4], rise);
                self.draw_card(d, &code);
                let code_text = format!("Code : {}", view.code);
                self.draw_centered(d, &code_text, &code, scale, colors.accent);
                let copy_label = if view.copied {
                    "Lien copié"
                } else {
                    "Copier le lien"
                };
                if self.button(d, bounds(&lifted(&cells[5], rise)), copy_label) {
                    actions.push(HostLobbyAction::CopyLink);
                }
                let skin = MenuButton::new("Apparence").icon(Icon::Shirt);
                if self.menu_button(d, &lifted(&cells[6], rise), &skin) {
                    actions.push(HostLobbyAction::Skin);
                }
            }
            SetupTab::Rules => {
                let rules = self.compact_rules(d, plan.body, metrics, view.settings, rise);
                actions.extend(rules.into_iter().map(HostLobbyAction::Setting));
            }
        }
        self.end_reveal(d);
        actions
    }
}
