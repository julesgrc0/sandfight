use crate::game::Game;
use crate::tuning::{
    AUTUMN_LEAF_FALL, SEASON_COLUMNS_PER_TICK, SNOW_DEPTH_CAP, SPRING_GRASS_GROWTH, SUMMER_MELT,
    WINTER_SNOWFALL,
};
use serde::{Deserialize, Serialize};
use sf_core::hash32;
use sf_sim::Material;

const COLUMN_SALT: u32 = 0x5EA5_0001;
const CHANCE_SALT: u32 = 0x5EA5_0002;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Season {
    Printemps,
    Ete,
    Automne,
    Hiver,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Printemps,
        Season::Ete,
        Season::Automne,
        Season::Hiver,
    ];

    pub fn name_fr(self) -> &'static str {
        match self {
            Season::Printemps => "Printemps",
            Season::Ete => "Été",
            Season::Automne => "Automne",
            Season::Hiver => "Hiver",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeasonMode {
    #[default]
    Off,
    Auto,
    Fixed(Season),
}

impl SeasonMode {
    pub const ALL: [SeasonMode; 6] = [
        SeasonMode::Off,
        SeasonMode::Auto,
        SeasonMode::Fixed(Season::Printemps),
        SeasonMode::Fixed(Season::Ete),
        SeasonMode::Fixed(Season::Automne),
        SeasonMode::Fixed(Season::Hiver),
    ];

    pub fn name_fr(self) -> &'static str {
        match self {
            SeasonMode::Off => "Désactivées",
            SeasonMode::Auto => "Au fil de la partie",
            SeasonMode::Fixed(season) => season.name_fr(),
        }
    }

    pub fn next(self) -> SeasonMode {
        let position = SeasonMode::ALL
            .iter()
            .position(|&mode| mode == self)
            .unwrap_or(0);
        SeasonMode::ALL[(position + 1) % SeasonMode::ALL.len()]
    }

    pub fn season_at(self, turns_played: u32) -> Option<Season> {
        match self {
            SeasonMode::Off => None,
            SeasonMode::Fixed(season) => Some(season),
            SeasonMode::Auto => {
                let step = (turns_played / crate::tuning::SEASON_TURNS) as usize;
                Some(Season::ALL[step % Season::ALL.len()])
            }
        }
    }
}

impl Game {
    pub fn season(&self) -> Option<Season> {
        self.season
    }

    pub(crate) fn begin_season(&mut self) {
        self.season = None;
        self.update_season(0);
    }

    pub(crate) fn update_season(&mut self, turns_played: u32) {
        let season = self.settings.seasons.season_at(turns_played);
        if season != self.season {
            self.season = season;
            if let Some(season) = season {
                self.events
                    .push(crate::event::GameEvent::SeasonChanged { season });
            }
        }
    }

    pub(crate) fn step_season(&mut self) {
        let Some(season) = self.season else {
            return;
        };
        let width = self.world.width();
        let tick = self.tick as u32;
        for slot in 0..self.season_columns() {
            let x = (hash32(tick, slot, COLUMN_SALT) % width as u32) as i32;
            let roll = hash32(tick, slot, CHANCE_SALT);
            self.apply_season_to_column(season, x, roll);
        }
    }

    fn season_columns(&self) -> u32 {
        let (first, last) = self.play_bounds();
        let scaled =
            SEASON_COLUMNS_PER_TICK * self.world.width() as u32 / (last - first + 1) as u32;
        scaled.max(SEASON_COLUMNS_PER_TICK)
    }

    fn apply_season_to_column(&mut self, season: Season, x: i32, roll: u32) {
        let Some(y) = self.surface_row(x) else {
            return;
        };
        if season == Season::Hiver && roll.is_multiple_of(WINTER_SNOWFALL) {
            if y > 0 && self.snow_depth(x, y) < SNOW_DEPTH_CAP {
                self.world.place(x, 0, Material::Snow);
            }
            return;
        }
        let surface = self.world.material(x, y);
        let above_is_empty = y > 0 && self.world.material(x, y - 1) == Material::Empty;
        match (season, surface) {
            (Season::Hiver, Material::Water) => self.world.place(x, y, Material::Ice),
            (Season::Hiver, Material::Snow) => {
                let below = y + self.snow_depth(x, y);
                if self.world.material(x, below) == Material::Water {
                    self.world.place(x, below, Material::Ice);
                }
            }
            (Season::Printemps, Material::Dirt)
                if above_is_empty && roll.is_multiple_of(SPRING_GRASS_GROWTH) =>
            {
                self.world.place(x, y, Material::Grass);
            }
            (Season::Ete, Material::Ice | Material::Snow) if roll.is_multiple_of(SUMMER_MELT) => {
                self.world.place(x, y, Material::Water);
            }
            (Season::Automne, Material::Leaves) if roll.is_multiple_of(AUTUMN_LEAF_FALL) => {
                self.world.place(x, y, Material::Empty);
            }
            _ => {}
        }
    }

    fn snow_depth(&self, x: i32, top: i32) -> i32 {
        (top..self.world.height())
            .take_while(|&y| self.world.material(x, y) == Material::Snow)
            .count() as i32
    }

