//! A channel post's attachment in the feed: its preview, what it is,
//! and the press that downloads and opens it.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{Context, Entity, Image, MouseButton, div, img, px, rgb, svg};
use natizap_protocol::ContentKind;
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, Tr as _};

use crate::book::ChannelBook;
use crate::feed::ChannelFeed;
use crate::media::{Then, length, size};
use crate::store::Post;

/// A post's attachment: its preview picture when it has one, else a
/// tile saying what it is; a press opens it, downloading it first
/// when it is not here yet. Nothing downloads on sight.
pub(crate) fn tile(
    book: &Entity<ChannelBook>,
    post: &Post,
    picture: Option<Arc<Image>>,
    theme: Theme,
    cx: &mut Context<ChannelFeed>,
) -> gpui::AnyElement {
    let server_id = post.server_id;
    let kind = post.kind.unwrap_or(ContentKind::Document);
    let media = post.media.clone().unwrap_or_default();
    let book = book.read(cx);
    let (here, busy, failed) = (
        book.file_of(server_id).is_some(),
        book.downloading(server_id),
        book.download_failed(server_id),
    );
    let file = book.file_of(server_id).map(|path| path.to_owned());
    let name = media
        .file_name
        .clone()
        .unwrap_or_else(|| cx.tr(kind.label()).to_string());
    let detail = [
        media.size.map(size),
        media.seconds.map(length),
        media
            .pages
            .map(|pages| format!("{pages} {}", cx.tr("pages"))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let icon = match kind {
        ContentKind::Photo => Icon::Camera,
        ContentKind::Video => Icon::Video,
        ContentKind::VoiceMessage | ContentKind::Audio => Icon::Mic,
        _ => Icon::File,
    };
    // A downloaded photo shows itself, not its tiny preview.
    let shown = match (kind, &file) {
        (ContentKind::Photo, Some(file)) => Some(img(file.clone()).into_any_element()),
        _ => picture.map(|picture| img(picture).into_any_element()),
    };
    let frame = div()
        .id(("post-media", server_id))
        .relative()
        .w_full()
        .rounded_lg()
        .overflow_hidden()
        .bg(rgb(theme.deep))
        .cursor_pointer()
        .on_click(cx.listener(move |feed, _, _, cx| {
            feed.book
                .update(cx, |book, cx| book.download(server_id, Then::Open, cx));
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |feed, event: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                feed.open_media_menu(server_id, event.position, cx);
            }),
        );
    let frame = match shown {
        Some(image) => frame.child(
            div()
                .w_full()
                .max_h(px(360.0))
                .flex()
                .justify_center()
                .child(image),
        ),
        None => frame.child(
            div()
                .w_full()
                .h(px(120.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .text_color(rgb(theme.muted))
                .child(svg().path(icon.path()).size(px(36.0)))
                .child(
                    div()
                        .max_w_full()
                        .px_3()
                        .truncate()
                        .text_size(px(13.0))
                        .text_color(rgb(theme.text))
                        .child(name.clone()),
                ),
        ),
    };
    frame
        .when(kind == ContentKind::Video, |frame| {
            frame.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(54.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(theme.scrim)
                            .map(|disc| theme.glass(disc))
                            .text_color(rgb(theme.text))
                            .child(svg().path(Icon::Play.path()).size(px(24.0))),
                    ),
            )
        })
        .child(
            div()
                .absolute()
                .left(px(8.0))
                .bottom(px(8.0))
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .h(px(22.0))
                .rounded_full()
                .bg(theme.scrim)
                .map(|capsule| theme.glass_low(capsule))
                .text_size(px(11.5))
                .text_color(rgb(theme.text))
                .child(if busy {
                    cx.tr("Loading…").to_string()
                } else if failed {
                    cx.tr("Download failed — tap to retry").to_string()
                } else if here {
                    detail.clone()
                } else if detail.is_empty() {
                    cx.tr("Download").to_string()
                } else {
                    format!("{} · {detail}", cx.tr("Download"))
                }),
        )
        .child(
            div()
                .id(("post-media-download", server_id))
                .absolute()
                .right(px(8.0))
                .top(px(8.0))
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .h(px(28.0))
                .rounded_full()
                .bg(theme.scrim)
                .map(|button| theme.glass(button))
                .text_size(px(12.5))
                .text_color(rgb(theme.text))
                .cursor_pointer()
                .hover(|button| button.bg(theme.hover))
                .on_click(cx.listener(move |feed, _, _, cx| {
                    // The tile under it would open on the same click.
                    cx.stop_propagation();
                    if here {
                        feed.save_media_as(server_id, cx);
                    } else if !busy {
                        feed.book.update(cx, |book, cx| {
                            book.download(server_id, Then::Keep, cx);
                        });
                    }
                }))
                .child(svg().path(Icon::Download.path()).size(px(16.0)))
                .child(if busy {
                    cx.tr("Loading…").to_string()
                } else if here {
                    cx.tr("Save as…").to_string()
                } else {
                    cx.tr("Download").to_string()
                }),
        )
        .when(kind == ContentKind::Document, |frame| {
            frame.child(
                div()
                    .absolute()
                    .left(px(8.0))
                    .top(px(8.0))
                    .max_w(px(420.0))
                    .truncate()
                    .px_2()
                    .h(px(22.0))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .bg(theme.scrim)
                    .map(|capsule| theme.glass_low(capsule))
                    .text_size(px(11.5))
                    .text_color(rgb(theme.text))
                    .child(name),
            )
        })
        .into_any_element()
}
