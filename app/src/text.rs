// SPDX-License-Identifier: GPL-3.0-only
//! User-facing messages (Spanish). Pure so it is testable on any platform.

use tesela_core::engine::Notice;

pub fn notice_text(n: &Notice) -> Option<String> {
    Some(match n {
        Notice::NoSlot(_) => "Una mesa no tiene slot libre: aumenta la rejilla o cierra una mesa.".into(),
        Notice::NoMonitors => "El layout no selecciona ningún monitor conectado.".into(),
        Notice::Paused(room) => format!(
            "En pausa: {room} está abierto. Cierra Tesela antes de usar esa sala."
        ),
        Notice::Resumed => return None,
        Notice::ElevatedClient(_) => {
            "Una mesa se ejecuta como administrador y no se puede mover. Ejecuta Tesela como administrador."
                .into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tesela_core::model::WindowId;

    #[test]
    fn every_notice_is_spanish_or_silent() {
        assert!(notice_text(&Notice::Resumed).is_none());
        let t = notice_text(&Notice::Paused("ggpoker".into())).unwrap();
        assert!(t.contains("ggpoker") && t.contains("Cierra Tesela"));
        assert!(notice_text(&Notice::ElevatedClient(WindowId(1)))
            .unwrap()
            .contains("administrador"));
        assert!(notice_text(&Notice::NoSlot(WindowId(1))).is_some());
        assert!(notice_text(&Notice::NoMonitors).is_some());
    }
}
