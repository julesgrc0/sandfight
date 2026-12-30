use std::collections::BTreeSet;

use sf_assets::{Catalog, Pixel, SpriteId, palette_key};

const REDRAWN: [&str; 32] = [
    "rocket",
    "rifle",
    "machine_gun",
    "grenade",
    "frag_grenade",
    "dynamite",
    "homing_missile",
    "xray",
    "drill",
    "bat",
    "fist",
    "grapple",
    "airstrike",
    "blessed_grenade",
    "mine",
    "atomic_bomb",
    "banana",
    "sheep",
    "radio",
    "missile",
    "shard",
    "sand_bomb",
    "water_bomb",
    "lava_cocktail",
    "acid_flask",
    "napalm",
    "rock_wall",
    "teleporter",
    "time_pill",
    "clone",
    "bubble",
    "girder",
];
const KINDS: [&str; 4] = ["weapon", "card", "held", "proj"];
const MAX_COLORS: usize = 10;
const MIN_OUTLINE_PERCENT: usize = 85;
const DETACHED_KEYS: [char; 5] = ['y', 'z', 'l', 'u', 'w'];
const UNOUTLINED_KEYS: [char; 9] = ['y', 'z', 'l', 'u', 'v', 'x', 'w', 'B', 'C'];

fn redrawn_sprites() -> Vec<SpriteId> {
    let found: Vec<SpriteId> = SpriteId::ALL
        .into_iter()
        .filter(|id| {
            REDRAWN.iter().any(|weapon| {
                KINDS.iter().any(|kind| {
                    let base = format!("{kind}_{weapon}");
                    id.name() == base || id.name().starts_with(&format!("{base}_"))
                })
            })
        })
        .collect();
    assert!(found.len() >= 3 * REDRAWN.len());
    found
}

type Keys = Vec<Vec<Option<char>>>;

fn frames(catalog: &Catalog, id: SpriteId) -> Vec<Keys> {
    let sprite = catalog.sprite(id);
    sprite
        .frames
        .iter()
        .map(|frame| {
            frame
                .chunks(sprite.width as usize)
                .map(|row| {
                    row.iter()
                        .map(|pixel| match pixel {
                            Pixel::Color(color) => palette_key(*color),
                            _ => None,
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
}

fn at(keys: &Keys, x: isize, y: isize) -> Option<char> {
    let row = keys.get(usize::try_from(y).ok()?)?;
    *row.get(usize::try_from(x).ok()?)?
}

fn opaque(keys: &Keys) -> impl Iterator<Item = (isize, isize, char)> + '_ {
    keys.iter().enumerate().flat_map(|(y, row)| {
        row.iter()
            .enumerate()
            .filter_map(move |(x, key)| key.map(|key| (x as isize, y as isize, key)))
    })
}

#[test]
fn weapon_sprites_share_one_style() {
    let catalog = Catalog::load();
    let mut faults = Vec::new();
    for id in redrawn_sprites() {
        let mut colors = BTreeSet::new();
        for (index, keys) in frames(&catalog, id).iter().enumerate() {
            let name = id.name();
            let mut border = 0;
            let mut outlined = 0;
            for (x, y, key) in opaque(keys) {
                colors.insert(key);
                let neighbours = (-1..=1)
                    .flat_map(|dx| (-1..=1).map(move |dy| (dx, dy)))
                    .filter(|&offset| offset != (0, 0))
                    .filter(|&(dx, dy)| at(keys, x + dx, y + dy).is_some())
                    .count();
                if neighbours == 0 && !DETACHED_KEYS.contains(&key) {
                    faults.push(format!("{name} {index}: lone {key} at {x} {y}"));
                }
                let exposed = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .into_iter()
                    .any(|(dx, dy)| at(keys, x + dx, y + dy).is_none());
                if exposed && !UNOUTLINED_KEYS.contains(&key) {
                    border += 1;
                    outlined += usize::from(key == 'k');
                }
            }
            if outlined * 100 < border * MIN_OUTLINE_PERCENT {
                faults.push(format!("{name} {index}: outline {outlined}/{border}"));
            }
        }
        if colors.len() > MAX_COLORS {
            faults.push(format!("{}: {} colors {colors:?}", id.name(), colors.len()));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
