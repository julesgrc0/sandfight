use crate::map_options::{Landform, MapOptions};
use crate::season::SeasonMode;
use crate::tuning::{CAVERN_MARGIN, MAX_HP, SEA_MARGIN, TICKS_PER_SECOND};
use crate::weapon::{Behavior, WeaponKind};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use sf_sim::Material;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapSize {
    Small,
    Medium,
    Large,
    Huge,
}

impl MapSize {
    pub const ALL: [MapSize; 4] = [
        MapSize::Small,
        MapSize::Medium,
        MapSize::Large,
        MapSize::Huge,
    ];

    pub fn dimensions(self) -> (i32, i32) {
        match self {
            MapSize::Small => (416, 216),
            MapSize::Medium => (640, 324),
            MapSize::Large => (864, 432),
            MapSize::Huge => (1280, 648),
        }
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            MapSize::Small => "Petite",
            MapSize::Medium => "Moyenne",
            MapSize::Large => "Grande",
            MapSize::Huge => "Immense",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrateRate {
    Off,
    Rare,
    Normal,
    Frequent,
}

impl CrateRate {
    pub fn chance(self) -> (u32, u32) {
        match self {
            CrateRate::Off => (0, 1),
            CrateRate::Rare => (1, 6),
            CrateRate::Normal => (1, 3),
            CrateRate::Frequent => (1, 2),
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerrainMode {
    #[default]
    Drawn,
    Generated,
    Shaped,
}

impl TerrainMode {
    pub const ALL: [TerrainMode; 3] = [
        TerrainMode::Generated,
        TerrainMode::Drawn,
        TerrainMode::Shaped,
    ];

    pub fn is_handmade(self) -> bool {
        matches!(self, TerrainMode::Drawn | TerrainMode::Shaped)
    }

    pub fn is_natural(self) -> bool {
        matches!(self, TerrainMode::Generated | TerrainMode::Shaped)
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            TerrainMode::Drawn => "Dessiné",
            TerrainMode::Generated => "Généré",
            TerrainMode::Shaped => "Forme de la carte",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AimGuide {
    Off,
    #[default]
    Short,
    Full,
}

impl AimGuide {
    pub const ALL: [AimGuide; 3] = [AimGuide::Off, AimGuide::Short, AimGuide::Full];

    pub fn next(self) -> AimGuide {
        match self {
            AimGuide::Off => AimGuide::Short,
            AimGuide::Short => AimGuide::Full,
            AimGuide::Full => AimGuide::Off,
        }
    }

    pub fn name_fr(self) -> &'static str {
        match self {
            AimGuide::Off => "Désactivée",
            AimGuide::Short => "Début de courbe",
            AimGuide::Full => "Complète",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GameSettings {
    pub map_size: MapSize,
    #[serde(default)]
    pub terrain: TerrainMode,
    #[serde(default)]
    pub map: MapOptions,
    #[serde(default)]
    pub seasons: SeasonMode,
    #[serde(default)]
    pub aim_guide: AimGuide,
    pub max_players: u8,
    pub units_per_player: u8,
    pub unit_hp: i32,
    pub build_seconds: u32,
    pub turn_seconds: u32,
    pub retreat_seconds: u32,
    pub wind: bool,
    pub fall_damage: bool,
    pub rounds_to_win: u8,
    pub crates: CrateRate,
    #[serde(default)]
    pub vehicles: bool,
    pub build_budget: Option<u32>,
    pub sudden_death_turn: Option<u32>,
    pub materials: Vec<Material>,
    #[serde(
        serialize_with = "crate::per_weapon::serialize",
        deserialize_with = "ammo_table"
    )]
    pub ammo: [i8; WeaponKind::COUNT],
}

fn default_materials() -> Vec<Material> {
    Material::paintable().collect()
}

fn default_ammo() -> [i8; WeaponKind::COUNT] {
    WeaponKind::ALL.map(|weapon| weapon.spec().default_ammo)
}

fn ammo_table<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[i8; WeaponKind::COUNT], D::Error> {
    if !deserializer.is_human_readable() {
        return crate::per_weapon::deserialize(deserializer);
    }
    let listed = Vec::<i8>::deserialize(deserializer)?;
    let mut ammo = default_ammo();
    ammo.get_mut(..listed.len())
        .ok_or_else(|| D::Error::invalid_length(listed.len(), &"one count per weapon"))?
        .copy_from_slice(&listed);
    Ok(ammo)
}

impl Default for GameSettings {
    fn default() -> GameSettings {
        GameSettings {
            map_size: MapSize::Medium,
            terrain: TerrainMode::Drawn,
            map: MapOptions::default(),
            seasons: SeasonMode::Off,
            aim_guide: AimGuide::Short,
            max_players: 4,
            units_per_player: 2,
            unit_hp: 100,
            build_seconds: 90,
            turn_seconds: 45,
            retreat_seconds: 3,
            wind: true,
            fall_damage: true,
            rounds_to_win: 2,
            crates: CrateRate::Normal,
            vehicles: false,
            build_budget: None,
            sudden_death_turn: Some(20),
            materials: default_materials(),
            ammo: default_ammo(),
        }
    }
}

impl GameSettings {
    pub fn sanitized(&self) -> GameSettings {
        let mut materials: Vec<Material> = Vec::new();
        for &material in &self.materials {
            if material.is_paintable() && !materials.contains(&material) {
                materials.push(material);
            }
        }
        if materials.is_empty() {
            materials = default_materials();
        }
        let mut ammo = self.ammo.map(|count| count.clamp(-1, 9));
        if ammo.iter().all(|&count| count == 0) {
            ammo = default_ammo();
        }
        let map = match self.terrain {
            TerrainMode::Shaped => MapOptions {
                landform: Landform::Island,
                great_bridge: false,
                ..self.map
            },
            TerrainMode::Drawn | TerrainMode::Generated => self.map,
        };
        GameSettings {
            map_size: self.map_size,
            terrain: self.terrain,
            map,
            seasons: if self.terrain.is_natural() && !self.is_underground() {
                self.seasons
            } else {
                SeasonMode::Off
            },
            aim_guide: self.aim_guide,
            max_players: self.max_players.clamp(2, 8),
            units_per_player: self.units_per_player.clamp(1, 4),
            unit_hp: self.unit_hp.clamp(10, MAX_HP),
            build_seconds: self.build_seconds.clamp(15, 600),
            turn_seconds: self.turn_seconds.clamp(5, 180),
            retreat_seconds: self.retreat_seconds.clamp(0, 10),
            wind: self.wind,
            fall_damage: self.fall_damage,
            rounds_to_win: self.rounds_to_win.clamp(1, 9),
            crates: self.crates,
            vehicles: self.vehicles,
            build_budget: self.build_budget.map(|budget| budget.clamp(50, 1_000_000)),
            sudden_death_turn: self.sudden_death_turn.map(|turn| turn.clamp(1, 999)),
            materials,
            ammo,
        }
    }

    pub fn is_underground(&self) -> bool {
        self.terrain == TerrainMode::Generated && self.map.landform == Landform::Cavern
    }

    pub fn allows(&self, weapon: WeaponKind) -> bool {
        !(self.is_underground()
            && matches!(
                weapon.behavior(),
                Behavior::Airstrike | Behavior::Atomic | Behavior::Napalm
            ))
    }

    pub(crate) fn stock(&self) -> [i8; WeaponKind::COUNT] {
        WeaponKind::ALL.map(|weapon| {
            if self.allows(weapon) {
                self.ammo[weapon.index()]
            } else {
                0
            }
        })
    }

    pub fn sea_margin(&self) -> i32 {
        match self.terrain {
            TerrainMode::Generated if self.is_underground() => CAVERN_MARGIN,
            TerrainMode::Generated | TerrainMode::Shaped => SEA_MARGIN,
            TerrainMode::Drawn => 0,
        }
    }

    pub fn grid_size(&self) -> (i32, i32) {
        let (width, height) = self.map_size.dimensions();
        (width + 2 * self.sea_margin(), height)
    }

    pub fn ticks(seconds: u32) -> u32 {
        seconds * TICKS_PER_SECOND
    }
}
