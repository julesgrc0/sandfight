use crate::touch::{PadControl, PadLayout, PadPart, PadParts};
use sf_game::{Aiming, Game, Motion, Phase, VehicleKind, WeaponKind};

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
    pub vehicle: Option<VehicleKind>,
    pub salvo_started: bool,
    pub has_ammo: bool,
    pub target_set: bool,
    pub sheep_out: bool,
    pub hatch_stuck: bool,
    pub hatch_waiting: bool,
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
            vehicle: unit
                .and_then(|unit| game.vehicle_of(unit.id))
                .map(|vehicle| vehicle.kind),
            salvo_started: game.shots_left() < weapon.spec().shots,
            has_ammo: unit.is_some_and(|unit| game.ammo(unit.id, weapon) != 0),
            target_set: game.target().is_some(),
            sheep_out: game.detonable_sheep(),
            hatch_stuck: unit.is_some_and(|unit| game.hatch_stuck(unit.id)),
            hatch_waiting: unit
                .and_then(|unit| game.vehicle_of(unit.id))
                .is_some_and(|vehicle| vehicle.leaving),
            moment,
        }
    }
}

const TURN_PARTS: [PadPart; 5] = [
    PadPart::Dpad,
    PadPart::Button(PadControl::Cross),
    PadPart::Button(PadControl::Circle),
    PadPart::Button(PadControl::Square),
    PadPart::Button(PadControl::Triangle),
];

