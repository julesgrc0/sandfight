use crate::bindings::{Action, Bindings};
use crate::fast_forward::RATES;
use crate::gamepad::cursor_step;
use crate::hud::{HudLayout, menu_slot, menu_weapon};
use crate::input::FrameInput;
use crate::layout::Rect;
use crate::nav::{Dir, Zone, move_focus};
use crate::spectator::BarHit;
use sf_core::IVec2;
use sf_game::{Buttons, Command, Game, Phase, TickInput, WeaponKind};

const BUTTON_ACTIONS: [(Action, Buttons); 8] = [
    (Action::Left, Buttons::LEFT),
    (Action::Right, Buttons::RIGHT),
    (Action::AimUp, Buttons::UP),
    (Action::AimDown, Buttons::DOWN),
    (Action::Jump, Buttons::JUMP),
    (Action::Backflip, Buttons::BACKFLIP),
    (Action::Fire, Buttons::FIRE),
    (Action::Precise, Buttons::PRECISE),
];

const CHOICE_KEYS: [Buttons; 3] = [Buttons::LEFT, Buttons::RIGHT, Buttons::FIRE];

const FUSE_ACTIONS: [(Action, u8); 5] = [
    (Action::Fuse1, 1),
    (Action::Fuse2, 2),
    (Action::Fuse3, 3),
    (Action::Fuse4, 4),
    (Action::Fuse5, 5),
];

#[derive(Default)]
pub struct BattleControls {
    bindings: Bindings,
    previous_active: Option<(u8, u8)>,
    settling: bool,
    stale: Buttons,
    stale_pointer: bool,
    menu_open: bool,
    menu_locked: bool,
    swap: Option<WeaponKind>,
    right_press: Option<RightPress>,
    layout: Option<HudLayout>,
    menu_cursor: Option<usize>,
    pad_step: Option<Dir>,
    watching: bool,
    chat_open: bool,
    choice_buttons: Option<[Rect; 3]>,
    choice_press: Buttons,
    tapped: Buttons,
    pending_commands: Vec<Command>,
    pad_aim: PadAim,
    reticle: Option<Reticle>,
    touch_pointer: bool,
    pointer_moved: bool,
    hover: Option<IVec2>,
}

const CLICK_SLOP: f32 = 4.0;
const RETICLE_CELLS_PER_SECOND: f32 = 120.0;
const RETICLE_START_CELLS: i32 = 40;

#[derive(Clone, Copy, Default)]
struct PadAim {
    stick: (f32, f32),
    fire: bool,
    seconds: f32,
}

#[derive(Clone, Copy)]
struct Reticle {
    weapon: WeaponKind,
    at: (f32, f32),
}

impl Reticle {
    fn cell(self) -> IVec2 {
        IVec2 {
            x: self.at.0.round() as i32,
            y: self.at.1.round() as i32,
        }
    }
}

fn reticle_start(game: &Game) -> (f32, f32) {
    if let Some(target) = game.target() {
        return (target.x as f32, target.y as f32);
    }
    game.active_unit()
        .and_then(|id| game.units().get(usize::from(id)))
        .map_or((0.0, 0.0), |unit| {
            let center = unit.center();
            let ahead = center.x + unit.facing.sign() * RETICLE_START_CELLS;
            (ahead as f32, center.y as f32)
        })
}

fn virtual_actions(frame: &FrameInput, pressed: bool) -> &[Action] {
    if pressed {
        &frame.actions_pressed
    } else {
        &frame.actions_down
    }
}

struct RightPress {
    origin: (f32, f32),
    dragged: bool,
}

impl RightPress {
    fn track(&mut self, mouse: (f32, f32)) {
        let distance = (mouse.0 - self.origin.0).hypot(mouse.1 - self.origin.1);
        self.dragged |= distance >= CLICK_SLOP;
    }
}

impl BattleControls {
    pub fn new() -> BattleControls {
        BattleControls::default()
    }

    pub fn with_bindings(bindings: Bindings) -> BattleControls {
        BattleControls {
            bindings,
            ..BattleControls::default()
        }
    }

    pub fn set_bindings(&mut self, bindings: Bindings) {
        self.bindings = bindings;
    }

    fn pressed(&self, action: Action, frame: &FrameInput) -> bool {
        self.bindings.is_down(action, &frame.pressed)
            || virtual_actions(frame, true).contains(&action)
    }

    fn held(&self, action: Action, frame: &FrameInput) -> bool {
        self.bindings.is_down(action, &frame.down)
            || virtual_actions(frame, false).contains(&action)
    }

    pub fn zoom_steps(&self, frame: &FrameInput) -> i32 {
        let pressed = |action| self.pressed(action, frame);
        i32::from(pressed(Action::ZoomIn)) - i32::from(pressed(Action::ZoomOut))
    }

    pub fn center_requested(&self, frame: &FrameInput) -> bool {
        !self.watching && !self.chat_open && self.pressed(Action::CenterOnUnit, frame)
    }

    pub fn set_watching(&mut self, watching: bool) {
        self.watching = watching;
        if watching {
            self.menu_open = false;
            self.menu_cursor = None;
            self.right_press = None;
        }
    }

    pub fn set_chat_open(&mut self, open: bool) {
        if open {
            self.menu_open = false;
            self.menu_cursor = None;
            self.right_press = None;
        } else if self.chat_open {
            self.reset();
        }
        self.chat_open = open;
    }

    pub fn spectator_step(&self, frame: &FrameInput) -> i32 {
        i32::from(self.pressed(Action::Right, frame)) - i32::from(self.pressed(Action::Left, frame))
    }

    pub fn spectator_auto(&self, frame: &FrameInput) -> bool {
        self.pressed(Action::Fire, frame) || self.pressed(Action::Jump, frame)
    }

    pub fn speed_choice(&self, frame: &FrameInput) -> Option<u32> {
        FUSE_ACTIONS
            .into_iter()
            .find(|(action, fuse)| {
                RATES.contains(&u32::from(*fuse)) && self.pressed(*action, frame)
            })
            .map(|(_, fuse)| u32::from(fuse))
    }

    pub fn speed_step(&self, frame: &FrameInput) -> i32 {
        i32::from(self.pressed(Action::AimUp, frame))
            - i32::from(self.pressed(Action::AimDown, frame))
    }

