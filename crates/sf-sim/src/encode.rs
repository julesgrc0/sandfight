use crate::particle::Particle;
use crate::{Cell, Material, SimEvent, World};
use sf_core::{Fx, IRect};

const FORMAT_VERSION: u8 = 1;
const MAX_DIMENSION: i32 = 4096;
const VARINT_PAYLOAD_BITS: u32 = 7;
const VARINT_CONTINUE: u8 = 0x80;
const VARINT_MAX_SHIFT: u32 = 28;
const VARINT_LAST_BYTE_OVERFLOW: u8 = 0x70;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("truncated data")]
    Truncated,
    #[error("invalid material {0}")]
    InvalidMaterial(u8),
    #[error("size mismatch")]
    SizeMismatch,
    #[error("unsupported version {0}")]
    BadVersion(u8),
}

struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Reader<'a> {
        Reader { data, position: 0 }
    }

    fn byte(&mut self) -> Result<u8, DecodeError> {
        let byte = *self.data.get(self.position).ok_or(DecodeError::Truncated)?;
        self.position += 1;
        Ok(byte)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let end = self.position + N;
        let bytes = self
            .data
            .get(self.position..end)
            .ok_or(DecodeError::Truncated)?;
        self.position = end;
        Ok(bytes.try_into().expect("slice length equals N"))
    }

    fn i32(&mut self) -> Result<i32, DecodeError> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn varint(&mut self) -> Result<u32, DecodeError> {
        let mut value = 0u32;
        let mut shift = 0;
        loop {
            let byte = self.byte()?;
            let payload = byte & !VARINT_CONTINUE;
            if shift == VARINT_MAX_SHIFT
                && byte & (VARINT_CONTINUE | VARINT_LAST_BYTE_OVERFLOW) != 0
            {
                return Err(DecodeError::SizeMismatch);
            }
            value |= u32::from(payload) << shift;
            if byte & VARINT_CONTINUE == 0 {
                return Ok(value);
            }
            shift += VARINT_PAYLOAD_BITS;
        }
    }

    fn material(&mut self) -> Result<Material, DecodeError> {
        let byte = self.byte()?;
        Material::from_u8(byte).ok_or(DecodeError::InvalidMaterial(byte))
    }

    fn version(&mut self) -> Result<(), DecodeError> {
        match self.byte()? {
            FORMAT_VERSION => Ok(()),
            other => Err(DecodeError::BadVersion(other)),
        }
    }

    fn finished(&self) -> bool {
        self.position == self.data.len()
    }
}

fn write_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= u32::from(VARINT_CONTINUE) {
        out.push((value & 0x7f) as u8 | VARINT_CONTINUE);
        value >>= VARINT_PAYLOAD_BITS;
    }
    out.push(value as u8);
}

fn write_runs<T: Copy + PartialEq>(
    out: &mut Vec<u8>,
    items: impl Iterator<Item = T>,
    write_item: impl Fn(&mut Vec<u8>, T),
) {
    let mut run: Option<(T, u32)> = None;
    for item in items {
        run = match run {
            Some((current, length)) if current == item => Some((current, length + 1)),
            Some((current, length)) => {
                write_varint(out, length);
                write_item(out, current);
                Some((item, 1))
            }
            None => Some((item, 1)),
        };
    }
    if let Some((current, length)) = run {
        write_varint(out, length);
        write_item(out, current);
    }
}

fn read_runs<T: Copy>(
    reader: &mut Reader,
    total: usize,
    mut read_item: impl FnMut(&mut Reader) -> Result<T, DecodeError>,
) -> Result<Vec<T>, DecodeError> {
    let mut items = Vec::new();
    while items.len() < total {
        let length = reader.varint()? as usize;
        let item = read_item(reader)?;
        if length == 0 || length > total - items.len() {
            return Err(DecodeError::SizeMismatch);
        }
        items.extend(std::iter::repeat_n(item, length));
    }
    Ok(items)
}

fn read_cell(reader: &mut Reader) -> Result<Cell, DecodeError> {
    let mat = reader.material()?;
    let [shade, life, flags] = reader.array()?;
    Ok(Cell {
        mat,
        shade,
        life,
        flags,
    })
}

