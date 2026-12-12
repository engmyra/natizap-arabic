//! Privacy blur: how much of the chats is hidden until the pointer
//! rests on it. GPUI cannot blur what is already drawn, so obscured
//! text is not drawn at all: a soft rounded bar stands where it was,
//! sized to it, and the text returns on hover.

use gpui::prelude::*;
use gpui::{Div, div, px, rgb};

use crate::theme::Theme;

/// How much the privacy blur hides, as chosen in Settings, under
/// Privacy. A chat blurred on its own, and the panic shortcut, hide
/// everything whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlurMode {
    /// Nothing is hidden.
    #[default]
    Off,
    /// Chat names (and pictures) in the list, tabs and header.
    Names,
    /// Names, and the last-message preview under each.
    NamesAndPreviews,
    /// Names, previews and the open conversation's messages.
    All,
}

impl BlurMode {
    /// Every choice, least hiding first.
    pub const ALL: [Self; 4] = [Self::Off, Self::Names, Self::NamesAndPreviews, Self::All];

    /// What the settings call it, in English.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "No blur",
            Self::Names => "Names only",
            Self::NamesAndPreviews => "Names and previews",
            Self::All => "Names, previews and messages",
        }
    }

    /// Whether chat names are hidden.
    #[must_use]
    pub fn obscures_names(self) -> bool {
        self != Self::Off
    }

    /// Whether last-message previews are hidden.
    #[must_use]
    pub fn obscures_previews(self) -> bool {
        matches!(self, Self::NamesAndPreviews | Self::All)
    }

    /// Whether the open conversation's messages are hidden.
    #[must_use]
    pub fn obscures_messages(self) -> bool {
        self == Self::All
    }

    /// The key the choice is kept under in a settings file.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Names => "names",
            Self::NamesAndPreviews => "previews",
            Self::All => "all",
        }
    }

    /// The choice `key` names, as [`BlurMode::key`] wrote it.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.key() == key)
    }
}

/// A soft bar standing where `text` would read, about as wide as it
/// and no wider than `widest`: the blurred look, without the text.
#[must_use]
pub fn blur_bar(text: &str, widest: f32, height: f32, theme: Theme) -> Div {
    let width = (24.0 + text.chars().count() as f32 * 6.5).min(widest);
    div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .rounded_full()
        .bg(rgb(theme.muted))
        .opacity(0.38)
}

/// A plain disc where a chat's picture would show, while its name is
/// blurred: the picture, or its initials, would name it anyway.
#[must_use]
pub fn blur_disc(size: f32, theme: Theme) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(rgb(theme.line))
        .opacity(0.7)
}
