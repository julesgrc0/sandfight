use crate::line::line_points;
use crate::{Cell, Material, MaterialKind, World};
use sf_core::Fx;

const GRAVITY_NUMERATOR: i32 = 15;
const GRAVITY_DENOMINATOR: i32 = 100;
const DEPOSIT_SEARCH_HEIGHT: i32 = 8;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Particle {
    pub(crate) x: Fx,
    pub(crate) y: Fx,
    pub(crate) vx: Fx,
    pub(crate) vy: Fx,
    pub(crate) mat: Material,
}

impl World {
    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }

    pub(crate) fn step_particles(&mut self) {
        let flying = std::mem::take(&mut self.particles);
        let mut landing = Vec::with_capacity(flying.len());
        for particle in flying {
            if let Some(still_flying) = self.advance_particle(particle) {
                landing.push(still_flying);
            }
        }
        self.particles = landing;
    }

    fn advance_particle(&mut self, mut particle: Particle) -> Option<Particle> {
        particle.vy += Fx::from_ratio(GRAVITY_NUMERATOR, GRAVITY_DENOMINATOR);
        let next_x = particle.x + particle.vx;
        let next_y = particle.y + particle.vy;
        let start = (particle.x.floor(), particle.y.floor());
        let mut last_free = (!self.particle_blocked(start.0, start.1)).then_some(start);
        for (x, y) in line_points(start.0, start.1, next_x.floor(), next_y.floor()).skip(1) {
            if self.particle_blocked(x, y) {
                self.deposit(particle.mat, last_free, start);
                return None;
            }
            last_free = Some((x, y));
        }
        particle.x = next_x;
        particle.y = next_y;
        Some(particle)
    }

    fn particle_blocked(&self, x: i32, y: i32) -> bool {
        let above_world = y < 0 && (0..self.width()).contains(&x);
        !above_world
            && (self.is_blocking(x, y) || self.material(x, y).kind() == MaterialKind::Liquid)
    }

    fn deposit(&mut self, mat: Material, last_free: Option<(i32, i32)>, start: (i32, i32)) {
        if let Some((x, y)) = last_free {
            self.settle_debris(x, y, mat);
            return;
        }
        let spot = (1..=DEPOSIT_SEARCH_HEIGHT)
            .map(|lift| (start.0, start.1 - lift))
            .find(|&(x, y)| self.in_bounds(x, y) && self.get(x, y) == Cell::EMPTY);
        if let Some((x, y)) = spot {
            self.settle_debris(x, y, mat);
        }
    }

    fn settle_debris(&mut self, x: i32, y: i32, mat: Material) {
        let mut cell = Cell::spawn(mat, x, y, self.seed);
        if mat.kind() == MaterialKind::Static {
            cell.flags |= Cell::FLAG_FALLING;
        }
        self.set(x, y, cell);
    }
}
