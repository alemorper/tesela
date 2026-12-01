# Tesela — memoria del proyecto

Gestor de ventanas para mesas de póker en Windows. Solo coloca y redimensiona ventanas de mesas en
slots magnéticos (layouts manuales o dinámicos, multi-monitor). Diseño completo: `docs/DESIGN.md`.

## Reglas de cumplimiento (prioridad máxima)

Solo se permite: leer metadatos de ventana del SO (HWND, título, clase, proceso, rect, monitor) y
llamar a `SetWindowPos` / `DeferWindowPos`. Prohibido siempre:
- capturas, píxeles, OCR · memoria de procesos, DLL injection, hooks in-context
- historiales de manos o ficheros de clientes · enviar entradas a mesas · hotkeys de juego
- abrir/sentarse/elegir mesas · HUD, stats u overlays sobre mesas (salvo contorno de slots al arrastrar)
- red de cualquier tipo · títulos de ventana en logs · soporte de GGPoker (sala bloqueada)
Si una tarea lo requiere: no la hagas, documenta en `docs/rejected-features.md` y sigue.

## Estructura

- `crates/tesela-core` — lógica pura, sin Windows. Debe compilar y pasar tests en Linux.
- `crates/tesela-win32` — implementación de `WindowSystem` con el crate `windows`.
- `app/` — Tauri 2 (bandeja, IPC, config). `ui/` — React + TS + Vite.
- `tools/mock-tables` — ventanas falsas para E2E. Nunca testear contra clientes reales.

## Decisiones de diseño

Registro de mesas: Alt+arrastrar (ADR-0005); solo se lee el estado de Alt, sin hooks de teclado.
Ver `docs/DESIGN.md` §0 (decisiones provisionales) y `docs/adr/`. El trait `WindowSystem` solo expone
`list_windows`, `list_monitors`, `window_rect` y `move_windows`; no ampliarlo sin ADR. Tauri se añade en A-01.

## Comandos

- Rust: `cargo fmt --all` · `cargo clippy --all-targets -- -D warnings` · `cargo test --workspace`
- Solo core (Linux/nube): `cargo test -p tesela-core`
- UI (npm, no pnpm): `npm --prefix ui run lint` · `npm --prefix ui test` · `npm --prefix ui run build`
- App: construir la UI (`npm --prefix ui run build`) y `cargo run -p tesela-app`
- Auditoría: `cargo deny check` · `cargo audit` · `npm --prefix ui audit`

## Forma de trabajar

- TDD: test en rojo antes de implementar. Invariantes del core con `proptest`.
- Una tarea del `BACKLOG.md` por rama; PR pequeño; nunca push ni merge a `main`.
- Nuevas dependencias: justificarlas en el PR (motivo, licencia, mantenimiento).
- Código y comentarios en inglés; documentación y mensajes al usuario en español.
- Al terminar una tarea: actualizar `PROGRESS.md`; si te bloqueas, `BLOCKERS.md`.
