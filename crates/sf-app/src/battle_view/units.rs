use super::hud::draw_card_line;
use super::*;
use crate::hud::{CARD_LINES, weapon_card_line};
use crate::staging::split_slide;
use crate::vehicle_view::ridden_icon_places;

pub fn burn_tint(burning: bool) -> Color {
    if burning {
        color(mixed(Rgba::hex(0xffffff), BURN_TINT, BURN_TINT_AMOUNT))
    } else {
        Color::WHITE
    }
}

pub(super) fn teleport_light() -> Rgba {
    palette_color(TELEPORT_LIGHT).unwrap_or(theme().text)
}

pub(super) struct UnitLook<'a> {
    pub(super) tint: Color,
    pub(super) veil: &'a [(i32, Color)],
}

pub(super) fn render_sprite(
    catalog: &Catalog,
    atlas: &mut SpriteAtlas,
    id: SpriteId,
    look: Option<SpriteLook>,
    old: &[Vec<Sprite>],
) -> Vec<Vec<Sprite>> {
    let sprite = catalog.sprite(id);
    let mut teams: Vec<Option<Team>> = Team::ALL.into_iter().map(Some).collect();
    if !sprite.uses_team() {
        teams.truncate(1);
    } else if is_vehicle_sprite(id) {
        teams.push(None);
    }
    teams
        .iter()
        .enumerate()
        .map(|(index, &team)| {
            let old = old.get(index);
            (0..sprite.frames.len())
                .map(|frame| {
                    let image = match (team, look) {
                        (Some(team), Some(look)) => styled(catalog, id, frame, team, look),
                        (Some(team), None) => catalog.render(id, frame, team),
                        (None, _) => sprite.render_in(frame, NEUTRAL_TEAM),
                    };
                    atlas.store(old.and_then(|frames| frames.get(frame)), &image)
                })
                .collect()
        })
        .collect()
}

fn is_vehicle_sprite(id: SpriteId) -> bool {
    matches!(
        id,
        SpriteId::TankBody
            | SpriteId::TankTurret
            | SpriteId::HelicopterBody
            | SpriteId::BorerBody
            | SpriteId::SubmarineBody
    )
}

impl BattleView {
    pub(crate) fn draw_sprite(&self, d: &mut impl RaylibDraw, id: SpriteId, placement: &Placement) {
        self.draw_tinted(d, id, placement, Color::WHITE);
    }

    pub(crate) fn draw_rising(
        &self,
        d: &mut impl RaylibDraw,
        id: SpriteId,
        placement: &Placement,
        share: f32,
    ) {
        let frames = self.frames(id, placement.team);
        let sprite = &frames[placement.frame % frames.len()];
        let zoom = placement.zoom / id.density() as f32;
        let (width, height) = (sprite.width() as f32 * zoom, sprite.height() as f32 * zoom);
        let target = Rectangle::new(
            placement.at.0 as f32,
            placement.at.1 as f32 + height * (1.0 - share),
            width,
            height * share,
        );
        sprite.draw(d, target, placement.mirrored, Color::WHITE);
    }

    pub(super) fn draw_turned(
        &self,
        d: &mut impl RaylibDraw,
        id: SpriteId,
        placement: &Placement,
        turn: (f32, bool),
    ) {
        let frames = self.frames(id, placement.team);
        let sprite = &frames[placement.frame % frames.len()];
        let zoom = placement.zoom / id.density() as f32;
        let size = (sprite.width() as f32 * zoom, sprite.height() as f32 * zoom);
        let turned = turned_about(placement.at, size, turn);
        sprite.draw_about(
            d,
            sprite.height(),
            turned.dest,
            (turned.pivot, turned.degrees),
            turned.mirrored,
            Color::WHITE,
        );
    }

    pub(super) fn draw_tinted(
        &self,
        d: &mut impl RaylibDraw,
        id: SpriteId,
        placement: &Placement,
        tint: Color,
    ) {
        let Placement {
            team,
            frame,
            at,
            zoom,
            mirrored,
        } = *placement;
        let zoom = zoom / id.density() as f32;
        self.draw_frames(d, self.frames(id, team), frame, (at, zoom, mirrored), tint);
    }

