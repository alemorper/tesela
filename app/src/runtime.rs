// SPDX-License-Identifier: GPL-3.0-only
//! Engine thread: owns the controller, the Win32 adapter, the event watcher and the overlay.
//! The UI only sees `Snapshot` copies and sends `Cmd`s.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tesela_core::config::{atomic_write, load_or_default, AppConfig, ConfigError};
use tesela_core::controller::{Controller, DetectionMode, Output, TableInfo};
use tesela_core::engine::Notice;
use tesela_core::layout::Layout;
use tesela_core::model::{Rect, Size, WindowId};
use tesela_core::overlay::OverlayAction;
use tesela_core::room::builtin_profiles;
use tesela_core::window_system::WindowSystem;
use tesela_win32::events::Watcher;
use tesela_win32::overlay::Overlay;
use tesela_win32::processes::running_processes;
use tesela_win32::Win32System;

use crate::text::notice_text;

const MAX_LAYOUTS: usize = 32;
const AUTOSTART_NAME: &str = "Tesela";

#[derive(Debug, Clone, Serialize)]
pub struct MonitorView {
    pub id: String,
    pub work_area: Rect,
    pub dpi: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoomView {
    pub id: String,
    pub process: Vec<String>,
    pub aspect: f32,
    pub min_size: Size,
    pub blocked: bool,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub layout: Layout,
    pub layouts: Vec<Layout>,
    pub mode: DetectionMode,
    pub paused: bool,
    pub blocked: Option<String>,
    pub autostart: bool,
    pub monitors: Vec<MonitorView>,
    pub tables: usize,
    pub waiting: usize,
    pub table_list: Vec<TableInfo>,
    pub rooms: Vec<RoomView>,
    pub notices: Vec<String>,
}

pub enum Cmd {
    /// Save (create or update) a layout and make it active.
    SetLayout(Layout),
    SelectLayout(String),
    DeleteLayout(String),
    SetMode(DetectionMode),
    SetPaused(bool),
    SetAutostart(bool),
    SetLocked(u64, bool),
    Release(u64),
    Quit,
}

#[derive(Clone)]
pub struct Handle {
    pub snapshot: Arc<Mutex<Snapshot>>,
    pub tx: Sender<Cmd>,
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Tesela");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.json")
}

struct Notices {
    blocked: Option<String>,
    recent: VecDeque<String>,
}

impl Notices {
    fn absorb(&mut self, out: &Output) {
        for n in &out.notices {
            match n {
                Notice::Paused(r) => self.blocked = Some(r.clone()),
                Notice::Resumed => self.blocked = None,
                _ => {
                    if let Some(t) = notice_text(n) {
                        if !self.recent.contains(&t) {
                            self.recent.push_back(t);
                            if self.recent.len() > 3 {
                                self.recent.pop_front();
                            }
                        }
                    }
                }
            }
        }
    }

    fn texts(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .blocked
            .iter()
            .filter_map(|r| notice_text(&Notice::Paused(r.clone())))
            .collect();
        v.extend(self.recent.iter().cloned());
        v
    }
}

fn active_layout(cfg: &AppConfig) -> Layout {
    cfg.layouts
        .iter()
        .find(|l| l.name == cfg.active_layout)
        .cloned()
        .unwrap_or_default()
}

