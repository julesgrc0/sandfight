use crate::controls::BattleControls;
use crate::input::FrameInput;
use crate::test_game::{game_in_action, park_beside_active};
use crate::touch::{PadContext, PadControl, TouchPoint, TouchTracker, pad_layout};
use sf_game::{Game, TickInput, VehicleKind};

struct Thumb {
    tracker: TouchTracker,
    controls: BattleControls,
}

impl Thumb {
    fn new(game: &Game) -> Thumb {
        let mut controls = BattleControls::new();
        controls.input(&FrameInput::default(), None, game);
        Thumb {
            tracker: TouchTracker::default(),
            controls,
        }
    }

    fn frame(&mut self, game: &mut Game, pressing: bool) {
        let layout = pad_layout((844, 390), 36, 72);
        let context = PadContext {
            layout: &layout,
            blocked: None,
            fuse_seconds: 3,
            digging: false,
            seconds: 1.0 / 60.0,
        };
        let center = layout
            .face
            .button_center(PadControl::Square)
            .expect("square");
        let finger = TouchPoint {
            id: 1,
            position: center,
        };
        let points = if pressing { vec![finger] } else { Vec::new() };
        let touch = self.tracker.update(&points, Some(&context));
        let frame = FrameInput {
            actions_down: touch.actions_down,
            actions_pressed: touch.actions_pressed,
            ..FrameInput::default()
        };
        let input: TickInput = self.controls.input(&frame, None, game);
        game.step(&input);
    }

    fn tap(&mut self, game: &mut Game) {
        self.frame(game, true);
        self.frame(game, false);
    }
}

#[test]
fn one_tap_boards_and_one_tap_leaves() {
    for kind in [
        VehicleKind::Tank,
        VehicleKind::Borer,
        VehicleKind::Helicopter,
    ] {
        let mut game = game_in_action();
        park_beside_active(&mut game, kind);
        let unit = game.active_unit().expect("active unit");
        let mut thumb = Thumb::new(&game);
        thumb.tap(&mut game);
        assert!(game.vehicle_of(unit).is_some(), "{kind:?}");
        for _ in 0..20 {
            thumb.frame(&mut game, false);
        }
        thumb.tap(&mut game);
        for _ in 0..2000 {
            if game.vehicle_of(unit).is_none() {
                break;
            }
            thumb.frame(&mut game, false);
        }
        assert!(game.vehicle_of(unit).is_none(), "{kind:?}");
    }
}
