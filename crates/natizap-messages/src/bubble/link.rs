//! A link's card in its bubble: the page's picture beside its title,
//! description and site, opening the link on a click.

use gpui::prelude::*;
use gpui::{App, Div, FontWeight, MouseButton, ObjectFit, SharedString, div, img, px, rgb};
use natizap_ui::is_right_to_left;
use natizap_ui::theme::Theme;

use crate::items::LinkCard;

/// Side of the page's picture on the card.
const PICTURE: f32 = 72.0;

/// `link`'s card, in the bubble of message `id`.
pub(super) fn link_card(id: &str, link: &LinkCard, theme: Theme) -> impl IntoElement {
    let url = link.url.clone();
    div()
        .id(SharedString::from(format!("link-{id}")))
        .flex()
        .gap(px(10.0))
        .p(px(6.0))
        .mb(px(4.0))
        .max_w(px(340.0))
        .rounded(px(12.0))
        .bg(rgb(theme.deep))
        .cursor_pointer()
        .hover(|card| card.opacity(0.88))
        // The link's own clicks: a double click here opens it, it
        // does not reply to the message.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
        .children(link.picture.clone().map(|picture| {
            img(picture)
                .size(px(PICTURE))
                .flex_none()
                .rounded(px(8.0))
                .object_fit(ObjectFit::Cover)
        }))
        .child(words(link, theme))
}

/// The page's title, description and site.
fn words(link: &LinkCard, theme: Theme) -> Div {
    // A page in Arabic reads right to left, like the message linking
    // to it; its site address stays left to right, as URLs do.
    let rtl = link
        .title
        .as_ref()
        .or(link.description.as_ref())
        .is_some_and(|text| is_right_to_left(text));
    div()
        .flex_1()
        .min_w_0()
        .py(px(2.0))
        .pr(px(4.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .children(link.title.clone().map(|title| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(13.5))
                .line_clamp(2)
                .when(rtl, Styled::text_right)
                .child(title)
        }))
        .children(link.description.clone().map(|description| {
            div()
                .text_size(px(12.5))
                .text_color(rgb(theme.muted))
                .line_clamp(2)
                .when(rtl, Styled::text_right)
                .child(description)
        }))
        .children(link.site.clone().map(|site| {
            div()
                .truncate()
                .text_size(px(12.0))
                .text_color(rgb(theme.muted))
                .child(site)
        }))
}