pub fn start() -> Handle {
    let path = config_path();
    // A newer or unreadable config is never overwritten: run on defaults, read-only.
    let (cfg, read_only) = match load_or_default(&path) {
        Ok(c) => (c, false),
        Err(ConfigError::TooNew(_)) | Err(ConfigError::Io(_)) => (AppConfig::default(), true),
    };
    let layout = active_layout(&cfg);
    let rooms: Vec<RoomView> = builtin_profiles()
        .into_iter()
        .map(|c| RoomView {
            id: c.profile.id,
            process: c.profile.process,
            aspect: c.profile.aspect,
            min_size: c.profile.min_size,
            blocked: c.profile.blocked,
            verified: c.profile.verified,
        })
        .collect();
    let snapshot = Arc::new(Mutex::new(Snapshot {
        layout: layout.clone(),
        layouts: cfg.layouts.clone(),
        mode: cfg.detection_mode,
        paused: false,
        blocked: None,
        autostart: tesela_win32::autostart::is_enabled(AUTOSTART_NAME),
        monitors: Vec::new(),
        tables: 0,
        waiting: 0,
        table_list: Vec::new(),
        rooms,
        notices: Vec::new(),
    }));
    let (tx, rx) = channel::<Cmd>();
    let snap = Arc::clone(&snapshot);

    std::thread::spawn(move || {
        let sys = Win32System;
        let watcher = Watcher::start();
        let overlay = Overlay::create();
        let mut cfg = cfg;
        let mut ctl = Controller::new(layout, builtin_profiles(), cfg.detection_mode);
        let mut notices = Notices {
            blocked: None,
            recent: VecDeque::new(),
        };
        let mut paused = false;
        let mut last_poll = Instant::now() - Duration::from_secs(5);

        let save = |cfg: &AppConfig| {
            if !read_only {
                let _ = atomic_write(&path, cfg);
            }
        };

        loop {
            let mut outs: Vec<Output> = Vec::new();
            let mut dirty = false;

            while let Ok(cmd) = rx.try_recv() {
                dirty = true;
                match cmd {
                    Cmd::Quit => return,
                    Cmd::SetLayout(l) => {
                        outs.push(ctl.set_layout(l, &sys));
                        let applied = ctl.engine().layout().clone();
                        match cfg.layouts.iter().position(|x| x.name == applied.name) {
                            Some(i) => cfg.layouts[i] = applied.clone(),
                            None if cfg.layouts.len() < MAX_LAYOUTS => {
                                cfg.layouts.push(applied.clone())
                            }
                            None => {}
                        }
                        cfg.active_layout = applied.name;
                        save(&cfg);
                    }
                    Cmd::SelectLayout(name) => {
                        if let Some(l) = cfg.layouts.iter().find(|l| l.name == name).cloned() {
                            cfg.active_layout = name;
                            outs.push(ctl.set_layout(l, &sys));
                            save(&cfg);
                        }
                    }
                    Cmd::DeleteLayout(name) => {
                        // The last layout can never be deleted.
                        if cfg.layouts.len() > 1 {
                            cfg.layouts.retain(|l| l.name != name);
                            if cfg.active_layout == name {
                                cfg.active_layout = cfg.layouts[0].name.clone();
                                outs.push(ctl.set_layout(cfg.layouts[0].clone(), &sys));
                            }
                            save(&cfg);
                        }
                    }
                    Cmd::SetMode(m) => {
                        ctl.set_mode(m);
                        cfg.detection_mode = m;
                        save(&cfg);
                    }
                    Cmd::SetPaused(p) => {
                        paused = p;
                        outs.push(ctl.set_paused(p, &sys));
                    }
                    Cmd::SetLocked(id, on) => outs.push(ctl.set_locked(WindowId(id), on, &sys)),
                    Cmd::Release(id) => outs.push(ctl.release(WindowId(id), &sys)),
                    Cmd::SetAutostart(on) => {
                        let exe = std::env::current_exe().ok();
                        let path_str = exe.as_deref().and_then(|p| p.to_str());
                        // Enabling needs a valid UTF-8 path; never turn "enable" into "delete".
                        let ok = match (on, path_str) {
                            (true, Some(p)) => {
                                tesela_win32::autostart::set(AUTOSTART_NAME, Some(p))
                            }
                            (true, None) => false,
                            (false, _) => tesela_win32::autostart::set(AUTOSTART_NAME, None),
                        };
                        if ok {
                            cfg.autostart = on;
                            save(&cfg);
                        }
                    }
                }
            }

            match watcher.events.recv_timeout(Duration::from_millis(250)) {
                Ok(ev) => outs.push(ctl.on_system_event(ev.event, ev.alt, &sys)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }

            if last_poll.elapsed() >= Duration::from_secs(1) {
                last_poll = Instant::now();
                outs.push(ctl.poll(&sys, &running_processes()));
            }

            for out in &outs {
                notices.absorb(out);
                match out.overlay {
                    Some(OverlayAction::Show) => overlay.show(&ctl.slot_rects()),
                    Some(OverlayAction::Hide) => overlay.hide(),
                    None => {}
                }
            }

            if dirty || !outs.is_empty() {
                let tracked = ctl.engine().tracked().len();
                let waiting = ctl.engine().waiting().len();
                let monitors = sys
                    .list_monitors()
                    .into_iter()
                    .map(|m| MonitorView {
                        id: m.id.0,
                        work_area: m.work_area,
                        dpi: m.dpi,
                    })
                    .collect();
                let mut s = snap.lock().unwrap_or_else(|e| e.into_inner());
                s.layout = ctl.engine().layout().clone();
                s.layouts = cfg.layouts.clone();
                s.mode = ctl.mode();
                s.paused = paused;
                s.blocked = notices.blocked.clone();
                s.autostart = tesela_win32::autostart::is_enabled(AUTOSTART_NAME);
                s.monitors = monitors;
                s.tables = tracked - waiting;
                s.waiting = waiting;
                s.table_list = ctl.tables();
                s.notices = notices.texts();
            }
        }
    });

    Handle { snapshot, tx }
}
