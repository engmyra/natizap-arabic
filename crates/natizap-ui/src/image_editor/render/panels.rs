//! The choices under the tools: inks and thicknesses, shapes, stamps,
//! the adjustment sliders, filters, border, watermark and export.

use gpui::prelude::*;
use gpui::{Context, Div, div, px, rgb};

use crate::theme::ActiveTheme as _;
use crate::{Button, ButtonSize, ButtonVariant, Slider, Tr as _};

use super::super::edit::{Filter, ShapeKind};
use super::super::{Adjusting, INKS, ImageEditor, Ratio, STAMPS, Weight};

impl ImageEditor {
    pub(super) fn hint(&self, cx: &mut Context<Self>, text: &'static str) -> Div {
        div()
            .text_size(px(12.5))
            .text_color(rgb(cx.theme().muted))
            .child(cx.tr(text).to_owned())
    }

    /// A small labelled choice, lit when chosen.
    pub(super) fn choice(
        &self,
        id: &'static str,
        label: String,
        chosen: bool,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Button {
        Button::new(id)
            .label(label)
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Secondary)
            .selected(chosen)
            .on_click(cx.listener(move |this, _, _, cx| pick(this, cx)))
    }

    /// The crop's shapes.
    pub(super) fn ratios(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .gap_2()
            .children(Ratio::ALL.into_iter().map(|ratio| {
                self.choice(
                    ratio.label(),
                    cx.tr(ratio.label()).to_owned(),
                    self.ratio == ratio,
                    cx,
                    move |this, cx| this.choose_ratio(ratio, cx),
                )
            }))
    }

    /// The inks (and a picked color beside them) and the thicknesses.
    pub(super) fn inks(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let mut colors: Vec<u32> = INKS.to_vec();
        if !colors.contains(&self.color) {
            colors.push(self.color);
        }
        let swatches = colors.into_iter().enumerate().map(|(index, ink)| {
            let chosen = ink == self.color;
            div()
                .id(("ink", index))
                .size(px(22.0))
                .rounded_full()
                .bg(rgb(ink))
                .border_2()
                .border_color(rgb(if chosen { theme.accent } else { theme.line }))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.color = ink;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .items_center()
            .gap_2()
            .children(swatches)
            .child(div().w(px(10.0)))
            .child(self.weights(cx))
    }

    /// The thicknesses, as dots of their size.
    pub(super) fn weights(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        div()
            .flex()
            .items_center()
            .gap_2()
            .children(Weight::ALL.into_iter().enumerate().map(|(index, weight)| {
                let chosen = weight == self.weight;
                let dot = weight.line() * 600.0;
                div()
                    .id(("weight", index))
                    .size(px(26.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .when(chosen, |button| button.bg(rgb(theme.raised)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_weight(weight, cx)))
                    .child(div().size(px(dot)).rounded_full().bg(rgb(theme.text)))
            }))
    }

    pub(super) fn shape_choices(&self, cx: &mut Context<Self>) -> Div {
        let kinds = [
            ("shape-arrow", ShapeKind::Arrow, "Arrow"),
            ("shape-line", ShapeKind::Line, "Line"),
            ("shape-rect", ShapeKind::Rectangle, "Rectangle"),
            ("shape-circle", ShapeKind::Circle, "Circle"),
        ];
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap_2()
            .children(kinds.into_iter().map(|(id, kind, label)| {
                self.choice(
                    id,
                    cx.tr(label).to_owned(),
                    self.shape == kind,
                    cx,
                    move |this, cx| {
                        this.choose_shape(kind, cx);
                    },
                )
            }))
            .child(self.choice(
                "shape-filled",
                cx.tr("Filled").to_owned(),
                self.filled,
                cx,
                |this, cx| this.toggle_filled(cx),
            ))
            .child(self.inks(cx))
    }

    pub(super) fn text_choices(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(self.inks(cx))
            .child(self.choice(
                "text-pill",
                cx.tr("Background").to_owned(),
                self.pill,
                cx,
                |this, cx| this.toggle_pill(cx),
            ))
    }

    pub(super) fn stamp_choices(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_1()
            .children(STAMPS.into_iter().enumerate().map(|(index, stamp)| {
                Button::new(("stamp", index))
                    .label(stamp.to_owned())
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .selected(self.stamp == stamp)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_stamp(stamp, cx)))
            }))
            .child(self.weights(cx))
    }

    /// The adjustment sliders; moving one redraws the photo at once.
    pub(super) fn adjust_choices(&self, cx: &mut Context<Self>) -> Div {
        let adjusting = self.adjusting;
        let signed = |value: f32| (value + 1.0) / 2.0;
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_x_4()
            .gap_y_1()
            .child(self.adjust_slider(
                "adj-brightness",
                "Brightness",
                signed(adjusting.brightness),
                |a, f| a.brightness = f * 2.0 - 1.0,
                cx,
            ))
            .child(self.adjust_slider(
                "adj-contrast",
                "Contrast",
                signed(adjusting.contrast),
                |a, f| a.contrast = f * 2.0 - 1.0,
                cx,
            ))
            .child(self.adjust_slider(
                "adj-saturation",
                "Saturation",
                signed(adjusting.saturation),
                |a, f| a.saturation = f * 2.0 - 1.0,
                cx,
            ))
            .child(self.adjust_slider(
                "adj-sharpen",
                "Sharpen",
                adjusting.sharpen,
                |a, f| a.sharpen = f,
                cx,
            ))
            .child(self.adjust_slider("adj-blur", "Blur", adjusting.blur, |a, f| a.blur = f, cx))
            .child(self.adjust_slider(
                "adj-straighten",
                "Straighten",
                (adjusting.straighten + 15.0) / 30.0,
                |a, f| a.straighten = f * 30.0 - 15.0,
                cx,
            ))
    }

    pub(super) fn adjust_slider(
        &self,
        id: &'static str,
        label: &'static str,
        fraction: f32,
        set: fn(&mut Adjusting, f32),
        cx: &mut Context<Self>,
    ) -> Div {
        let view = cx.weak_entity();
        div()
            .flex()
            .items_center()
            .gap_2()
            .w(px(230.0))
            .child(
                div()
                    .w(px(84.0))
                    .text_size(px(12.0))
                    .text_color(rgb(cx.theme().muted))
                    .child(cx.tr(label).to_owned()),
            )
            .child(
                div()
                    .flex_1()
                    .child(Slider::new(id, fraction).mark(0.5).on_change(
                        move |fraction, _, cx| {
                            let _ = view.update(cx, |this, cx| {
                                let mut adjusting = this.adjusting;
                                set(&mut adjusting, fraction);
                                this.adjust(adjusting, cx);
                            });
                        },
                    )),
            )
    }

    pub(super) fn filter_choices(&self, cx: &mut Context<Self>) -> Div {
        let filters = [
            ("filter-gray", Filter::Grayscale, "Grayscale"),
            ("filter-sepia", Filter::Sepia, "Sepia"),
            ("filter-invert", Filter::Invert, "Invert"),
        ];
        div()
            .flex()
            .gap_2()
            .children(filters.into_iter().map(|(id, filter, label)| {
                self.choice(id, cx.tr(label).to_owned(), false, cx, move |this, cx| {
                    this.apply_filter(filter, cx);
                })
            }))
    }

    pub(super) fn border_choices(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(self.inks(cx))
            .child(
                Button::new("apply-border")
                    .label(cx.tr("Add border").to_owned())
                    .size(ButtonSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| this.apply_border(cx))),
            )
    }

    pub(super) fn watermark_choices(&self, cx: &mut Context<Self>) -> Div {
        let corners = [
            ("wm-tl", 0u8, "Top left"),
            ("wm-tr", 1, "Top right"),
            ("wm-bl", 2, "Bottom left"),
            ("wm-br", 3, "Bottom right"),
        ];
        let opacities = [
            ("wm-o40", 0.4f32, "40%"),
            ("wm-o70", 0.7, "70%"),
            ("wm-o100", 1.0, "100%"),
        ];
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap_2()
            .child(div().w(px(200.0)).child(self.watermark.clone()))
            .children(corners.into_iter().map(|(id, corner, label)| {
                self.choice(
                    id,
                    cx.tr(label).to_owned(),
                    self.watermark_corner == corner,
                    cx,
                    move |this, cx| {
                        this.watermark_corner = corner;
                        cx.notify();
                    },
                )
            }))
            .children(opacities.into_iter().map(|(id, opacity, label)| {
                self.choice(
                    id,
                    label.to_owned(),
                    (self.watermark_opacity - opacity).abs() < 0.01,
                    cx,
                    move |this, cx| {
                        this.watermark_opacity = opacity;
                        cx.notify();
                    },
                )
            }))
            .child(
                Button::new("apply-watermark")
                    .label(cx.tr("Add watermark").to_owned())
                    .size(ButtonSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| this.apply_watermark(cx))),
            )
    }

