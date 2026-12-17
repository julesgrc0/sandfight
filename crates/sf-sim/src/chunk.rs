use sf_core::IRect;

pub const CHUNK_SIZE: i32 = 64;

#[derive(Clone)]
pub(crate) struct ChunkGrid {
    bounds: IRect,
    columns: i32,
    current: Vec<IRect>,
    next: Vec<IRect>,
    render: Vec<IRect>,
    render_all: bool,
}

impl ChunkGrid {
    pub(crate) fn new(width: i32, height: i32) -> ChunkGrid {
        let columns = chunks_spanning(width);
        let count = columns as usize * chunks_spanning(height) as usize;
        ChunkGrid {
            bounds: IRect::from_pos_size(0, 0, width, height),
            columns,
            current: vec![IRect::EMPTY; count],
            next: vec![IRect::EMPTY; count],
            render: vec![IRect::EMPTY; count],
            render_all: true,
        }
    }

    pub(crate) fn columns(&self) -> i32 {
        self.columns
    }

    pub(crate) fn slot(&self, column: i32, row: i32) -> usize {
        self.index(column, row)
    }

    pub(crate) fn dirty_at(&self, slot: usize) -> IRect {
        self.current[slot]
    }

    pub(crate) fn pending(&self) -> usize {
        self.next.iter().filter(|rect| !rect.is_empty()).count()
    }

    pub(crate) fn pending_areas(&self) -> Vec<IRect> {
        self.next
            .iter()
            .enumerate()
            .filter(|(_, rect)| !rect.is_empty())
            .map(|(slot, _)| chunk_area(slot as i32 % self.columns, slot as i32 / self.columns))
            .collect()
    }

    pub(crate) fn scanned(&self) -> usize {
        self.current.iter().filter(|rect| !rect.is_empty()).count()
    }

    pub(crate) fn begin_tick(&mut self) {
        std::mem::swap(&mut self.current, &mut self.next);
        self.next.fill(IRect::EMPTY);
    }

    pub(crate) fn mark(&mut self, rect: IRect) {
        let rect = IRect::new(
            rect.min_x.max(self.bounds.min_x),
            rect.min_y.max(self.bounds.min_y),
            rect.max_x.min(self.bounds.max_x),
            rect.max_y.min(self.bounds.max_y),
        );
        if rect.is_empty() {
            return;
        }
        let first_column = chunk_of(rect.min_x);
        let last_column = chunk_of(rect.max_x);
        let first_row = chunk_of(rect.min_y);
        let last_row = chunk_of(rect.max_y);
        if first_column == last_column && first_row == last_row {
            let index = self.index(first_column, first_row);
            grow(&mut self.current[index], &rect);
            grow(&mut self.next[index], &rect);
            return;
        }
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                let part = rect.intersect(&chunk_area(column, row));
                let index = self.index(column, row);
                grow(&mut self.current[index], &part);
                grow(&mut self.next[index], &part);
            }
        }
    }

    pub(crate) fn mark_render(&mut self, x: i32, y: i32) {
        let index = self.index(x / CHUNK_SIZE, y / CHUNK_SIZE);
        self.render[index].include(x, y);
    }

    pub(crate) fn take_render(&mut self) -> Vec<IRect> {
        if std::mem::take(&mut self.render_all) {
            self.render.fill(IRect::EMPTY);
            return vec![self.bounds];
        }
        let dirty = self
            .render
            .iter()
            .copied()
            .filter(|rect| !rect.is_empty())
            .collect();
        self.render.fill(IRect::EMPTY);
        dirty
    }

    fn index(&self, column: i32, row: i32) -> usize {
        row as usize * self.columns as usize + column as usize
    }
}

fn chunk_of(cell: i32) -> i32 {
    (cell as u32 / CHUNK_SIZE as u32) as i32
}

fn grow(slot: &mut IRect, part: &IRect) {
    if part.min_x < slot.min_x {
        slot.min_x = part.min_x;
    }
    if part.min_y < slot.min_y {
        slot.min_y = part.min_y;
    }
    if part.max_x > slot.max_x {
        slot.max_x = part.max_x;
    }
    if part.max_y > slot.max_y {
        slot.max_y = part.max_y;
    }
}

fn chunks_spanning(cells: i32) -> i32 {
    (cells - 1) / CHUNK_SIZE + 1
}

fn chunk_area(column: i32, row: i32) -> IRect {
    IRect::from_pos_size(
        column * CHUNK_SIZE,
        row * CHUNK_SIZE,
        CHUNK_SIZE,
        CHUNK_SIZE,
    )
}
