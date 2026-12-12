//! Colored label pills over the chat list: a dot in the label's color,
//! its name and how many unread messages its chats hold; clicking one
//! shows only its chats, the `+` makes a new label, and a right click
//! on a pill offers editing or deleting it. A chat's own labels are
//! put on and taken off in the Labels submenu of its right-click menu.

use gpui::prelude::*;
use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, SharedString, Stateful, Window, div, px,
    rgb,
};
use natizap_protocol::ChatId;
use natizap_ui::theme::{ActiveTheme as _, LABEL_COLORS, Theme};
use natizap_ui::{AlertDialog, ButtonVariant, Icon, Menu, Tooltip, Tr as _, fill};

use super::ChatListView;
use super::menu::ChatPopup;
use crate::labels::Label;

/// The label dialog, when open: making a label, or editing the one
/// called this.
#[derive(Debug, Clone)]
pub(super) enum LabelForm {
    New,
    Edit(String),
}

/// The color a label's dot is drawn in.
pub(super) fn dot_color(label: &Label) -> u32 {
    LABEL_COLORS
        .iter()
        .find(|(key, _)| *key == label.color)
        .map_or(LABEL_COLORS[0].1, |(_, color)| *color)
}

impl ChatListView {
    /// Keeps the labels as they stand now.
    pub(super) fn keep_labels(&self, cx: &Context<Self>) {
        let path = self.list.read(cx).labels_path().to_owned();
        self.labels.save(&path);
    }

    /// Unread messages in the chats carrying the label called `name`.
    fn label_unread(&self, name: &str, cx: &Context<Self>) -> u32 {
        let list = self.list.read(cx);
        list.rows()
            .iter()
            .chain(list.archived().iter())
            .filter(|row| {
                self.labels.carries(&row.addresses, name)
                    || self.labels.carries(std::slice::from_ref(&row.id), name)
            })
            .map(|row| row.unread)
            .sum()
    }

