//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Immediately", "Imediatamente"),
    ("After 1 minute", "Depois de 1 minuto"),
    ("After 15 minutes", "Depois de 15 minutos"),
    ("After 1 hour", "Depois de 1 hora"),
    ("Password", "Senha"),
    ("YAYAChats is locked", "O YAYAChats está bloqueado"),
    (
        "Type your password to open your chats.",
        "Digite sua senha para abrir suas conversas.",
    ),
    ("Locked chats", "Conversas trancadas"),
    (
        "Type your password to see your locked chats.",
        "Digite sua senha para ver suas conversas trancadas.",
    ),
    ("Unlock", "Desbloquear"),
    ("Open", "Abrir"),
    ("Wrong password. Try again.", "Senha errada. Tente de novo."),
    ("Current password", "Senha atual"),
    ("New password", "Nova senha"),
    ("Repeat it", "Repita a senha"),
    ("Use at least 4 characters.", "Use pelo menos 4 caracteres."),
    ("The passwords do not match.", "As senhas não são iguais."),
    ("Wrong current password.", "A senha atual está errada."),
    ("Turn off", "Desativar"),
    ("Save", "Salvar"),
    (
        "Lock when YAYAChats is in the background",
        "Bloquear quando o YAYAChats estiver em segundo plano",
    ),
    (
        "Asked when YAYAChats opens, and to see locked chats.",
        "Pedida quando o YAYAChats abre e para ver as conversas trancadas.",
    ),
    ("Change password", "Mudar senha"),
    ("App lock", "Bloqueio do app"),
    (
        "Lock YAYAChats with a password",
        "Bloquear o YAYAChats com uma senha",
    ),
    (
        "Keeps others using this computer out of your chats. It does not encrypt them.",
        "Impede que outras pessoas neste computador vejam suas conversas. Não as criptografa.",
    ),
    ("Lock YAYAChats", "Bloquear o YAYAChats"),
    ("Privacy blur", "Desfoque de privacidade"),
    (
        "Blur chats until you hover them",
        "Desfocar conversas até passar o mouse",
    ),
    (
        "Names, previews and messages hide behind soft bars and return while the pointer rests on them. Ctrl+Shift+H blurs everything at once, and again to show it.",
        "Nomes, prévias e mensagens se escondem atrás de barras suaves e voltam enquanto o ponteiro está sobre elas. Ctrl+Shift+H desfoca tudo de uma vez, e de novo para mostrar.",
    ),
    ("No blur", "Sem desfoque"),
    ("Names only", "Só nomes"),
    ("Names and previews", "Nomes e prévias"),
    ("Names, previews and messages", "Nomes, prévias e mensagens"),
    (
        "Blur chats; hang up in a call",
        "Desfocar conversas; desligar em chamada",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
