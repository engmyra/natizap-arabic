//! The privacy blur over a conversation: its name in the header and
//! its messages hide until the pointer rests on them or a press
//! reveals them. GPUI cannot blur what is drawn, so the messages sit
//! under an opaque cover with soft bars, and the name reads as a bar.

use gpui::prelude::*;
use gpui::{Context, Div, MouseButton, div, px, rgb, svg};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Icon, Tr as _, blur_bar};

use super::ConversationView;

/// What of this conversation is blurred, and whether the pointer or a
/// press has revealed it for now.
#[derive(Debug, Default)]
pub(super) struct BlurState {
    /// The chat's name and picture in the header hide.
    pub(super) name: bool,
    /// The messages hide under a cover.
    pub(super) messages: bool,
    /// The pointer rests on the messages or the header.
    pub(super) hovered: bool,
    /// A press on the cover revealed the messages until the pointer
    /// leaves them.
    pub(super) revealed: bool,
}

impl BlurState {
    /// Whether the name shows as a bar now.
    pub(super) fn name_hidden(&self) -> bool {
        self.name && !self.hovered && !self.revealed
    }

    /// Whether the messages sit under their cover now.
    pub(super) fn messages_hidden(&self) -> bool {
        self.messages && !self.hovered && !self.revealed
    }
}

impl ConversationView {
    /// Hides the open chat's name (`name`) and messages (`messages`)
    /// until hovered or pressed, as the app tells it. A change forgets
    /// any reveal, so the panic shortcut hides even what the pointer
    /// already rests on, until it is hovered afresh.
    pub fn set_blur(&mut self, name: bool, messages: bool, cx: &mut Context<Self>) {
        if self.blur.name != name || self.blur.messages != messages {
            self.blur = BlurState {
                name,
                messages,
                hovered: false,
                revealed: false,
            };
            cx.notify();
        }
    }

    /// The pointer came to rest on the messages or the header, or left
    /// them: blurred parts show while it rests, and a press's reveal
    /// ends when it leaves.
    pub(super) fn blur_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if !self.blur.name && !self.blur.messages {
            return;
        }
        if self.blur.hovered != hovered {
            self.blur.hovered = hovered;
            if !hovered {
                self.blur.revealed = false;
            }
            cx.notify();
        }
    }

    /// The cover over the messages while they are blurred: opaque,
    /// with soft bars where messages would read, revealing them on a
    /// press. Hovering reveals them too, through the area under it.
    pub(super) fn blur_cover(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.blur.messages_hidden() {
            return None;
        }
        let theme = *cx.theme();
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .bg(rgb(theme.pane))
                .occlude()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.blur.revealed = true;
                        cx.notify();
                    }),
                )
                .child(
                    svg()
                        .path(Icon::Blur.path())
                        .size(px(34.0))
                        .text_color(rgb(theme.muted)),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(cx.tr("Blurred")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(theme.muted))
                        .child(cx.tr("Hover or click to show")),
                )
                .child(blur_bars(theme)),
        )
    }
}

/// Soft bars under the cover's words, as blurred messages would read.
fn blur_bars(theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .pt_2()
        .children(
            [
                "a message hidden here",
                "another one, longer than the first",
                "and a short one",
            ]
            .into_iter()
            .map(|text| blur_bar(text, 320.0, 12.0, theme)),
        )
}
