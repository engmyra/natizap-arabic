//! Colored label pills over the chat list: a dot in the label's color,
//! its name and how many unread messages its chats hold; clicking one
//! shows only its chats, the `+` makes a new label, and a right click
//! on a pill removes the label.

use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, MouseButton, SharedString, Stateful, div, px, rgb};
use natizap_ui::theme::{ActiveTheme as _, LABEL_COLORS, Theme};
use natizap_ui::{AlertDialog, ButtonVariant, Icon, Tooltip, Tr as _};

use super::ChatListView;
use crate::labels::Label;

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
                let (clicked, removed) = (name.clone(), name.clone());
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
                    .tooltip(Tooltip::text(cx.tr("Right click removes the label")))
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
                        cx.listener(move |view, _, _, cx| {
                            view.labels.remove(&removed);
                            if view.active_label.as_deref() == Some(&removed) {
                                view.active_label = None;
                            }
                            view.keep_labels(cx);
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
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.making_label = true;
                        view.label_bad = false;
                        cx.notify();
                    }))
                    .child("+"),
            )
    }

    /// Making a label: its name, and the color its dot wears.
    pub(super) fn label_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        if !self.making_label {
            return None;
        }
        let theme = *cx.theme();
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut gpui::Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |view, cx| {
                    view.making_label = false;
                    cx.notify();
                });
            }
        };
        let hint = if self.label_bad {
            "That name is taken, or empty. Pick another."
        } else {
            "Then put it on chats from their right-click menu."
        };
        let chosen = self.label_color;
        Some(
            AlertDialog::new(cx.tr("New label"), close.clone())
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
                .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
                .action(cx.tr("Create"), ButtonVariant::Primary, move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        let name = view.label_input.read(cx).text().to_owned();
                        if view.labels.add(&name, view.label_color) {
                            view.making_label = false;
                            view.label_bad = false;
                            view.active_label = Some(name.trim().to_owned());
                            view.keep_labels(cx);
                        } else {
                            view.label_bad = true;
                        }
                        cx.notify();
                    });
                }),
        )
    }

    /// The menu items putting each label on `chat` or taking it off,
    /// for the chat's right-click menu.
    pub(super) fn label_menu_items(
        &self,
        mut menu: natizap_ui::Menu,
        row: &crate::list::ChatRow,
        cx: &mut Context<Self>,
    ) -> natizap_ui::Menu {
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
            let (chat, name) = (row.id.clone(), label.name.clone());
            menu = menu.action(Icon::Star, text, {
                let view = cx.weak_entity();
                move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        view.popup = None;
                        view.labels.toggle(&chat, &name);
                        view.keep_labels(cx);
                        cx.notify();
                    });
                }
            });
        }
        menu
    }
}
