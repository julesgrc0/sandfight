use crate::bindings::{Action, Bindings, Slot};
use crate::gamepad::{Button, PadBindings};
use crate::input::Key;
use crate::key_names::KeyNames;
use crate::touch::{DpadState, PadControl, PadLayout, PadPart, PadParts};
use sf_assets::Icon;
use sf_game::tutorial::Tip;
use sf_game::{Game, Phase, VehicleKind, VehicleMotion, WeaponKind};
use sf_lang::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad,
    Touch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cap {
    Text(String),
    Icon(Icon),
    Dpad(DpadState),
    Button(PadControl),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub caps: Vec<Cap>,
    pub label: &'static str,
}

pub const HINT_FADE_SECONDS: f32 = 0.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hatch {
    Board,
    Leave,
    Quit,
    Land,
    Waiting,
    Detonate,
}

impl Hatch {
    pub fn label(self) -> &'static str {
        match self {
            Hatch::Board => "Entrer",
            Hatch::Leave | Hatch::Waiting | Hatch::Quit | Hatch::Land => "Sortir",
            Hatch::Detonate => "Faire exploser",
        }
    }

    pub fn sentence(self) -> &'static str {
        match self {
            Hatch::Board => "Appuyer sur {} pour entrer dans le véhicule",
            Hatch::Leave | Hatch::Waiting | Hatch::Quit | Hatch::Land => {
                "Appuyer sur {} pour sortir du véhicule"
            }
            Hatch::Detonate => "Appuyer sur {} pour faire exploser",
        }
    }
}

pub fn hatch_bubble_shown(worded: bool, tutorial: bool, help: bool) -> bool {
    !worded && (tutorial || help)
}

pub fn reminder_hints(pad: &PadLayout) -> Vec<Hint> {
    let sights = if pad.sights_only { "Viser" } else { "Arme" };
    [
        (PadControl::Circle, "Saut"),
        (PadControl::Square, "Salto"),
        (PadControl::Triangle, sights),
    ]
    .into_iter()
    .filter(|(control, _)| pad.shown.contains(PadPart::Button(*control)))
    .map(|(control, label)| Hint {
        caps: vec![Cap::Button(control)],
        label: tr(label),
    })
    .collect()
}

fn flight_hatch(kind: VehicleKind) -> Hatch {
    if kind == VehicleKind::Submarine {
        Hatch::Quit
    } else {
        Hatch::Land
    }
}

pub fn hatch_action(game: &Game) -> Option<Hatch> {
    let unit = game.active_unit()?;
    if game.detonable_sheep() {
        return Some(Hatch::Detonate);
    }
    if let Some(vehicle) = game.vehicle_of(unit) {
        let manoeuvring = matches!(game.phase(), Phase::Action | Phase::Retreat);
        return match vehicle.motion {
            _ if vehicle.leaving => Some(Hatch::Waiting),
            VehicleMotion::Falling if manoeuvring => Some(Hatch::Leave),
            VehicleMotion::Flying => Some(flight_hatch(vehicle.kind)),
            VehicleMotion::Grounded if game.boring_under_way() => Some(Hatch::Quit),
            VehicleMotion::Grounded if manoeuvring => Some(Hatch::Leave),
            _ => None,
        };
    }
    (game.can_board() && game.vehicle_in_reach(unit).is_some()).then_some(Hatch::Board)
}

#[derive(Debug, Default)]
pub struct HintFade {
    shown: Vec<Hint>,
    alpha: f32,
}

impl HintFade {
    pub fn update(&mut self, wanted: Vec<Hint>, dt: f32) -> (&[Hint], f32) {
        let step = dt / HINT_FADE_SECONDS;
        if self.shown != wanted {
            self.alpha = (self.alpha - step).max(0.0);
            if self.alpha == 0.0 {
                self.shown = wanted;
            }
        } else {
            self.alpha = (self.alpha + step).min(1.0);
        }
        (&self.shown, self.alpha)
    }
}

pub struct Controls<'a> {
    pub device: Device,
    pub keys: &'a Bindings,
    pub names: &'a KeyNames,
    pub pad: &'a PadBindings,
}

