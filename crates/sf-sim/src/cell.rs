use crate::Material;
use sf_core::hash32;

const LIFE_JITTER_MIN_PERCENT: u32 = 75;
const LIFE_JITTER_RANGE_PERCENT: u32 = 51;

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cell {
    pub mat: Material,
    pub shade: u8,
    pub life: u8,
    pub flags: u8,
}

impl Cell {
    pub const EMPTY: Cell = Cell {
        mat: Material::Empty,
        shade: 0,
        life: 0,
        flags: 0,
    };
    pub const FLAG_MOVED: u8 = 1;
    pub const FLAG_CLOCK: u8 = 2;
    pub const FLAG_FALLING: u8 = 4;

    pub fn spawn(mat: Material, x: i32, y: i32, seed: u64) -> Cell {
        let hash = hash32(x as u32, y as u32, seed as u32 ^ mat as u32);
        let base_life = mat.props().base_life as u32;
        let jitter_percent = LIFE_JITTER_MIN_PERCENT + (hash >> 8) % LIFE_JITTER_RANGE_PERCENT;
        Cell {
            mat,
            shade: (hash & 3) as u8,
            life: (base_life * jitter_percent / 100) as u8,
            flags: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_is_four_bytes() {
        assert_eq!(std::mem::size_of::<Cell>(), 4);
    }

    #[test]
    fn spawn_is_deterministic() {
        assert_eq!(
            Cell::spawn(Material::Sand, 5, 9, 1234),
            Cell::spawn(Material::Sand, 5, 9, 1234)
        );
        for x in 0..64 {
            let sand = Cell::spawn(Material::Sand, x, 3, 99);
            assert!(sand.shade < 4);
            assert_eq!(sand.life, 0);
            assert_eq!(sand.flags, 0);
            let fire = Cell::spawn(Material::Fire, x, 3, 99);
            assert!((30..=50).contains(&fire.life));
        }
    }

    #[test]
    fn spawn_jitters_life_and_shade() {
        let lives: Vec<u8> = (0..256)
            .map(|x| Cell::spawn(Material::Steam, x, 0, 7).life)
            .collect();
        assert!(lives.iter().all(|life| (90..=150).contains(life)));
        assert!(lives.iter().any(|&life| life != lives[0]));
        let shades: Vec<u8> = (0..256)
            .map(|x| Cell::spawn(Material::Sand, x, 0, 7).shade)
            .collect();
        assert!((0..4).all(|shade| shades.contains(&shade)));
    }

    #[test]
    fn empty_cell_constants() {
        assert_eq!(Cell::EMPTY, Cell::default());
        assert_eq!(Cell::EMPTY.mat, Material::Empty);
        assert_eq!(Cell::FLAG_MOVED, 1);
        assert_eq!(Cell::FLAG_CLOCK, 2);
        assert_eq!(Cell::FLAG_FALLING, 4);
    }
}