    pub fn held_bar_buttons(&self, frame: &FrameInput, speed: u32) -> Vec<BarHit> {
        let down = |action| self.held(action, frame) || self.pressed(action, frame);
        let chosen = FUSE_ACTIONS
            .into_iter()
            .find(|(action, fuse)| RATES.contains(&u32::from(*fuse)) && down(*action))
            .map(|(_, fuse)| u32::from(fuse))
            .or_else(|| (down(Action::AimUp) || down(Action::AimDown)).then_some(speed));
        [
            down(Action::Left).then_some(BarHit::Previous),
            down(Action::Right).then_some(BarHit::Next),
            (down(Action::Fire) || down(Action::Jump)).then_some(BarHit::Auto),
            chosen.map(BarHit::Speed),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn reset(&mut self) {
        self.settling = true;
        self.menu_open = false;
        self.right_press = None;
        self.menu_cursor = None;
        self.reticle = None;
        self.pointer_moved = false;
        self.hover = None;
        self.pad_aim = PadAim::default();
        self.choice_press = Buttons::empty();
        self.tapped = Buttons::empty();
        self.pending_commands.clear();
    }

    pub fn lock_menu(&mut self, locked: bool) {
        self.menu_locked = locked;
        self.menu_open &= !locked;
    }

    pub fn set_swap(&mut self, swap: Option<WeaponKind>) {
        self.swap = swap;
    }

    fn ask_for_weapons(&mut self, commands: &mut Vec<Command>) {
        match self.swap.filter(|_| self.menu_locked) {
            Some(weapon) => commands.push(Command::SelectWeapon(weapon)),
            None => self.menu_open = !self.menu_open,
        }
    }

    pub fn set_choice_buttons(&mut self, buttons: Option<[Rect; 3]>) {
        self.choice_buttons = buttons;
    }

    pub fn tick_buttons(&mut self, held: Buttons) -> Buttons {
        held | std::mem::take(&mut self.choice_press) | std::mem::take(&mut self.tapped)
    }

    pub fn forget_taps(&mut self) {
        self.tapped = Buttons::empty();
        self.settling = true;
    }

    pub fn queue_commands(&mut self, commands: Vec<Command>) {
        self.pending_commands.extend(commands);
    }

    pub fn tick_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.pending_commands)
    }

    fn press_choice(&mut self, mouse: (f32, f32)) {
        let Some(buttons) = &self.choice_buttons else {
            return;
        };
        for (rect, key) in buttons.iter().zip(CHOICE_KEYS) {
            if rect.contains(mouse) {
                self.choice_press |= key;
            }
        }
    }

    pub fn pad_menu_step(&mut self, direction: Option<Dir>) {
        self.pad_step = direction;
    }

    pub fn set_pad_aim(&mut self, stick: (f32, f32), fire: bool, seconds: f32) {
        self.pad_aim = PadAim {
            stick,
            fire,
            seconds,
        };
    }

    pub fn reticle(&self) -> Option<IVec2> {
        self.reticle.map(Reticle::cell)
    }

    pub fn set_touch_pointer(&mut self, touch: bool) {
        self.touch_pointer = touch;
    }

    pub fn hovered(&self) -> Option<IVec2> {
        self.reticle().or(self.hover)
    }

    fn follow_pointer(&mut self, frame: &FrameInput, mouse_cell: Option<IVec2>, game: &Game) {
        if self.touch_pointer {
            self.pointer_moved = false;
        } else if frame.mouse_delta != (0.0, 0.0) {
            self.pointer_moved = true;
        }
        let on_hud = self.layout.as_ref().is_some_and(|layout| {
            layout.top_bar.contains(frame.mouse) || layout.weapon_card.contains(frame.mouse)
        });
        self.hover = mouse_cell.filter(|cell| {
            self.pointer_moved
                && !self.menu_open
                && !on_hud
                && game.world().in_bounds(cell.x, cell.y)
        });
    }

    pub fn stick_places_target(&self, game: &Game) -> bool {
        !self.watching
            && !self.chat_open
            && !self.menu_open
            && !game.charging()
            && game.phase() == Phase::Action
            && (game.dive_in_hand().is_some()
                || (game.selected_weapon().spec().aiming.needs_target()
                    && game
                        .active_unit()
                        .is_some_and(|unit| game.vehicle_of(unit).is_none())))
    }

    fn place_with_pad(&mut self, game: &Game, commands: &mut Vec<Command>) {
        let aim = std::mem::take(&mut self.pad_aim);
        if !self.stick_places_target(game) {
            self.reticle = None;
            return;
        }
        let weapon = game.selected_weapon();
        self.reticle = self.reticle.filter(|reticle| reticle.weapon == weapon);
        if self.stale.contains(Buttons::FIRE) {
            return;
        }
        let from = self.reticle.map_or_else(|| reticle_start(game), |r| r.at);
        let bounds = (
            (game.world().width() - 1) as f32,
            (game.world().height() - 1) as f32,
        );
        let at = cursor_step(
            from,
            aim.stick,
            aim.seconds,
            RETICLE_CELLS_PER_SECOND,
            bounds,
        );
        if at != from {
            self.reticle = Some(Reticle { weapon, at });
        }
        if !aim.fire {
            return;
        }
        if let Some(reticle) = self.reticle.take() {
            commands.push(Command::SetTarget(reticle.cell()));
        } else if game.target().is_none() {
            self.reticle = Some(Reticle { weapon, at: from });
        } else {
            return;
        }
        self.stale |= Buttons::FIRE;
    }

    pub fn menu_cursor(&self) -> Option<usize> {
        self.menu_cursor.filter(|_| self.menu_open)
    }

    pub fn menu_open(&self) -> bool {
        self.menu_open
    }

    pub fn set_layout(&mut self, layout: HudLayout) {
        self.layout = Some(layout);
    }

    fn held_buttons(&self, frame: &FrameInput) -> Buttons {
        BUTTON_ACTIONS
            .into_iter()
            .filter(|(action, _)| self.held(*action, frame))
            .fold(Buttons::empty(), |buttons, (_, button)| buttons | button)
    }

    pub fn input(
        &mut self,
        frame: &FrameInput,
        mouse_cell: Option<IVec2>,
        game: &Game,
    ) -> TickInput {
        self.hover = None;
        if self.watching || self.chat_open {
            self.tapped = Buttons::empty();
            return TickInput::default();
        }
        let active = game.active_player().zip(game.active_unit());
        if active != self.previous_active {
            self.previous_active = active;
            self.reset();
        }
        let held = self.held_buttons(frame);
        if std::mem::take(&mut self.settling) {
            self.stale = held - Buttons::PRECISE;
            self.stale_pointer = frame.left_down;
            if !frame.down.is_empty()
                || frame
                    .actions_down
                    .iter()
                    .any(|action| *action != Action::Precise)
                || frame.left_down
                || frame.right_down
            {
                self.tapped = Buttons::empty();
                return TickInput::default();
            }
        }
        let stale_click = self.stale_pointer;
        self.stale_pointer &= frame.left_down;
        let mut commands = Vec::new();
        for (action, fuse) in FUSE_ACTIONS {
            if self.pressed(action, frame) {
                commands.push(Command::SetFuse(fuse));
            }
        }
        if self.pressed(Action::WeaponMenu, frame) {
            self.ask_for_weapons(&mut commands);
        }
        self.track_right_button(frame, &mut commands);
        if matches!(game.phase(), Phase::Retreat | Phase::TimeChoice) {
            self.menu_open = false;
        }
        let aboard = game
            .active_unit()
            .is_some_and(|unit| game.vehicle_of(unit).is_some());
        if aboard {
            self.menu_open = false;
        }
        self.menu_open &= !self.menu_locked;
        self.pad_menu(frame, game, &mut commands);
        self.place_with_pad(game, &mut commands);
        if frame.left_pressed && !stale_click {
            if game.phase() == Phase::TimeChoice {
                self.press_choice(frame.mouse);
            } else {
                self.click(frame.mouse, mouse_cell, game, &mut commands);
            }
        }
        self.menu_open &= !self.menu_locked;
        self.follow_pointer(frame, mouse_cell, game);
        self.stale &= held;
        let buttons = held - self.stale;
        for (action, button) in BUTTON_ACTIONS {
            if buttons.contains(button) && self.pressed(action, frame) {
                self.tapped |= button;
            }
        }
        TickInput { buttons, commands }
    }

