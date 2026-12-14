use sf_core::IRect;

pub const MAX_RECT_UPLOADS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upload {
    Nothing,
    Rects(Vec<IRect>),
    Whole,
}

pub fn plan_upload(dirty: &[IRect], grid: (i32, i32)) -> Upload {
    let bounds = IRect::from_pos_size(0, 0, grid.0, grid.1);
    let rects: Vec<IRect> = dirty
        .iter()
        .map(|rect| rect.intersect(&bounds))
        .filter(|rect| !rect.is_empty())
        .collect();
    if rects.is_empty() {
        return Upload::Nothing;
    }
    let covered: i64 = rects.iter().map(IRect::area).sum();
    if rects.len() > MAX_RECT_UPLOADS || covered * 4 >= bounds.area() {
        return Upload::Whole;
    }
    Upload::Rects(rects)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: (i32, i32) = (480, 270);

    #[test]
    fn empty_gives_nothing() {
        assert_eq!(plan_upload(&[], GRID), Upload::Nothing);
        assert_eq!(plan_upload(&[IRect::EMPTY], GRID), Upload::Nothing);
    }

    #[test]
    fn small_rect_is_uploaded_alone() {
        let rect = IRect::from_pos_size(10, 10, 8, 8);
        assert_eq!(plan_upload(&[rect], GRID), Upload::Rects(vec![rect]));
    }

    #[test]
    fn rects_are_clipped() {
        let rect = IRect::new(-10, -10, 5, 5);
        assert_eq!(
            plan_upload(&[rect], GRID),
            Upload::Rects(vec![IRect::new(0, 0, 5, 5)])
        );
    }

    #[test]
    fn full_dirty_grid_is_one_whole_upload() {
        let mut rects = Vec::new();
        for cy in 0..9 {
            for cx in 0..15 {
                rects.push(IRect::from_pos_size(cx * 64, cy * 64, 64, 64));
            }
        }
        assert_eq!(rects.len(), 135);
        assert_eq!(plan_upload(&rects, (960, 540)), Upload::Whole);
    }

    #[test]
    fn many_small_rects_give_whole() {
        let rects: Vec<IRect> = (0..33)
            .map(|i| IRect::from_pos_size(i * 10, 0, 2, 2))
            .collect();
        assert_eq!(plan_upload(&rects, GRID), Upload::Whole);
    }

    #[test]
    fn quarter_area_gives_whole() {
        let quarter = IRect::from_pos_size(0, 0, 240, 135);
        assert_eq!(plan_upload(&[quarter], GRID), Upload::Whole);
        let less = IRect::from_pos_size(0, 0, 239, 135);
        assert_eq!(plan_upload(&[less], GRID), Upload::Rects(vec![less]));
    }
}
