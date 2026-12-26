use sf_core::IRect;

pub const CHUNK_SIZE: i32 = 64;
const CHUNK_SHIFT: u32 = CHUNK_SIZE.trailing_zeros();

#[derive(Clone, Copy)]
struct Span {
    min_y: i32,
    max_y: i32,
}

impl Span {
    const EMPTY: Span = Span {
        min_y: i32::MAX,
        max_y: i32::MIN,
    };

    fn grow(&mut self, part: &IRect) {
        self.min_y = self.min_y.min(part.min_y);
        self.max_y = self.max_y.max(part.max_y);
    }

    fn contains(self, y: i32) -> bool {
        self.min_y <= y && y <= self.max_y
    }
}

#[derive(Clone)]
pub(crate) struct ChunkGrid {
    bounds: IRect,
    columns: i32,
    current: Vec<IRect>,
    next: Vec<IRect>,
    current_rows: Vec<Span>,
    next_rows: Vec<Span>,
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
            current_rows: vec![Span::EMPTY; count / columns as usize],
            next_rows: vec![Span::EMPTY; count / columns as usize],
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
        std::mem::swap(&mut self.current_rows, &mut self.next_rows);
        self.next_rows.fill(Span::EMPTY);
    }

    pub(crate) fn is_row_awake(&self, y: i32) -> bool {
        self.current_rows[(y >> CHUNK_SHIFT) as usize].contains(y)
    }

    fn wake(&mut self, row: i32, index: usize, part: &IRect) {
        grow(&mut self.current[index], part);
        grow(&mut self.next[index], part);
        self.current_rows[row as usize].grow(part);
        self.next_rows[row as usize].grow(part);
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
            self.wake(first_row, index, &rect);
            return;
        }
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                let part = rect.intersect(&chunk_area(column, row));
                let index = self.index(column, row);
                self.wake(row, index, &part);
            }
        }
    }

    pub(crate) fn mark_move(&mut self, x: i32, y: i32, to_x: i32, to_y: i32) {
        let part = IRect::new(
            x.min(to_x) - 1,
            y.min(to_y) - 1,
            x.max(to_x) + 1,
            y.max(to_y) + 1,
        );
        let column = part.min_x >> CHUNK_SHIFT;
        let row = part.min_y >> CHUNK_SHIFT;
        let inside = part.min_x >= 0
            && part.min_y >= 0
            && part.max_x <= self.bounds.max_x
            && part.max_y <= self.bounds.max_y;
        if inside && part.max_x >> CHUNK_SHIFT == column && part.max_y >> CHUNK_SHIFT == row {
            let index = self.index(column, row);
            if !covers(&self.next[index], &part) {
                self.wake(row, index, &part);
            }
            let moved = IRect::new(
                part.min_x + 1,
                part.min_y + 1,
                part.max_x - 1,
                part.max_y - 1,
            );
            let render = &mut self.render[index];
            if !covers(render, &moved) {
                grow(render, &moved);
            }
            return;
        }
        self.mark_render(x, y);
        self.mark_render(to_x, to_y);
        self.mark(part);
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

fn covers(slot: &IRect, part: &IRect) -> bool {
    slot.min_x <= part.min_x
        && slot.min_y <= part.min_y
        && slot.max_x >= part.max_x
        && slot.max_y >= part.max_y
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

#[cfg(test)]
mod tests {
    use super::*;
    use sf_core::hash32;

    const WIDTH: i32 = 200;
    const HEIGHT: i32 = 130;

    fn spans(rows: &[Span]) -> Vec<(i32, i32)> {
        rows.iter().map(|span| (span.min_y, span.max_y)).collect()
    }

    fn assert_same_marks(moved: &ChunkGrid, marked: &ChunkGrid, step: (i32, i32, i32, i32)) {
        assert_eq!(moved.current, marked.current, "{step:?}");
        assert_eq!(moved.next, marked.next, "{step:?}");
        assert_eq!(moved.render, marked.render, "{step:?}");
        assert_eq!(
            spans(&moved.current_rows),
            spans(&marked.current_rows),
            "{step:?}"
        );
        assert_eq!(
            spans(&moved.next_rows),
            spans(&marked.next_rows),
            "{step:?}"
        );
    }

    fn mark_separately(grid: &mut ChunkGrid, x: i32, y: i32, to_x: i32, to_y: i32) {
        grid.mark_render(x, y);
        grid.mark_render(to_x, to_y);
        grid.mark(IRect::new(
            x.min(to_x) - 1,
            y.min(to_y) - 1,
            x.max(to_x) + 1,
            y.max(to_y) + 1,
        ));
    }

    #[test]
    fn mark_move_marks_like_separate_marks() {
        let bounds = IRect::from_pos_size(0, 0, WIDTH, HEIGHT);
        for x in [0, 1, 62, 63, 64, 65, 127, 128, 198, 199] {
            for y in [0, 1, 62, 63, 64, 65, 127, 128, 129] {
                for dx in -5..=5 {
                    for dy in -1..=1 {
                        let (to_x, to_y) = (x + dx, y + dy);
                        if !bounds.contains(to_x, to_y) {
                            continue;
                        }
                        let step = (x, y, to_x, to_y);
                        let mut moved = ChunkGrid::new(WIDTH, HEIGHT);
                        let mut marked = ChunkGrid::new(WIDTH, HEIGHT);
                        moved.mark_move(x, y, to_x, to_y);
                        mark_separately(&mut marked, x, y, to_x, to_y);
                        assert_same_marks(&moved, &marked, step);
                        moved.mark_move(x, y, to_x, to_y);
                        mark_separately(&mut marked, x, y, to_x, to_y);
                        assert_same_marks(&moved, &marked, step);
                        moved.begin_tick();
                        marked.begin_tick();
                        moved.mark_move(x, y, to_x, to_y);
                        mark_separately(&mut marked, x, y, to_x, to_y);
                        assert_same_marks(&moved, &marked, step);
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_covered_by_a_chunk_is_awake_and_an_empty_row_of_chunks_sleeps() {
        let mut grid = ChunkGrid::new(WIDTH, HEIGHT);
        for number in 0..400u32 {
            if number % 20 == 0 {
                grid.begin_tick();
            }
            let pick = |salt: u32, span: i32| (hash32(number, salt, 3) % span as u32) as i32;
            let left = pick(0, WIDTH + 16) - 8;
            let top = pick(1, HEIGHT + 16) - 8;
            grid.mark(IRect::from_pos_size(
                left,
                top,
                1 + pick(2, 12),
                1 + pick(3, 12),
            ));
            for y in 0..HEIGHT {
                let first = grid.index(0, y / CHUNK_SIZE);
                let chunks = &grid.current[first..first + grid.columns as usize];
                if chunks
                    .iter()
                    .any(|rect| !rect.is_empty() && rect.min_y <= y && y <= rect.max_y)
                {
                    assert!(grid.is_row_awake(y), "mark {number}, row {y}");
                }
                if chunks.iter().all(|rect| rect.is_empty()) {
                    assert!(!grid.is_row_awake(y), "mark {number}, row {y}");
                }
            }
        }
    }
}
