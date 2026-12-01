// SPDX-License-Identifier: GPL-3.0-only
//! Modifier-key state for the Alt+drag registration gesture (ADR-0005).
//!
//! Reads the state of exactly one key (Alt) at the moment the user starts dragging a
//! window. No keyboard hook, no key logging, no synthetic input.

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};

/// True while the user holds Alt (either side).
pub fn alt_held() -> bool {
    // SAFETY: stateless query; high bit set means the key is down.
    unsafe { GetAsyncKeyState(i32::from(VK_MENU.0)) < 0 }
}
