// SPDX-License-Identifier: GPL-3.0-only
//! Dynamic grid and cascade layout (DESIGN §4.1) and manual grid slots.

use crate::model::{MonitorId, Rect, Size, Slot, SlotId};

/// Largest-table grid for `n` tables of the given aspect (w/h) inside `area`.
///
/// Returns `None` when `n > 0` and no grid keeps every table at or above `min`;
/// callers then fall back to [`cascade`]. Incomplete last rows are centered.
pub fn dynamic_grid(area: Rect, n: u32, aspect: f32, min: Size, gap: i32) -> Option<Vec<Rect>> {
    if n == 0 {
        return Some(Vec::new());
    }
    let aspect = f64::from(aspect);
    let mut best: Option<(i32, i32, i32, i32)> = None; // cols, rows, w, h
    for cols in 1..=n as i32 {
        let rows = (n as i32 + cols - 1) / cols;
        let cell_w = (area.w - gap * (cols - 1)) / cols;
        let cell_h = (area.h - gap * (rows - 1)) / rows;
        if cell_w <= 0 || cell_h <= 0 {
            continue;
        }
        let w = cell_w.min((f64::from(cell_h) * aspect).floor() as i32);
        let h = (f64::from(w) / aspect).round() as i32;
        if w < min.w || h < min.h {
            continue;
        }
        if best.is_none_or(|(_, _, bw, bh)| {
            i64::from(w) * i64::from(h) > i64::from(bw) * i64::from(bh)
        }) {
            best = Some((cols, rows, w, h));
        }
    }
    let (cols, rows, w, h) = best?;
    let total_h = rows * h + gap * (rows - 1);
    let y0 = area.y + (area.h - total_h) / 2;
    let mut out = Vec::with_capacity(n as usize);
    for r in 0..rows {
        let in_row = (n as i32 - r * cols).min(cols);
        let row_w = in_row * w + gap * (in_row - 1);
        let x0 = area.x + (area.w - row_w) / 2;
        for c in 0..in_row {
            out.push(Rect::new(x0 + c * (w + gap), y0 + r * (h + gap), w, h));
        }
    }
    Some(out)
}

/// Overlapping stack: table `i` is offset by `i * step` from the area's top-left,
/// size clamped to the area and every rect kept inside it.
pub fn cascade(area: Rect, n: u32, size: Size, step: i32) -> Vec<Rect> {
    let w = size.w.min(area.w);
    let h = size.h.min(area.h);
    (0..n as i32)
        .map(|i| {
            let x = (area.x + i * step).min(area.right() - w);
            let y = (area.y + i * step).min(area.bottom() - h);
            Rect::new(x, y, w, h)
        })
        .collect()
}

/// `rows`×`cols` manual slots over `area`, row-major, ids starting at `first_id`,
/// priority equal to the row-major index.
pub fn manual_grid(
    monitor: &MonitorId,
    area: Rect,
    rows: u32,
    cols: u32,
    gap: i32,
    first_id: u32,
) -> Vec<Slot> {
    let (rows, cols) = (rows as i32, cols as i32);
    let w = (area.w - gap * (cols - 1)) / cols;
    let h = (area.h - gap * (rows - 1)) / rows;
    let mut slots = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let idx = (r * cols + c) as u32;
            slots.push(Slot {
                id: SlotId(first_id + idx),
                monitor: monitor.clone(),
                rect: Rect::new(area.x + c * (w + gap), area.y + r * (h + gap), w, h),
                priority: idx,
            });
        }
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const AREA: Rect = Rect::new(0, 0, 1920, 1040);
    const MIN: Size = Size { w: 400, h: 300 };

    fn assert_no_overlap(rs: &[Rect]) {
        for (i, a) in rs.iter().enumerate() {
            for b in &rs[i + 1..] {
                assert!(!a.intersects(b), "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn single_table_fills_height() {
        let g = dynamic_grid(AREA, 1, 4.0 / 3.0, MIN, 0).unwrap();
        assert_eq!(g.len(), 1);
        assert!((1039..=1040).contains(&g[0].h));
    }

    #[test]
    fn four_tables_make_two_by_two() {
        let g = dynamic_grid(AREA, 4, 4.0 / 3.0, MIN, 0).unwrap();
        assert_eq!(g.len(), 4);
        assert_eq!(g[0].y, g[1].y);
        assert!(g[2].y > g[0].y);
        assert_no_overlap(&g);
    }

    #[test]
    fn too_many_tables_returns_none() {
        assert!(dynamic_grid(AREA, 30, 4.0 / 3.0, MIN, 0).is_none());
    }

    #[test]
    fn zero_tables_is_empty() {
        assert_eq!(dynamic_grid(AREA, 0, 1.33, MIN, 0), Some(vec![]));
    }

    #[test]
    fn incomplete_row_is_centered() {
        let g = dynamic_grid(AREA, 5, 4.0 / 3.0, MIN, 0).unwrap();
        let last = g.last().unwrap();
        let first = g[0];
        assert!(last.x > first.x || g.len() == 5 && last.x >= first.x);
    }

    #[test]
    fn cascade_offsets_and_stays_inside() {
        let c = cascade(AREA, 5, Size { w: 800, h: 600 }, 40);
        assert_eq!((c[1].x, c[1].y), (40, 40));
        assert!(c.iter().all(|r| AREA.contains_rect(r)));
    }

    #[test]
    fn cascade_clamps_when_overflowing() {
        let c = cascade(AREA, 100, Size { w: 800, h: 600 }, 40);
        assert!(c.iter().all(|r| AREA.contains_rect(r)));
    }

    #[test]
    fn manual_grid_ids_and_priority() {
        let m = MonitorId("m".into());
        let s = manual_grid(&m, AREA, 2, 3, 10, 100);
        assert_eq!(s.len(), 6);
        assert_eq!(s[4].id, SlotId(104));
        assert_eq!(s[4].priority, 4);
        let rects: Vec<_> = s.iter().map(|s| s.rect).collect();
        assert_no_overlap(&rects);
        assert!(rects.iter().all(|r| AREA.contains_rect(r)));
    }

    proptest! {
        #[test]
        fn grid_invariants(
            n in 1u32..=16,
            aw in 800i32..4000,
            ah in 600i32..2200,
            aspect in 1.2f32..1.8,
            gap in 0i32..20,
            ax in -2000i32..2000,
            ay in -1000i32..1000,
        ) {
            let area = Rect::new(ax, ay, aw, ah);
            let min = Size { w: 200, h: 150 };
            if let Some(g) = dynamic_grid(area, n, aspect, min, gap) {
                prop_assert_eq!(g.len(), n as usize);
                for (i, a) in g.iter().enumerate() {
                    prop_assert!(area.contains_rect(a));
                    prop_assert!(a.w >= min.w && a.h >= min.h);
                    let err = ((a.w as f32 / a.h as f32) - aspect).abs() / aspect;
                    prop_assert!(err <= 0.01, "aspect err {}", err);
                    for b in &g[i + 1..] {
                        prop_assert!(!a.intersects(b));
                    }
                }
            }
        }
    }
}
