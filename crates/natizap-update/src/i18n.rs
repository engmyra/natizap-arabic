//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    (
        "YAYAChats {version} is ready",
        "YAYAChats {version} está pronto",
    ),
    ("Restart", "Reiniciar"),
    ("Installing the update…", "Instalando a atualização…"),
    (
        "YAYAChats {version} is out",
        "YAYAChats {version} disponível",
    ),
    ("Download", "Baixar"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
