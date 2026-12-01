// SPDX-License-Identifier: GPL-3.0-only
//! Win32 implementation of `tesela_core::window_system::WindowSystem`.
//!
//! Compliance (ADR-0004): reads window metadata and moves windows only. No capture,
//! no input, no process memory. Process names come from `QueryFullProcessImageNameW`.
#![cfg(windows)]

pub mod autostart;
pub mod events;
pub mod keys;
pub mod overlay;
pub mod processes;

use std::mem::size_of;

use tesela_core::model::{MonitorId, Rect, WindowId};
use tesela_core::window_system::{FailReason, MonitorInfo, MoveFailure, WindowInfo, WindowSystem};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, EnumWindows, GetClassNameW,
    GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, SetWindowPos, GWL_EXSTYLE, SWP_NOACTIVATE, SWP_NOZORDER,
    WS_EX_TOOLWINDOW,
};

/// Make coordinates physical pixels on every monitor. Call once, before any window call.
pub fn set_dpi_aware() {
    // SAFETY: plain process-wide setting; failure (already set) is harmless.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[derive(Default)]
pub struct Win32System;

fn hwnd(id: WindowId) -> HWND {
    HWND(id.0 as isize as *mut core::ffi::c_void)
}

fn to_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// Visible frame (without the invisible resize border on Windows 10/11).
fn frame_rect(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    // SAFETY: `r` is a valid out buffer of the size we pass.
    let ok = unsafe {
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            size_of::<RECT>() as u32,
        )
    };
    if ok.is_ok() {
        return Some(r);
    }
    // SAFETY: `r` is a valid out buffer.
    unsafe { GetWindowRect(h, &mut r).ok()? };
    Some(r)
}

fn process_name(h: HWND) -> String {
    let mut pid = 0u32;
    // SAFETY: valid out pointer.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    // SAFETY: limited-information query; the handle is closed below.
    let Ok(proc) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return String::new();
    };
    let mut buf = [0u16; 520];
    let mut len = buf.len() as u32;
    // SAFETY: buffer and length describe the same allocation.
    let ok = unsafe {
        QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
    };
    // SAFETY: `proc` was opened above.
    unsafe {
        let _ = CloseHandle(proc);
    }
    if ok.is_err() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

unsafe extern "system" fn enum_windows_cb(h: HWND, lp: LPARAM) -> BOOL {
    // SAFETY: `lp` is the `&mut Vec<WindowInfo>` passed by `list_windows`.
    let out = unsafe { &mut *(lp.0 as *mut Vec<WindowInfo>) };
    // SAFETY: simple queries on a window handle.
    unsafe {
        if !IsWindowVisible(h).as_bool()
            || GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as i32 != 0
        {
            return TRUE;
        }
        let mut title = [0u16; 512];
        let n = GetWindowTextW(h, &mut title);
        if n == 0 {
            return TRUE;
        }
        let mut class = [0u16; 256];
        let c = GetClassNameW(h, &mut class);
        let Some(rect) = frame_rect(h) else {
            return TRUE;
        };
        out.push(WindowInfo {
            id: WindowId(h.0 as isize as u64),
            process: process_name(h),
            class: String::from_utf16_lossy(&class[..c.max(0) as usize]),
            title: String::from_utf16_lossy(&title[..n as usize]),
            rect: to_rect(rect),
        });
    }
    TRUE
}

unsafe extern "system" fn enum_monitors_cb(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    // SAFETY: `lp` is the `&mut Vec<MonitorInfo>` passed by `list_monitors`.
    let out = unsafe { &mut *(lp.0 as *mut Vec<MonitorInfo>) };
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `mi` has cbSize set as the API requires.
    if !unsafe { GetMonitorInfoW(m, &mut mi as *mut _ as *mut _) }.as_bool() {
        return TRUE;
    }
    let (mut dx, mut dy) = (96u32, 96u32);
    // SAFETY: valid out pointers.
    let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
    let len = mi
        .szDevice
        .iter()
        .position(|c| *c == 0)
        .unwrap_or(mi.szDevice.len());
    // Device name (e.g. \\.\DISPLAY2) is stable across runs; unlike an index it
    // does not depend on enumeration order.
    let id = String::from_utf16_lossy(&mi.szDevice[..len]);
    out.push(MonitorInfo {
        id: MonitorId(id),
        work_area: to_rect(mi.monitorInfo.rcWork),
        dpi: dx,
    });
    TRUE
}

