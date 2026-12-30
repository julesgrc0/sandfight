use crate::cloud::{PLANE_WAKE_RADIUS, Split, Wake};
use crate::graphics::ParticleLevel;
use crate::particles::XorShift;
use sf_assets::SpriteId;
use sf_assets::look::Look;
use sf_game::GameSettings;
use sf_game::mapgen::sea_level;
use sf_sim::{Material, World};

const NEAR_CLOUDS: (i32, i32, i32) = (80, 3, 10);
const FAR_CLOUDS: (i32, i32, i32) = (120, 2, 6);
const CLOUD_BASE_SPEED: f32 = 0.8;
const CLOUD_WIND_SPEED: f32 = 5.0;
const CLOUD_MARGIN: f32 = 64.0;
const CLOUD_ROWS_FRACTION: f32 = 0.3;
const CLOUD_RETURN_SECONDS: (f32, f32) = (2.0, 8.0);
const FAR_ALPHA: f32 = 0.6;
const FAR_SPEED_FACTOR: f32 = 0.4;
const FAR_PARALLAX: f32 = 0.45;
const FAR_ROWS: (f32, f32) = (0.1, 0.6);
const FAR_WRAP_MARGIN: f32 = 40.0;
const SCATTER_DISTANCE: f32 = 16.0;
const FOREGROUND_ALPHA: f32 = 0.5;
const PUFF_COUNT: (i32, i32) = (3, 5);
const PUFF_SPEED: (f32, f32) = (6.0, 12.0);
const PUFF_DRAG: f32 = 2.0;
const PUFF_SECONDS: f32 = 1.5;
const PLANE_MATCH_DISTANCE: f32 = 24.0;
const MAX_FLOCKS: usize = 2;
const FLOCK_ROWS: (f32, f32) = (0.06, 0.30);
const FLOCK_ENTRY_MARGIN: f32 = 12.0;
const FLOCK_EXIT_MARGIN: f32 = 16.0;
const FLOCK_MAX_AGE: f32 = 120.0;
const FIRST_FLOCK_SECONDS: (f32, f32) = (2.0, 6.0);
const FLOCK_GAP_SECONDS: (f32, f32) = (8.0, 20.0);
const BAT_GAP_SECONDS: (f32, f32) = (5.0, 9.0);
const FIRST_BAT_SECONDS: (f32, f32) = (0.5, 2.0);
const GULL_COUNT: (i32, i32) = (2, 4);
const GULL_SPEED: (f32, f32) = (7.0, 10.0);
const GULL_WAVE_ROWS: f32 = 2.0;
const GULL_WAVE_SECONDS: f32 = 2.0;
const GULL_FLAP_SECONDS: f32 = 0.25;
const GULL_PHASE_SECONDS: (f32, f32) = (1.0, 2.0);
const GOOSE_COUNT: (i32, i32) = (5, 7);
const GOOSE_SPEED: f32 = 8.0;
const GOOSE_FLAP_SECONDS: f32 = 0.3;
const GOOSE_RANK_BACK: f32 = 4.0;
const GOOSE_RANK_DOWN: f32 = 2.0;
const BAT_COUNT: (i32, i32) = (3, 6);
const BAT_SPEED: f32 = 9.0;
const BAT_FLAP_SECONDS: f32 = 0.1;
const BAT_TURN_SECONDS: (f32, f32) = (0.3, 0.6);
const BAT_TURN_RADIANS: f32 = std::f32::consts::FRAC_PI_4;
const BAT_ROWS: (f32, f32) = (0.02, 0.4);
const FRIGHT_DISTANCE: f32 = 30.0;
const FRIGHT_SECONDS: f32 = 1.5;
const FRIGHT_SPEED_FACTOR: f32 = 2.0;
const FRIGHT_MIN_RISE: f32 = 0.4;
const FLOATER_COUNT: (i32, i32) = (1, 2);
const FLOATER_SPEED: f32 = 0.3;
const FLOATER_BOB_ROWS: f32 = 1.0;
const FLOATER_BOB_SECONDS: f32 = 2.0;
const MAX_STEP_SECONDS: f32 = 0.25;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FlockKind {
    Mouettes,
    Oies,
    ChauvesSouris,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Far,
    Near,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SceneryItem {
    pub id: SpriteId,
    pub frame: usize,
    pub x: f32,
    pub y: f32,
    pub mirrored: bool,
    pub alpha: f32,
    pub layer: Layer,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CloudPixel {
    pub id: SpriteId,
    pub source: (i32, i32),
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub layer: Layer,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlaneSpot {
    pub x: f32,
    pub y: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SceneryConfig {
    pub world: (i32, i32),
    pub sea_level: i32,
    pub painted_sea: bool,
    pub seed: u64,
}

pub fn open_sea_level(settings: &GameSettings) -> Option<i32> {
    (settings.sea_margin() > 0 && !settings.is_underground())
        .then(|| sea_level(settings.grid_size().1))
}

impl SceneryConfig {
    pub fn of_map(settings: &GameSettings, seed: u64) -> SceneryConfig {
        let world = settings.grid_size();
        SceneryConfig {
            world,
            sea_level: sea_level(world.1),
            painted_sea: settings.sea_margin() == 0,
            seed,
        }
    }
}

pub struct SceneryInput<'a> {
    pub dt: f32,
    pub wind: f32,
    pub planes: &'a [PlaneSpot],
    pub blasts: &'a [(f32, f32)],
    pub wakes: &'a [Wake],
    pub view: (f32, f32, f32, f32),
    pub look: Look,
    pub level: ParticleLevel,
    pub animated: bool,
}

pub fn flock_kind(look: Look) -> Option<FlockKind> {
    match look {
        Look::Printemps | Look::Ete | Look::Paques | Look::FeteNationale => {
            Some(FlockKind::Mouettes)
        }
        Look::Automne => Some(FlockKind::Oies),
        Look::Halloween => Some(FlockKind::ChauvesSouris),
        Look::Hiver | Look::Noel | Look::NouvelAn | Look::SaintValentin => None,
    }
}

pub fn floater(look: Look) -> Option<SpriteId> {
    match look {
        Look::Ete | Look::FeteNationale => Some(SpriteId::SkyBoat),
        Look::Hiver | Look::Noel | Look::NouvelAn => Some(SpriteId::SkyFloe),
        _ => None,
    }
}

pub fn sprite_size(id: SpriteId) -> (f32, f32) {
    match id {
        SpriteId::SkyGull => (7.0, 3.0),
        SpriteId::SkyGoose | SpriteId::SkyBat => (7.0, 4.0),
        SpriteId::CloudSmall => (12.0, 5.0),
        SpriteId::CloudMedium => (18.0, 6.0),
        SpriteId::CloudLarge => (26.0, 8.0),
        SpriteId::CloudPuff => (6.0, 4.0),
        SpriteId::SkyBoat => (7.0, 6.0),
        SpriteId::SkyFloe => (7.0, 2.0),
        _ => (0.0, 0.0),
    }
}

fn bird_sprite(kind: FlockKind) -> SpriteId {
    match kind {
        FlockKind::Mouettes => SpriteId::SkyGull,
        FlockKind::Oies => SpriteId::SkyGoose,
        FlockKind::ChauvesSouris => SpriteId::SkyBat,
    }
}

pub fn open_sea_runs(world: &World, sea_level: i32) -> Vec<(i32, i32)> {
    let open = |x: i32| {
        (0..world.height())
            .find(|&y| world.material(x, y) != Material::Empty)
            .is_some_and(|y| y >= sea_level && world.material(x, y) == Material::Water)
    };
    let mut runs: Vec<(i32, i32)> = Vec::new();
    for x in 0..world.width() {
        if !open(x) {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.1 + 1 == x => run.1 = x,
            _ => runs.push((x, x)),
        }
    }
    runs
}

fn scaled(count: i32, level: ParticleLevel) -> usize {
    let count = count.max(0) as usize;
    match level {
        ParticleLevel::None => 0,
        ParticleLevel::Reduced => count.div_ceil(2),
        ParticleLevel::Normal | ParticleLevel::Many => count,
    }
}

fn scaled_clouds(count: i32, level: ParticleLevel) -> usize {
    match level {
        ParticleLevel::None => (count.max(0) as usize).div_ceil(2),
        other => scaled(count, other),
    }
}

fn cloud_count(width: i32, (per, low, high): (i32, i32, i32)) -> i32 {
    (width / per).clamp(low, high)
}

fn range_count(rng: &mut XorShift, (low, high): (i32, i32)) -> i32 {
    low + (rng.next_u32() % (high - low + 1) as u32) as i32
}

fn cloud_id(rng: &mut XorShift) -> SpriteId {
    match rng.next_u32() % 3 {
        0 => SpriteId::CloudSmall,
        1 => SpriteId::CloudMedium,
        _ => SpriteId::CloudLarge,
    }
}

fn between(rng: &mut XorShift, (low, high): (f32, f32)) -> f32 {
    rng.between(low, high)
}

#[derive(Clone, Copy, Debug)]
enum CloudState {
    Drifting,
    Away(f32),
}

#[derive(Clone, Debug)]
struct Cloud {
    id: SpriteId,
    x: f32,
    y: f32,
    state: CloudState,
    split: Option<Split>,
}

#[derive(Clone, Debug)]
struct FarCloud {
    id: SpriteId,
    x: f32,
    y: f32,
    shown: f32,
    split: Option<Split>,
}

fn part(split: &mut Option<Split>, id: SpriteId, origin: (f32, f32), wake: &Wake) -> bool {
    match split {
        Some(split) => {
            split.push(origin, wake);
            false
        }
        None if !near_box(id, origin, wake) => false,
        None => {
            let mut parted = Split::new(id);
            let touched = parted.touches(origin, wake);
            if touched {
                parted.push(origin, wake);
                *split = Some(parted);
            }
            touched
        }
    }
}

fn near_box(id: SpriteId, origin: (f32, f32), wake: &Wake) -> bool {
    let (width, height) = sprite_size(id);
    wake.from.0.min(wake.to.0) - wake.radius <= origin.0 + width
        && wake.from.0.max(wake.to.0) + wake.radius >= origin.0
        && wake.from.1.min(wake.to.1) - wake.radius <= origin.1 + height
        && wake.from.1.max(wake.to.1) + wake.radius >= origin.1
}

fn close(split: &mut Option<Split>, dt: f32) {
    if let Some(parted) = split
        && !parted.advance(dt)
    {
        *split = None;
    }
}

#[derive(Clone, Copy, Debug)]
struct Puff {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
}

#[derive(Clone, Copy, Debug)]
struct Bird {
    x: f32,
    y: f32,
    clock: f32,
    phase_left: f32,
    gliding: bool,
    wave_phase: f32,
    turn_left: f32,
    turn: f32,
    scared: f32,
    escape: (f32, f32),
}

#[derive(Clone, Debug)]
struct Flock {
    kind: FlockKind,
    dir: f32,
    speed: f32,
    age: f32,
    birds: Vec<Bird>,
}

#[derive(Clone, Copy, Debug)]
struct Floater {
    id: SpriteId,
    x: f32,
    dir: f32,
    run: (i32, i32),
    phase: f32,
}

pub struct Scenery {
    config: SceneryConfig,
    look: Look,
    level: ParticleLevel,
    rng: XorShift,
    time: f32,
    wind: f32,
    view: (f32, f32, f32, f32),
    animated: bool,
    near: Vec<Cloud>,
    far: Vec<FarCloud>,
    puffs: Vec<Puff>,
    flocks: Vec<Flock>,
    next_flock: f32,
    floaters: Vec<Floater>,
    runs: Vec<(i32, i32)>,
    previous_planes: Vec<PlaneSpot>,
}

impl Scenery {
    pub fn new(config: SceneryConfig, look: Look, level: ParticleLevel) -> Scenery {
        let seed = config.seed ^ (config.seed >> 32) ^ 0x5CE9_E5C3;
        let mut scenery = Scenery {
            config,
            look,
            level,
            rng: XorShift::new(seed as u32),
            time: 0.0,
            wind: 0.0,
            view: (0.0, 0.0, config.world.0 as f32, config.world.1 as f32),
            animated: true,
            near: Vec::new(),
            far: Vec::new(),
            puffs: Vec::new(),
            flocks: Vec::new(),
            next_flock: 0.0,
            floaters: Vec::new(),
            runs: Vec::new(),
            previous_planes: Vec::new(),
        };
        scenery.rebuild();
        scenery
    }

    pub fn config(&self) -> &SceneryConfig {
        &self.config
    }

    pub fn place_floaters(&mut self, runs: &[(i32, i32)]) {
        self.runs = runs.to_vec();
        self.place_floaters_on_runs();
    }

    fn rebuild(&mut self) {
        let width = self.config.world.0;
        let height = self.config.world.1 as f32;
        self.near.clear();
        let near = scaled_clouds(cloud_count(width, NEAR_CLOUDS), self.level);
        for _ in 0..near {
            let id = cloud_id(&mut self.rng);
            let (cloud_width, _) = sprite_size(id);
            let x = self.rng.between(0.0, (width as f32 - cloud_width).max(1.0));
            let y = self.rng.between(0.0, height * CLOUD_ROWS_FRACTION);
            self.near.push(Cloud {
                id,
                x,
                y,
                state: CloudState::Drifting,
                split: None,
            });
        }
        self.far.clear();
        let far = scaled(cloud_count(width, FAR_CLOUDS), self.level);
        let sea = self.config.sea_level as f32;
        for _ in 0..far {
            let id = cloud_id(&mut self.rng);
            let x = self.rng.between(0.0, width as f32);
            let y = self.rng.between(sea * FAR_ROWS.0, sea * FAR_ROWS.1);
            self.far.push(FarCloud {
                id,
                x,
                y,
                shown: 0.0,
                split: None,
            });
        }
        self.puffs.clear();
        self.flocks.clear();
        let first = if flock_kind(self.look) == Some(FlockKind::ChauvesSouris) {
            FIRST_BAT_SECONDS
        } else {
            FIRST_FLOCK_SECONDS
        };
        self.next_flock = between(&mut self.rng, first);
        self.place_floaters_on_runs();
    }

    fn place_floaters_on_runs(&mut self) {
        self.floaters.clear();
        let Some(id) = floater(self.look) else {
            return;
        };
        if self.runs.is_empty() {
            return;
        }
        let count = scaled(range_count(&mut self.rng, FLOATER_COUNT), self.level);
        for _ in 0..count {
            let run = self.runs[self.rng.next_u32() as usize % self.runs.len()];
            let (width, _) = sprite_size(id);
            let low = run.0 as f32;
            let high = (run.1 as f32 + 1.0 - width).max(low);
            let x = self.rng.between(low, high);
            let dir = if self.rng.next_u32() & 1 == 0 {
                1.0
            } else {
                -1.0
            };
            let phase = self.rng.between(0.0, FLOATER_BOB_SECONDS);
            self.floaters.push(Floater {
                id,
                x,
                dir,
                run,
                phase,
            });
        }
    }

    fn cloud_speed(&self) -> f32 {
        CLOUD_BASE_SPEED + self.wind * CLOUD_WIND_SPEED
    }

    pub fn advance(&mut self, input: &SceneryInput) {
        if input.look != self.look || input.level != self.level {
            self.look = input.look;
            self.level = input.level;
            self.rebuild();
        }
        self.view = input.view;
        self.wind = input.wind.clamp(-1.0, 1.0);
        self.animated = input.animated;
        if !input.animated {
            self.flocks.clear();
            self.puffs.clear();
            self.close_clouds();
            self.previous_planes = input.planes.to_vec();
            return;
        }
        let dt = input.dt.clamp(0.0, MAX_STEP_SECONDS);
        self.time += dt;
        self.drift_near(dt);
        self.drift_far(dt);
        if self.level != ParticleLevel::None {
            self.scatter(input.planes, dt);
            for wake in input.wakes {
                self.part_clouds(wake);
            }
        }
        self.close_parted(dt);
        self.previous_planes = input.planes.to_vec();
        self.update_puffs(dt);
        self.update_flocks(dt, input.blasts);
        self.update_floaters(dt);
    }

    fn drift_near(&mut self, dt: f32) {
        let speed = self.cloud_speed();
        let width = self.config.world.0 as f32;
        let height = self.config.world.1 as f32;
        for index in 0..self.near.len() {
            let (id, at, state) = {
                let cloud = &self.near[index];
                (cloud.id, cloud.x, cloud.state)
            };
            let (cloud_width, _) = sprite_size(id);
            match state {
                CloudState::Drifting => {
                    let x = at + speed * dt;
                    let gone = x > width + CLOUD_MARGIN || x + cloud_width < -CLOUD_MARGIN;
                    self.near[index].x = x;
                    if gone {
                        let wait = between(&mut self.rng, CLOUD_RETURN_SECONDS);
                        self.near[index].state = CloudState::Away(wait);
                        self.near[index].split = None;
                    }
                }
                CloudState::Away(left) => {
                    let left = left - dt;
                    if left > 0.0 {
                        self.near[index].state = CloudState::Away(left);
                    } else {
                        self.near[index].x = if speed >= 0.0 {
                            -CLOUD_MARGIN
                        } else {
                            width + CLOUD_MARGIN - 4.0
                        };
                        self.near[index].y = self.rng.between(0.0, height * CLOUD_ROWS_FRACTION);
                        self.near[index].state = CloudState::Drifting;
                    }
                }
            }
        }
    }

    fn drift_far(&mut self, dt: f32) {
        let step = self.cloud_speed() * FAR_SPEED_FACTOR * dt;
        let origin = self.far_origin();
        let period = self.view.2 + FAR_WRAP_MARGIN;
        for cloud in &mut self.far {
            cloud.x += step;
            let shown = origin + (cloud.x - origin).rem_euclid(period);
            if (shown - cloud.shown).abs() > period / 2.0 {
                cloud.split = None;
            }
            cloud.shown = shown;
        }
    }

    fn far_origin(&self) -> f32 {
        self.view.0 * FAR_PARALLAX - FAR_WRAP_MARGIN / 2.0
    }

    fn far_x(&self, x: f32) -> f32 {
        let origin = self.far_origin();
        origin + (x - origin).rem_euclid(self.view.2 + FAR_WRAP_MARGIN)
    }

    fn part_clouds(&mut self, wake: &Wake) {
        for cloud in &mut self.near {
            if matches!(cloud.state, CloudState::Drifting) {
                part(&mut cloud.split, cloud.id, (cloud.x, cloud.y), wake);
            }
        }
        self.part_far_clouds(wake);
    }

    fn part_far_clouds(&mut self, wake: &Wake) {
        let shift = self.view.0 * (1.0 - FAR_PARALLAX);
        let layered = Wake {
            from: (wake.from.0 - shift, wake.from.1),
            to: (wake.to.0 - shift, wake.to.1),
            ..*wake
        };
        for index in 0..self.far.len() {
            let x = self.far_x(self.far[index].x);
            let cloud = &mut self.far[index];
            part(&mut cloud.split, cloud.id, (x, cloud.y), &layered);
        }
    }

    fn close_clouds(&mut self) {
        for cloud in &mut self.near {
            cloud.split = None;
        }
        for cloud in &mut self.far {
            cloud.split = None;
        }
    }

    fn close_parted(&mut self, dt: f32) {
        for cloud in &mut self.near {
            close(&mut cloud.split, dt);
        }
        for cloud in &mut self.far {
            close(&mut cloud.split, dt);
        }
    }

    fn previous_of(&self, plane: &PlaneSpot) -> Option<PlaneSpot> {
        self.previous_planes
            .iter()
            .map(|previous| {
                (
                    (previous.x - plane.x).hypot(previous.y - plane.y),
                    *previous,
                )
            })
            .filter(|(distance, _)| *distance <= PLANE_MATCH_DISTANCE)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, previous)| previous)
    }

    fn scatter(&mut self, planes: &[PlaneSpot], dt: f32) {
        for plane in planes {
            let Some(previous) = self.previous_of(plane) else {
                continue;
            };
            let wake = Wake {
                from: (previous.x, previous.y),
                to: (plane.x, plane.y),
                radius: PLANE_WAKE_RADIUS,
            };
            let drag_speed = if dt > 0.0 {
                (plane.x - previous.x) / dt * 0.5
            } else {
                0.0
            };
            for index in 0..self.near.len() {
                let cloud = &mut self.near[index];
                if !matches!(cloud.state, CloudState::Drifting) {
                    continue;
                }
                let (id, origin) = (cloud.id, (cloud.x, cloud.y));
                if part(&mut cloud.split, id, origin, &wake) {
                    self.puff_out(id, origin, plane, drag_speed);
                }
            }
            self.part_far_clouds(&wake);
        }
    }

    fn puff_out(&mut self, id: SpriteId, origin: (f32, f32), plane: &PlaneSpot, drag_speed: f32) {
        let (width, height) = sprite_size(id);
        let center = (origin.0 + width / 2.0, origin.1 + height / 2.0);
        let side = if center.1 >= plane.y { 1.0 } else { -1.0 };
        let count = scaled(range_count(&mut self.rng, PUFF_COUNT), self.level);
        for _ in 0..count {
            let spread = self.rng.between(-width / 3.0, width / 3.0);
            let push = between(&mut self.rng, PUFF_SPEED);
            self.puffs.push(Puff {
                x: center.0 + spread - 3.0,
                y: center.1 - 2.0,
                vx: drag_speed + spread * 0.3,
                vy: side * push,
                age: 0.0,
            });
        }
    }

    fn update_puffs(&mut self, dt: f32) {
        let drag = (-PUFF_DRAG * dt).exp();
        for puff in &mut self.puffs {
            puff.x += puff.vx * dt;
            puff.y += puff.vy * dt;
            puff.vx *= drag;
            puff.vy *= drag;
            puff.age += dt;
        }
        self.puffs.retain(|puff| puff.age < PUFF_SECONDS);
    }

    fn spawn_flock(&mut self) {
        let Some(kind) = flock_kind(self.look) else {
            return;
        };
        let dir = if self.rng.next_u32() & 1 == 0 {
            1.0
        } else {
            -1.0
        };
        let (view_x, _, view_w, _) = self.view;
        let start = if dir > 0.0 {
            view_x - FLOCK_ENTRY_MARGIN
        } else {
            view_x + view_w + FLOCK_ENTRY_MARGIN
        };
        let height = self.config.world.1 as f32;
        let row = self
            .rng
            .between(height * FLOCK_ROWS.0, height * FLOCK_ROWS.1);
        let (count, speed) = match kind {
            FlockKind::Mouettes => (
                range_count(&mut self.rng, GULL_COUNT),
                between(&mut self.rng, GULL_SPEED),
            ),
            FlockKind::Oies => (range_count(&mut self.rng, GOOSE_COUNT), GOOSE_SPEED),
            FlockKind::ChauvesSouris => (range_count(&mut self.rng, BAT_COUNT), BAT_SPEED),
        };
        let count = scaled(count, self.level);
        let mut birds = Vec::new();
        for index in 0..count {
            let rank = index.div_ceil(2) as f32;
            let (back, down) = match kind {
                FlockKind::Mouettes => (
                    index as f32 * self.rng.between(3.0, 7.0),
                    self.rng.between(-3.0, 3.0),
                ),
                FlockKind::Oies => (rank * GOOSE_RANK_BACK, rank * GOOSE_RANK_DOWN),
                FlockKind::ChauvesSouris => {
                    (self.rng.between(0.0, 12.0), self.rng.between(-5.0, 5.0))
                }
            };
            birds.push(Bird {
                x: start - dir * back,
                y: row + down,
                clock: self.rng.between(0.0, 1.0),
                phase_left: between(&mut self.rng, GULL_PHASE_SECONDS),
                gliding: false,
                wave_phase: self.rng.between(0.0, GULL_WAVE_SECONDS),
                turn_left: between(&mut self.rng, BAT_TURN_SECONDS),
                turn: 0.0,
                scared: 0.0,
                escape: (0.0, 0.0),
            });
        }
        self.flocks.push(Flock {
            kind,
            dir,
            speed,
            age: 0.0,
            birds,
        });
    }

    fn update_flocks(&mut self, dt: f32, blasts: &[(f32, f32)]) {
        if flock_kind(self.look).is_none() || self.level == ParticleLevel::None {
            self.flocks.clear();
            return;
        }
        self.next_flock -= dt;
        let capacity = scaled(MAX_FLOCKS as i32, self.level);
        if self.next_flock <= 0.0 && self.flocks.len() < capacity {
            self.spawn_flock();
            let gap = if flock_kind(self.look) == Some(FlockKind::ChauvesSouris) {
                BAT_GAP_SECONDS
            } else {
                FLOCK_GAP_SECONDS
            };
            self.next_flock = between(&mut self.rng, gap);
        } else if self.next_flock <= 0.0 {
            self.next_flock = 1.0;
        }
        let height = self.config.world.1 as f32;
        let view = self.view;
        let mut rng = self.rng.clone();
        for flock in &mut self.flocks {
            flock.age += dt;
            let motion = Motion {
                kind: flock.kind,
                dir: flock.dir,
                speed: flock.speed,
                age: flock.age,
            };
            for bird in &mut flock.birds {
                for blast in blasts {
                    let (dx, dy) = (bird.x - blast.0, bird.y - blast.1);
                    if dx.hypot(dy) <= FRIGHT_DISTANCE {
                        let length = dx.hypot(dy).max(0.001);
                        let (mut ex, mut ey) = (dx / length, dy / length);
                        ey = ey.min(-FRIGHT_MIN_RISE);
                        let norm = ex.hypot(ey);
                        ex /= norm;
                        ey /= norm;
                        bird.scared = FRIGHT_SECONDS;
                        bird.escape = (ex, ey);
                    }
                }
                step_bird(motion, bird, dt, height, &mut rng);
            }
            let leading = flock.dir;
            flock.birds.retain(|bird| {
                if leading > 0.0 {
                    bird.x < view.0 + view.2 + FLOCK_EXIT_MARGIN
                } else {
                    bird.x > view.0 - FLOCK_EXIT_MARGIN
                }
            });
        }
        self.rng = rng;
        self.flocks
            .retain(|flock| !flock.birds.is_empty() && flock.age < FLOCK_MAX_AGE);
    }

    fn update_floaters(&mut self, dt: f32) {
        for floater in &mut self.floaters {
            let (width, _) = sprite_size(floater.id);
            floater.x += floater.dir * FLOATER_SPEED * dt;
            let low = floater.run.0 as f32;
            let high = (floater.run.1 as f32 + 1.0 - width).max(low);
            if floater.x <= low {
                floater.x = low;
                floater.dir = 1.0;
            } else if floater.x >= high {
                floater.x = high;
                floater.dir = -1.0;
            }
        }
    }

    pub fn items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        self.far_items()
            .chain(self.near_items())
            .chain(self.puff_items())
            .chain(self.bird_items())
            .chain(self.floater_items())
    }

    pub fn cloud_pixels(&self) -> impl Iterator<Item = CloudPixel> + '_ {
        let far = self.far.iter().filter_map(|cloud| {
            let split = cloud.split.as_ref()?;
            let origin = (self.far_x(cloud.x), cloud.y);
            Some(pixels(split, cloud.id, origin, FAR_ALPHA, Layer::Far))
        });
        let near = self.near.iter().filter_map(|cloud| {
            let split = cloud.split.as_ref()?;
            let origin = (cloud.x, cloud.y);
            Some(pixels(split, cloud.id, origin, 1.0, Layer::Near))
        });
        far.flatten().chain(near.flatten())
    }

    pub fn foreground_items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        self.puff_items()
            .filter(|item| {
                self.previous_planes
                    .iter()
                    .any(|plane| (plane.x - item.x).hypot(plane.y - item.y) <= SCATTER_DISTANCE)
            })
            .map(|item| SceneryItem {
                alpha: item.alpha * FOREGROUND_ALPHA,
                ..item
            })
    }

    fn far_items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        self.far
            .iter()
            .filter(|cloud| cloud.split.is_none())
            .map(|cloud| SceneryItem {
                id: cloud.id,
                frame: 0,
                x: self.far_x(cloud.x),
                y: cloud.y,
                mirrored: false,
                alpha: FAR_ALPHA,
                layer: Layer::Far,
            })
    }

    fn near_items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        self.near
            .iter()
            .filter(|cloud| matches!(cloud.state, CloudState::Drifting) && cloud.split.is_none())
            .map(|cloud| SceneryItem {
                id: cloud.id,
                frame: 0,
                x: cloud.x,
                y: cloud.y,
                mirrored: false,
                alpha: 1.0,
                layer: Layer::Near,
            })
    }

    fn puff_items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        self.puffs.iter().map(|puff| SceneryItem {
            id: SpriteId::CloudPuff,
            frame: 0,
            x: puff.x,
            y: puff.y,
            mirrored: false,
            alpha: (1.0 - puff.age / PUFF_SECONDS).clamp(0.0, 1.0),
            layer: Layer::Near,
        })
    }

    fn bird_items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        self.flocks.iter().flat_map(|flock| {
            let id = bird_sprite(flock.kind);
            let (width, height) = sprite_size(id);
            flock.birds.iter().map(move |bird| SceneryItem {
                id,
                frame: bird_frame(flock.kind, bird),
                x: bird.x - width / 2.0,
                y: bird.y - height / 2.0,
                mirrored: flock.kind == FlockKind::Oies && flock.dir < 0.0,
                alpha: 1.0,
                layer: Layer::Near,
            })
        })
    }

    fn floater_items(&self) -> impl Iterator<Item = SceneryItem> + '_ {
        let sea = self.config.sea_level as f32;
        let time = self.time;
        self.floaters.iter().map(move |floater| {
            let (_, height) = sprite_size(floater.id);
            let swing =
                (std::f32::consts::TAU * (time + floater.phase) / FLOATER_BOB_SECONDS).sin() * 0.5
                    + 0.5;
            SceneryItem {
                id: floater.id,
                frame: 0,
                x: floater.x,
                y: sea + 1.0 - height - swing * FLOATER_BOB_ROWS,
                mirrored: floater.id == SpriteId::SkyBoat && floater.dir < 0.0,
                alpha: 1.0,
                layer: Layer::Near,
            }
        })
    }
}