fn write_cell(out: &mut Vec<u8>, cell: Cell) {
    out.extend_from_slice(&[cell.mat as u8, cell.shade, cell.life, cell.flags]);
}

fn read_particle(reader: &mut Reader) -> Result<Particle, DecodeError> {
    Ok(Particle {
        x: Fx::from_raw(reader.i32()?),
        y: Fx::from_raw(reader.i32()?),
        vx: Fx::from_raw(reader.i32()?),
        vy: Fx::from_raw(reader.i32()?),
        mat: reader.material()?,
    })
}

fn write_particle(out: &mut Vec<u8>, particle: &Particle) {
    for fixed in [particle.x, particle.y, particle.vx, particle.vy] {
        out.extend_from_slice(&fixed.raw().to_le_bytes());
    }
    out.push(particle.mat as u8);
}

fn read_explosion(reader: &mut Reader) -> Result<SimEvent, DecodeError> {
    Ok(SimEvent::Explosion {
        x: reader.i32()?,
        y: reader.i32()?,
        radius: reader.i32()?,
    })
}

fn rect_cells(rect: IRect) -> usize {
    rect.area() as usize
}

impl World {
    pub fn encode_materials(&self, rect: IRect) -> Vec<u8> {
        let rect = rect.intersect(&self.bounds());
        let mut out = vec![FORMAT_VERSION];
        let materials = rows_of(rect).map(|(x, y)| self.material(x, y));
        write_runs(&mut out, materials, |out, mat| out.push(mat as u8));
        out
    }

    pub fn decode_materials(&mut self, rect: IRect, data: &[u8]) -> Result<(), DecodeError> {
        let rect = rect.intersect(&self.bounds());
        let mut reader = Reader::new(data);
        reader.version()?;
        let materials = read_runs(&mut reader, rect_cells(rect), |reader| reader.material())?;
        if !reader.finished() {
            return Err(DecodeError::SizeMismatch);
        }
        for ((x, y), mat) in rows_of(rect).zip(materials) {
            self.place(x, y, mat);
        }
        self.wake_rect(rect);
        Ok(())
    }

    pub fn snapshot(&self) -> Vec<u8> {
        let mut out = vec![FORMAT_VERSION];
        out.extend_from_slice(&self.width().to_le_bytes());
        out.extend_from_slice(&self.height().to_le_bytes());
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        write_runs(&mut out, self.cells.iter().copied(), write_cell);
        write_varint(&mut out, self.particles.len() as u32);
        for particle in &self.particles {
            write_particle(&mut out, particle);
        }
        write_varint(&mut out, self.pending_explosions.len() as u32);
        for &SimEvent::Explosion { x, y, radius } in &self.pending_explosions {
            for value in [x, y, radius] {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    pub fn from_snapshot(data: &[u8]) -> Result<World, DecodeError> {
        let mut reader = Reader::new(data);
        reader.version()?;
        let width = reader.i32()?;
        let height = reader.i32()?;
        if !(1..=MAX_DIMENSION).contains(&width) || !(1..=MAX_DIMENSION).contains(&height) {
            return Err(DecodeError::SizeMismatch);
        }
        let seed = reader.u64()?;
        let tick = reader.u64()?;
        let mut world = World::new(width, height, seed);
        world.tick = tick;
        world.cells = read_runs(&mut reader, world.cells.len(), read_cell)?;
        for _ in 0..reader.varint()? {
            world.particles.push(read_particle(&mut reader)?);
        }
        for _ in 0..reader.varint()? {
            world
                .pending_explosions
                .push_back(read_explosion(&mut reader)?);
        }
        if !reader.finished() {
            return Err(DecodeError::SizeMismatch);
        }
        world.bodies = body_cells(&world);
        world.wake_all();
        Ok(world)
    }
}

fn body_cells(world: &World) -> Vec<(i32, i32)> {
    rows_of(world.bounds())
        .filter(|&(x, y)| world.material(x, y) == Material::Body)
        .collect()
}

fn rows_of(rect: IRect) -> impl Iterator<Item = (i32, i32)> {
    (rect.min_y..=rect.max_y).flat_map(move |y| (rect.min_x..=rect.max_x).map(move |x| (x, y)))
}