/// Invisible-border insets: how much `GetWindowRect` extends past the visible frame.
fn insets(h: HWND) -> (i32, i32, i32, i32) {
    let mut outer = RECT::default();
    // SAFETY: valid out buffer.
    if unsafe { GetWindowRect(h, &mut outer) }.is_err() {
        return (0, 0, 0, 0);
    }
    match frame_rect(h) {
        Some(f) => (
            f.left - outer.left,
            f.top - outer.top,
            outer.right - f.right,
            outer.bottom - f.bottom,
        ),
        None => (0, 0, 0, 0),
    }
}

fn outer_target(h: HWND, r: Rect) -> Rect {
    let (l, t, rr, b) = insets(h);
    Rect::new(r.x - l, r.y - t, r.w + l + rr, r.h + t + b)
}

fn classify_failure(h: HWND, r: Rect) -> Option<FailReason> {
    // SAFETY: plain call on a window handle.
    let res = unsafe { SetWindowPos(h, None, r.x, r.y, r.w, r.h, SWP_NOZORDER | SWP_NOACTIVATE) };
    match res {
        Ok(()) => None,
        Err(e) if e.code().0 as u32 == 0x8007_0005 => Some(FailReason::AccessDenied),
        Err(_) => Some(FailReason::Other),
    }
}

impl WindowSystem for Win32System {
    fn list_windows(&self) -> Vec<WindowInfo> {
        let mut out: Vec<WindowInfo> = Vec::new();
        // SAFETY: the callback only runs during this call; `out` outlives it.
        unsafe {
            let _ = EnumWindows(Some(enum_windows_cb), LPARAM(&mut out as *mut _ as isize));
        }
        out
    }

    fn list_monitors(&self) -> Vec<MonitorInfo> {
        let mut out: Vec<MonitorInfo> = Vec::new();
        // SAFETY: as above.
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitors_cb),
                LPARAM(&mut out as *mut _ as isize),
            );
        }
        out
    }

    fn window_rect(&self, id: WindowId) -> Option<Rect> {
        let h = hwnd(id);
        // SAFETY: validity query.
        if !unsafe { IsWindow(h) }.as_bool() {
            return None;
        }
        frame_rect(h).map(to_rect)
    }

    fn move_windows(&self, moves: &[(WindowId, Rect)]) -> Vec<MoveFailure> {
        let mut failures = Vec::new();
        let live: Vec<(WindowId, HWND, Rect)> = moves
            .iter()
            .filter_map(|(id, r)| {
                let h = hwnd(*id);
                // SAFETY: validity and state queries only. Maximized or minimized windows are
                // reported as failures instead of being restored: only SetWindowPos/DeferWindowPos
                // may touch tables (ADR-0004), and restoring would also activate them.
                unsafe {
                    if !IsWindow(h).as_bool() {
                        return None;
                    }
                    if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
                        failures.push(MoveFailure {
                            id: *id,
                            reason: FailReason::Other,
                        });
                        return None;
                    }
                }
                Some((*id, h, outer_target(h, *r)))
            })
            .collect();
        if live.is_empty() {
            return failures;
        }
        // SAFETY: standard deferred-move sequence; the handle is consumed by each call.
        let batch_ok = unsafe {
            let mut hdwp = BeginDeferWindowPos(live.len() as i32).ok();
            for (_, h, r) in &live {
                hdwp = hdwp.and_then(|d| {
                    DeferWindowPos(
                        d,
                        *h,
                        None,
                        r.x,
                        r.y,
                        r.w,
                        r.h,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                    .ok()
                });
            }
            hdwp.is_some_and(|d| EndDeferWindowPos(d).is_ok())
        };
        if !batch_ok {
            // Find the culprits (e.g. elevated clients) one by one.
            for (id, h, r) in &live {
                if let Some(reason) = classify_failure(*h, *r) {
                    failures.push(MoveFailure { id: *id, reason });
                }
            }
        }
        failures
    }
}
