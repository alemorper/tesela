# ADR-0004: Política de cumplimiento

Estado: aceptado, no negociable.

**Decisión.** La superficie del sistema operativo se limita al trait `WindowSystem` (listar ventanas,
listar monitores, mover ventanas). Prohibido: capturas, píxeles, OCR, memoria de procesos, inyección,
hooks in-context, ficheros o historiales de clientes, entrada sintética, HUD u overlays sobre mesas
(salvo el contorno de slots al arrastrar), red, títulos de ventana en logs y soporte de GGPoker.

**Aplicación.** (1) Test de lista blanca del trait. (2) `grep` de símbolos prohibidos en CI.
(3) Revisión explícita en cada PR. (4) `docs/rejected-features.md` para lo descartado.

**Consecuencias.** Algunas comodidades (p. ej. auto-foco) no existirán por diseño.
