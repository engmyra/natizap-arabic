//! Where downloads live: in a folder the user chose, one folder per
//! chat, so their files can be found by who sent them and outlive
//! natizap's own data; or, with none chosen, in natizap's media folder.
//! The chosen folder is the primary place, not a copy: the app reads,
//! plays and opens the file from there. What is already in natizap's
//! media folder stays there and keeps being found.

use std::path::{Path, PathBuf};

use gpui::Context;
use natizap_protocol::{ChatId, ContentKind};

use super::MessageLog;
use crate::export::file_name;
use crate::media::Fetch;

impl MessageLog {
    /// The folder downloads go into, if the user chose one.
    pub(crate) fn download_folder(&self) -> Option<&Path> {
        self.prefs.media_copies.as_deref()
    }

    /// Sends every download from now on into `folder`, or back to
    /// natizap's media folder with `None`, and keeps the choice. The
    /// setting keeps its old key, so a folder chosen when it only held
    /// copies is now where downloads live.
    pub(crate) fn set_download_folder(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        self.prefs.media_copies = folder;
        self.keep_prefs(cx);
    }

    /// Where `fetch`'s file goes when it downloads: the chosen folder's
    /// folder for its chat, under its own name (the next free name when
    /// one is taken, never replacing a file), or natizap's media folder.
    /// Stickers are not files to keep, and what opens only once must
    /// not be kept: both stay in the media folder.
    pub(super) fn download_target(&self, fetch: &Fetch) -> PathBuf {
        let Some(folder) = self.chat_folder(fetch) else {
            return fetch.path_in(&self.media_dir);
        };
        free_name(&folder, &fetch.save_name())
    }

    /// `fetch`'s file in the chosen folder, once it downloaded there.
    /// A document's own name can belong to another document, so only
    /// names carrying their message (photos, videos, voice notes) are
    /// trusted here; a document is found by the path recorded when it
    /// downloaded.
    pub(super) fn in_download_folder(&self, fetch: &Fetch) -> Option<PathBuf> {
        if fetch.kind == ContentKind::Document {
            return None;
        }
        let folder = self.chat_folder(fetch)?;
        Some(folder.join(fetch.save_name())).filter(|path| path.exists())
    }

    /// The chosen folder's folder for `fetch`'s chat.
    fn chat_folder(&self, fetch: &Fetch) -> Option<PathBuf> {
        if fetch.kind == ContentKind::Sticker || fetch.view_once {
            return None;
        }
        let folder = self.prefs.media_copies.as_ref()?;
        Some(folder.join(file_name(&self.chat_title(&fetch.origin.chat))))
    }

    /// What `chat` is called: its title when it is on screen, else what
    /// the person is called, else its number.
    fn chat_title(&self, chat: &ChatId) -> String {
        if let Some(open) = self
            .threads
            .values()
            .map(|thread| &thread.open)
            .find(|open| open.addresses.contains(chat))
        {
            return open.title.to_string();
        }
        self.names
            .get(chat)
            .and_then(|name| name.saved.clone().or_else(|| name.chosen.clone()))
            .or_else(|| chat.phone_number().map(|number| format!("+{number}")))
            .unwrap_or_else(|| chat.as_str().to_owned())
    }
}

/// `folder`/`name`, or the next free name beside it: a file already
/// there is never replaced.
fn free_name(folder: &Path, name: &str) -> PathBuf {
    let wanted = Path::new(name);
    let stem = wanted.file_stem().map_or_else(
        || name.to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let extension = wanted
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()));
    let mut target = folder.join(name);
    let mut copy = 1;
    while target.exists() {
        copy += 1;
        target = folder.join(format!(
            "{stem} ({copy}){}",
            extension.as_deref().unwrap_or_default()
        ));
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_next_free_name_without_replacing_a_file() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("natizap-folder-{}", std::process::id()));
        let chat = root.join(file_name("Ana / work: \"plans\""));
        std::fs::create_dir_all(&chat)?;

        let first = free_name(&chat, "plan.pdf");
        std::fs::write(&first, b"first")?;
        let second = free_name(&chat, "plan.pdf");

        assert_eq!(chat.file_name(), Some("Ana _ work_ _plans_".as_ref()));
        assert_eq!(first.file_name(), Some("plan.pdf".as_ref()));
        assert_eq!(second.file_name(), Some("plan (2).pdf".as_ref()));
        assert_eq!(std::fs::read(&first)?, b"first");
        std::fs::remove_dir_all(&root)
    }
}
