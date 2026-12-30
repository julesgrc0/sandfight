use crate::calendar::{Holiday, Theme};
use crate::reactions::Mood;
use crate::setup::LocalSetup;
use sf_core::IVec2;
use sf_game::WeaponKind;
use sf_game::{CrateKind, DEV_MAX_BLAST_RADIUS, DEV_MAX_POUR_RADIUS, DevCommand, DevPlane, Season};

pub const SPEEDS: [f32; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];
pub const DEFAULT_SPEED: usize = 2;
pub const MIN_RADIUS: i32 = 2;
const RADIUS_STEP: i32 = 2;
const DEFAULT_RADIUS: i32 = 12;

pub const THEMES: [(Theme, &str); 10] = [
    (Theme::Season(Season::Printemps), "Printemps"),
    (Theme::Season(Season::Ete), "Été"),
    (Theme::Season(Season::Automne), "Automne"),
    (Theme::Season(Season::Hiver), "Hiver"),
    (Theme::Holiday(Holiday::Noel), "Noël"),
    (Theme::Holiday(Holiday::NouvelAn), "Nouvel An"),
    (Theme::Holiday(Holiday::Halloween), "Halloween"),
    (Theme::Holiday(Holiday::Paques), "Pâques"),
    (Theme::Holiday(Holiday::FeteNationale), "Fête nationale"),
    (Theme::Holiday(Holiday::SaintValentin), "Saint-Valentin"),
];

pub const CRATES: [(CrateKind, &str); 7] = [
    (CrateKind::Health, "Santé"),
    (CrateKind::Ammo(WeaponKind::Rocket), "Roquette"),
    (CrateKind::Ammo(WeaponKind::Grenade), "Grenade"),
    (CrateKind::Ammo(WeaponKind::Dynamite), "Dynamite"),
    (CrateKind::Ammo(WeaponKind::Drill), "Perceuse"),
    (CrateKind::Ammo(WeaponKind::Airstrike), "Frappe"),
    (CrateKind::Ammo(WeaponKind::Mine), "Mine"),
];

pub const MOODS: [(Mood, &str); 12] = [
    (Mood::Hurt, "Blessé"),
    (Mood::Drowning, "Noyade"),
    (Mood::Hot, "Chaud"),
    (Mood::Scared, "Peur"),
    (Mood::Cold, "Froid"),
    (Mood::Mock, "Moquerie"),
    (Mood::Laugh, "Rire"),
    (Mood::Happy, "Joie"),
    (Mood::Sad, "Tristesse"),
    (Mood::Relieved, "Soulagement"),
    (Mood::Dizzy, "Vertige"),
    (Mood::Sweat, "Sueur"),
];

pub const SEASON_CHOICES: [Option<Season>; 5] = [
    None,
    Some(Season::Printemps),
    Some(Season::Ete),
    Some(Season::Automne),
    Some(Season::Hiver),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    World,
    View,
    Moods,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::World, Tab::View, Tab::Moods];

    pub fn label(self) -> &'static str {
        match self {
            Tab::World => "Monde",
            Tab::View => "Vue",
            Tab::Moods => "Humeurs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Crate,
    Explosion,
    Water,
    Lava,
    Plane(DevPlane),
}

