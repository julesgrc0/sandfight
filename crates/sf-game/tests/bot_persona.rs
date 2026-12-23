use sf_game::Personality;

#[test]
fn seats_of_one_match_have_different_personalities() {
    let mut first_seat = Vec::new();
    for seed in 0..50u64 {
        let mut drawn: Vec<Personality> = Vec::new();
        for player in 0..4u8 {
            let personality = Personality::for_seat(player, seed ^ u64::from(player));
            assert!(!drawn.contains(&personality), "{seed} {player}");
            drawn.push(personality);
        }
        first_seat.push(drawn[0]);
    }
    for personality in Personality::ALL {
        assert!(first_seat.contains(&personality), "{personality:?}");
    }
}
