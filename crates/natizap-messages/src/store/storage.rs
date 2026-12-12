//! The attachments the store records on disk, for the storage page:
//! just what it needs, not whole messages with their previews.

use std::collections::HashSet;
use std::path::PathBuf;

use natizap_protocol::{ChatId, ContentKind};

use rusqlite::params_from_iter;

use super::MessageStore;
use crate::message::Message;

/// One message's downloaded attachment, as recorded.
#[derive(Debug, Clone)]
pub(crate) struct RecordedMedia {
    pub(crate) chat: ChatId,
    pub(crate) id: String,
    pub(crate) kind: ContentKind,
    pub(crate) sent_at: i64,
    pub(crate) file: PathBuf,
    pub(crate) poster: Option<PathBuf>,
    pub(crate) view_once: bool,
}

impl MessageStore {
    /// Every message whose attachment was downloaded, where it went.
    pub(crate) fn stored_media(&self) -> rusqlite::Result<Vec<RecordedMedia>> {
        self.connection
            .prepare(
                "SELECT chat, id, kind, sent_at, media_file, media_poster, view_once \
                 FROM messages WHERE media_file IS NOT NULL",
            )?
            .query_map([], |row| {
                let kind: String = row.get(2)?;
                Ok(RecordedMedia {
                    chat: ChatId::new(&row.get::<_, String>(0)?),
                    id: row.get(1)?,
                    kind: ContentKind::from_label(&kind).unwrap_or(ContentKind::Document),
                    sent_at: row.get(3)?,
                    file: PathBuf::from(row.get::<_, String>(4)?),
                    poster: row.get::<_, Option<String>>(5)?.map(PathBuf::from),
                    view_once: row.get::<_, Option<i64>>(6)?.is_some(),
                })
            })?
            .collect()
    }

    /// Which of `messages` had their attachment deleted on the
    /// storage page: those do not download again on their own.
    pub(crate) fn forgotten_ids(&self, messages: &[Message]) -> rusqlite::Result<HashSet<String>> {
        if messages.is_empty() {
            return Ok(HashSet::new());
        }
        let placeholders = vec!["?"; messages.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT id FROM messages \
             WHERE media_forgotten IS NOT NULL AND id IN ({placeholders})"
        ))?;
        let ids = statement
            .query_map(
                params_from_iter(messages.iter().map(|message| message.id.as_str())),
                |row| row.get::<_, String>(0),
            )?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(ids)
    }
}
