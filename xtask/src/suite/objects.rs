use std::cmp::Reverse;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use object::elf;
use object::read::archive::ArchiveFile;
use object::read::elf::ElfFile64;
use object::{
    Endianness, Object, ObjectSection, ObjectSymbol, RelocationFlags, RelocationTarget,
    SectionFlags, SectionIndex, SymbolKind,
};

pub const FILES: u16 = 1;
pub const RANDOM: u16 = 2;
pub const THREADS: u16 = 4;
pub const TIME: u16 = 8;
pub const OUTSIDE: u16 = 16;
pub const REGRESSIONS: u16 = 32;

const PATHS_THAT_TOUCH_DISK: [&str; 9] = [
    "6exists",
    "7is_file",
    "6is_dir",
    "8metadata",
    "8read_dir",
    "12canonicalize",
    "9read_link",
    "10try_exists",
    "10is_symlink",
];

const FOREIGN_FILE_CALLS: [&str; 20] = [
    "open",
    "open64",
    "fopen",
    "fopen64",
    "stat",
    "stat64",
    "LoadFileData",
    "LoadFileText",
    "LoadImage",
    "LoadTexture",
    "LoadSound",
    "LoadWave",
    "LoadFont",
    "LoadFontEx",
    "LoadMusicStream",
    "LoadShader",
    "FileExists",
    "DirectoryExists",
    "SaveFileData",
    "SaveFileText",
];

const LOCATION_BYTES: usize = 24;
const LOCATION_WITHOUT_LINE_AND_COLUMN: usize = 16;
const LONGEST_TEXT: usize = 4096;
const DESCRIPTOR_BYTES: std::ops::RangeInclusive<usize> = 100..=400;
const EXCEPTION_TABLES: &str = ".gcc_except_table";

pub struct Unit {
    pub nodes: Vec<Node>,
    pub definitions: Vec<(u64, u32)>,
    pub starters: Vec<u32>,
}

pub struct Node {
    pub name: Option<u64>,
    pub base: u64,
    pub links: Vec<Link>,
    pub descriptor: Option<Descriptor>,
}

pub struct Link {
    pub place: u64,
    pub kind: u32,
    pub addend: i64,
    pub to: To,
}

pub enum To {
    Here(u32),
    Named { name: u64, touches: u16 },
    Text(u64),
    Nothing,
}

pub struct Descriptor {
    pub seed: u64,
    pub bytes: Vec<u8>,
    pub texts: Vec<String>,
}

struct Symbol<'a> {
    section: Option<usize>,
    value: u64,
    name: &'a str,
    global: bool,
    whole: bool,
}

struct Section<'a> {
    index: usize,
    node: u32,
    name: &'a str,
    flags: u64,
    size: u64,
    align: u64,
    bytes: &'a [u8],
    merge: usize,
}

struct Sections<'a> {
    ordered: Vec<Section<'a>>,
    nodes: HashMap<usize, u32>,
}

struct Relocated {
    links: Vec<Link>,
    texts: Vec<String>,
    location: bool,
}

pub fn hash_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn stable_name(name: &str) -> &str {
    name.split_once(".llvm.").map_or(name, |(stable, _)| stable)
}

fn touches(name: &str) -> u16 {
    let has = |parts: &[&str]| parts.iter().any(|part| name.contains(part));
    let files = has(&["_3std2fs", "_3std3sys2fs", "_3std2os4unix2fs"])
        || has(&["_3std4path"]) && has(&PATHS_THAT_TOUCH_DISK)
        || has(&["_6raylib"]) && has(&["load_", "export_"])
        || FOREIGN_FILE_CALLS.contains(&name);
    let random = has(&[
        "_3std4hash6random",
        "hashmap_random",
        "_9getrandom",
        "_4rand",
    ]);
    let threads = has(&["15spawn_unchecked", "6scoped", "_3std3sys6thread"]);
    let time = has(&["_3std4time"]);
    let outside = has(&[
        "_3std3net",
        "_3std7process",
        "_3std3env",
        "_3std3sys3env",
        "_3std3sys7process",
        "_5tokio",
        "_6webrtc",
        "_3rtc",
    ]);
    let regressions = has(&["_8proptest"]);
    [
        (files, FILES),
        (random, RANDOM),
        (threads, THREADS),
        (time, TIME),
        (outside, OUTSIDE),
        (regressions, REGRESSIONS),
    ]
    .into_iter()
    .filter(|(found, _)| *found)
    .fold(0, |all, (_, bit)| all | bit)
}

