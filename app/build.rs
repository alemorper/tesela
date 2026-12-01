// SPDX-License-Identifier: GPL-3.0-only
fn main() {
    #[cfg(windows)]
    tauri_build::build();
}
