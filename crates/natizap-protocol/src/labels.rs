//! Chat labels (the phone's lists) in WhatsApp's app state.
//!
//! whatsapp-rust carries both directions: `label_edit` and `label_jid`
//! mutations in the `regular` collection arrive as `LabelEditUpdate` and
//! `LabelAssociationUpdate` events, and its `Client::labels` sends the
//! same mutations back. Its `create_label` cannot say what kind of list
//! a label is, though, so an edit goes through `send_app_state_action`
//! directly, as favorite stickers do, keeping the kind, order and
//! predefined id the phone gave the label (a new one is a custom list).

use gpui::{App, Task};
use whatsapp_rust::wacore::appstate::schemas;
use whatsapp_rust::waproto::whatsapp as wa;

use crate::actions::{jid, now_ms};
use crate::{ActionError, ChatId, Protocol};

/// A label as the phone keeps it: its id there, its name, and the
/// WhatsApp color index its dot wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneLabel {
    /// The label's id on the phone (the app state index key).
    pub id: String,
    /// What the label is called.
    pub name: String,
    /// WhatsApp's color index for the label.
    pub color: i32,
    /// Which kind of list it is (`LabelEditAction.ListType` as a
    /// number: 5 is a custom list); `None` leaves the kind unsaid.
    pub kind: Option<i32>,
    /// Where it sits among the phone's lists, when known.
    pub order: Option<i32>,
    /// The predefined id the phone gave it, when it has one.
    pub predefined: Option<i32>,
}

impl Protocol {
    /// Creates or updates `label` on all of this account's devices.
    pub fn set_phone_label(&self, label: PhoneLabel, cx: &App) -> Task<Result<(), ActionError>> {
        self.connection.run(cx, move |client| async move {
            let value = {
                let mut proto = wa::SyncActionValue::default();
                proto.label_edit_action = {
                    let mut proto = wa::sync_action_value::LabelEditAction::default();
                    proto.name = Some(label.name);
                    proto.color = Some(label.color);
                    proto.predefined_id = label.predefined;
                    proto.deleted = Some(false);
                    proto.order_index = label.order;
                    proto.is_active = Some(true);
                    proto.r#type = label.kind.and_then(list_type);
                    proto
                }
                .into();
                proto.timestamp = Some(now_ms());
                proto
            };
            client
                .send_app_state_action(&schemas::LABEL_EDIT, &[&label.id], &value)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }

    /// Deletes the label with `id` on all of this account's devices.
    /// Chats keep their association rows on the phone; it prunes them.
    pub fn delete_phone_label(&self, id: String, cx: &App) -> Task<Result<(), ActionError>> {
        self.connection.run(cx, move |client| async move {
            client
                .labels()
                .delete_label(&id)
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }

    /// Puts the label with `id` on `chat` (`true`), or takes it off,
    /// on all of this account's devices.
    pub fn set_phone_chat_label(
        &self,
        id: String,
        chat: &ChatId,
        labeled: bool,
        cx: &App,
    ) -> Task<Result<(), ActionError>> {
        let chat = match jid(chat) {
            Ok(chat) => chat,
            Err(error) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            let labels = client.labels();
            let result = if labeled {
                labels.add_chat_label(&id, &chat).await
            } else {
                labels.remove_chat_label(&id, &chat).await
            };
            result.map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }
}

/// The list kind `kind` numbers, or `None` for a kind this build does
/// not know, which is then left unsaid rather than guessed.
fn list_type(kind: i32) -> Option<wa::sync_action_value::label_edit_action::ListType> {
    use wa::sync_action_value::label_edit_action::ListType;
    Some(match kind {
        0 => ListType::NONE,
        1 => ListType::UNREAD,
        2 => ListType::GROUPS,
        3 => ListType::FAVORITES,
        4 => ListType::PREDEFINED,
        5 => ListType::CUSTOM,
        6 => ListType::COMMUNITY,
        7 => ListType::SERVER_ASSIGNED,
        8 => ListType::DRAFTED,
        9 => ListType::AI_HANDOFF,
        10 => ListType::CHANNELS,
        11 => ListType::AI_RESPONDING,
        12 => ListType::ARCHIVED,
        13 => ListType::LOCKED,
        14 => ListType::INVITES,
        _ => return None,
    })
}
