# BACKLOG

Estados: `ready` (sin decisiones pendientes), `blocked`, `needs-decision`, `in-review`, `done`.
`win` = requiere Windows. Los criterios de aceptación son verificables por test.

## F1 — Núcleo geométrico

| id | tarea | aceptación | deps | win | estado |
|----|-------|-----------|------|-----|--------|
| C-01 | Rect: intersección, contiene, centro, distancia; serde | tests unitarios de geometría; roundtrip serde | - | no | done |
| C-02 | `dynamic_grid` rama rejilla (DESIGN §4.1) | N=1..16: sin solape, dentro del área, celdas máximas | C-01 | no | done |
| C-03 | proptest de invariantes de rejilla | sin solape, dentro de área, aspecto ±1 %, ≥ mínimo | C-02 | no | done |
| C-04 | Cascada con offset configurable | cuando no caben, rects desplazados y recortados al área | C-02 | no | done |
| C-05 | Slots manuales por rejilla filas×columnas | slots por monitor con ids estables y huecos | C-01 | no | done |
| C-06 | `snap`: slot más cercano en radio | fuera de radio → None; empate por prioridad | C-01 | no | done |
| C-07 | Slot ocupado: swap | intercambia; slot bloqueado intacto | C-06 | no | done |
| C-08 | Slot ocupado: push | cadena al siguiente libre; sin libre → rechazo | C-06 | no | done |

## F2 — Asignación, config y perfiles

| id | tarea | aceptación | deps | win | estado |
|----|-------|-----------|------|-----|--------|
| C-09 | Máquina de asignación: mesa nueva/cerrada | primer slot libre por prioridad; el cierre libera | C-05 | no | done |
| C-10 | Compactación activable | con compact las mesas suben; bloqueadas se quedan | C-09 | no | done |
| C-11 | Selección y orden de monitores | All/Only/Exclude y orden de relleno | C-09 | no | done |
| C-12 | Re-layout en `MonitorsChanged` | conserva orden y asignaciones válidas | C-09, C-11 | no | done |
| C-13 | `RoomProfile` y clasificación | regex → Table/Lobby/Other; proceso y clase; blocked | C-01 | no | done |
| C-14 | Config JSON versionado y migraciones | roundtrip; versión antigua migra; escritura atómica | C-05 | no | done |
| C-15 | Test de lista blanca del trait `WindowSystem` | falla si aparece un método fuera de la lista | - | no | done |
| C-16 | Registro manual Alt+arrastrar (ADR-0005): `Registrar` | Alt+drag de ventana desconocida → Register; arrastre normal se ignora | C-06 | no | done |
| R-01 | Perfiles embebidos con `TODO_REAL` | carga y valida esquema; `verified=false` | C-13 | no | done |
| R-04 | Perfil real PokerStars.es | test de clasificación con datos reales | B-01 | no | blocked |
| R-05 | Perfil real Winamax | ídem | B-01 | no | blocked |
| R-06 | Perfil real 888poker | ídem | B-01 | no | blocked |

## F3 — Adaptador Win32

| id | tarea | aceptación | deps | win | estado |
|----|-------|-----------|------|-----|--------|
| T-01 | mock-tables: N ventanas con título/clase/aspecto por sala | lanzar N crea N ventanas con la clase esperada | - | yes | done |
| W-01 | DPI Per-Monitor V2 y monitores con id estable | ids iguales entre ejecuciones | C-01 | yes | done |
| W-02 | EnumWindows y filtrado por perfil | detecta N mock-tables y las clasifica | C-13, T-01 | yes | done |
| W-03 | WinEvent hooks out-of-context → canal | llegan eventos show/destroy/movesize | W-02 | yes | done |
| W-04 | `move_windows` con DeferWindowPos y marco DWM | rect final = objetivo ±1 px en mock | W-02 | yes | done |
| W-05 | Verificación y reintentos (máx. 3), mesa rebelde | mock que reimpone tamaño → rebelde | W-04 | yes | done |
| W-06 | Cliente elevado: detección y aviso | acceso denegado → evento ElevatedClient | W-04 | yes | done |
| W-07 | Pausa por sala bloqueada | proceso bloqueado → Paused(Blocked); no mueve nada | W-02, C-13 | yes | done |
| W-08 | Overlay de contorno de slots al arrastrar | visible solo entre MOVESIZESTART y END | W-03 | yes | done |

## F4 — App y UI

| id | tarea | aceptación | deps | win | estado |
|----|-------|-----------|------|-----|--------|
| A-01 | Tauri 2 y bandeja (activar/pausar, perfil, salir) | menú funcional; deps justificadas en el PR | C-14 | yes | done |
| A-02 | Engine thread e IPC tipados | get/set layout responden; sin Win32 en la UI | A-01, W-04 | yes | done |
| A-04 | Cablear modo ManualAlt: Watcher + alt_held + Registrar → Engine (TableAppeared + DragEnd); sala bloqueada prevalece | un Alt+drag de una ventana de proceso bloqueado no se registra | A-02, C-16, W-03 | yes | done |
| A-03 | Arranque con Windows opcional | alterna la entrada Run del usuario | A-01 | yes | done |
| U-01 | Elegir dirección visual (frontend-design) | dos maquetas; decisión anotada en DESIGN §9 | - | no | done |
| U-02 | Editor de layouts sobre maqueta a escala | Playwright: crear rejilla 2×3 y guardar | U-01, A-02 | no | done |
| U-03 | Pantallas de magnetismo, monitores y perfiles | los cambios persisten tras reiniciar | U-02 | no | done |

## F5 — Calidad y seguridad

| id | tarea | aceptación | deps | win | estado |
|----|-------|-----------|------|-----|--------|
| Q-01 | CI verde Linux+Windows con E2E de mock-tables | pipeline completo pasa | W-04, T-01 | yes | done |
| Q-02 | cargo-deny, cargo-audit, pnpm audit en CI | fallan ante una dependencia vulnerable | Q-01 | no | done |
| Q-03 | Grep de cumplimiento reforzado | CI falla al introducir SendInput, BitBlt, etc. | - | no | done |
