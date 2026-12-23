use crate::touch::{PadControl, PadPart, PadParts};
use sf_game::{Aiming, Game, Motion, Phase, WeaponKind};

#[derive(Clone, Copy, Debug)]
pub struct PadMoment {
    pub local_turn: bool,
    pub menu_open: bool,
    pub chat_available: bool,
    pub zoom: i32,
    pub zoom_range: (i32, i32),
    pub choosing: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PadNeeds {
    pub phase: Phase,
    pub weapon: WeaponKind,
    pub motion: Option<Motion>,
    pub salvo_started: bool,
    pub has_ammo: bool,
    pub target_set: bool,
    pub moment: PadMoment,
}

impl PadNeeds {
    pub fn of(game: &Game, moment: PadMoment) -> PadNeeds {
        let weapon = game.selected_weapon();
        let unit = game
            .active_unit()
            .and_then(|id| game.units().get(usize::from(id)));
        PadNeeds {
            phase: game.phase(),
            weapon,
            motion: unit.filter(|unit| unit.alive).map(|unit| unit.motion),
            salvo_started: game.shots_left() < weapon.spec().shots,
            has_ammo: unit.is_some_and(|unit| game.ammo(unit.id, weapon) != 0),
            target_set: game.target().is_some(),
            moment,
        }
    }
}

pub fn useful_parts(needs: &PadNeeds) -> PadParts {
    let moment = needs.moment;
    let turn = moment.local_turn && !moment.choosing;
    let action = turn && needs.phase == Phase::Action;
    let intro = turn && needs.phase == Phase::TurnIntro;
    let acting = action || (turn && needs.phase == Phase::Retreat);
    let spec = needs.weapon.spec();
    let mobile = needs
        .motion
        .is_some_and(|motion| !matches!(motion, Motion::Aboard | Motion::Parachute));
    let drilling = needs.motion == Some(Motion::Drilling);
    let roped = needs.motion == Some(Motion::Roped);
    let aimed = matches!(spec.aiming, Aiming::Angle | Aiming::AngleAndPower);
    let loaded = needs.salvo_started || needs.has_ammo;
    let can_fire = action && loaded && (spec.aiming != Aiming::Target || needs.target_set);
    let confirms = moment.menu_open && (action || intro);
    let can_switch = (action && !needs.salvo_started) || intro;
    let (lowest, highest) = moment.zoom_range;
    let rules = [
        (PadPart::Dpad, acting && mobile),
        (
            PadPart::Button(PadControl::Cross),
            can_fire || confirms || (acting && drilling),
        ),
        (PadPart::Button(PadControl::Circle), acting && mobile),
        (
            PadPart::Button(PadControl::Square),
            acting && mobile && !drilling && !roped,
        ),
        (
            PadPart::Button(PadControl::Triangle),
            can_switch || (turn && moment.menu_open),
        ),
        (PadPart::Button(PadControl::L2), action && aimed),
        (
            PadPart::Button(PadControl::Fuse),
            (action || intro) && spec.uses_fuse,
        ),
        (PadPart::Button(PadControl::Options), true),
        (PadPart::Button(PadControl::Chat), moment.chat_available),
        (PadPart::Button(PadControl::L1), moment.zoom > lowest),
        (PadPart::Button(PadControl::R1), moment.zoom < highest),
    ];
    let mut parts = PadParts::default();
    for (part, useful) in rules {
        if useful {
            parts.insert(part);
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_game::{game_in_action, game_in_time_choice};

    const DPAD: PadPart = PadPart::Dpad;
    const FIRE: PadPart = PadPart::Button(PadControl::Cross);
    const JUMP: PadPart = PadPart::Button(PadControl::Circle);
    const FLIP: PadPart = PadPart::Button(PadControl::Square);
    const WEAPON: PadPart = PadPart::Button(PadControl::Triangle);
    const PRECISE: PadPart = PadPart::Button(PadControl::L2);
    const FUSE: PadPart = PadPart::Button(PadControl::Fuse);
    const PAUSE: PadPart = PadPart::Button(PadControl::Options);
    const CHAT: PadPart = PadPart::Button(PadControl::Chat);
    const ZOOM_OUT: PadPart = PadPart::Button(PadControl::L1);
    const ZOOM_IN: PadPart = PadPart::Button(PadControl::R1);
    const PLAY: [PadPart; 8] = [DPAD, FIRE, JUMP, FLIP, WEAPON, PRECISE, FUSE, CHAT];
    const EVERY: [PadPart; 11] = [
        DPAD, FIRE, JUMP, FLIP, WEAPON, PRECISE, FUSE, PAUSE, CHAT, ZOOM_OUT, ZOOM_IN,
    ];

    fn needs(phase: Phase, weapon: WeaponKind, motion: Motion) -> PadNeeds {
        PadNeeds {
            phase,
            weapon,
            motion: Some(motion),
            salvo_started: false,
            has_ammo: true,
            target_set: false,
            moment: PadMoment {
                local_turn: true,
                menu_open: false,
                chat_available: true,
                zoom: 3,
                zoom_range: (1, 6),
                choosing: false,
            },
        }
    }

    fn shown(needs: &PadNeeds) -> Vec<PadPart> {
        let parts = useful_parts(needs);
        PLAY.into_iter()
            .filter(|part| parts.contains(*part))
            .collect()
    }

    #[test]
    fn each_phase_weapon_and_movement_shows_its_own_buttons() {
        use Motion::{Airborne, Drilling, Grounded, Roped};
        use Phase::{Action, Drop, MatchOver, Resolve, Retreat, RoundOver, TurnIntro};
        use WeaponKind::{Airstrike, Clone, Drill, Dynamite, Grenade, Rifle, Rocket};
        let walk = [DPAD, FIRE, JUMP, FLIP, WEAPON];
        let aimed = [DPAD, FIRE, JUMP, FLIP, WEAPON, PRECISE, CHAT];
        let plain = [walk.as_slice(), &[CHAT]].concat();
        let fused = [DPAD, FIRE, JUMP, FLIP, WEAPON, PRECISE, FUSE, CHAT];
        let untargeted = [DPAD, JUMP, FLIP, WEAPON, CHAT];
        let retreat = [DPAD, JUMP, FLIP, CHAT];
        let roped = [DPAD, JUMP, CHAT];
        let drilling = [DPAD, FIRE, JUMP, CHAT];
        let cases: Vec<(Phase, WeaponKind, Motion, &[PadPart])> = vec![
            (Action, Rocket, Grounded, &aimed),
            (Action, Rocket, Airborne, &aimed),
            (Action, Grenade, Grounded, &fused),
            (Action, Rifle, Grounded, &aimed),
            (Action, Dynamite, Grounded, &plain),
            (Action, Drill, Grounded, &plain),
            (Action, Clone, Grounded, &plain),
            (Action, Airstrike, Grounded, &untargeted),
            (
                Action,
                Rocket,
                Roped,
                &[DPAD, FIRE, JUMP, WEAPON, PRECISE, CHAT],
            ),
            (Action, Dynamite, Roped, &[DPAD, FIRE, JUMP, WEAPON, CHAT]),
            (Retreat, Rocket, Grounded, &retreat),
            (Retreat, Grenade, Airborne, &retreat),
            (Retreat, Rocket, Roped, &roped),
            (Retreat, Drill, Drilling, &drilling),
            (TurnIntro, Rocket, Grounded, &[WEAPON, CHAT]),
            (TurnIntro, Grenade, Grounded, &[WEAPON, FUSE, CHAT]),
            (Drop, Grenade, Grounded, &[CHAT]),
            (Resolve, Grenade, Grounded, &[CHAT]),
            (RoundOver, Grenade, Grounded, &[CHAT]),
            (MatchOver, Grenade, Grounded, &[CHAT]),
            (Phase::TimeChoice, Grenade, Grounded, &[CHAT]),
        ];
        for (phase, weapon, motion, expected) in cases {
            assert!(
                useful_parts(&needs(phase, weapon, motion)).contains(PAUSE),
                "{phase:?}"
            );
            assert_eq!(
                shown(&needs(phase, weapon, motion)),
                expected,
                "{phase:?} {weapon:?} {motion:?}"
            );
        }
    }

    #[test]
    fn someone_else_s_turn_leaves_only_pause_chat_and_zoom() {
        for phase in [Phase::Action, Phase::Retreat, Phase::TurnIntro] {
            let mut waiting = needs(phase, WeaponKind::Grenade, Motion::Grounded);
            waiting.moment.local_turn = false;
            assert_eq!(shown(&waiting), [CHAT], "{phase:?}");
            let parts = useful_parts(&waiting);
            for part in [PAUSE, ZOOM_OUT, ZOOM_IN] {
                assert!(parts.contains(part), "{part:?}");
            }
        }
        let mut choosing = needs(Phase::Action, WeaponKind::Rocket, Motion::Grounded);
        choosing.moment.choosing = true;
        assert_eq!(shown(&choosing), [CHAT]);
    }

    #[test]
    fn fire_needs_something_to_shoot_or_to_confirm() {
        let mut empty = needs(Phase::Action, WeaponKind::Dynamite, Motion::Grounded);
        empty.has_ammo = false;
        assert!(!useful_parts(&empty).contains(FIRE));
        empty.moment.menu_open = true;
        assert!(useful_parts(&empty).contains(FIRE));
        let mut salvo = needs(Phase::Action, WeaponKind::Rifle, Motion::Grounded);
        salvo.salvo_started = true;
        salvo.has_ammo = false;
        assert!(useful_parts(&salvo).contains(FIRE));
        assert!(!useful_parts(&salvo).contains(WEAPON));
        salvo.moment.menu_open = true;
        assert!(useful_parts(&salvo).contains(WEAPON));
        let mut aimed = needs(Phase::Action, WeaponKind::Teleporter, Motion::Grounded);
        assert!(!useful_parts(&aimed).contains(FIRE));
        aimed.target_set = true;
        assert!(useful_parts(&aimed).contains(FIRE));
        let mut intro = needs(Phase::TurnIntro, WeaponKind::Rocket, Motion::Grounded);
        intro.moment.menu_open = true;
        assert!(useful_parts(&intro).contains(FIRE));
        let mut late = needs(Phase::Resolve, WeaponKind::Rocket, Motion::Grounded);
        late.moment.menu_open = true;
        assert_eq!(shown(&late), [WEAPON, CHAT]);
    }

    #[test]
    fn a_dead_or_absent_unit_cannot_move() {
        let mut gone = needs(Phase::Retreat, WeaponKind::Rocket, Motion::Grounded);
        gone.motion = None;
        assert_eq!(shown(&gone), [CHAT]);
    }

    #[test]
    fn chat_and_zoom_follow_what_they_can_do() {
        let mut needs = needs(Phase::Action, WeaponKind::Rocket, Motion::Grounded);
        needs.moment.chat_available = false;
        needs.moment.zoom = 1;
        let parts = useful_parts(&needs);
        assert!(!parts.contains(CHAT) && !parts.contains(ZOOM_OUT));
        assert!(parts.contains(ZOOM_IN) && parts.contains(PAUSE));
        needs.moment.zoom = 6;
        let parts = useful_parts(&needs);
        assert!(parts.contains(ZOOM_OUT) && !parts.contains(ZOOM_IN));
        needs.moment.zoom_range = (6, 6);
        let parts = useful_parts(&needs);
        assert!(!parts.contains(ZOOM_OUT) && !parts.contains(ZOOM_IN));
    }

    #[test]
    fn a_running_game_describes_itself() {
        let moment = needs(Phase::Action, WeaponKind::Rocket, Motion::Grounded).moment;
        let action = PadNeeds::of(&game_in_action(), moment);
        assert_eq!(
            (action.phase, action.weapon),
            (Phase::Action, WeaponKind::Rocket)
        );
        assert!(action.motion.is_some() && action.has_ammo);
        assert!(!action.salvo_started && !action.target_set);
        assert_eq!(
            PadNeeds::of(&game_in_time_choice(), moment).phase,
            Phase::TimeChoice
        );
        let parts = useful_parts(&action);
        assert!(
            EVERY
                .into_iter()
                .all(|part| parts.contains(part) == (part != FUSE))
        );
    }
}
