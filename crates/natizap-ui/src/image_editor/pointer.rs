//! What presses and drags on the photo do, for each tool.

use crate::{Submitted, TextInput};
use gpui::prelude::*;
use gpui::{Context, Focusable as _, Pixels, Point, Window};

use super::edit::{Area, Op, Spot};
use super::{CORNER_REACH, Drag, ImageEditor, Tool, Writing};

impl ImageEditor {
    /// The point of the photo under `position`, kept on the photo.
    fn spot_at(&self, position: Point<Pixels>) -> Spot {
        let stage = self.placed.get().photo;
        let fraction = |offset: Pixels, side: Pixels| {
            if side > Pixels::ZERO {
                offset / side
            } else {
                0.0
            }
        };
        Spot::new(
            fraction(position.x - stage.origin.x, stage.size.width),
            fraction(position.y - stage.origin.y, stage.size.height),
        )
    }

    pub(super) fn press(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spot = self.spot_at(position);
        self.drag = Some(match self.tool {
            Tool::Draw => Drag::Line(vec![spot]),
            Tool::Mosaic => Drag::Mosaic(vec![spot]),
            Tool::Eraser => Drag::Erase(vec![spot]),
            Tool::Shape | Tool::Highlight => Drag::Shape {
                from: spot,
                to: spot,
            },
            Tool::Hide => Drag::Hide {
                from: spot,
                to: spot,
            },
            Tool::Crop => self.crop_drag(spot, position),
            Tool::Text => {
                self.write_at(spot, window, cx);
                Drag::Text
            }
            Tool::Stamp => {
                self.push(
                    Op::Stamp {
                        at: spot,
                        emoji: self.stamp.to_owned(),
                        size: self.weight.text() * 1.6,
                    },
                    cx,
                );
                Drag::Text
            }
            Tool::Marker => {
                let number = self.next_marker();
                self.push(
                    Op::Marker {
                        at: spot,
                        number,
                        color: self.color,
                        size: self.weight.text() * 1.4,
                    },
                    cx,
                );
                Drag::Text
            }
            Tool::Eyedropper => {
                self.pick_color(spot, cx);
                Drag::Text
            }
            // The panel tools act from their choices, not the photo.
            Tool::Adjust | Tool::Filter | Tool::Border | Tool::Watermark | Tool::Export => {
                Drag::Text
            }
        });
        cx.notify();
    }

    /// What a press at `spot` does to the crop: takes a corner, moves it,
    /// or starts a new one.
    fn crop_drag(&self, spot: Spot, position: Point<Pixels>) -> Drag {
        let stage = self.placed.get().photo;
        let crop = self.crop;
        let corners = [
            (
                Spot::new(crop.x, crop.y),
                Spot::new(crop.x + crop.w, crop.y + crop.h),
            ),
            (
                Spot::new(crop.x + crop.w, crop.y),
                Spot::new(crop.x, crop.y + crop.h),
            ),
            (
                Spot::new(crop.x, crop.y + crop.h),
                Spot::new(crop.x + crop.w, crop.y),
            ),
            (
                Spot::new(crop.x + crop.w, crop.y + crop.h),
                Spot::new(crop.x, crop.y),
            ),
        ];
        let on_screen = |spot: Spot| {
            gpui::point(
                stage.origin.x + stage.size.width * spot.x,
                stage.origin.y + stage.size.height * spot.y,
            )
        };
        for (corner, opposite) in corners {
            let distance = on_screen(corner) - position;
            let reach = f32::from(distance.x).hypot(f32::from(distance.y));
            if reach <= CORNER_REACH {
                return Drag::CropCorner { fixed: opposite };
            }
        }
        if crop.contains(spot) {
            Drag::CropMove { last: spot }
        } else {
            Drag::CropNew { from: spot }
        }
    }

    /// Starts writing words at `spot`, or moves the words being written
    /// there.
    fn write_at(&mut self, spot: Spot, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(writing) = &mut self.writing {
            writing.at = spot;
            return;
        }
        let input = cx.new(|cx| TextInput::new("Write something", cx));
        cx.subscribe_in(&input, window, |this, _, _: &Submitted, window, cx| {
            this.settle(cx);
            window.focus(&this.focus, cx);
            cx.notify();
        })
        .detach();
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        self.writing = Some(Writing { at: spot, input });
    }

    pub(super) fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let spot = self.spot_at(position);
        let ratio = self.ratio.value();
        match &mut self.drag {
            None => return,
            Some(Drag::Line(points) | Drag::Mosaic(points) | Drag::Erase(points)) => {
                points.push(spot);
            }
            Some(Drag::Hide { to, .. } | Drag::Shape { to, .. }) => *to = spot,
            Some(Drag::CropNew { from }) => {
                self.crop = Area::spanning(*from, spot, ratio, self.aspect);
            }
            Some(Drag::CropCorner { fixed }) => {
                self.crop = Area::spanning(*fixed, spot, ratio, self.aspect);
            }
            Some(Drag::CropMove { last }) => {
                self.crop = self.crop.moved(spot.x - last.x, spot.y - last.y);
                *last = spot;
            }
            Some(Drag::Text) => {
                if self.tool == Tool::Eyedropper {
                    self.pick_color(spot, cx);
                } else if let Some(writing) = &mut self.writing {
                    writing.at = spot;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn release(&mut self, cx: &mut Context<Self>) {
        match self.drag.take() {
            Some(Drag::Line(points)) => self.push(
                Op::Stroke {
                    points,
                    color: self.color,
                    width: self.weight.line(),
                },
                cx,
            ),
            Some(Drag::Mosaic(points)) => self.push(
                Op::MosaicStroke {
                    points,
                    width: self.weight.line() * 6.0,
                },
                cx,
            ),
            Some(Drag::Erase(points)) => self.erase(&points, cx),
            Some(Drag::Shape { from, to }) => {
                let area = Area::spanning(from, to, None, self.aspect);
                if !area.is_speck() {
                    if self.tool == Tool::Highlight {
                        self.push(
                            Op::Highlight {
                                area,
                                color: self.color,
                            },
                            cx,
                        );
                    } else {
                        self.push(
                            Op::Shape {
                                kind: self.shape,
                                from,
                                to,
                                color: self.color,
                                width: self.weight.line(),
                                filled: self.filled,
                            },
                            cx,
                        );
                    }
                }
            }
            Some(Drag::Hide { from, to }) => {
                let area = Area::spanning(from, to, None, self.aspect);
                if !area.is_speck() {
                    self.push(Op::Pixelate(area), cx);
                }
            }
            Some(Drag::CropNew { .. } | Drag::CropCorner { .. }) if self.crop.is_speck() => {
                self.crop = Area::largest(self.ratio.value(), self.aspect);
            }
            Some(_) | None => {}
        }
        cx.notify();
    }
}
