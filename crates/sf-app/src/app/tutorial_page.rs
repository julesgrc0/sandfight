use super::*;
use crate::tutorial_layout::tutorial_layout;
use crate::ui::{ELEMENTS_TAB, TutorialAction, TutorialView};
use sf_game::WeaponCategory;
use sf_game::tutorial::{Level, Subject};
use sf_lang::tr;

impl App {
    pub(super) fn frame_tutorial(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let area = self.ui.menu_area(screen);
        let metrics = MenuMetrics {
            scale,
            coarse: self.coarse,
        };
        let progress = &self.settings.tutorial;
        let shown = self.tutorial_tab.unwrap_or_else(|| {
            match (progress.suggested_weapon(), progress.suggested_lesson()) {
                (Some(weapon), _) => TutorialTab::Weapons(weapon.category()),
                (None, Some(_)) => TutorialTab::Elements,
                (None, None) => TutorialTab::Weapons(WeaponCategory::Shots),
            }
        });
        self.tutorial_tab = Some(shown);
        let lessons = self.ui.text_width(tr(ELEMENTS_TAB), scale);
        let layout =
            tutorial_layout((area.w, area.h), &metrics, shown, lessons).shifted(area.x, area.y);
        let view = TutorialView {
            progress,
            shown,
            battle: &self.battle,
        };
        let escape = self.escape_pressed;
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        let action = self.ui.draw_tutorial(&mut d, &layout, &view);
        draw_veil(&mut d, screen, veil);
        drop(d);
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(action) = action else {
            return;
        };
        self.play_click();
        match action {
            TutorialAction::Back => self.dispatch(ScreenEvent::Back),
            TutorialAction::Show(tab) => self.tutorial_tab = Some(tab),
            TutorialAction::Learn(element) => {
                self.dispatch(ScreenEvent::StartLesson(element));
            }
            TutorialAction::Start(weapon) => {
                let subject = Subject::Weapon(weapon);
                self.dispatch(ScreenEvent::StartMission(subject, Level::Easy));
            }
        }
    }
}