    fn surface_row(&self, x: i32) -> Option<i32> {
        (0..self.world.height()).find(|&y| self.world.material(x, y) != Material::Empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{GameSettings, MapSize, TerrainMode};
    use sf_sim::World;

    fn seasonal(mode: SeasonMode) -> GameSettings {
        GameSettings {
            terrain: TerrainMode::Generated,
            seasons: mode,
            ..GameSettings::default()
        }
    }

    fn pool_world() -> World {
        let mut world = World::new(48, 32, 5);
        for x in 0..48 {
            world.place(x, 31, Material::Rock);
            world.place(x, 30, Material::Water);
        }
        world
    }

    #[test]
    fn a_generated_sea_keeps_the_island_pace_of_the_seasons() {
        let columns = |terrain| {
            let settings = GameSettings {
                map_size: MapSize::Small,
                terrain,
                ..GameSettings::default()
            };
            let (width, height) = settings.grid_size();
            Game::new(settings, 2, &World::new(width, height, 5), 1).season_columns()
        };
        assert_eq!(columns(TerrainMode::Generated), 7);
        assert_eq!(columns(TerrainMode::Drawn), 4);
    }

    fn run_season(world: &World, season: Season, ticks: u32) -> Game {
        let mut game = Game::new(seasonal(SeasonMode::Fixed(season)), 2, world, 1);
        for _ in 0..ticks {
            game.step_season();
            game.world.step();
            game.tick += 1;
        }
        game
    }

    #[test]
    fn mode_names_are_french() {
        let names: Vec<&str> = SeasonMode::ALL.iter().map(|mode| mode.name_fr()).collect();
        assert_eq!(
            names,
            [
                "Désactivées",
                "Au fil de la partie",
                "Printemps",
                "Été",
                "Automne",
                "Hiver"
            ]
        );
    }

    #[test]
    fn next_mode_cycles_through_every_choice() {
        let mut mode = SeasonMode::Off;
        for expected in SeasonMode::ALL.iter().skip(1) {
            mode = mode.next();
            assert_eq!(mode, *expected);
        }
        assert_eq!(mode.next(), SeasonMode::Off);
    }

    #[test]
    fn auto_season_follows_turns_in_a_loop() {
        let turns = crate::tuning::SEASON_TURNS;
        let at = |played| SeasonMode::Auto.season_at(played);
        assert_eq!(at(0), Some(Season::Printemps));
        assert_eq!(at(turns - 1), Some(Season::Printemps));
        assert_eq!(at(turns), Some(Season::Ete));
        assert_eq!(at(turns * 2), Some(Season::Automne));
        assert_eq!(at(turns * 3), Some(Season::Hiver));
        assert_eq!(at(turns * 4), Some(Season::Printemps));
        assert_eq!(SeasonMode::Off.season_at(99), None);
        assert_eq!(
            SeasonMode::Fixed(Season::Hiver).season_at(0),
            Some(Season::Hiver)
        );
    }

    #[test]
    fn winter_freezes_a_surface_pond() {
        let game = run_season(&pool_world(), Season::Hiver, 3000);
        assert_eq!(game.world.count(Material::Water), 0);
        assert_eq!(game.world.count(Material::Ice), 48);
    }

    #[test]
    fn winter_drops_snow() {
        let mut world = World::new(48, 32, 5);
        for x in 0..48 {
            world.place(x, 31, Material::Rock);
        }
        let game = run_season(&world, Season::Hiver, 3000);
        assert!(game.world.count(Material::Snow) > 0);
    }

    #[test]
    fn summer_melts_surface_ice() {
        let mut world = World::new(48, 32, 5);
        for x in 0..48 {
            world.place(x, 31, Material::Rock);
            world.place(x, 30, Material::Ice);
        }
        let game = run_season(&world, Season::Ete, 4000);
        assert_eq!(game.world.count(Material::Ice), 0);
        assert_eq!(game.world.count(Material::Water), 48);
    }

    #[test]
    fn summer_melts_surface_snow() {
        let mut world = World::new(48, 32, 5);
        for x in 0..48 {
            world.place(x, 31, Material::Rock);
            world.place(x, 30, Material::Snow);
        }
        let game = run_season(&world, Season::Ete, 4000);
        assert_eq!(game.world.count(Material::Snow), 0);
        assert_eq!(game.world.count(Material::Water), 48);
    }

    #[test]
    fn spring_grows_grass_on_bare_dirt() {
        let mut world = World::new(48, 32, 5);
        for x in 0..48 {
            world.place(x, 31, Material::Rock);
            world.place(x, 30, Material::Dirt);
        }
        let game = run_season(&world, Season::Printemps, 3000);
        assert_eq!(game.world.count(Material::Grass), 48);
    }

    #[test]
    fn autumn_strips_the_canopy() {
        let mut world = World::new(48, 32, 5);
        for x in 0..48 {
            world.place(x, 31, Material::Rock);
            world.place(x, 30, Material::Leaves);
            world.place(x, 29, Material::Leaves);
        }
        let game = run_season(&world, Season::Automne, 3000);
        assert!(game.world.count(Material::Leaves) < 96);
    }

    #[test]
    fn disabled_seasons_leave_the_world_alone() {
        let before = pool_world();
        let mut game = Game::new(seasonal(SeasonMode::Off), 2, &before, 1);
        for _ in 0..500 {
            game.step_season();
        }
        assert_eq!(game.world.checksum(), before.checksum());
        assert_eq!(game.season(), None);
    }
}
