use proptest::prelude::*;
use sf_core::sort_by_rank;

fn key_of(item: &(i64, u8)) -> [i64; 4] {
    [item.0, 0, 0, 0]
}

#[test]
fn an_empty_list_stays_empty() {
    let mut items: Vec<(i64, u8)> = Vec::new();
    sort_by_rank(&mut items, key_of);
    assert!(items.is_empty());
}

#[test]
fn a_single_item_stays_in_place() {
    let mut items = vec![(7, 1)];
    sort_by_rank(&mut items, key_of);
    assert_eq!(items, vec![(7, 1)]);
}

#[test]
fn negative_ranks_come_first() {
    let mut items = vec![(3, 0), (-5, 1), (0, 2), (-1, 3)];
    sort_by_rank(&mut items, key_of);
    assert_eq!(items, vec![(-5, 1), (-1, 3), (0, 2), (3, 0)]);
}

#[test]
fn the_extremes_of_i64_keep_their_place() {
    let mut items = vec![
        (i64::MAX, 0),
        (0, 1),
        (i64::MIN, 2),
        (i64::MAX, 3),
        (i64::MIN, 4),
    ];
    sort_by_rank(&mut items, key_of);
    assert_eq!(
        items,
        vec![
            (i64::MIN, 2),
            (i64::MIN, 4),
            (0, 1),
            (i64::MAX, 0),
            (i64::MAX, 3)
        ]
    );
}

#[test]
fn later_components_break_ties() {
    let mut items = vec![(1, 2, 9), (1, 1, 8), (0, 5, 7)];
    sort_by_rank(&mut items, |&(a, b, _)| [a, b, 0, 0]);
    assert_eq!(items, vec![(0, 5, 7), (1, 1, 8), (1, 2, 9)]);
}

proptest! {
    #[test]
    fn equal_ranks_keep_their_order_like_a_stable_sort(
        keys in proptest::collection::vec(-4_i64..4, 0..200),
    ) {
        let items: Vec<(i64, u8)> = keys.iter().enumerate().map(|(at, key)| (*key, at as u8)).collect();
        let mut expected = items.clone();
        expected.sort_by_key(|item| item.0);
        let mut sorted = items;
        sort_by_rank(&mut sorted, key_of);
        prop_assert_eq!(sorted, expected);
    }

    #[test]
    fn four_components_match_a_stable_tuple_sort(
        keys in proptest::collection::vec((-2_i64..2, -2_i64..2, -2_i64..2, -2_i64..2), 0..200),
    ) {
        let items: Vec<((i64, i64, i64, i64), usize)> =
            keys.iter().copied().enumerate().map(|(at, key)| (key, at)).collect();
        let mut expected = items.clone();
        expected.sort_by_key(|item| item.0);
        let mut sorted = items;
        sort_by_rank(&mut sorted, |item| [item.0.0, item.0.1, item.0.2, item.0.3]);
        prop_assert_eq!(sorted, expected);
    }

    #[test]
    fn wide_keys_match_a_stable_sort(
        keys in proptest::collection::vec(prop_oneof![Just(i64::MIN), Just(i64::MAX), any::<i64>()], 0..100),
    ) {
        let items: Vec<(i64, u8)> = keys.iter().enumerate().map(|(at, key)| (*key, at as u8)).collect();
        let mut expected = items.clone();
        expected.sort_by_key(|item| item.0);
        let mut sorted = items;
        sort_by_rank(&mut sorted, key_of);
        prop_assert_eq!(sorted, expected);
    }
}
