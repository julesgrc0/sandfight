use crate::anim::ease_out_cubic;
use crate::building_fx::Barrels;
use crate::head_turn::HeadTurns;
use crate::live_water::{LIVE_WATER_SECONDS, LiveCharge};
use crate::staging::Staging;
use crate::vehicle_rest::{Rest, VehicleRests};
use crate::vehicle_sway::{Sway, VehicleSways};
use crate::vehicle_view::resting_target;
use sf_core::IVec2;
use sf_game::{Game, UNIT_HEIGHT, UNIT_WIDTH};

pub const RING_SECONDS: f32 = 0.2;
pub const SHAKE_SECONDS: f32 = 1.0 / 6.0;
pub const WHITE_SECONDS: f32 = 0.1;
pub const LIGHT_SECONDS: f32 = 0.2;
pub const FLOATER_SECONDS: f32 = 1.5;
pub const FLOATER_RISE_CELLS: f32 = 12.0;
pub const DAMAGE_MERGE_SECONDS: f32 = 0.6;
pub const LARGE_DAMAGE: i32 = 40;
pub const RECOIL_SECONDS: f32 = 0.25;
pub const RECOIL_CELLS: f32 = 2.0;
pub const WRECK_SHAKE: f32 = 6.0;
const FLOATER_FADE_START: f32 = 0.6;
const AIR_TRAIL_SECONDS: f32 = 0.5;
pub const DISCHARGE_SECONDS: f32 = 0.75;
const AIR_TRAIL_ALPHA: f32 = 0.35;
const AIR_TRAIL_CELLS: (f32, f32) = (0.5, 1.5);
const SHAKE_HORIZONTAL_HZ: f32 = 30.0;
const SHAKE_VERTICAL_HZ: f32 = 15.0;
pub const BEAM_SECONDS: f32 = 0.4;
pub const FLASH_SECONDS: f32 = 0.15;
pub const ROPE_THROW_SECONDS: f32 = 8.0 / 60.0;
const SOFT_FLASH: f32 = 0.4;
pub const WARP_SECONDS: f32 = 0.7;
pub const BLIP_SECONDS: f32 = 0.2;
const WARP_COLUMN_CELLS: f32 = (UNIT_WIDTH + 6) as f32;
const WARP_COLUMN_END_CELLS: f32 = 2.0;
const WARP_HEIGHT_CELLS: f32 = 40.0;
const WARP_RING_STARTS: [f32; WARP_RINGS] = [0.0, 0.18, 0.36];
const WARP_RING_CLIMB_CELLS: f32 = (UNIT_HEIGHT * 2) as f32;
const WARP_RING_CELLS: f32 = (UNIT_WIDTH / 2 + 5) as f32;
const WARP_RING_END_CELLS: f32 = (UNIT_WIDTH / 2 + 2) as f32;
const WARP_FILL_SHARE: f32 = 0.8;
const WARP_FADE_SHARE: f32 = 0.4;
pub const WARP_RINGS: usize = 3;
const WARP_SPARKS: usize = 8;
const WARP_SPARK_REACH: (f32, f32) = (3.0, 9.0);
const WARP_SPARK_RISE: f32 = 6.0;
const BLIP_CELLS: f32 = 7.0;
const TAU: f32 = std::f32::consts::TAU;
pub const BUBBLE_FORM_SECONDS: f32 = 0.25;
pub const BUBBLE_FLASH_SECONDS: f32 = 0.3;
pub const BUBBLE_POP_SECONDS: f32 = 0.5;
pub const BUBBLE_RADIUS: f32 = 8.5;
const BUBBLE_EDGE_CELLS: f32 = 1.0;
const BUBBLE_RIPPLE_CELLS: f32 = 0.8;
const BUBBLE_RIPPLE_WAVES: f32 = 6.0;
const BUBBLE_RIPPLE_SPEED: f32 = 30.0;
const GLINT_TURN_SECONDS: f32 = 3.0;
const GLINT_HALF_ARC: f32 = 0.4;
const GLINT_DEPTH: (f32, f32) = (1.5, 2.5);
const POP_DROPS: usize = 12;
const POP_SPREAD: f32 = 0.5;
const POP_FALL_CELLS: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingPhase {
    White,
    Orange,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub x: i32,
    pub y: i32,
    pub radius: f32,
    pub phase: RingPhase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub x: i32,
    pub y: i32,
    pub radius: f32,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpRing {
    pub lift: f32,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Warp {
    Beam {
        x: i32,
        y: i32,
        width: f32,
        height: f32,
        rings: [Option<WarpRing>; WARP_RINGS],
        sparks: [(f32, f32); WARP_SPARKS],
        alpha: f32,
    },
    Blip {
        x: i32,
        y: i32,
        radius: f32,
        alpha: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Veil,
    Edge,
    Glint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleLook {
    pub radius: f32,
    pub flash: f32,
    pub ripple: f32,
    pub wave: f32,
}

impl BubbleLook {
    pub const STILL: BubbleLook = BubbleLook {
        radius: BUBBLE_RADIUS,
        flash: 0.0,
        ripple: 0.0,
        wave: 0.0,
    };

    pub fn cells(&self, seconds: f32) -> impl Iterator<Item = ((i32, i32), Shade)> + '_ {
        let reach = (BUBBLE_RADIUS + BUBBLE_RIPPLE_CELLS) as i32;
        let glint = TAU * (seconds / GLINT_TURN_SECONDS).fract();
        (-reach..=reach)
            .flat_map(move |dy| (-reach..=reach).map(move |dx| (dx, dy)))
            .filter_map(move |(dx, dy)| Some(((dx, dy), self.shade(dx, dy, glint)?)))
    }

    fn shade(&self, dx: i32, dy: i32, glint: f32) -> Option<Shade> {
        let (dx, dy) = (dx as f32, dy as f32);
        let distance = dx.hypot(dy);
        let angle = dy.atan2(dx);
        let rim = self.radius + self.ripple * (BUBBLE_RIPPLE_WAVES * angle + self.wave).sin();
        if distance > rim {
            return None;
        }
        if distance > rim - BUBBLE_EDGE_CELLS {
            return Some(Shade::Edge);
        }
        let turn = (angle - glint + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
        let depth = rim - distance;
        let lit = turn.abs() <= GLINT_HALF_ARC && depth > GLINT_DEPTH.0 && depth <= GLINT_DEPTH.1;
        Some(if lit { Shade::Glint } else { Shade::Veil })
    }
}

#[derive(Clone, Copy)]
struct Shell {
    unit: u8,
    age: f32,
    struck: f32,
}

#[derive(Clone, Copy)]
struct Pop {
    x: i32,
    y: i32,
    age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy)]
struct Arrival {
    unit: Option<u8>,
    x: i32,
    y: i32,
    animated: bool,
    age: f32,
}

impl Arrival {
    fn lifetime(&self) -> f32 {
        if self.animated {
            WARP_SECONDS
        } else {
            BLIP_SECONDS
        }
    }

    fn warp(&self) -> Warp {
        let &Arrival { x, y, .. } = self;
        let progress = self.progress();
        if !self.animated {
            return Warp::Blip {
                x,
                y,
                radius: BLIP_CELLS,
                alpha: 1.0 - progress,
            };
        }
        let eased = ease_out_cubic(progress);
        let reach = WARP_SPARK_REACH.0 + (WARP_SPARK_REACH.1 - WARP_SPARK_REACH.0) * eased;
        let sparks = std::array::from_fn(|index| {
            let angle = TAU * index as f32 / WARP_SPARKS as f32;
            (
                reach * angle.cos(),
                reach * angle.sin() * 0.5 - WARP_SPARK_RISE * eased,
            )
        });
        Warp::Beam {
            x,
            y,
            width: WARP_COLUMN_CELLS + (WARP_COLUMN_END_CELLS - WARP_COLUMN_CELLS) * eased,
            height: WARP_HEIGHT_CELLS,
            rings: self.rings(),
            sparks,
            alpha: ((1.0 - progress) / WARP_FADE_SHARE).min(1.0),
        }
    }

    fn progress(&self) -> f32 {
        (self.age / self.lifetime()).clamp(0.0, 1.0)
    }

    fn rings(&self) -> [Option<WarpRing>; WARP_RINGS] {
        let progress = self.progress();
        WARP_RING_STARTS.map(|start| {
            (progress > start).then(|| {
                let climbed = progress - start;
                WarpRing {
                    lift: WARP_RING_CLIMB_CELLS * climbed,
                    radius: WARP_RING_CELLS + (WARP_RING_END_CELLS - WARP_RING_CELLS) * climbed,
                }
            })
        })
    }
}

#[derive(Clone, Copy)]
struct Ray {
    from: (i32, i32),
    to: (i32, i32),
    age: f32,
}

#[derive(Clone, Copy)]
struct Draft {
    from: (f32, f32),
    to: (f32, f32),
    strength: f32,
    age: f32,
}

impl Draft {
    fn lifetime(&self) -> f32 {
        AIR_TRAIL_SECONDS * self.strength
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirTrail {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub width: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy)]
struct Burst {
    x: i32,
    y: i32,
    radius: i32,
    age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Gain,
    Damage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Floater<'a> {
    pub struck: Option<Struck>,
    pub x: i32,
    pub y: f32,
    pub text: &'a str,
    pub alpha: f32,
    pub tone: Tone,
    pub large: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Discharge {
    pub from: (f32, f32),
    pub zone: (f32, f32),
    pub to: DischargeEnd,
    age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DischargeEnd {
    Unit(u8),
    Water((f32, f32)),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    Unit(u8),
    Vehicle(u8),
    Building(u8),
}

#[derive(Clone, Copy)]
struct Damage {
    target: Struck,
    total: i32,
}

struct Recoil {
    vehicle: u8,
    age: f32,
}

struct Announcement {
    x: i32,
    y: i32,
    text: String,
    age: f32,
    damage: Option<Damage>,
}

pub struct Effects {
    bursts: Vec<Burst>,
    announcements: Vec<Announcement>,
    shake_amplitude: f32,
    shake_age: f32,
    rays: Vec<Ray>,
    drafts: Vec<Draft>,
    arrivals: Vec<Arrival>,
    flash_age: f32,
    rope_age: f32,
    shells: Vec<Shell>,
    pops: Vec<Pop>,
    recoils: Vec<Recoil>,
    barrels: Barrels,
    discharges: Vec<Discharge>,
    live_water: Vec<LiveCharge>,
    rests: VehicleRests,
    sways: VehicleSways,
    staging: Staging,
    heads: HeadTurns,
}

impl Default for Effects {
    fn default() -> Effects {
        Effects::new()
    }
}

impl Effects {
    pub fn new() -> Effects {
        Effects {
            bursts: Vec::new(),
            announcements: Vec::new(),
            shake_amplitude: 0.0,
            shake_age: SHAKE_SECONDS,
            rays: Vec::new(),
            drafts: Vec::new(),
            arrivals: Vec::new(),
            flash_age: FLASH_SECONDS,
            rope_age: ROPE_THROW_SECONDS,
            shells: Vec::new(),
            pops: Vec::new(),
            recoils: Vec::new(),
            barrels: Barrels::default(),
            discharges: Vec::new(),
            live_water: Vec::new(),
            rests: VehicleRests::default(),
            sways: VehicleSways::default(),
            staging: Staging::default(),
            heads: HeadTurns::default(),
        }
    }

    pub fn clear(&mut self) {
        *self = Effects::new();
    }

    pub fn explode(&mut self, x: i32, y: i32, radius: i32) {
        self.bursts.push(Burst {
            x,
            y,
            radius,
            age: 0.0,
        });
        self.jolt((radius / 4) as f32);
    }

    pub fn jolt(&mut self, amplitude: f32) {
        if amplitude >= self.shake_magnitude() {
            self.shake_amplitude = amplitude;
            self.shake_age = 0.0;
        }
    }

    pub fn beam(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.rays.push(Ray { from, to, age: 0.0 });
    }

    pub fn beams(&self) -> Vec<Beam> {
        self.rays
            .iter()
            .map(|ray| Beam {
                from: ray.from,
                to: ray.to,
                alpha: 1.0 - ray.age / BEAM_SECONDS,
            })
            .collect()
    }

    pub fn air_trail(&mut self, from: (f32, f32), to: (f32, f32), strength: f32) {
        self.drafts.push(Draft {
            from,
            to,
            strength,
            age: 0.0,
        });
    }

    pub fn air_trails(&self) -> impl Iterator<Item = AirTrail> + '_ {
        self.drafts.iter().map(|draft| {
            let spent = draft.age / draft.lifetime();
            AirTrail {
                from: draft.from,
                to: draft.to,
                width: AIR_TRAIL_CELLS.0 + (AIR_TRAIL_CELLS.1 - AIR_TRAIL_CELLS.0) * spent,
                alpha: AIR_TRAIL_ALPHA * draft.strength * (1.0 - spent),
            }
        })
    }

    pub fn teleport(&mut self, unit: Option<u8>, x: i32, y: i32, animated: bool) {
        self.arrivals.push(Arrival {
            unit,
            x,
            y,
            animated,
            age: 0.0,
        });
    }

    pub fn materialising(&self, unit: u8) -> Option<f32> {
        self.arrivals
            .iter()
            .rev()
            .find(|arrival| arrival.animated && arrival.unit == Some(unit))
            .map(|arrival| (arrival.progress() / WARP_FILL_SHARE).min(1.0))
    }

    pub fn warps(&self) -> impl Iterator<Item = Warp> + '_ {
        self.arrivals.iter().map(Arrival::warp)
    }

    pub fn flash(&mut self) {
        self.flash_age = 0.0;
    }

    pub fn flash_alpha(&self, full_strength: bool) -> f32 {
        let strength = if full_strength { 1.0 } else { SOFT_FLASH };
        strength * (1.0 - self.flash_age / FLASH_SECONDS).max(0.0)
    }

    pub fn throw_rope(&mut self) {
        self.rope_age = 0.0;
    }

    pub fn rope_progress(&self) -> f32 {
        (self.rope_age / ROPE_THROW_SECONDS).min(1.0)
    }

    pub fn announce(&mut self, x: i32, y: i32, text: String) {
        self.announcements.push(Announcement {
            x,
            y,
            text,
            age: 0.0,
            damage: None,
        });
    }

    pub fn hurt(&mut self, unit: u8, x: i32, y: i32, amount: i32) {
        self.show_damage(Struck::Unit(unit), x, y, amount);
    }

    pub fn hurt_vehicle(&mut self, vehicle: u8, x: i32, y: i32, amount: i32) {
        self.show_damage(Struck::Vehicle(vehicle), x, y, amount);
    }

    pub fn recoil(&mut self, vehicle: u8) {
        self.recoils.retain(|recoil| recoil.vehicle != vehicle);
        self.recoils.push(Recoil { vehicle, age: 0.0 });
    }

    pub fn hurt_building(&mut self, building: u8, x: i32, y: i32, amount: i32) {
        self.show_damage(Struck::Building(building), x, y, amount);
    }

    pub(crate) fn watch_barrels(&mut self, game: &Game, animations: bool) -> u64 {
        self.barrels.observe(game, animations)
    }

    pub(crate) fn barrels(&self) -> &Barrels {
        &self.barrels
    }

    pub fn discharge(&mut self, from: (f32, f32), zone: (f32, f32), to: DischargeEnd) {
        self.discharges.push(Discharge {
            from,
            zone,
            to,
            age: 0.0,
        });
    }

    pub fn discharges(&self) -> impl Iterator<Item = &Discharge> {
        self.discharges.iter()
    }

    pub fn charge_water(
        &mut self,
        cells: &[IVec2],
        tower: Option<(f32, f32)>,
        depth: impl Fn(IVec2) -> i32,
    ) {
        self.live_water.push(LiveCharge::new(cells, tower, depth));
    }

    pub(crate) fn live_water(&self) -> impl Iterator<Item = &LiveCharge> {
        self.live_water.iter()
    }

    pub fn settle_vehicles(&mut self, game: &Game, dt: f32, smooth: bool) {
        let targets = game
            .vehicles()
            .iter()
            .map(|vehicle| (vehicle.id, resting_target(game.world(), vehicle)));
        self.rests.settle(targets, dt, smooth);
        self.sways.settle(game.vehicles(), game.tick(), dt, smooth);
        let angles = game.vehicles().iter().map(|vehicle| {
            let angle = if vehicle.boring() {
                vehicle.aim_tenths as f32 / 10.0
            } else {
                0.0
            };
            (vehicle.id, angle)
        });
        self.heads.settle(angles, dt, smooth);
    }

    pub fn head_of(&self, vehicle: u8) -> Option<f32> {
        self.heads.of(vehicle)
    }

    pub fn rest_of(&self, vehicle: u8) -> Option<Rest> {
        let rest = self.rests.of(vehicle)?;
        let Some(sway) = self.sway_of(vehicle) else {
            return Some(rest);
        };
        Some(Rest {
            lean: sway.flight_lean.unwrap_or(rest.lean + sway.pitch),
            sink: rest.sink + sway.lift,
        })
    }

    pub fn sway_of(&self, vehicle: u8) -> Option<Sway> {
        self.sways.of(vehicle)
    }

    pub fn recoil_of(&self, vehicle: u8) -> f32 {
        self.recoils
            .iter()
            .find(|recoil| recoil.vehicle == vehicle)
            .map_or(0.0, |recoil| {
                RECOIL_CELLS * (1.0 - recoil.age / RECOIL_SECONDS).max(0.0)
            })
    }

    fn show_damage(&mut self, target: Struck, x: i32, y: i32, amount: i32) {
        if amount <= 0 {
            return;
        }
        let merged = self.announcements.iter().position(|announcement| {
            announcement.age < DAMAGE_MERGE_SECONDS
                && announcement
                    .damage
                    .is_some_and(|damage| damage.target == target)
        });
        let earlier = merged
            .and_then(|index| self.announcements.remove(index).damage)
            .map_or(0, |damage| damage.total);
        let total = earlier.saturating_add(amount);
        self.announcements.push(Announcement {
            x,
            y,
            text: format!("-{total}"),
            age: 0.0,
            damage: Some(Damage { target, total }),
        });
    }

    pub fn floaters(&self) -> impl Iterator<Item = Floater<'_>> {
        self.announcements.iter().map(|announcement| {
            let progress = (announcement.age / FLOATER_SECONDS).clamp(0.0, 1.0);
            let fading =
                ((progress - FLOATER_FADE_START) / (1.0 - FLOATER_FADE_START)).clamp(0.0, 1.0);
            Floater {
                struck: announcement.damage.map(|damage| damage.target),
                x: announcement.x,
                y: announcement.y as f32 - FLOATER_RISE_CELLS * ease_out_cubic(progress),
                text: &announcement.text,
                alpha: 1.0 - fading,
                tone: match announcement.damage {
                    Some(_) => Tone::Damage,
                    None => Tone::Gain,
                },
                large: announcement
                    .damage
                    .is_some_and(|damage| damage.total >= LARGE_DAMAGE),
            }
        })
    }

    pub fn raise_bubble(&mut self, unit: u8) {
        self.shells.retain(|shell| shell.unit != unit);
        self.shells.push(Shell {
            unit,
            age: 0.0,
            struck: BUBBLE_FLASH_SECONDS,
        });
    }

    pub fn strike_bubble(&mut self, unit: u8) {
        match self.shells.iter_mut().find(|shell| shell.unit == unit) {
            Some(shell) => shell.struck = 0.0,
            None => self.shells.push(Shell {
                unit,
                age: BUBBLE_FORM_SECONDS,
                struck: 0.0,
            }),
        }
    }

    pub fn pop_bubble(&mut self, unit: u8, x: i32, y: i32) {
        self.shells.retain(|shell| shell.unit != unit);
        self.pops.push(Pop { x, y, age: 0.0 });
    }

    pub fn bubble(&self, unit: u8) -> BubbleLook {
        let Some(shell) = self.shells.iter().find(|shell| shell.unit == unit) else {
            return BubbleLook::STILL;
        };
        let formed = (shell.age / BUBBLE_FORM_SECONDS).clamp(0.0, 1.0);
        let flash = 1.0 - (shell.struck / BUBBLE_FLASH_SECONDS).clamp(0.0, 1.0);
        BubbleLook {
            radius: BUBBLE_RADIUS * ease_out_cubic(formed),
            flash,
            ripple: BUBBLE_RIPPLE_CELLS * flash,
            wave: BUBBLE_RIPPLE_SPEED * shell.struck,
        }
    }

    pub fn drops(&self) -> impl Iterator<Item = Drop> + '_ {
        self.pops.iter().flat_map(|pop| {
            let progress = (pop.age / BUBBLE_POP_SECONDS).clamp(0.0, 1.0);
            let reach = BUBBLE_RADIUS * (1.0 + POP_SPREAD * ease_out_cubic(progress));
            (0..POP_DROPS).map(move |index| {
                let angle = TAU * index as f32 / POP_DROPS as f32;
                Drop {
                    x: pop.x as f32 + reach * angle.cos(),
                    y: pop.y as f32 + reach * angle.sin() + POP_FALL_CELLS * progress * progress,
                    alpha: 1.0 - progress,
                }
            })
        })
    }

    pub fn shake_magnitude(&self) -> f32 {
        if self.shake_age >= SHAKE_SECONDS {
            return 0.0;
        }
        let remaining = 1.0 - self.shake_age / SHAKE_SECONDS;
        self.shake_amplitude * remaining * remaining
    }

    pub fn advance(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        for burst in &mut self.bursts {
            burst.age += dt;
        }
        self.bursts.retain(|burst| burst.age < RING_SECONDS);
        for recoil in &mut self.recoils {
            recoil.age += dt;
        }
        self.recoils.retain(|recoil| recoil.age < RECOIL_SECONDS);
        for discharge in &mut self.discharges {
            discharge.age += dt;
        }
        self.discharges
            .retain(|discharge| discharge.age < DISCHARGE_SECONDS);
        for announcement in &mut self.announcements {
            announcement.age += dt;
        }
        self.announcements
            .retain(|announcement| announcement.age < FLOATER_SECONDS);
        self.shake_age = (self.shake_age + dt).min(SHAKE_SECONDS);
        for ray in &mut self.rays {
            ray.age += dt;
        }
        self.rays.retain(|ray| ray.age < BEAM_SECONDS);
        for draft in &mut self.drafts {
            draft.age += dt;
        }
        self.drafts.retain(|draft| draft.age < draft.lifetime());
        for arrival in &mut self.arrivals {
            arrival.age += dt;
        }
        self.arrivals
            .retain(|arrival| arrival.age < arrival.lifetime());
        self.flash_age = (self.flash_age + dt).min(FLASH_SECONDS);
        self.rope_age = (self.rope_age + dt).min(ROPE_THROW_SECONDS);
        for shell in &mut self.shells {
            shell.age += dt;
            shell.struck += dt;
        }
        self.shells
            .retain(|shell| shell.age < BUBBLE_FORM_SECONDS || shell.struck < BUBBLE_FLASH_SECONDS);
        for pop in &mut self.pops {
            pop.age += dt;
        }
        self.pops.retain(|pop| pop.age < BUBBLE_POP_SECONDS);
        for charge in &mut self.live_water {
            charge.age += dt;
        }
        self.live_water
            .retain(|charge| charge.age < LIVE_WATER_SECONDS);
        self.staging.advance(dt);
    }

    pub fn staging(&self) -> &Staging {
        &self.staging
    }

    pub fn staging_mut(&mut self) -> &mut Staging {
        &mut self.staging
    }

    pub fn rings(&self) -> Vec<Ring> {
        self.bursts
            .iter()
            .map(|burst| Ring {
                x: burst.x,
                y: burst.y,
                radius: burst.radius as f32 * ease_out_cubic(burst.age / RING_SECONDS),
                phase: if burst.age < WHITE_SECONDS {
                    RingPhase::White
                } else {
                    RingPhase::Orange
                },
            })
            .collect()
    }

    pub fn lights(&self) -> Vec<Light> {
        self.bursts
            .iter()
            .filter(|burst| burst.age < LIGHT_SECONDS)
            .map(|burst| Light {
                x: burst.x,
                y: burst.y,
                radius: burst.radius as f32,
                intensity: 1.0 - ease_out_cubic(burst.age / LIGHT_SECONDS),
            })
            .collect()
    }

    pub fn shake(&self) -> (f32, f32) {
        let magnitude = self.shake_magnitude();
        (
            magnitude * (TAU * SHAKE_HORIZONTAL_HZ * self.shake_age).cos(),
            -magnitude * 0.5 * (TAU * SHAKE_VERTICAL_HZ * self.shake_age).cos(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::WeaponKind;

    fn run(effects: &mut Effects, seconds: f32, rate: u32) {
        for _ in 0..(seconds * rate as f32).round() as u32 {
            effects.advance(1.0 / rate as f32);
        }
    }

    #[test]
    fn the_borer_head_rests_level_once_the_work_is_over() {
        let mut map = sf_sim::World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, sf_sim::Material::Rock);
            }
        }
        let settings = sf_game::GameSettings {
            units_per_player: 1,
            wind: false,
            vehicles: false,
            ..sf_game::GameSettings::default()
        };
        let spawns = [
            sf_core::IVec2 { x: 60, y: 0 },
            sf_core::IVec2 { x: 92, y: 0 },
        ];
        let mut game = sf_game::Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase() == sf_game::Phase::Action {
                break;
            }
            game.step(&sf_game::TickInput::default());
        }
        let (_, height) = sf_game::VehicleKind::Borer.size();
        game.spawn_vehicle(
            sf_game::VehicleKind::Borer,
            sf_core::IVec2 {
                x: 99,
                y: 200 - height,
            },
        )
        .expect("room for the borer");
        for _ in 0..60 {
            game.step(&sf_game::TickInput::default());
        }
        crate::test_game::press(&mut game, sf_game::Buttons::BACKFLIP);
        crate::test_game::press(&mut game, sf_game::Buttons::FIRE);
        let id = game.vehicles()[0].id;
        for _ in 0..4 {
            game.step(&sf_game::TickInput {
                buttons: sf_game::Buttons::FIRE | sf_game::Buttons::UP,
                commands: Vec::new(),
            });
        }
        let mut effects = Effects::new();
        effects.settle_vehicles(&game, 1.0, false);
        assert!(game.vehicles()[0].boring());
        assert!(effects.head_of(id).is_some_and(|angle| angle != 0.0));
        for _ in 0..2000 {
            if !game.vehicles()[0].boring() {
                break;
            }
            game.step(&sf_game::TickInput::default());
        }
        assert!(!game.vehicles()[0].boring());
        assert!(game.vehicles()[0].aim_tenths != 0);
        effects.settle_vehicles(&game, 1.0, false);
        assert_eq!(effects.head_of(id), Some(0.0));
    }

    #[test]
    fn ring_expands_to_the_radius_then_disappears() {
        let mut effects = Effects::new();
        effects.explode(10, 20, 24);
        assert_eq!(effects.rings()[0].radius, 0.0);
        run(&mut effects, RING_SECONDS - 0.01, 100);
        let radius = effects.rings()[0].radius;
        assert!(radius > 23.0 && radius <= 24.0);
        run(&mut effects, 0.02, 100);
        assert!(effects.rings().is_empty());
    }

    #[test]
    fn ring_grows_monotonically() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 30);
        let mut previous = 0.0;
        for _ in 0..11 {
            effects.advance(0.017);
            let radius = effects.rings()[0].radius;
            assert!(radius >= previous);
            previous = radius;
        }
    }

    #[test]
    fn ring_is_white_then_orange() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 12);
        assert_eq!(effects.rings()[0].phase, RingPhase::White);
        run(&mut effects, WHITE_SECONDS + 0.005, 200);
        assert_eq!(effects.rings()[0].phase, RingPhase::Orange);
    }

    #[test]
    fn ring_duration_is_the_same_at_every_frame_rate() {
        for rate in [30, 60, 144, 240] {
            let mut effects = Effects::new();
            effects.explode(0, 0, 24);
            run(&mut effects, 0.15, rate);
            assert_eq!(effects.rings().len(), 1, "{rate}");
            run(&mut effects, 0.1, rate);
            assert!(effects.rings().is_empty(), "{rate}");
        }
    }

    #[test]
    fn shake_is_a_quarter_of_the_radius_and_decays_smoothly() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 40);
        assert_eq!(effects.shake_magnitude(), 10.0);
        assert!((effects.shake().0.abs() - 10.0).abs() < 1e-4);
        let mut previous = 10.0;
        for _ in 0..20 {
            effects.advance(0.01);
            let magnitude = effects.shake_magnitude();
            assert!(magnitude <= previous);
            assert!(effects.shake().0.abs() <= magnitude + 1e-4);
            previous = magnitude;
        }
        assert_eq!(effects.shake(), (0.0, 0.0));
    }

    #[test]
    fn shake_lasts_the_same_time_at_every_frame_rate() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.explode(0, 0, 40);
            run(&mut effects, 0.1, rate);
            assert!(effects.shake_magnitude() > 0.0, "{rate}");
            run(&mut effects, 0.1, rate);
            assert_eq!(effects.shake_magnitude(), 0.0, "{rate}");
        }
    }

    #[test]
    fn light_fades_out_in_two_tenths_of_a_second() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.explode(5, 6, 20);
            let first = effects.lights()[0];
            assert_eq!((first.x, first.y, first.radius), (5, 6, 20.0));
            assert_eq!(first.intensity, 1.0);
            run(&mut effects, 0.1, rate);
            let middle = effects.lights()[0].intensity;
            assert!(middle > 0.0 && middle < 1.0, "{rate}");
            run(&mut effects, 0.12, rate);
            assert!(effects.lights().is_empty(), "{rate}");
        }
    }

    #[test]
    fn small_explosions_do_not_shake() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 3);
        assert_eq!(effects.shake(), (0.0, 0.0));
    }

    #[test]
    fn weaker_explosion_keeps_the_stronger_shake() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 40);
        effects.explode(0, 0, 8);
        assert_eq!(effects.shake_magnitude(), 10.0);
    }

    #[test]
    fn announcement_rises_fades_and_disappears_after_a_second_and_a_half() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.announce(4, 40, "+25 PV".to_string());
            let first = effects.floaters().next().expect("floater");
            assert_eq!((first.x, first.y, first.alpha), (4, 40.0, 1.0));
            run(&mut effects, 0.75, rate);
            let middle = effects.floaters().next().expect("floater");
            assert!(middle.y < 40.0 && middle.alpha == 1.0, "{rate}");
            run(&mut effects, 0.6, rate);
            let late = effects.floaters().next().expect("floater");
            assert!(late.alpha < 1.0 && late.alpha > 0.0, "{rate}");
            run(&mut effects, 0.2, rate);
            assert_eq!(effects.floaters().count(), 0, "{rate}");
        }
    }

    #[test]
    fn negative_time_changes_nothing() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 40);
        effects.advance(-1.0);
        assert_eq!(effects.shake_magnitude(), 10.0);
    }

    #[test]
    fn an_air_trail_widens_fades_and_leaves() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.air_trail((1.5, 2.5), (30.5, 40.5), 1.0);
            let first = effects.air_trails().next().expect("trail");
            assert_eq!((first.from, first.to), ((1.5, 2.5), (30.5, 40.5)));
            assert_eq!((first.alpha, first.width), (0.35, 0.5));
            let mut previous = first;
            for _ in 0..4 {
                run(&mut effects, 0.1, rate);
                let now = effects.air_trails().next().expect("trail");
                assert!(now.alpha < previous.alpha, "{rate}");
                assert!(now.width > previous.width && now.width <= 1.5, "{rate}");
                previous = now;
            }
            run(&mut effects, 0.15, rate);
            assert_eq!(effects.air_trails().count(), 0, "{rate}");
        }
    }

    #[test]
    fn a_weak_air_trail_is_fainter_and_shorter() {
        let mut effects = Effects::new();
        effects.air_trail((0.0, 0.0), (10.0, 0.0), 0.4);
        let trail = effects.air_trails().next().expect("trail");
        assert!((trail.alpha - 0.14).abs() < 0.001);
        run(&mut effects, 0.15, 60);
        assert_eq!(effects.air_trails().count(), 1);
        run(&mut effects, 0.1, 60);
        assert_eq!(effects.air_trails().count(), 0);
    }

    #[test]
    fn the_beam_fades_out() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.beam((1, 2), (30, 40));
            let first = effects.beams()[0];
            assert_eq!((first.from, first.to, first.alpha), ((1, 2), (30, 40), 1.0));
            run(&mut effects, BEAM_SECONDS / 2.0, rate);
            let middle = effects.beams()[0].alpha;
            assert!((middle - 0.5).abs() < 0.05, "{rate} {middle}");
            run(&mut effects, BEAM_SECONDS / 2.0 + 0.05, rate);
            assert!(effects.beams().is_empty(), "{rate}");
        }
    }

    fn column(effects: &Effects) -> (f32, Vec<f32>, f32) {
        let Some(Warp::Beam {
            width,
            rings,
            alpha,
            ..
        }) = effects.warps().next()
        else {
            panic!("no column");
        };
        let lifts = rings.iter().flatten().map(|ring| ring.lift).collect();
        (width, lifts, alpha)
    }

    #[test]
    fn the_teleport_column_is_wide_then_narrows_over_seven_tenths_of_a_second() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.teleport(Some(2), 4, 40, true);
            let (first, _, alpha) = column(&effects);
            assert!(first >= (sf_game::UNIT_WIDTH + 4) as f32, "{rate}");
            assert_eq!(alpha, 1.0, "{rate}");
            run(&mut effects, 0.35, rate);
            let (middle, _, _) = column(&effects);
            assert!(middle < first, "{rate}");
            run(&mut effects, 0.25, rate);
            assert_eq!(effects.warps().count(), 1, "{rate}");
            run(&mut effects, 0.15, rate);
            assert_eq!(effects.warps().count(), 0, "{rate}");
        }
    }

    #[test]
    fn rings_climb_the_teleport_column_one_after_the_other() {
        let mut effects = Effects::new();
        effects.teleport(Some(2), 4, 40, true);
        run(&mut effects, 0.1, 60);
        let early = column(&effects).1;
        run(&mut effects, 0.2, 60);
        let later = column(&effects).1;
        assert!((1..later.len() + 1).contains(&early.len()), "{early:?}");
        assert!((2..=3).contains(&later.len()), "{later:?}");
        assert!(later[0] > early[0], "{early:?} {later:?}");
        assert!(later.windows(2).all(|pair| pair[0] > pair[1]), "{later:?}");
    }

    #[test]
    fn the_arriving_unit_fills_from_the_feet_up() {
        let mut effects = Effects::new();
        effects.teleport(Some(2), 4, 40, true);
        assert_eq!(effects.materialising(2), Some(0.0));
        assert_eq!(effects.materialising(3), None);
        run(&mut effects, 0.3, 60);
        let half = effects.materialising(2).unwrap_or(0.0);
        assert!(half > 0.2 && half < 0.9, "{half}");
        run(&mut effects, 0.3, 60);
        assert_eq!(effects.materialising(2), Some(1.0));
        run(&mut effects, 0.15, 60);
        assert_eq!(effects.materialising(2), None);
    }

    #[test]
    fn electrified_water_sparks_for_as_long_as_a_shock() {
        let mut effects = Effects::new();
        effects.charge_water(&[IVec2 { x: 3, y: 4 }], None, |_| 0);
        effects.advance(LIVE_WATER_SECONDS - 0.1);
        assert_eq!(effects.live_water().count(), 1);
        effects.charge_water(&[IVec2 { x: 90, y: 4 }], Some((90.0, 0.0)), |_| 0);
        assert_eq!(effects.live_water().count(), 2);
        effects.advance(0.2);
        assert_eq!(effects.live_water().count(), 1);
        effects.advance(LIVE_WATER_SECONDS);
        assert_eq!(effects.live_water().count(), 0);
    }

    #[test]
    fn without_animations_a_teleport_is_a_single_blip() {
        let mut effects = Effects::new();
        effects.teleport(Some(2), 4, 40, false);
        assert_eq!(effects.materialising(2), None);
        assert!(matches!(
            effects.warps().next(),
            Some(Warp::Blip { x: 4, y: 40, .. })
        ));
        run(&mut effects, BLIP_SECONDS + 0.05, 60);
        assert_eq!(effects.warps().count(), 0);
    }

    #[test]
    fn the_flash_is_softer_without_shake() {
        let mut effects = Effects::new();
        assert_eq!(effects.flash_alpha(true), 0.0);
        effects.flash();
        assert_eq!(effects.flash_alpha(true), 1.0);
        assert_eq!(effects.flash_alpha(false), 0.4);
        effects.advance(FLASH_SECONDS / 2.0);
        assert!((effects.flash_alpha(true) - 0.5).abs() < 1e-4);
        assert!((effects.flash_alpha(false) - 0.2).abs() < 1e-4);
    }

    #[test]
    fn the_flash_ends() {
        for rate in [30, 60, 144] {
            let mut effects = Effects::new();
            effects.flash();
            run(&mut effects, FLASH_SECONDS + 0.05, rate);
            assert_eq!(effects.flash_alpha(true), 0.0, "{rate}");
        }
    }

    #[test]
    fn the_atomic_blast_gives_the_strongest_shake_of_the_arsenal() {
        let strongest = WeaponKind::ALL
            .iter()
            .map(|weapon| weapon.spec().radius)
            .max();
        let radius = WeaponKind::AtomicBomb.spec().radius;
        assert_eq!((radius, strongest), (48, Some(48)));
        let mut effects = Effects::new();
        effects.explode(0, 0, radius);
        assert_eq!(effects.shake_magnitude(), 12.0);
    }

    #[test]
    fn a_thrown_rope_is_complete_after_eight_frames() {
        let mut effects = Effects::new();
        assert_eq!(effects.rope_progress(), 1.0);
        effects.throw_rope();
        assert_eq!(effects.rope_progress(), 0.0);
        run(&mut effects, 4.0 / 60.0, 60);
        assert!((effects.rope_progress() - 0.5).abs() < 1e-4);
        run(&mut effects, 5.0 / 60.0, 60);
        assert_eq!(effects.rope_progress(), 1.0);
    }

    #[test]
    fn damage_shows_as_a_negative_number() {
        let mut effects = Effects::new();
        effects.hurt(3, 10, 20, 45);
        let floaters: Vec<_> = effects.floaters().collect();
        assert_eq!(floaters.len(), 1);
        let number = &floaters[0];
        assert_eq!((number.x, number.y, number.text), (10, 20.0, "-45"));
        assert_eq!((number.tone, number.large), (Tone::Damage, true));
    }

    #[test]
    fn close_hits_on_one_unit_add_up() {
        let mut effects = Effects::new();
        effects.hurt(1, 10, 20, 5);
        run(&mut effects, 0.3, 100);
        effects.hurt(1, 14, 22, 7);
        let floaters: Vec<_> = effects.floaters().collect();
        assert_eq!(floaters.len(), 1);
        let number = &floaters[0];
        assert_eq!((number.x, number.y, number.text), (14, 22.0, "-12"));
        assert_eq!((number.alpha, number.large), (1.0, false));
    }

    #[test]
    fn added_hits_turn_large_at_the_threshold() {
        let mut effects = Effects::new();
        effects.hurt(1, 0, 0, LARGE_DAMAGE - 1);
        assert!(!effects.floaters().next().expect("floater").large);
        effects.hurt(1, 0, 0, 1);
        assert!(effects.floaters().next().expect("floater").large);
    }

    #[test]
    fn hits_on_two_units_stay_apart() {
        let mut effects = Effects::new();
        effects.hurt(1, 10, 20, 5);
        effects.hurt(2, 30, 20, 7);
        let texts: Vec<_> = effects.floaters().map(|floater| floater.text).collect();
        assert_eq!(texts, ["-5", "-7"]);
    }

    #[test]
    fn a_late_hit_starts_a_new_number() {
        let mut effects = Effects::new();
        effects.hurt(1, 10, 20, 5);
        run(&mut effects, 0.7, 100);
        effects.hurt(1, 10, 20, 7);
        let texts: Vec<_> = effects.floaters().map(|floater| floater.text).collect();
        assert_eq!(texts, ["-5", "-7"]);
    }

    #[test]
    fn no_number_without_damage() {
        let mut effects = Effects::new();
        effects.hurt(1, 10, 20, 0);
        effects.hurt(1, 10, 20, -4);
        assert_eq!(effects.floaters().count(), 0);
    }

    #[test]
    fn vehicle_damage_reads_like_unit_damage_but_stays_apart() {
        let mut effects = Effects::new();
        effects.hurt(0, 10, 10, 5);
        effects.hurt_vehicle(0, 20, 10, 22);
        effects.hurt_vehicle(0, 20, 10, 22);
        let shown: Vec<(&str, Tone, bool)> = effects
            .floaters()
            .map(|floater| (floater.text, floater.tone, floater.large))
            .collect();
        assert_eq!(
            shown,
            [("-5", Tone::Damage, false), ("-44", Tone::Damage, true)]
        );
    }

    #[test]
    fn a_fired_tank_recoils_two_cells_then_settles() {
        let mut effects = Effects::new();
        assert_eq!(effects.recoil_of(1), 0.0);
        effects.recoil(1);
        assert_eq!(effects.recoil_of(1), RECOIL_CELLS);
        assert_eq!(effects.recoil_of(0), 0.0);
        effects.advance(RECOIL_SECONDS / 2.0);
        assert!(effects.recoil_of(1) > 0.0 && effects.recoil_of(1) < RECOIL_CELLS);
        effects.advance(RECOIL_SECONDS);
        assert_eq!(effects.recoil_of(1), 0.0);
    }

    #[test]
    fn picked_crates_keep_the_gain_tone() {
        let mut effects = Effects::new();
        effects.announce(4, 40, "+25 PV".to_string());
        let floater = effects.floaters().next().expect("floater");
        assert_eq!((floater.tone, floater.large), (Tone::Gain, false));
    }

    fn width(look: BubbleLook) -> i32 {
        let columns: Vec<i32> = look.cells(0.0).map(|((dx, _), _)| dx).collect();
        columns
            .iter()
            .max()
            .zip(columns.iter().min())
            .map_or(0, |(last, first)| last - first + 1)
    }

    #[test]
    fn a_bubble_forms_in_a_quarter_second_to_seventeen_cells() {
        let mut effects = Effects::new();
        effects.raise_bubble(0);
        assert!(width(effects.bubble(0)) <= 1);
        run(&mut effects, 0.1, 100);
        assert!((2..17).contains(&width(effects.bubble(0))));
        run(&mut effects, 0.16, 100);
        assert_eq!(effects.bubble(0), BubbleLook::STILL);
        assert_eq!(width(effects.bubble(0)), 17);
    }

    #[test]
    fn a_bubble_has_a_one_cell_edge_around_a_veil_and_a_turning_glint() {
        let row: Vec<Shade> = BubbleLook::STILL
            .cells(0.75)
            .filter(|((_, dy), _)| *dy == 0)
            .map(|(_, shade)| shade)
            .collect();
        assert_eq!(row.first(), Some(&Shade::Edge));
        assert_eq!(row.last(), Some(&Shade::Edge));
        assert_eq!(row[1], Shade::Veil);
        let glints = |seconds| {
            BubbleLook::STILL
                .cells(seconds)
                .filter(|(_, shade)| *shade == Shade::Glint)
                .map(|(cell, _)| cell)
                .collect::<Vec<_>>()
        };
        assert!(!glints(0.0).is_empty());
        assert_ne!(glints(0.0), glints(1.5));
    }

    #[test]
    fn a_struck_bubble_flashes_and_ripples_then_settles() {
        let mut effects = Effects::new();
        effects.strike_bubble(3);
        assert_eq!(effects.bubble(3).flash, 1.0);
        assert!(effects.bubble(3).ripple > 0.0);
        assert_eq!(effects.bubble(2), BubbleLook::STILL);
        run(&mut effects, 0.4, 100);
        assert_eq!(effects.bubble(3), BubbleLook::STILL);
    }

    #[test]
    fn a_fading_bubble_bursts_into_drops_that_vanish() {
        let mut effects = Effects::new();
        effects.pop_bubble(0, 40, 40);
        assert_eq!(effects.drops().count(), 12);
        run(&mut effects, 0.6, 100);
        assert_eq!(effects.drops().count(), 0);
    }

    #[test]
    fn a_wreck_jolts_the_screen_without_weakening_a_bigger_shake() {
        let mut effects = Effects::new();
        effects.jolt(WRECK_SHAKE);
        assert_eq!(effects.shake_magnitude(), WRECK_SHAKE);
        effects.jolt(1.0);
        assert_eq!(effects.shake_magnitude(), WRECK_SHAKE);
    }
}
