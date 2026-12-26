use serde::{Deserialize, Serialize};

const WINDOW: usize = 16;
const SLOT_BITS: u32 = 16;
const NOWHERE: u32 = u32::MAX;
const MIXER: u64 = 0x9e37_79b9_7f4a_7c15;
const MAX_STATE: usize = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Delta<'a> {
    #[serde(borrow)]
    pieces: Vec<Piece<'a>>,
    rest: &'a [u8],
}

#[derive(Serialize, Deserialize)]
struct Piece<'a> {
    fresh: &'a [u8],
    copied: u32,
    shift: i32,
}

struct Index<'a> {
    origin: &'a [u8],
    positions: Vec<u32>,
}

impl<'a> Index<'a> {
    fn new(origin: &'a [u8]) -> Index<'a> {
        let mut positions = vec![NOWHERE; 1 << SLOT_BITS];
        for (at, window) in (0..).step_by(WINDOW).zip(origin.as_chunks().0) {
            positions[slot(window)] = at;
        }
        Index { origin, positions }
    }

    fn source(&self, rest: &[u8], expected: usize) -> Option<usize> {
        let window = rest.first_chunk()?;
        let known = self.positions[slot(window)] as usize;
        [expected, known].into_iter().find(|&from| {
            self.origin
                .get(from..)
                .is_some_and(|origin| origin.starts_with(window))
        })
    }
}

fn slot(window: &[u8; WINDOW]) -> usize {
    let value = u128::from_le_bytes(*window);
    let mixed = (value as u64).wrapping_mul(MIXER) ^ (value >> u64::BITS) as u64;
    (mixed.wrapping_mul(MIXER) >> (u64::BITS - SLOT_BITS)) as usize
}

fn shared(left: impl Iterator<Item = u8>, right: impl Iterator<Item = u8>) -> usize {
    left.zip(right)
        .take_while(|(left, right)| left == right)
        .count()
}

pub fn describe(state: &[u8], origin: &[u8]) -> Vec<u8> {
    let index = Index::new(origin);
    let mut pieces = Vec::new();
    let (mut told, mut at, mut expected) = (0, 0, 0);
    while at < state.len() {
        let Some(from) = index.source(&state[at..], expected) else {
            at += 1;
            expected += 1;
            continue;
        };
        let before = shared(
            state[told..at].iter().rev().copied(),
            origin[..from].iter().rev().copied(),
        );
        let after = shared(state[at..].iter().copied(), origin[from..].iter().copied());
        pieces.push(Piece {
            fresh: &state[told..at - before],
            copied: (before + after) as u32,
            shift: (from as i64 - expected as i64) as i32,
        });
        at += after;
        told = at;
        expected = from + after;
    }
    let rest = &state[told..];
    postcard::to_allocvec(&Delta { pieces, rest }).unwrap_or_default()
}

pub fn rebuild(delta: &[u8], origin: &[u8]) -> Option<Vec<u8>> {
    let Delta { pieces, rest } = postcard::from_bytes(delta).ok()?;
    let mut state = Vec::new();
    let mut expected = 0i64;
    for piece in pieces {
        state.extend_from_slice(piece.fresh);
        let from = expected + piece.fresh.len() as i64 + i64::from(piece.shift);
        let source = origin.get(usize::try_from(from).ok()?..)?;
        state.extend_from_slice(source.get(..piece.copied as usize)?);
        if state.len() > MAX_STATE {
            return None;
        }
        expected = from + i64::from(piece.copied);
    }
    state.extend_from_slice(rest);
    Some(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::collection::vec;
    use proptest::prelude::*;
    use sf_core::Rng;
    use sf_game::{Buttons, Game, GameSettings, MapSize, TerrainMode, TickInput, mapgen};
    use sf_net::compress;

    const WAIT_LIMIT: u32 = 6000;
    const PHASE_TICKS: u32 = 25;

    fn edited(origin: &[u8], edits: &[(prop::sample::Index, usize, Vec<u8>)]) -> Vec<u8> {
        let mut state = origin.to_vec();
        for (position, removed, inserted) in edits {
            let at = position.index(state.len() + 1);
            let end = (at + removed).min(state.len());
            state.splice(at..end, inserted.iter().copied());
        }
        state
    }

    fn noise(length: usize) -> Vec<u8> {
        let mut rng = Rng::new(3);
        (0..length).map(|_| rng.next_u32() as u8).collect()
    }

    fn handwritten(piece_count: usize, copied: u32, shift: impl Fn(usize) -> i32) -> Vec<u8> {
        let pieces = (0..piece_count)
            .map(|at| Piece {
                fresh: &[],
                copied,
                shift: shift(at),
            })
            .collect();
        postcard::to_allocvec(&Delta { pieces, rest: &[] }).unwrap()
    }

    fn play(game: &mut Game, ticks: u32) {
        let held = [
            Buttons::RIGHT,
            Buttons::FIRE,
            Buttons::LEFT | Buttons::JUMP,
            Buttons::FIRE,
        ];
        for tick in 0..ticks {
            game.step(&TickInput {
                buttons: held[(tick / PHASE_TICKS) as usize % held.len()],
                commands: Vec::new(),
            });
        }
    }

    fn assert_travels_light(game: &Game, origin: &[u8]) {
        let state = game.save();
        let delta = describe(&state, origin);
        let light = compress(&delta).len();
        let full = compress(&state).len();
        assert!(light * 10 <= full, "{light} of {full} bytes");
        assert_eq!(rebuild(&delta, origin), Some(state));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn a_state_is_rebuilt_exactly(
            origin in vec(0u8..8, 0..=5000),
            edits in vec(
                (
                    any::<prop::sample::Index>(),
                    0usize..=300,
                    vec(any::<u8>(), 0..=300),
                ),
                0..=12,
            ),
        ) {
            let state = edited(&origin, &edits);
            prop_assert_eq!(rebuild(&describe(&state, &origin), &origin), Some(state));
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn random_differences_never_panic(delta in vec(any::<u8>(), 0..=400)) {
            let origin = noise(1000);
            if let Some(state) = rebuild(&delta, &origin) {
                prop_assert!(state.len() <= MAX_STATE + 400);
            }
        }
    }

    #[test]
    fn an_unchanged_state_costs_a_few_bytes() {
        let origin = noise(100_000);
        let delta = describe(&origin, &origin);
        assert!(delta.len() <= 16, "{} bytes", delta.len());
    }

    #[test]
    fn a_cut_difference_is_refused() {
        let origin = noise(2000);
        let mut state = origin.clone();
        state.splice(500..600, [1, 2, 3]);
        state.extend_from_slice(&[4; 40]);
        let delta = describe(&state, &origin);
        assert_eq!(rebuild(&delta, &origin), Some(state));
        for length in 0..delta.len() {
            assert_eq!(rebuild(&delta[..length], &origin), None, "{length}");
        }
    }

    #[test]
    fn a_copy_outside_the_origin_is_refused() {
        let origin = noise(100);
        let one = |copied, shift| rebuild(&handwritten(1, copied, |_| shift), &origin);
        assert_eq!(one(5, 95), Some(origin[95..].to_vec()));
        assert_eq!(one(10, 95), None);
        assert_eq!(one(1, -1), None);
        assert_eq!(one(0, 101), None);
    }

    #[test]
    fn a_state_may_not_grow_without_bound() {
        let origin = vec![0; 1 << 20];
        let whole = 1 << 20;
        let delta = handwritten(65, whole, |at| if at == 0 { 0 } else { -(whole as i32) });
        assert_eq!(rebuild(&delta, &origin), None);
    }

    #[test]
    fn a_played_match_travels_light() {
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            units_per_player: 4,
            ..GameSettings::default()
        };
        let (map, buried) = mapgen::generate_scene(&settings, 2, 1);
        let mut game = Game::new(settings, 2, &map, 1).with_buried_crates(buried);
        play(&mut game, 1800);
        let early = game.clone();
        assert_eq!(early.round(), 1);
        assert_travels_light(&game, &early.map_from(game.world().seed()));
        game.forfeit(1);
        for _ in 0..WAIT_LIMIT {
            if game.round() == 2 {
                break;
            }
            game.step(&TickInput::default());
        }
        assert_eq!(game.round(), 2);
        play(&mut game, 600);
        assert_travels_light(&game, &early.map_from(game.world().seed()));
    }
}
