//! Download all and Save all to… for the open channel's shown
//! posts, as an album offers them in a chat: Download all shows
//! only while a post's file is missing, saying how many remain,
//! and fetches those into the download folder; Save all to…
//! shows only for the files already downloaded, copying those
//! into a folder the user picks. Once every shown file is here,
//! only Save all to… remains.

use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{Context, Div, PathPromptOptions, div, rgb};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonSize, ButtonVariant, Icon, Tr as _, fill};

use crate::book::ChannelBook;
use crate::feed::ChannelFeed;
use crate::media::{Then, file_name, same_file};

impl ChannelBook {
    /// How many of the open channel's shown attachments are already
    /// downloaded, and how many remain.
    pub(crate) fn media_counts(&self) -> (usize, usize) {
        let mut counts = (0, 0);
        for post in self.posts.iter().filter(|post| post.media.is_some()) {
            if self
                .downloads
                .files
                .get(&post.server_id)
                .is_some_and(|file| file.exists())
            {
                counts.0 += 1;
            } else {
                counts.1 += 1;
            }
        }
        counts
    }

    /// Downloads every shown attachment not here yet into the
    /// download folder, as Download all says. What is already here
    /// is kept where it is.
    pub(crate) fn download_all(&mut self, cx: &mut Context<Self>) {
        let waiting: Vec<u64> = self
            .posts
            .iter()
            .filter(|post| post.media.is_some())
            .filter(|post| {
                !self
                    .downloads
                    .files
                    .get(&post.server_id)
                    .is_some_and(|file| file.exists())
                    && !self.downloads.busy.contains(&post.server_id)
            })
            .map(|post| post.server_id)
            .collect();
        for server_id in waiting {
            self.download(server_id, Then::Keep, cx);
        }
    }

    /// Copies the shown attachments already downloaded into `into`,
    /// the folder the user picked. Never downloads: one not here
    /// yet is left out.
    pub(crate) fn copy_downloaded(&self, into: &Path, cx: &mut Context<Self>) {
        let pairs: Vec<(PathBuf, PathBuf)> = self
            .posts
            .iter()
            .filter(|post| post.media.is_some())
            .filter_map(|post| {
                let file = self.downloads.files.get(&post.server_id)?;
                file.exists()
                    .then(|| (file.clone(), into.join(file_name(post))))
            })
            .collect();
        cx.background_spawn(async move {
            for (from, dest) in pairs {
                // Saving onto the file itself would empty it.
                if same_file(&from, &dest) {
                    continue;
                }
                if let Err(error) = std::fs::copy(&from, &dest) {
                    tracing::warn!(
                        %error,
                        dest = %dest.display(),
                        "could not save a channel post's media"
                    );
                }
            }
        })
        .detach();
    }
}

impl ChannelFeed {
    /// The Download all / Save all to… row under the header, each
    /// shown only when it has something to do; nothing while the
    /// shown posts carry no attachments.
    pub(crate) fn media_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let theme = *cx.theme();
        let (downloaded, remaining) = self.book.read(cx).media_counts();
        if downloaded == 0 && remaining == 0 {
            return None;
        }
        Some(
            div()
                .flex_none()
                .px_5()
                .py_2()
                .flex()
                .items_center()
                .gap_2()
                .bg(rgb(theme.panel))
                .border_b_1()
                .border_color(rgb(theme.line))
                .when(remaining > 0, |bar| {
                    bar.child(
                        Button::new("channel-download-all")
                            .icon(Icon::Download)
                            .label(fill(
                                cx.tr("Download all ({count} remaining) to download folder"),
                                &[("count", &remaining.to_string())],
                            ))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|feed, _, _, cx| {
                                feed.book.update(cx, |book, cx| book.download_all(cx));
                            })),
                    )
                })
                .when(downloaded > 0, |bar| {
                    bar.child(
                        Button::new("channel-save-all")
                            .icon(Icon::Archive)
                            .label(fill(
                                cx.tr("Save all ({count} downloaded) to…"),
                                &[("count", &downloaded.to_string())],
                            ))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|feed, _, _, cx| feed.save_downloaded_media(cx))),
                    )
                }),
        )
    }

    /// Asks for a folder, then copies the shown attachments already
    /// downloaded into it.
    fn save_downloaded_media(&mut self, cx: &mut Context<Self>) {
        let picking = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.tr("Save copies here").into()),
        });
        cx.spawn(async move |this, cx| {
            let into = match picking.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to save channel media");
                    return;
                }
            };
            let _ = this.update(cx, |feed, cx| {
                feed.book
                    .update(cx, |book, cx| book.copy_downloaded(&into, cx));
            });
        })
        .detach();
    }
}
