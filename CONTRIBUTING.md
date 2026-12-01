# Cómo contribuir a Tesela

Gracias por tu interés. Antes de abrir un pull request:

## Licencia de las contribuciones

Tesela se publica bajo **GPL-3.0-only** y su titular ofrece también licencias comerciales (doble
licencia). Para poder seguir haciéndolo, toda contribución externa debe ir acompañada de un **acuerdo de
licencia de contribuidor (CLA)**: el contribuidor conserva la autoría y concede al titular de Tesela una
licencia perpetua, mundial, no exclusiva, gratuita e irrevocable para usar, modificar, sublicenciar y
distribuir su contribución bajo la GPL-3.0 **y bajo otras licencias**.

Sin ese acuerdo no se puede aceptar el cambio. El texto del CLA se facilita en el primer pull request.

## Reglas que no se negocian

Tesela solo lee metadatos de ventanas y las mueve. No se aceptará código que capture la pantalla, lea
memoria de otros procesos, envíe entrada a las mesas, se conecte a la red o dé soporte a GGPoker. Las
reglas completas están en `CLAUDE.md` y `docs/adr/0004-compliance-policy.md`, y el script
`tools/compliance-check.sh` debe pasar.

## Antes de enviar

- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
- `npm --prefix ui run lint`, `npm --prefix ui test`
- `bash tools/compliance-check.sh`
- Cada fichero nuevo empieza con la línea `SPDX-License-Identifier: GPL-3.0-only` en un comentario.
