// SPDX-License-Identifier: GPL-3.0-only
//! Glue between platform events and the pure engine (A-04). Generic over `WindowSystem`
//! so the whole flow is tested with a fake; the app only forwards real events into it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::engine::{Engine, Event, Notice, Outcome};
use crate::layout::Layout;
use crate::model::WindowId;
use crate::overlay::{overlay_action, OverlayAction};
use crate::registration::{Registrar, Registration};
use crate::room::{blocked_running, classify, Classification, CompiledProfile, Kind};
use crate::verify::move_and_verify;
use crate::window_system::{SystemEvent, WindowInfo, WindowSystem};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetectionMode {
    /// Tables are recognised by room profiles.
    Auto,
    /// Only windows the user drags with Alt held become tables (ADR-0005).
    ManualAlt,
}

/// A managed table as shown in the UI. Never carries the window title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableInfo {
    pub id: u64,
    /// Room profile id, or `None` for a manually registered window of an unknown room.
    pub room: Option<String>,
    /// 1-based slot number in fill order; `None` while waiting for a slot.
    pub slot: Option<usize>,
    pub monitor: Option<String>,
    pub locked: bool,
    pub rebellious: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub notices: Vec<Notice>,
    pub overlay: Option<OverlayAction>,
}

pub struct Controller {
    engine: Engine,
    registrar: Registrar,
    profiles: Vec<CompiledProfile>,
    mode: DetectionMode,
    monitors: Vec<crate::window_system::MonitorInfo>,
    dragging: Option<WindowId>,
    rebellious: BTreeSet<WindowId>,
    rooms: BTreeMap<WindowId, String>,
    /// Windows the user released: never auto-registered again while they live.
    released: BTreeSet<WindowId>,
    retries: u32,
    delay: Duration,
}

impl Controller {
    pub fn new(layout: Layout, profiles: Vec<CompiledProfile>, mode: DetectionMode) -> Self {
        Self {
            engine: Engine::new(layout),
            registrar: Registrar::default(),
            profiles,
            mode,
            monitors: Vec::new(),
            dragging: None,
            rebellious: BTreeSet::new(),
            rooms: BTreeMap::new(),
            released: BTreeSet::new(),
            retries: 3,
            delay: Duration::from_millis(150),
        }
    }

