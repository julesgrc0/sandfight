use crate::particle::Particle;
use crate::{Cell, Material, MaterialKind, SimEvent, World};
use sf_core::{Fx, IRect, hash32};

pub(crate) const CHAIN_BLAST_RADIUS: i32 = 4;
const RING_WIDTH: i32 = 2;
const MAX_PARTICLES: usize = 8192;
const UNBREAKABLE: u8 = 255;
const DEBRIS_MASK: u32 = 3;
const SMOKE_SHIFT: u32 = 2;
const SMOKE_MASK: u32 = 7;
const SPEED_SHIFT: u32 = 8;
const SPEED_MIN_MILLI: u32 = 1000;
const SPEED_SPAN_MILLI: u32 = 1501;
const IGNITION_SALT: u32 = 0x9e37_79b9;
const LOOSE_SALT: u32 = 0x85eb_ca6b;
const LOOSE_REACH: i32 = 2;
const LOOSE_DEBRIS_CELLS: usize = 4;
const NEIGHBOURS: [(i32, i32); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ExplosionReport {
    pub removed: u32,
    pub debris: u32,
    pub ignited: u32,
}

struct Blast {
    cx: i32,
    cy: i32,
    radius_squared: i64,
    key: u32,
}

impl Blast {
    fn distance_squared(&self, x: i32, y: i32) -> i64 {
        let dx = i64::from(x) - i64::from(self.cx);
        let dy = i64::from(y) - i64::from(self.cy);
        dx * dx + dy * dy
    }

    fn solid_core(&self, distance_squared: i64) -> bool {
        16 * distance_squared <= 9 * self.radius_squared
    }
}

fn disc_area(cx: i32, cy: i32, radius: i32) -> IRect {
    IRect::new(
        cx.saturating_sub(radius),
        cy.saturating_sub(radius),
        cx.saturating_add(radius),
        cy.saturating_add(radius),
    )
}

impl World {
    pub fn explode(&mut self, cx: i32, cy: i32, radius: i32) -> ExplosionReport {
        let radius = radius.max(0);
        self.events.push(SimEvent::Explosion {
            x: cx,
            y: cy,
            radius,
        });
        let blast = Blast {
            cx,
            cy,
            radius_squared: i64::from(radius) * i64::from(radius),
            key: hash32(cx as u32, cy as u32, (self.seed ^ self.tick) as u32),
        };
        let mut report = ExplosionReport::default();
        let area = disc_area(cx, cy, radius).intersect(&self.bounds());
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                let distance_squared = blast.distance_squared(x, y);
                if distance_squared <= blast.radius_squared {
                    self.blast_cell(x, y, distance_squared, &blast, &mut report);
                }
            }
        }
        report.ignited = self.ignite_ring(&blast, radius);
        self.sweep_loose_debris(&blast, radius);
        report
    }

    fn is_loose_candidate(&self, x: i32, y: i32) -> bool {
        self.in_bounds(x, y) && self.material(x, y).kind() == MaterialKind::Static
    }

    fn loose_component(&self, x: i32, y: i32) -> Option<Vec<(i32, i32)>> {
        let mut cells = vec![(x, y)];
        let mut next = 0;
        while next < cells.len() {
            let (cx, cy) = cells[next];
            next += 1;
            for (dx, dy) in NEIGHBOURS {
                let neighbour = (cx + dx, cy + dy);
                if self.is_loose_candidate(neighbour.0, neighbour.1) && !cells.contains(&neighbour)
                {
                    cells.push(neighbour);
                    if cells.len() > LOOSE_DEBRIS_CELLS {
                        return None;
                    }
                }
            }
        }
        let fixed = cells.iter().any(|&(cx, cy)| {
            let mat = self.material(cx, cy);
            mat == Material::Body || mat.props().hardness == UNBREAKABLE
        });
        (!fixed).then_some(cells)
    }

    fn sweep_loose_debris(&mut self, blast: &Blast, radius: i32) {
        let area = disc_area(blast.cx, blast.cy, radius.saturating_add(LOOSE_REACH))
            .intersect(&self.bounds());
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                if !self.is_loose_candidate(x, y) {
                    continue;
                }
                if let Some(cells) = self.loose_component(x, y) {
                    for (cx, cy) in cells {
                        self.release_loose_cell(cx, cy, blast);
                    }
                }
            }
        }
    }

    fn release_loose_cell(&mut self, x: i32, y: i32, blast: &Blast) {
        let cell = self.get(x, y);
        let fate = hash32(x as u32, y as u32, blast.key ^ LOOSE_SALT);
        if self.particles.len() < MAX_PARTICLES {
            let distance_squared = blast.distance_squared(x, y);
            let particle = debris_particle(x, y, distance_squared, blast, cell, fate);
            self.particles.push(particle);
        }
        self.place(x, y, Material::Empty);
    }

    pub fn spawn_blob(&mut self, cx: i32, cy: i32, radius: i32, mat: Material) -> u32 {
        let radius = radius.max(0);
        let reach = i64::from(radius) * i64::from(radius) + i64::from(radius);
        let area = disc_area(cx, cy, radius).intersect(&self.bounds());
        let mut filled = 0;
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                let dx = i64::from(x) - i64::from(cx);
                let dy = i64::from(y) - i64::from(cy);
                let kind = self.material(x, y).kind();
                if dx * dx + dy * dy <= reach
                    && matches!(kind, MaterialKind::Empty | MaterialKind::Gas)
                {
                    self.place(x, y, mat);
                    filled += 1;
                }
            }
        }
        filled
    }

    fn blast_cell(
        &mut self,
        x: i32,
        y: i32,
        distance_squared: i64,
        blast: &Blast,
        report: &mut ExplosionReport,
    ) {
        let cell = self.get(x, y);
        let hardness = cell.mat.props().hardness;
        if cell.mat == Material::Empty || hardness == UNBREAKABLE {
            return;
        }
        let hash = hash32(x as u32, y as u32, blast.key);
        if !blast.solid_core(distance_squared) && hash % 255 < u32::from(hardness) {
            return;
        }
        report.removed += 1;
        let fate = hash32(x as u32, y as u32, hash);
        let can_fly = cell.mat.kind() != MaterialKind::Gas
            && fate & DEBRIS_MASK == 0
            && self.particles.len() < MAX_PARTICLES;
        if can_fly {
            let particle = debris_particle(x, y, distance_squared, blast, cell, fate);
            self.particles.push(particle);
            report.debris += 1;
            self.place(x, y, Material::Empty);
        } else if (fate >> SMOKE_SHIFT) & SMOKE_MASK == 0 {
            self.place(x, y, Material::Smoke);
        } else {
            self.place(x, y, Material::Empty);
        }
    }

    fn ignite_ring(&mut self, blast: &Blast, radius: i32) -> u32 {
        let reach = i64::from(radius) + i64::from(RING_WIDTH);
        let area = disc_area(blast.cx, blast.cy, radius.saturating_add(RING_WIDTH))
            .intersect(&self.bounds());
        let mut ignited = 0;
        for y in area.min_y..=area.max_y {
            for x in area.min_x..=area.max_x {
                let mat = self.material(x, y);
                let flammability = u32::from(mat.props().flammability);
                if flammability == 0 || blast.distance_squared(x, y) > reach * reach {
                    continue;
                }
                if mat == Material::Gunpowder {
                    self.queue_explosion(x, y, CHAIN_BLAST_RADIUS);
                } else if hash32(x as u32, y as u32, blast.key ^ IGNITION_SALT) % 256 < flammability
                {
                    self.place(x, y, Material::Fire);
                    ignited += 1;
                }
            }
        }
        ignited
    }
}

fn debris_particle(
    x: i32,
    y: i32,
    distance_squared: i64,
    blast: &Blast,
    cell: Cell,
    fate: u32,
) -> Particle {
    let distance = (distance_squared as u64).isqrt() as i64;
    let (dir_x, dir_y) = if distance == 0 {
        (Fx::ZERO, -Fx::ONE)
    } else {
        let dx = i64::from(x) - i64::from(blast.cx);
        let dy = i64::from(y) - i64::from(blast.cy);
        (
            Fx::from_raw(((dx << Fx::FRAC_BITS) / distance) as i32),
            Fx::from_raw(((dy << Fx::FRAC_BITS) / distance) as i32),
        )
    };
    let milli = SPEED_MIN_MILLI + (fate >> SPEED_SHIFT) % SPEED_SPAN_MILLI;
    let speed = Fx::from_ratio(milli as i32, 1000);
    Particle {
        x: Fx::from_int(x) + Fx::HALF,
        y: Fx::from_int(y) + Fx::HALF,
        vx: dir_x * speed,
        vy: dir_y * speed,
        mat: cell.mat,
    }
}
