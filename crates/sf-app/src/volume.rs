use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Volume {
    Muted,
    Quarter,
    Half,
    #[default]
    ThreeQuarters,
    Full,
}

pub const VOLUME_CHOICES: [Volume; 5] = [
    Volume::Muted,
    Volume::Quarter,
    Volume::Half,
    Volume::ThreeQuarters,
    Volume::Full,
];

impl Volume {
    pub fn label(self) -> &'static str {
        match self {
            Volume::Muted => "Coupé",
            Volume::Quarter => "25 %",
            Volume::Half => "50 %",
            Volume::ThreeQuarters => "75 %",
            Volume::Full => "100 %",
        }
    }

    pub fn gain(self) -> f32 {
        match self {
            Volume::Muted => 0.0,
            Volume::Quarter => 0.25,
            Volume::Half => 0.5,
            Volume::ThreeQuarters => 0.75,
            Volume::Full => 1.0,
        }
    }

    pub fn stepped(self, direction: i32) -> Volume {
        let index = VOLUME_CHOICES
            .iter()
            .position(|choice| *choice == self)
            .unwrap_or(0) as i32;
        let count = VOLUME_CHOICES.len() as i32;
        VOLUME_CHOICES[(index + direction).rem_euclid(count) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_three_quarters() {
        assert_eq!(Volume::default(), Volume::ThreeQuarters);
        assert_eq!(Volume::default().gain(), 0.75);
    }

    #[test]
    fn labels_and_gains_follow_the_choices() {
        let labels: Vec<_> = VOLUME_CHOICES.iter().map(|volume| volume.label()).collect();
        assert_eq!(labels, ["Coupé", "25 %", "50 %", "75 %", "100 %"]);
        let gains: Vec<_> = VOLUME_CHOICES.iter().map(|volume| volume.gain()).collect();
        assert_eq!(gains, [0.0, 0.25, 0.5, 0.75, 1.0]);
    }

    #[test]
    fn stepping_wraps_in_both_directions() {
        assert_eq!(Volume::Full.stepped(1), Volume::Muted);
        assert_eq!(Volume::Muted.stepped(-1), Volume::Full);
        assert_eq!(Volume::Half.stepped(1), Volume::ThreeQuarters);
        assert_eq!(Volume::Half.stepped(-1), Volume::Quarter);
    }
}
