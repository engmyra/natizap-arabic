//! What a right click on a channel post's media offers, as in chats:
//! download, open, show in folder, save as, and whether this channel's
//! media downloads automatically.

use gpui::prelude::*;
use gpui::{Context, Pixels, Point};
use natizap_ui::{Icon, Menu, Tr as _};

use crate::feed::ChannelFeed;
use crate::media::AutoRule;
use crate::media::{Then, file_name};

impl ChannelFeed {
    /// Opens the media menu of post `server_id` at `position`.
    pub(crate) fn open_media_menu(
        &mut self,
        server_id: u64,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.menu = Some((server_id, position));
        cx.notify();
    }

    /// Asks where to save post `server_id`'s file, then saves it
    /// there, downloading it first if it is not here yet.
    pub(crate) fn save_media_as(&mut self, server_id: u64, cx: &mut Context<Self>) {
        let Some(post) = self.shown.iter().find(|post| post.server_id == server_id) else {
            return;
        };
        let Some(dir) = dirs::download_dir().or_else(dirs::home_dir) else {
            tracing::warn!("no folder to offer for saving channel media");
            return;
        };
        let picking = cx.prompt_for_new_path(&dir, Some(&file_name(post)));
        cx.spawn(async move |this, cx| {
            let dest = match picking.await {
                Ok(Ok(Some(dest))) => dest,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to save channel media");
                    return;
                }
            };
            let _ = this.update(cx, |feed, cx| {
                feed.book.update(cx, |book, cx| {
                    book.download(server_id, Then::SaveAs(dest), cx);
                });
            });
        })
        .detach();
    }

    /// The open media menu, if any.
    pub(crate) fn media_menu(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (server_id, position) = self.menu?;
        let (here, busy, rule) = {
            let book = self.book.read(cx);
            (
                book.file_of(server_id).is_some(),
                book.downloading(server_id),
                book.auto_rule(),
            )
        };
        let view = cx.weak_entity();
        let act = |then: Then| {
            let view = view.clone();
            move |_: &mut gpui::Window, cx: &mut gpui::App| {
                let _ = view.update(cx, |feed, cx| {
                    feed.menu = None;
                    feed.book
                        .update(cx, |book, cx| book.download(server_id, then.clone(), cx));
                });
            }
        };
        let mut menu = Menu::new();
        if !here && !busy {
            menu = menu.action(Icon::Download, cx.tr("Download"), act(Then::Keep));
        }
        menu = menu
            .action(Icon::PopOut, cx.tr("Open file"), act(Then::Open))
            .action(
                Icon::Archive,
                cx.tr("Show in folder"),
                act(Then::ShowInFolder),
            );
        let saving = view.clone();
        menu = menu
            .action(Icon::Download, cx.tr("Save as…"), move |_, cx| {
                let _ = saving.update(cx, |feed, cx| {
                    feed.menu = None;
                    feed.save_media_as(server_id, cx);
                });
            })
            .separator();
        for (choice, label) in [
            (AutoRule::Default, "Download files automatically: Default"),
            (AutoRule::Always, "Download files automatically: Always"),
            (AutoRule::Never, "Download files automatically: Never"),
        ] {
            let view = view.clone();
            let label = if rule == choice {
                format!("✓ {}", cx.tr(label))
            } else {
                cx.tr(label).to_string()
            };
            menu = menu.action(Icon::Download, label, move |_, cx| {
                let _ = view.update(cx, |feed, cx| {
                    feed.menu = None;
                    feed.book
                        .update(cx, |book, cx| book.set_auto_rule(choice, cx));
                });
            });
        }
        let closing = view;
        Some(
            menu.on_dismiss(move |_, cx| {
                let _ = closing.update(cx, |feed, cx| {
                    feed.menu = None;
                    cx.notify();
                });
            })
            .at(position)
            .into_any_element(),
        )
    }
}