    /// How the edited photo is written when done: format, longest side
    /// and JPEG quality.
    pub(super) fn export_choices(&self, cx: &mut Context<Self>) -> Div {
        let formats = [
            ("export-auto", None, "Auto"),
            ("export-jpeg", Some(false), "JPEG"),
            ("export-png", Some(true), "PNG"),
        ];
        let sizes = [
            ("export-original", 0u32, "Original"),
            ("export-2048", 2048, "2048"),
            ("export-1280", 1280, "1280"),
            ("export-800", 800, "800"),
        ];
        let qualities = [
            ("export-q70", 70u8, "Q70"),
            ("export-q85", 85, "Q85"),
            ("export-q92", 92, "Q92"),
            ("export-q100", 100, "Q100"),
        ];
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap_2()
            .children(formats.into_iter().map(|(id, png, label)| {
                self.choice(
                    id,
                    cx.tr(label).to_owned(),
                    self.export.png == png,
                    cx,
                    move |this, cx| {
                        this.export.png = png;
                        cx.notify();
                    },
                )
            }))
            .child(div().w(px(8.0)))
            .children(sizes.into_iter().map(|(id, side, label)| {
                self.choice(
                    id,
                    cx.tr(label).to_owned(),
                    self.export.max_side == side,
                    cx,
                    move |this, cx| {
                        this.export.max_side = side;
                        cx.notify();
                    },
                )
            }))
            .child(div().w(px(8.0)))
            .children(qualities.into_iter().map(|(id, quality, label)| {
                self.choice(
                    id,
                    label.to_owned(),
                    self.export.quality == quality,
                    cx,
                    move |this, cx| {
                        this.export.quality = quality;
                        cx.notify();
                    },
                )
            }))
    }
}
