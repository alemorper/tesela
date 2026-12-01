// SPDX-License-Identifier: GPL-3.0-only
//! Window event stream via `SetWinEventHook` with `WINEVENT_OUTOFCONTEXT` only (ADR-0002).
//! Callbacks run on the watcher thread's message loop and just forward to a channel.

use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;

use tesela_core::model::WindowId;
use tesela_core::window_system::SystemEvent;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, MSG, OBJID_WINDOW,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
};

const EVENT_SYSTEM_MOVESIZESTART: u32 = 0x000A;
const EVENT_SYSTEM_MOVESIZEEND: u32 = 0x000B;
const EVENT_OBJECT_DESTROY: u32 = 0x8001;
const EVENT_OBJECT_SHOW: u32 = 0x8002;
const EVENT_OBJECT_NAMECHANGE: u32 = 0x800C;

/// A window event plus, for `MoveStart`, whether Alt was down at that instant (ADR-0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watched {
    pub event: SystemEvent,
    pub alt: bool,
}

thread_local! {
    static SINK: RefCell<Option<Sender<Watched>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only the top-level window object itself, not its children or sub-objects.
    if hwnd.0.is_null() || id_object != OBJID_WINDOW.0 || id_child != 0 {
        return;
    }
    let id = WindowId(hwnd.0 as isize as u64);
    let ev = match event {
        EVENT_SYSTEM_MOVESIZESTART => SystemEvent::MoveStart(id),
        EVENT_SYSTEM_MOVESIZEEND => SystemEvent::MoveEnd(id),
        EVENT_OBJECT_DESTROY => SystemEvent::Destroyed(id),
        EVENT_OBJECT_SHOW => SystemEvent::Shown(id),
        EVENT_OBJECT_NAMECHANGE => SystemEvent::Renamed(id),
        _ => return,
    };
    SINK.with(|s| {
        if let Some(tx) = s.borrow().as_ref() {
            let alt = matches!(ev, SystemEvent::MoveStart(_)) && crate::keys::alt_held();
            let _ = tx.send(Watched { event: ev, alt });
        }
    });
}

/// Owns the hook thread; dropping it unhooks and joins.
pub struct Watcher {
    pub events: Receiver<Watched>,
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl Watcher {
    pub fn start() -> Watcher {
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let join = std::thread::spawn(move || {
            SINK.with(|s| *s.borrow_mut() = Some(tx));
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            // SAFETY: out-of-context hooks; the callback is `extern "system"` with the
            // documented signature and the loop below pumps messages on this thread.
            let hooks = unsafe {
                [
                    SetWinEventHook(
                        EVENT_SYSTEM_MOVESIZESTART,
                        EVENT_SYSTEM_MOVESIZEEND,
                        None,
                        Some(on_event),
                        0,
                        0,
                        flags,
                    ),
                    SetWinEventHook(
                        EVENT_OBJECT_DESTROY,
                        EVENT_OBJECT_NAMECHANGE,
                        None,
                        Some(on_event),
                        0,
                        0,
                        flags,
                    ),
                ]
            };
            // SAFETY: trivial query.
            let _ = ready_tx.send(unsafe { GetCurrentThreadId() });
            let mut msg = MSG::default();
            // SAFETY: standard message loop; ends on WM_QUIT (GetMessageW returns 0).
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                for h in hooks {
                    let _ = UnhookWinEvent(h);
                }
            }
        });
        let thread_id = ready_rx.recv().expect("watcher thread started");
        Watcher {
            events: rx,
            thread_id,
            join: Some(join),
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // SAFETY: posting WM_QUIT to our own watcher thread.
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
