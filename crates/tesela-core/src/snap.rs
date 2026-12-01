// SPDX-License-Identifier: GPL-3.0-only
//! Magnetic snapping and occupied-slot resolution (DESIGN §4.2).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::model::{Rect, Slot, SlotId, WindowId};

/// Nearest slot whose center lies within `radius` of the dropped rect's center.
/// Ties on distance go to the lower priority value, then the lower id.
pub fn snap(drop: Rect, slots: &[Slot], radius: f64) -> Option<SlotId> {
    slots
        .iter()
        .map(|s| (drop.center_distance(&s.rect), s))
        .filter(|(d, _)| *d <= radius)
        .min_by(|(da, a), (db, b)| {
            da.total_cmp(db)
                .then(a.priority.cmp(&b.priority))
                .then(a.id.cmp(&b.id))
        })
        .map(|(_, s)| s.id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnOccupied {
    Swap,
    Push,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assignment {
    pub by_window: BTreeMap<WindowId, SlotId>,
    pub locked: BTreeSet<WindowId>,
}

impl Assignment {
    pub fn occupant(&self, slot: SlotId) -> Option<WindowId> {
        self.by_window
            .iter()
            .find_map(|(w, s)| (*s == slot).then_some(*w))
    }

    /// Drop `win` on `target`. `order` lists all slots in fill order.
    /// Returns false (state unchanged) when the move is not allowed.
    pub fn drop_on(
        &mut self,
        win: WindowId,
        target: SlotId,
        policy: OnOccupied,
        order: &[SlotId],
    ) -> bool {
        if self.locked.contains(&win) {
            return false;
        }
        let Some(occ) = self.occupant(target) else {
            self.by_window.insert(win, target);
            return true;
        };
        if occ == win {
            return true;
        }
        if self.locked.contains(&occ) {
            return false;
        }
        match policy {
            OnOccupied::Swap => {
                let Some(old) = self.by_window.get(&win).copied() else {
                    return false;
                };
                self.by_window.insert(occ, old);
                self.by_window.insert(win, target);
                true
            }
            OnOccupied::Push => self.push(win, target, order),
        }
    }

    fn push(&mut self, win: WindowId, target: SlotId, order: &[SlotId]) -> bool {
        let Some(start) = order.iter().position(|s| *s == target) else {
            return false;
        };
        let mut next = self.clone();
        next.by_window.remove(&win);
        // Slots from the target on, skipping those held by locked windows.
        let chain: Vec<SlotId> = order[start..]
            .iter()
            .copied()
            .filter(|s| next.occupant(*s).is_none_or(|w| !next.locked.contains(&w)))
            .collect();
        let Some(free) = chain.iter().position(|s| next.occupant(*s).is_none()) else {
            return false;
        };
        for i in (1..=free).rev() {
            if let Some(w) = next.occupant(chain[i - 1]) {
                next.by_window.insert(w, chain[i]);
            }
        }
        next.by_window.insert(win, target);
        *self = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MonitorId;

    fn slot(id: u32, x: i32, prio: u32) -> Slot {
        Slot {
            id: SlotId(id),
            monitor: MonitorId("m".into()),
            rect: Rect::new(x, 0, 100, 100),
            priority: prio,
        }
    }

    #[test]
    fn snaps_to_nearest_within_radius() {
        let slots = [slot(0, 0, 0), slot(1, 200, 1)];
        assert_eq!(
            snap(Rect::new(190, 0, 100, 100), &slots, 80.0),
            Some(SlotId(1))
        );
    }

    #[test]
    fn outside_radius_is_none() {
        let slots = [slot(0, 0, 0)];
        assert_eq!(snap(Rect::new(500, 0, 100, 100), &slots, 80.0), None);
    }

    #[test]
    fn tie_goes_to_lower_priority() {
        let slots = [slot(0, 0, 5), slot(1, 200, 1)];
        assert_eq!(
            snap(Rect::new(100, 0, 100, 100), &slots, 200.0),
            Some(SlotId(1))
        );
    }

    fn setup() -> (Assignment, Vec<SlotId>) {
        let mut a = Assignment::default();
        a.by_window.insert(WindowId(1), SlotId(0));
        a.by_window.insert(WindowId(2), SlotId(1));
        (a, vec![SlotId(0), SlotId(1), SlotId(2)])
    }

    #[test]
    fn drop_on_free_slot() {
        let (mut a, o) = setup();
        assert!(a.drop_on(WindowId(1), SlotId(2), OnOccupied::Swap, &o));
        assert_eq!(a.by_window[&WindowId(1)], SlotId(2));
    }

    #[test]
    fn swap_exchanges() {
        let (mut a, o) = setup();
        assert!(a.drop_on(WindowId(1), SlotId(1), OnOccupied::Swap, &o));
        assert_eq!(a.by_window[&WindowId(1)], SlotId(1));
        assert_eq!(a.by_window[&WindowId(2)], SlotId(0));
    }

    #[test]
    fn swap_with_locked_is_rejected() {
        let (mut a, o) = setup();
        a.locked.insert(WindowId(2));
        let before = a.clone();
        assert!(!a.drop_on(WindowId(1), SlotId(1), OnOccupied::Swap, &o));
        assert_eq!(a, before);
    }

    #[test]
    fn locked_window_cannot_move() {
        let (mut a, o) = setup();
        a.locked.insert(WindowId(1));
        assert!(!a.drop_on(WindowId(1), SlotId(2), OnOccupied::Swap, &o));
    }

    #[test]
    fn push_shifts_chain_to_next_free() {
        let (mut a, o) = setup();
        a.by_window.insert(WindowId(3), SlotId(2));
        a.by_window.remove(&WindowId(3));
        // window 3 comes from outside the layout and lands on slot 0
        assert!(a.drop_on(WindowId(3), SlotId(0), OnOccupied::Push, &o));
        assert_eq!(a.by_window[&WindowId(3)], SlotId(0));
        assert_eq!(a.by_window[&WindowId(1)], SlotId(1));
        assert_eq!(a.by_window[&WindowId(2)], SlotId(2));
    }

    #[test]
    fn push_without_free_slot_is_rejected() {
        let (mut a, _) = setup();
        let o = vec![SlotId(0), SlotId(1)];
        let before = a.clone();
        assert!(!a.drop_on(WindowId(3), SlotId(0), OnOccupied::Push, &o));
        assert_eq!(a, before);
    }

    #[test]
    fn push_skips_locked_slots() {
        let (mut a, o) = setup();
        a.locked.insert(WindowId(2)); // sits in slot 1
                                      // window 3 onto slot 0: window 1 must jump over locked slot 1 into slot 2
        assert!(a.drop_on(WindowId(3), SlotId(0), OnOccupied::Push, &o));
        assert_eq!(a.by_window[&WindowId(1)], SlotId(2));
        assert_eq!(a.by_window[&WindowId(2)], SlotId(1));
    }
}
