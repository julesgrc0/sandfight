use crate::layout::Rect;
use crate::touch::{PadControl, PadLayout, PadPart};

pub fn pad_report(
    pad: &PadLayout,
    blocked: Option<&Rect>,
    panel: [(&'static str, Option<Rect>); 2],
) -> String {
    let offered = pad
        .enabled_parts(blocked)
        .into_iter()
        .map(|(part, rect)| (part_name(part), rect, pad.idle.contains(part)));
    let framed = panel
        .into_iter()
        .filter_map(|(name, rect)| Some((name, rect?, false)));
    offered
        .chain(framed)
        .map(|(name, rect, idle)| {
            let Rect { x, y, w, h } = rect;
            format!("{name} {x} {y} {w} {h} {}", i32::from(idle))
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn part_name(part: PadPart) -> &'static str {
    let PadPart::Button(control) = part else {
        return "croix";
    };
    match control {
        PadControl::Cross => "tir",
        PadControl::Circle => "saut",
        PadControl::Square => "salto",
        PadControl::Triangle => "arme",
        PadControl::L1 => "zoom-moins",
        PadControl::R1 => "zoom-plus",
        PadControl::L2 => "visee-fine",
        PadControl::Options => "pause",
        PadControl::Chat => "chat",
        PadControl::Fuse => "meche",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch::pad_layout;

    #[test]
    fn every_offered_button_is_reported_with_its_rectangle() {
        let mut pad = pad_layout((844, 390), 0, 0);
        pad.shown = Default::default();
        pad.idle = Default::default();
        let jump = PadPart::Button(PadControl::Circle);
        pad.shown.insert(PadPart::Dpad);
        pad.shown.insert(jump);
        pad.idle.insert(jump);
        let bulb = Rect {
            x: 10,
            y: 20,
            w: 30,
            h: 40,
        };
        let report = pad_report(
            &pad,
            None,
            [("indice", Some(bulb)), ("pause-panneau", None)],
        );
        let entries: Vec<&str> = report.split(';').collect();
        let cross = pad.dpad.bounds();
        let circle = pad.face.button_bounds(PadControl::Circle).expect("jump");
        assert_eq!(
            entries,
            [
                format!("croix {} {} {} {} 0", cross.x, cross.y, cross.w, cross.h),
                format!("saut {} {} {} {} 1", circle.x, circle.y, circle.w, circle.h),
                "indice 10 20 30 40 0".to_string(),
            ]
        );
    }
}
