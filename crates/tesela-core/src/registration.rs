// SPDX-License-Identifier: GPL-3.0-only
//! Manual table registration by Alt+drag (ADR-0005).
//!
//! The user, not a title heuristic, decides which window is a table: hold Alt while
//! dragging it. The platform adapter reports whether Alt was held at `MoveStart`.

use std::collections::BTreeSet;

use crate::model::WindowId;
use crate::window_system::SystemEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Registration {
    /// Add this window as a table; the engine then snaps it with the drag's drop rect.
    Register(WindowId),
    /// The window was already a table; treat as a normal drag.
    PlainDrag(WindowId),
}

#[derive(Debug, Default)]
pub struct Registrar {
    alt_drags: BTreeSet<WindowId>,
}

impl Registrar {
    /// Feed adapter events. `alt_held` is sampled by the caller when `MoveStart` arrives
    /// (ignored for other events); `is_table` tells whether the window is already managed.
    pub fn on_event(
        &mut self,
        ev: SystemEvent,
        alt_held: bool,
        is_table: impl Fn(WindowId) -> bool,
    ) -> Option<Registration> {
        match ev {
            SystemEvent::MoveStart(w) => {
                if alt_held {
                    self.alt_drags.insert(w);
                }
                None
            }
            SystemEvent::MoveEnd(w) => {
                let was_alt = self.alt_drags.remove(&w);
                match (is_table(w), was_alt) {
                    (true, _) => Some(Registration::PlainDrag(w)),
                    (false, true) => Some(Registration::Register(w)),
                    (false, false) => None,
                }
            }
            SystemEvent::Destroyed(w) => {
                self.alt_drags.remove(&w);
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: WindowId = WindowId(7);

    #[test]
    fn alt_drag_of_unknown_window_registers_it() {
        let mut r = Registrar::default();
        assert_eq!(r.on_event(SystemEvent::MoveStart(W), true, |_| false), None);
        assert_eq!(
            r.on_event(SystemEvent::MoveEnd(W), false, |_| false),
            Some(Registration::Register(W))
        );
    }

    #[test]
    fn plain_drag_of_unknown_window_is_ignored() {
        let mut r = Registrar::default();
        r.on_event(SystemEvent::MoveStart(W), false, |_| false);
        assert_eq!(r.on_event(SystemEvent::MoveEnd(W), false, |_| false), None);
    }

    #[test]
    fn drag_of_known_table_is_plain_even_with_alt() {
        let mut r = Registrar::default();
        r.on_event(SystemEvent::MoveStart(W), true, |_| true);
        assert_eq!(
            r.on_event(SystemEvent::MoveEnd(W), false, |_| true),
            Some(Registration::PlainDrag(W))
        );
    }

    #[test]
    fn alt_is_forgotten_after_one_drag_and_on_destroy() {
        let mut r = Registrar::default();
        r.on_event(SystemEvent::MoveStart(W), true, |_| false);
        r.on_event(SystemEvent::MoveEnd(W), false, |_| false);
        r.on_event(SystemEvent::MoveStart(W), false, |_| false);
        assert_eq!(r.on_event(SystemEvent::MoveEnd(W), false, |_| false), None);
        r.on_event(SystemEvent::MoveStart(W), true, |_| false);
        r.on_event(SystemEvent::Destroyed(W), false, |_| false);
        assert_eq!(r.on_event(SystemEvent::MoveEnd(W), false, |_| false), None);
    }
}
