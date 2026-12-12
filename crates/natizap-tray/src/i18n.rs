//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Open natizap", "Abrir o natizap"),
    ("Quit natizap", "Sair do natizap"),
    (
        "Keep running after close (near the clock)",
        "Continuar rodando ao fechar (perto do relógio)",
    ),
    (
        "Closing the window leaves natizap in the tray, connected and notifying. Off, closing quits natizap.",
        "Fechar a janela deixa o natizap na bandeja, conectado e notificando. Desligado, fechar encerra o natizap.",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
