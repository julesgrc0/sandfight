use super::*;
use crate::tutorial_layout::{PageText, Section, tutorial_layout};
use crate::ui::{TutorialAction, TutorialView};
use sf_lang::{fill, tr};

impl App {
    pub(super) fn frame_tutorial(&mut self) {
        let screen = screen_size(&self.rl);
        let scale = ui_scale(screen, self.coarse);
        let area = self.ui.menu_area(screen);
        let metrics = MenuMetrics {
            scale,
            coarse: self.coarse,
        };
        let measure = |line: &str| self.ui.text_width(line, 1);
        let text = PageText {
            width: &measure,
            line: self.ui.text_size(1),
        };
        let suggested = self.settings.tutorial.suggested();
        let layout =
            tutorial_layout((area.w, area.h), &metrics, &text, suggested).shifted(area.x, area.y);
        let frame = layout.frame();
        if let Some(entry) = self.tutorial_target.take()
            && let Some(card) = layout.card_of(entry)
        {
            self.tutorial_scroll.reveal(&frame, card.y, card.h);
        }
        let dragged = self.scroll_tutorial(&frame);
        let notice = self.live_notice();
        let view = TutorialView {
            progress: &self.settings.tutorial,
            battle: &self.battle,
            notice: notice.as_deref(),
            notice_row: self.tutorial_notice_row,
            area: (area.w, area.h),
            offset: self.tutorial_scroll.offset(),
            pinned: self.tutorial_scroll.pinned(),
        };
        let escape = self.escape_pressed;
        let veil = self.veil();
        let mut d = self.rl.begin_drawing(&self.thread);
        self.backdrop.draw(&mut d, screen);
        if dragged {
            d.gui_lock();
        }
        let drawn = self.ui.draw_tutorial(&mut d, &layout, &view);
        d.gui_unlock();
        draw_veil(&mut d, screen, veil);
        drop(d);
        let focus = self.ui.nav_focus();
        if focus != self.tutorial_focus
            && self.ui.nav_visible()
            && let Some(card) = drawn.focused
        {
            self.tutorial_scroll.reveal(&frame, card.y, card.h);
        }
        self.tutorial_focus = focus;
        if escape {
            self.dispatch(ScreenEvent::Back);
            return;
        }
        let Some(action) = drawn.action else {
            return;
        };
        self.play_click();
        match action {
            TutorialAction::Back => self.dispatch(ScreenEvent::Back),
            TutorialAction::Jump(section) => {
                let top = layout.section_top(section);
                let tab = Section::all().position(|other| other == section);
                self.tutorial_scroll
                    .jump_to_tab(&frame, top, tab.unwrap_or_default());
            }
            TutorialAction::Learn(element) => {
                self.dispatch(ScreenEvent::StartLesson(element));
            }
            TutorialAction::Start(subject, level) => {
                self.dispatch(ScreenEvent::StartMission(subject, level));
            }
            TutorialAction::Locked(before, row) => {
                self.tutorial_notice_row = row;
                let needed = tr(before.name_fr());
                let text = fill(tr("Une étoile en {0} ouvre ce niveau"), &[&needed]);
                self.notice = Some((text, self.rl.get_time() + NOTICE_SECONDS));
            }
        }
    }

    fn scroll_tutorial(&mut self, frame: &PageFrame) -> bool {
        let focus_step = self.ui.take_nav_scroll();
        let input = read_input(&self.rl);
        let pad_wheel = self.pad_wheel();
        let dt = if self.settings.graphics.animations {
            self.rl.get_frame_time()
        } else {
            0.0
        };
        if let Some(direction) = focus_step {
            self.tutorial_scroll.follow(frame, direction);
        }
        let dragged = self.tutorial_scroll.step(
            frame,
            &ScrollInput {
                pointer: input.mouse,
                pressed: input.left_pressed,
                down: input.left_down,
                wheel: input.wheel,
                pad_wheel,
                touch: self.coarse,
                locked: false,
            },
            dt,
        );
        self.ui.watch_scroll(self.tutorial_scroll.window(frame));
        dragged
    }
}