fn called_by_name(name: &str) -> bool {
    let mangled = name.starts_with("_R") || name.starts_with("_ZN");
    let inert = name == "main"
        || name.starts_with("anon.")
        || name.starts_with("DW.ref.")
        || name.starts_with("__rustc_debug_gdb_scripts_section");
    !mangled && !inert || name.contains("__rg_")
}

fn runs_by_itself(section: &str) -> bool {
    let initializer = [
        ".init_array",
        ".ctors",
        ".preinit_array",
        ".fini_array",
        ".dtors",
    ]
    .iter()
    .any(|prefix| section.starts_with(prefix));
    initializer || !section.starts_with('.')
}

pub fn library(data: &[u8]) -> Option<Vec<Unit>> {
    let archive = ArchiveFile::parse(data).ok()?;
    let mut units = Vec::new();
    for member in archive.members() {
        let member = member.ok()?;
        if member.name().ends_with(b".o") {
            units.push(object(member.data(data).ok()?)?);
        }
    }
    Some(units)
}

pub fn object(data: &[u8]) -> Option<Unit> {
    let aligned = data.to_vec();
    let file = ElfFile64::<Endianness>::parse(aligned.as_slice()).ok()?;
    let symbols = symbols(&file);
    let sections = sections(&file)?;
    let (names, definitions, exported) = names(&symbols, &sections);
    let mut starters: Vec<u32> = sections
        .ordered
        .iter()
        .filter(|section| runs_by_itself(section.name))
        .map(|section| section.node)
        .chain(exported)
        .collect();
    starters.sort_unstable();
    starters.dedup();
    let mut nodes = Vec::with_capacity(sections.ordered.len());
    for section in &sections.ordered {
        let relocated = relocations(&file, section, &symbols, &sections)?;
        let named = names.get(&section.index).map(|(name, _)| stable_name(name));
        nodes.push(node(section, relocated, named));
    }
    attach_exception_tables(&sections, &mut nodes);
    Some(Unit {
        nodes,
        definitions,
        starters,
    })
}

fn symbols<'a>(file: &ElfFile64<'a, Endianness>) -> HashMap<usize, Symbol<'a>> {
    file.symbols()
        .map(|symbol| {
            let found = Symbol {
                section: symbol.section_index().map(|index| index.0),
                value: symbol.address(),
                name: symbol.name().unwrap_or_default(),
                global: symbol.is_global(),
                whole: symbol.kind() == SymbolKind::Section,
            };
            (symbol.index().0, found)
        })
        .collect()
}

fn sections<'a>(file: &ElfFile64<'a, Endianness>) -> Option<Sections<'a>> {
    let mut ordered = Vec::new();
    let mut nodes = HashMap::new();
    for section in file.sections() {
        let SectionFlags::Elf { sh_flags } = section.flags() else {
            return None;
        };
        let name = section.name().ok()?;
        let allocated = sh_flags & u64::from(elf::SHF_ALLOC) != 0;
        if !allocated || name == ".eh_frame" || name.starts_with(".note") {
            continue;
        }
        let merge = if sh_flags & u64::from(elf::SHF_MERGE) != 0 {
            let entry = section.elf_section_header().sh_entsize.get(file.endian());
            usize::try_from(entry.max(1)).ok()?
        } else {
            0
        };
        let node = u32::try_from(ordered.len()).ok()?;
        nodes.insert(section.index().0, node);
        ordered.push(Section {
            index: section.index().0,
            node,
            name,
            flags: sh_flags,
            size: section.size(),
            align: section.align(),
            bytes: section.data().ok()?,
            merge,
        });
    }
    Some(Sections { ordered, nodes })
}

