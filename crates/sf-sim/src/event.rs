use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimEvent {
    Explosion { x: i32, y: i32, radius: i32 },
}
