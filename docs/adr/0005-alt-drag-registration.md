# ADR-0005: Registro manual de mesas con Alt + arrastrar

Estado: aceptado (propuesta del usuario, 2026-11-29).

**Contexto.** Identificar mesas por proceso, clase y título depende de perfiles de sala que aún no están
verificados (B-01) y puede fallar con cambios de cliente.

**Decisión.** Añadir un modo de detección `ManualAlt`: una ventana solo pasa a ser mesa cuando el usuario
la arrastra con Alt pulsado. Al soltar, se registra y se encaja en el slot más cercano (snap) con el
tamaño del slot. Es complementario al modo automático por perfiles, no lo sustituye. El registro dura lo
que la ventana (se olvida en `Destroyed`).

**Cumplimiento.** Se lee el estado de una sola tecla (Alt, `GetAsyncKeyState(VK_MENU)`) en el instante en
que empieza un arrastre iniciado por el usuario. No hay hook de teclado, ni registro de pulsaciones, ni
entrada sintética. Los perfiles de sala siguen necesarios solo para aspecto, tamaño mínimo y salas
bloqueadas (GGPoker no se registra aunque se arrastre con Alt: la pausa por sala bloqueada prevalece).

**Consecuencias.** Se elimina la dependencia de títulos para decidir qué es una mesa; el usuario controla
el alcance. La función de lectura de Alt vive solo en `tesela-win32/src/keys.rs`.
