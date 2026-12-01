# Tesela

Gestor de ventanas para mesas de póker online en Windows 10/11. Coloca y redimensiona las mesas en
huecos fijos sobre uno o varios monitores, y nada más.

- Mantén **Alt** y arrastra la ventana de una mesa hasta un hueco: se encaja y toma su tamaño.
- Layouts con nombre (filas × columnas por monitor), imán al soltar, intercambio o empuje si el hueco
  está ocupado, bloqueo de mesas y compactación al cerrar una.
- Varios monitores, con monitores excluidos y orden de relleno, y reubicación al conectar o desconectar
  pantallas.
- Icono en la bandeja del sistema, inicio con Windows opcional y una sola instancia.

## Lo que Tesela nunca hace

Tesela solo **lee metadatos de ventana** del sistema operativo (identificador, título, clase, nombre del
programa y posición) y **mueve ventanas** con `SetWindowPos`/`DeferWindowPos`. No:

- captura la pantalla, lee píxeles ni usa OCR;
- lee la memoria de otros procesos, inyecta código ni usa hooks dentro de otros procesos;
- lee historiales de manos ni ficheros de las salas;
- envía clics, teclas ni mensajes a las mesas, ni tiene atajos de juego;
- abre mesas ni elige dónde sentarse;
- muestra HUD, estadísticas ni nada encima de las mesas (solo el contorno de los huecos mientras arrastras);
- se conecta a Internet: no hay telemetría ni actualizaciones automáticas;
- registra títulos de ventana;
- funciona con GGPoker: si está abierto, Tesela se pausa.

Para registrar una mesa, Tesela consulta si la tecla Alt está pulsada en el momento en que empiezas a
arrastrar una ventana. Es la única tecla que lee, sin hooks de teclado ni registro de pulsaciones. El modo
automático por perfiles de sala no lee ninguna tecla.

Estas reglas se comprueban en cada cambio con [`tools/compliance-check.sh`](tools/compliance-check.sh) y
con `cargo deny` (sin bibliotecas de red). Las salas de póker que quieran revisar la herramienta tienen
una guía en [`docs/PARA_SALAS.md`](docs/PARA_SALAS.md).

> **Úsala solo en salas que la permitan.** Cada sala tiene sus propias normas sobre software de terceros.
> Consulta la tabla de estado de validación en [`docs/PARA_SALAS.md`](docs/PARA_SALAS.md) y, ante la duda,
> pregunta a la sala.

## Instalación

1. Descarga de [Releases](../../releases) el zip `Tesela-<versión>-windows-x64.zip` (incluye la
   licencia y los avisos de terceros) o el ejecutable suelto `tesela-app.exe`.
2. Comprueba su huella; debe coincidir con la publicada en la release:

   ```powershell
   Get-FileHash .\tesela-app.exe -Algorithm SHA256
   ```

3. Abre el ejecutable (si bajaste el zip, descomprímelo antes). Aparece en la bandeja del sistema,
   junto al reloj.

Versión 0.1.0: SHA-256 de `tesela-app.exe` `2E6EEC7AC5FC2065CFFC4304958C970136A1490D967F405D1F71303BE744BC8C`.
Archivada en Zenodo con DOI [10.5281/zenodo.24722906](https://doi.org/10.5281/zenodo.24722906).
 Windows puede mostrar un
aviso de SmartScreen mientras el ejecutable no tenga firma ni reputación: pulsa «Más información» →
«Ejecutar de todas formas», o compílalo tú desde el código.

## Compilar desde el código

Requisitos: Rust estable, Node.js 24 y Windows 10/11.

```powershell
npm --prefix ui ci
npm --prefix ui run build
cargo build --release -p tesela-app
# resultado: target\release\tesela-app.exe
```

Pruebas: `cargo test --workspace`, `npm --prefix ui test` y `bash tools/compliance-check.sh`.

## Estructura

| Carpeta | Contenido |
|---|---|
| `crates/tesela-core` | Lógica pura y testeable en cualquier sistema: rejillas, imán, asignación de mesas, perfiles de sala, configuración |
| `crates/tesela-win32` | Único código que habla con Windows: listar ventanas y monitores, eventos de movimiento, mover ventanas |
| `app` | Aplicación de bandeja (Tauri 2) |
| `ui` | Interfaz de configuración (React) |
| `tools/mock-tables` | Ventanas falsas para las pruebas automáticas; nunca se prueba contra salas reales |
| `docs/adr` | Decisiones de arquitectura, incluida la política de cumplimiento |

## Licencia

Tesela © 2026 Alejandro Moreno Pérez. Software libre bajo la
[GNU General Public License v3](LICENSE) (GPL-3.0-only); consulta [`COPYRIGHT`](COPYRIGHT). Se
distribuye sin ninguna garantía. Hay licencias comerciales disponibles bajo petición para quien no pueda
cumplir la GPL. Para contribuir, lee [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

**English summary.** Tesela is a Windows window manager for online poker tables: hold Alt and drag a
table window onto a slot to snap and resize it. It only reads OS window metadata and moves windows; it
never captures the screen, reads process memory, sends input to tables, uses the network or supports
GGPoker. Licensed under GPL-3.0-only. Poker rooms can review it using [`docs/PARA_SALAS.md`](docs/PARA_SALAS.md).
