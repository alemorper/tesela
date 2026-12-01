// SPDX-License-Identifier: GPL-3.0-only
//! Platform boundary. Implemented by `tesela-win32`; faked in core tests.
//! Deliberately exposes only metadata reads and window moves (see CLAUDE.md compliance rules).

use crate::model::{MonitorId, Rect, WindowId};

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub id: WindowId,
    pub process: String,
    pub class: String,
    /// Raw title: used for classification only, never logged.
    pub title: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: MonitorId,
    pub work_area: Rect,
    pub dpi: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailReason {
    /// Target runs elevated (UIPI) or otherwise refuses the move.
    AccessDenied,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveFailure {
    pub id: WindowId,
    pub reason: FailReason,
}

/// Out-of-context window notifications, already reduced to top-level window events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    Shown(WindowId),
    Destroyed(WindowId),
    Renamed(WindowId),
    MoveStart(WindowId),
    MoveEnd(WindowId),
}

pub trait WindowSystem {
    fn list_windows(&self) -> Vec<WindowInfo>;
    fn list_monitors(&self) -> Vec<MonitorInfo>;
    /// Visible frame rectangle of a window (metadata read), if it still exists.
    fn window_rect(&self, id: WindowId) -> Option<Rect>;
    /// Batched move to avoid flicker. Returns the moves that failed.
    fn move_windows(&self, moves: &[(WindowId, Rect)]) -> Vec<MoveFailure>;
}

#[cfg(test)]
mod whitelist {
    //! Compliance guard (C-15, ADR-0004): the platform boundary may only grow via an ADR.

    const SRC: &str = include_str!("window_system.rs");

    fn block_after<'a>(marker: &str) -> &'a str {
        let start = SRC.find(marker).expect("marker present") + marker.len();
        let rest = &SRC[start..];
        &rest[..rest.find("\n}").expect("block end")]
    }

    fn fn_names(block: &str) -> Vec<String> {
        block
            .lines()
            .filter_map(|l| l.trim().strip_prefix("fn "))
            .map(|l| l.split(['(', '<']).next().unwrap().to_string())
            .collect()
    }

    #[test]
    fn trait_exposes_only_whitelisted_methods() {
        let block = block_after(concat!("pub trait ", "WindowSystem {"));
        assert_eq!(
            fn_names(block),
            [
                "list_windows",
                "list_monitors",
                "window_rect",
                "move_windows"
            ]
        );
    }

    #[test]
    fn window_info_has_only_metadata_fields() {
        let block = block_after(concat!("pub struct ", "WindowInfo {"));
        let fields: Vec<_> = block
            .lines()
            .filter_map(|l| l.trim().strip_prefix("pub "))
            .map(|l| l.split(':').next().unwrap().to_string())
            .collect();
        assert_eq!(fields, ["id", "process", "class", "title", "rect"]);
    }
}
