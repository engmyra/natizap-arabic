//! When each sender in a chat last wrote, from the history kept on
//! this computer: what a group's inactive-members list reads. Only
//! what was synced or received here counts; a member who wrote before
//! this computer linked, or in history never loaded, looks silent.

use std::collections::HashMap;

use natizap_protocol::ChatId;
use rusqlite::params_from_iter;

use super::MessageStore;

impl MessageStore {
    /// The newest message each sender sent in `chats`, in Unix
    /// seconds, by every address they wrote under: their address in
    /// the group and their phone-number address when known.
    pub(crate) fn last_active(&self, chats: &[ChatId]) -> rusqlite::Result<HashMap<ChatId, i64>> {
        let placeholders = vec!["?"; chats.len()].join(", ");
        let mut statement = self.connection.prepare(&format!(
            "SELECT sender, sender_phone, MAX(sent_at) FROM messages
             WHERE chat IN ({placeholders}) AND from_me = 0 AND sender IS NOT NULL
             GROUP BY sender, sender_phone"
        ))?;
        let rows =
            statement.query_map(params_from_iter(chats.iter().map(ChatId::as_str)), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })?;
        let mut latest: HashMap<ChatId, i64> = HashMap::new();
        for row in rows {
            let (sender, phone, at) = row?;
            for address in std::iter::once(sender).chain(phone) {
                let known = latest.entry(ChatId::new(&address)).or_insert(at);
                *known = (*known).max(at);
            }
        }
        Ok(latest)
    }
}