fn actions(tip: Tip) -> &'static [Action] {
    match tip {
        Tip::Move | Tip::Swing => &[Action::Left, Action::Right],
        Tip::Aim | Tip::Reel => &[Action::AimUp, Action::AimDown],
        Tip::Jump | Tip::Release => &[Action::Jump],
        Tip::Fire => &[Action::Fire],
        Tip::Fuse => &[
            Action::Fuse1,
            Action::Fuse2,
            Action::Fuse3,
            Action::Fuse4,
            Action::Fuse5,
        ],
        Tip::Dig => &[Action::Left, Action::Right, Action::AimUp, Action::AimDown],
        Tip::Compare => &[Action::Left, Action::Right, Action::Fire],
        Tip::Point => &[],
        Tip::Board | Tip::Leave => &[Action::Backflip],
        Tip::Drive => &[Action::Left, Action::Right],
        Tip::Fly => &[Action::Left, Action::Right, Action::AimUp, Action::AimDown],
        Tip::Switch => &[Action::WeaponMenu],
    }
}

fn verb(weapon: WeaponKind) -> &'static str {
    match weapon {
        WeaponKind::Dynamite | WeaponKind::Mine => "Poser",
        WeaponKind::Drill => "Maintenir pour creuser",
        WeaponKind::Airstrike | WeaponKind::AtomicBomb => "Appeler l'avion",
        WeaponKind::Teleporter => "Se téléporter",
        WeaponKind::RockWall => "Dresser le mur",
        WeaponKind::Fist => "Frapper",
        WeaponKind::Bubble => "Se protéger",
        WeaponKind::Grapple => "Accrocher",
        WeaponKind::Sheep => "Lâcher le mouton",
        WeaponKind::TimePill => "Avaler",
        _ => "Tirer",
    }
}

pub fn label(tip: Tip, weapon: WeaponKind) -> &'static str {
    match tip {
        Tip::Move => "Se déplacer",
        Tip::Jump => "Sauter",
        Tip::Aim => "Viser",
        Tip::Fire if weapon.spec().aiming.charges() => "Maintenir puis lâcher",
        Tip::Fire => verb(weapon),
        Tip::Fuse => "Régler la mèche",
        Tip::Point => "Désigner un point",
        Tip::Dig => "Diriger la perceuse",
        Tip::Swing => "Se balancer",
        Tip::Reel => "Monter, descendre",
        Tip::Release => "Lâcher la corde",
        Tip::Compare => "Choisir un futur",
        Tip::Board => Hatch::Board.label(),
        Tip::Drive => "Conduire",
        Tip::Fly => "Piloter",
        Tip::Leave => Hatch::Leave.label(),
        Tip::Switch => "Changer d'arme",
    }
}

fn borer_label(tip: Tip) -> &'static str {
    match tip {
        Tip::Drive => "Rouler",
        Tip::Fire => "Maintenir pour creuser",
        Tip::Leave => Hatch::Quit.label(),
        _ => label(tip, WeaponKind::Rifle),
    }
}

fn submarine_label(tip: Tip) -> &'static str {
    match tip {
        Tip::Fly => "Naviguer",
        Tip::Point => "Choisir une cible",
        Tip::Fire => "Tirer un missile",
        _ => label(tip, WeaponKind::Rifle),
    }
}

fn arrow(key: Key) -> Option<Icon> {
    match key {
        Key::Left => Some(Icon::ChevronLeft),
        Key::Right => Some(Icon::ChevronRight),
        Key::Up => Some(Icon::ChevronUp),
        Key::Down => Some(Icon::ChevronDown),
        _ => None,
    }
}

fn arm(sides: &mut DpadState, action: Action) -> bool {
    match action {
        Action::Left => sides.left = true,
        Action::Right => sides.right = true,
        Action::AimUp => sides.up = true,
        Action::AimDown => sides.down = true,
        _ => return false,
    }
    true
}

fn dpad_action(button: Button) -> Option<Action> {
    match button {
        Button::DpadLeft => Some(Action::Left),
        Button::DpadRight => Some(Action::Right),
        Button::DpadUp => Some(Action::AimUp),
        Button::DpadDown => Some(Action::AimDown),
        _ => None,
    }
}