    fn draw_frames(
        &self,
        d: &mut impl RaylibDraw,
        frames: &[Sprite],
        frame: usize,
        (at, zoom, mirrored): ((i32, i32), f32, bool),
        tint: Color,
    ) {
        let sprite = &frames[frame % frames.len()];
        let (width, height) = (sprite.width() as f32, sprite.height() as f32);
        let target = Rectangle::new(at.0 as f32, at.1 as f32, width * zoom, height * zoom);
        sprite.draw(d, target, mirrored, tint);
    }

    pub(crate) fn skinned_frames(&self, player: u8, id: SpriteId) -> Option<&[Sprite]> {
        self.unit_sprites
            .get(..self.skins.len())
            .and_then(|seats| seats.get(usize::from(player)))
            .map(|per_sprite| per_sprite[id as usize].as_slice())
            .filter(|frames| !frames.is_empty())
    }

    pub(super) fn draw_unit(
        &self,
        d: &mut impl RaylibDraw,
        id: SpriteId,
        player: u8,
        placement: &Placement,
        look: &UnitLook,
    ) {
        let Some(frames) = self.skinned_frames(player, id) else {
            self.draw_tinted(d, id, placement, look.tint);
            let shape = (placement.at, placement.zoom, placement.mirrored);
            Self::draw_veil(
                d,
                self.frames(id, placement.team),
                placement.frame,
                shape,
                look.veil,
            );
            return;
        };
        let lift = (HEAD_ROOM as f32 * placement.zoom).round() as i32;
        let at = (placement.at.0, placement.at.1 - lift);
        let shape = (at, placement.zoom, placement.mirrored);
        self.draw_frames(d, frames, placement.frame, shape, look.tint);
        Self::draw_veil(d, frames, placement.frame, shape, look.veil);
    }

    pub(super) fn draw_held(
        &self,
        d: &mut impl RaylibDraw,
        (player, weapon): (u8, WeaponKind),
        held: &HeldPose,
        body: &Placement,
        tint: Color,
    ) {
        let zoom = body.zoom;
        let (width, _) = self.sprite_size(SpriteId::UnitHold);
        let center = body.at.0 as f32 + width as f32 * zoom / 2.0;
        let on_screen =
            |(x, y): (f32, f32)| Vector2::new(center + x * zoom, body.at.1 as f32 + y * zoom);
        let facing = if body.mirrored {
            Facing::Left
        } else {
            Facing::Right
        };
        let joint = on_screen(shoulder(grip(weapon), facing));
        let hand = on_screen((held.hand.0 + held.kick.0, held.hand.1 + held.kick.1));
        let sleeve = self
            .skins
            .get(usize::from(player))
            .map(|skin| skin.sleeve());
        if let Some(sleeve) = sleeve {
            let outline = color(theme().background);
            draw_stats::record_shape();
            draw_segment(d, joint, hand, ARM_OUTLINE_CELLS * zoom, outline);
            draw_stats::record_shape();
            draw_segment(d, joint, hand, ARM_SLEEVE_CELLS * zoom, color(sleeve));
        }
        let id = held_sprite(weapon);
        let frames = self.frames(id, body.team);
        let sprite = &frames[held.frame % frames.len()];
        let scale = zoom * HELD_SCALE / id.density() as f32;
        let (pixels_wide, pixels_high) = (sprite.width() as f32, sprite.height() as f32);
        let (grip_x, grip_y) = grip_pixel(weapon);
        let grip_x = if body.mirrored {
            pixels_wide - grip_x
        } else {
            grip_x
        };
        let dest = Rectangle::new(hand.x, hand.y, pixels_wide * scale, pixels_high * scale);
        let pivot = Vector2::new(grip_x * scale, grip_y * scale);
        sprite.draw_about(
            d,
            sprite.height(),
            dest,
            (pivot, held.angle),
            body.mirrored,
            tint,
        );
    }

