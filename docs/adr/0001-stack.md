# ADR-0001: Stack

Estado: aceptado.

**Contexto.** App de bandeja para Windows con lógica de layout testeable y un editor visual rico.

**Decisión.** Cargo workspace: `tesela-core` puro (testeable en Linux), `tesela-win32` con el crate
`windows`, `app` en Tauri 2, UI en React + TypeScript + Vite, `mock-tables` en Rust puro Win32.

**Consecuencias.** Núcleo portable y rápido de testear. Tauri añade WebView2 y dependencias; se
incorpora en A-01, no en el scaffold. Alternativa descartada: egui (editor visual más costoso de pulir).
