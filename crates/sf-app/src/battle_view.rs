use crate::camera::Camera;
use crate::effects::{Effects, RingPhase};
use crate::gfx::color;
use crate::hud::{
    HudLayout, ammo_label, bar_width, team_totals, timer_is_urgent, timer_seconds, wind_bar,
};
use crate::layout::{PAD, ROW, Rect as ViewRect};
use crate::sprites::{
    UnitPose, UnitTracker, animation_frame, card_sprite, crate_sprite, crosshair_cell,
    projectile_sprite, unit_sprite,
};
use crate::theme::theme;
use crate::ui::{UiResources, rgba_texture};
use raylib::prelude::*;
use sf_assets::{Catalog, PALETTE, Rgba, RgbaImage, SpriteId, Team};
use sf_game::{Aiming, CRATE_SIZE, Facing, Game, Phase, WeaponKind};

const FOG_SIZE: u32 = 64;
const FOG_SHADES: usize = 4;
const FOG_SCROLL_TICKS: u64 = 4;
const MARKER_HALF_WIDTH: i32 = 3;
const MARKER_HEIGHT: i32 = 4;
const MARKER_BOB_PERIOD: u64 = 30;
const WEAPON_MENU_DIM: Color = Color::new(0, 0, 0, 150);

#[derive(Clone, Copy)]
struct Placement {
    team: usize,
    frame: usize,
    at: (i32, i32),
    zoom: i32,
    mirrored: bool,
}

impl Placement {
    fn neutral(frame: usize, at: (i32, i32), zoom: i32) -> Placement {
        Placement {
            team: 0,
            frame,
            at,
            zoom,
            mirrored: false,
        }
    }
}

pub struct BattleView {
    sprites: Vec<Vec<Vec<Texture2D>>>,
    fog: Texture2D,
}

pub struct WorldFrame<'a> {
    pub game: &'a Game,
    pub camera: &'a Camera,
    pub viewport: ViewRect,
    pub effects: &'a Effects,
    pub tracker: &'a UnitTracker,
}

pub struct HudFrame<'a> {
    pub game: &'a Game,
    pub layout: &'a HudLayout,
    pub screen: (i32, i32),
    pub scale: i32,
    pub menu_open: bool,
}

fn fog_image() -> RgbaImage {
    let mut shades: Vec<Rgba> = PALETTE
        .iter()
        .map(|(_, shade)| *shade)
        .filter(|shade| shade.a == 255)
        .collect();
    shades.sort_by_key(|shade| shade.luma());
    shades.truncate(FOG_SHADES);
    let mut image = RgbaImage::new(FOG_SIZE, FOG_SIZE);
    for y in 0..FOG_SIZE {
        for x in 0..FOG_SIZE {
            let noise = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663);
            let pick = (noise ^ (noise >> 7)) as usize % shades.len();
            image.set(x, y, shades[pick]);
        }
    }
    image
}

pub fn marker_points(center_x: i32, bottom_y: i32, zoom: i32, tick: u64) -> [(i32, i32); 3] {
    let bob = if (tick / MARKER_BOB_PERIOD).is_multiple_of(2) {
        0
    } else {
        zoom
    };
    let half = MARKER_HALF_WIDTH * zoom;
    let tip = bottom_y - bob;
    let top = tip - MARKER_HEIGHT * zoom;
    [
        (center_x, tip),
        (center_x + half, top),
        (center_x - half, top),
    ]
}

fn team_color(player: u8) -> Rgba {
    Team::from_index(usize::from(player)).map_or(theme().text, |team| team.colors().base)
}

impl BattleView {
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> Self {
        let catalog = Catalog::load();
        let mut sprites = Vec::new();
        for id in SpriteId::ALL {
            let sprite = catalog.sprite(id);
            let teams = if sprite.uses_team() {
                &Team::ALL[..]
            } else {
                &Team::ALL[..1]
            };
            let mut per_team = Vec::new();
            for team in teams {
                let mut frames = Vec::new();
                for frame in 0..sprite.frames.len() {
                    frames.push(rgba_texture(rl, thread, &catalog.render(id, frame, *team)));
                }
                per_team.push(frames);
            }
            sprites.push(per_team);
        }
        let fog = rgba_texture(rl, thread, &fog_image());
        Self { sprites, fog }
    }

