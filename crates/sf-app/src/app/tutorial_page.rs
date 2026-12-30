use super::*;
use crate::level_picker::{focus_index, picker_layout};
use crate::tutorial_layout::tutorial_layout;
use crate::ui::{ELEMENTS_TAB, TutorialAction, TutorialView};
use sf_game::WeaponCategory;
use sf_game::tutorial::Subject;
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
            match (progress.suggested(), progress.suggested_lesson()) {
                (Some((Subject::Weapon(weapon), _)), _) => TutorialTab::Weapons(weapon.category()),
                (Some((Subject::Vehicle(_), _)), _) => TutorialTab::Vehicles,
                (None, Some(_)) => TutorialTab::Elements,
                (None, None) => TutorialTab::Weapons(WeaponCategory::Shots),
            }
        });
        self.tutorial_tab = Some(shown);
        let lessons = self.ui.text_width(tr(ELEMENTS_TAB), scale);
        let layout =
            tutorial_layout((area.w, area.h), &metrics, shown, lessons).shifted(area.x, area.y);
        let picker = self.tutorial_picker.map(|subject| {
            let picker = picker_layout((area.w, area.h), &metrics).shifted(area.x, area.y);
            (subject, picker)
        });
        let mouse = self.rl.get_mouse_position();
        let tapped_outside = self
            .rl
            .is_mouse_button_released(MouseButton::MOUSE_BUTTON_LEFT)
            && picker
                .is_some_and(|(_, picker)| picker.is_outside((mouse.x as i32, mouse.y as i32)));
        let refocus = self.tutorial_refocus.take();
        let view = TutorialView {
            screen,
            picker,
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
        if let Some(index) = refocus {
            self.ui.refocus(index);
        }
        if picker.is_some() && (escape || tapped_outside) {
            self.close_level_picker();
            return;
        }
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
            TutorialAction::Open(subject) => {
                let level = self.settings.tutorial.suggested_level(subject);
                self.tutorial_opener = self.ui.nav_focus();
                self.tutorial_picker = Some(subject);
                self.tutorial_refocus = Some(focus_index(level));
            }
            TutorialAction::Dismiss => self.close_level_picker(),
            TutorialAction::Start(subject, level) => {
                self.dispatch(ScreenEvent::StartMission(subject, level));
            }
        }
    }

    fn close_level_picker(&mut self) {
        self.tutorial_picker = None;
        self.tutorial_refocus = Some(self.tutorial_opener);
    }
}
