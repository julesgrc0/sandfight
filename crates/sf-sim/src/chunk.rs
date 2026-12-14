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

    pub(crate) fn dirty(&self, column: i32, row: i32) -> IRect {
        self.current[self.index(column, row)]
    }

    pub(crate) fn pending(&self) -> usize {
        self.next.iter().filter(|rect| !rect.is_empty()).count()
    }

    pub(crate) fn scanned(&self) -> usize {
        self.current.iter().filter(|rect| !rect.is_empty()).count()
    }

    pub(crate) fn begin_tick(&mut self) {
        std::mem::swap(&mut self.current, &mut self.next);
        self.next.fill(IRect::EMPTY);
    }

    pub(crate) fn mark(&mut self, rect: IRect) {
        let rect = rect.intersect(&self.bounds);
        if rect.is_empty() {
            return;
        }
        for row in rect.min_y / CHUNK_SIZE..=rect.max_y / CHUNK_SIZE {
            for column in rect.min_x / CHUNK_SIZE..=rect.max_x / CHUNK_SIZE {
                let part = rect.intersect(&chunk_area(column, row));
                let index = self.index(column, row);
                self.current[index] = self.current[index].union(&part);
                self.next[index] = self.next[index].union(&part);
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
