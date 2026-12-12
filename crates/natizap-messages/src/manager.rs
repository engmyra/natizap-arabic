//! Every scheduled message and reminder, in every chat, in one
//! place: the chat settings' section listing them, with editing and
//! cancelling. Each repeats daily, weekly or monthly when asked.

use chrono::{DateTime, Local, TimeZone as _};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, SharedString, Window, div, px, rgb};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{
    AlertDialog, Button, ButtonVariant, DateTimePicker, Icon, TextInput, Tr as _, fill,
};

use crate::log::MessageLog;
use crate::repeat::Repeat;

/// The scheduled messages and reminders waiting, and the one being
/// edited.
pub(crate) struct Manager {
    log: Entity<MessageLog>,
    editing: Option<Editing>,
}

impl std::fmt::Debug for Manager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Manager").finish_non_exhaustive()
    }
}

/// A scheduled message or reminder being edited in a dialog.
enum Editing {
    Scheduled {
        id: String,
        text: Entity<TextInput>,
        picker: Entity<DateTimePicker>,
        repeat: Option<Repeat>,
    },
    Reminder {
        message_id: String,
        picker: Entity<DateTimePicker>,
        repeat: Option<Repeat>,
    },
}

impl Manager {
    pub(crate) fn new(log: Entity<MessageLog>, cx: &mut Context<Self>) -> Self {
        cx.observe(&log, |_, _, cx| cx.notify()).detach();
        Self { log, editing: None }
    }

    fn edit_scheduled(
        &mut self,
        id: String,
        text: String,
        at: i64,
        repeat: Option<Repeat>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = cx.new(|cx| TextInput::new("Message", cx).wrapping());
        field.update(cx, |field, cx| field.insert(&text, window, cx));
        self.editing = Some(Editing::Scheduled {
            id,
            text: field,
            picker: cx.new(|_| DateTimePicker::new(naive(at))),
            repeat,
        });
        cx.notify();
    }

    fn edit_reminder(
        &mut self,
        message_id: String,
        at: i64,
        repeat: Option<Repeat>,
        cx: &mut Context<Self>,
    ) {
        self.editing = Some(Editing::Reminder {
            message_id,
            picker: cx.new(|_| DateTimePicker::new(naive(at))),
            repeat,
        });
        cx.notify();
    }

    /// The edit dialog, while one is open.
    fn dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        let editing = self.editing.as_ref()?;
        let theme = *cx.theme();
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |this, cx| {
                    this.editing = None;
                    cx.notify();
                });
            }
        };
        let (title, body) =
            match editing {
                Editing::Scheduled {
                    text,
                    picker,
                    repeat,
                    ..
                } => {
                    let chosen = *repeat;
                    let view = view.clone();
                    (
                        "Edit scheduled message",
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .px_3()
                                    .py_1p5()
                                    .rounded_lg()
                                    .bg(rgb(theme.raised))
                                    .text_size(px(13.5))
                                    .child(text.clone()),
                            )
                            .child(picker.clone())
                            .child(repeat_selector(chosen, cx, move |repeat, _, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    if let Some(Editing::Scheduled { repeat: slot, .. }) =
                                        &mut this.editing
                                    {
                                        *slot = repeat;
                                    }
                                    cx.notify();
                                });
                            })),
                    )
                }
                Editing::Reminder { picker, repeat, .. } => {
                    let chosen = *repeat;
                    let view = view.clone();
                    (
                        "Edit reminder",
                        div().flex().flex_col().gap_2().child(picker.clone()).child(
                            repeat_selector(chosen, cx, move |repeat, _, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    if let Some(Editing::Reminder { repeat: slot, .. }) =
                                        &mut this.editing
                                    {
                                        *slot = repeat;
                                    }
                                    cx.notify();
                                });
                            }),
                        ),
                    )
                }
            };
        Some(
            AlertDialog::new(cx.tr(title), close.clone())
                .body(body)
                .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
                .action(cx.tr("Save"), ButtonVariant::Primary, move |_, cx| {
                    let _ = view.update(cx, |this, cx| this.save(cx));
                }),
        )
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        let future = |picker: &Entity<DateTimePicker>| {
            picker
                .read(cx)
                .timestamp()
                .filter(|at| *at > Local::now().timestamp())
        };
        match editing {
            Editing::Scheduled {
                id,
                text,
                picker,
                repeat,
            } => {
                let text = text.read(cx).text().trim().to_owned();
                if let (Some(at), false) = (future(&picker), text.is_empty()) {
                    self.log.update(cx, |log, cx| {
                        log.edit_scheduled(&id, text, at, repeat, cx);
                    });
                }
            }
            Editing::Reminder {
                message_id,
                picker,
                repeat,
            } => {
                if let Some(at) = future(&picker) {
                    self.log.update(cx, |log, cx| {
                        log.edit_reminder(&message_id, at, repeat, cx);
                    });
                }
            }
        }
        cx.notify();
    }
}