    fn frames(&self, id: SpriteId, team: usize) -> &[Texture2D] {
        let per_team = &self.sprites[id as usize];
        &per_team[team.min(per_team.len() - 1)]
    }

    fn draw_sprite(&self, d: &mut impl RaylibDraw, id: SpriteId, placement: &Placement) {
        let Placement {
            team,
            frame,
            at,
            zoom,
            mirrored,
        } = *placement;
        let frames = self.frames(id, team);
        let texture = &frames[frame % frames.len()];
        let (width, height) = (texture.width as f32, texture.height as f32);
        let source = Rectangle::new(0.0, 0.0, if mirrored { -width } else { width }, height);
        let target = Rectangle::new(
            at.0 as f32,
            at.1 as f32,
            width * zoom as f32,
            height * zoom as f32,
        );
        d.draw_texture_pro(texture, source, target, Vector2::zero(), 0.0, Color::WHITE);
    }

    fn sprite_size(&self, id: SpriteId) -> (i32, i32) {
        let texture = &self.frames(id, 0)[0];
        (texture.width, texture.height)
    }

    fn animation(&self, id: SpriteId, tick: u64) -> usize {
        animation_frame(tick, self.frames(id, 0).len())
    }

    pub fn draw_fog(&self, d: &mut impl RaylibDraw, viewport: &ViewRect, zoom: i32, frame: u64) {
        let tile = FOG_SIZE as i32 * zoom;
        let shift = ((frame / FOG_SCROLL_TICKS) % u64::from(FOG_SIZE)) as i32 * zoom;
        let mut y = viewport.y - shift;
        while y < viewport.y + viewport.h {
            let mut x = viewport.x - shift;
            while x < viewport.x + viewport.w {
                d.draw_texture_ex(
                    &self.fog,
                    Vector2::new(x as f32, y as f32),
                    0.0,
                    zoom as f32,
                    Color::WHITE,
                );
                x += tile;
            }
            y += tile;
        }
    }

