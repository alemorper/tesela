# Plan de mejoras de Tesela

Ordenadas por valor para el jugador y riesgo de cumplimiento. Cada una indica esfuerzo (S/M/L) y qué
reglas de `CLAUDE.md` hay que vigilar. Nada de esto está en `BACKLOG.md`; si apruebas alguna, se añade
allí como tarea con criterios de aceptación.

## Prioridad alta (usabilidad diaria)

| # | Mejora | Esfuerzo | Notas |
|---|---|---|---|
| 1 | **Slots libres en el editor visual** (arrastrar y redimensionar huecos sobre la maqueta de monitores, además de la rejilla) | M | Edita `Layout` con una lista de slots; la UI ya tiene la maqueta a escala |
| 2 | **Varios layouts con nombre y cambio rápido desde la bandeja** (p. ej. "4 mesas", "8 mesas") | S | La config ya admite varios layouts; falta la UI y el menú |
| 3 | **Rejilla dinámica en el motor** (modo que calcula la mejor rejilla para N mesas según el aspecto de la sala) | M | El algoritmo y sus tests ya existen (`dynamic_grid`); falta integrarlo en `Engine` |
| 4 | **Aspecto y tamaño mínimo por sala dentro del layout** | M | Usa los perfiles de sala (aspect/min_size) en el cálculo |
| 5 | **Desregistrar una mesa** (Alt + soltar fuera de los slots, o botón en la UI) | S | Hoy una mesa registrada solo se olvida al cerrarse |
| 6 | **Persistir el mapa mesa→slot entre reinicios de Tesela** (por clase+título hash, no por HWND) | M | Cuidado: no registrar títulos en logs |

## Prioridad media

| # | Mejora | Esfuerzo | Notas |
|---|---|---|---|
| 7 | Atajo global para pausar/reanudar | S | **Riesgo de cumplimiento:** `RegisterHotKey` está prohibido por el script de cumplimiento (hotkeys). Mantener solo menú de bandeja salvo decisión expresa |
| 8 | Resaltar el slot de destino durante el arrastre (el más cercano) | S | Solo contorno propio; no sobre contenido de mesa |
| 9 | Aviso en pantalla (toast) cuando una mesa no cabe o hay cliente elevado | S | Las notificaciones ya existen en el motor |
| 10 | Mover mesas entre monitores con un gesto (Alt + arrastrar al monitor) | S | Reutiliza snap |
| 11 | Soporte de cliente elevado: pedir elevar Tesela con un manifiesto opcional | M | UIPI; explicar al usuario antes de pedir permisos |
| 12 | Instalador MSI/MSIX y actualización manual con aviso | M | **Sin red en el MVP**: la actualización sería descarga manual |
| 13 | Interfaz en inglés y francés (cadenas ya separadas) | S | Útil para Winamax |

## Prioridad baja / calidad

| # | Mejora | Esfuerzo |
|---|---|---|
| 14 | Playwright para la UI en el CI | S |
| 15 | Fuzzing de `config` y `room::compile` (regex de perfiles de usuario) | S |
| 16 | Pruebas con DPI mixto y escalado no entero (laptop + monitor externo) | M |
| 17 | Re-comprobar el HWND (clase y proceso) antes de mover, por reutilización de manejadores | S |
| 18 | Tests de rendimiento: 24 mesas en 3 monitores, tiempo de reposicionado | S |
| 19 | Telemetría local opcional (solo ficheros, sin red) para depurar fallos | S |

## Lo que NO se hará (compliance)

Auto-foco por acción requerida, hotkeys de juego, bet sizing, HUD, OCR, captura, apertura de mesas y
cualquier red. Ver `docs/rejected-features.md`.

## Orden recomendado

1. Validación con las salas (`docs/VALIDACION_SALAS.md`) y firma del binario: son el cuello de botella
   real y condicionan las demás decisiones (p. ej. si una sala exige quitar la lectura de Alt).
2. Mejoras 2, 5 y 1 (el uso diario mejora mucho con layouts guardados y editor libre).
3. Mejoras 3 y 4 (rejilla dinámica con aspecto por sala).
4. Resto según feedback tras una semana de uso real.
