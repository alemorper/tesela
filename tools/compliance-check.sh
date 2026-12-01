#!/usr/bin/env bash
# Fails when source code uses an API that ADR-0004 / CLAUDE.md forbid. Run from the repo root.
set -u
fail=0
scan() { # label, regex, extra grep args...
  local label=$1 re=$2; shift 2
  if grep -rEn "$re" crates app tools --include=*.rs --include=Cargo.toml "$@" ; then
    echo "COMPLIANCE VIOLATION: $label"; fail=1
  fi
}
# Network, screen capture, process memory, synthetic input, keyboard/mouse hooks, in-context hooks.
scan "network crates" '\b(reqwest|hyper|ureq|isahc|surf|tungstenite|std::net::(TcpStream|UdpSocket))\b'
scan "screen capture / pixels" '\b(BitBlt|StretchBlt|PrintWindow|GetPixel|GetDIBits|CopyFromScreen|Direct3D11CaptureFramePool)\b'
scan "process memory / injection" '\b(ReadProcessMemory|WriteProcessMemory|VirtualAllocEx|CreateRemoteThread|LoadLibrary[AW]?|SetWindowsHookEx[AW]?)\b'
scan "synthetic input" '\b(SendInput|keybd_event|mouse_event|SendMessage[AW]?|PostMessage[AW]?|SendNotifyMessage)\b'
scan "in-context WinEvent hooks" 'WINEVENT_INCONTEXT'
# The single allowed key read lives in keys.rs only.
if grep -rEn '\b(GetAsyncKeyState|GetKeyState|GetKeyboardState|RegisterHotKey)\b' crates app tools --include=*.rs | grep -v 'crates/tesela-win32/src/keys.rs'; then
  echo "COMPLIANCE VIOLATION: key state read outside keys.rs"; fail=1
fi
exit $fail