    /// Test hook: no waiting between verification reads.
    pub fn with_delay(mut self, d: Duration) -> Self {
        self.delay = d;
        self
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn mode(&self) -> DetectionMode {
        self.mode
    }

    pub fn profiles(&self) -> &[CompiledProfile] {
        &self.profiles
    }

    /// Managed tables, in fill order (waiting ones last).
    pub fn tables(&self) -> Vec<TableInfo> {
        let slots = self.engine.slots();
        let mut v: Vec<TableInfo> = self
            .engine
            .tracked()
            .into_iter()
            .map(|w| {
                let idx = self.engine.slot_index(w);
                TableInfo {
                    id: w.0,
                    room: self.rooms.get(&w).cloned(),
                    slot: idx.map(|i| i + 1),
                    monitor: idx.map(|i| slots[i].monitor.0.clone()),
                    locked: self.engine.is_locked(w),
                    rebellious: self.rebellious.contains(&w),
                }
            })
            .collect();
        v.sort_by_key(|t| t.slot.unwrap_or(usize::MAX));
        v
    }

    /// Stop managing a table without closing it. Auto mode will not pick it up again.
    pub fn release(&mut self, w: WindowId, sys: &dyn WindowSystem) -> Output {
        if !self.engine.tracks(w) {
            return Output::default();
        }
        self.released.insert(w);
        self.forget(w);
        self.run(Event::TableClosed(w), sys)
    }

    pub fn set_locked(&mut self, w: WindowId, on: bool, sys: &dyn WindowSystem) -> Output {
        self.run(Event::SetLocked(w, on), sys)
    }

    fn forget(&mut self, w: WindowId) {
        self.rooms.remove(&w);
        self.rebellious.remove(&w);
    }

    fn room_of(&self, info: &WindowInfo) -> Option<String> {
        match self.classify_info(info) {
            Classification::Window { room, .. } => Some(room),
            _ => None,
        }
    }

    pub fn rebellious(&self) -> &BTreeSet<WindowId> {
        &self.rebellious
    }

    pub fn slot_rects(&self) -> Vec<crate::model::Rect> {
        self.engine.slot_rects()
    }

    pub fn set_mode(&mut self, mode: DetectionMode) {
        self.mode = mode;
    }

    pub fn set_layout(&mut self, layout: Layout, sys: &dyn WindowSystem) -> Output {
        self.run(Event::LayoutChanged(layout), sys)
    }

    pub fn set_paused(&mut self, paused: bool, sys: &dyn WindowSystem) -> Output {
        self.run(Event::UserPause(paused), sys)
    }

    fn run(&mut self, ev: Event, sys: &dyn WindowSystem) -> Output {
        let outcome = self.engine.apply(ev);
        self.execute(outcome, sys)
    }

    fn execute(&mut self, outcome: Outcome, sys: &dyn WindowSystem) -> Output {
        let mut out = Output {
            notices: outcome.notices,
            overlay: None,
        };
        if !outcome.moves.is_empty() {
            let report = move_and_verify(sys, &outcome.moves, self.retries, self.delay);
            out.notices.extend(report.notices());
            for w in report.rebellious {
                self.rebellious.insert(w);
            }
        }
        out
    }

    fn classify_info(&self, info: &WindowInfo) -> Classification {
        classify(&self.profiles, &info.process, &info.class, &info.title)
    }

    fn info_of(sys: &dyn WindowSystem, w: WindowId) -> Option<WindowInfo> {
        sys.list_windows().into_iter().find(|i| i.id == w)
    }

    fn merge(into: &mut Output, from: Output) {
        into.notices.extend(from.notices);
        if from.overlay.is_some() {
            into.overlay = from.overlay;
        }
    }

    /// Handle one adapter event. `alt_held` is sampled by the caller on `MoveStart`.
    pub fn on_system_event(
        &mut self,
        ev: SystemEvent,
        alt_held: bool,
        sys: &dyn WindowSystem,
    ) -> Output {
        let mut out = Output::default();
        match ev {
            SystemEvent::Shown(w) | SystemEvent::Renamed(w) => {
                if self.mode == DetectionMode::Auto
                    && !self.engine.tracks(w)
                    && !self.released.contains(&w)
                {
                    if let Some(info) = Self::info_of(sys, w) {
                        if let Classification::Window {
                            room,
                            kind: Kind::Table,
                        } = self.classify_info(&info)
                        {
                            self.rooms.insert(w, room);
                            out = self.run(Event::TableAppeared(w), sys);
                        }
                    }
                }
            }
            SystemEvent::Destroyed(w) => {
                self.registrar.on_event(ev, false, |_| false);
                self.forget(w);
                self.released.remove(&w);
                if self.dragging == Some(w) {
                    self.dragging = None;
                }
                out = self.run(Event::TableClosed(w), sys);
            }
            SystemEvent::MoveStart(w) => {
                let tracked = self.engine.tracks(w);
                self.registrar.on_event(ev, alt_held, |x| x == w && tracked);
                out.overlay = overlay_action(ev, |_| tracked || alt_held);
                if out.overlay.is_some() {
                    self.dragging = Some(w);
                }
            }
            SystemEvent::MoveEnd(w) => {
                let dragging = self.dragging;
                out.overlay = overlay_action(ev, |x| Some(x) == dragging);
                self.dragging = None;
                let tracked = self.engine.tracks(w);
                let reg = self.registrar.on_event(ev, false, |x| x == w && tracked);
                match reg {
                    Some(Registration::Register(w)) => {
                        let info = Self::info_of(sys, w);
                        let blocked = info.as_ref().is_some_and(|i| {
                            matches!(self.classify_info(i), Classification::Blocked { .. })
                        });
                        if !blocked {
                            self.released.remove(&w);
                            if let Some(room) = info.as_ref().and_then(|i| self.room_of(i)) {
                                self.rooms.insert(w, room);
                            }
                            // Read the drop position before registering moves the window.
                            let drop = sys.window_rect(w);
                            let a = self.run(Event::TableAppeared(w), sys);
                            Self::merge(&mut out, a);
                            if let Some(rect) = drop {
                                let b = self.run(Event::DragEnd(w, rect), sys);
                                Self::merge(&mut out, b);
                            }
                        }
                    }
                    Some(Registration::PlainDrag(w)) => {
                        let b = self.drag_end(w, sys);
                        Self::merge(&mut out, b);
                    }
                    None => {}
                }
            }
        }
        out
    }

    fn drag_end(&mut self, w: WindowId, sys: &dyn WindowSystem) -> Output {
        match sys.window_rect(w) {
            Some(rect) => self.run(Event::DragEnd(w, rect), sys),
            None => Output::default(),
        }
    }

    /// Periodic reconciliation: monitors, blocked rooms, vanished windows, and (Auto mode)
    /// tables that appeared while no event was delivered.
    pub fn poll(&mut self, sys: &dyn WindowSystem, processes: &[String]) -> Output {
        let mut out = Output::default();

        let monitors = sys.list_monitors();
        if monitors != self.monitors {
            self.monitors = monitors.clone();
            let o = self.run(Event::MonitorsChanged(monitors), sys);
            Self::merge(&mut out, o);
        }

        let names: Vec<&str> = processes.iter().map(String::as_str).collect();
        let blocked = blocked_running(&self.profiles, &names).map(str::to_owned);
        let o = self.run(Event::BlockedRoom(blocked), sys);
        Self::merge(&mut out, o);

        for w in self.engine.tracked() {
            if sys.window_rect(w).is_none() {
                self.forget(w);
                let o = self.run(Event::TableClosed(w), sys);
                Self::merge(&mut out, o);
            }
        }

        if self.mode == DetectionMode::Auto {
            let found: Vec<(WindowId, String)> = sys
                .list_windows()
                .iter()
                .filter_map(|i| match self.classify_info(i) {
                    Classification::Window {
                        room,
                        kind: Kind::Table,
                    } => Some((i.id, room)),
                    _ => None,
                })
                .filter(|(w, _)| !self.engine.tracks(*w) && !self.released.contains(w))
                .collect();
            for (w, room) in found {
                self.rooms.insert(w, room);
                let o = self.run(Event::TableAppeared(w), sys);
                Self::merge(&mut out, o);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MonitorId, Rect, SlotId};
    use crate::room::builtin_profiles;
    use crate::window_system::{MonitorInfo, MoveFailure};
    use std::cell::RefCell;

    struct Fake {
        windows: RefCell<Vec<WindowInfo>>,
        monitors: Vec<MonitorInfo>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                windows: RefCell::new(vec![]),
                monitors: vec![MonitorInfo {
                    id: MonitorId("a".into()),
                    work_area: Rect::new(0, 0, 1000, 1000),
                    dpi: 96,
                }],
            }
        }
        fn add(&self, id: u64, process: &str, rect: Rect) {
            self.windows.borrow_mut().push(WindowInfo {
                id: WindowId(id),
                process: process.into(),
                class: "C".into(),
                title: "Mesa 1".into(),
                rect,
            });
        }
    }

    impl WindowSystem for Fake {
        fn list_windows(&self) -> Vec<WindowInfo> {
            self.windows.borrow().clone()
        }
        fn list_monitors(&self) -> Vec<MonitorInfo> {
            self.monitors.clone()
        }
        fn window_rect(&self, id: WindowId) -> Option<Rect> {
            self.windows
                .borrow()
                .iter()
                .find(|w| w.id == id)
                .map(|w| w.rect)
        }
        fn move_windows(&self, moves: &[(WindowId, Rect)]) -> Vec<MoveFailure> {
            for (id, r) in moves {
                if let Some(w) = self.windows.borrow_mut().iter_mut().find(|w| w.id == *id) {
                    w.rect = *r;
                }
            }
            vec![]
        }
    }

    fn controller(mode: DetectionMode) -> Controller {
        let layout = Layout {
            rows: 1,
            cols: 2,
            ..Layout::default()
        };
        Controller::new(layout, builtin_profiles(), mode).with_delay(Duration::ZERO)
    }

    fn w(n: u64) -> WindowId {
        WindowId(n)
    }

    #[test]
    fn auto_mode_registers_recognised_tables_and_moves_them() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(300, 300, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        c.poll(&sys, &[]);
        assert_eq!(c.engine().slot_of(w(1)), Some(SlotId(0)));
        assert_eq!(sys.window_rect(w(1)), Some(Rect::new(0, 0, 500, 1000)));
    }

    #[test]
    fn auto_mode_ignores_unrelated_windows() {
        let sys = Fake::new();
        sys.add(1, "notepad.exe", Rect::new(0, 0, 100, 100));
        let mut c = controller(DetectionMode::Auto);
        c.poll(&sys, &[]);
        c.on_system_event(SystemEvent::Shown(w(1)), false, &sys);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn manual_mode_ignores_shown_windows_even_if_recognised() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(0, 0, 100, 100));
        let mut c = controller(DetectionMode::ManualAlt);
        c.poll(&sys, &[]);
        c.on_system_event(SystemEvent::Shown(w(1)), false, &sys);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn alt_drag_registers_and_snaps_in_manual_mode() {
        let sys = Fake::new();
        sys.add(1, "anything.exe", Rect::new(0, 0, 100, 100));
        let mut c = controller(DetectionMode::ManualAlt);
        c.poll(&sys, &[]);
        let start = c.on_system_event(SystemEvent::MoveStart(w(1)), true, &sys);
        assert_eq!(start.overlay, Some(OverlayAction::Show));
        // The user drops the window near the second slot.
        sys.windows.borrow_mut()[0].rect = Rect::new(600, 350, 300, 300);
        let end = c.on_system_event(SystemEvent::MoveEnd(w(1)), false, &sys);
        assert_eq!(end.overlay, Some(OverlayAction::Hide));
        assert_eq!(c.engine().slot_of(w(1)), Some(SlotId(1)));
        assert_eq!(sys.window_rect(w(1)), Some(Rect::new(500, 0, 500, 1000)));
    }

    #[test]
    fn plain_drag_of_unregistered_window_does_nothing() {
        let sys = Fake::new();
        sys.add(1, "anything.exe", Rect::new(0, 0, 100, 100));
        let mut c = controller(DetectionMode::ManualAlt);
        let start = c.on_system_event(SystemEvent::MoveStart(w(1)), false, &sys);
        assert_eq!(start.overlay, None);
        c.on_system_event(SystemEvent::MoveEnd(w(1)), false, &sys);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn alt_drag_of_blocked_room_is_not_registered() {
        let sys = Fake::new();
        sys.add(1, "GGnet.exe", Rect::new(0, 0, 100, 100));
        let mut c = controller(DetectionMode::ManualAlt);
        c.on_system_event(SystemEvent::MoveStart(w(1)), true, &sys);
        c.on_system_event(SystemEvent::MoveEnd(w(1)), false, &sys);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn blocked_process_pauses_then_resumes() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(300, 300, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        let o = c.poll(&sys, &["GGnet.exe".into()]);
        assert!(o.notices.contains(&Notice::Paused("ggpoker".into())));
        assert_eq!(sys.window_rect(w(1)), Some(Rect::new(300, 300, 800, 600)));
        let o = c.poll(&sys, &[]);
        assert!(o.notices.contains(&Notice::Resumed));
        assert_eq!(sys.window_rect(w(1)), Some(Rect::new(0, 0, 500, 1000)));
    }

    #[test]
    fn vanished_window_is_closed_on_poll() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(0, 0, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        c.poll(&sys, &[]);
        sys.windows.borrow_mut().clear();
        c.poll(&sys, &[]);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn destroyed_event_frees_the_slot() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(0, 0, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        c.poll(&sys, &[]);
        c.on_system_event(SystemEvent::Destroyed(w(1)), false, &sys);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn tables_report_room_slot_and_lock_without_titles() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(0, 0, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        c.poll(&sys, &[]);
        c.set_locked(w(1), true, &sys);
        let t = c.tables();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].room.as_deref(), Some("pokerstars_es"));
        assert_eq!(t[0].slot, Some(1));
        assert_eq!(t[0].monitor.as_deref(), Some("a"));
        assert!(t[0].locked);
        let json = serde_json::to_string(&t).unwrap();
        assert!(!json.contains("Mesa 1"), "titles must never leave the core");
    }

    #[test]
    fn released_table_is_not_picked_up_again_by_auto_mode() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(0, 0, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        c.poll(&sys, &[]);
        c.release(w(1), &sys);
        assert!(!c.engine().tracks(w(1)));
        c.poll(&sys, &[]);
        c.on_system_event(SystemEvent::Shown(w(1)), false, &sys);
        assert!(!c.engine().tracks(w(1)));
    }

    #[test]
    fn released_table_can_be_registered_again_with_alt_drag() {
        let sys = Fake::new();
        sys.add(1, "anything.exe", Rect::new(0, 0, 100, 100));
        let mut c = controller(DetectionMode::ManualAlt);
        c.on_system_event(SystemEvent::MoveStart(w(1)), true, &sys);
        c.on_system_event(SystemEvent::MoveEnd(w(1)), false, &sys);
        c.release(w(1), &sys);
        c.on_system_event(SystemEvent::MoveStart(w(1)), true, &sys);
        c.on_system_event(SystemEvent::MoveEnd(w(1)), false, &sys);
        assert!(c.engine().tracks(w(1)));
        assert_eq!(c.tables()[0].room, None);
    }

    #[test]
    fn user_pause_stops_moves() {
        let sys = Fake::new();
        sys.add(1, "PokerStars.exe", Rect::new(300, 300, 800, 600));
        let mut c = controller(DetectionMode::Auto);
        c.set_paused(true, &sys);
        c.poll(&sys, &[]);
        assert_eq!(sys.window_rect(w(1)), Some(Rect::new(300, 300, 800, 600)));
        c.set_paused(false, &sys);
        assert_eq!(sys.window_rect(w(1)), Some(Rect::new(0, 0, 500, 1000)));
    }
}
