use std::collections::HashMap;

use crate::image::{Mask, Rgba, RgbaImage};
use crate::sheet::parse_icons;

const ICON_FILE: &str = include_str!("../data/icons16.sfs");

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Play,
    Pause,
    Settings,
    Users,
    UserPlus,
    Bot,
    Copy,
    Link,
    Check,
    Close,
    ArrowLeft,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Plus,
    Minus,
    Volume,
    VolumeOff,
    Wifi,
    WifiOff,
    Globe,
    Server,
    Crown,
    Lock,
    Eye,
    EyeOff,
    Paintbrush,
    Eraser,
    Undo,
    Timer,
    Hourglass,
    Wind,
    Heart,
    Skull,
    Trophy,
    Shuffle,
    Shirt,
    Flag,
    LogOut,
    Refresh,
    Maximize,
    Info,
    Alert,
    Home,
    Keyboard,
    Gamepad,
    Swords,
    Map,
    Save,
    Trash,
    MessageCircle,
    Castle,
    CloudSun,
    Crosshair,
    Dices,
    Droplets,
    Flame,
    Hammer,
    HeartCrack,
    Leaf,
    Mountain,
    Pickaxe,
    Snowflake,
    Sun,
    Thermometer,
    TreePine,
    User,
}

impl Icon {
    pub const ALL: [Icon; 68] = [
        Icon::Play,
        Icon::Pause,
        Icon::Settings,
        Icon::Users,
        Icon::UserPlus,
        Icon::Bot,
        Icon::Copy,
        Icon::Link,
        Icon::Check,
        Icon::Close,
        Icon::ArrowLeft,
        Icon::ChevronLeft,
        Icon::ChevronRight,
        Icon::ChevronUp,
        Icon::ChevronDown,
        Icon::Plus,
        Icon::Minus,
        Icon::Volume,
        Icon::VolumeOff,
        Icon::Wifi,
        Icon::WifiOff,
        Icon::Globe,
        Icon::Server,
        Icon::Crown,
        Icon::Lock,
        Icon::Eye,
        Icon::EyeOff,
        Icon::Paintbrush,
        Icon::Eraser,
        Icon::Undo,
        Icon::Timer,
        Icon::Hourglass,
        Icon::Wind,
        Icon::Heart,
        Icon::Skull,
        Icon::Trophy,
        Icon::Shuffle,
        Icon::Shirt,
        Icon::Flag,
        Icon::LogOut,
        Icon::Refresh,
        Icon::Maximize,
        Icon::Info,
        Icon::Alert,
        Icon::Home,
        Icon::Keyboard,
        Icon::Gamepad,
        Icon::Swords,
        Icon::Map,
        Icon::Save,
        Icon::Trash,
        Icon::MessageCircle,
        Icon::Castle,
        Icon::CloudSun,
        Icon::Crosshair,
        Icon::Dices,
        Icon::Droplets,
        Icon::Flame,
        Icon::Hammer,
        Icon::HeartCrack,
        Icon::Leaf,
        Icon::Mountain,
        Icon::Pickaxe,
        Icon::Snowflake,
        Icon::Sun,
        Icon::Thermometer,
        Icon::TreePine,
        Icon::User,
    ];

    pub fn lucide_name(self) -> &'static str {
        match self {
            Icon::Play => "play",
            Icon::Pause => "pause",
            Icon::Settings => "settings",
            Icon::Users => "users",
            Icon::UserPlus => "user-plus",
            Icon::Bot => "bot",
            Icon::Copy => "copy",
            Icon::Link => "link",
            Icon::Check => "check",
            Icon::Close => "x",
            Icon::ArrowLeft => "arrow-left",
            Icon::ChevronLeft => "chevron-left",
            Icon::ChevronRight => "chevron-right",
            Icon::ChevronUp => "chevron-up",
            Icon::ChevronDown => "chevron-down",
            Icon::Plus => "plus",
            Icon::Minus => "minus",
            Icon::Volume => "volume-2",
            Icon::VolumeOff => "volume-x",
            Icon::Wifi => "wifi",
            Icon::WifiOff => "wifi-off",
            Icon::Globe => "globe",
            Icon::Server => "server",
            Icon::Crown => "crown",
            Icon::Lock => "lock",
            Icon::Eye => "eye",
            Icon::EyeOff => "eye-off",
            Icon::Paintbrush => "paintbrush",
            Icon::Eraser => "eraser",
            Icon::Undo => "undo-2",
            Icon::Timer => "timer",
            Icon::Hourglass => "hourglass",
            Icon::Wind => "wind",
            Icon::Heart => "heart",
            Icon::Skull => "skull",
            Icon::Trophy => "trophy",
            Icon::Shuffle => "shuffle",
            Icon::Shirt => "shirt",
            Icon::Flag => "flag",
            Icon::LogOut => "log-out",
            Icon::Refresh => "refresh-cw",
            Icon::Maximize => "maximize",
            Icon::Info => "info",
            Icon::Alert => "triangle-alert",
            Icon::Home => "house",
            Icon::Keyboard => "keyboard",
            Icon::Gamepad => "gamepad-2",
            Icon::Swords => "swords",
            Icon::Map => "map",
            Icon::Save => "save",
            Icon::Trash => "trash-2",
            Icon::MessageCircle => "message-circle",
            Icon::Castle => "castle",
            Icon::CloudSun => "cloud-sun",
            Icon::Crosshair => "crosshair",
            Icon::Dices => "dices",
            Icon::Droplets => "droplets",
            Icon::Flame => "flame",
            Icon::Hammer => "hammer",
            Icon::HeartCrack => "heart-crack",
            Icon::Leaf => "leaf",
            Icon::Mountain => "mountain",
            Icon::Pickaxe => "pickaxe",
            Icon::Snowflake => "snowflake",
            Icon::Sun => "sun",
            Icon::Thermometer => "thermometer",
            Icon::TreePine => "tree-pine",
            Icon::User => "user",
        }
    }
}

pub struct IconSet {
    size: u32,
    masks: Vec<Mask>,
}

impl IconSet {
    pub fn load() -> IconSet {
        let sheet = parse_icons(ICON_FILE)
            .unwrap_or_else(|error| panic!("icônes invalides dans data/icons16.sfs : {error}"));
        let mut by_name: HashMap<String, Mask> = sheet.icons.into_iter().collect();
        let masks = Icon::ALL
            .iter()
            .map(|icon| {
                by_name.remove(icon.lucide_name()).unwrap_or_else(|| {
                    panic!("icône {} absente de data/icons16.sfs", icon.lucide_name())
                })
            })
            .collect();
        IconSet {
            size: sheet.size,
            masks,
        }
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn mask(&self, icon: Icon) -> &Mask {
        &self.masks[icon as usize]
    }

    pub fn render(&self, icon: Icon, color: Rgba) -> RgbaImage {
        self.mask(icon).to_image(color)
    }
}
