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

    /// Puts `name` on `chat`, or takes it off; returns whether the chat
    /// carries it now.
    pub(crate) fn toggle(&mut self, chat: &ChatId, name: &str) -> bool {
        let names = self.assigned.entry(chat.clone()).or_default();
        if names.remove(name) {
            if names.is_empty() {
                self.assigned.remove(chat);
            }
            false
        } else {
            names.insert(name.to_owned());
            true
        }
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
