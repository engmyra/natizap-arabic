//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Channels", "Canais"),
    (
        "Follow a channel: paste its link",
        "Seguir um canal: cole o link",
    ),
    (
        "That is not a channel link.",
        "Isso não é um link de canal.",
    ),
    (
        "No channel could be followed with that link.",
        "Não foi possível seguir um canal com esse link.",
    ),
    (
        "No channels yet. Paste a channel's link above to follow it.",
        "Nenhum canal ainda. Cole o link de um canal acima para segui-lo.",
    ),
    ("{count} followers", "{count} seguidores"),
    ("{count}K followers", "{count} mil seguidores"),
    ("{count}M followers", "{count} mi de seguidores"),
    ("This post was deleted", "Esta publicação foi apagada"),
    ("Edited", "Editada"),
    ("Mute updates", "Silenciar atualizações"),
    ("Unmute updates", "Ativar atualizações"),
    ("Unfollow", "Deixar de seguir"),
    ("Loading…", "Carregando…"),
    ("Download", "Baixar"),
    (
        "Download failed — tap to retry",
        "Falha ao baixar — toque para tentar de novo",
    ),
    ("pages", "páginas"),
    ("Save as…", "Salvar como…"),
    ("Open file", "Abrir arquivo"),
    ("Show in folder", "Mostrar na pasta"),
    (
        "Download files automatically: Default",
        "Baixar arquivos automaticamente: Padrão",
    ),
    (
        "Download files automatically: Always",
        "Baixar arquivos automaticamente: Sempre",
    ),
    (
        "Download files automatically: Never",
        "Baixar arquivos automaticamente: Nunca",
    ),
    (
        "Download channel media automatically",
        "Baixar mídia dos canais automaticamente",
    ),
    (
        "Off, channel photos, videos and documents download only when you press Download. A channel can be set to Always or Never from its media's right-click menu.",
        "Desligado, fotos, vídeos e documentos dos canais só baixam quando você toca em Baixar. Um canal pode ser definido como Sempre ou Nunca no menu de botão direito da mídia dele.",
    ),
    ("On", "Ligado"),
    ("Off", "Desligado"),
    ("Earlier posts", "Publicações anteriores"),
    (
        "Pick a channel to read it here",
        "Escolha um canal para ler aqui",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