    pub(crate) fn sprite_size(&self, id: SpriteId) -> (i32, i32) {
        let sprite = &self.frames(id, 0)[0];
        (
            sprite.width() / id.density(),
            sprite.height() / id.density(),
        )
    }

    pub(super) fn draw_walkers(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &WorldFrame,
        (rows, labels): (&mut Vec<(i32, crate::liquids::Liquid)>, &mut Vec<ViewRect>),
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let gap = zoom.round() as i32;
        let label_scale = world_text_scale(frame.scale);
        for (index, walker) in game.walkers().iter().enumerate() {
            let body = &walker.body;
            let rect = body.rect();
            liquid_rows_into(game.world(), rect, rows);
            let buoy = buoy_row(body, rows);
            let id = match walker.kind {
                WalkerKind::Sheep => SpriteId::ProjSheep,
                WalkerKind::Clone => unit_sprite(&UnitPose {
                    alive: body.alive,
                    motion: body.motion,
                    rising: body.vel.y.signum() < 0,
                    moving: true,
                    aiming: false,
                    hurt: false,
                    in_water: surroundings(game.world(), rect).in_water,
                    floating: buoy.is_some(),
                    mood: None,
                }),
            };
            let (width, height) = self.sprite_size(id);
            let ahead = frame.blend.map_or((0, 0), |blend| {
                pixel_offset(blend.motion.walker_lead(index, body, blend.alpha), zoom)
            });
            let center_x = (rect.min_x + rect.max_x + 1) / 2;
            let base = to_screen((center_x - width / 2, rect.max_y + 1 - height));
            let lift = buoy.map_or(0, |surface| buoy_lift(rect, surface));
            let origin = (
                base.0 + ahead.0,
                base.1 + ahead.1 + (lift as f32 * zoom).round() as i32,
            );
            let placement = Placement {
                team: self.team_index(body.player),
                frame: self.animation(id, game.tick()),
                at: origin,
                zoom,
                mirrored: body.facing == Facing::Left,
            };
            match walker.kind {
                WalkerKind::Sheep => self.draw_sprite(d, id, &placement),
                WalkerKind::Clone => {
                    let newest = game.walkers().iter().rposition(|other| {
                        other.kind == WalkerKind::Clone && other.owner == walker.owner
                    }) == Some(index);
                    let splitting = frame
                        .effects
                        .staging()
                        .splitting(walker.owner)
                        .filter(|_| newest)
                        .zip(game.units().get(usize::from(walker.owner)));
                    let mut placement = placement;
                    let mut tint = CLONE_TINT;
                    if let Some((progress, caster)) = splitting {
                        let (share, alpha) = split_slide(progress);
                        let rect = caster.rect();
                        let caster_x = (rect.min_x + rect.max_x + 1) / 2;
                        let from = to_screen((caster_x - width / 2, rect.max_y + 1 - height));
                        let slid =
                            |from: i32, to: i32| from + ((to - from) as f32 * share).round() as i32;
                        placement.at = (slid(from.0, origin.0), slid(from.1, origin.1));
                        tint = faded(tint, alpha);
                    }
                    let look = UnitLook {
                        tint: color(tint),
                        veil: &[],
                    };
                    self.draw_unit(d, id, body.player, &placement, &look);
                }
            }
            let label = StackText::<12>::of(format_args!(
                "{}",
                walker.ticks_left.div_ceil(CLONE_TICKS_PER_SECOND)
            ));
            let label = label.as_str();
            let position = (
                origin.0 + (width as f32 * zoom).round() as i32 / 2
                    - ui.text_width(label, label_scale) / 2,
                origin.1 - 2 * (ui.text_size(label_scale) + gap),
            );
            let size = (ui.text_width(label, label_scale), ui.text_size(label_scale));
            let wanted = ViewRect {
                x: position.0,
                y: position.1,
                w: size.0,
                h: size.1,
            };
            let placed = place_text(labels, wanted, label_scale);
            draw_outlined(
                d,
                ui,
                label,
                (placed.x, placed.y),
                OutlineStyle {
                    scale: label_scale,
                    gap: label_scale,
                    tint: theme().accent,
                    outline: theme().background,
                },
            );
        }
    }

