use sf_core::IRect;
use sf_game::{Buttons, Game, GameSettings, MapSize, Phase, TickInput};
use sf_sim::{Material, World};

pub fn flat_map_of(size: MapSize) -> World {
    let (width, height) = size.dimensions();
    let mut world = World::new(width, height, 11);
    fill(
        &mut world,
        IRect::new(0, height - 70, width - 1, height - 1),
        Material::Rock,
    );
    world
}

pub fn flat_map() -> World {
    flat_map_of(MapSize::Medium)
}

pub fn fill(world: &mut World, rect: IRect, mat: Material) {
    for y in rect.min_y..=rect.max_y {
        for x in rect.min_x..=rect.max_x {
            world.place(x, y, mat);
        }
    }
}

pub fn calm_settings() -> GameSettings {
    GameSettings {
        wind: false,
        ..GameSettings::default()
    }
}

pub fn idle() -> TickInput {
    TickInput::default()
}

pub fn held(buttons: Buttons) -> TickInput {
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

pub fn step_until(game: &mut Game, limit: u32, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..limit {
        if done(game) {
            return true;
        }
        game.step(&idle());
    }
    done(game)
}

pub fn to_phase(game: &mut Game, phase: Phase) {
    assert!(
        step_until(game, 5000, |game| game.phase() == phase),
        "never reached {phase:?}"
    );
}