const ZOOM_PARTS: [PadPart; 2] = [
    PadPart::Button(PadControl::L1),
    PadPart::Button(PadControl::R1),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadShow {
    pub shown: PadParts,
    pub idle: PadParts,
    pub fine: bool,
    pub sights_only: bool,
}

impl PadShow {
    pub fn dress(self, pad: &mut PadLayout) {
        pad.shown = self.shown;
        pad.idle = self.idle;
        pad.fine = self.fine;
        pad.sights_only = self.sights_only;
    }
}

fn can_aim_finely(needs: &PadNeeds) -> bool {
    let acting = needs.moment.local_turn && !needs.moment.choosing && needs.phase == Phase::Action;
    let aimed = matches!(
        needs.weapon.spec().aiming,
        Aiming::Angle | Aiming::AngleAndPower | Aiming::TargetAndPower
    );
    acting
        && match needs.vehicle {
            Some(kind) => kind == VehicleKind::Tank,
            None => aimed,
        }
}

fn can_switch_weapons(needs: &PadNeeds) -> bool {
    let turn = needs.moment.local_turn && !needs.moment.choosing;
    let driving = needs.motion == Some(Motion::Driving);
    turn && !driving
        && ((needs.phase == Phase::Action && !needs.salvo_started)
            || needs.phase == Phase::TurnIntro)
}

fn menu_in_hand(needs: &PadNeeds) -> bool {
    needs.moment.local_turn && !needs.moment.choosing && needs.moment.menu_open
}

pub fn pad_show(needs: &PadNeeds) -> PadShow {
    let useful = useful_parts(needs);
    let fine = can_aim_finely(needs);
    let mut show = PadShow {
        shown: useful,
        idle: PadParts::default(),
        fine,
        sights_only: fine && !can_switch_weapons(needs) && !menu_in_hand(needs),
    };
    for part in standing_parts(needs) {
        if !useful.contains(part) {
            show.shown.insert(part);
            show.idle.insert(part);
        }
    }
    show
}

fn standing_parts(needs: &PadNeeds) -> impl Iterator<Item = PadPart> {
    let moment = needs.moment;
    let turn = moment.local_turn
        && !moment.choosing
        && !matches!(
            needs.phase,
            Phase::TimeChoice | Phase::RoundOver | Phase::MatchOver
        );
    TURN_PARTS
        .into_iter()
        .filter(move |_| turn)
        .chain(ZOOM_PARTS)
}

fn useful_parts(needs: &PadNeeds) -> PadParts {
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
    let driving = needs.motion == Some(Motion::Driving);
    let loaded = needs.salvo_started || needs.has_ammo;
    let can_fire =
        action && (driving || (loaded && (!spec.aiming.needs_target() || needs.target_set)));
    let confirms = moment.menu_open && (action || intro);
    let (lowest, highest) = moment.zoom_range;
    let rules = [
        (PadPart::Dpad, acting && mobile),
        (
            PadPart::Button(PadControl::Cross),
            can_fire || confirms || (acting && (drilling || needs.sheep_out)),
        ),
        (PadPart::Button(PadControl::Circle), acting && mobile),
        (
            PadPart::Button(PadControl::Square),
            (acting && mobile && !drilling && !roped && !needs.hatch_stuck)
                || (turn && needs.hatch_waiting),
        ),
        (
            PadPart::Button(PadControl::Triangle),
            can_switch_weapons(needs) || menu_in_hand(needs) || can_aim_finely(needs),
        ),
        (
            PadPart::Button(PadControl::Fuse),
            (action || intro) && spec.uses_fuse && !driving,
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
    use sf_game::{Buttons, TickInput};

    const DPAD: PadPart = PadPart::Dpad;
    const FIRE: PadPart = PadPart::Button(PadControl::Cross);
    const JUMP: PadPart = PadPart::Button(PadControl::Circle);
    const FLIP: PadPart = PadPart::Button(PadControl::Square);
    const WEAPON: PadPart = PadPart::Button(PadControl::Triangle);
    const FUSE: PadPart = PadPart::Button(PadControl::Fuse);
    const PAUSE: PadPart = PadPart::Button(PadControl::Options);
    const CHAT: PadPart = PadPart::Button(PadControl::Chat);
    const ZOOM_OUT: PadPart = PadPart::Button(PadControl::L1);
    const ZOOM_IN: PadPart = PadPart::Button(PadControl::R1);
    const PLAY: [PadPart; 7] = [DPAD, FIRE, JUMP, FLIP, WEAPON, FUSE, CHAT];
    const STANDING: [PadPart; 5] = [DPAD, FIRE, JUMP, FLIP, WEAPON];
    const EVERY: [PadPart; 10] = [
        DPAD, FIRE, JUMP, FLIP, WEAPON, FUSE, PAUSE, CHAT, ZOOM_OUT, ZOOM_IN,
    ];

    fn needs(phase: Phase, weapon: WeaponKind, motion: Motion) -> PadNeeds {
        PadNeeds {
            phase,
            weapon,
            motion: Some(motion),
            vehicle: None,
            salvo_started: false,
            has_ammo: true,
            target_set: false,
            sheep_out: false,
            hatch_stuck: false,
            hatch_waiting: false,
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

    fn among(parts: PadParts) -> Vec<PadPart> {
        PLAY.into_iter()
            .filter(|part| parts.contains(*part))
            .collect()
    }

    fn shown(needs: &PadNeeds) -> Vec<PadPart> {
        among(pad_show(needs).shown)
    }

    fn live(needs: &PadNeeds) -> Vec<PadPart> {
        let show = pad_show(needs);
        among(show.shown)
            .into_iter()
            .filter(|part| !show.idle.contains(*part))
            .collect()
    }

    fn assert_zoom_stays(needs: &PadNeeds) {
        let show = pad_show(needs);
        for part in [ZOOM_OUT, ZOOM_IN] {
            assert!(show.shown.contains(part), "{needs:?}");
        }
    }

    #[test]
    fn each_phase_weapon_and_movement_shows_its_own_buttons() {
        use Motion::{Airborne, Drilling, Grounded, Roped};
        use Phase::{Action, Drop, MatchOver, Resolve, Retreat, RoundOver, TurnIntro};
        use WeaponKind::{Airstrike, Clone, Drill, Dynamite, Grenade, Rifle, Rocket};
        let walk = [DPAD, FIRE, JUMP, FLIP, WEAPON];
        let plain = [walk.as_slice(), &[CHAT]].concat();
        let fused = [DPAD, FIRE, JUMP, FLIP, WEAPON, FUSE, CHAT];
        let untargeted = [DPAD, JUMP, FLIP, WEAPON, CHAT];
        let retreat = [DPAD, JUMP, FLIP, CHAT];
        let roped = [DPAD, JUMP, CHAT];
        let drilling = [DPAD, FIRE, JUMP, CHAT];
        let cases: Vec<(Phase, WeaponKind, Motion, &[PadPart])> = vec![
            (Action, Rocket, Grounded, &plain),
            (Action, Rocket, Airborne, &plain),
            (Action, Grenade, Grounded, &fused),
            (Action, Rifle, Grounded, &plain),
            (Action, Dynamite, Grounded, &plain),
            (Action, Drill, Grounded, &plain),
            (Action, Clone, Grounded, &plain),
            (Action, Airstrike, Grounded, &untargeted),
            (Action, Rocket, Roped, &[DPAD, FIRE, JUMP, WEAPON, CHAT]),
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
            let context = format!("{phase:?} {weapon:?} {motion:?}");
            let needs = needs(phase, weapon, motion);
            let show = pad_show(&needs);
            let standing = !matches!(phase, RoundOver | MatchOver | Phase::TimeChoice);
            assert!(show.shown.contains(PAUSE), "{context}");
            assert!(!show.idle.contains(PAUSE), "{context}");
            assert_zoom_stays(&needs);
            assert_eq!(live(&needs), expected, "{context}");
            let present: Vec<PadPart> = PLAY
                .into_iter()
                .filter(|part| expected.contains(part) || (standing && STANDING.contains(part)))
                .collect();
            assert_eq!(among(show.shown), present, "{context}");
            for part in EVERY {
                let resting = standing && STANDING.contains(&part) && !expected.contains(&part);
                assert_eq!(show.idle.contains(part), resting, "{context} {part:?}");
            }
        }
    }

    #[test]
    fn someone_else_s_turn_leaves_only_pause_chat_and_zoom() {
        for phase in [Phase::Action, Phase::Retreat, Phase::TurnIntro] {
            let mut waiting = needs(phase, WeaponKind::Grenade, Motion::Grounded);
            waiting.moment.local_turn = false;
            assert_eq!(shown(&waiting), [CHAT], "{phase:?}");
            assert_eq!(pad_show(&waiting).idle, PadParts::default(), "{phase:?}");
            assert!(pad_show(&waiting).shown.contains(PAUSE));
            assert_zoom_stays(&waiting);
        }
        let mut choosing = needs(Phase::Action, WeaponKind::Rocket, Motion::Grounded);
        choosing.moment.choosing = true;
        assert_eq!(shown(&choosing), [CHAT]);
        assert_zoom_stays(&choosing);
    }

    #[test]
    fn fire_needs_something_to_shoot_or_to_confirm() {
        let mut empty = needs(Phase::Action, WeaponKind::Dynamite, Motion::Grounded);
        empty.has_ammo = false;
        assert!(!live(&empty).contains(&FIRE));
        assert!(shown(&empty).contains(&FIRE));
        empty.moment.menu_open = true;
        assert!(live(&empty).contains(&FIRE));
        let mut salvo = needs(Phase::Action, WeaponKind::Rifle, Motion::Grounded);
        salvo.salvo_started = true;
        salvo.has_ammo = false;
        assert!(live(&salvo).contains(&FIRE));
        assert!(live(&salvo).contains(&WEAPON) && pad_show(&salvo).sights_only);
        salvo.moment.menu_open = true;
        assert!(live(&salvo).contains(&WEAPON));
        let mut aimed = needs(Phase::Action, WeaponKind::Teleporter, Motion::Grounded);
        assert!(!live(&aimed).contains(&FIRE));
        aimed.target_set = true;
        assert!(live(&aimed).contains(&FIRE));
        let mut intro = needs(Phase::TurnIntro, WeaponKind::Rocket, Motion::Grounded);
        intro.moment.menu_open = true;
        assert!(live(&intro).contains(&FIRE));
        let mut late = needs(Phase::Resolve, WeaponKind::Rocket, Motion::Grounded);
        late.moment.menu_open = true;
        assert_eq!(live(&late), [WEAPON, CHAT]);
    }

    #[test]
    fn the_cross_stays_live_while_a_sheep_runs_and_waits_for_a_target() {
        let mut retreat = needs(Phase::Retreat, WeaponKind::Sheep, Motion::Grounded);
        assert!(!live(&retreat).contains(&FIRE));
        retreat.sheep_out = true;
        assert!(live(&retreat).contains(&FIRE));
        let mut missile = needs(Phase::Action, WeaponKind::HomingMissile, Motion::Grounded);
        assert!(!live(&missile).contains(&FIRE));
        missile.target_set = true;
        assert!(live(&missile).contains(&FIRE));
    }

    #[test]
    fn a_dead_or_absent_unit_cannot_move() {
        let mut gone = needs(Phase::Retreat, WeaponKind::Rocket, Motion::Grounded);
        gone.motion = None;
        assert_eq!(live(&gone), [CHAT]);
        assert_eq!(shown(&gone), [DPAD, FIRE, JUMP, FLIP, WEAPON, CHAT]);
    }

    #[test]
    fn chat_hides_and_zoom_rests_when_they_can_do_nothing() {
        let mut needs = needs(Phase::Action, WeaponKind::Rocket, Motion::Grounded);
        needs.moment.chat_available = false;
        needs.moment.zoom = 1;
        let show = pad_show(&needs);
        assert!(!show.shown.contains(CHAT) && !show.idle.contains(CHAT));
        assert!(show.idle.contains(ZOOM_OUT) && !show.idle.contains(ZOOM_IN));
        assert_zoom_stays(&needs);
        needs.moment.zoom = 6;
        let show = pad_show(&needs);
        assert!(!show.idle.contains(ZOOM_OUT) && show.idle.contains(ZOOM_IN));
        needs.moment.zoom_range = (6, 6);
        let show = pad_show(&needs);
        assert!(show.idle.contains(ZOOM_OUT) && show.idle.contains(ZOOM_IN));
        assert_zoom_stays(&needs);
    }

    #[test]
    fn a_whole_local_turn_never_loses_a_button() {
        let mut game = game_in_action();
        let turn = (game.active_player(), game.active_unit());
        let mut moment = needs(Phase::Action, WeaponKind::Rocket, Motion::Grounded).moment;
        let mut seen = Vec::new();
        for tick in 0..5000 {
            moment.local_turn = (game.active_player(), game.active_unit()) == turn;
            if !moment.local_turn {
                break;
            }
            let phase = game.phase();
            if matches!(phase, Phase::RoundOver | Phase::MatchOver) {
                break;
            }
            if !seen.contains(&phase) {
                seen.push(phase);
            }
            let show = pad_show(&PadNeeds::of(&game, moment));
            for part in STANDING {
                assert!(show.shown.contains(part), "{phase:?} {part:?} {tick}");
            }
            let buttons = if (5..35).contains(&tick) {
                Buttons::FIRE
            } else {
                Buttons::empty()
            };
            game.step(&TickInput {
                buttons,
                ..TickInput::default()
            });
        }
        for phase in [Phase::Action, Phase::Retreat, Phase::Resolve] {
            assert!(seen.contains(&phase), "{phase:?} {seen:?}");
        }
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
        let show = pad_show(&action);
        assert!(
            EVERY
                .into_iter()
                .all(|part| show.shown.contains(part) == (part != FUSE))
        );
        assert_eq!(show.idle, PadParts::default());
    }

    #[test]
    fn triangle_serves_the_weapons_the_sights_or_both() {
        use Phase::{Action, Retreat, TurnIntro};
        use WeaponKind::{Dynamite, Rifle, Rocket};
        let read = |needs: &PadNeeds| {
            let show = pad_show(needs);
            let live = show.shown.contains(WEAPON) && !show.idle.contains(WEAPON);
            (live, show.fine, show.sights_only)
        };
        let on_foot = |phase, weapon| needs(phase, weapon, Motion::Grounded);
        assert_eq!(read(&on_foot(Action, Rocket)), (true, true, false));
        assert_eq!(read(&on_foot(Action, Dynamite)), (true, false, false));
        assert_eq!(read(&on_foot(TurnIntro, Rocket)), (true, false, false));
        assert_eq!(read(&on_foot(Retreat, Rocket)), (false, false, false));
        let mut salvo = on_foot(Action, Rifle);
        salvo.salvo_started = true;
        assert_eq!(read(&salvo), (true, true, true));
        salvo.moment.menu_open = true;
        assert_eq!(read(&salvo), (true, true, false));
        for (kind, aims) in [
            (VehicleKind::Tank, true),
            (VehicleKind::Helicopter, false),
            (VehicleKind::Borer, false),
            (VehicleKind::Submarine, false),
        ] {
            let mut aboard = needs(Action, Rocket, Motion::Driving);
            aboard.vehicle = Some(kind);
            assert_eq!(read(&aboard), (aims, aims, aims), "{kind:?}");
        }
    }

    #[test]
    fn aboard_a_tank_the_pad_drives_and_keeps_triangle_for_the_sights() {
        let driving = PadNeeds {
            target_set: false,
            sheep_out: false,
            has_ammo: false,
            vehicle: Some(VehicleKind::Tank),
            ..needs(Phase::Action, WeaponKind::Airstrike, Motion::Driving)
        };
        let useful = useful_parts(&driving);
        assert!(pad_show(&driving).fine && pad_show(&driving).sights_only);
        for part in [DPAD, FIRE, JUMP, FLIP, WEAPON] {
            assert!(useful.contains(part), "{part:?}");
        }
        assert!(!useful.contains(FUSE));
    }
}
