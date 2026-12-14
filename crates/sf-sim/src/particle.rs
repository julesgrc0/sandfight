use crate::Material;
use sf_core::Fx;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Particle {
    pub(crate) x: Fx,
    pub(crate) y: Fx,
    pub(crate) vx: Fx,
    pub(crate) vy: Fx,
    pub(crate) mat: Material,
}