fn pixels(
    split: &Split,
    id: SpriteId,
    origin: (f32, f32),
    alpha: f32,
    layer: Layer,
) -> impl Iterator<Item = CloudPixel> + '_ {
    split.cells().iter().map(move |cell| CloudPixel {
        id,
        source: cell.source,
        x: origin.0 + cell.source.0 as f32 + cell.offset.0,
        y: origin.1 + cell.source.1 as f32 + cell.offset.1,
        alpha: cell.alpha() * alpha,
        layer,
    })
}

fn bird_frame(kind: FlockKind, bird: &Bird) -> usize {
    let period = match kind {
        FlockKind::Mouettes => GULL_FLAP_SECONDS,
        FlockKind::Oies => GOOSE_FLAP_SECONDS,
        FlockKind::ChauvesSouris => BAT_FLAP_SECONDS,
    };
    if bird.gliding {
        return 1;
    }
    (bird.clock / period) as usize % 2
}

#[derive(Clone, Copy)]
struct Motion {
    kind: FlockKind,
    dir: f32,
    speed: f32,
    age: f32,
}

fn step_bird(flock: Motion, bird: &mut Bird, dt: f32, height: f32, rng: &mut XorShift) {
    bird.clock += dt;
    let (mut vx, mut vy) = (flock.dir * flock.speed, 0.0);
    match flock.kind {
        FlockKind::Mouettes => {
            let omega = std::f32::consts::TAU / GULL_WAVE_SECONDS;
            vy = GULL_WAVE_ROWS * omega * (omega * (flock.age + bird.wave_phase)).cos() * 0.5;
            bird.phase_left -= dt;
            if bird.phase_left <= 0.0 {
                bird.gliding = !bird.gliding;
                bird.phase_left = rng.between(GULL_PHASE_SECONDS.0, GULL_PHASE_SECONDS.1);
            }
        }
        FlockKind::Oies => {}
        FlockKind::ChauvesSouris => {
            bird.turn_left -= dt;
            if bird.turn_left <= 0.0 {
                bird.turn = rng.between(-BAT_TURN_RADIANS, BAT_TURN_RADIANS);
                bird.turn_left = rng.between(BAT_TURN_SECONDS.0, BAT_TURN_SECONDS.1);
            }
            vx = flock.dir * flock.speed * bird.turn.cos();
            vy = flock.speed * bird.turn.sin();
        }
    }
    if bird.scared > 0.0 {
        bird.scared -= dt;
        vx = bird.escape.0 * flock.speed * FRIGHT_SPEED_FACTOR;
        vy = bird.escape.1 * flock.speed * FRIGHT_SPEED_FACTOR;
    }
    bird.x += vx * dt;
    bird.y += vy * dt;
    if flock.kind == FlockKind::ChauvesSouris && bird.scared <= 0.0 {
        bird.y = bird.y.clamp(height * BAT_ROWS.0, height * BAT_ROWS.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::Split;
    use sf_game::{GameSettings, MapSize, TerrainMode};
    use sf_sim::Cell;

    const CONFIG: SceneryConfig = SceneryConfig {
        world: (800, 400),
        sea_level: 300,
        painted_sea: true,
        seed: 7,
    };
    const VIEW: (f32, f32, f32, f32) = (0.0, 0.0, 480.0, 270.0);

    fn input<'a>(
        dt: f32,
        wind: f32,
        planes: &'a [PlaneSpot],
        blasts: &'a [(f32, f32)],
        look: Look,
    ) -> SceneryInput<'a> {
        SceneryInput {
            dt,
            wind,
            planes,
            blasts,
            wakes: &[],
            view: VIEW,
            look,
            level: ParticleLevel::Normal,
            animated: true,
        }
    }

    fn run(scenery: &mut Scenery, seconds: f32, wind: f32, look: Look) {
        let steps = (seconds / 0.1) as usize;
        for _ in 0..steps {
            scenery.advance(&input(0.1, wind, &[], &[], look));
        }
    }

    fn is_cloud(id: SpriteId) -> bool {
        matches!(
            id,
            SpriteId::CloudSmall | SpriteId::CloudMedium | SpriteId::CloudLarge
        )
    }

    fn near_clouds(scenery: &Scenery) -> Vec<SceneryItem> {
        scenery
            .items()
            .filter(|item| is_cloud(item.id) && item.layer == Layer::Near)
            .collect()
    }

    fn bird_ids(look: Look) -> Vec<SpriteId> {
        let mut scenery = Scenery::new(CONFIG, look, ParticleLevel::Normal);
        let mut seen = Vec::new();
        for _ in 0..400 {
            scenery.advance(&input(0.1, 0.0, &[], &[], look));
            for item in scenery.items() {
                if matches!(
                    item.id,
                    SpriteId::SkyGull | SpriteId::SkyGoose | SpriteId::SkyBat
                ) && !seen.contains(&item.id)
                {
                    seen.push(item.id);
                }
            }
        }
        seen
    }

    fn sea_world() -> World {
        let mut world = World::new(60, 40, 1);
        for x in 10..40 {
            for y in 30..40 {
                world.set(x, y, Cell::spawn(Material::Water, x, y, 1));
            }
        }
        for x in 0..10 {
            for y in 25..40 {
                world.set(x, y, Cell::spawn(Material::Rock, x, y, 1));
            }
        }
        for x in 40..60 {
            for y in 35..40 {
                world.set(x, y, Cell::spawn(Material::Water, x, y, 1));
            }
        }
        world
    }

    #[test]
    #[ignore]
    fn advance_cost_over_ninety_seconds() {
        let config = SceneryConfig {
            world: (960, 540),
            sea_level: 400,
            painted_sea: true,
            seed: 11,
        };
        let mut scenery = Scenery::new(config, Look::Ete, ParticleLevel::Many);
        scenery.place_floaters(&[(100, 800)]);
        let steps = 90 * 60;
        let mut slowest = 0.0f64;
        let started = std::time::Instant::now();
        for step in 0..steps {
            let seconds = step as f32 / 60.0;
            let planes: Vec<PlaneSpot> = (0..4)
                .map(|index| PlaneSpot {
                    x: (seconds * 40.0 + index as f32 * 240.0) % 960.0,
                    y: 3.0 + index as f32,
                })
                .collect();
            let frame = std::time::Instant::now();
            scenery.advance(&SceneryInput {
                view: (0.0, 0.0, 960.0, 540.0),
                planes: &planes,
                ..input(1.0 / 60.0, 0.5, &[], &[], Look::Ete)
            });
            let _ = scenery.items().count();
            slowest = slowest.max(frame.elapsed().as_secs_f64());
        }
        let average = started.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
        println!(
            "advance average {average:.4} ms, slowest {:.4} ms",
            slowest * 1000.0
        );
        assert!(average < 0.05);
    }

    #[test]
    fn birds_follow_the_look() {
        for look in [
            Look::Printemps,
            Look::Ete,
            Look::Paques,
            Look::FeteNationale,
        ] {
            assert_eq!(flock_kind(look), Some(FlockKind::Mouettes));
            assert_eq!(bird_ids(look), vec![SpriteId::SkyGull], "{look:?}");
        }
        assert_eq!(flock_kind(Look::Automne), Some(FlockKind::Oies));
        assert_eq!(bird_ids(Look::Automne), vec![SpriteId::SkyGoose]);
        assert_eq!(flock_kind(Look::Halloween), Some(FlockKind::ChauvesSouris));
        assert_eq!(bird_ids(Look::Halloween), vec![SpriteId::SkyBat]);
        for look in [Look::Hiver, Look::Noel, Look::NouvelAn, Look::SaintValentin] {
            assert_eq!(flock_kind(look), None);
            assert!(bird_ids(look).is_empty(), "{look:?}");
        }
    }

    #[test]
    fn floaters_follow_the_look() {
        let expected = |look: Look| match look {
            Look::Ete | Look::FeteNationale => Some(SpriteId::SkyBoat),
            Look::Hiver | Look::Noel | Look::NouvelAn => Some(SpriteId::SkyFloe),
            _ => None,
        };
        for look in Look::ALL {
            assert_eq!(floater(look), expected(look));
            let mut scenery = Scenery::new(CONFIG, look, ParticleLevel::Normal);
            scenery.place_floaters(&[(100, 300)]);
            let found: Vec<SpriteId> = scenery
                .items()
                .filter(|item| matches!(item.id, SpriteId::SkyBoat | SpriteId::SkyFloe))
                .map(|item| item.id)
                .collect();
            match expected(look) {
                Some(id) => {
                    assert!((1..=2).contains(&found.len()), "{look:?}");
                    assert!(found.iter().all(|&found| found == id));
                }
                None => assert!(found.is_empty(), "{look:?}"),
            }
        }
    }

    #[test]
    fn clouds_drift_with_the_wind() {
        for (wind, expected) in [(1.0, 5.8), (-1.0, -4.2), (0.0, 0.8)] {
            let mut scenery = Scenery::new(CONFIG, Look::Printemps, ParticleLevel::Normal);
            scenery.advance(&input(0.0, wind, &[], &[], Look::Printemps));
            let before = near_clouds(&scenery);
            scenery.advance(&input(0.2, wind, &[], &[], Look::Printemps));
            let after = near_clouds(&scenery);
            assert_eq!(before.len(), after.len());
            for (a, b) in before.iter().zip(&after) {
                let speed = (b.x - a.x) / 0.2;
                assert!((speed - expected).abs() < 0.01, "{wind}: {speed}");
            }
        }
    }

    fn cloud_center(cloud: &SceneryItem) -> (f32, f32) {
        let (width, height) = sprite_size(cloud.id);
        (cloud.x + width / 2.0, cloud.y + height / 2.0)
    }

    fn fly(scenery: &mut Scenery, at: (f32, f32), offset: f32) {
        for step in [-4.0, 4.0] {
            let plane = [PlaneSpot {
                x: at.0 + step,
                y: at.1 + offset,
            }];
            scenery.advance(&input(0.05, 0.0, &plane, &[], Look::Printemps));
        }
    }

    fn puff_count(scenery: &Scenery) -> usize {
        scenery
            .items()
            .filter(|item| item.id == SpriteId::CloudPuff)
            .count()
    }

    fn lone_cloud() -> (Scenery, SceneryItem) {
        let mut scenery = Scenery::new(CONFIG, Look::Printemps, ParticleLevel::Normal);
        scenery.near.truncate(1);
        scenery.far.clear();
        scenery.near[0].x = 200.0;
        scenery.near[0].y = 60.0;
        let cloud = near_clouds(&scenery)[0];
        (scenery, cloud)
    }

    fn upward(x: f32, y: f32) -> [Wake; 1] {
        [Wake {
            from: (x, y + 30.0),
            to: (x, y - 30.0),
            radius: 5.0,
        }]
    }

    fn shoot(scenery: &mut Scenery, wakes: &[Wake], view: (f32, f32, f32, f32)) {
        scenery.advance(&SceneryInput {
            wakes,
            view,
            ..input(0.05, 0.0, &[], &[], Look::Printemps)
        });
    }

    #[test]
    fn planes_part_a_cloud_without_erasing_it() {
        let (mut scenery, cloud) = lone_cloud();
        fly(&mut scenery, cloud_center(&cloud), 1.0);
        assert!(near_clouds(&scenery).is_empty());
        let opaque = Split::new(cloud.id).cells().len();
        assert_eq!(scenery.cloud_pixels().count(), opaque);
        assert!((3..=5).contains(&puff_count(&scenery)));

        let (mut scenery, cloud) = lone_cloud();
        fly(&mut scenery, cloud_center(&cloud), 30.0);
        assert_eq!(near_clouds(&scenery).len(), 1);
        assert_eq!(scenery.cloud_pixels().count(), 0);
        assert_eq!(puff_count(&scenery), 0);
    }

    #[test]
    fn puffs_only_come_out_on_the_first_contact() {
        let (mut scenery, cloud) = lone_cloud();
        let center = cloud_center(&cloud);
        fly(&mut scenery, center, 1.0);
        let first = puff_count(&scenery);
        fly(&mut scenery, center, 1.0);
        assert_eq!(puff_count(&scenery), first);
    }

    #[test]
    fn planes_pass_through_nearby_clouds() {
        let (mut scenery, cloud) = lone_cloud();
        assert_eq!(scenery.foreground_items().count(), 0);
        fly(&mut scenery, cloud_center(&cloud), 0.0);
        let front: Vec<SceneryItem> = scenery.foreground_items().collect();
        assert!(!front.is_empty());
        assert!(front.iter().all(|item| item.id == SpriteId::CloudPuff));
        assert!(front.iter().all(|item| item.alpha <= FOREGROUND_ALPHA));
        assert!(front.iter().all(|item| item.alpha > 0.0));
        scenery.advance(&input(0.05, 0.0, &[], &[], Look::Printemps));
        assert_eq!(scenery.foreground_items().count(), 0);
    }

    #[test]
    fn scattered_clouds_come_back() {
        let (mut scenery, cloud) = lone_cloud();
        fly(&mut scenery, cloud_center(&cloud), 0.0);
        run(&mut scenery, 3.0, 0.0, Look::Printemps);
        assert!(scenery.items().all(|item| item.id != SpriteId::CloudPuff));
        run(&mut scenery, 20.0, 0.0, Look::Printemps);
        assert_eq!(near_clouds(&scenery).len(), 1);
        assert_eq!(scenery.cloud_pixels().count(), 0);
    }

    #[test]
    fn a_shot_splits_only_the_cloud_it_crosses() {
        let (mut scenery, cloud) = lone_cloud();
        let (x, y) = cloud_center(&cloud);
        shoot(&mut scenery, &upward(x + 100.0, y), VIEW);
        assert_eq!(scenery.cloud_pixels().count(), 0);
        shoot(&mut scenery, &upward(x, y), VIEW);
        assert!(near_clouds(&scenery).is_empty());
        assert!(scenery.cloud_pixels().count() > 0);
        assert_eq!(puff_count(&scenery), 0);
        assert!(
            scenery
                .cloud_pixels()
                .all(|pixel| pixel.layer == Layer::Near
                    && pixel.id == cloud.id
                    && pixel.alpha > 0.0
                    && pixel.alpha <= 1.0)
        );
    }

    #[test]
    fn a_wake_reaches_a_far_cloud_where_it_shows() {
        let view = (320.0, 0.0, 480.0, 270.0);
        let mut scenery = Scenery::new(CONFIG, Look::Printemps, ParticleLevel::Normal);
        scenery.near.clear();
        scenery.far.truncate(1);
        shoot(&mut scenery, &[], view);
        let far = scenery
            .items()
            .find(|item| item.layer == Layer::Far)
            .unwrap();
        let (x, y) = cloud_center(&far);
        shoot(&mut scenery, &upward(x, y), view);
        assert_eq!(scenery.cloud_pixels().count(), 0);
        shoot(
            &mut scenery,
            &upward(x + view.0 * (1.0 - FAR_PARALLAX), y),
            view,
        );
        assert!(scenery.cloud_pixels().count() > 0);
        assert!(
            scenery
                .cloud_pixels()
                .all(|pixel| pixel.layer == Layer::Far && pixel.alpha <= FAR_ALPHA)
        );
        assert!(scenery.items().all(|item| item.layer != Layer::Far));
    }

    #[test]
    fn a_far_cloud_that_wraps_comes_back_whole() {
        let mut scenery = Scenery::new(CONFIG, Look::Printemps, ParticleLevel::Normal);
        scenery.near.clear();
        scenery.far.truncate(1);
        scenery.far[0].x = 498.0;
        shoot(&mut scenery, &[], VIEW);
        let far = scenery.items().next().unwrap();
        let (x, y) = cloud_center(&far);
        shoot(&mut scenery, &upward(x, y), VIEW);
        assert!(scenery.cloud_pixels().count() > 0);
        run(&mut scenery, 3.0, 1.0, Look::Printemps);
        assert_eq!(scenery.cloud_pixels().count(), 0);
        assert_eq!(
            scenery
                .items()
                .filter(|item| item.layer == Layer::Far)
                .count(),
            1
        );
    }

    #[test]
    fn a_cloud_leaving_the_world_comes_back_whole() {
        let (mut scenery, _) = lone_cloud();
        scenery.near[0].x = CONFIG.world.0 as f32 + CLOUD_MARGIN - 1.0;
        let cloud = near_clouds(&scenery)[0];
        let (x, y) = cloud_center(&cloud);
        shoot(&mut scenery, &upward(x, y), VIEW);
        assert!(scenery.cloud_pixels().count() > 0);
        run(&mut scenery, 1.0, 1.0, Look::Printemps);
        assert_eq!(scenery.cloud_pixels().count(), 0);
        run(&mut scenery, 10.0, 1.0, Look::Printemps);
        assert_eq!(near_clouds(&scenery).len(), 1);
    }

    #[test]
    fn nothing_parts_without_particles_or_animations() {
        for (level, animated) in [(ParticleLevel::None, true), (ParticleLevel::Normal, false)] {
            let (mut scenery, cloud) = lone_cloud();
            let (x, y) = cloud_center(&cloud);
            scenery.level = level;
            for step in [-4.0, 4.0] {
                let plane = [PlaneSpot { x: x + step, y }];
                scenery.advance(&SceneryInput {
                    level,
                    animated,
                    wakes: &upward(x, y),
                    ..input(0.05, 0.0, &plane, &[], Look::Printemps)
                });
            }
            assert_eq!(scenery.cloud_pixels().count(), 0);
            assert_eq!(near_clouds(&scenery).len(), 1);
            assert_eq!(puff_count(&scenery), 0);
        }
    }

    #[test]
    fn switching_animations_off_closes_the_clouds() {
        let (mut scenery, cloud) = lone_cloud();
        let (x, y) = cloud_center(&cloud);
        shoot(&mut scenery, &upward(x, y), VIEW);
        scenery.advance(&SceneryInput {
            animated: false,
            ..input(0.05, 0.0, &[], &[], Look::Printemps)
        });
        assert_eq!(scenery.cloud_pixels().count(), 0);
        assert_eq!(near_clouds(&scenery).len(), 1);
    }

    #[test]
    fn blasts_scare_birds() {
        let bird_tops = |blast: bool| {
            let mut scenery = Scenery::new(CONFIG, Look::Automne, ParticleLevel::Normal);
            let mut steps = 0;
            while !scenery.items().any(|item| item.id == SpriteId::SkyGoose) {
                scenery.advance(&input(0.1, 0.0, &[], &[], Look::Automne));
                steps += 1;
                assert!(steps < 400);
            }
            let bird = scenery
                .items()
                .find(|item| item.id == SpriteId::SkyGoose)
                .unwrap();
            let blasts = [(bird.x + 3.5, bird.y + 12.0)];
            let blasts: &[(f32, f32)] = if blast { &blasts } else { &[] };
            scenery.advance(&input(0.1, 0.0, &[], blasts, Look::Automne));
            scenery.advance(&input(0.1, 0.0, &[], &[], Look::Automne));
            (
                bird.y,
                scenery
                    .items()
                    .find(|item| item.id == SpriteId::SkyGoose)
                    .unwrap()
                    .y,
            )
        };
        let (start, calm) = bird_tops(false);
        let (_, scared) = bird_tops(true);
        assert!((calm - start).abs() < 0.5);
        assert!(scared < start - 3.0);
    }

    #[test]
    fn particle_level_scales_the_counts() {
        let count = |look: Look, level: ParticleLevel| {
            let mut scenery = Scenery::new(CONFIG, look, level);
            scenery.place_floaters(&[(100, 300)]);
            let items: Vec<SceneryItem> = scenery.items().collect();
            let far = items.iter().filter(|item| item.layer == Layer::Far).count();
            let near = near_clouds(&scenery).len();
            let floaters = items
                .iter()
                .filter(|item| matches!(item.id, SpriteId::SkyBoat | SpriteId::SkyFloe))
                .count();
            let mut flocks = 0;
            for _ in 0..600 {
                scenery.advance(&SceneryInput {
                    level,
                    ..input(0.1, 0.0, &[], &[], look)
                });
                flocks = flocks.max(scenery.flocks.len());
            }
            (far, near, floaters, flocks)
        };
        let normal = count(Look::Ete, ParticleLevel::Normal);
        let many = count(Look::Ete, ParticleLevel::Many);
        let reduced = count(Look::Ete, ParticleLevel::Reduced);
        let none = count(Look::Ete, ParticleLevel::None);
        assert_eq!(normal, many);
        assert_eq!(normal.0, 6);
        assert_eq!(normal.1, 10);
        assert_eq!(normal.3, 2);
        assert_eq!(reduced.0, normal.0.div_ceil(2));
        assert_eq!(reduced.1, normal.1.div_ceil(2));
        assert_eq!(reduced.2, normal.2.div_ceil(2));
        assert_eq!(reduced.3, 1);
        assert_eq!(none, (0, 5, 0, 0));
    }

    #[test]
    fn frozen_without_animations() {
        let mut scenery = Scenery::new(CONFIG, Look::Ete, ParticleLevel::Normal);
        scenery.place_floaters(&[(100, 300)]);
        let frozen = |scenery: &mut Scenery| {
            scenery.advance(&SceneryInput {
                animated: false,
                ..input(
                    0.5,
                    1.0,
                    &[PlaneSpot { x: 5.0, y: 5.0 }],
                    &[(0.0, 0.0)],
                    Look::Ete,
                )
            });
        };
        frozen(&mut scenery);
        let before: Vec<SceneryItem> = scenery.items().collect();
        for _ in 0..200 {
            frozen(&mut scenery);
        }
        let after: Vec<SceneryItem> = scenery.items().collect();
        assert_eq!(before, after);
        assert!(
            after
                .iter()
                .all(|item| !matches!(item.id, SpriteId::SkyGull | SpriteId::CloudPuff))
        );
    }

    #[test]
    fn generated_maps_have_no_painted_sea() {
        for map_size in MapSize::ALL {
            for terrain in [TerrainMode::Generated, TerrainMode::Drawn] {
                let settings = GameSettings {
                    map_size,
                    terrain,
                    ..GameSettings::default()
                };
                let config = SceneryConfig::of_map(&settings, 7);
                assert_eq!(config.painted_sea, terrain == TerrainMode::Drawn);
                assert_eq!(config.world, settings.grid_size());
            }
        }
        let home = SceneryConfig::of_map(&crate::home::scene_settings(), 7);
        assert!(!home.painted_sea);
    }

    #[test]
    fn floaters_sit_on_the_open_sea() {
        let world = sea_world();
        let runs = open_sea_runs(&world, 30);
        assert_eq!(runs, vec![(10, 59)]);
        let mut scenery = Scenery::new(
            SceneryConfig {
                world: (60, 40),
                sea_level: 30,
                painted_sea: true,
                seed: 3,
            },
            Look::Ete,
            ParticleLevel::Normal,
        );
        scenery.place_floaters(&runs);
        for _ in 0..300 {
            scenery.advance(&input(0.1, 0.0, &[], &[], Look::Ete));
            for item in scenery.items().filter(|item| item.id == SpriteId::SkyBoat) {
                assert!(item.x >= 10.0 && item.x + 7.0 <= 60.0 + 0.01, "{}", item.x);
                let bottom = item.y + 6.0;
                assert!((30.0..=31.0).contains(&bottom), "{bottom}");
            }
        }
    }

    #[test]
    fn far_clouds_cover_the_visible_width_wherever_the_camera_is() {
        let mut scenery = Scenery::new(CONFIG, Look::Printemps, ParticleLevel::Normal);
        for left in [0.0, 120.0, 320.0] {
            scenery.advance(&SceneryInput {
                view: (left, 0.0, 480.0, 270.0),
                ..input(0.0, 0.0, &[], &[], Look::Printemps)
            });
            for item in scenery.items().filter(|item| item.layer == Layer::Far) {
                let layer_left = left * FAR_PARALLAX;
                assert!(item.x >= layer_left - 26.0 && item.x <= layer_left + 480.0 + 20.0);
                assert_eq!(item.alpha, FAR_ALPHA);
            }
        }
    }
}