impl Render for Manager {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let log = self.log.read(cx);
        let scheduled: Vec<_> = log
            .all_scheduled()
            .iter()
            .map(|item| {
                (
                    item.id.clone(),
                    log.name_of(&item.chat),
                    item.text.clone(),
                    item.at,
                    item.repeat,
                )
            })
            .collect();
        let reminders: Vec<_> = log
            .all_reminders()
            .iter()
            .map(|item| {
                (
                    item.message_id.clone(),
                    log.name_of(&item.chat),
                    item.summary.clone(),
                    item.at,
                    item.repeat,
                )
            })
            .collect();
        let mut body = div().flex().flex_col().gap_1().px_5().py_2();
        if scheduled.is_empty() && reminders.is_empty() {
            body = body.child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr(
                        "Nothing waiting. Send a message later from a chat, or set a \
                         reminder on a message.",
                    )),
            );
        }
        for (id, chat, text, at, repeat) in scheduled {
            body = body.child(self.row(
                Row {
                    key: format!("scheduled-{id}"),
                    icon: Icon::Clock,
                    chat,
                    preview: text.clone(),
                    at,
                    repeat,
                },
                {
                    let (id, text) = (id.clone(), text.clone());
                    move |this, window, cx| {
                        this.edit_scheduled(id.clone(), text.clone(), at, repeat, window, cx);
                    }
                },
                {
                    let id = id.clone();
                    move |this, cx| {
                        this.log.update(cx, |log, cx| log.unschedule(&id, cx));
                    }
                },
                theme,
                cx,
            ));
        }
        for (id, chat, summary, at, repeat) in reminders {
            body = body.child(self.row(
                Row {
                    key: format!("reminder-{id}"),
                    icon: Icon::Bell,
                    chat,
                    preview: summary,
                    at,
                    repeat,
                },
                {
                    let id = id.clone();
                    move |this, _, cx| this.edit_reminder(id.clone(), at, repeat, cx)
                },
                {
                    let id = id.clone();
                    move |this, cx| {
                        this.log.update(cx, |log, cx| log.forget_reminder(&id, cx));
                    }
                },
                theme,
                cx,
            ));
        }
        div()
            .flex()
            .flex_col()
            .child(body)
            .children(self.dialog(cx))
    }
}

/// One waiting item as the manager lists it.
struct Row {
    key: String,
    icon: Icon,
    chat: String,
    preview: String,
    at: i64,
    repeat: Option<Repeat>,
}

impl Manager {
    /// A waiting item: its chat, when it goes, what it says, and ways
    /// to edit or cancel it.
    fn row(
        &self,
        row: Row,
        edit: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cancel: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let when = when(row.at, cx);
        let detail = match row.repeat {
            Some(repeat) => format!("{} · {}", row.chat, cx.tr(repeat.label())),
            None => row.chat,
        };
        div()
            .flex()
            .items_center()
            .gap_3()
            .py_1p5()
            .child(
                gpui::svg()
                    .path(row.icon.path())
                    .size(px(16.0))
                    .flex_none()
                    .text_color(rgb(theme.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .text_size(px(13.5))
                            .child(div().flex_none().text_color(rgb(theme.accent)).child(when))
                            .child(div().min_w_0().truncate().child(row.preview)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(theme.muted))
                            .truncate()
                            .child(detail),
                    ),
            )
            .child(
                Button::new(SharedString::from(format!("edit-{}", row.key)))
                    .icon(Icon::Edit)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Edit"))
                    .on_click(cx.listener(move |this, _, window, cx| edit(this, window, cx))),
            )
            .child(
                Button::new(SharedString::from(format!("cancel-{}", row.key)))
                    .icon(Icon::Trash)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Cancel"))
                    .on_click(cx.listener(move |this, _, _, cx| cancel(this, cx))),
            )
    }
}

/// When an item goes: the time today, else the day and time.
fn when(at: i64, cx: &App) -> String {
    let Some(time) = Local.timestamp_opt(at, 0).single() else {
        return String::new();
    };
    let now = Local::now();
    if time.date_naive() == now.date_naive() {
        time.format("%H:%M").to_string()
    } else if time.date_naive() == (now + chrono::Duration::days(1)).date_naive() {
        fill(
            cx.tr("Tomorrow {time}"),
            &[("time", &time.format("%H:%M").to_string())],
        )
    } else {
        time.format("%d/%m %H:%M").to_string()
    }
}

/// `at` as the calendar picker starts on it.
fn naive(at: i64) -> chrono::NaiveDateTime {
    Local.timestamp_opt(at, 0).single().map_or_else(
        || Local::now().naive_local(),
        |time: DateTime<Local>| time.naive_local(),
    )
}

/// Choosing how often something repeats: once, or daily, weekly,
/// monthly. Shared by the send-later, reminder and manager dialogs.
pub(crate) fn repeat_selector(
    chosen: Option<Repeat>,
    cx: &App,
    pick: impl Fn(Option<Repeat>, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child(div().text_size(px(12.5)).child(cx.tr("Repeat")));
    for (label, repeat) in [
        ("Once", None),
        ("Daily", Some(Repeat::Daily)),
        ("Weekly", Some(Repeat::Weekly)),
        ("Monthly", Some(Repeat::Monthly)),
    ] {
        let pick = pick.clone();
        row = row.child(
            Button::new(label)
                .label(cx.tr(label))
                .variant(ButtonVariant::Ghost)
                .selected(chosen == repeat)
                .on_click(move |_, window, cx| pick(repeat, window, cx)),
        );
    }
    row
}
