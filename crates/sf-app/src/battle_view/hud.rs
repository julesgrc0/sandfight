use super::*;
use crate::hud::{CARD_LINES, clip_label, weapon_card_icon, weapon_card_line, weapon_card_text};
use sf_lang::tr;

pub(super) struct Overhead {
    pub(super) unit: u8,
    pub(super) ahead: (i32, i32),
}

pub struct HudFrame<'a> {
    pub game: &'a Game,
    pub layout: &'a HudLayout,
    pub screen: (i32, i32),
    pub scale: i32,
    pub anim: &'a HudAnim,
    pub menu_cursor: Option<usize>,
    pub pointer: (f32, f32),
    pub pointer_down: bool,
    pub spectator: Option<BarView>,
    pub chat: Option<ChatMenuView<'a>>,
    pub feed: &'a [FeedLine],
    pub feed_origin: (i32, i32),
}

pub struct ChatMenuView<'a> {
    pub layout: &'a ChatMenuLayout,
    pub cursor: Option<usize>,
}

pub(super) fn draw_card_line(
    d: &mut impl RaylibDraw,
    ui: &UiResources,
    text: &str,
    at: (i32, i32),
    (scale, tint): (i32, Rgba),
) {
    let style = OutlineStyle {
        scale,
        gap: scale,
        tint,
        outline: theme().background,
    };
    draw_outlined(d, ui, text, at, style);
}

pub(crate) fn draw_wind_bar(d: &mut impl RaylibDraw, gauge: &ViewRect, wind: f32, scale: i32) {
    let colors = theme();
    d.draw_rectangle(gauge.x, gauge.y, gauge.w, gauge.h, color(colors.button));
    let fill = wind_bar(wind, gauge);
    d.draw_rectangle(fill.x, fill.y, fill.w, fill.h, color(colors.accent));
    let middle = gauge.x + gauge.w / 2;
    d.draw_rectangle(middle, gauge.y, scale, gauge.h, color(colors.text));
}

impl BattleView {
    pub fn draw_hud(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let layout = frame.layout;
        let scale = frame.scale;
        d.draw_rectangle(
            layout.top_bar.x,
            layout.top_bar.y,
            layout.top_bar.w,
            layout.top_bar.h,
            color(colors.panel),
        );
        self.draw_teams(d, ui, frame);
        let ticks_left = game.phase_ticks_left();
        let timer_tint = mixed(colors.text, colors.danger, frame.anim.urgency());
        ui.draw_centered(
            d,
            StackText::<12>::of(format_args!("{}", timer_seconds(ticks_left))).as_str(),
            &layout.timer,
            scale,
            timer_tint,
        );
        draw_wind_bar(d, &layout.wind, frame.anim.wind(), scale);
        if let Some(season) = game.season() {
            draw_indicator(d, ui, &layout.season, season, scale);
        }
        if let Some(bar) = &frame.spectator {
            self.draw_spectator_bar(d, ui, bar, scale);
        } else {
            self.draw_selected_weapon(d, ui, frame);
        }
        if frame.anim.menu_visible() {
            self.draw_weapon_menu(d, ui, frame);
        }
        if let Some(menu) = &frame.chat {
            Self::draw_chat_menu(d, ui, menu, scale);
        }
        self.draw_feed(d, ui, frame, scale);
    }

    fn draw_chat_menu(d: &mut impl RaylibDraw, ui: &UiResources, menu: &ChatMenuView, scale: i32) {
        let colors = theme();
        let panel = &menu.layout.panel;
        d.draw_rectangle(panel.x, panel.y, panel.w, panel.h, color(colors.panel));
        for (index, row) in menu.layout.rows.iter().enumerate() {
            let selected = menu.cursor == Some(index);
            let body = if selected {
                colors.button_pressed
            } else {
                colors.button
            };
            d.draw_rectangle(row.x, row.y, row.w, row.h, color(body));
            if selected {
                d.draw_rectangle_lines(row.x, row.y, row.w, row.h, color(colors.accent));
            }
            let text_area = ViewRect {
                x: row.x + 2 * scale,
                w: (row.w - 2 * scale).max(0),
                ..*row
            };
            ui.draw_label(d, &row_text(index), &text_area, scale, colors.text);
        }
    }

    fn draw_feed(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame, scale: i32) {
        let step = ui.text_size(scale) + scale;
        for (index, line) in frame.feed.iter().enumerate() {
            let tint = self.team_color(line.player);
            let at = (
                frame.feed_origin.0,
                frame.feed_origin.1 + index as i32 * step,
            );
            draw_outlined(
                d,
                ui,
                &line.text,
                at,
                OutlineStyle {
                    scale,
                    gap: scale,
                    tint: faded(tint, line.alpha),
                    outline: faded(theme().background, line.alpha),
                },
            );
        }
    }