    fn pad_menu(&mut self, frame: &FrameInput, game: &Game, commands: &mut Vec<Command>) {
        let step = self.pad_step.take();
        if !self.menu_open {
            self.menu_cursor = None;
            return;
        }
        let selected = menu_slot(game.selected_weapon());
        let cursor = *self.menu_cursor.get_or_insert(selected);
        let Some(layout) = &self.layout else {
            return;
        };
        let zones: Vec<Zone> = layout.weapon_cells.iter().map(Zone::from).collect();
        let cursor = match step {
            Some(direction) => move_focus(&zones, cursor, direction),
            None => cursor,
        };
        self.menu_cursor = Some(cursor);
        if frame.actions_pressed.contains(&Action::Fire)
            && let Some(weapon) = menu_weapon(cursor)
        {
            commands.push(Command::SelectWeapon(weapon));
            self.menu_open = false;
            self.menu_cursor = None;
            self.stale |= Buttons::FIRE;
        }
    }

    fn track_right_button(&mut self, frame: &FrameInput, commands: &mut Vec<Command>) {
        if frame.right_pressed {
            self.right_press = Some(RightPress {
                origin: frame.mouse,
                dragged: false,
            });
        }
        if let Some(press) = &mut self.right_press {
            press.track(frame.mouse);
        }
        if frame.right_released
            && let Some(press) = self.right_press.take()
            && !press.dragged
        {
            self.ask_for_weapons(commands);
        }
    }

