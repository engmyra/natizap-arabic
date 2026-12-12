//! Snoozing a chat on this computer: out of the list and silent until
//! it wakes, in its own folder meanwhile. Nothing is sent to WhatsApp.

use chrono::{DateTime, Duration, Local, NaiveTime, TimeZone as _};
use gpui::prelude::*;
use gpui::{Context, Window};
use natizap_ui::{AlertDialog, ButtonVariant, DateTimePicker, Icon, Menu, Tr as _};

use super::ChatListView;
use crate::list::ChatRow;

impl ChatListView {
    /// When to wake the chat: in an hour, tonight, tomorrow, a day and
    /// time picked on the calendar, or now once it is snoozed.
    pub(super) fn snooze_menu(&self, row: &ChatRow, cx: &mut Context<Self>) -> Menu {
        let view = cx.weak_entity();
        let mut menu = Menu::new().on_dismiss({
            let view = view.clone();
            move |_, cx| {
                let _ = view.update(cx, ChatListView::close_popup);
            }
        });
        if row.snoozed_until.is_some() {
            let (view, row) = (view.clone(), row.clone());
            menu = menu.action(Icon::Clock, cx.tr("Unsnooze"), move |_, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.close_popup(cx);
                    this.list.read(cx).set_snoozed(&row, None);
                });
            });
        }
        for (label, at) in wake_choices(Local::now()) {
            let (view, row) = (view.clone(), row.clone());
            menu = menu.action(Icon::Clock, cx.tr(label), move |_, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.close_popup(cx);
                    this.list.read(cx).set_snoozed(&row, Some(at));
                });
            });
        }
        let row = row.clone();
        menu.action(Icon::Calendar, cx.tr("Custom…"), move |_, cx| {
            let _ = view.update(cx, |this, cx| {
                this.close_popup(cx);
                this.snooze_picker = Some((row.id.clone(), cx.new(|_| DateTimePicker::soon())));
                cx.notify();
            });
        })
    }

    /// Picking a day and time to wake the chat, on the calendar.
    pub(super) fn snooze_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        let (chat, picker) = self.snooze_picker.clone()?;
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |this, cx| {
                    this.snooze_picker = None;
                    cx.notify();
                });
            }
        };
        Some(
            AlertDialog::new(cx.tr("Snooze chat"), close.clone())
                .description(cx.tr("Out of the list and silent on this computer until then."))
                .body(picker)
                .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
                .action(cx.tr("Snooze"), ButtonVariant::Primary, move |_, cx| {
                    let _ = view.update(cx, |this, cx| {
                        let at = this
                            .snooze_picker
                            .as_ref()
                            .and_then(|(_, picker)| picker.read(cx).timestamp());
                        this.snooze_picker = None;
                        if let Some(at) = at.filter(|at| *at > Local::now().timestamp()) {
                            let row = {
                                let list = this.list.read(cx);
                                list.rows()
                                    .iter()
                                    .chain(list.archived().iter())
                                    .chain(list.snoozed().iter())
                                    .find(|row| row.id == chat)
                                    .cloned()
                            };
                            if let Some(row) = row {
                                this.list.read(cx).set_snoozed(&row, Some(at));
                            }
                        }
                        cx.notify();
                    });
                }),
        )
    }
}

/// The wake times offered, from `now`: in an hour, tonight at eight
/// while that is more than an hour away, and tomorrow at nine; each
/// named in English, to translate where drawn.
fn wake_choices(now: DateTime<Local>) -> Vec<(&'static str, i64)> {
    let at = |day: DateTime<Local>, hour: u32| {
        NaiveTime::from_hms_opt(hour, 0, 0)
            .and_then(|time| {
                Local
                    .from_local_datetime(&day.date_naive().and_time(time))
                    .earliest()
            })
            .map(|time| time.timestamp())
    };
    let mut choices = vec![("For 1 hour", (now + Duration::hours(1)).timestamp())];
    if let Some(tonight) = at(now, 20).filter(|tonight| *tonight - now.timestamp() > 3600) {
        choices.push(("Until tonight at 20:00", tonight));
    }
    if let Some(tomorrow) = at(now + Duration::days(1), 9) {
        choices.push(("Until tomorrow at 09:00", tomorrow));
    }
    choices
}

/// When a snoozed chat wakes, as its row says it: the time today, else
/// the day and time, its English text read through `tr`.
pub(super) fn wake_label(
    at: i64,
    now: DateTime<Local>,
    tr: impl Fn(&'static str) -> &'static str,
) -> String {
    let Some(time) = Local.timestamp_opt(at, 0).single() else {
        return String::new();
    };
    if time.date_naive() == now.date_naive() {
        time.format("%H:%M").to_string()
    } else if time.date_naive() == (now + Duration::days(1)).date_naive() {
        natizap_ui::fill(
            tr("Tomorrow {time}"),
            &[("time", &time.format("%H:%M").to_string())],
        )
    } else {
        time.format("%d/%m %H:%M").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 11, 20, hour, 0, 0)
            .single()
            .unwrap_or_else(|| panic!("the test time exists"))
    }

    #[test]
    fn offers_tonight_only_while_it_is_more_than_an_hour_away() {
        let labels = |now| {
            wake_choices(now)
                .into_iter()
                .map(|(label, _)| label)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            labels(at(15)),
            [
                "For 1 hour",
                "Until tonight at 20:00",
                "Until tomorrow at 09:00"
            ]
        );
        assert_eq!(labels(at(19)), ["For 1 hour", "Until tomorrow at 09:00"]);
    }
}
