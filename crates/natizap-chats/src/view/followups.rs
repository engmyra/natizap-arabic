//! The Follow-ups filter: every contact to follow up, grouped
//! overdue, due today and upcoming, each with Open, Snooze 1 day and
//! Done. The follow-ups themselves are the chat list's book
//! ([`crate::crm`]); this only draws them.

use chrono::{Local, TimeZone as _};
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, div, px, rgb};
use natizap_protocol::ChatId;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Button, ButtonSize, ButtonVariant, Tr as _, fill};

use super::ChatListView;
use crate::crm::FollowUp;
use crate::list::ChatRow;

/// Which group a due moment falls in, by the local day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum When {
    Overdue,
    Today,
    Upcoming,
}

impl When {
    fn of(due_at: i64) -> Self {
        let today = Local::now().date_naive();
        let day = Local
            .timestamp_opt(due_at, 0)
            .single()
            .map_or(today, |at| at.date_naive());
        match day.cmp(&today) {
            std::cmp::Ordering::Less => Self::Overdue,
            std::cmp::Ordering::Equal => Self::Today,
            std::cmp::Ordering::Greater => Self::Upcoming,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Overdue => "Overdue",
            Self::Today => "Due today",
            Self::Upcoming => "Upcoming",
        }
    }
}

impl ChatListView {
    /// The follow-ups, grouped, in place of the chats.
    pub(super) fn follow_ups_body(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let theme = *cx.theme();
        let list = self.list.read(cx);
        let waiting = list.crm_follow_ups();
        if waiting.is_empty() {
            return div()
                .id("follow-ups-empty")
                .flex_1()
                .pt_10()
                .px_6()
                .flex()
                .justify_center()
                .text_size(px(13.5))
                .text_color(rgb(theme.muted))
                .child(cx.tr("No follow-ups: add one from a contact's profile"));
        }
        let mut body = div()
            .id("follow-ups")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px_3()
            .pb_4();
        for when in [When::Overdue, When::Today, When::Upcoming] {
            let group: Vec<&FollowUp> = waiting
                .iter()
                .filter(|follow_up| When::of(follow_up.due_at) == when)
                .collect();
            if group.is_empty() {
                continue;
            }
            body = body.child(
                div()
                    .px_2()
                    .pt_3()
                    .pb_1()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if when == When::Overdue {
                        theme.alert
                    } else {
                        theme.muted
                    }))
                    .child(cx.tr(when.label())),
            );
            for (index, follow_up) in group.into_iter().enumerate() {
                body = body.child(self.follow_up_row(follow_up, when, index, theme, cx));
            }
        }
        body
    }

    fn follow_up_row(
        &self,
        follow_up: &FollowUp,
        when: When,
        index: usize,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let list = self.list.read(cx);
        let row = find_row(list, &follow_up.chat);
        let title = row.as_ref().map_or_else(
            || {
                follow_up
                    .chat
                    .phone_number()
                    .unwrap_or_else(|| follow_up.chat.as_str().to_owned())
            },
            |row| row.title.to_string(),
        );
        let due = Local
            .timestamp_opt(follow_up.due_at, 0)
            .single()
            .map(|at| at.format("%d/%m/%Y %H:%M").to_string())
            .unwrap_or_default();
        let kind = cx.tr(if follow_up.no_reply {
            "No reply since your last message · due {date}"
        } else {
            "Due {date}"
        });
        let chat = follow_up.chat.clone();
        let snoozed = chat.clone();
        let done = chat.clone();
        div()
            .w_full()
            .px_2()
            .py_2()
            .rounded_lg()
            .hover(|row| row.bg(rgb(theme.raised)))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .when(when != When::Upcoming, |head| {
                        head.child(
                            div()
                                .flex_none()
                                .px_2()
                                .py_0p5()
                                .rounded_full()
                                .bg(rgb(if when == When::Overdue {
                                    theme.alert
                                } else {
                                    theme.accent
                                }))
                                .text_color(rgb(theme.accent_ink))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(cx.tr(when.label())),
                        )
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(fill(kind, &[("date", &due)])),
            )
            .child(
                div()
                    .flex()
                    .gap_1p5()
                    .pt_1()
                    .children(row.map(|row| {
                        Button::new(("follow-up-open", index + (when as usize) * 1000))
                            .label(cx.tr("Open"))
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.select(row.clone(), cx);
                            }))
                    }))
                    .child(
                        Button::new(("follow-up-snooze", index + (when as usize) * 1000))
                            .label(cx.tr("Snooze 1 day"))
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.list.read(cx).snooze_follow_up(&snoozed);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(("follow-up-done", index + (when as usize) * 1000))
                            .label(cx.tr("Done"))
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.list.read(cx).finish_follow_up(&done);
                                cx.notify();
                            })),
                    ),
            )
    }
}

/// The chat row going by `chat`, in whichever folder it sits.
fn find_row(list: &crate::list::ChatList, chat: &ChatId) -> Option<ChatRow> {
    list.rows()
        .iter()
        .chain(list.archived().iter())
        .chain(list.snoozed().iter())
        .chain(list.locked().iter())
        .find(|row| row.id == *chat || row.addresses.contains(chat))
        .cloned()
}