    fn click(
        &mut self,
        mouse: (f32, f32),
        mouse_cell: Option<IVec2>,
        game: &Game,
        commands: &mut Vec<Command>,
    ) {
        if self.menu_open {
            let clicked = self.layout.as_ref().and_then(|layout| {
                layout
                    .weapon_cells
                    .iter()
                    .position(|cell| cell.contains(mouse))
            });
            if let Some(weapon) = clicked.and_then(menu_weapon) {
                commands.push(Command::SelectWeapon(weapon));
                self.menu_open = false;
            }
            return;
        }
        if (game.selected_weapon().spec().aiming.needs_target() || game.dive_in_hand().is_some())
            && let Some(cell) = mouse_cell
        {
            commands.push(Command::SetTarget(cell));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::hud_layout;
    use crate::input::Key;
    use crate::test_game::{game_in_action, game_in_time_choice, park_beside_active, press};
    use crate::time_view::choice_buttons;
    use sf_game::Aiming;
    use sf_game::GameEvent;
    use sf_game::VehicleKind;
    use sf_game::tutorial::{Course, Level, Outcome, Subject};

    fn held(keys: &[Key]) -> FrameInput {
        FrameInput {
            down: keys.to_vec(),
            ..FrameInput::default()
        }
    }

    fn pressed(keys: &[Key]) -> FrameInput {
        FrameInput {
            pressed: keys.to_vec(),
            down: keys.to_vec(),
            ..FrameInput::default()
        }
    }

    fn controls_for(game: &Game) -> BattleControls {
        let mut controls = BattleControls::new();
        controls.input(&FrameInput::default(), None, game);
        controls
    }

    fn game_with_target_weapon() -> Game {
        let mut game = game_in_action();
        let select = TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Airstrike)],
        };
        game.step(&select);
        assert_eq!(game.selected_weapon().spec().aiming, Aiming::Target);
        game
    }

    fn click_at(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        }
    }

    fn right_press(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            right_pressed: true,
            right_down: true,
            ..FrameInput::default()
        }
    }

    fn right_hold(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            right_down: true,
            ..FrameInput::default()
        }
    }

    fn right_release(point: (f32, f32)) -> FrameInput {
        FrameInput {
            mouse: point,
            right_released: true,
            ..FrameInput::default()
        }
    }

    #[test]
    fn the_weapon_menu_cannot_open_while_watching() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.set_watching(true);
        controls.input(&pressed(&[Key::Tab]), None, &game);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_release((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
        controls.set_watching(false);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        controls.set_watching(true);
        assert!(!controls.menu_open());
        assert_eq!(controls.menu_cursor(), None);
    }

    #[test]
    fn no_game_input_while_the_quick_chat_menu_is_open() {
        let game = game_with_target_weapon();
        let mut controls = controls_for(&game);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        controls.set_chat_open(true);
        assert!(!controls.menu_open());
        assert_eq!(controls.menu_cursor(), None);
        let busy = FrameInput {
            down: vec![Key::Left, Key::Space, Key::Enter, Key::Num3],
            pressed: vec![Key::Num3, Key::Space],
            actions_down: vec![Action::Fire, Action::Jump],
            actions_pressed: vec![Action::Fuse3, Action::Fire, Action::WeaponMenu],
            mouse: (50.0, 50.0),
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        };
        let cell = Some(IVec2 { x: 10, y: 10 });
        assert_eq!(controls.input(&busy, cell, &game), TickInput::default());
        assert!(!controls.menu_open());
        controls.set_chat_open(false);
        assert_eq!(controls.input(&busy, cell, &game), TickInput::default());
        assert_eq!(
            controls.input(&held(&[Key::Space]), cell, &game),
            TickInput::default()
        );
        let released = controls.input(&FrameInput::default(), cell, &game);
        assert_eq!(released, TickInput::default());
        let fire = controls.input(&held(&[Key::Space]), cell, &game);
        assert!(fire.buttons.contains(Buttons::FIRE));
    }

    #[test]
    fn no_game_input_is_sent_while_watching() {
        let game = game_with_target_weapon();
        let mut controls = controls_for(&game);
        controls.set_watching(true);
        let busy = FrameInput {
            down: vec![Key::Left, Key::Space, Key::Enter],
            actions_down: vec![Action::Fire, Action::Jump],
            actions_pressed: vec![Action::Fuse3, Action::Fire],
            mouse: (50.0, 50.0),
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        };
        let cell = Some(IVec2 { x: 10, y: 10 });
        assert_eq!(controls.input(&busy, cell, &game), TickInput::default());
        assert_eq!(
            controls.input(&virtual_pressed(&[Action::Fuse1]), None, &game),
            TickInput::default()
        );
    }

    #[test]
    fn keys_held_in_the_stands_sink_their_bar_button() {
        let game = game_in_action();
        let controls = controls_for(&game);
        let cases = [
            (Key::Left, BarHit::Previous),
            (Key::Right, BarHit::Next),
            (Key::Space, BarHit::Auto),
            (Key::Enter, BarHit::Auto),
            (Key::Num3, BarHit::Speed(3)),
            (Key::Up, BarHit::Speed(2)),
        ];
        for (key, expected) in cases {
            assert_eq!(
                controls.held_bar_buttons(&held(&[key]), 2),
                [expected],
                "{key:?}"
            );
            assert_eq!(controls.held_bar_buttons(&pressed(&[key]), 2), [expected]);
        }
        assert!(
            controls
                .held_bar_buttons(&FrameInput::default(), 2)
                .is_empty()
        );
    }

    #[test]
    fn spectator_navigation_reads_the_bound_actions() {
        let game = game_in_action();
        let controls = controls_for(&game);
        assert_eq!(controls.spectator_step(&pressed(&[Key::Left])), -1);
        assert_eq!(controls.spectator_step(&pressed(&[Key::Right])), 1);
        assert_eq!(
            controls.spectator_step(&virtual_pressed(&[Action::Left])),
            -1
        );
        assert_eq!(controls.spectator_step(&held(&[Key::Right])), 0);
        assert_eq!(controls.spectator_step(&FrameInput::default()), 0);
        assert!(controls.spectator_auto(&pressed(&[Key::Space])));
        assert!(controls.spectator_auto(&virtual_pressed(&[Action::Jump])));
        assert!(!controls.spectator_auto(&held(&[Key::Space])));
        assert!(!controls.spectator_auto(&pressed(&[Key::Left])));
    }

    #[test]
    fn right_click_toggles_menu_on_release_only() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&right_press((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
        controls.input(&right_release((102.0, 101.0)), None, &game);
        assert!(controls.menu_open());
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_release((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn a_locked_weapon_menu_never_opens() {
        let game = game_with_target_weapon();
        let mut controls = controls_for(&game);
        controls.lock_menu(true);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
        controls.input(&right_press((50.0, 50.0)), None, &game);
        controls.input(&right_release((50.0, 50.0)), None, &game);
        assert!(!controls.menu_open());
        controls.lock_menu(false);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
    }

    #[test]
    fn right_drag_never_toggles_menu() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_hold((110.0, 100.0)), None, &game);
        controls.input(&right_release((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_release((140.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn keys_map_to_buttons() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let cases = [
            (Key::Left, Buttons::LEFT),
            (Key::A, Buttons::LEFT),
            (Key::Right, Buttons::RIGHT),
            (Key::D, Buttons::RIGHT),
            (Key::Up, Buttons::UP),
            (Key::W, Buttons::UP),
            (Key::Down, Buttons::DOWN),
            (Key::S, Buttons::DOWN),
            (Key::Enter, Buttons::JUMP),
            (Key::Q, Buttons::BACKFLIP),
            (Key::Backspace, Buttons::BACKFLIP),
            (Key::Space, Buttons::FIRE),
            (Key::LeftShift, Buttons::PRECISE),
            (Key::RightShift, Buttons::PRECISE),
        ];
        for (key, button) in cases {
            assert_eq!(controls.input(&held(&[key]), None, &game).buttons, button);
        }
        let both = controls.input(&held(&[Key::Left, Key::Space]), None, &game);
        assert_eq!(both.buttons, Buttons::LEFT | Buttons::FIRE);
    }

    fn virtual_held(actions: &[Action]) -> FrameInput {
        FrameInput {
            actions_down: actions.to_vec(),
            ..FrameInput::default()
        }
    }

    fn virtual_pressed(actions: &[Action]) -> FrameInput {
        FrameInput {
            actions_down: actions.to_vec(),
            actions_pressed: actions.to_vec(),
            ..FrameInput::default()
        }
    }

    #[test]
    fn virtual_actions_map_to_buttons_like_keys() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let cases = [
            (Action::Left, Buttons::LEFT),
            (Action::Right, Buttons::RIGHT),
            (Action::AimUp, Buttons::UP),
            (Action::AimDown, Buttons::DOWN),
            (Action::Jump, Buttons::JUMP),
            (Action::Backflip, Buttons::BACKFLIP),
            (Action::Fire, Buttons::FIRE),
            (Action::Precise, Buttons::PRECISE),
        ];
        for (action, button) in cases {
            let input = controls.input(&virtual_held(&[action]), None, &game);
            assert_eq!(input.buttons, button);
        }
        let both = controls.input(&virtual_held(&[Action::Left, Action::Fire]), None, &game);
        assert_eq!(both.buttons, Buttons::LEFT | Buttons::FIRE);
    }

    #[test]
    fn a_trigger_held_on_keys_or_virtual_buttons_empties_the_machine_gun() {
        for frame in [held(&[Key::Space]), virtual_held(&[Action::Fire])] {
            let mut game = game_in_action();
            game.step(&TickInput {
                commands: vec![Command::SelectWeapon(WeaponKind::MachineGun)],
                ..TickInput::default()
            });
            let mut controls = controls_for(&game);
            controls.input(&FrameInput::default(), None, &game);
            for _ in 0..160 {
                let input = controls.input(&frame, None, &game);
                game.step(&input);
            }
            assert_eq!(game.shots_left(), 0);
        }
    }

    #[test]
    fn virtual_pressed_actions_set_fuse_and_toggle_menu() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let fuse = controls.input(&virtual_pressed(&[Action::Fuse4]), None, &game);
        assert_eq!(fuse.commands, [Command::SetFuse(4)]);
        let held = controls.input(&virtual_held(&[Action::Fuse4]), None, &game);
        assert!(held.commands.is_empty());
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        controls.input(&virtual_held(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn virtual_zoom_actions_step_the_camera() {
        let game = game_in_action();
        let controls = controls_for(&game);
        assert_eq!(controls.zoom_steps(&virtual_pressed(&[Action::ZoomIn])), 1);
        assert_eq!(
            controls.zoom_steps(&virtual_pressed(&[Action::ZoomOut])),
            -1
        );
        assert_eq!(controls.zoom_steps(&virtual_held(&[Action::ZoomIn])), 0);
    }

    #[test]
    fn fuse_and_select_are_sent_once() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let first = controls.input(&pressed(&[Key::Num3]), None, &game);
        assert_eq!(first.commands, [Command::SetFuse(3)]);
        let second = controls.input(&held(&[Key::Num3]), None, &game);
        assert!(second.commands.is_empty());
        controls.set_layout(hud_layout((1280, 720), 2));
        let layout = hud_layout((1280, 720), 2);
        let tab = controls.input(&pressed(&[Key::Tab]), None, &game);
        assert!(tab.commands.is_empty());
        assert!(controls.menu_open());
        let cell = layout.weapon_cells[menu_slot(WeaponKind::Rifle)];
        let point = ((cell.x + 1) as f32, (cell.y + 1) as f32);
        let click = controls.input(&click_at(point), None, &game);
        assert_eq!(click.commands, [Command::SelectWeapon(WeaponKind::Rifle)]);
        assert!(!controls.menu_open());
        let again = controls.input(&held(&[]), None, &game);
        assert!(again.commands.is_empty());
    }

    #[test]
    fn menu_clicks_never_set_targets() {
        let game = game_with_target_weapon();
        let mut controls = controls_for(&game);
        controls.set_layout(hud_layout((1280, 720), 2));
        let cell = Some(IVec2 { x: 40, y: 20 });
        let open = controls.input(&click_at((1.0, 1.0)), cell, &game);
        assert_eq!(open.commands, [Command::SetTarget(IVec2 { x: 40, y: 20 })]);
        controls.input(&right_press((0.0, 0.0)), cell, &game);
        controls.input(&right_release((0.0, 0.0)), cell, &game);
        assert!(controls.menu_open());
        let blocked = controls.input(&click_at((1.0, 1.0)), cell, &game);
        assert!(blocked.commands.is_empty());
        assert!(controls.menu_open());
    }

    #[test]
    fn held_keys_reset_on_turn_change() {
        let mut game = game_in_action();
        let mut controls = controls_for(&game);
        let fire = held(&[Key::Space]);
        assert_eq!(controls.input(&fire, None, &game).buttons, Buttons::FIRE);
        let idle = TickInput::default();
        let first_player = game.active_player();
        for _ in 0..20_000 {
            game.step(&idle);
            if game.active_player().is_some() && game.active_player() != first_player {
                break;
            }
        }
        assert_ne!(game.active_player(), first_player);
        assert_eq!(controls.input(&fire, None, &game), TickInput::default());
        assert_eq!(controls.input(&fire, None, &game), TickInput::default());
        assert_eq!(
            controls.input(&FrameInput::default(), None, &game),
            TickInput::default()
        );
        assert_eq!(controls.input(&fire, None, &game).buttons, Buttons::FIRE);
    }

    #[test]
    fn rebound_key_replaces_the_default() {
        let game = game_in_action();
        let mut bindings = Bindings::default();
        bindings.assign(Action::Fire, 0, Key::F, None);
        let mut controls = BattleControls::with_bindings(bindings);
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(
            controls.input(&held(&[Key::F]), None, &game).buttons,
            Buttons::FIRE
        );
        assert_eq!(
            controls.input(&held(&[Key::Space]), None, &game).buttons,
            Buttons::empty()
        );
    }

    #[test]
    fn unbound_action_does_nothing() {
        let game = game_in_action();
        let mut bindings = Bindings::default();
        bindings.clear(Action::Fire, 0);
        let mut controls = BattleControls::with_bindings(bindings);
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(
            controls.input(&held(&[Key::Space]), None, &game).buttons,
            Buttons::empty()
        );
    }

    #[test]
    fn shared_key_triggers_every_action_using_it() {
        let game = game_in_action();
        let bindings: Bindings =
            serde_json::from_str(r#"{"Jump":[{"key":"Space"}],"Fire":[{"key":"Space"}]}"#).unwrap();
        let mut controls = BattleControls::with_bindings(bindings);
        controls.input(&FrameInput::default(), None, &game);
        let both = controls.input(&held(&[Key::Space]), None, &game);
        assert_eq!(both.buttons, Buttons::JUMP | Buttons::FIRE);
    }

    #[test]
    fn zoom_keys_give_one_step_per_press() {
        let controls = BattleControls::new();
        assert_eq!(controls.zoom_steps(&pressed(&[Key::Equal])), 1);
        assert_eq!(controls.zoom_steps(&pressed(&[Key::KpSubtract])), -1);
        assert_eq!(controls.zoom_steps(&pressed(&[Key::Equal, Key::Minus])), 0);
        assert_eq!(controls.zoom_steps(&held(&[Key::Equal])), 0);
        assert_eq!(controls.zoom_steps(&FrameInput::default()), 0);
    }

    #[test]
    fn rebound_weapon_menu_and_fuse() {
        let game = game_in_action();
        let mut bindings = Bindings::default();
        bindings.assign(Action::WeaponMenu, 0, Key::E, None);
        bindings.assign(Action::Fuse1, 0, Key::Num9, None);
        let mut controls = BattleControls::with_bindings(bindings);
        controls.input(&FrameInput::default(), None, &game);
        let fuse = controls.input(&pressed(&[Key::Num9]), None, &game);
        assert_eq!(fuse.commands, [Command::SetFuse(1)]);
        controls.input(&FrameInput::default(), None, &game);
        controls.input(&pressed(&[Key::Tab]), None, &game);
        assert!(!controls.menu_open());
        controls.input(&pressed(&[Key::E]), None, &game);
        assert!(controls.menu_open());
    }

    fn pad_frame(down: &[Action], pressed: &[Action]) -> FrameInput {
        FrameInput {
            actions_down: down.to_vec(),
            actions_pressed: pressed.to_vec(),
            ..FrameInput::default()
        }
    }

    #[test]
    fn virtual_actions_report_held_and_pressed() {
        let frame = pad_frame(&[Action::Fire], &[Action::Jump]);
        assert_eq!(virtual_actions(&frame, false), [Action::Fire]);
        assert_eq!(virtual_actions(&frame, true), [Action::Jump]);
    }

    #[test]
    fn held_virtual_actions_press_buttons_like_keys() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let input = controls.input(
            &pad_frame(&[Action::Left, Action::Fire, Action::Precise], &[]),
            None,
            &game,
        );
        assert_eq!(
            input.buttons,
            Buttons::LEFT | Buttons::FIRE | Buttons::PRECISE
        );
    }

    #[test]
    fn pressed_virtual_fuse_sets_the_fuse() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let input = controls.input(&pad_frame(&[], &[Action::Fuse3]), None, &game);
        assert_eq!(input.commands, [Command::SetFuse(3)]);
    }

    #[test]
    fn pressed_virtual_menu_action_toggles_the_menu() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&pad_frame(&[], &[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        controls.input(&pad_frame(&[], &[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn virtual_zoom_gives_one_step() {
        let controls = BattleControls::new();
        assert_eq!(controls.zoom_steps(&pad_frame(&[], &[Action::ZoomIn])), 1);
        assert_eq!(controls.zoom_steps(&pad_frame(&[], &[Action::ZoomOut])), -1);
        assert_eq!(controls.zoom_steps(&pad_frame(&[Action::ZoomIn], &[])), 0);
    }

    #[test]
    fn held_virtual_action_blocks_input_until_released() {
        let game = game_in_action();
        let mut controls = BattleControls::new();
        let held = pad_frame(&[Action::Fire], &[]);
        assert_eq!(controls.input(&held, None, &game).buttons, Buttons::empty());
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(controls.input(&held, None, &game).buttons, Buttons::FIRE);
    }

    #[test]
    fn pad_menu_moves_the_cursor_and_confirms_with_fire() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.set_layout(crate::hud::hud_layout((1280, 720), 2));
        controls.input(&pad_frame(&[], &[Action::WeaponMenu]), None, &game);
        controls.input(&FrameInput::default(), None, &game);
        let start = controls.menu_cursor().unwrap();
        controls.pad_menu_step(Some(Dir::Right));
        controls.input(&FrameInput::default(), None, &game);
        let moved = controls.menu_cursor().unwrap();
        assert_eq!(moved, start + 1);
        controls.pad_menu_step(Some(Dir::Left));
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(controls.menu_cursor(), Some(start));
        controls.pad_menu_step(Some(Dir::Right));
        controls.input(&FrameInput::default(), None, &game);
        let chosen = controls.input(&pad_frame(&[], &[Action::Fire]), None, &game);
        assert_eq!(
            chosen.commands,
            [Command::SelectWeapon(menu_weapon(moved).unwrap())]
        );
        assert!(!controls.menu_open());
        assert_eq!(controls.menu_cursor(), None);
    }

    #[test]
    fn fire_without_the_menu_selects_nothing() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        let input = controls.input(&pad_frame(&[], &[Action::Fire]), None, &game);
        assert!(input.commands.is_empty());
    }

    #[test]
    fn the_weapon_menu_closes_during_the_retreat() {
        let mut game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        for _ in 0..30 {
            game.step(&TickInput {
                buttons: Buttons::FIRE,
                commands: Vec::new(),
            });
        }
        game.step(&TickInput::default());
        assert_eq!(game.phase(), Phase::Retreat);
        controls.input(&FrameInput::default(), None, &game);
        assert!(!controls.menu_open());
        controls.input(&pressed(&[Key::Tab]), None, &game);
        assert!(!controls.menu_open());
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
        controls.input(&right_press((100.0, 100.0)), None, &game);
        controls.input(&right_release((100.0, 100.0)), None, &game);
        assert!(!controls.menu_open());
        controls.input(&pad_frame(&[], &[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
        assert_eq!(controls.menu_cursor(), None);
    }

    #[test]
    fn a_choice_button_presses_one_key_for_one_tick() {
        let game = game_in_time_choice();
        let layout = hud_layout((1280, 720), 2);
        let rects = choice_buttons((1280, 720), 2, layout.top_bar.h);
        for (rect, button) in rects
            .iter()
            .zip([Buttons::LEFT, Buttons::RIGHT, Buttons::FIRE])
        {
            let mut controls = controls_for(&game);
            controls.set_choice_buttons(Some(rects));
            let point = (rect.x as f32 + 1.0, rect.y as f32 + 1.0);
            let input = controls.input(&click_at(point), Some(IVec2 { x: 1, y: 1 }), &game);
            assert_eq!(input, TickInput::default());
            assert_eq!(controls.tick_buttons(input.buttons), button);
            assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());
            let next = controls.input(&FrameInput::default(), None, &game);
            assert_eq!(controls.tick_buttons(next.buttons), Buttons::empty());
        }
        let mut controls = controls_for(&game);
        controls.input(&click_at((1.0, 1.0)), None, &game);
        assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());
    }

    #[test]
    fn a_click_between_two_ticks_is_kept() {
        let select = Command::SelectWeapon(WeaponKind::Airstrike);
        let mut controls = BattleControls::new();
        controls.queue_commands(vec![select.clone()]);
        controls.queue_commands(Vec::new());
        controls.queue_commands(vec![Command::SetFuse(2)]);
        assert_eq!(
            controls.tick_commands(),
            [select.clone(), Command::SetFuse(2)]
        );
        assert!(controls.tick_commands().is_empty());
        controls.queue_commands(vec![select.clone()]);
        controls.reset();
        assert!(controls.tick_commands().is_empty());
    }

    #[test]
    fn a_press_between_two_ticks_reaches_the_next_tick_once() {
        let game = game_in_action();
        let keyed = pressed(&[Key::Enter]);
        let touched = virtual_pressed(&[Action::Jump]);
        for press in [keyed, touched] {
            let mut controls = controls_for(&game);
            controls.input(&press, None, &game);
            let released = controls.input(&FrameInput::default(), None, &game);
            assert_eq!(released.buttons, Buttons::empty());
            assert_eq!(controls.tick_buttons(released.buttons), Buttons::JUMP);
            assert_eq!(controls.tick_buttons(released.buttons), Buttons::empty());
        }
    }

    #[test]
    fn a_press_that_is_not_held_is_not_remembered() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&pad_frame(&[], &[Action::Fire]), None, &game);
        assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());
    }

    #[test]
    fn a_remembered_press_is_forgotten_on_reset_and_blocked_input() {
        let mut game = game_in_action();
        let press = virtual_pressed(&[Action::Jump]);

        let mut controls = controls_for(&game);
        controls.input(&press, None, &game);
        controls.reset();
        assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());

        for block in [BattleControls::set_watching, BattleControls::set_chat_open] {
            let mut controls = controls_for(&game);
            controls.input(&press, None, &game);
            block(&mut controls, true);
            controls.input(&FrameInput::default(), None, &game);
            assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());
        }

        let mut controls = controls_for(&game);
        controls.input(&press, None, &game);
        let first_unit = game.active_player().zip(game.active_unit());
        for _ in 0..20_000 {
            game.step(&TickInput::default());
            let unit = game.active_player().zip(game.active_unit());
            if unit.is_some() && unit != first_unit {
                break;
            }
        }
        assert_ne!(game.active_player().zip(game.active_unit()), first_unit);
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());
    }

    #[test]
    fn a_tap_shorter_than_a_tick_makes_the_unit_jump() {
        let mut game = game_in_action();
        for _ in 0..120 {
            game.step(&TickInput::default());
        }
        game.drain_events();
        let mut controls = controls_for(&game);
        controls.input(&virtual_pressed(&[Action::Jump]), None, &game);
        let released = controls.input(&FrameInput::default(), None, &game);
        game.step(&TickInput {
            buttons: controls.tick_buttons(released.buttons),
            commands: released.commands,
        });
        let mut jumped = false;
        for _ in 0..30 {
            jumped |= game
                .drain_events()
                .iter()
                .any(|event| matches!(event, GameEvent::UnitJumped { .. }));
            game.step(&TickInput::default());
        }
        assert!(jumped);
    }

    fn next_unit(game: &mut Game) {
        let first_unit = game.active_player().zip(game.active_unit());
        for _ in 0..20_000 {
            game.step(&TickInput::default());
            let unit = game.active_player().zip(game.active_unit());
            if unit.is_some() && unit != first_unit {
                return;
            }
        }
        panic!("the unit never changed");
    }

    #[test]
    fn only_the_buttons_held_across_a_turn_change_stay_muted() {
        let mut game = game_in_action();
        let mut controls = controls_for(&game);
        let left = virtual_held(&[Action::Left]);
        controls.input(&left, None, &game);
        next_unit(&mut game);
        assert_eq!(controls.input(&left, None, &game), TickInput::default());
        let jump = pad_frame(&[Action::Left, Action::Jump], &[Action::Jump]);
        assert_eq!(controls.input(&jump, None, &game).buttons, Buttons::JUMP);
        assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::JUMP);
        assert_eq!(controls.input(&left, None, &game).buttons, Buttons::empty());
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(controls.input(&left, None, &game).buttons, Buttons::LEFT);
    }

    #[test]
    fn fire_held_across_a_turn_change_does_not_shoot() {
        let mut game = game_in_action();
        let mut controls = controls_for(&game);
        next_unit(&mut game);
        let fire = virtual_pressed(&[Action::Fire]);
        assert_eq!(controls.input(&fire, None, &game), TickInput::default());
        for _ in 0..3 {
            let held = virtual_held(&[Action::Fire]);
            let input = controls.input(&held, None, &game);
            assert_eq!(controls.tick_buttons(input.buttons), Buttons::empty());
        }
    }

    #[test]
    fn a_pointer_held_across_a_turn_change_does_not_click_on_release() {
        let mut game = game_with_target_weapon();
        let mut controls = controls_for(&game);
        next_unit(&mut game);
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Airstrike)],
        });
        assert_eq!(game.selected_weapon().spec().aiming, Aiming::Target);
        let cell = Some(IVec2 { x: 40, y: 20 });
        let dragging = FrameInput {
            left_down: true,
            ..FrameInput::default()
        };
        assert_eq!(controls.input(&dragging, cell, &game), TickInput::default());
        controls.input(&dragging, cell, &game);
        let release = FrameInput {
            left_pressed: true,
            ..FrameInput::default()
        };
        assert!(controls.input(&release, cell, &game).commands.is_empty());
        let click = controls.input(&click_at((1.0, 1.0)), cell, &game);
        assert_eq!(click.commands, [Command::SetTarget(IVec2 { x: 40, y: 20 })]);
    }

    #[test]
    fn choosing_a_weapon_with_fire_does_not_also_shoot() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.set_layout(hud_layout((1280, 720), 2));
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        let chosen = controls.input(&virtual_pressed(&[Action::Fire]), None, &game);
        assert!(matches!(chosen.commands[..], [Command::SelectWeapon(_)]));
        assert_eq!(chosen.buttons, Buttons::empty());
        assert_eq!(controls.tick_buttons(chosen.buttons), Buttons::empty());
        let held = controls.input(&virtual_held(&[Action::Fire]), None, &game);
        assert_eq!(held.buttons, Buttons::empty());
        controls.input(&FrameInput::default(), None, &game);
        let again = controls.input(&virtual_pressed(&[Action::Fire]), None, &game);
        assert_eq!(again.buttons, Buttons::FIRE);
    }

    #[test]
    fn forgetting_taps_drops_a_press_waiting_for_a_tick() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.input(&virtual_pressed(&[Action::Jump]), None, &game);
        controls.forget_taps();
        assert_eq!(controls.tick_buttons(Buttons::empty()), Buttons::empty());
    }

    #[test]
    fn a_key_still_held_after_forgetting_taps_stays_muted_until_released() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.forget_taps();
        let space = held(&[Key::Space]);
        for _ in 0..2 {
            assert_eq!(
                controls.input(&space, None, &game).buttons,
                Buttons::empty()
            );
        }
        controls.input(&FrameInput::default(), None, &game);
        assert_eq!(controls.input(&space, None, &game).buttons, Buttons::FIRE);
    }

    #[test]
    fn the_weapon_menu_stays_closed_during_the_time_choice() {
        let game = game_in_time_choice();
        let mut controls = controls_for(&game);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
    }

    #[test]
    fn a_locked_precise_does_not_stall_the_controls() {
        let game = game_in_action();
        let mut controls = controls_for(&game);
        controls.reset();
        let input = controls.input(
            &pad_frame(&[Action::Precise, Action::AimUp], &[]),
            None,
            &game,
        );
        assert_eq!(input.buttons, Buttons::empty());
        controls.input(&virtual_held(&[Action::Precise]), None, &game);
        let input = controls.input(
            &pad_frame(&[Action::Precise, Action::AimUp], &[]),
            None,
            &game,
        );
        assert_eq!(input.buttons, Buttons::PRECISE | Buttons::UP);
        controls.reset();
        controls.input(&virtual_held(&[Action::Precise]), None, &game);
        let input = controls.input(&virtual_held(&[Action::Precise]), None, &game);
        assert_eq!(input.buttons, Buttons::PRECISE);
    }

    #[test]
    fn the_weapon_menu_stays_closed_aboard() {
        let mut game = game_in_action();
        let mut controls = BattleControls::new();
        controls.input(&FrameInput::default(), None, &game);
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(controls.menu_open());
        park_beside_active(&mut game, VehicleKind::Tank);
        press(&mut game, Buttons::BACKFLIP);
        assert!(game.vehicle_of(game.active_unit().unwrap()).is_some());
        controls.input(&FrameInput::default(), None, &game);
        assert!(!controls.menu_open());
        controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, &game);
        assert!(!controls.menu_open());
    }

    fn game_with(weapon: WeaponKind) -> (Game, BattleControls) {
        let mut game = game_in_action();
        game.step(&TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(weapon)],
        });
        assert_eq!(game.selected_weapon(), weapon);
        let controls = controls_for(&game);
        (game, controls)
    }

    fn drive(
        game: &mut Game,
        controls: &mut BattleControls,
        frame: &FrameInput,
        cell: Option<IVec2>,
        ticks: u32,
    ) {
        let mut input = controls.input(frame, cell, game);
        input.buttons = controls.tick_buttons(input.buttons);
        game.step(&input);
        input.commands.clear();
        for _ in 1..ticks {
            game.step(&input);
        }
    }

    fn pad_cross(game: &mut Game, controls: &mut BattleControls, ticks: u32) {
        controls.set_pad_aim((0.0, 0.0), true, 0.016);
        drive(
            game,
            controls,
            &pad_frame(&[Action::Fire], &[Action::Fire]),
            None,
            ticks,
        );
    }

    fn release(game: &mut Game, controls: &mut BattleControls) {
        controls.set_pad_aim((0.0, 0.0), false, 0.016);
        drive(game, controls, &FrameInput::default(), None, 1);
    }

    fn push_stick(game: &mut Game, controls: &mut BattleControls, stick: (f32, f32)) {
        controls.set_pad_aim(stick, false, 0.15);
        drive(game, controls, &FrameInput::default(), None, 1);
    }

    fn ammo_of(game: &Game, weapon: WeaponKind) -> i8 {
        let unit = game.active_unit().expect("active unit");
        game.ammo(unit, weapon)
    }

    #[test]
    fn the_stick_and_cross_play_every_targeted_weapon() {
        for weapon in [
            WeaponKind::Airstrike,
            WeaponKind::Napalm,
            WeaponKind::AtomicBomb,
            WeaponKind::Teleporter,
            WeaponKind::Girder,
            WeaponKind::HomingMissile,
        ] {
            let (mut game, mut controls) = game_with(weapon);
            let stock = ammo_of(&game, weapon);
            assert!(controls.stick_places_target(&game), "{weapon:?}");
            push_stick(&mut game, &mut controls, (0.0, -1.0));
            let reticle = controls.reticle().expect("reticle");
            assert_eq!(game.target(), None, "{weapon:?}");
            pad_cross(&mut game, &mut controls, 5);
            assert_eq!(game.target(), Some(reticle), "{weapon:?}");
            assert_eq!(controls.reticle(), None);
            assert!(!game.charging() && !game.shot_fired(), "{weapon:?}");
            release(&mut game, &mut controls);
            pad_cross(&mut game, &mut controls, 20);
            release(&mut game, &mut controls);
            assert!(game.shot_fired(), "{weapon:?}");
            assert_eq!(ammo_of(&game, weapon), stock - 1, "{weapon:?}");
        }
    }

    #[test]
    fn cross_shows_the_reticle_before_it_places_it() {
        let (mut game, mut controls) = game_with(WeaponKind::HomingMissile);
        pad_cross(&mut game, &mut controls, 3);
        assert!(controls.reticle().is_some());
        assert_eq!(game.target(), None);
        release(&mut game, &mut controls);
        pad_cross(&mut game, &mut controls, 3);
        assert!(game.target().is_some());
    }

    #[test]
    fn a_pointer_hovers_only_once_it_has_moved_over_the_map() {
        let (game, mut controls) = game_with(WeaponKind::Girder);
        controls.set_layout(hud_layout((1280, 720), 2));
        let cell = IVec2 { x: 40, y: 20 };
        let at = |moved: f32, mouse: (f32, f32)| FrameInput {
            mouse,
            mouse_delta: (moved, 0.0),
            ..FrameInput::default()
        };
        let field = (640.0, 360.0);
        controls.input(&at(0.0, field), Some(cell), &game);
        controls.input(&at(0.0, field), Some(cell), &game);
        assert_eq!(controls.hovered(), None);
        controls.input(&at(3.0, field), Some(cell), &game);
        assert_eq!(controls.hovered(), Some(cell));
        controls.input(&at(0.0, field), Some(cell), &game);
        assert_eq!(controls.hovered(), Some(cell));
        controls.input(&at(1.0, field), Some(IVec2 { x: -3, y: 20 }), &game);
        assert_eq!(controls.hovered(), None);
        controls.input(&at(1.0, (640.0, 2.0)), Some(cell), &game);
        assert_eq!(controls.hovered(), None);
        controls.set_touch_pointer(true);
        controls.input(&at(5.0, field), Some(cell), &game);
        assert_eq!(controls.hovered(), None);
    }

    #[test]
    fn the_stick_keeps_its_usual_job_with_other_weapons() {
        let (mut game, mut controls) = game_with(WeaponKind::Rocket);
        assert!(!controls.stick_places_target(&game));
        push_stick(&mut game, &mut controls, (1.0, 0.0));
        assert_eq!(controls.reticle(), None);
        pad_cross(&mut game, &mut controls, 5);
        assert!(game.charging());
    }

    #[test]
    fn a_mouse_designates_the_missile_and_space_charges_it() {
        let (mut game, mut controls) = game_with(WeaponKind::HomingMissile);
        let cell = IVec2 { x: 60, y: 20 };
        drive(
            &mut game,
            &mut controls,
            &click_at((100.0, 100.0)),
            Some(cell),
            1,
        );
        assert_eq!(game.target(), Some(cell));
        assert!(!game.charging());
        drive(&mut game, &mut controls, &pressed(&[Key::Space]), None, 20);
        assert!(game.charging());
        drive(&mut game, &mut controls, &FrameInput::default(), None, 1);
        assert_eq!(game.projectiles()[0].homing, Some(cell));
    }

    #[test]
    fn a_finger_designates_the_missile_and_cross_charges_it() {
        let (mut game, mut controls) = game_with(WeaponKind::HomingMissile);
        let cell = IVec2 { x: 60, y: 20 };
        let tap = FrameInput {
            mouse: (100.0, 100.0),
            left_pressed: true,
            left_down: true,
            ..FrameInput::default()
        };
        let cross = pad_frame(&[Action::Fire], &[Action::Fire]);
        drive(&mut game, &mut controls, &cross, None, 5);
        assert!(!game.charging());
        drive(&mut game, &mut controls, &FrameInput::default(), None, 1);
        drive(&mut game, &mut controls, &tap, Some(cell), 1);
        assert_eq!(game.target(), Some(cell));
        drive(&mut game, &mut controls, &cross, None, 20);
        assert!(game.charging());
        drive(&mut game, &mut controls, &FrameInput::default(), None, 1);
        assert_eq!(game.projectiles()[0].homing, Some(cell));
    }

    fn mission_game() -> Course {
        Course::new(Subject::Weapon(WeaponKind::Turret), Level::Hard)
    }

    #[test]
    fn the_weapon_key_swaps_the_two_weapons_of_a_mission() {
        let course = mission_game();
        let game = course.game();
        let mut controls = controls_for(game);
        controls.lock_menu(true);
        controls.set_swap(course.other_weapon());
        let swapped = vec![Command::SelectWeapon(WeaponKind::Rocket)];
        let key = controls.input(&pressed(&[Key::Tab]), None, game);
        assert_eq!(key.commands, swapped);
        assert!(!controls.menu_open());
        let triangle = controls.input(&virtual_pressed(&[Action::WeaponMenu]), None, game);
        assert_eq!(triangle.commands, swapped);
        assert!(!controls.menu_open());
        let press = controls.input(&right_press((50.0, 50.0)), None, game);
        assert!(press.commands.is_empty());
        let release = controls.input(&right_release((50.0, 50.0)), None, game);
        assert_eq!(release.commands, swapped);
        assert!(!controls.menu_open());
        controls.set_swap(None);
        let key = controls.input(&pressed(&[Key::Tab]), None, game);
        controls.input(&right_press((50.0, 50.0)), None, game);
        let release = controls.input(&right_release((50.0, 50.0)), None, game);
        assert!(key.commands.is_empty() && release.commands.is_empty());
        assert!(!controls.menu_open());
    }

    fn play(
        course: &mut Course,
        controls: &mut BattleControls,
        frame: &FrameInput,
        cell: Option<IVec2>,
    ) {
        controls.set_swap(course.other_weapon());
        let input = controls.input(frame, cell, course.game());
        course.tick(input);
    }

    fn rest(course: &mut Course, controls: &mut BattleControls, ticks: u32) {
        for _ in 0..ticks {
            play(course, controls, &FrameInput::default(), None);
        }
    }

    #[test]
    fn the_fan_mission_is_won_from_the_controls() {
        let mut course = Course::new(Subject::Weapon(WeaponKind::Fan), Level::Easy);
        let mut controls = controls_for(course.game());
        controls.lock_menu(true);
        let behind = IVec2 { x: 256, y: 129 };
        play(
            &mut course,
            &mut controls,
            &click_at((0.0, 0.0)),
            Some(behind),
        );
        play(&mut course, &mut controls, &pressed(&[Key::Space]), None);
        rest(&mut course, &mut controls, 300);
        assert_eq!(course.step(), 1);
        assert_eq!(course.game().selected_weapon(), WeaponKind::Fan);
        play(&mut course, &mut controls, &pressed(&[Key::Tab]), None);
        assert_eq!(course.game().selected_weapon(), WeaponKind::Rocket);
        rest(&mut course, &mut controls, 1);
        for _ in 0..200 {
            if course.pupil().aim_degrees == 30 {
                break;
            }
            play(&mut course, &mut controls, &held(&[Key::Up]), None);
        }
        assert_eq!(course.pupil().aim_degrees, 30);
        rest(&mut course, &mut controls, 1);
        play(&mut course, &mut controls, &pressed(&[Key::Space]), None);
        for _ in 0..59 {
            play(&mut course, &mut controls, &held(&[Key::Space]), None);
        }
        rest(&mut course, &mut controls, 600);
        assert_eq!(course.outcome(), Some(Outcome::Won));
    }
}
