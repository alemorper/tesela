# Tesela — Diseño (Fase 0)

Gestor de ventanas para mesas de póker en Windows 10/11. Solo detecta ventanas y las coloca. Nada más.

## 0. Decisiones por defecto (preguntas bloqueantes)

La sesión se ejecutó sin interlocutor, así que cada pregunta de la Fase 0 se resolvió con la opción
recomendada. Todas son revisables; las tareas afectadas están marcadas en `BACKLOG.md`.

| # | Pregunta | Decisión provisional |
|---|----------|----------------------|
| Q1 | ¿Datos reales de perfiles de sala? | Marcadores `TODO_REAL` en JSON; tareas de perfiles reales `blocked` (B-01). |
| Q2 | ¿Aspecto y tamaño mínimo por sala? | PokerStars 1.33 (800×600), Winamax 1.6 (780×500), 888 1.33 (800×600). Provisional. |
| Q3 | ¿Marco/sombra de ventana al encajar? | Se compensa con `DwmGetWindowAttribute(EXTENDED_FRAME_BOUNDS)`. |
| Q4 | ¿Swap o empujar en slot ocupado? | Swap por defecto, configurable. |
| Q5 | ¿Idiomas de la UI? | Español; cadenas en fichero i18n. |
| Q6 | ¿Instalador y firma? | Fuera del MVP; binario portable. |
| Q7 | ¿Solape permitido? | Solo en cascada, cuando no caben sin solape. |
| Q8 | ¿Dirección visual? | Se decide en U-01 (ver §9); recomendación A. |

## 1. Arquitectura

```
tesela-core (puro)  <-- trait WindowSystem --  tesela-win32 (crate windows)
        ^                                              ^
        +------------------ app/ (Tauri 2) ------------+---- ui/ (React+TS) vía IPC
tools/mock-tables: ventanas Win32 falsas para E2E
```

- `tesela-core`: modelo, algoritmos, máquina de asignación. Sin I/O. Compila en Linux.
- `tesela-win32`: único crate con `unsafe`. Enumeración, eventos, `DeferWindowPos`, DPI, overlay.
- `app`: un hilo "engine" posee el estado, recibe `Event` por canal mpsc y emite movimientos.
- La UI nunca toca Win32; habla con `app` por comandos IPC tipados.

## 2. Cumplimiento

El trait `WindowSystem` expone solo `list_windows`, `list_monitors`, `window_rect` y `move_windows`. No hay método para
capturar, enviar entrada ni leer procesos más allá del nombre del ejecutable. Lo que no está en el trait
no se puede hacer desde el core. Ver ADR-0004.

## 3. Modelo de datos

```
Rect{x,y,w,h: i32}                       // px físicos, escritorio virtual
Monitor{id: MonitorId, work_area, dpi}   // id = hash del device path, nunca el índice
RoomProfile{id, process[], class[], title_rules[{regex, kind: Table|Lobby|Other}],
            aspect: f32, min_size{w,h}, blocked: bool, verified: bool}
Table{window: WindowId, room, slot: Option<SlotId>, locked: bool}
Slot{id, monitor: MonitorId, rect, priority}
Layout{name, kind: Manual|Dynamic, monitors: All|Only(id)|Exclude(ids), monitor_order[],
       slots[], max_tables, table_size: Px|PctWidth, fill_order, allow_overlap, compact}
Assignment: Map<WindowId, SlotId>
```

## 4. Algoritmos

### 4.1 Rejilla dinámica

```
fn dynamic_grid(area, n, aspect, min, gap, step) -> Vec<Rect>
  best = None
  for cols in 1..=n:
    rows   = ceil(n / cols)
    cell_w = (area.w - gap*(cols-1)) / cols
    cell_h = (area.h - gap*(rows-1)) / rows
    w = min(cell_w, floor(cell_h * aspect));  h = round(w / aspect)
    if w < min.w or h < min.h: continue
    if best is None or w*h > best.w*best.h: best = (cols, rows, w, h)
  if best: return place_centered(best)      // filas incompletas centradas
  else:    return cascade(area, n, min, step)   // rect_i = (x0+i*step, y0+i*step), recortado
```
Invariantes: sin solape en rama rejilla; todo dentro de `area`; |w/h − aspect|/aspect ≤ 1 %; w,h ≥ mín.

### 4.2 Snap al soltar

```
fn snap(drop, slots, radius) -> Option<SlotId>
  c = center(drop)
  slots.filter(|s| dist(c, center(s.rect)) <= radius)
       .min_by(distancia, luego prioridad)
```
Ocupado: `Swap` intercambia asignaciones; `Push` desplaza en cadena al siguiente libre por prioridad.
Una mesa `locked` nunca se desplaza ni intercambia.

### 4.3 Máquina de asignación

