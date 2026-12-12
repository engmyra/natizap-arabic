//! Colored labels the user puts on chats, kept on this computer in
//! `labels.conf` beside `chats.db`: one `label` line per label and one
//! `assign` line per chat carrying it. The phone's lists are not synced
//! here; these are natizap's own.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use natizap_protocol::ChatId;
use natizap_ui::theme::LABEL_COLORS;

/// One label: what it is called and which palette color its dot wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Label {
    pub(crate) name: String,
    /// A key of [`LABEL_COLORS`].
    pub(crate) color: &'static str,
}

/// Every label, and which chats carry each, by label name.
#[derive(Debug, Default)]
pub(crate) struct Labels {
    pub(crate) all: Vec<Label>,
    pub(crate) assigned: HashMap<ChatId, HashSet<String>>,
}

impl Labels {
    /// Reads `path`; a missing or unreadable file is no labels yet.
    pub(crate) fn load(path: &Path) -> Self {
        let mut labels = Self::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return labels;
        };
        for line in text.lines() {
            let mut parts = line.split('\t');
            match (parts.next(), parts.next(), parts.next()) {
                (Some("label"), Some(name), Some(color)) if !name.is_empty() => {
                    if !labels.all.iter().any(|label| label.name == name) {
                        labels.all.push(Label {
                            name: name.to_owned(),
                            color: color_key(color),
                        });
                    }
                }
                (Some("assign"), Some(chat), Some(name)) => {
                    labels
                        .assigned
                        .entry(ChatId::new(chat))
                        .or_default()
                        .insert(name.to_owned());
                }
                _ => {}
            }
        }
        // Assignments to labels that no longer exist mean nothing.
        let known: HashSet<&str> = labels.all.iter().map(|label| label.name.as_str()).collect();
        for names in labels.assigned.values_mut() {
            names.retain(|name| known.contains(name.as_str()));
        }
        labels.assigned.retain(|_, names| !names.is_empty());
        labels
    }

    /// Writes every label and assignment to `path`.
    pub(crate) fn save(&self, path: &Path) {
        let mut text = String::new();
        for label in &self.all {
            text.push_str(&format!("label\t{}\t{}\n", label.name, label.color));
        }
        let mut assigned: Vec<_> = self.assigned.iter().collect();
        assigned.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        for (chat, names) in assigned {
            let mut names: Vec<_> = names.iter().collect();
            names.sort();
            for name in names {
                text.push_str(&format!("assign\t{}\t{name}\n", chat.as_str()));
            }
        }
        if let Err(error) = std::fs::write(path, text) {
            tracing::warn!(%error, path = %path.display(), "could not keep the labels");
        }
    }

    /// Adds a label called `name` wearing `color`; `false` when the name
    /// is empty, holds a tab, or is taken already.
    pub(crate) fn add(&mut self, name: &str, color: &'static str) -> bool {
        let name = name.trim();
        if name.is_empty() || name.contains('\t') || self.all.iter().any(|label| label.name == name)
        {
            return false;
        }
        self.all.push(Label {
            name: name.to_owned(),
            color,
        });
        true
    }

    /// Removes the label called `name` and every assignment of it.
    pub(crate) fn remove(&mut self, name: &str) {
        self.all.retain(|label| label.name != name);
        for names in self.assigned.values_mut() {
            names.remove(name);
        }
        self.assigned.retain(|_, names| !names.is_empty());
    }

    /// Renames the label called `old` to `new`, wearing `color` from
    /// now on, and moves every assignment with it; `false` when `new`
    /// is empty, holds a tab, or another label has it already.
    pub(crate) fn rename(&mut self, old: &str, new: &str, color: &'static str) -> bool {
        let new = new.trim();
        if new.is_empty()
            || new.contains('\t')
            || (new != old && self.all.iter().any(|label| label.name == new))
        {
            return false;
        }
        let Some(label) = self.all.iter_mut().find(|label| label.name == old) else {
            return false;
        };
        label.name = new.to_owned();
        label.color = color;
        if new != old {
            for names in self.assigned.values_mut() {
                if names.remove(old) {
                    names.insert(new.to_owned());
                }
            }
        }
        true
    }

    /// Puts the label called `name` on `chat`.
    pub(crate) fn assign(&mut self, chat: &ChatId, name: &str) {
        self.assigned
            .entry(chat.clone())
            .or_default()
            .insert(name.to_owned());
    }

    /// Puts `name` on the chat `id` goes by, or takes it off every
    /// address it goes by: an assignment made under an old address
    /// (a phone number since replaced by a lid, say) still counts as
    /// carried, and taking the label off must clear that one too, or
    /// the tick would never go. Returns whether the chat carries it now.
    pub(crate) fn toggle(&mut self, addresses: &[ChatId], id: &ChatId, name: &str) -> bool {
        if self.carries(addresses, name) || self.carries(std::slice::from_ref(id), name) {
            for chat in addresses.iter().chain([id]) {
                if let Some(names) = self.assigned.get_mut(chat) {
                    names.remove(name);
                }
            }
            self.assigned.retain(|_, names| !names.is_empty());
            false
        } else {
            self.assign(id, name);
            true
        }
    }

    /// The labels the chat `id` goes by carries, under any of its
    /// `addresses`, in the order the labels were made.
    pub(crate) fn carried(&self, addresses: &[ChatId], id: &ChatId) -> Vec<&Label> {
        self.all
            .iter()
            .filter(|label| {
                self.carries(addresses, &label.name)
                    || self.carries(std::slice::from_ref(id), &label.name)
            })
            .collect()
    }

    /// Whether any of `addresses` carries the label called `name`.
    pub(crate) fn carries(&self, addresses: &[ChatId], name: &str) -> bool {
        addresses.iter().any(|chat| {
            self.assigned
                .get(chat)
                .is_some_and(|names| names.contains(name))
        })
    }
}