pub(crate) fn face(button: Button) -> Cap {
    match button {
        Button::Cross => Cap::Button(PadControl::Cross),
        Button::Circle => Cap::Button(PadControl::Circle),
        Button::Square => Cap::Button(PadControl::Square),
        Button::Triangle => Cap::Button(PadControl::Triangle),
        _ => Cap::Text(tr(button.short_label()).to_string()),
    }
}

fn touch_control(action: Action) -> Option<PadControl> {
    match action {
        Action::Fire => Some(PadControl::Cross),
        Action::Jump => Some(PadControl::Circle),
        Action::Backflip => Some(PadControl::Square),
        Action::WeaponMenu => Some(PadControl::Triangle),
        Action::Fuse1 | Action::Fuse2 | Action::Fuse3 | Action::Fuse4 | Action::Fuse5 => {
            Some(PadControl::Fuse)
        }
        _ => None,
    }
}

fn with_dpad(sides: DpadState, mut others: Vec<Cap>) -> Vec<Cap> {
    others.dedup();
    if sides.any() {
        others.insert(0, Cap::Dpad(sides));
    }
    others
}

impl Controls<'_> {
    pub fn hint(&self, tip: Tip, weapon: WeaponKind) -> Hint {
        Hint {
            caps: self.caps(tip),
            label: tr(label(tip, weapon)),
        }
    }

    pub fn mission_hint(&self, tip: Tip, game: &Game) -> Hint {
        let vehicle = game.active_unit().and_then(|unit| game.vehicle_of(unit));
        match vehicle {
            Some(vehicle) if tip == Tip::Leave && vehicle.motion == VehicleMotion::Flying => {
                self.hatch(flight_hatch(vehicle.kind))
            }
            Some(vehicle) if vehicle.kind == VehicleKind::Borer => Hint {
                label: tr(borer_label(tip)),
                ..self.hint(tip, WeaponKind::Rifle)
            },
            Some(vehicle) if vehicle.kind == VehicleKind::Submarine => Hint {
                label: tr(submarine_label(tip)),
                ..self.hint(tip, WeaponKind::Rifle)
            },
            Some(_) => self.hint(tip, WeaponKind::Rifle),
            None => self.hint(tip, game.selected_weapon()),
        }
    }

    pub fn missile(&self, game: &Game) -> Option<Hint> {
        let submarine = game.dive_in_hand()?;
        if submarine.rounds == 0 {
            return None;
        }
        let (tip, label) = match game.target() {
            Some(_) => (Tip::Fire, "Tirer un missile"),
            None => (Tip::Point, "Choisir une cible"),
        };
        Some(Hint {
            caps: self.caps(tip),
            label: tr(label),
        })
    }

    pub fn hatch_sentence(&self, action: Hatch) -> Hint {
        Hint {
            label: tr(action.sentence()),
            ..self.hatch(action)
        }
    }

    pub fn hatch(&self, action: Hatch) -> Hint {
        let control = match action {
            Hatch::Detonate => Action::Fire,
            Hatch::Board | Hatch::Leave | Hatch::Quit | Hatch::Land | Hatch::Waiting => {
                Action::Backflip
            }
        };
        let cap = match self.device {
            Device::Keyboard => self.key_cap(control),
            Device::Gamepad => self.pad.buttons(control).next().map(face),
            Device::Touch => touch_control(control).map(Cap::Button),
        };
        Hint {
            caps: cap.into_iter().collect(),
            label: tr(action.label()),
        }
    }

    fn caps(&self, tip: Tip) -> Vec<Cap> {
        match self.device {
            Device::Keyboard if tip == Tip::Point => vec![Cap::Icon(Icon::MouseLeft)],
            Device::Gamepad if tip == Tip::Point => vec![Cap::Text(tr("Stick").to_string())],
            Device::Keyboard => actions(tip)
                .iter()
                .filter_map(|action| self.key_cap(*action))
                .collect(),
            Device::Gamepad => self.pad_caps(tip),
            Device::Touch => touch_caps(tip),
        }
    }

    fn key_cap(&self, action: Action) -> Option<Cap> {
        let bound = |slot: Slot| Some((slot, slot.key?));
        let (slot, key) =
            bound(self.keys.slot(action, 0)).or_else(|| bound(self.keys.slot(action, 1)))?;
        Some(arrow(key).map_or_else(|| Cap::Text(slot.label_in(self.names)), Cap::Icon))
    }

    fn pad_caps(&self, tip: Tip) -> Vec<Cap> {
        let mut sides = DpadState::default();
        let mut others = Vec::new();
        for action in actions(tip) {
            let Some(button) = self.pad.buttons(*action).next() else {
                continue;
            };
            let on_dpad = dpad_action(button).is_some_and(|side| arm(&mut sides, side));
            if !on_dpad {
                others.push(face(button));
            }
        }
        if tip == Tip::Fuse && others.is_empty() && !self.pad.uses(Button::Share) {
            others.push(face(Button::Share));
        }
        with_dpad(sides, others)
    }
}