Eventos: `TableAppeared`, `TableClosed`, `MonitorsChanged`, `DragEnd(win, rect)`, `LayoutChanged`.
Mesa nueva → primer slot libre por prioridad (si no hay: sin asignar y aviso). Cerrada → libera el slot;
con `compact`, las siguientes suben un hueco salvo las bloqueadas. `MonitorsChanged` → recalcula slots
y reasigna conservando el orden previo.

## 5. Flujo de eventos Win32

1. Arranque: `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`; `EnumWindows`; filtrar con perfiles
   (proceso → clase → regex de título).
2. `SetWinEventHook(WINEVENT_OUTOFCONTEXT)` para `OBJECT_SHOW/DESTROY/NAMECHANGE` y
   `SYSTEM_MOVESIZESTART/END`. Los callbacks solo encolan `Event`.
3. Engine: aplica el evento, calcula `Vec<(WindowId, Rect)>` y llama a `move_windows`
   (`BeginDeferWindowPos`, `SWP_NOZORDER | SWP_NOACTIVATE`).
4. Verificación a los 150 ms: si el rect difiere, reintenta hasta 3 veces y marca la mesa como rebelde
   (no se vuelve a mover hasta nuevo evento del usuario).
5. Cliente elevado: acceso denegado en `SetWindowPos` → aviso; no se eleva automáticamente.
6. `WM_DISPLAYCHANGE` / `WM_DPICHANGED` → `MonitorsChanged`.
7. Sala bloqueada (GGPoker): si su proceso existe, el engine pasa a `Paused(Blocked)`, la UI avisa y no
   se enumeran ni mueven sus ventanas.

## 6. Overlay de slots

Una ventana `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST` por monitor, visible
solo entre `MOVESIZESTART` y `MOVESIZEEND`. Dibuja contornos de slots; nunca contenido sobre la mesa.

## 7. Configuración y perfiles

`%APPDATA%\Tesela\config.json` (ADR-0003): `{ version, active_layout, layouts[], magnet{radius,
on_occupied}, monitors{...}, autostart }`. Escritura atómica (tmp + rename) y migraciones por `version`.
Perfiles de sala embebidos, sobrescribibles en `%APPDATA%\Tesela\rooms\`:

```json
{ "id": "pokerstars_es", "process": ["PokerStars.exe"], "class": ["TODO_REAL"],
  "title_rules": [{"regex": "^Lobby", "kind": "Lobby"}, {"regex": ".+", "kind": "Table"}],
  "aspect": 1.333, "min_size": {"w": 800, "h": 600}, "blocked": false, "verified": false }
```

## 8. Estrategia de tests

- Core: unitarios + `proptest` (invariantes §4.1) + `WindowSystem` falso para la máquina de estados.
- Win32: integración `#[cfg(windows)]` contra `mock-tables`; nunca clientes reales.
- UI: Vitest + Playwright (editor de layouts con IPC simulado).
- E2E Windows: `mock-tables N` y comprobar rects finales con `GetWindowRect`.
- Cumplimiento: test de lista blanca del trait y `grep` en CI de símbolos prohibidos.

## 9. UI — dos direcciones (decidir en U-01 con `frontend-design`)

- **A. «Mesa de mosaico»**: oscuro cálido, acento verde fieltro, cifras monoespaciadas, la maqueta de
  monitores como protagonista.
- **B. «Instrumento»**: gris neutro, acento ámbar, alta densidad tipo panel de control, sans condensada.

Recomendación: A.

## 10. Riesgos

UIPI con clientes elevados; clientes que reimponen su tamaño; DPI mixto con escalado no entero; términos
de uso de cada sala; perfiles reales aún sin verificar.

## 11. Modo de detección (ADR-0005)

`Auto` clasifica ventanas con perfiles de sala; `ManualAlt` solo gestiona ventanas que el usuario arrastra
con Alt pulsado (`Registrar` en core, `keys::alt_held` en win32). Ambos pueden coexistir. Las salas
bloqueadas prevalecen sobre cualquier registro manual. El overlay de slots (W-08) es una única ventana
sobre el escritorio virtual, no una por monitor.

## 12. Decisiones de la fase 4

- **Dirección visual:** A («Mesa de mosaico»), elegida de forma autónoma (U-01).
- **UI con npm** (sin pnpm, no hay instalación global). Vitest + Testing Library cubren la maqueta
  (U-02/U-03); Playwright queda fuera por el peso de descargar navegadores.
- **Mesas maximizadas o minimizadas:** no se restauran (solo `SetWindowPos`/`DeferWindowPos` pueden tocar
  mesas, ADR-0004); se informan como fallo de movimiento.
- **Capabilities de Tauri vacías:** la UI solo usa comandos propios (`get_state`, `set_*`).