/// The palette key `color` names, or the first color for anything else.
fn color_key(color: &str) -> &'static str {
    LABEL_COLORS
        .iter()
        .find(|(key, _)| *key == color)
        .map_or(LABEL_COLORS[0].0, |(key, _)| key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: &str) -> ChatId {
        ChatId::new(id)
    }

    #[test]
    fn renaming_moves_every_assignment_and_refuses_a_taken_name() {
        let mut labels = Labels::default();
        assert!(labels.add("VIP", LABEL_COLORS[0].0));
        assert!(labels.add("Work", LABEL_COLORS[1].0));
        labels.assign(&chat("1@s.whatsapp.net"), "VIP");
        assert!(!labels.rename("VIP", "Work", LABEL_COLORS[2].0));
        assert!(!labels.rename("VIP", "  ", LABEL_COLORS[2].0));
        assert!(labels.rename("VIP", "Family", LABEL_COLORS[2].0));
        assert!(labels.carries(&[chat("1@s.whatsapp.net")], "Family"));
        assert!(!labels.carries(&[chat("1@s.whatsapp.net")], "VIP"));
        assert_eq!(labels.all[0].color, LABEL_COLORS[2].0);
        // Keeping the name while only the color changes is allowed.
        assert!(labels.rename("Family", "Family", LABEL_COLORS[3].0));
        assert_eq!(labels.all[0].color, LABEL_COLORS[3].0);
    }

    #[test]
    fn toggling_off_clears_an_assignment_under_an_old_address() {
        let mut labels = Labels::default();
        assert!(labels.add("VIP", LABEL_COLORS[0].0));
        let (old, id) = (chat("1@s.whatsapp.net"), chat("2@lid"));
        labels.assign(&old, "VIP");
        // Carried under the old address: the toggle takes it off there
        // instead of adding it again under the id.
        assert!(!labels.toggle(std::slice::from_ref(&old), &id, "VIP"));
        assert!(labels.carried(std::slice::from_ref(&old), &id).is_empty());
        // And putting it on files it under the id.
        assert!(labels.toggle(std::slice::from_ref(&old), &id, "VIP"));
        assert!(labels.carries(std::slice::from_ref(&id), "VIP"));
    }
}
