use crate::dialog::choice_layout;
use crate::hud::hud_layout;
use crate::platform::radio_bytes::decode_events;
use crate::resume::Kept;
use crate::settings::Settings;
use crate::settings_screen::{SETTINGS_TABS, settings_layout};
use crate::text_bridge::{decode_text, merge};
use crate::touch::{PadContext, TouchPoint, TouchTracker, pad_layout};
use proptest::prelude::*;

fn coordinate() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(f32::MAX),
        Just(f32::MIN),
        Just(0.0),
        -4000.0f32..4000.0,
        any::<f32>(),
    ]
}

fn finger() -> impl Strategy<Value = TouchPoint> {
    (0i32..4, coordinate(), coordinate()).prop_map(|(id, x, y)| TouchPoint {
        id,
        position: (x, y),
    })
}

fn side() -> impl Strategy<Value = i32> {
    prop_oneof![Just(1), Just(2), Just(16384), 1..=16384]
}

proptest! {
    #[test]
    fn touch_tracker_survives_hostile_points(
        frames in proptest::collection::vec(proptest::collection::vec(finger(), 0..=20), 1..8),
        width in side(),
        height in side(),
        with_pad in any::<bool>(),
        fuse in any::<u8>(),
        digging in any::<bool>(),
    ) {
        let layout = pad_layout((width, height), 0, 0);
        let context = PadContext { layout: &layout, blocked: None, fuse_seconds: fuse, digging, seconds: 1.0 / 60.0 };
        let mut tracker = TouchTracker::default();
        for points in &frames {
            let pad = with_pad.then_some(&context);
            tracker.update(points, pad);
        }
    }

    #[test]
    fn text_decoding_never_panics(reply in ".*", incoming in ".*", limit in 0usize..400) {
        let _ = decode_text(&reply);
        let mut current = String::new();
        merge(&mut current, &incoming, limit);
        prop_assert!(current.len() <= limit);
        prop_assert!(incoming.starts_with(&current));
    }

    #[test]
    fn structured_replies_never_panic(focused in any::<i64>(), values in proptest::collection::vec(".*", 0..4)) {
        let reply = serde_json::json!({ "focused": focused, "values": values }).to_string();
        let _ = decode_text(&reply);
    }

    #[test]
    fn radio_events_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) {
        let _ = decode_events(&bytes);
    }

    #[test]
    fn stored_settings_never_panic(text in ".*") {
        let _ = Settings::from_stored(Some(&text));
    }

    #[test]
    fn kept_state_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) {
        let _ = Kept::decode(&bytes);
    }

    #[test]
    fn layouts_hold_for_every_window_size(
        width in side(),
        height in side(),
        scale in 1i32..=8,
        coarse in any::<bool>(),
        web in any::<bool>(),
        count in 1i32..=6,
    ) {
        let screen = (width, height);
        let _ = pad_layout(screen, 0, 0);
        let _ = hud_layout(screen, scale);
        for tab in SETTINGS_TABS {
            let _ = settings_layout(tab, screen, scale, coarse, web);
        }
        let _ = choice_layout(screen, scale, 12 * scale, 14 * scale, count);
    }
}
