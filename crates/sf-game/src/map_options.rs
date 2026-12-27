use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Climate {
    #[default]
    Any,
    Temperate,
    Desert,
    Frozen,
}

impl Climate {
    pub const ALL: [Climate; 4] = [
        Climate::Any,
        Climate::Temperate,
        Climate::Desert,
        Climate::Frozen,
    ];

    pub fn name_fr(self) -> &'static str {
        match self {
            Climate::Any => "Au hasard",
            Climate::Temperate => "Tempéré",
            Climate::Desert => "Désert",
            Climate::Frozen => "Glacé",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Relief {
    Flat,
    #[default]
    Hilly,
    Steep,
}

impl Relief {
    pub const ALL: [Relief; 3] = [Relief::Flat, Relief::Hilly, Relief::Steep];

    pub fn name_fr(self) -> &'static str {
        match self {
            Relief::Flat => "Plat",
            Relief::Hilly => "Vallonné",
            Relief::Steep => "Escarpé",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Caves {
    None,
    Few,
    #[default]
    Many,
}

impl Caves {
    pub const ALL: [Caves; 3] = [Caves::None, Caves::Few, Caves::Many];

    pub fn name_fr(self) -> &'static str {
        match self {
            Caves::None => "Sans",
            Caves::Few => "Peu",
            Caves::Many => "Partout",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Structures {
    None,
    #[default]
    Normal,
    Many,
}

impl Structures {
    pub const ALL: [Structures; 3] = [Structures::None, Structures::Normal, Structures::Many];

    pub fn name_fr(self) -> &'static str {
        match self {
            Structures::None => "Sans",
            Structures::Normal => "Normal",
            Structures::Many => "Beaucoup",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lakes {
    None,
    #[default]
    Normal,
    Many,
}

impl Lakes {
    pub const ALL: [Lakes; 3] = [Lakes::None, Lakes::Normal, Lakes::Many];

    pub fn name_fr(self) -> &'static str {
        match self {
            Lakes::None => "Sans",
            Lakes::Normal => "Normal",
            Lakes::Many => "Beaucoup",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LavaPools {
    None,
    #[default]
    Any,
    Always,
}

impl LavaPools {
    pub const ALL: [LavaPools; 3] = [LavaPools::None, LavaPools::Any, LavaPools::Always];

    pub fn name_fr(self) -> &'static str {
        match self {
            LavaPools::None => "Sans",
            LavaPools::Any => "Au hasard",
            LavaPools::Always => "Avec",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Vegetation {
    None,
    #[default]
    Normal,
    Dense,
}

impl Vegetation {
    pub const ALL: [Vegetation; 3] = [Vegetation::None, Vegetation::Normal, Vegetation::Dense];

    pub fn name_fr(self) -> &'static str {
        match self {
            Vegetation::None => "Sans",
            Vegetation::Normal => "Normale",
            Vegetation::Dense => "Dense",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Landform {
    #[default]
    Island,
    Twins,
    Cavern,
}

impl Landform {
    pub const ALL: [Landform; 3] = [Landform::Island, Landform::Twins, Landform::Cavern];

    pub fn name_fr(self) -> &'static str {
        match self {
            Landform::Island => "Île",
            Landform::Twins => "Deux îles",
            Landform::Cavern => "Caverne",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct MapOptions {
    pub climate: Climate,
    pub relief: Relief,
    pub caves: Caves,
    pub structures: Structures,
    pub lakes: Lakes,
    pub lava: LavaPools,
    pub vegetation: Vegetation,
    pub landform: Landform,
    pub great_bridge: bool,
}
