# ADR-0003: Persistencia

Estado: aceptado.

**Decisión.** JSON versionado en `%APPDATA%\Tesela\config.json`, escritura atómica (tmp + rename) y
migraciones por el campo `version`. Perfiles de sala embebidos con override en
`%APPDATA%\Tesela\rooms\`. Sin base de datos. Los logs guardan hash del título y sala, nunca el título.

**Consecuencias.** Configuración legible y editable; sin dependencias pesadas.