    pub fn draw_world(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &WorldFrame) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let viewport = &frame.viewport;
        let to_screen = |cell: (i32, i32)| {
            let point = frame.camera.cell_to_screen(cell, (viewport.w, viewport.h));
            (point.0 + viewport.x, point.1 + viewport.y)
        };
        let tick = game.tick();
        self.draw_crates(d, game, tick, zoom, &to_screen);
        self.draw_mines(d, game, tick, zoom, &to_screen);
        for unit in game.units() {
            let active = game.active_unit() == Some(unit.id) && game.phase() == Phase::Action;
            let pose = UnitPose {
                alive: unit.alive,
                motion: unit.motion,
                rising: unit.vel.y.signum() < 0,
                moving: frame.tracker.is_moving(unit.id, tick),
                aiming: active,
                hurt: frame.tracker.is_hurt(unit.id, tick),
            };
            let id = unit_sprite(&pose);
            let (width, height) = self.sprite_size(id);
            let rect = unit.rect();
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let origin = to_screen((center_x - width / 2, rect.max_y + 1 - height));
            let team = usize::from(unit.player);
            let placement = Placement {
                team,
                frame: self.animation(id, tick),
                at: origin,
                zoom,
                mirrored: unit.facing == Facing::Left,
            };
            self.draw_sprite(d, id, &placement);
            let marked = game.active_unit() == Some(unit.id)
                && matches!(game.phase(), Phase::TurnIntro | Phase::Action);
            if unit.alive {
                let label = unit.hp.to_string();
                let label_width = ui.text_width(&label, 1);
                let position = (
                    origin.0 + (width * zoom - label_width) / 2,
                    origin.1 - ui.text_size(1) - zoom,
                );
                ui.draw_text(d, &label, position, 1, team_color(unit.player));
                if marked {
                    let label_top = position.1 - zoom;
                    let [tip, right, left] =
                        marker_points(origin.0 + width * zoom / 2, label_top, zoom, tick);
                    d.draw_triangle(
                        Vector2::new(tip.0 as f32, tip.1 as f32),
                        Vector2::new(right.0 as f32, right.1 as f32),
                        Vector2::new(left.0 as f32, left.1 as f32),
                        color(team_color(unit.player)),
                    );
                }
            }
        }
        for projectile in game.projectiles() {
            let id = projectile_sprite(projectile.weapon);
            let (width, height) = self.sprite_size(id);
            let cell = projectile.pos.floor();
            let origin = to_screen((cell.x - width / 2, cell.y - height / 2));
            self.draw_sprite(
                d,
                id,
                &Placement::neutral(self.animation(id, tick), origin, zoom),
            );
        }
        self.draw_crosshair(d, game, zoom, &to_screen);
        for ring in frame.effects.rings() {
            let center = to_screen((ring.x, ring.y));
            let tint = match ring.phase {
                RingPhase::White => theme().text,
                RingPhase::Orange => theme().button_pressed,
            };
            let radius = (ring.radius * zoom) as f32;
            d.draw_circle_lines(center.0, center.1, radius, color(tint));
            d.draw_circle_lines(center.0, center.1, radius - 1.0, color(tint));
        }
    }

    fn draw_crates(
        &self,
        d: &mut impl RaylibDraw,
        game: &Game,
        tick: u64,
        zoom: i32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        for supply in game.crates() {
            let id = crate_sprite(supply.kind);
            let (width, height) = self.sprite_size(id);
            let origin = to_screen((
                supply.pos.x + (CRATE_SIZE - width) / 2,
                supply.pos.y + CRATE_SIZE - height,
            ));
            self.draw_sprite(
                d,
                id,
                &Placement::neutral(self.animation(id, tick), origin, zoom),
            );
            if !supply.grounded {
                let (chute_width, chute_height) = self.sprite_size(SpriteId::Parachute);
                let chute = to_screen((
                    supply.pos.x + (CRATE_SIZE - chute_width) / 2,
                    supply.pos.y - chute_height,
                ));
                let frame = self.animation(SpriteId::Parachute, tick);
                self.draw_sprite(
                    d,
                    SpriteId::Parachute,
                    &Placement::neutral(frame, chute, zoom),
                );
            }
        }
    }

    fn draw_mines(
        &self,
        d: &mut impl RaylibDraw,
        game: &Game,
        tick: u64,
        zoom: i32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let (width, height) = self.sprite_size(SpriteId::ProjMineArmed);
        for mine in game.mines() {
            let origin = to_screen((mine.pos.x - width / 2, mine.pos.y - height + 1));
            let frame = self.animation(SpriteId::ProjMineArmed, tick);
            self.draw_sprite(
                d,
                SpriteId::ProjMineArmed,
                &Placement::neutral(frame, origin, zoom),
            );
        }
    }

    fn draw_crosshair(
        &self,
        d: &mut impl RaylibDraw,
        game: &Game,
        zoom: i32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        if game.phase() != Phase::Action {
            return;
        }
        let Some(unit) = game
            .active_unit()
            .and_then(|id| game.units().get(usize::from(id)))
        else {
            return;
        };
        let cell = match game.selected_weapon().spec().aiming {
            Aiming::None => return,
            Aiming::Target => match game.target() {
                Some(target) => (target.x, target.y),
                None => return,
            },
            Aiming::Angle | Aiming::AngleAndPower => {
                let aim = crosshair_cell(unit);
                (aim.x, aim.y)
            }
        };
        let (width, height) = self.sprite_size(SpriteId::Crosshair);
        let origin = to_screen((cell.0 - width / 2, cell.1 - height / 2));
        self.draw_sprite(d, SpriteId::Crosshair, &Placement::neutral(0, origin, zoom));
    }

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
        let timer_tint = if timer_is_urgent(ticks_left) {
            colors.danger
        } else {
            colors.text
        };
        ui.draw_centered(
            d,
            &timer_seconds(ticks_left).to_string(),
            &layout.timer,
            scale,
            timer_tint,
        );
        let wind = &layout.wind;
        d.draw_rectangle(wind.x, wind.y, wind.w, wind.h, color(colors.button));
        let fill = wind_bar(game.wind(), wind);
        d.draw_rectangle(fill.x, fill.y, fill.w, fill.h, color(colors.accent));
        d.draw_rectangle(
            wind.x + wind.w / 2,
            wind.y,
            scale,
            wind.h,
            color(colors.text),
        );
        self.draw_selected_weapon(d, ui, frame);
        if frame.menu_open {
            self.draw_weapon_menu(d, ui, frame);
        }
    }

    fn draw_teams(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let teams = &frame.layout.teams;
        let players = game.scores().len().max(1);
        let settings = game.settings();
        let maximum = i32::from(settings.units_per_player) * settings.unit_hp;
        let gap = PAD * frame.scale;
        let slot = (teams.w - gap * (players as i32 - 1)) / players as i32;
        for (player, total) in team_totals(game.units(), players).into_iter().enumerate() {
            let bar = ViewRect {
                x: teams.x + player as i32 * (slot + gap),
                y: teams.y,
                w: slot,
                h: teams.h,
            };
            d.draw_rectangle(bar.x, bar.y, bar.w, bar.h, color(colors.button));
            let fill = bar_width(total, maximum, bar.w);
            d.draw_rectangle(bar.x, bar.y, fill, bar.h, color(team_color(player as u8)));
            let label = format!("J{} {total}", player + 1);
            ui.draw_centered(d, &label, &bar, frame.scale, colors.text);
        }
    }

    fn draw_selected_weapon(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let Some(player) = game.active_player() else {
            return;
        };
        let scale = frame.scale;
        let weapon = game.selected_weapon();
        let side = ROW * 2 * scale;
        let pad = PAD * scale;
        let card = ViewRect {
            x: pad,
            y: frame.screen.1 - side - pad,
            w: side,
            h: side,
        };
        self.draw_card(d, weapon, &card, false);
        let text_x = card.x + side + pad;
        ui.draw_text(
            d,
            weapon.spec().name_fr,
            (text_x, card.y),
            scale,
            colors.text,
        );
        let ammo = format!("Munitions : {}", ammo_label(game.ammo(player, weapon)));
        ui.draw_text(
            d,
            &ammo,
            (text_x, card.y + ui.text_size(scale)),
            scale,
            colors.text_dim,
        );
    }

    fn draw_card(&self, d: &mut impl RaylibDraw, weapon: WeaponKind, rect: &ViewRect, dim: bool) {
        let frames = self.frames(card_sprite(weapon), 0);
        let texture = &frames[0];
        let source = Rectangle::new(0.0, 0.0, texture.width as f32, texture.height as f32);
        let target = Rectangle::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32);
        d.draw_texture_pro(texture, source, target, Vector2::zero(), 0.0, Color::WHITE);
        if dim {
            d.draw_rectangle(rect.x, rect.y, rect.w, rect.h, WEAPON_MENU_DIM);
        }
    }

    fn draw_weapon_menu(&self, d: &mut impl RaylibDraw, ui: &UiResources, frame: &HudFrame) {
        let colors = theme();
        let game = frame.game;
        let menu = &frame.layout.weapon_menu;
        d.draw_rectangle(menu.x, menu.y, menu.w, menu.h, color(colors.panel));
        let player = game.active_player();
        for (weapon, cell) in WeaponKind::ALL.iter().zip(&frame.layout.weapon_cells) {
            let ammo = player.map_or(-1, |player| game.ammo(player, *weapon));
            self.draw_card(d, *weapon, cell, ammo == 0);
            if *weapon == game.selected_weapon() {
                d.draw_rectangle_lines(cell.x, cell.y, cell.w, cell.h, color(colors.accent));
                d.draw_rectangle_lines(
                    cell.x + 1,
                    cell.y + 1,
                    cell.w - 2,
                    cell.h - 2,
                    color(colors.accent),
                );
            }
            if ammo >= 0 {
                let label = ammo.to_string();
                let position = (
                    cell.x + cell.w - ui.text_width(&label, frame.scale) - frame.scale,
                    cell.y + cell.h - ui.text_size(frame.scale),
                );
                ui.draw_text(d, &label, position, frame.scale, colors.text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_points_down_above_the_given_line() {
        let [tip, right, left] = marker_points(100, 50, 2, 0);
        assert_eq!(tip, (100, 50));
        assert_eq!(right, (106, 42));
        assert_eq!(left, (94, 42));
    }

    #[test]
    fn marker_bobs_by_one_cell() {
        let still = marker_points(100, 50, 2, 0);
        let lifted = marker_points(100, 50, 2, MARKER_BOB_PERIOD);
        assert_eq!(lifted[0].1, still[0].1 - 2);
    }
}
