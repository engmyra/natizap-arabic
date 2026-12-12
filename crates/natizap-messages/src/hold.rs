//! The app-wide hold on automatic downloads in archived chats: while it
//! is on, an archived chat that follows the account setting keeps its
//! files until the reader opens one and asks for it.

use std::path::PathBuf;

use gpui::Context;

/// The hold, kept in `autodownload.conf` in natizap's data folder, for
/// every account alike.
pub struct ArchivedHold {
    on: bool,
    path: PathBuf,
}

impl std::fmt::Debug for ArchivedHold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchivedHold")
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

impl ArchivedHold {
    /// Reads the hold kept at `path`; off, as it starts, when none is
    /// kept there.
    pub fn new(path: PathBuf) -> Self {
        let on = std::fs::read_to_string(&path)
            .map(|text| text.lines().any(|line| line.trim() == "archived_hold=on"))
            .unwrap_or(false);
        Self { on, path }
    }

    /// Whether archived chats are held from downloading on their own.
    #[must_use]
    pub fn on(&self) -> bool {
        self.on
    }

    /// Turns the hold on or off, and keeps the choice.
    pub fn set(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.on == on {
            return;
        }
        self.on = on;
        let text = if on {
            "archived_hold=on\n"
        } else {
            "archived_hold=off\n"
        };
        if let Err(error) = std::fs::write(&self.path, text) {
            tracing::warn!(%error, path = %self.path.display(), "could not keep the archived hold");
        }
        cx.notify();
    }
}
