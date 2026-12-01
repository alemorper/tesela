# ADR-0002: Modelo de eventos

Estado: aceptado.

**Decisión.** Los hooks `SetWinEventHook` con `WINEVENT_OUTOFCONTEXT` solo encolan `Event` en un canal
mpsc. Un único hilo engine posee el estado y es el único que llama a `move_windows`. Sin locks
compartidos. Reintentos acotados (3) con verificación a los 150 ms. Sin polling continuo: un barrido al
arrancar y otro tras `MonitorsChanged`.

**Consecuencias.** Determinismo y tests con un `WindowSystem` falso; un ciclo de cola de latencia.