type Names<'a> = HashMap<usize, (&'a str, bool)>;

fn names<'a>(
    symbols: &HashMap<usize, Symbol<'a>>,
    sections: &Sections,
) -> (Names<'a>, Vec<(u64, u32)>, Vec<u32>) {
    let mut names: Names = HashMap::new();
    let mut definitions = Vec::new();
    let mut exported = Vec::new();
    for symbol in symbols.values() {
        let Some(index) = symbol.section else {
            continue;
        };
        if symbol.whole || symbol.name.is_empty() {
            continue;
        }
        if let Some(&node) = sections.nodes.get(&index)
            && symbol.global
        {
            definitions.push((hash_of(stable_name(symbol.name)), node));
            if called_by_name(symbol.name) {
                exported.push(node);
            }
        }
        if symbol.name.starts_with(".L") {
            continue;
        }
        let entry = names.entry(index).or_insert((symbol.name, symbol.global));
        if (symbol.global, Reverse(symbol.name)) > (entry.1, Reverse(entry.0)) {
            *entry = (symbol.name, symbol.global);
        }
    }
    definitions.sort_unstable();
    (names, definitions, exported)
}

fn relocations(
    file: &ElfFile64<Endianness>,
    section: &Section,
    symbols: &HashMap<usize, Symbol>,
    sections: &Sections,
) -> Option<Relocated> {
    let mut found = Relocated {
        links: Vec::new(),
        texts: Vec::new(),
        location: false,
    };
    let relocated = file.section_by_index(SectionIndex(section.index)).ok()?;
    for (place, relocation) in relocated.relocations() {
        let RelocationFlags::Elf { r_type: kind } = relocation.flags() else {
            return None;
        };
        let addend = relocation.addend();
        let link = |addend, to| Link {
            place,
            kind,
            addend,
            to,
        };
        let RelocationTarget::Symbol(index) = relocation.target() else {
            found.links.push(link(addend, To::Nothing));
            continue;
        };
        let symbol = symbols.get(&index.0)?;
        let Some(home) = symbol.section else {
            let outside = stable_name(symbol.name);
            let named = To::Named {
                name: hash_of(outside),
                touches: touches(outside),
            };
            found.links.push(link(addend, named));
            continue;
        };
        let Some(&node) = sections.nodes.get(&home) else {
            found.links.push(link(addend, To::Nothing));
            continue;
        };
        let target = &sections.ordered[node as usize];
        let absolute = kind == elf::R_X86_64_64 || kind == elf::R_AARCH64_ABS64;
        let start = if absolute {
            usize::try_from(symbol.value as i64 + addend).ok()
        } else if symbol.whole {
            None
        } else {
            usize::try_from(symbol.value).ok()
        };
        if absolute
            && let Some(text) = start.and_then(|start| text_at(section, place, target, start))
        {
            found.location |= place == 0 && text.ends_with(".rs");
            found.texts.push(text.to_string());
        }
        found
            .links
            .push(match start.and_then(|start| piece(target, start)) {
                Some(piece) => link(if absolute { 0 } else { addend }, To::Text(hash_of(piece))),
                None => link(addend + symbol.value as i64, To::Here(node)),
            });
    }
    found.links.sort_by_key(|link| link.place);
    Some(found)
}

fn text_at<'a>(
    section: &Section,
    place: u64,
    target: &Section<'a>,
    start: usize,
) -> Option<&'a str> {
    let after = usize::try_from(place).ok()?.checked_add(8)?;
    let word = section.bytes.get(after..after.checked_add(8)?)?;
    let length = usize::try_from(u64::from_le_bytes(word.try_into().ok()?)).ok()?;
    if length == 0 || length >= LONGEST_TEXT {
        return None;
    }
    std::str::from_utf8(target.bytes.get(start..start + length)?).ok()
}

