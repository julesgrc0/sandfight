use sf_core::IVec2;
use sf_game::{Game, GameSettings, TickInput};
use sf_sim::{Cell, Material, World};

pub fn arena() -> World {
    let mut world = World::new(160, 90, 1);
    for y in 70..90 {
        for x in 0..160 {
            world.set(x, y, Cell::spawn(Material::Rock, x, y, 0));
        }
    }
    world
}

pub fn game_in_action() -> Game {
    let mut game = Game::with_spawns(
        GameSettings::default(),
        2,
        &arena(),
        1,
        &[
            IVec2 { x: 30, y: 60 },
            IVec2 { x: 50, y: 60 },
            IVec2 { x: 100, y: 60 },
            IVec2 { x: 120, y: 60 },
        ],
    );
    let idle = TickInput::default();
    for _ in 0..5000 {
        if game.active_unit().is_some() && game.phase() == sf_game::Phase::Action {
            break;
        }
        game.step(&idle);
    }
    game
}
