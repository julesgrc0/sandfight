use super::*;
use crate::menu_plan::nearby_items;
use crate::online::{OTHER_VERSION, SEARCHING};
use crate::setup_layout::{incompatible_parts, nearby_names};
use sf_lang::tr;
use sf_net::Place;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NearbyListAction {
    Choose(usize),
    Skin,
    Back,
}

pub struct NearbyListView<'a> {
    pub places: &'a [Place],
    pub first_row: usize,
    pub dragged: bool,
}

impl UiResources {
    pub fn nearby_name_list(&self, screen: (i32, i32), scale: i32, places: usize) -> FieldList {
        let metrics = self.metrics(scale);
        let plan = self.menu_plan(screen, &metrics, &nearby_items(places));
        nearby_names(plan, &metrics, places)
    }

    pub fn draw_nearby_list(
        &mut self,
        d: &mut impl RaylibDraw,
        screen: (i32, i32),
        scale: i32,
        view: &NearbyListView,
    ) -> Option<NearbyListAction> {
        let colors = theme();
        self.update_text_size(d, scale);
        let metrics = self.metrics(scale);
        let mut plan = self.menu_plan(screen, &metrics, &nearby_items(view.places.len()));
        let rise = self.begin_row(d, 0, scale);
        plan.set_rise(rise);
        self.draw_cards(d, &plan, &metrics, screen, rise);
        let title = plan.take().cell(&metrics, 1, 0, 1);
        let size = self.title_size(self.menu_size(screen), scale);
        self.draw_title(d, tr("À proximité"), &title, size, colors.accent);
        let list = self
            .nearby_name_list(screen, scale, view.places.len())
            .shifted(0, rise);
        let mut action = None;
        self.inert.set(view.dragged);
        for (index, rect) in list.cells(view.first_row) {
            if let Some(place) = view.places.get(index)
                && self.place_row(d, &rect, place, scale)
            {
                action = Some(NearbyListAction::Choose(index));
            }
        }
        if let Some(bar) = &list.bar {
            self.paint_scroll_bar(d, bar, view.first_row, list.rows.len(), list.visible);
        }
        self.inert.set(false);
        let first = plan.take().cell(&metrics, 1, 0, 1);
        if view.places.is_empty() {
            self.draw_centered(d, tr(SEARCHING), &first, scale, colors.text_dim);
        }
        for _ in 1..view.places.len().min(list.visible) {
            plan.take();
        }
        let skin = plan.take().cell(&metrics, 1, 0, 1);
        let skin_button = MenuButton::new(tr("Apparence")).icon(Icon::Shirt);
        if self.menu_button(d, &skin, &skin_button) {
            action = Some(NearbyListAction::Skin);
        }
        let back = plan.take().cell(&metrics, 1, 0, 1);
        if self.button(d, bounds(&back), tr("Retour")) {
            action = Some(NearbyListAction::Back);
        }
        self.end_reveal(d);
        action
    }

    fn place_row(
        &self,
        d: &mut impl RaylibDraw,
        rect: &ViewRect,
        place: &Place,
        scale: i32,
    ) -> bool {
        if place.compatible {
            return self.button(d, bounds(rect), &place.name);
        }
        let colors = theme();
        self.press(d, bounds(rect), ("", None), Emphasis::Normal, false);
        self.focusable_row(d, rect);
        let (name, reason) =
            incompatible_parts(rect, self.text_width(tr(OTHER_VERSION), scale), scale);
        self.draw_centered(d, &place.name, &name, scale, colors.text_dim);
        self.draw_centered(d, tr(OTHER_VERSION), &reason, scale, colors.text_dim);
        false
    }
}