    pub(super) fn draw_emerging(
        &self,
        d: &mut impl RaylibDraw,
        frame: &WorldFrame,
        emerging: Emerging,
        center: f32,
        to_screen: &impl Fn((i32, i32)) -> (i32, i32),
    ) {
        let game = frame.game;
        let zoom = frame.camera.zoom;
        let row = cargo_bay_row(game.world().height());
        let column = center.round() as i32;
        let tick = game.tick();
        match emerging.cargo {
            Cargo::Unit(id) => {
                let Some(unit) = game.units().get(usize::from(id)) else {
                    return;
                };
                let sprite = SpriteId::UnitFall;
                let (width, height) = self.sprite_size(sprite);
                let bottom = row + emerging.percent * UNIT_HEIGHT / 100;
                let placement = Placement {
                    team: self.team_index(unit.player),
                    frame: self.animation(sprite, tick),
                    at: to_screen((column - width / 2, bottom - height)),
                    zoom,
                    mirrored: false,
                };
                let look = UnitLook {
                    tint: burn_tint(false),
                    veil: &[],
                };
                self.draw_unit(d, sprite, unit.player, &placement, &look);
            }
            Cargo::Crate { kind, .. } => {
                let sprite = crate_sprite(kind);
                let (width, height) = self.sprite_size(sprite);
                let bottom = row + emerging.percent * CRATE_SIZE / 100;
                let origin = to_screen((column - width / 2, bottom - height));
                self.draw_sprite(
                    d,
                    sprite,
                    &Placement::neutral(self.animation(sprite, tick), origin, zoom),
                );
            }
            Cargo::Missile { .. } | Cargo::Napalm { .. } => {}
            Cargo::Vehicle { kind, .. } => {
                let (width, height) = kind.size();
                let bottom = row + emerging.percent * height / 100;
                let top_left = (column - width / 2, bottom - height);
                self.draw_dropped_vehicle(d, kind, to_screen(top_left), zoom);
            }
            Cargo::Atomic { .. } => {
                let sprite = SpriteId::ProjAtomic;
                let (width, height) = self.sprite_size(sprite);
                let bottom = cargo_top(game.world().height())
                    + ATOMIC_BAY_DEPTH
                    + emerging.percent * ATOMIC_BAY_DROP / 100;
                let origin = to_screen((column - width / 2, bottom - height));
                self.draw_sprite(
                    d,
                    sprite,
                    &Placement::neutral(self.animation(sprite, tick), origin, zoom),
                );
            }
        }
    }

    fn canopy_sprite(&self, player: Option<u8>) -> SpriteId {
        player
            .and_then(|player| self.skins.get(usize::from(player)))
            .map_or(SpriteId::Parachute, |skin| skin.canopy.sprite())
    }

    pub(super) fn draw_canopy(
        &self,
        d: &mut impl RaylibDraw,
        frame: usize,
        load: (i32, i32),
        load_width: i32,
        zoom: f32,
        player: Option<u8>,
    ) -> i32 {
        let id = self.canopy_sprite(player);
        let size = self.sprite_size(id);
        let origin = canopy_origin(load, load_width, size, zoom);
        let team = player.map_or(0, |player| self.team_index(player));
        let placement = Placement {
            team,
            ..Placement::neutral(frame, origin, zoom)
        };
        self.draw_sprite(d, id, &placement);
        origin.1
    }

    pub(super) fn draw_ridden_vehicle(
        &self,
        d: &mut impl RaylibDraw,
        ui: &UiResources,
        frame: &HudFrame,
        vehicle: &Vehicle,
        card: &ViewRect,
    ) {
        let colors = theme();
        let scale = frame.scale;
        let (origin, text_x) =
            ridden_icon_places(vehicle.kind, card, scale, |id| self.sprite_size(id).0);
        self.draw_dropped_vehicle(d, vehicle.kind, origin, scale as f32);
        let readout = vehicle_readout(vehicle.kind, frame.game.shot_fired(), vehicle.rounds);
        let submarine = vehicle.kind == sf_game::VehicleKind::Submarine;
        let count = if submarine {
            CARD_LINES
        } else {
            CARD_LINES - 1
        };
        let band = &frame.layout.weapon_card;
        let line = |index| (text_x, weapon_card_line(band, scale, index, count));
        draw_card_line(d, ui, readout.name, line(0), (scale, colors.text));
        draw_card_line(d, ui, &readout.stock, line(1), (scale, colors.text_dim));
        if submarine {
            self.draw_missile_stock(d, vehicle.rounds, line(2), scale);
        }
    }

