use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};

use anyhow::{Context, Result, bail, ensure};

const HEADER: &[u8] = b"\0asm\x01\0\0\0";
const CUSTOM_SECTION: u8 = 0;
const IMPORT_SECTION: u8 = 2;
const CODE_SECTION: u8 = 10;
const FUNCTION_NAMES: u8 = 1;
const GRAM: usize = 4;
const CASES: usize = 256;
const WINDOW_BYTES: usize = 32_768;
const SIZE_GAP_PENALTY: i32 = 2;

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn is_done(&self) -> bool {
        self.at == self.bytes.len()
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let taken = self
            .at
            .checked_add(length)
            .and_then(|end| self.bytes.get(self.at..end))
            .context("module wasm tronqué")?;
        self.at += length;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn number(&mut self) -> Result<u32> {
        let mut value = 0;
        for shift in (0..u32::BITS).step_by(7) {
            let byte = self.byte()?;
            value |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        bail!("nombre wasm trop long")
    }

    fn name(&mut self) -> Result<&'a [u8]> {
        let length = self.number()?;
        self.take(length as usize)
    }

    fn limits(&mut self) -> Result<()> {
        let flags = self.number()?;
        self.number()?;
        if flags & 1 != 0 {
            self.number()?;
        }
        Ok(())
    }
}

struct Module<'a> {
    imported_functions: u32,
    bodies: Vec<&'a [u8]>,
}

fn imported_functions(section: &[u8]) -> Result<u32> {
    let mut reader = Reader::new(section);
    let mut functions = 0;
    for _ in 0..reader.number()? {
        reader.name()?;
        reader.name()?;
        match reader.byte()? {
            0 => {
                reader.number()?;
                functions += 1;
            }
            1 => {
                reader.byte()?;
                reader.limits()?;
            }
            2 => reader.limits()?,
            3 => {
                reader.take(2)?;
            }
            4 => {
                reader.byte()?;
                reader.number()?;
            }
            kind => bail!("import wasm de genre inconnu : {kind}"),
        }
    }
    Ok(functions)
}

fn bodies(section: &[u8]) -> Result<Vec<&[u8]>> {
    let mut reader = Reader::new(section);
    (0..reader.number()?).map(|_| reader.name()).collect()
}

fn parse(wasm: &[u8]) -> Result<Module<'_>> {
    let mut reader = Reader::new(wasm);
    ensure!(
        reader.take(HEADER.len())? == HEADER,
        "ce fichier n'est pas un module wasm"
    );
    let mut module = Module {
        imported_functions: 0,
        bodies: Vec::new(),
    };
    while !reader.is_done() {
        let id = reader.byte()?;
        let section = reader.name()?;
        match id {
            IMPORT_SECTION => module.imported_functions = imported_functions(section)?,
            CODE_SECTION => module.bodies = bodies(section)?,
            _ => {}
        }
    }
    Ok(module)
}

type Signature = [u32; CASES];

