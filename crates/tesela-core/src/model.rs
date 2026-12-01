// SPDX-License-Identifier: GPL-3.0-only
//! Data model. See docs/DESIGN.md §3.

use serde::{Deserialize, Serialize};

/// Axis-aligned rectangle in physical pixels, virtual-desktop coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Exclusive right edge.
    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    /// Exclusive bottom edge.
    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub const fn area(&self) -> i64 {
        self.w as i64 * self.h as i64
    }

    /// True when the interiors overlap (touching edges do not count).
    pub const fn intersects(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }

    /// True when `o` lies fully inside `self`.
    pub const fn contains_rect(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom()
    }

    pub const fn contains_point(&self, p: (i32, i32)) -> bool {
        p.0 >= self.x && p.0 < self.right() && p.1 >= self.y && p.1 < self.bottom()
    }

    /// Euclidean distance between the centers of two rectangles.
    pub fn center_distance(&self, o: &Rect) -> f64 {
        let (ax, ay) = self.center();
        let (bx, by) = o.center();
        (f64::from(ax - bx)).hypot(f64::from(ay - by))
    }
}

/// Width/height pair in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

/// Stable monitor identity (device path hash), never an enumeration index.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MonitorId(pub String);

/// Opaque window handle value supplied by the platform adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WindowId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SlotId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub id: SlotId,
    pub monitor: MonitorId,
    pub rect: Rect,
    /// Lower value is filled first.
    pub priority: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_center() {
        let r = Rect::new(10, 20, 100, 50);
        assert_eq!((r.right(), r.bottom()), (110, 70));
        assert_eq!(r.center(), (60, 45));
        assert_eq!(r.area(), 5000);
    }

    #[test]
    fn touching_rects_do_not_intersect() {
        let a = Rect::new(0, 0, 10, 10);
        assert!(!a.intersects(&Rect::new(10, 0, 10, 10)));
        assert!(a.intersects(&Rect::new(9, 9, 10, 10)));
    }

    #[test]
    fn containment() {
        let a = Rect::new(0, 0, 100, 100);
        assert!(a.contains_rect(&Rect::new(0, 0, 100, 100)));
        assert!(!a.contains_rect(&Rect::new(50, 50, 51, 10)));
        assert!(a.contains_point((0, 0)));
        assert!(!a.contains_point((100, 50)));
    }

    #[test]
    fn center_distance_is_euclidean() {
        let a = Rect::new(0, 0, 2, 2);
        let b = Rect::new(3, 4, 2, 2);
        assert!((a.center_distance(&b) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn serde_roundtrip() {
        let s = Slot {
            id: SlotId(3),
            monitor: MonitorId("m".into()),
            rect: Rect::new(1, 2, 3, 4),
            priority: 7,
        };
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Slot>(&j).unwrap(), s);
    }
}
