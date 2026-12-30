use serde::{Deserialize, Serialize};
use sf_lang::tr;

use crate::platform::IS_MOBILE;

pub const IS_WEB: bool = cfg!(target_os = "emscripten");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Economy,
    #[default]
    Balanced,
    Quality,
    Ultra,
    Custom,
}

pub const PRESETS: [Preset; 4] = [
    Preset::Economy,
    Preset::Balanced,
    Preset::Quality,
    Preset::Ultra,
];

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Preset::Economy => "Économie",
            Preset::Balanced => "Équilibré",
            Preset::Quality => "Qualité",
            Preset::Ultra => "Ultra",
            Preset::Custom => "Personnalisé",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsLimit {
    Display,
    Fps30,
    Fps60,
    Fps120,
    Fps144,
    Fps240,
    Unlimited,
}

const NATIVE_FPS: [FpsLimit; 6] = [
    FpsLimit::Fps30,
    FpsLimit::Fps60,
    FpsLimit::Fps120,
    FpsLimit::Fps144,
    FpsLimit::Fps240,
    FpsLimit::Unlimited,
];

const WEB_FPS: [FpsLimit; 2] = [FpsLimit::Display, FpsLimit::Fps30];

impl FpsLimit {
    pub fn choices(web: bool) -> &'static [FpsLimit] {
        if web { &WEB_FPS } else { &NATIVE_FPS }
    }

    pub fn label(self) -> &'static str {
        match self {
            FpsLimit::Display => "Écran",
            FpsLimit::Fps30 => "30",
            FpsLimit::Fps60 => "60",
            FpsLimit::Fps120 => "120",
            FpsLimit::Fps144 => "144",
            FpsLimit::Fps240 => "240",
            FpsLimit::Unlimited => "Illimitée",
        }
    }

    pub fn native_target(self) -> u32 {
        match self {
            FpsLimit::Display | FpsLimit::Fps60 => 60,
            FpsLimit::Fps30 => 30,
            FpsLimit::Fps120 => 120,
            FpsLimit::Fps144 => 144,
            FpsLimit::Fps240 => 240,
            FpsLimit::Unlimited => 0,
        }
    }

    pub fn web_frame_divisor(self) -> i32 {
        if self == FpsLimit::Fps30 { 2 } else { 1 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticleLevel {
    None,
    #[default]
    Reduced,
    Normal,
    Many,
}

const FULL_BLAST_RADIUS: usize = 10;
const MIN_BLAST_GRAINS: usize = 2;

const PARTICLE_LEVELS: [ParticleLevel; 4] = [
    ParticleLevel::None,
    ParticleLevel::Reduced,
    ParticleLevel::Normal,
    ParticleLevel::Many,
];

impl ParticleLevel {
    pub fn label(self) -> &'static str {
        match self {
            ParticleLevel::None => "Aucune",
            ParticleLevel::Reduced => "Réduites",
            ParticleLevel::Normal => "Normales",
            ParticleLevel::Many => "Nombreuses",
        }
    }

    pub fn per_explosion(self) -> usize {
        match self {
            ParticleLevel::None => 0,
            ParticleLevel::Reduced => 9,
            ParticleLevel::Normal => 24,
            ParticleLevel::Many => 60,
        }
    }

    pub fn for_blast(self, radius: i32) -> usize {
        let most = self.per_explosion();
        let scaled = most * radius.max(0) as usize / FULL_BLAST_RADIUS;
        scaled.clamp(MIN_BLAST_GRAINS.min(most), most)
    }

    pub fn cap(self) -> usize {
        match self {
            ParticleLevel::None => 0,
            ParticleLevel::Reduced => 200,
            ParticleLevel::Normal => 600,
            ParticleLevel::Many => 2000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerrainRate {
    #[default]
    EveryFrame,
    ThirtyHz,
}

const TERRAIN_RATES: [TerrainRate; 2] = [TerrainRate::EveryFrame, TerrainRate::ThirtyHz];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsOption {
    FpsLimit,
    Vsync,
    Interpolation,
    Animations,
    ScreenShake,
    Particles,
    ExplosionLight,
    AnimatedFog,
    TerrainRate,
}

const ALL_OPTIONS: [GraphicsOption; 9] = [
    GraphicsOption::FpsLimit,
    GraphicsOption::Vsync,
    GraphicsOption::Particles,
    GraphicsOption::Animations,
    GraphicsOption::ScreenShake,
    GraphicsOption::Interpolation,
    GraphicsOption::ExplosionLight,
    GraphicsOption::AnimatedFog,
    GraphicsOption::TerrainRate,
];

pub fn options(web: bool) -> Vec<GraphicsOption> {
    options_on(web, IS_MOBILE)
}

pub fn options_on(web: bool, mobile: bool) -> Vec<GraphicsOption> {
    ALL_OPTIONS
        .iter()
        .copied()
        .filter(|option| !((web || mobile) && *option == GraphicsOption::Vsync))
        .collect()
}

impl GraphicsOption {
    pub fn label(self) -> &'static str {
        match self {
            GraphicsOption::FpsLimit => "Limite d'images",
            GraphicsOption::Vsync => "Synchro verticale",
            GraphicsOption::Interpolation => "Interpolation",
            GraphicsOption::Animations => "Animations",
            GraphicsOption::ScreenShake => "Secousses",
            GraphicsOption::Particles => "Particules",
            GraphicsOption::ExplosionLight => "Lumière explosions",
            GraphicsOption::AnimatedFog => "Brouillard animé",
            GraphicsOption::TerrainRate => "Mise à jour terrain",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            GraphicsOption::FpsLimit => "Nombre maximal d'images affichées par seconde",
            GraphicsOption::Vsync => "Synchronise l'affichage sur l'écran et évite le déchirement",
            GraphicsOption::Interpolation => {
                "Lisse les mouvements au-delà de 60 images par seconde"
            }
            GraphicsOption::Animations => {
                "Lisse la caméra, les fondus et les barres de l'interface"
            }
            GraphicsOption::ScreenShake => "Secoue l'écran lors des grosses explosions",
            GraphicsOption::Particles => "Grains de terrain projetés par les explosions",
            GraphicsOption::ExplosionLight => "Halo lumineux bref autour des explosions",
            GraphicsOption::AnimatedFog => {
                "Fait défiler le brouillard autour de la zone de construction"
            }
            GraphicsOption::TerrainRate => {
                "30 Hz allège le dessin du terrain sur les machines lentes"
            }
        }
    }

    pub fn changes_preset(self) -> bool {
        self != GraphicsOption::Vsync
    }
}

fn yes_no(value: bool) -> String {
    tr(if value { "Oui" } else { "Non" }).to_string()
}

fn cycled<T: Copy + PartialEq>(choices: &[T], current: T, direction: i32) -> T {
    let Some(index) = choices.iter().position(|choice| *choice == current) else {
        return choices[0];
    };
    let count = choices.len() as i32;
    choices[(index as i32 + direction).rem_euclid(count) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    pub preset: Preset,
    pub fps_limit: FpsLimit,
    pub vsync: bool,
    pub interpolation: bool,
    pub animations: bool,
    pub screen_shake: bool,
    pub particles: ParticleLevel,
    pub explosion_light: bool,
    pub animated_fog: bool,
    pub terrain_rate: TerrainRate,
    pub show_stats: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        GraphicsSettings::for_preset(Preset::Balanced, IS_WEB)
    }
}

impl GraphicsSettings {
    pub fn for_preset(preset: Preset, web: bool) -> GraphicsSettings {
        let mut settings = GraphicsSettings {
            preset: Preset::Balanced,
            fps_limit: if web {
                FpsLimit::Display
            } else {
                FpsLimit::Fps60
            },
            vsync: true,
            interpolation: false,
            animations: true,
            screen_shake: true,
            particles: ParticleLevel::Reduced,
            explosion_light: false,
            animated_fog: true,
            terrain_rate: TerrainRate::EveryFrame,
            show_stats: false,
        };
        settings.choose_preset(preset, web);
        settings
    }

    pub fn choose_preset(&mut self, preset: Preset, web: bool) {
        use FpsLimit::{Fps30, Fps60, Fps120, Unlimited};
        use ParticleLevel::{Many, Normal, Reduced};
        let (fps, interpolation, animations, shake, particles, light, fog, terrain) = match preset {
            Preset::Custom => {
                self.preset = preset;
                return;
            }
            Preset::Economy => (
                Fps30,
                false,
                true,
                false,
                ParticleLevel::None,
                false,
                false,
                TerrainRate::ThirtyHz,
            ),
            Preset::Balanced => (
                Fps60,
                false,
                true,
                true,
                Reduced,
                false,
                true,
                TerrainRate::EveryFrame,
            ),
            Preset::Quality => (
                Fps120,
                true,
                true,
                true,
                Normal,
                false,
                true,
                TerrainRate::EveryFrame,
            ),
            Preset::Ultra => (
                Unlimited,
                true,
                true,
                true,
                Many,
                true,
                true,
                TerrainRate::EveryFrame,
            ),
        };
        self.preset = preset;
        self.fps_limit = match (web, fps) {
            (true, Fps30) => Fps30,
            (true, _) => FpsLimit::Display,
            (false, fps) => fps,
        };
        self.interpolation = interpolation;
        self.animations = animations;
        self.screen_shake = shake;
        self.particles = particles;
        self.explosion_light = light;
        self.animated_fog = fog;
        self.terrain_rate = terrain;
    }

    pub fn sanitized(mut self, web: bool) -> GraphicsSettings {
        if !FpsLimit::choices(web).contains(&self.fps_limit) {
            self.fps_limit = if web {
                FpsLimit::Display
            } else {
                FpsLimit::Fps60
            };
        }
        self
    }

    pub fn terrain_interval(&self) -> Option<f32> {
        match self.terrain_rate {
            TerrainRate::EveryFrame => None,
            TerrainRate::ThirtyHz => Some(crate::upload::THIRTY_HZ_SECONDS),
        }
    }

    pub fn value_label(&self, option: GraphicsOption) -> String {
        match option {
            GraphicsOption::FpsLimit => tr(self.fps_limit.label()).to_string(),
            GraphicsOption::Vsync => yes_no(self.vsync),
            GraphicsOption::Interpolation => yes_no(self.interpolation),
            GraphicsOption::Animations => yes_no(self.animations),
            GraphicsOption::ScreenShake => yes_no(self.screen_shake),
            GraphicsOption::Particles => tr(self.particles.label()).to_string(),
            GraphicsOption::ExplosionLight => yes_no(self.explosion_light),
            GraphicsOption::AnimatedFog => yes_no(self.animated_fog),
            GraphicsOption::TerrainRate => match self.terrain_rate {
                TerrainRate::EveryFrame => tr("Chaque image").to_string(),
                TerrainRate::ThirtyHz => tr("30 Hz").to_string(),
            },
        }
    }

    pub fn step(&mut self, option: GraphicsOption, direction: i32, web: bool) {
        match option {
            GraphicsOption::FpsLimit => {
                self.fps_limit = cycled(FpsLimit::choices(web), self.fps_limit, direction);
            }
            GraphicsOption::Vsync => self.vsync = !self.vsync,
            GraphicsOption::Interpolation => self.interpolation = !self.interpolation,
            GraphicsOption::Animations => self.animations = !self.animations,
            GraphicsOption::ScreenShake => self.screen_shake = !self.screen_shake,
            GraphicsOption::Particles => {
                self.particles = cycled(&PARTICLE_LEVELS, self.particles, direction);
            }
            GraphicsOption::ExplosionLight => self.explosion_light = !self.explosion_light,
            GraphicsOption::AnimatedFog => self.animated_fog = !self.animated_fog,
            GraphicsOption::TerrainRate => {
                self.terrain_rate = cycled(&TERRAIN_RATES, self.terrain_rate, direction);
            }
        }
        if option.changes_preset() {
            self.preset = Preset::Custom;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(settings: &GraphicsSettings) -> Vec<String> {
        ALL_OPTIONS
            .iter()
            .map(|option| settings.value_label(*option))
            .collect()
    }

    #[test]
    fn balanced_is_the_default() {
        let defaults = GraphicsSettings::for_preset(Preset::Balanced, false);
        assert_eq!(defaults.fps_limit, FpsLimit::Fps60);
        assert!(!defaults.interpolation && defaults.animations && defaults.screen_shake);
        assert_eq!(defaults.particles, ParticleLevel::Reduced);
        assert!(!defaults.explosion_light && defaults.animated_fog);
        assert_eq!(defaults.terrain_rate, TerrainRate::EveryFrame);
        assert!(defaults.vsync && !defaults.show_stats);
    }

    #[test]
    fn economy_turns_the_costly_options_off_and_keeps_animations() {
        let economy = GraphicsSettings::for_preset(Preset::Economy, false);
        assert_eq!(economy.preset, Preset::Economy);
        assert_eq!(economy.fps_limit, FpsLimit::Fps30);
        assert!(!economy.interpolation && economy.animations && !economy.screen_shake);
        assert_eq!(economy.particles, ParticleLevel::None);
        assert!(!economy.explosion_light && !economy.animated_fog);
        assert_eq!(economy.terrain_rate, TerrainRate::ThirtyHz);
    }

    #[test]
    fn quality_adds_interpolation_and_ultra_adds_the_light() {
        let quality = GraphicsSettings::for_preset(Preset::Quality, false);
        assert_eq!(quality.fps_limit, FpsLimit::Fps120);
        assert!(quality.interpolation && !quality.explosion_light);
        assert_eq!(quality.particles, ParticleLevel::Normal);
        let ultra = GraphicsSettings::for_preset(Preset::Ultra, false);
        assert_eq!(ultra.fps_limit, FpsLimit::Unlimited);
        assert!(ultra.interpolation && ultra.explosion_light);
        assert_eq!(ultra.particles, ParticleLevel::Many);
    }

    #[test]
    fn web_presets_follow_the_display_except_economy() {
        for preset in [Preset::Balanced, Preset::Quality, Preset::Ultra] {
            assert_eq!(
                GraphicsSettings::for_preset(preset, true).fps_limit,
                FpsLimit::Display
            );
        }
        assert_eq!(
            GraphicsSettings::for_preset(Preset::Economy, true).fps_limit,
            FpsLimit::Fps30
        );
    }

    #[test]
    fn choosing_a_preset_keeps_vsync_and_stats() {
        let mut settings = GraphicsSettings {
            vsync: false,
            show_stats: true,
            ..GraphicsSettings::default()
        };
        settings.choose_preset(Preset::Ultra, false);
        assert!(!settings.vsync && settings.show_stats);
        assert_eq!(settings.preset, Preset::Ultra);
    }

    #[test]
    fn changing_an_option_switches_to_custom() {
        for option in ALL_OPTIONS {
            let mut settings = GraphicsSettings::for_preset(Preset::Quality, false);
            let before = settings;
            settings.step(option, 1, false);
            assert_ne!(settings, before, "{option:?}");
            let expected = if option.changes_preset() {
                Preset::Custom
            } else {
                Preset::Quality
            };
            assert_eq!(settings.preset, expected, "{option:?}");
        }
    }

    #[test]
    fn custom_preset_choice_keeps_values() {
        let mut settings = GraphicsSettings::for_preset(Preset::Ultra, false);
        let before = settings;
        settings.choose_preset(Preset::Custom, false);
        assert_eq!(settings.preset, Preset::Custom);
        assert_eq!(
            GraphicsSettings {
                preset: Preset::Ultra,
                ..settings
            },
            before
        );
    }

    #[test]
    fn cycling_wraps_in_both_directions() {
        let mut settings = GraphicsSettings::for_preset(Preset::Balanced, false);
        settings.step(GraphicsOption::FpsLimit, -1, false);
        assert_eq!(settings.fps_limit, FpsLimit::Fps30);
        settings.step(GraphicsOption::FpsLimit, -1, false);
        assert_eq!(settings.fps_limit, FpsLimit::Unlimited);
        settings.step(GraphicsOption::FpsLimit, 1, false);
        assert_eq!(settings.fps_limit, FpsLimit::Fps30);
        settings.step(GraphicsOption::Particles, 1, false);
        assert_eq!(settings.particles, ParticleLevel::Normal);
    }

    #[test]
    fn web_offers_display_and_thirty_only() {
        assert_eq!(
            FpsLimit::choices(true),
            [FpsLimit::Display, FpsLimit::Fps30]
        );
        assert!(!options(true).contains(&GraphicsOption::Vsync));
        assert!(options(false).contains(&GraphicsOption::Vsync));
        let mut settings = GraphicsSettings::for_preset(Preset::Balanced, true);
        settings.step(GraphicsOption::FpsLimit, 1, true);
        assert_eq!(settings.fps_limit, FpsLimit::Fps30);
        settings.step(GraphicsOption::FpsLimit, 1, true);
        assert_eq!(settings.fps_limit, FpsLimit::Display);
    }

    #[test]
    fn stored_limit_from_another_platform_is_replaced() {
        let native = GraphicsSettings {
            fps_limit: FpsLimit::Fps144,
            ..GraphicsSettings::default()
        };
        assert_eq!(native.sanitized(true).fps_limit, FpsLimit::Display);
        assert_eq!(native.sanitized(false).fps_limit, FpsLimit::Fps144);
        let web = GraphicsSettings {
            fps_limit: FpsLimit::Display,
            ..GraphicsSettings::default()
        };
        assert_eq!(web.sanitized(false).fps_limit, FpsLimit::Fps60);
    }

    #[test]
    fn frame_cap_values() {
        assert_eq!(FpsLimit::Unlimited.native_target(), 0);
        assert_eq!(FpsLimit::Fps144.native_target(), 144);
        assert_eq!(FpsLimit::Fps30.web_frame_divisor(), 2);
        assert_eq!(FpsLimit::Display.web_frame_divisor(), 1);
    }

    #[test]
    fn particle_budgets_grow_with_the_level() {
        let counts: Vec<usize> = PARTICLE_LEVELS.iter().map(|l| l.per_explosion()).collect();
        let caps: Vec<usize> = PARTICLE_LEVELS.iter().map(|l| l.cap()).collect();
        assert_eq!(counts, [0, 9, 24, 60]);
        assert_eq!(caps, [0, 200, 600, 2000]);
    }

    #[test]
    fn blast_grains_follow_the_radius_within_bounds() {
        let normal = ParticleLevel::Normal;
        assert_eq!(normal.for_blast(0), 2);
        assert_eq!(normal.for_blast(5), 12);
        assert_eq!(normal.for_blast(48), 24);
        for radius in [0, 1, 48] {
            assert_eq!(ParticleLevel::None.for_blast(radius), 0);
        }
    }

    #[test]
    fn every_option_has_text_and_a_value() {
        let settings = GraphicsSettings::default();
        for option in ALL_OPTIONS {
            assert!(!option.label().is_empty());
            assert!(!option.help().is_empty());
            assert!(!settings.value_label(option).is_empty());
        }
        assert_eq!(values(&settings).len(), 9);
    }

    #[test]
    fn options_follow_the_menu_order() {
        assert_eq!(
            options(false),
            [
                GraphicsOption::FpsLimit,
                GraphicsOption::Vsync,
                GraphicsOption::Particles,
                GraphicsOption::Animations,
                GraphicsOption::ScreenShake,
                GraphicsOption::Interpolation,
                GraphicsOption::ExplosionLight,
                GraphicsOption::AnimatedFog,
                GraphicsOption::TerrainRate,
            ]
        );
    }

    #[test]
    fn thirty_hz_gives_an_interval() {
        let mut settings = GraphicsSettings::default();
        assert_eq!(settings.terrain_interval(), None);
        settings.step(GraphicsOption::TerrainRate, 1, false);
        assert!(settings.terrain_interval().is_some());
    }

    #[test]
    fn vsync_is_not_offered_on_a_phone() {
        assert!(options_on(false, false).contains(&GraphicsOption::Vsync));
        assert!(!options_on(false, true).contains(&GraphicsOption::Vsync));
        assert!(!options_on(true, false).contains(&GraphicsOption::Vsync));
    }
}