fn gram_hash(gram: &[u8]) -> u32 {
    gram.iter().fold(0x811c_9dc5, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

fn signature(body: &[u8]) -> Signature {
    let mut smallest = [u32::MAX; CASES];
    for gram in body.windows(GRAM) {
        let hash = gram_hash(gram);
        for (case, kept) in (0u32..).zip(smallest.iter_mut()) {
            let mixed = (hash ^ case.wrapping_mul(0x9e37_79b1)).wrapping_mul(0x85eb_ca6b);
            *kept = (*kept).min(mixed);
        }
    }
    smallest
}

struct Likeness {
    numbers: Vec<Signature>,
    magnitudes: Vec<i32>,
    in_window: Vec<u32>,
}

impl Likeness {
    fn new(bodies: &[&[u8]]) -> Self {
        let mut known = HashMap::new();
        let numbers = bodies
            .iter()
            .map(|body| {
                let mut signature = signature(body);
                for (case, value) in signature.iter_mut().enumerate() {
                    let next = known.len() as u32;
                    *value = *known.entry((case, *value)).or_insert(next);
                }
                signature
            })
            .collect();
        let magnitudes = bodies
            .iter()
            .map(|body| (usize::BITS - body.len().leading_zeros()) as i32)
            .collect();
        Self {
            numbers,
            magnitudes,
            in_window: vec![0; known.len()],
        }
    }

    fn enter(&mut self, function: usize) {
        for number in self.numbers[function] {
            self.in_window[number as usize] += 1;
        }
    }

    fn leave(&mut self, function: usize) {
        for number in self.numbers[function] {
            self.in_window[number as usize] -= 1;
        }
    }

    fn score(&self, candidate: usize, last: usize) -> i32 {
        let mut score = 0;
        for (number, previous) in self.numbers[candidate].iter().zip(&self.numbers[last]) {
            score += 2 * i32::from(self.in_window[*number as usize] != 0);
            score += i32::from(number == previous);
        }
        score - SIZE_GAP_PENALTY * (self.magnitudes[candidate] - self.magnitudes[last]).abs()
    }
}

pub fn order(wasm: &[u8]) -> Result<Vec<u32>> {
    let bodies = parse(wasm)?.bodies;
    let mut likeness = Likeness::new(&bodies);
    let mut remaining: Vec<usize> = (0..bodies.len()).collect();
    let mut window = VecDeque::new();
    let mut held = 0;
    let mut placed = Vec::with_capacity(bodies.len());
    let mut next = 0;
    while !remaining.is_empty() {
        let function = remaining.remove(next);
        placed.push(function as u32);
        window.push_back(function);
        held += bodies[function].len();
        likeness.enter(function);
        while held > WINDOW_BYTES
            && window.len() > 1
            && let Some(oldest) = window.pop_front()
        {
            held -= bodies[oldest].len();
            likeness.leave(oldest);
        }
        next = remaining
            .iter()
            .enumerate()
            .max_by_key(|(position, candidate)| {
                (likeness.score(**candidate, function), Reverse(*position))
            })
            .map_or(0, |(position, _)| position);
    }
    Ok(placed)
}

fn push_number(mut value: u32, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn push_sized(content: &[u8], out: &mut Vec<u8>) {
    push_number(content.len() as u32, out);
    out.extend_from_slice(content);
}

pub fn with_ranks(wasm: &[u8], order: &[u32]) -> Result<Vec<u8>> {
    let module = parse(wasm)?;
    let mut ranks = vec![None; module.bodies.len()];
    for (rank, function) in order.iter().enumerate() {
        let slot = ranks
            .get_mut(*function as usize)
            .context("ordre : fonction inconnue")?;
        ensure!(
            slot.replace(rank).is_none(),
            "ordre : fonction {function} placée deux fois"
        );
    }
    let mut names = Vec::new();
    push_number(ranks.len() as u32, &mut names);
    for (index, rank) in (module.imported_functions..).zip(ranks) {
        let rank = rank.context("ordre : fonction oubliée")?;
        push_number(index, &mut names);
        push_sized(format!("{rank:05}").as_bytes(), &mut names);
    }
    let mut content = Vec::new();
    push_sized(b"name", &mut content);
    content.push(FUNCTION_NAMES);
    push_sized(&names, &mut content);
    let mut ranked = wasm.to_vec();
    ranked.push(CUSTOM_SECTION);
    push_sized(&content, &mut ranked);
    Ok(ranked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(id: u8, payload: &[u8], wasm: &mut Vec<u8>) {
        wasm.push(id);
        push_sized(payload, wasm);
    }

    fn module(imports: &[&[u8]], bodies: &[Vec<u8>]) -> Vec<u8> {
        let mut wasm = HEADER.to_vec();
        let mut listed = Vec::new();
        push_number(imports.len() as u32, &mut listed);
        for description in imports {
            listed.extend_from_slice(&[1, b'e', 1, b'f']);
            listed.extend_from_slice(description);
        }
        section(IMPORT_SECTION, &listed, &mut wasm);
        let mut code = Vec::new();
        push_number(bodies.len() as u32, &mut code);
        for body in bodies {
            push_sized(body, &mut code);
        }
        section(CODE_SECTION, &code, &mut wasm);
        wasm
    }

    fn noise(seed: u32, length: usize) -> Vec<u8> {
        let mut state = seed;
        (0..length)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state >> 24) as u8
            })
            .collect()
    }

    fn families() -> Vec<Vec<u8>> {
        (0..24)
            .map(|index| {
                let mut body = noise(0x1234_5678 + (index % 4) as u32 * 977, 200);
                body[100] = index as u8;
                body
            })
            .collect()
    }

    fn read_names(wasm: &[u8]) -> Vec<(u32, String)> {
        let mut reader = Reader::new(&wasm[HEADER.len()..]);
        let mut names = Vec::new();
        while !reader.is_done() {
            let id = reader.byte().unwrap();
            let size = reader.number().unwrap();
            let mut content = Reader::new(reader.take(size as usize).unwrap());
            if id != CUSTOM_SECTION || content.name().unwrap() != b"name" {
                continue;
            }
            assert_eq!(content.byte().unwrap(), FUNCTION_NAMES);
            content.number().unwrap();
            for _ in 0..content.number().unwrap() {
                let index = content.number().unwrap();
                let name = content.name().unwrap();
                names.push((index, String::from_utf8(name.to_vec()).unwrap()));
            }
        }
        names
    }

    #[test]
    fn the_order_keeps_every_function_once() {
        let mut bodies = families();
        bodies.push(vec![0x0b]);
        bodies.push(vec![0, 0x0b]);
        let mut ordered = order(&module(&[], &bodies)).unwrap();
        ordered.sort_unstable();
        assert_eq!(ordered, (0..26).collect::<Vec<u32>>());
        assert_eq!(order(&module(&[], &[])).unwrap(), Vec::<u32>::new());
    }

    #[test]
    fn the_same_module_gives_the_same_order() {
        let wasm = module(&[], &families());
        assert_eq!(order(&wasm).unwrap(), order(&wasm).unwrap());
    }

    #[test]
    fn look_alikes_end_up_side_by_side() {
        let ordered = order(&module(&[], &families())).unwrap();
        let mut seen: Vec<u32> = ordered.iter().map(|index| index % 4).collect();
        seen.dedup();
        seen.sort_unstable();
        assert_eq!(seen, [0, 1, 2, 3], "{ordered:?}");
    }

    #[test]
    fn the_ranks_follow_the_imports() {
        let function: &[u8] = &[0, 0];
        let table: &[u8] = &[1, 0x70, 1, 1, 2];
        let memory: &[u8] = &[2, 0, 1];
        let global: &[u8] = &[3, 0x7f, 0];
        let wasm = module(
            &[function, table, memory, function, global],
            &[vec![0x0b], vec![0x0b], vec![0x0b]],
        );
        let ranked = with_ranks(&wasm, &[2, 0, 1]).unwrap();
        assert_eq!(&ranked[..wasm.len()], &wasm[..]);
        assert_eq!(
            read_names(&ranked),
            [
                (2, "00001".to_string()),
                (3, "00002".to_string()),
                (4, "00000".to_string()),
            ]
        );
        assert!(with_ranks(&wasm, &[0, 0, 1]).is_err());
        assert!(with_ranks(&wasm, &[0, 1]).is_err());
    }

    #[test]
    fn a_truncated_module_is_refused() {
        let wasm = module(&[], &families());
        for length in [0, 4, wasm.len() / 2, wasm.len() - 1] {
            assert!(order(&wasm[..length]).is_err(), "{length}");
            assert!(with_ranks(&wasm[..length], &[]).is_err(), "{length}");
        }
    }
}
