use sf_core::{Fx, ease_toward};

fn least() -> Fx {
    Fx::from_ratio(1, 360)
}

fn rate() -> Fx {
    Fx::from_ratio(1, 8)
}

fn run(from: Fx, goal: Fx) -> Vec<Fx> {
    let mut speeds = vec![from];
    let mut speed = from;
    while speed != goal {
        speed = ease_toward(speed, goal, least(), rate());
        speeds.push(speed);
        assert!(speeds.len() < 1000);
    }
    speeds
}

#[test]
fn a_start_is_monotone_and_reaches_its_goal() {
    let goal = Fx::from_ratio(1, 3);
    let speeds = run(Fx::ZERO, goal);
    assert!(speeds.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(speeds.last(), Some(&goal));
    assert_eq!(speeds.len() - 1, 35);
}

#[test]
fn a_stop_brakes_hard_then_softly() {
    let speeds = run(Fx::from_ratio(1, 3), Fx::ZERO);
    let steps: Vec<Fx> = speeds.windows(2).map(|pair| pair[0] - pair[1]).collect();
    assert!(
        steps
            .windows(2)
            .all(|pair| pair[0] >= pair[1] || pair[1] == steps[steps.len() - 1])
    );
    assert_eq!(speeds.len() - 1, 21);
}

#[test]
fn a_start_is_soft_at_both_ends() {
    let speeds = run(Fx::ZERO, Fx::from_ratio(1, 3));
    let steps: Vec<Fx> = speeds.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let widest = steps.iter().copied().max().expect("steps");
    assert!(steps[0] < widest);
    assert!(steps[steps.len() - 2] < widest);
}

#[test]
fn both_directions_match() {
    let goal = Fx::from_ratio(1, 3);
    let forward = run(Fx::ZERO, goal);
    let back = run(Fx::ZERO, -goal);
    assert_eq!(
        back,
        forward.iter().map(|&speed| -speed).collect::<Vec<_>>()
    );
    assert_eq!(ease_toward(goal, goal, least(), rate()), goal);
}
