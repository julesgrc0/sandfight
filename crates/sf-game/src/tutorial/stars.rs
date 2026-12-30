use crate::settings::GameSettings;

pub const MAX_STARS: u8 = 3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Par {
    Shots { three: u8, two: u8 },
    Seconds { three: u16, two: u16 },
}

impl Par {
    pub fn stars(self, shots: u8, ticks: u32) -> u8 {
        match self {
            Par::Shots { three, two } => ranked(shots, three, two),
            Par::Seconds { three, two } => ranked(
                ticks,
                GameSettings::ticks(u32::from(three)),
                GameSettings::ticks(u32::from(two)),
            ),
        }
    }
}

fn ranked<T: PartialOrd>(spent: T, three: T, two: T) -> u8 {
    if spent <= three {
        MAX_STARS
    } else if spent <= two {
        MAX_STARS - 1
    } else {
        1
    }
}
