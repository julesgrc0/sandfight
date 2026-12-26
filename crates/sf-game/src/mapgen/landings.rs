use sf_core::IRect;

pub(super) const NONE: u32 = u32::MAX;

struct Record {
    from: u32,
    ends: [u32; 6],
    read: IRect,
}

pub(super) struct Landings {
    slots: Vec<u32>,
    records: Vec<Record>,
}

impl Landings {
    pub(super) fn new(cells: usize) -> Landings {
        Landings {
            slots: vec![NONE; cells],
            records: Vec::new(),
        }
    }

    pub(super) fn get(&self, from: usize) -> Option<[u32; 6]> {
        let slot = self.slots[from];
        (slot != NONE).then(|| self.records[slot as usize].ends)
    }

    pub(super) fn keep(&mut self, from: usize, ends: [u32; 6], read: IRect) {
        self.slots[from] = self.records.len() as u32;
        self.records.push(Record {
            from: from as u32,
            ends,
            read,
        });
    }

    pub(super) fn forget(&mut self, changed: IRect) {
        let mut at = 0;
        while at < self.records.len() {
            if self.records[at].read.intersect(&changed).is_empty() {
                at += 1;
                continue;
            }
            let gone = self.records.swap_remove(at);
            self.slots[gone.from as usize] = NONE;
            if let Some(moved) = self.records.get(at) {
                self.slots[moved.from as usize] = at as u32;
            }
        }
    }

    pub(super) fn clear(&mut self) {
        for record in self.records.drain(..) {
            self.slots[record.from as usize] = NONE;
        }
    }
}