fn touch_caps(tip: Tip) -> Vec<Cap> {
    if matches!(tip, Tip::Point | Tip::Compare) {
        return vec![Cap::Icon(Icon::Pointer)];
    }
    let mut sides = DpadState::default();
    let others = actions(tip)
        .iter()
        .filter(|action| !arm(&mut sides, **action))
        .filter_map(|action| touch_control(*action))
        .map(Cap::Button)
        .collect();
    with_dpad(sides, others)
}

pub fn hints_in_view(game: &Game, hints: Vec<Hint>) -> Vec<Hint> {
    if game.charging() && game.selected_weapon().spec().aiming.charges() {
        return Vec::new();
    }
    hints
}

pub fn told_hints(hints: Vec<Hint>, shown: Option<PadParts>) -> Vec<Hint> {
    let Some(shown) = shown else {
        return hints;
    };
    let worn = |cap: &Cap| match cap {
        Cap::Dpad(_) => shown.contains(PadPart::Dpad),
        Cap::Button(control) => shown.contains(PadPart::Button(*control)),
        Cap::Text(_) | Cap::Icon(_) => false,
    };
    let charge = tr("Maintenir puis lâcher");
    hints
        .into_iter()
        .filter(|hint| hint.label == charge || hint.caps.is_empty() || !hint.caps.iter().all(worn))
        .collect()
}

