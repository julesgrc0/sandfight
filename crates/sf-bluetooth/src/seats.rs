use sf_net::{LinkId, MAX_NEARBY_GUESTS};

pub(crate) struct Claim {
    pub replaced: Option<LinkId>,
    pub taken: Option<(usize, LinkId)>,
}

pub(crate) struct Seats<D> {
    holders: [Option<(D, LinkId)>; MAX_NEARBY_GUESTS],
    last: LinkId,
}

impl<D: Clone + PartialEq> Seats<D> {
    pub fn new() -> Seats<D> {
        Seats {
            holders: [const { None }; MAX_NEARBY_GUESTS],
            last: 0,
        }
    }

    pub fn claim(&mut self, device: D) -> Claim {
        let held = self
            .holders
            .iter()
            .position(|holder| holder.as_ref().is_some_and(|(owner, _)| *owner == device));
        let replaced = held.and_then(|seat| self.link_at(seat));
        let seat = held.or_else(|| self.holders.iter().position(Option::is_none));
        let taken = seat.map(|seat| {
            self.last = self.last.wrapping_add(1);
            self.holders[seat] = Some((device, self.last));
            (seat, self.last)
        });
        Claim { replaced, taken }
    }

    pub fn link_of(&self, device: D) -> Option<LinkId> {
        self.holders
            .iter()
            .flatten()
            .find(|(owner, _)| *owner == device)
            .map(|&(_, link)| link)
    }

    pub fn link_at(&self, seat: usize) -> Option<LinkId> {
        self.holders.get(seat)?.as_ref().map(|&(_, link)| link)
    }

    pub fn seat_of(&self, link: LinkId) -> Option<usize> {
        (0..self.holders.len()).find(|&seat| self.link_at(seat) == Some(link))
    }

    pub fn release(&mut self, link: LinkId) -> bool {
        let seat = self.seat_of(link);
        if let Some(seat) = seat {
            self.holders[seat] = None;
        }
        seat.is_some()
    }

    pub fn clear(&mut self) {
        self.holders = [const { None }; MAX_NEARBY_GUESTS];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Seats<u8> {
        let mut seats = Seats::new();
        for device in [10, 11, 12] {
            seats.claim(device);
        }
        seats
    }

    #[test]
    fn three_devices_sit_and_a_fourth_is_refused() {
        let mut seats = Seats::new();
        let taken: Vec<_> = [10u8, 11, 12]
            .into_iter()
            .map(|device| seats.claim(device).taken)
            .collect();
        assert_eq!(taken, [Some((0, 1)), Some((1, 2)), Some((2, 3))]);
        let refused = seats.claim(13);
        assert_eq!((refused.taken, refused.replaced), (None, None));
        assert_eq!(seats.link_of(13), None);
        assert_eq!(seats.link_of(11), Some(2));
    }

    #[test]
    fn reading_the_seat_again_replaces_the_link() {
        let mut seats = full();
        let again = seats.claim(11);
        assert_eq!(again.replaced, Some(2));
        assert_eq!(again.taken, Some((1, 4)));
        assert_eq!(seats.link_at(1), Some(4));
        assert_eq!(seats.seat_of(2), None);
        assert!(!seats.release(2));
        assert_eq!(seats.link_of(11), Some(4));
    }

    #[test]
    fn a_released_seat_goes_to_the_next_device() {
        let mut seats = full();
        assert_eq!(seats.seat_of(1), Some(0));
        assert!(seats.release(1));
        assert!(!seats.release(1));
        assert_eq!(seats.link_at(0), None);
        assert_eq!(seats.claim(13).taken, Some((0, 4)));
        seats.clear();
        assert_eq!(seats.link_at(2), None);
        assert_eq!(seats.claim(14).taken, Some((0, 5)));
    }
}
