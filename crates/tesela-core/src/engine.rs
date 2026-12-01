// SPDX-License-Identifier: GPL-3.0-only
//! Assignment state machine (C-09, C-10, C-12). Pure: it returns the moves to perform;
//! the app thread executes them through `WindowSystem`.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::{build_slots, Layout};
use crate::model::{Rect, Slot, SlotId, WindowId};
use crate::snap::{snap, Assignment};
use crate::window_system::MonitorInfo;

#[derive(Debug, Clone)]
pub enum Event {
    TableAppeared(WindowId),
    TableClosed(WindowId),
    MonitorsChanged(Vec<MonitorInfo>),
    DragEnd(WindowId, Rect),
    LayoutChanged(Layout),
    SetLocked(WindowId, bool),
    /// The user paused management from the tray.
    UserPause(bool),
    /// A blocked room's process is running (`Some`) or gone (`None`).
    BlockedRoom(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// Table has no slot and waits for one.
    NoSlot(WindowId),
    /// The layout selects no monitor.
    NoMonitors,
    /// Engine paused because a blocked room is open; close Tesela before using it.
    Paused(String),
    Resumed,
    /// Table's client runs elevated and refuses to be moved.
    ElevatedClient(WindowId),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Moves to perform, sorted by window id. Only windows whose target changed.
    pub moves: Vec<(WindowId, Rect)>,
    pub notices: Vec<Notice>,
}

pub struct Engine {
    layout: Layout,
    monitors: Vec<MonitorInfo>,
    slots: Vec<Slot>,
    assign: Assignment,
    waiting: Vec<WindowId>,
    last_sent: BTreeMap<WindowId, Rect>,
    paused: Option<String>,
    user_paused: bool,
}

impl Engine {
    pub fn new(mut layout: Layout) -> Self {
        layout.sanitize();
        Self {
            layout,
            monitors: Vec::new(),
            slots: Vec::new(),
            assign: Assignment::default(),
            waiting: Vec::new(),
            last_sent: BTreeMap::new(),
            paused: None,
            user_paused: false,
        }
    }

    pub fn slot_of(&self, win: WindowId) -> Option<SlotId> {
        self.assign.by_window.get(&win).copied()
    }

    /// True when the window is managed (has a slot or waits for one).
    pub fn tracks(&self, win: WindowId) -> bool {
        self.assign.by_window.contains_key(&win) || self.waiting.contains(&win)
    }

    pub fn tracked(&self) -> Vec<WindowId> {
        let mut v: Vec<_> = self.assign.by_window.keys().copied().collect();
        v.extend(self.waiting.iter().copied());
        v
    }

    /// Slots in fill order.
    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// 0-based position of the window's slot in fill order.
    pub fn slot_index(&self, win: WindowId) -> Option<usize> {
        let s = self.slot_of(win)?;
        self.slots.iter().position(|x| x.id == s)
    }