fn piece<'a>(target: &Section<'a>, start: usize) -> Option<&'a [u8]> {
    let width = target.merge;
    if width == 0 {
        return None;
    }
    if target.flags & u64::from(elf::SHF_STRINGS) == 0 {
        let from = start - start % width;
        return target.bytes.get(from..from + width);
    }
    let rest = target.bytes.get(start..)?;
    let end = rest
        .chunks_exact(width)
        .position(|unit| unit.iter().all(|&byte| byte == 0))?;
    rest.get(..(end + 1) * width)
}

fn node(section: &Section, relocated: Relocated, named: Option<&str>) -> Node {
    let seed = hash_of((section.flags, section.size, section.align));
    let masked = relocated.location
        && named.is_none()
        && section.bytes.len() == LOCATION_BYTES
        && relocated.links.len() == 1;
    let bytes = if masked {
        &section.bytes[..LOCATION_WITHOUT_LINE_AND_COLUMN]
    } else {
        section.bytes
    };
    let candidate = named.is_some()
        && DESCRIPTOR_BYTES.contains(&section.bytes.len())
        && relocated.links.len() >= 2
        && section.flags & u64::from(elf::SHF_EXECINSTR) == 0;
    Node {
        name: named.map(hash_of),
        base: hash_of((seed, bytes)),
        links: relocated.links,
        descriptor: candidate.then(|| Descriptor {
            seed,
            bytes: section.bytes.to_vec(),
            texts: relocated.texts,
        }),
    }
}

fn attach_exception_tables(sections: &Sections, nodes: &mut [Node]) {
    let code: Vec<&Section> = sections
        .ordered
        .iter()
        .filter(|section| section.flags & u64::from(elf::SHF_EXECINSTR) != 0)
        .collect();
    let tables = sections
        .ordered
        .iter()
        .filter(|section| section.name.starts_with(EXCEPTION_TABLES));
    for table in tables {
        let function = table
            .name
            .strip_prefix(EXCEPTION_TABLES)
            .and_then(|rest| rest.strip_prefix('.'));
        let mut owners: Vec<u32> = code
            .iter()
            .filter(|section| {
                section.name.strip_prefix(".text.").is_some_and(|name| {
                    Some(name.strip_prefix("unlikely.").unwrap_or(name)) == function
                })
            })
            .map(|section| section.node)
            .collect();
        if owners.is_empty() {
            owners = code.iter().map(|section| section.node).collect();
        }
        for owner in owners {
            nodes[owner as usize].links.push(Link {
                place: u64::MAX,
                kind: 0,
                addend: 0,
                to: To::Here(table.node),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(bytes: &[u8], width: usize) -> Section<'_> {
        Section {
            index: 1,
            node: 0,
            name: ".rodata.str",
            flags: u64::from(elf::SHF_STRINGS),
            size: bytes.len() as u64,
            align: width as u64,
            bytes,
            merge: width,
        }
    }

    #[test]
    fn a_wide_string_ends_at_a_whole_zero_unit() {
        let wide = [1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0];
        assert_eq!(piece(&strings(&wide, 4), 0), Some(&wide[..12]));
        assert_eq!(piece(&strings(b"ab\0cd\0", 1), 3), Some(&b"cd\0"[..]));
    }

    #[test]
    fn external_names_tell_what_a_test_touches() {
        assert_eq!(touches("_RNvNtCs1_3std2fs5write"), FILES);
        assert_eq!(touches("_RNvMs_NtCs1_3std4pathNtB4_4Path6exists"), FILES);
        assert_eq!(touches("_RNvMs_NtCs1_3std4pathNtB4_4Path4join"), 0);
        assert_eq!(touches("fopen"), FILES);
        assert_eq!(touches("reopen"), 0);
        assert_eq!(touches("_RNvNtCs1_3std3env3var"), OUTSIDE);
        assert_eq!(touches("_RNvCs1_8proptest3run"), REGRESSIONS);
        assert_eq!(touches("_RNvNtCs1_3std4time3now"), TIME);
    }
}
