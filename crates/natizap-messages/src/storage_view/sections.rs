//! The Storage page's lower sections: duplicates, cleaning up old
//! media, and asking before a deletion.

use gpui::prelude::*;
use gpui::{Context, Div, SharedString, Window, div, px};
use natizap_ui::Tr as _;
use natizap_ui::theme::Theme;
use natizap_ui::{AlertDialog, Button, ButtonVariant, fill};

use super::{Confirm, StorageSettings, chat_name, heading, note, row};
use crate::items::file_size;
use crate::storage::{DuplicateGroup, StorageReport, StoredFile};

impl StorageSettings {
    /// Duplicate groups, once hashed: what deleting the copies
    /// frees, and the button that asks.
    pub(super) fn duplicates(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let mut section = div()
            .flex()
            .flex_col()
            .child(heading(cx.tr("Duplicates"), theme));
        match &self.duplicates {
            None => {
                section = section.child(
                    div().px_5().py_2().child(
                        Button::new("storage-find-duplicates")
                            .label(cx.tr(if self.hashing {
                                "Looking for duplicates…"
                            } else {
                                "Find duplicates"
                            }))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.find_duplicates(cx))),
                    ),
                );
            }
            Some((groups, capped)) => {
                if groups.is_empty() {
                    section = section.child(note(cx.tr("No duplicates found."), theme));
                }
                for group in groups {
                    let names: Vec<String> = group
                        .files
                        .iter()
                        .map(|file| format!("{} ({})", file.name(), chat_name(file, cx)))
                        .collect();
                    section = section.child(row(
                        format!("{} × {}", group.files.len(), file_size(group.size)),
                        names.join(", "),
                        theme,
                    ));
                }
                if *capped {
                    section = section.child(note(
                        cx.tr("Too many same-size files to check them all; the largest were checked first."),
                        theme,
                    ));
                }
                let waste: u64 = groups.iter().map(DuplicateGroup::waste).sum();
                if waste > 0 {
                    section = section.child(
                        div().px_5().py_2().child(
                            Button::new("storage-delete-duplicates")
                                .label(fill(
                                    cx.tr("Delete copies, keep one ({size})"),
                                    &[("size", &file_size(waste))],
                                ))
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm = Some(Confirm::Duplicates);
                                    cx.notify();
                                })),
                        ),
                    );
                }
            }
        }
        section
    }

    /// Cleaning up old media: how old, in which chat, and what that
    /// would take before anything goes.
    pub(super) fn cleanup(
        &self,
        report: &StorageReport,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = self.cleanup_chat.as_ref().map(|(key, _)| key.as_str());
        let files = report.cleanup(self.cleanup_days, key, Self::now());
        let size: u64 = files.iter().map(|file| file.size).sum();
        let mut ages = div().flex().gap_1().px_5().py_2();
        for days in [30_i64, 90, 365] {
            ages = ages.child(
                Button::new(SharedString::from(format!("storage-age-{days}")))
                    .label(fill(
                        cx.tr("Older than {days} days"),
                        &[("days", &days.to_string())],
                    ))
                    .variant(ButtonVariant::Ghost)
                    .selected(self.cleanup_days == days)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cleanup_days = days;
                        cx.notify();
                    })),
            );
        }
        let scope = match &self.cleanup_chat {
            Some((_, name)) => name.clone(),
            None => cx.tr("All chats").to_owned(),
        };
        let mut section = div()
            .flex()
            .flex_col()
            .child(heading(cx.tr("Clean up old media"), theme))
            .child(ages)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_5()
                    .py_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.5))
                            .child(scope),
                    )
                    .when(self.cleanup_chat.is_some(), |line| {
                        line.child(
                            Button::new("storage-cleanup-all")
                                .label(cx.tr("All chats"))
                                .variant(ButtonVariant::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cleanup_chat = None;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(note(
                fill(
                    cx.tr("{count} files, {size}, would be deleted. Their messages stay and can be downloaded again."),
                    &[
                        ("count", &files.len().to_string()),
                        ("size", &file_size(size)),
                    ],
                ),
                theme,
            ));
        if !files.is_empty() {
            section = section.child(
                div().px_5().py_2().child(
                    Button::new("storage-cleanup-delete")
                        .label(cx.tr("Delete these files…"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm = Some(Confirm::Cleanup(files.clone()));
                            cx.notify();
                        })),
                ),
            );
        }
        section
    }

    /// Asking before a deletion: what goes, and that the messages
    /// stay and can be downloaded again.
    pub(super) fn confirm_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        let confirm = self.confirm.as_ref()?;
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |this, cx| {
                    this.confirm = None;
                    cx.notify();
                });
            }
        };
        let (title, files): (String, Vec<StoredFile>) = match confirm {
            Confirm::One(file) => (
                fill(
                    cx.tr("Delete {name} ({size})?"),
                    &[("name", &file.name()), ("size", &file_size(file.size))],
                ),
                vec![file.clone()],
            ),
            Confirm::Duplicates => {
                let copies: Vec<_> = self
                    .duplicates
                    .as_ref()
                    .map(|(groups, _)| {
                        groups
                            .iter()
                            .flat_map(|group| group.files.iter().skip(1).cloned())
                            .collect()
                    })
                    .unwrap_or_default();
                (
                    fill(
                        cx.tr("Delete {count} duplicate copies?"),
                        &[("count", &copies.len().to_string())],
                    ),
                    copies,
                )
            }
            Confirm::Cleanup(files) => (
                fill(
                    cx.tr("Delete {count} files ({size})?"),
                    &[
                        ("count", &files.len().to_string()),
                        ("size", &file_size(files.iter().map(|file| file.size).sum())),
                    ],
                ),
                files.clone(),
            ),
        };
        Some(
            AlertDialog::new(title, close.clone())
                .description(cx.tr(
                    "The files are deleted from this computer. Their messages stay \
                     and the attachments can be downloaded again.",
                ))
                .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
                .action(cx.tr("Delete"), ButtonVariant::Danger, move |_, cx| {
                    let _ = view.update(cx, |this, cx| this.delete(files.clone(), cx));
                }),
        )
    }
}
