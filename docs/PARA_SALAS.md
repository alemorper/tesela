# Guía de revisión para salas de póker / Review guide for poker rooms

Este documento es para los equipos de seguridad, *fair play* o cumplimiento de las salas que quieran
comprobar qué hace Tesela. Todo el código es público, así que cada afirmación de abajo se puede
verificar.

## 1. Qué es

Un gestor de ventanas: detecta las ventanas de las mesas y las coloca en huecos predefinidos. Equivale a
la función de *table manager / tiling* de otras herramientas, sin atajos, ni overlays, ni lectura de la
partida.

## 2. Qué hace con Windows (lista completa)

Todo el acceso al sistema está en `crates/tesela-win32/src/`. El resto del programa solo puede usar el
trait `WindowSystem` de `crates/tesela-core/src/window_system.rs`, que tiene cuatro métodos: listar
ventanas, listar monitores, leer el rectángulo de una ventana y mover ventanas. Un test falla si alguien
añade otro método.

| API de Windows | Para qué | Fichero |
|---|---|---|
| `EnumWindows`, `GetWindowTextW`, `GetClassNameW`, `GetWindowRect`, `DwmGetWindowAttribute` | Listar ventanas visibles y su posición | `lib.rs` |
| `GetWindowThreadProcessId`, `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`, `QueryFullProcessImageNameW` | Saber el **nombre del ejecutable** de cada ventana (no se lee su memoria) | `lib.rs` |
| `BeginDeferWindowPos`, `DeferWindowPos`, `EndDeferWindowPos`, `SetWindowPos` | Mover y redimensionar ventanas, con `SWP_NOACTIVATE` | `lib.rs` |
| `EnumDisplayMonitors`, `GetMonitorInfoW`, `GetDpiForMonitor` | Conocer los monitores | `lib.rs` |
| `SetWinEventHook` con `WINEVENT_OUTOFCONTEXT` | Enterarse de que una ventana se muestra, se cierra o se arrastra (**no** entra en el proceso de la sala) | `events.rs` |
| `GetAsyncKeyState(VK_MENU)` | Saber si Alt está pulsada al empezar un arrastre; solo esa tecla | `keys.rs` |
| `CreateToolhelp32Snapshot`, `Process32*W` | Detectar si hay una sala bloqueada abierta (GGPoker) para pausarse | `processes.rs` |
| Ventana propia transparente y que no recibe clics | Dibujar el contorno de los huecos **solo** mientras el usuario arrastra | `overlay.rs` |
| Registro `HKCU\...\Run` | Inicio con Windows, si el usuario lo activa | `autostart.rs` |

## 3. Qué no hace, y cómo comprobarlo

| Garantía | Comprobación |
|---|---|
| No captura pantalla ni lee píxeles | `tools/compliance-check.sh` falla si aparece `BitBlt`, `PrintWindow`, `GetPixel`, `GetDIBits`, etc. |
| No lee ni escribe memoria de otros procesos, no inyecta | El mismo script prohíbe `ReadProcessMemory`, `WriteProcessMemory`, `CreateRemoteThread`, `SetWindowsHookEx` y similares |
| No envía entrada a las mesas | Prohibidos `SendInput`, `PostMessage`, `SendMessage`, `keybd_event`, `mouse_event` |
| No lee más teclas | Cualquier lectura de teclado fuera de `keys.rs` hace fallar el script |
| No usa la red | `cargo deny` prohíbe bibliotecas HTTP; la interfaz tiene una CSP que solo permite recursos locales |
| No registra títulos | Los títulos solo se usan en memoria para clasificar ventanas |

Para verificar el binario publicado: compila desde el código de la etiqueta de la versión (instrucciones
en el `README.md`) y revisa el código de esa etiqueta. La huella SHA-256 de cada ejecutable publicado
figura en su release.

## 4. Versión publicada para revisión

| Dato | Valor |
|---|---|
| Versión | 0.1.0 (etiqueta git `v0.1.0`) |
| Release | https://github.com/alemorper/tesela/releases/tag/v0.1.0 |
| SHA-256 de `tesela-app.exe` | `2E6EEC7AC5FC2065CFFC4304958C970136A1490D967F405D1F71303BE744BC8C` |
| Archivo permanente | Zenodo, DOI [10.5281/zenodo.24722906](https://doi.org/10.5281/zenodo.24722906) |
| Software Heritage | `swh:1:snp:9e66dd64bdb6f5e5803aaee8ab3e426f78e0bf68` (01/12/2026) |

## 5. Estado de validación con salas

| Sala | Estado | Fecha | Notas |
|---|---|---|---|
| PokerStars | Consulta pendiente | | |
| Winamax | Consulta pendiente | | |
| 888poker | Consulta pendiente | | |
| GGPoker | No compatible | | Tesela se pausa si está abierto |

Mientras una sala no confirme por escrito que lo permite, este proyecto recomienda no usar Tesela en ella.

## 6. Contacto

Abre un *issue* en este repositorio o escribe al responsable indicado en su perfil de GitHub. Si una
sala necesita un cambio para aprobar la herramienta (por ejemplo, quitar la lectura de Alt), se
estudiará y se documentará aquí.

---

**English.** Tesela only enumerates top-level windows, reads their title, class, executable name and
position, and moves them with `DeferWindowPos`/`SetWindowPos`. It listens to window events with
out-of-context WinEvent hooks, reads the Alt key state only when a drag starts, and draws slot outlines
in its own click-through window while the user drags. It never captures the screen, reads or writes
process memory, injects code, sends input, uses the network or logs window titles; a CI script
(`tools/compliance-check.sh`) and `cargo deny` enforce this on every change. Build from the tagged source
to verify a released binary.
