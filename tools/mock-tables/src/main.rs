// SPDX-License-Identifier: GPL-3.0-only
//! Fake poker-table windows for E2E tests. Usage: `mock-tables <room> <count>`.
//! Class names and titles imitate the *shape* of each room, never real clients.

/// Window shape for one imitated room.
#[derive(Debug, PartialEq, Eq)]
pub struct Spec {
    pub process_hint: &'static str,
    pub class: &'static str,
    pub title_prefix: &'static str,
    pub w: i32,
    pub h: i32,
}

pub fn spec(room: &str) -> Option<Spec> {
    Some(match room {
        "pokerstars_es" => Spec {
            process_hint: "PokerStars.exe",
            class: "MockPSTableClass",
            title_prefix: "Mesa",
            w: 800,
            h: 600,
        },
        "winamax" => Spec {
            process_hint: "Winamax.exe",
            class: "MockWinamaxTableClass",
            title_prefix: "Table",
            w: 960,
            h: 600,
        },
        "888poker" => Spec {
            process_hint: "888poker.exe",
            class: "Mock888TableClass",
            title_prefix: "Mesa",
            w: 800,
            h: 600,
        },
        _ => return None,
    })
}

#[cfg(windows)]
mod win {
    use super::Spec;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;

    static OPEN: AtomicUsize = AtomicUsize::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_DESTROY && OPEN.fetch_sub(1, Ordering::SeqCst) == 1 {
            // SAFETY: plain Win32 call on the UI thread.
            unsafe { PostQuitMessage(0) };
        }
        // SAFETY: forwarding the unmodified message.
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    pub fn run(spec: &Spec, count: usize) -> windows::core::Result<()> {
        let class = wide(spec.class);
        // SAFETY: standard window class registration and creation; all pointers outlive the calls.
        unsafe {
            let hinst = GetModuleHandleW(PCWSTR::null())?;
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class.as_ptr()),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            };
            RegisterClassW(&wc);
            for i in 0..count {
                let title = wide(&format!("{} {} - mock", spec.title_prefix, i + 1));
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    PCWSTR(class.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                    100 + 30 * i as i32,
                    100 + 30 * i as i32,
                    spec.w,
                    spec.h,
                    None,
                    None,
                    hinst,
                    None,
                )?;
                OPEN.fetch_add(1, Ordering::SeqCst);
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(room), Some(count)) = (args.next(), args.next().and_then(|c| c.parse().ok())) else {
        eprintln!("uso: mock-tables <pokerstars_es|winamax|888poker> <n>");
        std::process::exit(2);
    };
    let Some(spec) = spec(&room) else {
        eprintln!("sala desconocida: {room}");
        std::process::exit(2);
    };
    #[cfg(windows)]
    if let Err(e) = win::run(&spec, count) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
    #[cfg(not(windows))]
    {
        let _ = (spec, count);
        eprintln!("mock-tables solo funciona en Windows");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_rooms_have_specs() {
        for r in ["pokerstars_es", "winamax", "888poker"] {
            let s = spec(r).unwrap();
            assert!(s.w > 0 && s.h > 0);
            assert!(s.class.starts_with("Mock"));
        }
        assert_eq!(spec("ggpoker"), None);
    }
}
