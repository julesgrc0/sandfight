use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TouchControls {
    #[default]
    Auto,
    Always,
    Never,
}

const CONTROL_CHOICES: [TouchControls; 3] = [
    TouchControls::Auto,
    TouchControls::Always,
    TouchControls::Never,
];

impl TouchControls {
    pub fn label(self) -> &'static str {
        match self {
            TouchControls::Auto => "Auto",
            TouchControls::Always => "Toujours",
            TouchControls::Never => "Jamais",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PadOpacity {
    Low,
    #[default]
    Medium,
    High,
}

const OPACITY_CHOICES: [PadOpacity; 3] = [PadOpacity::Low, PadOpacity::Medium, PadOpacity::High];

impl PadOpacity {
    pub fn label(self) -> &'static str {
        match self {
            PadOpacity::Low => "Faible",
            PadOpacity::Medium => "Moyenne",
            PadOpacity::High => "Forte",
        }
    }

    pub fn resting_alpha(self) -> f32 {
        match self {
            PadOpacity::Low => 0.25,
            PadOpacity::Medium => 0.4,
            PadOpacity::High => 0.55,
        }
    }

    pub fn pressed_alpha(self) -> f32 {
        match self {
            PadOpacity::Low => 0.45,
            PadOpacity::Medium => 0.6,
            PadOpacity::High => 0.8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchOption {
    Controls,
    Opacity,
}

pub const TOUCH_OPTIONS: [TouchOption; 2] = [TouchOption::Controls, TouchOption::Opacity];

impl TouchOption {
    pub fn label(self) -> &'static str {
        match self {
            TouchOption::Controls => "Commandes tactiles",
            TouchOption::Opacity => "Opacité",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            TouchOption::Controls => {
                "Auto affiche la manette au premier toucher et la masque au clavier"
            }
            TouchOption::Opacity => "Transparence de la manette virtuelle",
        }
    }
}

fn cycled<T: Copy + PartialEq>(choices: &[T], current: T, direction: i32) -> T {
    let Some(index) = choices.iter().position(|choice| *choice == current) else {
        return choices[0];
    };
    let count = choices.len() as i32;
    choices[(index as i32 + direction).rem_euclid(count) as usize]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TouchSettings {
    pub controls: TouchControls,
    pub opacity: PadOpacity,
}

impl TouchSettings {
    pub fn step(&mut self, option: TouchOption, direction: i32) {
        match option {
            TouchOption::Controls => {
                self.controls = cycled(&CONTROL_CHOICES, self.controls, direction);
            }
            TouchOption::Opacity => {
                self.opacity = cycled(&OPACITY_CHOICES, self.opacity, direction);
            }
        }
    }

    pub fn value_label(&self, option: TouchOption) -> &'static str {
        match option {
            TouchOption::Controls => self.controls.label(),
            TouchOption::Opacity => self.opacity.label(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_auto_and_medium() {
        let settings = TouchSettings::default();
        assert_eq!(settings.controls, TouchControls::Auto);
        assert_eq!(settings.opacity, PadOpacity::Medium);
    }

    #[test]
    fn controls_cycle_both_ways() {
        let mut settings = TouchSettings::default();
        settings.step(TouchOption::Controls, 1);
        assert_eq!(settings.controls, TouchControls::Always);
        settings.step(TouchOption::Controls, 1);
        settings.step(TouchOption::Controls, 1);
        assert_eq!(settings.controls, TouchControls::Auto);
        settings.step(TouchOption::Controls, -1);
        assert_eq!(settings.controls, TouchControls::Never);
    }

    #[test]
    fn opacity_cycles_and_labels_are_french() {
        let mut settings = TouchSettings::default();
        settings.step(TouchOption::Opacity, 1);
        assert_eq!(settings.value_label(TouchOption::Opacity), "Forte");
        settings.step(TouchOption::Opacity, 1);
        assert_eq!(settings.value_label(TouchOption::Opacity), "Faible");
        assert_eq!(settings.value_label(TouchOption::Controls), "Auto");
    }

    #[test]
    fn pressed_is_more_opaque_than_resting() {
        for opacity in OPACITY_CHOICES {
            assert!(opacity.pressed_alpha() > opacity.resting_alpha());
            assert!(opacity.pressed_alpha() <= 1.0);
        }
        assert_eq!(PadOpacity::Medium.pressed_alpha(), 0.6);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let parsed: TouchSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, TouchSettings::default());
        let parsed: TouchSettings = serde_json::from_str("{\"controls\":\"Never\"}").unwrap();
        assert_eq!(parsed.controls, TouchControls::Never);
        assert_eq!(parsed.opacity, PadOpacity::Medium);
    }

    #[test]
    fn round_trips_through_json() {
        let settings = TouchSettings {
            controls: TouchControls::Always,
            opacity: PadOpacity::High,
        };
        let text = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<TouchSettings>(&text).unwrap(),
            settings
        );
    }
}