    pub fn slot_rects(&self) -> Vec<Rect> {
        self.slots.iter().map(|s| s.rect).collect()
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn waiting(&self) -> &[WindowId] {
        &self.waiting
    }

    pub fn is_locked(&self, win: WindowId) -> bool {
        self.assign.locked.contains(&win)
    }

    fn order(&self) -> Vec<SlotId> {
        self.slots.iter().map(|s| s.id).collect()
    }

    fn first_free(&self) -> Option<SlotId> {
        self.slots
            .iter()
            .map(|s| s.id)
            .find(|id| self.assign.occupant(*id).is_none())
    }

    fn place_new(&mut self, win: WindowId, notices: &mut Vec<Notice>) {
        match self.first_free() {
            Some(s) => {
                self.assign.by_window.insert(win, s);
            }
            None => {
                self.waiting.push(win);
                notices.push(Notice::NoSlot(win));
            }
        }
    }

    pub fn apply(&mut self, ev: Event) -> Outcome {
        let mut notices = Vec::new();
        match ev {
            Event::TableAppeared(w) => {
                if !self.assign.by_window.contains_key(&w) && !self.waiting.contains(&w) {
                    self.place_new(w, &mut notices);
                }
            }
            Event::TableClosed(w) => self.close(w, &mut notices),
            Event::MonitorsChanged(m) => {
                let old = std::mem::take(&mut self.slots);
                self.monitors = m;
                self.slots = build_slots(&self.layout, &self.monitors);
                self.repack(&old, &mut notices);
            }
            Event::LayoutChanged(mut l) => {
                l.sanitize();
                let old = std::mem::take(&mut self.slots);
                self.layout = l;
                self.slots = build_slots(&self.layout, &self.monitors);
                self.repack(&old, &mut notices);
            }
            Event::BlockedRoom(room) => {
                if room != self.paused {
                    match &room {
                        Some(r) => notices.push(Notice::Paused(r.clone())),
                        None => notices.push(Notice::Resumed),
                    }
                    self.paused = room;
                }
            }
            Event::UserPause(p) => self.user_paused = p,
            Event::DragEnd(w, rect) => self.drag_end(w, rect),
            Event::SetLocked(w, on) => {
                if self.assign.by_window.contains_key(&w) {
                    if on {
                        self.assign.locked.insert(w);
                    } else {
                        self.assign.locked.remove(&w);
                    }
                }
            }
        }
        self.flush(notices)
    }

    fn close(&mut self, w: WindowId, notices: &mut Vec<Notice>) {
        self.last_sent.remove(&w);
        self.waiting.retain(|x| *x != w);
        self.assign.locked.remove(&w);
        let Some(freed) = self.assign.by_window.remove(&w) else {
            return;
        };
        if self.layout.compact {
            let old = self.slots.clone();
            self.repack(&old, notices);
        } else if !self.waiting.is_empty() {
            let next = self.waiting.remove(0);
            self.assign.by_window.insert(next, freed);
        }
    }

    fn drag_end(&mut self, w: WindowId, rect: Rect) {
        let known = self.assign.by_window.contains_key(&w) || self.waiting.contains(&w);
        if !known {
            return;
        }
        // The window now sits where the user dropped it: force a move back/onto a slot.
        self.last_sent.remove(&w);
        let Some(target) = snap(rect, &self.slots, self.layout.snap_radius) else {
            return;
        };
        let order = self.order();
        if self
            .assign
            .drop_on(w, target, self.layout.on_occupied, &order)
        {
            self.waiting.retain(|x| *x != w);
        }
    }

    /// Reassign every non-locked table to the available slots, preserving relative order.
    /// Locked tables keep their slot only if it still exists on the same monitor.
    fn repack(&mut self, old_slots: &[Slot], notices: &mut Vec<Notice>) {
        if self.slots.is_empty() {
            notices.push(Notice::NoMonitors);
        }
        let mut keep: BTreeMap<WindowId, SlotId> = BTreeMap::new();
        let mut movable: Vec<(usize, WindowId)> = Vec::new();
        for (&w, &s) in &self.assign.by_window {
            let old_rank = old_slots
                .iter()
                .position(|o| o.id == s)
                .unwrap_or(usize::MAX);
            let same_monitor = matches!(
                (
                    self.slots.iter().find(|n| n.id == s),
                    old_slots.iter().find(|o| o.id == s)
                ),
                (Some(n), Some(o)) if n.monitor == o.monitor
            );
            if self.assign.locked.contains(&w) && same_monitor {
                keep.insert(w, s);
            } else {
                movable.push((old_rank, w));
            }
        }
        movable.sort();
        let mut queue: Vec<WindowId> = movable.into_iter().map(|(_, w)| w).collect();
        let was_waiting: BTreeSet<WindowId> = self.waiting.iter().copied().collect();
        queue.append(&mut self.waiting);
        self.assign.locked = self
            .assign
            .locked
            .intersection(&keep.keys().copied().collect())
            .copied()
            .collect::<BTreeSet<_>>();
        let taken: BTreeSet<SlotId> = keep.values().copied().collect();
        let mut free = self
            .slots
            .iter()
            .map(|s| s.id)
            .filter(|s| !taken.contains(s));
        self.assign.by_window = keep;
        for w in queue {
            match free.next() {
                Some(s) => {
                    self.assign.by_window.insert(w, s);
                }
                None => {
                    self.waiting.push(w);
                    if !was_waiting.contains(&w) {
                        notices.push(Notice::NoSlot(w));
                    }
                }
            }
        }
    }

    fn flush(&mut self, notices: Vec<Notice>) -> Outcome {
        if self.paused.is_some() || self.user_paused {
            // State is still tracked; nothing is moved while a blocked room is open.
            return Outcome {
                moves: Vec::new(),
                notices,
            };
        }
        let mut moves = Vec::new();
        for (&w, &s) in &self.assign.by_window {
            let Some(rect) = self.slots.iter().find(|x| x.id == s).map(|x| x.rect) else {
                continue;
            };
            if self.last_sent.get(&w) != Some(&rect) {
                self.last_sent.insert(w, rect);
                moves.push((w, rect));
            }
        }
        let waiting: BTreeSet<_> = self.waiting.iter().copied().collect();
        self.last_sent.retain(|w, _| !waiting.contains(w));
        Outcome { moves, notices }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::MonitorSelection;
    use crate::model::MonitorId;
    use crate::snap::OnOccupied;

    fn mon(id: &str, x: i32) -> MonitorInfo {
        MonitorInfo {
            id: MonitorId(id.into()),
            work_area: Rect::new(x, 0, 1000, 1000),
            dpi: 96,
        }
    }

    fn engine(compact: bool) -> Engine {
        let mut e = Engine::new(Layout {
            rows: 1,
            cols: 3,
            compact,
            ..Layout::default()
        });
        e.apply(Event::MonitorsChanged(vec![mon("a", 0)]));
        e
    }

    fn w(n: u64) -> WindowId {
        WindowId(n)
    }

    #[test]
    fn new_tables_take_slots_in_priority_order() {
        let mut e = engine(false);
        let o = e.apply(Event::TableAppeared(w(1)));
        assert_eq!(o.moves.len(), 1);
        assert_eq!(e.slot_of(w(1)), Some(SlotId(0)));
        e.apply(Event::TableAppeared(w(2)));
        assert_eq!(e.slot_of(w(2)), Some(SlotId(1)));
    }

    #[test]
    fn duplicate_appear_is_idempotent() {
        let mut e = engine(false);
        e.apply(Event::TableAppeared(w(1)));
        let o = e.apply(Event::TableAppeared(w(1)));
        assert!(o.moves.is_empty());
    }

    #[test]
    fn overflow_waits_with_notice_and_fills_freed_slot() {
        let mut e = engine(false);
        for i in 1..=3 {
            e.apply(Event::TableAppeared(w(i)));
        }
        let o = e.apply(Event::TableAppeared(w(4)));
        assert_eq!(o.notices, [Notice::NoSlot(w(4))]);
        assert_eq!(e.waiting(), [w(4)]);
        let o = e.apply(Event::TableClosed(w(2)));
        assert_eq!(e.slot_of(w(4)), Some(SlotId(1)));
        assert_eq!(o.moves.len(), 1);
        assert!(e.waiting().is_empty());
    }

    #[test]
    fn close_without_compact_leaves_gap() {
        let mut e = engine(false);
        for i in 1..=3 {
            e.apply(Event::TableAppeared(w(i)));
        }
        let o = e.apply(Event::TableClosed(w(1)));
        assert!(o.moves.is_empty());
        assert_eq!(e.slot_of(w(2)), Some(SlotId(1)));
        e.apply(Event::TableAppeared(w(9)));
        assert_eq!(e.slot_of(w(9)), Some(SlotId(0)));
    }

    #[test]
    fn compact_shifts_up_but_not_locked() {
        let mut e = engine(true);
        for i in 1..=3 {
            e.apply(Event::TableAppeared(w(i)));
        }
        e.apply(Event::SetLocked(w(2), true));
        let o = e.apply(Event::TableClosed(w(1)));
        assert_eq!(e.slot_of(w(2)), Some(SlotId(1)));
        assert_eq!(e.slot_of(w(3)), Some(SlotId(0)));
        assert_eq!(o.moves.len(), 1);
    }

    #[test]
    fn drag_snaps_and_swaps() {
        let mut e = engine(false);
        e.apply(Event::TableAppeared(w(1)));
        e.apply(Event::TableAppeared(w(2)));
        let target = Rect::new(334, 0, 333, 1000); // slot 1
        let o = e.apply(Event::DragEnd(w(1), target));
        assert_eq!(e.slot_of(w(1)), Some(SlotId(1)));
        assert_eq!(e.slot_of(w(2)), Some(SlotId(0)));
        assert_eq!(o.moves.len(), 2);
    }

    #[test]
    fn drag_outside_radius_returns_to_own_slot() {
        let mut e = engine(false);
        e.apply(Event::TableAppeared(w(1)));
        let o = e.apply(Event::DragEnd(w(1), Rect::new(0, 5000, 300, 300)));
        assert_eq!(e.slot_of(w(1)), Some(SlotId(0)));
        assert_eq!(o.moves.len(), 1);
    }

    #[test]
    fn drag_onto_locked_is_rejected_and_returns() {
        let mut e = engine(false);
        e.apply(Event::TableAppeared(w(1)));
        e.apply(Event::TableAppeared(w(2)));
        e.apply(Event::SetLocked(w(2), true));
        e.apply(Event::DragEnd(w(1), Rect::new(334, 0, 333, 1000)));
        assert_eq!(e.slot_of(w(1)), Some(SlotId(0)));
    }

    #[test]
    fn push_policy_used_from_layout() {
        let mut e = Engine::new(Layout {
            rows: 1,
            cols: 3,
            on_occupied: OnOccupied::Push,
            ..Layout::default()
        });
        e.apply(Event::MonitorsChanged(vec![mon("a", 0)]));
        e.apply(Event::TableAppeared(w(1)));
        e.apply(Event::TableAppeared(w(2)));
        e.apply(Event::DragEnd(w(2), Rect::new(0, 0, 333, 1000)));
        assert_eq!(e.slot_of(w(2)), Some(SlotId(0)));
        assert_eq!(e.slot_of(w(1)), Some(SlotId(1)));
    }

    #[test]
    fn monitor_removed_rehomes_and_overflow_waits() {
        let mut e = Engine::new(Layout {
            rows: 1,
            cols: 2,
            ..Layout::default()
        });
        e.apply(Event::MonitorsChanged(vec![mon("a", 0), mon("b", 1000)]));
        for i in 1..=4 {
            e.apply(Event::TableAppeared(w(i)));
        }
        let o = e.apply(Event::MonitorsChanged(vec![mon("a", 0)]));
        assert_eq!(e.slot_of(w(1)), Some(SlotId(0)));
        assert_eq!(e.slot_of(w(2)), Some(SlotId(1)));
        assert_eq!(e.waiting(), [w(3), w(4)]);
        assert_eq!(o.notices.len(), 2);
    }

    #[test]
    fn monitors_reconnected_restore_waiting() {
        let mut e = Engine::new(Layout {
            rows: 1,
            cols: 1,
            ..Layout::default()
        });
        e.apply(Event::MonitorsChanged(vec![mon("a", 0), mon("b", 1000)]));
        e.apply(Event::TableAppeared(w(1)));
        e.apply(Event::TableAppeared(w(2)));
        e.apply(Event::MonitorsChanged(vec![mon("a", 0)]));
        assert_eq!(e.waiting(), [w(2)]);
        e.apply(Event::MonitorsChanged(vec![mon("a", 0), mon("b", 1000)]));
        assert!(e.waiting().is_empty());
        assert_eq!(e.slot_of(w(2)), Some(SlotId(1000)));
    }

    #[test]
    fn all_monitors_excluded_waits_with_notice() {
        let mut e = engine(false);
        e.apply(Event::TableAppeared(w(1)));
        let o = e.apply(Event::LayoutChanged(Layout {
            monitors: MonitorSelection::Only(MonitorId("zz".into())),
            ..Layout::default()
        }));
        assert!(o.notices.contains(&Notice::NoMonitors));
        assert_eq!(e.waiting(), [w(1)]);
    }

    #[test]
    fn locked_table_keeps_slot_across_monitor_change_when_it_survives() {
        let mut e = Engine::new(Layout {
            rows: 1,
            cols: 2,
            ..Layout::default()
        });
        e.apply(Event::MonitorsChanged(vec![mon("a", 0)]));
        e.apply(Event::TableAppeared(w(1)));
        e.apply(Event::TableAppeared(w(2)));
        e.apply(Event::SetLocked(w(2), true));
        e.apply(Event::MonitorsChanged(vec![mon("a", 0), mon("b", 1000)]));
        assert_eq!(e.slot_of(w(2)), Some(SlotId(1)));
        assert!(e.is_locked(w(2)));
    }

    #[test]
    fn unchanged_targets_are_not_resent() {
        let mut e = engine(false);
        e.apply(Event::TableAppeared(w(1)));
        let o = e.apply(Event::MonitorsChanged(vec![mon("a", 0)]));
        assert!(o.moves.is_empty());
    }

    #[test]
    fn blocked_room_pauses_moves_and_resumes_with_catch_up() {
        let mut e = engine(false);
        let o = e.apply(Event::BlockedRoom(Some("ggpoker".into())));
        assert_eq!(o.notices, [Notice::Paused("ggpoker".into())]);
        let o = e.apply(Event::TableAppeared(w(1)));
        assert!(o.moves.is_empty());
        assert_eq!(e.slot_of(w(1)), Some(SlotId(0)));
        let o = e.apply(Event::BlockedRoom(None));
        assert_eq!(o.notices, [Notice::Resumed]);
        assert_eq!(o.moves.len(), 1);
    }

    #[test]
    fn repeated_blocked_state_does_not_renotify() {
        let mut e = engine(false);
        e.apply(Event::BlockedRoom(Some("gg".into())));
        let o = e.apply(Event::BlockedRoom(Some("gg".into())));
        assert!(o.notices.is_empty());
    }

    #[test]
    fn user_pause_suppresses_moves_until_resumed() {
        let mut e = engine(false);
        e.apply(Event::UserPause(true));
        assert!(e.apply(Event::TableAppeared(w(1))).moves.is_empty());
        assert_eq!(e.apply(Event::UserPause(false)).moves.len(), 1);
    }

    #[test]
    fn unknown_close_and_drag_are_ignored() {
        let mut e = engine(false);
        assert_eq!(e.apply(Event::TableClosed(w(9))), Outcome::default());
        assert_eq!(
            e.apply(Event::DragEnd(w(9), Rect::new(0, 0, 1, 1))),
            Outcome::default()
        );
    }
}