impl Tool {
    pub const ALL: [Tool; 7] = [
        Tool::Crate,
        Tool::Explosion,
        Tool::Water,
        Tool::Lava,
        Tool::Plane(DevPlane::Transport),
        Tool::Plane(DevPlane::Supply),
        Tool::Plane(DevPlane::Strike),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Crate => "Caisse",
            Tool::Explosion => "Explosion",
            Tool::Water => "Eau",
            Tool::Lava => "Lave",
            Tool::Plane(DevPlane::Transport) => "Avion de transport",
            Tool::Plane(DevPlane::Supply) => "Avion de ravitaillement",
            Tool::Plane(DevPlane::Strike) => "Avion de frappe",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overlays {
    pub dirty_rects: bool,
    pub active_chunks: bool,
    pub hitboxes: bool,
}

pub struct Playground {
    pub tab: Tab,
    pub tool: Option<Tool>,
    pub radius: i32,
    pub crate_index: usize,
    pub speed_index: usize,
    pub season_index: usize,
    pub theme_index: Option<usize>,
    pub overlays: Overlays,
    pub restore_setup: LocalSetup,
    pub restore_theme: Theme,
    commands: Vec<DevCommand>,
    mood: Option<Mood>,
    theme_changed: bool,
    from_left: bool,
}

impl Playground {
    pub fn new(restore_setup: LocalSetup, restore_theme: Theme) -> Playground {
        Playground {
            tab: Tab::World,
            tool: None,
            radius: DEFAULT_RADIUS,
            crate_index: 0,
            speed_index: DEFAULT_SPEED,
            season_index: 0,
            theme_index: None,
            overlays: Overlays::default(),
            restore_setup,
            restore_theme,
            commands: Vec::new(),
            mood: None,
            theme_changed: false,
            from_left: true,
        }
    }

    pub fn speed(&self) -> f32 {
        SPEEDS[self.speed_index]
    }

    pub fn crate_kind(&self) -> CrateKind {
        CRATES[self.crate_index].0
    }

    pub fn select(&mut self, tool: Tool) {
        self.tool = if self.tool == Some(tool) {
            None
        } else {
            Some(tool)
        };
    }

    pub fn cycle_speed(&mut self, step: i32) {
        self.speed_index = cycled(self.speed_index, SPEEDS.len(), step);
    }

    pub fn cycle_crate(&mut self, step: i32) {
        self.crate_index = cycled(self.crate_index, CRATES.len(), step);
    }

    pub fn cycle_season(&mut self, step: i32) {
        self.season_index = cycled(self.season_index, SEASON_CHOICES.len(), step);
        self.commands
            .push(DevCommand::SetSeason(SEASON_CHOICES[self.season_index]));
    }

    pub fn cycle_theme(&mut self, step: i32) {
        let next = match self.theme_index {
            None if step > 0 => 0,
            None => THEMES.len() - 1,
            Some(index) => cycled(index, THEMES.len(), step),
        };
        self.theme_index = Some(next);
        self.theme_changed = true;
    }

    pub fn adjust_radius(&mut self, step: i32) {
        let limit = DEV_MAX_BLAST_RADIUS.min(match self.tool {
            Some(Tool::Water | Tool::Lava) => DEV_MAX_POUR_RADIUS,
            _ => DEV_MAX_BLAST_RADIUS,
        });
        self.radius = (self.radius + step * RADIUS_STEP).clamp(MIN_RADIUS, limit);
    }

    pub fn request_mood(&mut self, mood: Mood) {
        self.mood = Some(mood);
    }

    pub fn take_mood(&mut self) -> Option<Mood> {
        self.mood.take()
    }

    pub fn take_theme(&mut self) -> Option<Theme> {
        if std::mem::take(&mut self.theme_changed) {
            return self.theme_index.map(|index| THEMES[index].0);
        }
        None
    }

    pub fn take_commands(&mut self) -> Vec<DevCommand> {
        std::mem::take(&mut self.commands)
    }

    pub fn click(&mut self, cell: (i32, i32)) -> bool {
        let Some(tool) = self.tool else {
            return false;
        };
        let at = IVec2 {
            x: cell.0,
            y: cell.1,
        };
        let command = match tool {
            Tool::Crate => DevCommand::SpawnCrate {
                at,
                kind: self.crate_kind(),
            },
            Tool::Explosion => DevCommand::Explode {
                at,
                radius: self.radius,
            },
            Tool::Water => DevCommand::Pour {
                at,
                radius: self.radius.min(DEV_MAX_POUR_RADIUS),
                lava: false,
            },
            Tool::Lava => DevCommand::Pour {
                at,
                radius: self.radius.min(DEV_MAX_POUR_RADIUS),
                lava: true,
            },
            Tool::Plane(kind) => {
                let from_left = self.from_left;
                self.from_left = !self.from_left;
                DevCommand::Plane {
                    kind,
                    from_left,
                    x: at.x,
                }
            }
        };
        self.commands.push(command);
        true
    }
}

fn cycled(index: usize, count: usize, step: i32) -> usize {
    (index as i32 + step).rem_euclid(count as i32) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playground() -> Playground {
        Playground::new(LocalSetup::new(), Theme::Season(Season::Ete))
    }

    #[test]
    fn clicking_without_a_tool_does_nothing() {
        let mut play = playground();
        assert!(!play.click((10, 10)));
        assert!(play.take_commands().is_empty());
    }

    #[test]
    fn each_tool_queues_its_command_at_the_clicked_cell() {
        let mut play = playground();
        play.select(Tool::Crate);
        play.cycle_crate(1);
        assert!(play.click((5, 6)));
        play.select(Tool::Explosion);
        play.click((7, 8));
        play.select(Tool::Lava);
        play.click((9, 10));
        play.select(Tool::Plane(DevPlane::Strike));
        play.click((11, 12));
        play.click((13, 14));
        let commands = play.take_commands();
        assert_eq!(commands.len(), 5);
        assert_eq!(
            commands[0],
            DevCommand::SpawnCrate {
                at: IVec2 { x: 5, y: 6 },
                kind: CrateKind::Ammo(WeaponKind::Rocket)
            }
        );
        assert_eq!(
            commands[1],
            DevCommand::Explode {
                at: IVec2 { x: 7, y: 8 },
                radius: DEFAULT_RADIUS
            }
        );
        assert!(matches!(commands[2], DevCommand::Pour { lava: true, .. }));
        let sides: Vec<bool> = commands[3..]
            .iter()
            .map(|command| match command {
                DevCommand::Plane { from_left, .. } => *from_left,
                _ => panic!("plane expected"),
            })
            .collect();
        assert_eq!(sides, vec![true, false]);
        assert!(play.take_commands().is_empty());
    }

    #[test]
    fn selecting_the_active_tool_again_disarms_it() {
        let mut play = playground();
        play.select(Tool::Water);
        assert_eq!(play.tool, Some(Tool::Water));
        play.select(Tool::Water);
        assert_eq!(play.tool, None);
    }

    #[test]
    fn speed_radius_and_cycles_stay_in_range() {
        let mut play = playground();
        assert_eq!(play.speed(), 1.0);
        play.cycle_speed(-2);
        assert_eq!(play.speed(), 0.25);
        play.cycle_speed(-1);
        assert_eq!(play.speed(), 4.0);
        for _ in 0..100 {
            play.adjust_radius(1);
        }
        assert_eq!(play.radius, DEV_MAX_BLAST_RADIUS);
        play.select(Tool::Water);
        play.adjust_radius(1);
        assert_eq!(play.radius, DEV_MAX_POUR_RADIUS);
        for _ in 0..100 {
            play.adjust_radius(-1);
        }
        assert_eq!(play.radius, MIN_RADIUS);
        play.click((1, 1));
        assert!(matches!(
            play.take_commands()[0],
            DevCommand::Pour {
                radius: MIN_RADIUS,
                ..
            }
        ));
    }

    #[test]
    fn season_and_theme_changes_are_reported_once() {
        let mut play = playground();
        play.cycle_season(1);
        assert_eq!(
            play.take_commands(),
            vec![DevCommand::SetSeason(Some(Season::Printemps))]
        );
        assert_eq!(play.take_theme(), None);
        play.cycle_theme(1);
        assert_eq!(play.take_theme(), Some(THEMES[0].0));
        assert_eq!(play.take_theme(), None);
        play.cycle_theme(-1);
        assert_eq!(play.take_theme(), Some(THEMES[9].0));
    }

    #[test]
    fn a_mood_request_is_taken_once() {
        let mut play = playground();
        play.request_mood(Mood::Cold);
        assert_eq!(play.take_mood(), Some(Mood::Cold));
        assert_eq!(play.take_mood(), None);
    }
}
