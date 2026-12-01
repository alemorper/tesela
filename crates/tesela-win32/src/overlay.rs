// SPDX-License-Identifier: GPL-3.0-only
//! Slot-outline overlay shown only while the user drags a table (DESIGN §6, ADR-0004).
//! One click-through, topmost, layered window over the virtual desktop. It draws only
//! our own slot outlines; it never reads or draws over table content.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::Mutex;

use tesela_core::model::Rect;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, FrameRect, GetStockObject,
    InvalidateRect, BLACK_BRUSH, HBRUSH, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

static SLOTS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());
static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
/// Black is the transparent colour key; slot frames use another colour.
const KEY: COLORREF = COLORREF(0x0000_0000);
const FRAME: COLORREF = COLORREF(0x0050_C878); // BGR: soft green

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_PAINT {
        // SAFETY: standard paint cycle on our own window with our own GDI objects.
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(h, &mut ps);
            let ox = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let oy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            FillRect(hdc, &ps.rcPaint, HBRUSH(GetStockObject(BLACK_BRUSH).0));
            let brush = CreateSolidBrush(FRAME);
            for s in SLOTS.lock().unwrap().iter() {
                // Nested frames make a 3 px outline.
                for i in 0..3 {
                    let r = RECT {
                        left: s.x - ox + i,
                        top: s.y - oy + i,
                        right: s.x + s.w - ox - i,
                        bottom: s.y + s.h - oy - i,
                    };
                    FrameRect(hdc, &r, brush);
                }
            }
            let _ = DeleteObject(brush);
            let _ = EndPaint(h, &ps);
        }
        return LRESULT(0);
    }
    // SAFETY: forwarding the unmodified message.
    unsafe { DefWindowProcW(h, m, w, l) }
}

pub struct Overlay;

impl Overlay {
    /// Create the (hidden) overlay window on its own thread. Call once per process.
    pub fn create() -> Overlay {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            // SAFETY: window class + creation with static strings; message loop on this thread.
            unsafe {
                let hinst = GetModuleHandleW(PCWSTR::null()).expect("module handle");
                let class = w!("TeselaSlotOverlay");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wndproc),
                    hInstance: hinst.into(),
                    lpszClassName: class,
                    ..Default::default()
                };
                RegisterClassW(&wc);
                let ex = WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW;
                let hwnd = CreateWindowExW(
                    ex,
                    class,
                    w!("Tesela overlay"),
                    WS_POPUP,
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                    None,
                    None,
                    hinst,
                    None,
                )
                .expect("overlay window");
                let _ = SetLayeredWindowAttributes(hwnd, KEY, 0, LWA_COLORKEY);
                HWND_RAW.store(hwnd.0 as isize, Ordering::SeqCst);
                let _ = tx.send(());
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        rx.recv().expect("overlay thread started");
        Overlay
    }

    fn hwnd(&self) -> HWND {
        HWND(HWND_RAW.load(Ordering::SeqCst) as *mut core::ffi::c_void)
    }

    /// Show the outlines of `slots` (virtual-desktop physical pixels).
    pub fn show(&self, slots: &[Rect]) {
        *SLOTS.lock().unwrap() = slots.to_vec();
        // SAFETY: operations on our own window handle.
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(self.hwnd(), None, true);
        }
    }

    pub fn hide(&self) {
        // SAFETY: operation on our own window handle.
        unsafe {
            let _ = ShowWindow(self.hwnd(), SW_HIDE);
        }
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: query on our own window handle.
        unsafe { IsWindowVisible(self.hwnd()).as_bool() }
    }

    /// Extended style bits, for tests of the click-through/no-activate guarantees.
    pub fn ex_style(&self) -> u32 {
        // SAFETY: query on our own window handle.
        unsafe { GetWindowLongW(self.hwnd(), GWL_EXSTYLE) as u32 }
    }
}