    pub fn hatch_bodies(
        &self,
        game: &Game,
        camera: &Camera,
        viewport: &ViewRect,
        label_height: i32,
    ) -> Vec<ViewRect> {
        let Some(unit) = game.active_unit() else {
            return Vec::new();
        };
        let on_screen = |left: i32, top: i32, right: i32, bottom: i32| {
            let size = (viewport.w, viewport.h);
            let from = camera.cell_to_screen((left, top), size);
            let to = camera.cell_to_screen((right, bottom), size);
            ViewRect {
                x: from.0 + viewport.x,
                y: from.1 + viewport.y - label_height,
                w: to.0 - from.0,
                h: to.1 - from.1 + label_height,
            }
        };
        let body = game.units().get(usize::from(unit)).map(|unit| {
            let rect = unit.rect();
            let (width, height) = self.sprite_size(SpriteId::UnitIdle);
            let left = (rect.min_x + rect.max_x + 1) / 2 - width / 2;
            let bottom = rect.max_y + 1;
            on_screen(left, bottom - height, left + width, bottom)
        });
        let engine = game
            .vehicle_of(unit)
            .or_else(|| game.vehicle_in_reach(unit))
            .map(|vehicle| {
                let rect = vehicle.rect();
                on_screen(
                    rect.min_x,
                    rect.min_y - HATCH_ROOF_ROWS,
                    rect.max_x + 1,
                    rect.max_y + 1,
                )
            });
        body.into_iter().chain(engine).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_assets::skin::Canopy;

    #[test]
    fn a_smaller_match_forgets_the_extra_skins() {
        let mut atlas = SpriteAtlas::without_window();
        let mut view = BattleView::load(&mut atlas, Catalog::load());
        view.set_skins(&mut atlas, &default_skins(4));
        assert!(view.skinned_frames(3, SpriteId::UnitIdle).is_some());
        view.set_skins(&mut atlas, &default_skins(2));
        assert!(view.skinned_frames(1, SpriteId::UnitIdle).is_some());
        assert!(view.skinned_frames(2, SpriteId::UnitIdle).is_none());
        assert!(view.skinned_frames(3, SpriteId::UnitIdle).is_none());
    }

    #[test]
    fn crates_keep_the_classic_canopy() {
        let mut atlas = SpriteAtlas::without_window();
        let mut view = BattleView::load(&mut atlas, Catalog::load());
        let mut skins = default_skins(2);
        skins[0].canopy = Canopy::Requin;
        view.set_skins(&mut atlas, &skins);
        assert_eq!(view.canopy_sprite(Some(0)), SpriteId::CanopyRequin);
        assert_eq!(view.canopy_sprite(Some(1)), SpriteId::Parachute);
        assert_eq!(view.canopy_sprite(None), SpriteId::Parachute);
    }

    #[test]
    fn detailed_sprites_keep_their_size_on_the_battlefield() {
        let mut atlas = SpriteAtlas::without_window();
        let view = BattleView::load(&mut atlas, Catalog::load());
        assert_eq!(view.sprite_size(SpriteId::ProjRocket), (6, 3));
        assert_eq!(view.sprite_size(SpriteId::ProjAtomic), (5, 9));
        assert_eq!(view.sprite_size(SpriteId::WeaponGrenade), (4, 4));
        assert_eq!(view.sprite_size(SpriteId::ProjShell), (6, 3));
        assert_eq!(view.sprite_size(SpriteId::Crosshair), (7, 7));
    }
}
