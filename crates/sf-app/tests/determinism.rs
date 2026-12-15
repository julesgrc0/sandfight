use sf_app::hotseat::HotSeatBuild;
use sf_app::setup::{LocalSetup, Seat};
use sf_app::timestep::Timestep;
use sf_game::{BotLevel, MapSize, TickInput};

const TICKS: u32 = 480;
const SEED: u64 = 11;

fn bot_setup() -> LocalSetup {
    let mut setup = LocalSetup::new();
    setup.set_seat_count(4);
    setup.seats = vec![Seat::Bot(BotLevel::Moyen); 4];
    setup.settings.map_size = MapSize::Small;
    setup
}

fn checksum_after(ticks: u32, frame_seconds: f32) -> u64 {
    let mut local = HotSeatBuild::new(&bot_setup(), SEED).into_match();
    let mut timestep = Timestep::new();
    let mut done = 0;
    while done < ticks {
        for _ in 0..timestep.advance(frame_seconds, false) {
            if done < ticks {
                local.tick(TickInput::default());
                done += 1;
            }
        }
    }
    local.game().world().checksum()
}

#[test]
fn frame_pace_does_not_change_the_world() {
    let reference = checksum_after(TICKS, 1.0 / 60.0);
    for frame_seconds in [1.0 / 30.0, 1.0 / 120.0, 1.0 / 144.0, 1.0 / 240.0, 0.07] {
        assert_eq!(
            checksum_after(TICKS, frame_seconds),
            reference,
            "pas d'image {frame_seconds}"
        );
    }
}

#[test]
fn the_world_does_evolve_between_ticks() {
    assert_ne!(
        checksum_after(TICKS, 1.0 / 60.0),
        checksum_after(60, 1.0 / 60.0)
    );
}