pub fn touch_parts(tips: &[Tip]) -> PadParts {
    let mut parts = PadParts::default();
    for cap in tips.iter().flat_map(|tip| touch_caps(*tip)) {
        match cap {
            Cap::Dpad(_) => parts.insert(PadPart::Dpad),
            Cap::Button(control) => parts.insert(PadPart::Button(control)),
            Cap::Text(_) | Cap::Icon(_) => {}
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hatch_bubble_speaks_in_a_sentence() {
        assert_eq!(
            Hatch::Board.sentence(),
            "Appuyer sur {} pour entrer dans le véhicule"
        );
        for hatch in [Hatch::Leave, Hatch::Quit, Hatch::Land, Hatch::Waiting] {
            assert_eq!(hatch.sentence(), "Appuyer sur {} pour sortir du véhicule");
        }
        assert_eq!(
            Hatch::Detonate.sentence(),
            "Appuyer sur {} pour faire exploser"
        );
    }

    #[test]
    fn the_reminder_names_the_shown_face_buttons() {
        let mut pad = crate::touch::pad_layout((844, 390), 60, 0);
        for control in [PadControl::Circle, PadControl::Square, PadControl::Triangle] {
            pad.shown.insert(PadPart::Button(control));
        }
        let told = |pad: &PadLayout| -> Vec<&str> {
            reminder_hints(pad).iter().map(|hint| hint.label).collect()
        };
        assert_eq!(told(&pad), ["Saut", "Salto", "Arme"]);
        pad.sights_only = true;
        pad.shown = pad.shown.without(PadPart::Button(PadControl::Square));
        assert_eq!(told(&pad), ["Saut", "Viser"]);
    }

    #[test]
    fn the_bubble_never_repeats_the_word_on_the_button() {
        for (worded, tutorial, help, shown) in [
            (false, true, false, true),
            (false, true, true, true),
            (false, false, true, true),
            (false, false, false, false),
            (true, true, true, false),
            (true, false, true, false),
        ] {
            assert_eq!(
                hatch_bubble_shown(worded, tutorial, help),
                shown,
                "{worded} {tutorial} {help}"
            );
        }
    }
    use crate::test_game::{game_in_action, park_beside_active, press};
    use sf_game::Buttons;

    fn hint(device: Device, tip: Tip, weapon: WeaponKind) -> Hint {
        Controls {
            device,
            keys: &Bindings::default(),
            names: &KeyNames::default(),
            pad: &PadBindings::default(),
        }
        .hint(tip, weapon)
    }

    const TIPS: [Tip; 16] = [
        Tip::Move,
        Tip::Jump,
        Tip::Aim,
        Tip::Fire,
        Tip::Fuse,
        Tip::Point,
        Tip::Dig,
        Tip::Swing,
        Tip::Reel,
        Tip::Release,
        Tip::Compare,
        Tip::Board,
        Tip::Drive,
        Tip::Fly,
        Tip::Leave,
        Tip::Switch,
    ];

    #[test]
    fn every_device_has_something_to_press_for_every_hint() {
        for device in [Device::Keyboard, Device::Gamepad, Device::Touch] {
            for tip in TIPS {
                for weapon in WeaponKind::ALL {
                    let hint = hint(device, tip, weapon);
                    assert!(!hint.caps.is_empty(), "{device:?} {tip:?}");
                    assert!(!hint.label.is_empty(), "{device:?} {tip:?}");
                }
            }
        }
    }

    #[test]
    fn a_pilot_is_told_to_land_and_to_shoot_at_once() {
        let mut game = game_in_action();
        park_beside_active(&mut game, VehicleKind::Helicopter);
        let controls = Controls {
            device: Device::Keyboard,
            keys: &Bindings::default(),
            names: &KeyNames::default(),
            pad: &PadBindings::default(),
        };
        assert_eq!(controls.mission_hint(Tip::Board, &game).label, "Entrer");
        press(&mut game, Buttons::BACKFLIP);
        assert_eq!(controls.mission_hint(Tip::Leave, &game).label, "Sortir");
        assert_eq!(controls.mission_hint(Tip::Fire, &game).label, "Tirer");
    }

    #[test]
    fn a_running_sheep_offers_to_blow_it_up_with_the_fire_button() {
        let mut game = game_in_action();
        assert_eq!(hatch_action(&game), None);
        game.step(&sf_game::TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SelectWeapon(WeaponKind::Sheep)],
        });
        press(&mut game, Buttons::FIRE);
        assert_eq!(hatch_action(&game), Some(Hatch::Detonate));
        assert_eq!(Hatch::Detonate.label(), "Faire exploser");
        for device in [Device::Keyboard, Device::Gamepad, Device::Touch] {
            let shown = Controls {
                device,
                keys: &Bindings::default(),
                names: &KeyNames::default(),
                pad: &PadBindings::default(),
            };
            assert_eq!(
                shown.hatch(Hatch::Detonate).caps,
                shown.hint(Tip::Fire, WeaponKind::Sheep).caps
            );
        }
    }

    #[test]
    fn a_gamepad_points_with_the_stick_and_a_keyboard_with_the_mouse() {
        let pad = hint(Device::Gamepad, Tip::Point, WeaponKind::HomingMissile);
        assert_eq!(pad.caps, [Cap::Text("Stick".to_string())]);
        let keyboard = hint(Device::Keyboard, Tip::Point, WeaponKind::HomingMissile);
        assert_eq!(keyboard.caps, [Cap::Icon(Icon::MouseLeft)]);
    }

    #[test]
    fn arrows_are_drawn_and_other_keys_are_named() {
        let walk = hint(Device::Keyboard, Tip::Move, WeaponKind::Mine);
        assert_eq!(
            walk.caps,
            [Cap::Icon(Icon::ChevronLeft), Cap::Icon(Icon::ChevronRight)]
        );
        let fire = hint(Device::Keyboard, Tip::Fire, WeaponKind::Mine);
        assert_eq!(fire.caps, [Cap::Text("Espace".to_string())]);
        assert_eq!(fire.label, "Poser");
        let fuse = hint(Device::Keyboard, Tip::Fuse, WeaponKind::Grenade);
        assert_eq!(fuse.caps.len(), 5);
    }

    #[test]
    fn a_key_moved_to_the_second_slot_is_still_shown() {
        let mut keys = Bindings::default();
        keys.assign(Action::Fire, 1, Key::Enter, None);
        keys.clear(Action::Fire, 0);
        let controls = Controls {
            device: Device::Keyboard,
            keys: &keys,
            names: &KeyNames::default(),
            pad: &PadBindings::default(),
        };
        let fire = controls.hint(Tip::Fire, WeaponKind::Rifle);
        let name = keys.slot(Action::Fire, 1).label_in(&KeyNames::default());
        assert_eq!(fire.caps, [Cap::Text(name)]);
    }

    #[test]
    fn hints_fade_out_before_the_next_ones_fade_in() {
        let fire = vec![hint(Device::Keyboard, Tip::Fire, WeaponKind::Rifle)];
        let jump = vec![hint(Device::Keyboard, Tip::Jump, WeaponKind::Rifle)];
        let mut fade = HintFade::default();
        fade.update(fire.clone(), 1.0);
        assert_eq!(fade.update(fire.clone(), 1.0), (&fire[..], 1.0));
        assert_eq!(
            fade.update(jump.clone(), HINT_FADE_SECONDS / 2.0),
            (&fire[..], 0.5)
        );
        assert_eq!(fade.update(jump.clone(), 1.0), (&jump[..], 0.0));
        assert_eq!(fade.update(jump.clone(), 1.0), (&jump[..], 1.0));
    }

    #[test]
    fn a_charged_weapon_asks_to_hold_the_button() {
        let charged = hint(Device::Keyboard, Tip::Fire, WeaponKind::Rocket);
        assert_eq!(charged.label, "Maintenir puis lâcher");
    }

    #[test]
    fn a_pad_shows_its_cross_and_its_buttons() {
        let dig = hint(Device::Gamepad, Tip::Dig, WeaponKind::Drill);
        let whole = DpadState {
            left: true,
            right: true,
            up: true,
            down: true,
        };
        assert_eq!(dig.caps, [Cap::Dpad(whole)]);
        let choose = hint(Device::Gamepad, Tip::Compare, WeaponKind::TimePill);
        assert_eq!(choose.caps.len(), 2);
        assert_eq!(choose.caps[1], Cap::Button(PadControl::Cross));
        let fuse = hint(Device::Gamepad, Tip::Fuse, WeaponKind::Grenade);
        assert_eq!(fuse.caps, [Cap::Text("Share".to_string())]);
    }

    #[test]
    fn a_rebound_pad_shows_the_chosen_buttons() {
        let mut pad = PadBindings::default();
        pad.assign(Action::Fire, 0, Button::R2);
        let controls = Controls {
            device: Device::Gamepad,
            keys: &Bindings::default(),
            names: &KeyNames::default(),
            pad: &pad,
        };
        let fire = controls.hint(Tip::Fire, WeaponKind::Rifle);
        assert_eq!(fire.caps, [Cap::Text("R2".to_string())]);
    }

    #[test]
    fn touch_hints_light_the_buttons_they_name() {
        let parts = touch_parts(&[Tip::Aim, Tip::Fire, Tip::Fuse]);
        assert!(parts.contains(PadPart::Dpad));
        assert!(parts.contains(PadPart::Button(PadControl::Cross)));
        assert!(parts.contains(PadPart::Button(PadControl::Fuse)));
        assert!(!parts.contains(PadPart::Button(PadControl::Circle)));
        assert_eq!(touch_parts(&[Tip::Point]), PadParts::default());
        assert_eq!(touch_parts(&[Tip::Compare]), PadParts::default());
    }

    #[test]
    fn a_borer_explains_its_work() {
        let mut game = crate::test_game::game_in_action();
        park_beside_active(&mut game, VehicleKind::Borer);
        press(&mut game, Buttons::BACKFLIP);
        let keys = Bindings::default();
        let names = KeyNames::default();
        let pad = PadBindings::default();
        let controls = Controls {
            device: Device::Keyboard,
            keys: &keys,
            names: &names,
            pad: &pad,
        };
        assert_eq!(controls.mission_hint(Tip::Drive, &game).label, "Rouler");
        assert_eq!(
            controls.mission_hint(Tip::Fire, &game).label,
            "Maintenir pour creuser"
        );
        assert_eq!(hatch_action(&game).map(Hatch::label), Some("Sortir"));
        press(&mut game, Buttons::FIRE);
        assert_eq!(hatch_action(&game).map(Hatch::label), Some("Sortir"));
    }

    #[test]
    fn the_help_offers_to_board_a_near_vehicle() {
        let mut game = game_in_action();
        assert_eq!(hatch_action(&game), None);
        park_beside_active(&mut game, VehicleKind::Tank);
        let board = hatch_action(&game).expect("a vehicle in reach");
        assert_eq!((board, board.label()), (Hatch::Board, "Entrer"));
        press(&mut game, Buttons::BACKFLIP);
        assert_eq!(hatch_action(&game).map(Hatch::label), Some("Sortir"));
        press(&mut game, Buttons::BACKFLIP);
        assert_eq!(hatch_action(&game), None);
    }

    fn diving_game() -> Game {
        use sf_sim::{Material, World};
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                let shore = x < 100;
                let water = (210..250).contains(&y);
                let material = match (shore, water) {
                    (false, false) if y < 210 => continue,
                    (false, true) => Material::Water,
                    _ => Material::Rock,
                };
                map.place(x, y, material);
            }
        }
        let settings = sf_game::GameSettings {
            units_per_player: 1,
            wind: false,
            vehicles: false,
            ..sf_game::GameSettings::default()
        };
        let spawns = [
            sf_core::IVec2 { x: 60, y: 0 },
            sf_core::IVec2 { x: 92, y: 0 },
        ];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        for _ in 0..5000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&sf_game::TickInput::default());
        }
        game.spawn_vehicle(VehicleKind::Submarine, sf_core::IVec2 { x: 100, y: 206 })
            .expect("room for the submarine");
        for _ in 0..60 {
            game.step(&sf_game::TickInput::default());
        }
        game
    }

    #[test]
    fn a_diving_submarine_offers_to_quit_and_to_pick_a_target() {
        let mut game = diving_game();
        let controls = Controls {
            device: Device::Keyboard,
            keys: &Bindings::default(),
            names: &KeyNames::default(),
            pad: &PadBindings::default(),
        };
        assert!(controls.missile(&game).is_none());
        press(&mut game, Buttons::BACKFLIP);
        game.step(&sf_game::TickInput::default());
        assert_eq!(hatch_action(&game), Some(Hatch::Quit));
        let aim = controls.missile(&game).expect("a missile to fire");
        assert_eq!(aim.label, "Choisir une cible");
        game.step(&sf_game::TickInput {
            buttons: Buttons::empty(),
            commands: vec![sf_game::Command::SetTarget(sf_core::IVec2 {
                x: 40,
                y: 199,
            })],
        });
        let fire = controls.missile(&game).expect("a missile to fire");
        assert_eq!(fire.label, "Tirer un missile");
        assert_eq!(controls.mission_hint(Tip::Fly, &game).label, "Naviguer");
        assert_eq!(
            controls.mission_hint(Tip::Fire, &game).label,
            "Tirer un missile"
        );
    }

    #[test]
    fn a_helicopter_in_flight_offers_to_land() {
        let mut game = game_in_action();
        park_beside_active(&mut game, VehicleKind::Helicopter);
        press(&mut game, Buttons::BACKFLIP);
        assert_eq!(hatch_action(&game).map(Hatch::label), Some("Sortir"));
    }

    #[test]
    fn the_hatch_hint_names_the_backflip_control() {
        let pressed = |device| {
            Controls {
                device,
                keys: &Bindings::default(),
                names: &KeyNames::default(),
                pad: &PadBindings::default(),
            }
            .hatch(Hatch::Board)
        };
        assert_eq!(pressed(Device::Keyboard).label, "Entrer");
        let name = Bindings::default()
            .slot(Action::Backflip, 0)
            .label_in(&KeyNames::default());
        assert_eq!(pressed(Device::Keyboard).caps, [Cap::Text(name)]);
        assert_eq!(
            pressed(Device::Gamepad).caps,
            [Cap::Button(PadControl::Square)]
        );
        assert_eq!(
            pressed(Device::Touch).caps,
            [Cap::Button(PadControl::Square)]
        );
    }
}
