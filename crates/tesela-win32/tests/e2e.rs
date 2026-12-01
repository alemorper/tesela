// SPDX-License-Identifier: GPL-3.0-only
//! E2E against `mock-tables` only. Never run against real poker clients.
#![cfg(windows)]

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tesela_core::model::{Rect, WindowId};
use tesela_core::verify::move_and_verify;
use tesela_core::window_system::WindowSystem;
use tesela_win32::{set_dpi_aware, Win32System};

struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn(room: &str, n: usize) -> Kill {
    let status = Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "mock-tables"])
        .status()
        .expect("cargo build");
    assert!(status.success());
    let exe =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/mock-tables.exe");
    Kill(
        Command::new(exe)
            .args([room, &n.to_string()])
            .stdout(Stdio::null())
            .spawn()
            .expect("spawn mock-tables"),
    )
}

fn wait_for(sys: &Win32System, class: &str, n: usize) -> Vec<WindowId> {
    let t = Instant::now();
    loop {
        let found: Vec<_> = sys
            .list_windows()
            .into_iter()
            .filter(|w| w.class == class)
            .map(|w| w.id)
            .collect();
        if found.len() == n {
            return found;
        }
        assert!(
            t.elapsed() < Duration::from_secs(10),
            "found {}",
            found.len()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn detects_moves_and_reports_monitors() {
    set_dpi_aware();
    let sys = Win32System;

    let monitors = sys.list_monitors();
    assert!(!monitors.is_empty());
    assert_eq!(monitors, sys.list_monitors(), "ids stable between calls");
    assert!(monitors.iter().all(|m| m.work_area.w > 0 && m.dpi >= 96));

    let _mock = spawn("winamax", 2);
    let ids = wait_for(&sys, "MockWinamaxTableClass", 2);
    let info = sys
        .list_windows()
        .into_iter()
        .find(|w| w.id == ids[0])
        .unwrap();
    assert!(info.process.to_lowercase().ends_with("mock-tables.exe"));
    assert!(info.title.starts_with("Table"));

    let wa = monitors[0].work_area;
    let targets = [
        (ids[0], Rect::new(wa.x + 10, wa.y + 10, 640, 400)),
        (ids[1], Rect::new(wa.x + 700, wa.y + 10, 640, 400)),
    ];
    let report = move_and_verify(&sys, &targets, 3, Duration::from_millis(150));
    assert!(report.failures.is_empty(), "{report:?}");
    assert!(report.rebellious.is_empty(), "{report:?}");
    for (id, want) in targets {
        let got = sys.window_rect(id).unwrap();
        assert!(
            (got.x - want.x).abs() <= 1
                && (got.y - want.y).abs() <= 1
                && (got.w - want.w).abs() <= 1
                && (got.h - want.h).abs() <= 1,
            "want {want:?} got {got:?}"
        );
    }
}

#[test]
fn closed_window_has_no_rect() {
    set_dpi_aware();
    let sys = Win32System;
    let id = {
        let _mock = spawn("888poker", 1);
        wait_for(&sys, "Mock888TableClass", 1)[0]
    };
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(sys.window_rect(id), None);
}

#[test]
fn watcher_reports_show_and_destroy() {
    use tesela_core::window_system::SystemEvent;
    set_dpi_aware();
    let sys = Win32System;
    let watcher = tesela_win32::events::Watcher::start();
    let mock = spawn("pokerstars_es", 1);
    let id = wait_for(&sys, "MockPSTableClass", 1)[0];

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut shown = false;
    while !shown && Instant::now() < deadline {
        if let Ok(ev) = watcher.events.recv_timeout(Duration::from_millis(200)) {
            shown = ev.event == SystemEvent::Shown(id);
        }
    }
    assert!(shown, "no Shown event for the mock window");

    drop(mock);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut destroyed = false;
    while !destroyed && Instant::now() < deadline {
        if let Ok(ev) = watcher.events.recv_timeout(Duration::from_millis(200)) {
            destroyed = ev.event == SystemEvent::Destroyed(id);
        }
    }
    assert!(destroyed, "no Destroyed event");
}

#[test]
fn overlay_is_click_through_and_toggles() {
    use windows::Win32::UI::WindowsAndMessaging::{
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
    };
    set_dpi_aware();
    let o = tesela_win32::overlay::Overlay::create();
    for bit in [WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_EX_NOACTIVATE] {
        assert!(o.ex_style() & bit.0 != 0);
    }
    assert!(!o.is_visible());
    o.show(&[Rect::new(10, 10, 300, 200)]);
    assert!(o.is_visible());
    o.hide();
    assert!(!o.is_visible());
}

#[test]
fn alt_is_not_held_during_tests() {
    // Smoke test of the single-key read; true while a human holds Alt, so only check it runs.
    let _ = tesela_win32::keys::alt_held();
}

#[test]
fn autostart_entry_can_be_added_and_removed() {
    use tesela_win32::autostart::{is_enabled, set};
    let name = "TeselaTestEntry";
    assert!(set(name, Some(r"C:\Temp\tesela-test.exe")));
    assert!(is_enabled(name));
    assert!(set(name, None));
    assert!(!is_enabled(name));
    assert!(set(name, None), "removing a missing entry is fine");
}
