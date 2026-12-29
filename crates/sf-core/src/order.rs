type Ranked = ([i64; 4], u32);

pub fn sort_by_rank<T>(items: &mut Vec<T>, rank: impl Fn(&T) -> [i64; 4]) {
    if items.len() < 2 {
        return;
    }
    let mut order: Vec<Ranked> = items
        .iter()
        .enumerate()
        .map(|(position, item)| (rank(item), position as u32))
        .collect();
    sort_ranked(&mut order);
    let mut slots: Vec<Option<T>> = items.drain(..).map(Some).collect();
    items.extend(
        order
            .iter()
            .filter_map(|&(_, position)| slots[position as usize].take()),
    );
}

#[inline(never)]
fn sort_ranked(order: &mut [Ranked]) {
    order.sort_unstable();
}
