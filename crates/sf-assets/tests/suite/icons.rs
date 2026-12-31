use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use sf_assets::{Icon, IconSet, Rgba, parse_icons};

const ICON_FILE: &str = include_str!("../../data/icons16.sfs");
const LUCIDE_NAMES: [&str; 92] = [
    "play",
    "pause",
    "settings",
    "users",
    "user-plus",
    "bot",
    "copy",
    "link",
    "check",
    "x",
    "arrow-left",
    "chevron-left",
    "chevron-right",
    "chevron-up",
    "chevron-down",
    "plus",
    "minus",
    "volume-2",
    "volume-x",
    "wifi",
    "wifi-off",
    "bluetooth",
    "globe",
    "server",
    "crown",
    "lock",
    "eye",
    "eye-off",
    "paintbrush",
    "eraser",
    "undo-2",
    "timer",
    "hourglass",
    "wind",
    "heart",
    "skull",
    "trophy",
    "shuffle",
    "shirt",
    "flag",
    "log-out",
    "refresh-cw",
    "maximize",
    "info",
    "triangle-alert",
    "house",
    "keyboard",
    "gamepad-2",
    "swords",
    "map",
    "save",
    "trash-2",
    "message-circle",
    "castle",
    "cloud-sun",
    "crosshair",
    "dices",
    "droplets",
    "flame",
    "hammer",
    "heart-crack",
    "leaf",
    "mountain",
    "pickaxe",
    "snowflake",
    "sun",
    "thermometer",
    "tree-pine",
    "user",
    "graduation-cap",
    "mouse-left",
    "pointer",
    "target",
    "flask-conical",
    "bomb",
    "truck",
    "code",
    "paint-bucket",
    "slash",
    "square",
    "circle",
    "square-dashed",
    "pipette",
    "redo-2",
    "flip-horizontal-2",
    "flip-vertical-2",
    "scissors",
    "clipboard-paste",
    "grid-3x3",
    "layers",
    "star",
    "lightbulb",
];

fn vendor_dir() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("vendor/lucide")
}

#[test]
fn icons_complete() {
    let names: Vec<&str> = Icon::ALL.iter().map(|icon| icon.lucide_name()).collect();
    assert_eq!(names, LUCIDE_NAMES);
    let sheet = parse_icons(ICON_FILE).unwrap();
    assert_eq!(sheet.size, 16);
    assert_eq!(sheet.icons.len(), 92);
    let data_names: HashSet<&str> = sheet.icons.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(data_names, LUCIDE_NAMES.into_iter().collect());
    let icons = IconSet::load();
    let ink = Rgba::hex(0xfffaf0);
    assert_eq!(icons.size(), 16);
    for icon in Icon::ALL {
        let mask = icons.mask(icon);
        assert_eq!((mask.width, mask.height), (16, 16), "{icon:?}");
        assert!(mask.ink_count() >= 8, "{icon:?}");
        assert_eq!(icons.render(icon, ink), mask.to_image(ink), "{icon:?}");
    }
}

#[test]
fn icon_names_match_vendored_svgs() {
    let directory = vendor_dir();
    for icon in Icon::ALL {
        let path = directory.join(format!("{}.svg", icon.lucide_name()));
        assert!(path.is_file(), "{}", path.display());
    }
    let vendored: HashSet<String> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    let used: HashSet<String> = Icon::ALL
        .iter()
        .map(|icon| icon.lucide_name().to_string())
        .collect();
    assert_eq!(vendored, used);
}

#[test]
fn lucide_license_is_vendored() {
    let license = fs::read_to_string(vendor_dir().join("LICENSE")).unwrap();
    assert!(license.contains("ISC"));
}