    fn draw_spectator_bar<D: RaylibDraw>(
        &self,
        d: &mut D,
        ui: &UiResources,
        bar: &BarView,
        scale: i32,
    ) {
        let colors = theme();
        let layout = &bar.layout;
        let style = ButtonStyle {
            solid: false,
            opacity: bar.opacity,
            scale,
            presence: Presence::Live,
        };
        for (shown, rect, icon, hit) in [
            (
                layout.cycles,
                layout.previous,
                Icon::ChevronLeft,
                BarHit::Previous,
            ),
            (layout.cycles, layout.next, Icon::ChevronRight, BarHit::Next),
            (layout.recenters, layout.eye, Icon::Eye, BarHit::Auto),
        ] {
            if !shown {
                continue;
            }
            let press = bar.presses.press(hit);
            draw_raised(d, rect, press, false, style, |d, body, glyph| {
                ui.draw_glyph(d, body, icon, glyph, scale);
            });
        }
        draw_plate(d, &layout.label, style);
        let tint = match bar.mode {
            CameraMode::Player(player) => self.team_color(player),
            CameraMode::Auto | CameraMode::Free => colors.text,
        };
        ui.draw_centered(d, &camera_label(bar.mode), &layout.label, scale, tint);
        for (rect, rate) in layout.speeds.iter().flatten().zip(RATES) {
            let press = bar.presses.press(BarHit::Speed(rate));
            let chosen = rate == bar.speed;
            draw_raised(d, *rect, press, chosen, style, |d, body, glyph| {
                let label = StackText::<12>::of(format_args!("x{rate}"));
                ui.draw_centered(d, label.as_str(), body, scale, glyph);
            });
        }
    }

    fn draw_teams(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let teams = &frame.layout.teams;
        let players = game.scores().len().max(1);
        let settings = game.settings();
        let maximum = i32::from(settings.units_per_player) * settings.unit_hp;
        let bars = team_bars(teams, players, frame.scale);
        for ((player, total), bar) in team_totals(game.units(), players)
            .into_iter()
            .enumerate()
            .zip(bars)
        {
            d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, color(colors.button));
            let shown = frame.anim.bar(player).map_or(total as f32, BarAnim::shown);
            let trail = frame.anim.bar(player).map_or(total as f32, BarAnim::trail);
            let tint = self.team_color(player as u8);
            let trail_width = bar_width(trail, maximum, bar.w);
            d.draw_rectangle(
                bar.x,
                bar.y,
                trail_width,
                bar.h,
                color(mixed(tint, colors.text, TRAIL_LIGHTEN)),
            );
            let filled = bar_width(shown, maximum, bar.w);
            d.draw_rectangle(bar.x, bar.y, filled, bar.h, color(tint));
            let label = health_label(player, total);
            ui.draw_centered(d, label.as_str(), &bar, frame.scale, colors.text);
        }
    }

    fn draw_selected_weapon(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let Some(unit) = game.active_unit() else {
            return;
        };
        let scale = frame.scale;
        let weapon = game.selected_weapon();
        let band = &frame.layout.weapon_card;
        let card = weapon_card_icon(band, scale);
        if let Some(vehicle) = game.vehicle_of(unit) {
            self.draw_ridden_vehicle(d, ui, frame, vehicle, &card);
            return;
        }
        self.draw_card(d, weapon, &card, None, 1.0);
        let text_x = weapon_card_text(band, scale).x;
        let clip = clip_label(weapon, game.shots_left());
        let third = clip.is_some() || asks_for_target(game) || weapon.spec().aiming.charges();
        let count = if third { CARD_LINES } else { CARD_LINES - 1 };
        let line = |index| (text_x, weapon_card_line(band, scale, index, count));
        let write = |d: &mut _, text: &str, index, tint| {
            draw_card_line(d, ui, text, line(index), (scale, tint));
        };
        write(d, tr(weapon.spec().name_fr), 0, colors.text);
        let ammo = ammo_label(game.ammo(unit, weapon));
        write(d, ammo.as_str(), 1, colors.text_dim);
        if let Some(clip) = clip {
            write(d, clip.as_str(), 2, colors.accent);
        }
        if asks_for_target(game) {
            write(d, tr("Choisir une cible"), 2, colors.accent);
        }
        if game.charging() && weapon.spec().aiming.charges() {
            let percent = power_label(power_percent(game.power()));
            let tint = gauge_tint(power_fraction(game.power()));
            write(d, percent.as_str(), 2, tint);
        }
    }
}
