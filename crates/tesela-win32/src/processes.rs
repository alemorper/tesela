// SPDX-License-Identifier: GPL-3.0-only
//! Running process names (metadata only), used to detect blocked rooms (W-07).

use std::mem::size_of;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

/// Executable names (e.g. `GGnet.exe`) of every running process.
pub fn running_processes() -> Vec<String> {
    let mut out = Vec::new();
    // SAFETY: snapshot handle is closed below; `entry.dwSize` is set as the API requires.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap, &mut entry).is_ok();
        while ok {
            let len = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            out.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
            ok = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Try to become the only Tesela instance (named mutex held for the process lifetime).
/// Returns false when another instance already runs.
pub fn single_instance(name: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    // SAFETY: the handle is intentionally leaked so the mutex lives as long as the process.
    unsafe {
        match CreateMutexW(None, false, &HSTRING::from(name)) {
            // The returned HANDLE is Copy and never closed: the mutex lives as long as the process.
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_own_process() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_string_lossy().to_lowercase();
        assert!(running_processes().iter().any(|p| p.to_lowercase() == name));
    }
}
