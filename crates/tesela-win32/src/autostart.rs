// SPDX-License-Identifier: GPL-3.0-only
//! Start-with-Windows via the current user's `Run` key (A-03). No services, no admin rights.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

fn open(write: bool) -> Option<HKEY> {
    let mut key = HKEY::default();
    let access = if write {
        KEY_WRITE | KEY_READ
    } else {
        KEY_READ
    };
    // SAFETY: valid out pointer; the key is closed by every caller.
    let r = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Run"),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            access,
            None,
            &mut key,
            None,
        )
    };
    (r == ERROR_SUCCESS).then_some(key)
}

/// Add (`Some(path)`) or remove (`None`) the Run entry called `name`. Returns success.
pub fn set(name: &str, exe: Option<&str>) -> bool {
    let Some(key) = open(true) else {
        return false;
    };
    let name = HSTRING::from(name);
    // SAFETY: `key` is open; buffers outlive the calls.
    unsafe {
        let r = match exe {
            Some(path) => {
                let quoted = format!("\"{path}\"");
                let data: Vec<u8> = quoted
                    .encode_utf16()
                    .chain(Some(0))
                    .flat_map(u16::to_le_bytes)
                    .collect();
                RegSetValueExW(key, &name, 0, REG_SZ, Some(&data))
            }
            None => {
                let r = RegDeleteValueW(key, &name);
                // Removing an entry that does not exist is fine.
                if r == ERROR_FILE_NOT_FOUND {
                    ERROR_SUCCESS
                } else {
                    r
                }
            }
        };
        let _ = RegCloseKey(key);
        r == ERROR_SUCCESS
    }
}

pub fn is_enabled(name: &str) -> bool {
    let mut key = HKEY::default();
    // SAFETY: valid out pointer; closed below. A read-only open never creates the key.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Run"),
            0,
            KEY_READ,
            &mut key,
        )
    };
    if opened != ERROR_SUCCESS {
        return false;
    }
    let name = HSTRING::from(name);
    // SAFETY: `key` is open; a size-only query with no data buffer.
    unsafe {
        let r = RegQueryValueExW(key, &name, None, None, None, None);
        let _ = RegCloseKey(key);
        r == ERROR_SUCCESS
    }
}