    /// The label pills and the `+` that makes a label, under the filter
    /// chips.
    pub(super) fn label_pills(&self, theme: Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.active_label.clone();
        div()
            .id("label-pills")
            .px_3()
            .pt_2()
            .flex()
            .gap_1p5()
            .overflow_x_scroll()
            .children(self.labels.all.iter().map(|label| {
                let name = label.name.clone();
                let unread = self.label_unread(&name, cx);
                let on = active.as_deref() == Some(name.as_str());
                let (clicked, menued) = (name.clone(), name.clone());
                div()
                    .id(SharedString::from(format!("label-{name}")))
                    .flex_none()
                    .px_3()
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded_full()
                    .border_1()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .tooltip(Tooltip::text(cx.tr("Right click edits the label")))
                    .map(|pill| {
                        if on {
                            pill.bg(rgb(theme.accent))
                                .border_color(rgb(theme.accent))
                                .text_color(rgb(theme.accent_ink))
                        } else {
                            pill.border_color(rgb(theme.line))
                                .text_color(rgb(theme.muted))
                                .hover(|pill| pill.text_color(rgb(theme.text)))
                        }
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.active_label = if view.active_label.as_deref() == Some(&clicked) {
                            None
                        } else {
                            Some(clicked.clone())
                        };
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                            view.popup = Some(ChatPopup::LabelMenu(menued.clone(), event.position));
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .size(px(9.0))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(dot_color(label))),
                    )
                    .child(name)
                    .when(unread > 0, |pill| {
                        pill.child(
                            div()
                                .px_1p5()
                                .rounded_full()
                                .bg(rgb(if on { theme.accent_ink } else { theme.accent }))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(if on { theme.accent } else { theme.accent_ink }))
                                .child(unread.to_string()),
                        )
                    })
            }))
            .child(
                div()
                    .id("label-add")
                    .flex_none()
                    .size(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(px(17.0))
                    .text_color(rgb(theme.muted))
                    .hover(|plus| plus.text_color(rgb(theme.text)).bg(rgb(theme.raised)))
                    .tooltip(Tooltip::text(cx.tr("New label")))
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.new_label(None, window, cx);
                    }))
                    .child("+"),
            )
    }

    /// Opens the dialog making a label, to go on `for_chat` when it was
    /// asked for from that chat's menu.
    fn new_label(&mut self, for_chat: Option<ChatId>, window: &mut Window, cx: &mut Context<Self>) {
        self.label_form = Some(LabelForm::New);
        self.label_for = for_chat;
        self.label_bad = false;
        self.label_input
            .update(cx, |input, cx| input.set_text("", window, cx));
        cx.notify();
    }

    /// Opens the dialog editing the label called `name`, its name and
    /// color already in place.
    fn edit_label(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(label) = self.labels.all.iter().find(|label| label.name == name) else {
            return;
        };
        self.label_color = label.color;
        self.label_form = Some(LabelForm::Edit(name.to_owned()));
        self.label_for = None;
        self.label_bad = false;
        self.label_input
            .update(cx, |input, cx| input.set_text(name, window, cx));
        cx.notify();
    }

    /// Making or editing a label: its name, and the color its dot wears.
    pub(super) fn label_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        let form = self.label_form.clone()?;
        let theme = *cx.theme();
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |view, cx| {
                    view.label_form = None;
                    view.label_for = None;
                    cx.notify();
                });
            }
        };
        let (title, hint, answer) = match &form {
            LabelForm::New => (
                "New label",
                "Then put it on chats from their right-click menu.",
                "Create",
            ),
            LabelForm::Edit(_) => ("Edit label", "Rename it, or pick another color.", "Save"),
        };
        let hint = if self.label_bad {
            "That name is taken, or empty. Pick another."
        } else {
            hint
        };
        let chosen = self.label_color;
        let dialog = AlertDialog::new(cx.tr(title), close.clone())
            .body(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .px_3()
                            .h(px(36.0))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(rgb(theme.raised))
                            .text_size(px(14.0))
                            .child(div().flex_1().min_w_0().child(self.label_input.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .px_1()
                            .children(LABEL_COLORS.iter().map(|(key, color)| {
                                let key = *key;
                                div()
                                    .id(SharedString::from(format!("label-color-{key}")))
                                    .size(px(24.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .when(chosen == key, |dot| {
                                        dot.border_2().border_color(rgb(theme.text))
                                    })
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.label_color = key;
                                        cx.notify();
                                    }))
                                    .child(div().size(px(15.0)).rounded_full().bg(rgb(*color)))
                            })),
                    )
                    .child(
                        div()
                            .px_2()
                            .text_size(px(12.5))
                            .text_color(rgb(if self.label_bad {
                                theme.alert
                            } else {
                                theme.muted
                            }))
                            .child(cx.tr(hint)),
                    ),
            )
            .action(cx.tr("Cancel"), ButtonVariant::Ghost, close);
        // Editing can also delete the label, asking first.
        let dialog = match &form {
            LabelForm::New => dialog,
            LabelForm::Edit(name) => {
                let (view, name) = (view.clone(), name.clone());
                dialog.action(
                    cx.tr("Delete label"),
                    ButtonVariant::Danger,
                    move |_, cx| {
                        let _ = view.update(cx, |view, cx| {
                            view.label_form = None;
                            view.label_for = None;
                            view.popup = Some(ChatPopup::DeleteLabel(name.clone()));
                            cx.notify();
                        });
                    },
                )
            }
        };
        Some(
            dialog.action(cx.tr(answer), ButtonVariant::Primary, move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    let name = view.label_input.read(cx).text().to_owned();
                    let done = match &form {
                        LabelForm::New => {
                            if view.labels.add(&name, view.label_color) {
                                // Made from a chat's menu, it goes on that
                                // chat; made from the pills, its chats show.
                                match view.label_for.take() {
                                    Some(chat) => view.labels.assign(&chat, name.trim()),
                                    None => view.active_label = Some(name.trim().to_owned()),
                                }
                                true
                            } else {
                                false
                            }
                        }
                        LabelForm::Edit(old) => {
                            if view.labels.rename(old, &name, view.label_color) {
                                if view.active_label.as_deref() == Some(old.as_str()) {
                                    view.active_label = Some(name.trim().to_owned());
                                }
                                true
                            } else {
                                false
                            }
                        }
                    };
                    if done {
                        view.label_form = None;
                        view.label_for = None;
                        view.label_bad = false;
                        view.keep_labels(cx);
                    } else {
                        view.label_bad = true;
                    }
                    cx.notify();
                });
            }),
        )
    }

    /// A menu that goes away when the user presses outside it.
    fn dismissable_menu(&self, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        Menu::new().on_dismiss(move |_, cx| {
            let _ = view.update(cx, ChatListView::close_popup);
        })
    }

    /// The Labels submenu of a chat's menu: every label, ticked while
    /// the chat carries it. Picking one puts it on or takes it off and
    /// leaves the submenu open, so several can be set at once.
    pub(super) fn labels_menu(&self, row: &crate::list::ChatRow, cx: &mut Context<Self>) -> Menu {
        let mut menu = self.dismissable_menu(cx);
        for label in &self.labels.all {
            let on = self.labels.carries(&row.addresses, &label.name)
                || self
                    .labels
                    .carries(std::slice::from_ref(&row.id), &label.name);
            let text = if on {
                format!("✓ {}", label.name)
            } else {
                label.name.clone()
            };
            let (addresses, id, name) = (row.addresses.clone(), row.id.clone(), label.name.clone());
            let view = cx.weak_entity();
            menu = menu.action(Icon::Star, text, move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.labels.toggle(&addresses, &id, &name);
                    view.keep_labels(cx);
                    cx.notify();
                });
            });
        }
        if !self.labels.all.is_empty() {
            let view = cx.weak_entity();
            menu = menu
                .separator()
                .action(Icon::Edit, cx.tr("Edit labels"), move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        let at = match view.popup {
                            Some(ChatPopup::Labels(_, at)) => at,
                            _ => gpui::Point::default(),
                        };
                        view.popup = Some(ChatPopup::EditLabels(at));
                        cx.notify();
                    });
                });
        }
        let (view, chat) = (cx.weak_entity(), row.id.clone());
        menu.action(Icon::Plus, cx.tr("New label"), move |window, cx| {
            let _ = view.update(cx, |view, cx| {
                view.popup = None;
                view.new_label(Some(chat.clone()), window, cx);
            });
        })
    }

    /// The labels, to pick the one to edit (and, in its dialog, delete).
    pub(super) fn labels_edit_menu(&self, cx: &mut Context<Self>) -> Menu {
        let mut menu = self.dismissable_menu(cx);
        for label in &self.labels.all {
            let (view, name) = (cx.weak_entity(), label.name.clone());
            menu = menu.action(Icon::Edit, label.name.clone(), move |window, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.popup = None;
                    view.edit_label(&name, window, cx);
                });
            });
        }
        menu
    }

    /// What a right click on a label's pill offers.
    pub(super) fn label_pill_menu(&self, name: String, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        let editing = {
            let (view, name) = (view.clone(), name.clone());
            move |window: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |view, cx| {
                    view.popup = None;
                    view.edit_label(&name, window, cx);
                });
            }
        };
        self.dismissable_menu(cx)
            .action(Icon::Edit, cx.tr("Edit label"), editing)
            .danger(Icon::Trash, cx.tr("Delete label"), move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.popup = Some(ChatPopup::DeleteLabel(name.clone()));
                    cx.notify();
                });
            })
    }

    /// Asking before a label goes, with every assignment of it.
    pub(super) fn delete_label_dialog(&self, name: String, cx: &mut Context<Self>) -> AlertDialog {
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, ChatListView::close_popup);
            }
        };
        AlertDialog::new(
            fill(cx.tr("Delete the label {name}?"), &[("name", &name)]),
            close.clone(),
        )
        .description(cx.tr("Chats keep everything else; only the label goes."))
        .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
        .action(
            cx.tr("Delete label"),
            ButtonVariant::Danger,
            move |_, cx| {
                let _ = view.update(cx, |view, cx| {
                    view.popup = None;
                    view.labels.remove(&name);
                    if view.active_label.as_deref() == Some(name.as_str()) {
                        view.active_label = None;
                    }
                    view.keep_labels(cx);
                    cx.notify();
                });
            },
        )
    }
}
