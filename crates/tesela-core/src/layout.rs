// SPDX-License-Identifier: GPL-3.0-only
//! Manual layouts and monitor selection (C-11).

use serde::{Deserialize, Serialize};

use crate::grid::manual_grid;
use crate::model::{MonitorId, Slot};
use crate::snap::OnOccupied;
use crate::window_system::MonitorInfo;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorSelection {
    All,
    Only(MonitorId),
    Exclude(Vec<MonitorId>),
}

/// A manual layout: a `rows`×`cols` slot grid on every selected monitor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub monitors: MonitorSelection,
    /// Fill order between monitors; monitors not listed go last, in enumeration order.
    pub monitor_order: Vec<MonitorId>,
    pub rows: u32,
    pub cols: u32,
    pub gap: i32,
    pub compact: bool,
    pub on_occupied: OnOccupied,
    pub snap_radius: f64,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            monitors: MonitorSelection::All,
            monitor_order: Vec::new(),
            rows: 2,
            cols: 2,
            gap: 0,
            compact: false,
            on_occupied: OnOccupied::Swap,
            snap_radius: 150.0,
        }
    }
}

impl Layout {
    /// Clamp untrusted values (config files) into safe ranges. Rows/cols are capped so
    /// `rows * cols < 1000`, which keeps slot ids unique across monitors.
    pub fn sanitize(&mut self) {
        self.name = self.name.chars().take(64).collect();
        self.rows = self.rows.clamp(1, 31);
        self.cols = self.cols.clamp(1, 31);
        self.gap = self.gap.clamp(0, 200);
        if !self.snap_radius.is_finite() || self.snap_radius < 0.0 {
            self.snap_radius = 150.0;
        }
    }
}

/// Monitors the layout applies to, in fill order.
pub fn select_monitors(layout: &Layout, all: &[MonitorInfo]) -> Vec<MonitorInfo> {
    let mut sel: Vec<MonitorInfo> = all
        .iter()
        .filter(|m| match &layout.monitors {
            MonitorSelection::All => true,
            MonitorSelection::Only(id) => &m.id == id,
            MonitorSelection::Exclude(ids) => !ids.contains(&m.id),
        })
        .cloned()
        .collect();
    // Stable sort: unlisted monitors share the max key and keep enumeration order.
    sel.sort_by_key(|m| {
        layout
            .monitor_order
            .iter()
            .position(|o| *o == m.id)
            .unwrap_or(usize::MAX)
    });
    sel
}

/// Slots in fill order. Ids are `monitor_rank * 1000 + local index`.
pub fn build_slots(layout: &Layout, all: &[MonitorInfo]) -> Vec<Slot> {
    if layout.rows == 0 || layout.cols == 0 {
        return Vec::new();
    }
    select_monitors(layout, all)
        .iter()
        .enumerate()
        .flat_map(|(i, m)| {
            manual_grid(
                &m.id,
                m.work_area,
                layout.rows,
                layout.cols,
                layout.gap,
                i as u32 * 1000,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Rect;

    pub fn mon(id: &str, x: i32) -> MonitorInfo {
        MonitorInfo {
            id: MonitorId(id.into()),
            work_area: Rect::new(x, 0, 1920, 1040),
            dpi: 96,
        }
    }

    fn ids(v: &[MonitorInfo]) -> Vec<&str> {
        v.iter().map(|m| m.id.0.as_str()).collect()
    }

    #[test]
    fn all_keeps_enumeration_order() {
        let l = Layout::default();
        let m = [mon("a", 0), mon("b", 1920)];
        assert_eq!(ids(&select_monitors(&l, &m)), ["a", "b"]);
    }

    #[test]
    fn only_and_exclude() {
        let m = [mon("a", 0), mon("b", 1920), mon("c", 3840)];
        let mut l = Layout {
            monitors: MonitorSelection::Only(MonitorId("b".into())),
            ..Layout::default()
        };
        assert_eq!(ids(&select_monitors(&l, &m)), ["b"]);
        l.monitors = MonitorSelection::Exclude(vec![MonitorId("a".into())]);
        assert_eq!(ids(&select_monitors(&l, &m)), ["b", "c"]);
    }

    #[test]
    fn only_missing_monitor_is_empty() {
        let l = Layout {
            monitors: MonitorSelection::Only(MonitorId("zz".into())),
            ..Layout::default()
        };
        assert!(select_monitors(&l, &[mon("a", 0)]).is_empty());
        assert!(build_slots(&l, &[mon("a", 0)]).is_empty());
    }

    #[test]
    fn explicit_order_wins_and_unlisted_go_last() {
        let m = [mon("a", 0), mon("b", 1920), mon("c", 3840)];
        let l = Layout {
            monitor_order: vec![MonitorId("c".into()), MonitorId("b".into())],
            ..Layout::default()
        };
        assert_eq!(ids(&select_monitors(&l, &m)), ["c", "b", "a"]);
    }

    #[test]
    fn slots_follow_monitor_order() {
        let m = [mon("a", 0), mon("b", 1920)];
        let l = Layout {
            monitor_order: vec![MonitorId("b".into())],
            rows: 1,
            cols: 2,
            ..Layout::default()
        };
        let s = build_slots(&l, &m);
        assert_eq!(s.len(), 4);
        assert_eq!(s[0].monitor.0, "b");
        assert_eq!(s[2].monitor.0, "a");
        assert_eq!(s[2].id.0, 1000);
    }

    #[test]
    fn zero_grid_is_empty() {
        let l = Layout {
            rows: 0,
            ..Layout::default()
        };
        assert!(build_slots(&l, &[mon("a", 0)]).is_empty());
    }

    #[test]
    fn sanitize_clamps_hostile_values() {
        let mut l = Layout {
            rows: 100_000,
            cols: 0,
            gap: -50,
            snap_radius: f64::NAN,
            ..Layout::default()
        };
        l.sanitize();
        assert_eq!((l.rows, l.cols, l.gap, l.snap_radius), (31, 1, 0, 150.0));
    }
}
