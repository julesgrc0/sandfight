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

pub const THIRTY_HZ_SECONDS: f32 = 1.0 / 30.0;
const FLUSH_SLACK_SECONDS: f32 = 0.002;

#[derive(Clone, Debug, Default)]
pub struct DirtyBuffer {
    pending: Vec<IRect>,
    waited: f32,
}

impl DirtyBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn collect(&mut self, dirty: Vec<IRect>, dt: f32, interval: Option<f32>) -> Vec<IRect> {
        self.pending.extend(dirty);
        self.waited += dt.max(0.0);
        if let Some(interval) = interval {
            self.waited = self.waited.min(interval + FLUSH_SLACK_SECONDS);
            if self.waited + FLUSH_SLACK_SECONDS < interval {
                return Vec::new();
            }
        }
        if self.pending.is_empty() {
            return Vec::new();
        }
        self.waited = 0.0;
        std::mem::take(&mut self.pending)
    }

    pub fn clear(&mut self) {
        self.pending.clear();
        self.waited = 0.0;
    }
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
    fn every_frame_mode_flushes_immediately() {
        let mut buffer = DirtyBuffer::new();
        let rect = IRect::from_pos_size(1, 1, 4, 4);
        assert_eq!(buffer.collect(vec![rect], 0.0, None), vec![rect]);
        assert!(buffer.collect(Vec::new(), 0.5, None).is_empty());
    }

    #[test]
    fn thirty_hz_mode_holds_rects_until_the_interval_elapsed() {
        let mut buffer = DirtyBuffer::new();
        let first = IRect::from_pos_size(1, 1, 4, 4);
        let second = IRect::from_pos_size(40, 40, 4, 4);
        assert!(
            buffer
                .collect(vec![first], 0.01, Some(THIRTY_HZ_SECONDS))
                .is_empty()
        );
        let flushed = buffer.collect(vec![second], 0.025, Some(THIRTY_HZ_SECONDS));
        assert_eq!(flushed, vec![first, second]);
        assert_eq!(
            plan_upload(&flushed, GRID),
            Upload::Rects(vec![first, second])
        );
    }

    #[test]
    fn nothing_is_lost_over_many_frames() {
        let mut buffer = DirtyBuffer::new();
        let mut sent = Vec::new();
        let mut expected = Vec::new();
        for frame in 0..40 {
            let rect = IRect::from_pos_size(frame * 3, frame, 2, 2);
            expected.push(rect);
            sent.extend(buffer.collect(vec![rect], 1.0 / 144.0, Some(THIRTY_HZ_SECONDS)));
        }
        sent.extend(buffer.collect(Vec::new(), 1.0, Some(THIRTY_HZ_SECONDS)));
        assert_eq!(sent, expected);
    }

    #[test]
    fn flush_cadence_follows_real_time_not_frame_count() {
        for rate in [30, 60, 120, 144, 240] {
            let dt = 1.0 / rate as f32;
            let mut buffer = DirtyBuffer::new();
            let rect = IRect::from_pos_size(0, 0, 2, 2);
            let mut gaps = Vec::new();
            let mut since = 0.0;
            for frame in 0..rate {
                since += dt;
                if !buffer
                    .collect(vec![rect], dt, Some(THIRTY_HZ_SECONDS))
                    .is_empty()
                {
                    if frame > 0 {
                        gaps.push(since);
                    }
                    since = 0.0;
                }
            }
            assert!(!gaps.is_empty(), "{rate}");
            for gap in gaps {
                assert!(gap >= THIRTY_HZ_SECONDS - 0.003, "{rate} {gap}");
                assert!(gap <= THIRTY_HZ_SECONDS + dt + 0.003, "{rate} {gap}");
            }
        }
    }

    #[test]
    fn clear_drops_pending_rects() {
        let mut buffer = DirtyBuffer::new();
        let rect = IRect::from_pos_size(1, 1, 4, 4);
        assert!(buffer.collect(vec![rect], 0.0, Some(1.0)).is_empty());
        buffer.clear();
        assert!(buffer.collect(Vec::new(), 2.0, Some(1.0)).is_empty());
    }

    #[test]
    fn quarter_area_gives_whole() {
        let quarter = IRect::from_pos_size(0, 0, 240, 135);
        assert_eq!(plan_upload(&[quarter], GRID), Upload::Whole);
        let less = IRect::from_pos_size(0, 0, 239, 135);
        assert_eq!(plan_upload(&[less], GRID), Upload::Rects(vec![less]));
    }
}
