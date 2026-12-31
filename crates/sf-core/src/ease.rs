use crate::Fx;

pub fn ease_toward(speed: Fx, goal: Fx, least: Fx, rate: Fx) -> Fx {
    let gap = goal - speed;
    let step = least + rate * speed.abs().min(gap.abs());
    if step >= gap.abs() {
        goal
    } else if goal > speed {
        speed + step
    } else {
        speed - step
    }
}
