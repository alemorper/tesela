// SPDX-License-Identifier: GPL-3.0-only
//! When the slot-outline overlay is visible (DESIGN §6): only while the user drags a known table.

use crate::model::WindowId;
use crate::window_system::SystemEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayAction {
    Show,
    Hide,
}

/// Show on `MoveStart` of a table, hide on its `MoveEnd`. Other windows never trigger it.
pub fn overlay_action(
    ev: SystemEvent,
    is_table: impl Fn(WindowId) -> bool,
) -> Option<OverlayAction> {
    match ev {
        SystemEvent::MoveStart(w) if is_table(w) => Some(OverlayAction::Show),
        SystemEvent::MoveEnd(w) if is_table(w) => Some(OverlayAction::Hide),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_only_between_start_and_end_of_a_table() {
        let t = |w: WindowId| w == WindowId(1);
        assert_eq!(
            overlay_action(SystemEvent::MoveStart(WindowId(1)), t),
            Some(OverlayAction::Show)
        );
        assert_eq!(
            overlay_action(SystemEvent::MoveEnd(WindowId(1)), t),
            Some(OverlayAction::Hide)
        );
        assert_eq!(overlay_action(SystemEvent::MoveStart(WindowId(2)), t), None);
        assert_eq!(overlay_action(SystemEvent::Shown(WindowId(1)), t), None);
    }
}
