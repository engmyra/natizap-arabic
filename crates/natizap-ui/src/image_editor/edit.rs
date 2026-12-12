//! What editing a photo does to it: a list of steps, each applied to the
//! picture the steps before it left. Places and sizes are fractions of
//! that picture, so the same steps give the small copy on screen and the
//! full photo sent the same look.

use image::imageops;
use image::{Rgba, RgbaImage};

use super::burn::{self, Anchor, Fonts};

mod erase;
mod tone;

pub(crate) use erase::erased;

use tone::{adjust, border, filter_image, mosaic_stroke, straighten};

/// A count of pixels as a fraction's partner: exact, pictures being far
/// smaller than 2^24 pixels a side.
#[expect(
    clippy::cast_precision_loss,
    reason = "picture sides are far below 2^24"
)]
pub(crate) fn float(pixels: u32) -> f32 {
    pixels as f32
}

/// A length in pixels rounded to whole ones, never below zero.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "kept at zero or more, and lengths on a picture fit a u32"
)]
pub(crate) fn whole(pixels: f32) -> u32 {
    pixels.round().max(0.0) as u32
}

/// A point on the picture: 0 at the left or top edge, 1 at the right or
/// bottom one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl Spot {
    /// The point, kept on the picture.
    pub(crate) fn new(x: f32, y: f32) -> Self {
        Self {
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
        }
    }
}

/// A rectangle on the picture, in the same fractions as [`Spot`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

impl Area {
    /// The whole picture.
    pub(crate) const WHOLE: Self = Self {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    /// The rectangle with corners `from` and `to`. With a `ratio` (width
    /// over height, in pixels of a picture `aspect` wide for each pixel
    /// high), it keeps that shape, growing from `from` as far as `to`
    /// allows.
    pub(crate) fn spanning(from: Spot, to: Spot, ratio: Option<f32>, aspect: f32) -> Self {
        let (mut w, mut h) = ((to.x - from.x).abs(), (to.y - from.y).abs());
        if let Some(ratio) = ratio {
            // In fractions, the shape is w * aspect = ratio * h.
            h = h.min(w * aspect / ratio);
            w = h * ratio / aspect;
        }
        let x = if to.x < from.x { from.x - w } else { from.x };
        let y = if to.y < from.y { from.y - h } else { from.y };
        Self { x, y, w, h }
    }

    /// The largest rectangle of `ratio` that fits the picture, centered.
    pub(crate) fn largest(ratio: Option<f32>, aspect: f32) -> Self {
        let Some(ratio) = ratio else {
            return Self::WHOLE;
        };
        let (w, h) = if ratio >= aspect {
            (1.0, aspect / ratio)
        } else {
            (ratio / aspect, 1.0)
        };
        Self {
            x: (1.0 - w) / 2.0,
            y: (1.0 - h) / 2.0,
            w,
            h,
        }
    }

    /// The rectangle moved by `dx` and `dy`, kept on the picture.
    pub(crate) fn moved(self, dx: f32, dy: f32) -> Self {
        Self {
            x: (self.x + dx).clamp(0.0, 1.0 - self.w),
            y: (self.y + dy).clamp(0.0, 1.0 - self.h),
            ..self
        }
    }

    pub(crate) fn contains(self, spot: Spot) -> bool {
        (self.x..=self.x + self.w).contains(&spot.x) && (self.y..=self.y + self.h).contains(&spot.y)
    }

    /// Too small to mean anything: a click rather than a drag.
    pub(crate) fn is_speck(self) -> bool {
        self.w < 0.01 || self.h < 0.01
    }

    /// The rectangle in whole pixels of a `width` by `height` picture,
    /// at least one pixel each way.
    fn pixels(self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let scale = |fraction: f32, side: u32| whole(fraction * float(side));
        let x = scale(self.x, width).min(width.saturating_sub(1));
        let y = scale(self.y, height).min(height.saturating_sub(1));
        let w = scale(self.w, width).clamp(1, width - x);
        let h = scale(self.h, height).clamp(1, height - y);
        (x, y, w, h)
    }
}

/// A whole-photo filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
    Grayscale,
    Sepia,
    Invert,
}

/// The shape a drag draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShapeKind {
    Rectangle,
    Circle,
    Arrow,
    Line,
}

/// One step of an edit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Op {
    /// A quarter turn clockwise.
    Rotate,
    /// Mirrored left to right.
    Flip,
    /// Mirrored top to bottom.
    FlipV,
    /// Turned by this many degrees, the canvas grown to fit and the
    /// corners left white.
    Straighten(f32),
    /// Cut down to the area.
    Crop(Area),
    /// A whole-photo filter.
    Filter(Filter),
    /// Brightness, contrast and saturation, each -1 to 1 with 0 leaving
    /// the photo as it was; sharpen and blur 0 to 1.
    Adjust {
        brightness: f32,
        contrast: f32,
        saturation: f32,
        sharpen: f32,
        blur: f32,
    },
    /// A line drawn by hand through `points`, `width` a fraction of the
    /// picture's shorter side, in `color` (0xRRGGBB).
    Stroke {
        points: Vec<Spot>,
        color: u32,
        width: f32,
    },
    /// A rectangle, circle, arrow or straight line dragged from `from`
    /// to `to`, filled or only outlined (arrows and lines ignore that).
    Shape {
        kind: ShapeKind,
        from: Spot,
        to: Spot,
        color: u32,
        width: f32,
        filled: bool,
    },
    /// The area washed in see-through `color`, as a highlighter does.
    Highlight { area: Area, color: u32 },
    /// Words starting at `at`, centered on it from top to bottom, `size`
    /// a fraction of the shorter side, maybe on a dark pill.
    Text {
        at: Spot,
        text: String,
        color: u32,
        size: f32,
        pill: bool,
    },
    /// An emoji stamped centered at `at`, `size` a fraction of the
    /// shorter side.
    Stamp { at: Spot, emoji: String, size: f32 },
    /// A numbered disc centered at `at`, `size` its diameter as a
    /// fraction of the shorter side.
    Marker {
        at: Spot,
        number: u32,
        color: u32,
        size: f32,
    },
    /// The area hidden behind big squares.
    Pixelate(Area),
    /// Big squares brushed along `points`, `width` the brush's diameter
    /// as a fraction of the shorter side.
    MosaicStroke { points: Vec<Spot>, width: f32 },
    /// A frame of `color` inside the edges, `width` a fraction of the
    /// shorter side.
    Border { color: u32, width: f32 },
    /// Words small in one corner (0 top left, 1 top right, 2 bottom
    /// left, 3 bottom right), `opacity` opaque.
    Watermark {
        text: String,
        corner: u8,
        opacity: f32,
    },
}

/// How big the squares hiding part of a photo are, as a fraction of its
/// shorter side: big enough that writing under them cannot be read.
const SQUARE: f32 = 0.025;

/// The picture `image` becomes after `ops`.
pub(crate) fn apply(mut image: RgbaImage, ops: &[Op], fonts: &Fonts) -> RgbaImage {
    for op in ops {
        image = step(image, op, fonts);
    }
    image
}

fn step(mut image: RgbaImage, op: &Op, fonts: &Fonts) -> RgbaImage {
    let (width, height) = image.dimensions();
    let shorter = float(width.min(height));
    let at = |spot: &Spot| (spot.x * float(width), spot.y * float(height));
    match op {
        Op::Rotate => imageops::rotate90(&image),
        Op::Flip => imageops::flip_horizontal(&image),
        Op::FlipV => imageops::flip_vertical(&image),
        Op::Straighten(degrees) => straighten(&image, *degrees),
        Op::Crop(area) => {
            let (x, y, w, h) = area.pixels(width, height);
            imageops::crop_imm(&image, x, y, w, h).to_image()
        }
        Op::Filter(filter) => {
            filter_image(&mut image, *filter);
            image
        }
        Op::Adjust {
            brightness,
            contrast,
            saturation,
            sharpen,
            blur,
        } => adjust(&image, *brightness, *contrast, *saturation, *sharpen, *blur),
        Op::Stroke {
            points,
            color,
            width: line,
        } => {
            let points: Vec<(f32, f32)> = points.iter().map(at).collect();
            burn::stroke(&mut image, &points, *color, line * shorter);
            image
        }
        Op::Shape {
            kind,
            from,
            to,
            color,
            width: line,
            filled,
        } => {
            let (from, to) = (at(from), at(to));
            let rect = (
                from.0.min(to.0),
                from.1.min(to.1),
                (to.0 - from.0).abs(),
                (to.1 - from.1).abs(),
            );
            match kind {
                ShapeKind::Rectangle => {
                    burn::rect(&mut image, rect, *color, line * shorter, *filled, 1.0);
                }
                ShapeKind::Circle => {
                    burn::ellipse(&mut image, rect, *color, line * shorter, *filled);
                }
                ShapeKind::Arrow => burn::arrow(&mut image, from, to, *color, line * shorter),
                ShapeKind::Line => {
                    burn::stroke(&mut image, &[from, to], *color, line * shorter);
                }
            }
            image
        }
        Op::Highlight { area, color } => {
            let (x, y, w, h) = area.pixels(width, height);
            burn::rect(
                &mut image,
                (float(x), float(y), float(w), float(h)),
                *color,
                0.0,
                true,
                0.38,
            );
            image
        }
        Op::Text {
            at: spot,
            text,
            color,
            size,
            pill,
        } => {
            burn::text_styled(
                &mut image,
                at(spot),
                text,
                *color,
                size * shorter,
                fonts,
                Anchor::Start,
                *pill,
                1.0,
            );
            image
        }
        Op::Stamp {
            at: spot,
            emoji,
            size,
        } => {
            burn::text_styled(
                &mut image,
                at(spot),
                emoji,
                0x00ff_ffff,
                size * shorter,
                fonts,
                Anchor::Center,
                false,
                1.0,
            );
            image
        }
        Op::Marker {
            at: spot,
            number,
            color,
            size,
        } => {
            burn::marker(
                &mut image,
                at(spot),
                size * shorter / 2.0,
                *color,
                *number,
                fonts,
            );
            image
        }
        Op::Pixelate(area) => {
            let square = whole(SQUARE * shorter).max(4);
            pixelate(&mut image, area.pixels(width, height), square);
            image
        }
        Op::MosaicStroke {
            points,
            width: brush,
        } => {
            mosaic_stroke(&mut image, points, brush * shorter);
            image
        }
        Op::Border {
            color,
            width: frame,
        } => {
            border(&mut image, *color, whole(frame * shorter).max(1));
            image
        }
        Op::Watermark {
            text,
            corner,
            opacity,
        } => {
            burn::watermark(&mut image, text, *corner, *opacity, fonts);
            image
        }
    }
}

/// Fills each `square`-sided block of the rectangle with its average.
fn pixelate(image: &mut RgbaImage, (x, y, w, h): (u32, u32, u32, u32), square: u32) {
    for top in (y..y + h).step_by(square as usize) {
        for left in (x..x + w).step_by(square as usize) {
            let right = (left + square).min(x + w);
            let bottom = (top + square).min(y + h);
            let mut sum = [0u64; 4];
            for py in top..bottom {
                for px in left..right {
                    for (total, channel) in sum.iter_mut().zip(image.get_pixel(px, py).0) {
                        *total += u64::from(channel);
                    }
                }
            }
            let count = u64::from((right - left) * (bottom - top));
            let average = Rgba(sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX)));
            for py in top..bottom {
                for px in left..right {
                    image.put_pixel(px, py, average);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::super::burn::Fonts;
    use super::{Area, Filter, Op, ShapeKind, Spot, apply, erased};

    /// A picture whose left half is black and right half white.
    fn halves(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, _| {
            if x < width / 2 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        })
    }

    #[test]
    fn turning_swaps_the_sides_and_four_turns_give_it_back() {
        let image = halves(40, 20);
        let fonts = Fonts::new();
        assert_eq!(
            apply(image.clone(), &[Op::Rotate], &fonts).dimensions(),
            (20, 40)
        );
        assert_eq!(
            apply(
                image.clone(),
                &[Op::Rotate, Op::Rotate, Op::Rotate, Op::Rotate],
                &fonts
            ),
            image
        );
    }

    #[test]
    fn flipping_mirrors_left_and_right() {
        let flipped = apply(halves(40, 20), &[Op::Flip], &Fonts::new());
        assert_eq!(flipped.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert_eq!(flipped.get_pixel(39, 0).0, [0, 0, 0, 255]);
    }

    #[test]
    fn cropping_keeps_the_area_chosen() {
        let area = Area {
            x: 0.5,
            y: 0.0,
            w: 0.5,
            h: 0.5,
        };
        let cropped = apply(halves(40, 20), &[Op::Crop(area)], &Fonts::new());
        assert_eq!(cropped.dimensions(), (20, 10));
        assert!(
            cropped
                .pixels()
                .all(|pixel| pixel.0 == [255, 255, 255, 255])
        );
    }

    #[test]
    fn steps_after_a_crop_land_on_the_cropped_picture() {
        let left = Area {
            x: 0.0,
            y: 0.0,
            w: 0.5,
            h: 1.0,
        };
        // The right half of the cropped picture is still black.
        let ops = [Op::Crop(left), Op::Flip];
        let image = apply(halves(40, 20), &ops, &Fonts::new());
        assert!(image.pixels().all(|pixel| pixel.0 == [0, 0, 0, 255]));
    }

    #[test]
    fn hiding_an_area_blends_what_was_under_it() {
        let image = RgbaImage::from_fn(200, 200, |x, y| {
            if (x + y) % 2 == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let ops = [Op::Pixelate(Area::WHOLE)];
        let hidden = apply(image, &ops, &Fonts::new());
        let first = hidden.get_pixel(0, 0).0;
        assert!((120..=135).contains(&first[0]), "{first:?}");
        assert_eq!(hidden.get_pixel(0, 0), hidden.get_pixel(3, 3));
    }

    #[test]
    fn a_line_drawn_colors_the_pixels_it_crosses() {
        let image = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
        let ops = [Op::Stroke {
            points: vec![Spot::new(0.1, 0.5), Spot::new(0.9, 0.5)],
            color: 0xff_00_00,
            width: 0.05,
        }];
        let drawn = apply(image, &ops, &Fonts::new());
        assert_eq!(drawn.get_pixel(50, 50).0, [255, 0, 0, 255]);
        assert_eq!(drawn.get_pixel(50, 10).0, [255, 255, 255, 255]);
    }

    #[test]
    fn words_written_leave_their_color_near_where_they_were_put() {
        let image = RgbaImage::from_pixel(200, 100, Rgba([255, 255, 255, 255]));
        let ops = [Op::Text {
            at: Spot::new(0.3, 0.5),
            text: "HELLO".to_owned(),
            color: 0x00_00_ff,
            size: 0.3,
            pill: false,
        }];
        let written = apply(image, &ops, &Fonts::new());
        let blue = |x0: u32, x1: u32| {
            (x0..x1)
                .flat_map(|x| (0..100).map(move |y| (x, y)))
                .filter(|&(x, y)| written.get_pixel(x, y).0 == [0, 0, 255, 255])
                .count()
        };
        assert!(
            blue(60, 160) > 50,
            "the words should start where they were put"
        );
        assert_eq!(blue(0, 50), 0);
    }

    #[test]
    fn a_shape_kept_while_spanning_grows_only_as_far_as_both_sides_allow() {
        // A square on a picture twice as wide as it is high.
        let area = Area::spanning(Spot::new(0.0, 0.0), Spot::new(1.0, 1.0), Some(1.0), 2.0);
        assert!((area.w - 0.5).abs() < 1e-6 && (area.h - 1.0).abs() < 1e-6);
        let back = Area::spanning(Spot::new(0.8, 0.8), Spot::new(0.2, 0.6), None, 1.0);
        assert!((back.x - 0.2).abs() < 1e-6 && (back.y - 0.6).abs() < 1e-6);
    }

    #[test]
    fn the_largest_area_of_a_shape_is_centered() {
        let area = Area::largest(Some(1.0), 2.0);
        assert!((area.x - 0.25).abs() < 1e-6 && (area.w - 0.5).abs() < 1e-6);
        assert_eq!(Area::largest(None, 2.0), Area::WHOLE);
    }
    #[test]
    fn filters_and_adjustment_change_every_pixel() {
        let image = RgbaImage::from_pixel(10, 10, Rgba([100, 150, 200, 255]));
        let fonts = Fonts::new();
        let inverted = apply(image.clone(), &[Op::Filter(Filter::Invert)], &fonts);
        assert_eq!(inverted.get_pixel(0, 0).0, [155, 105, 55, 255]);
        let gray = apply(image.clone(), &[Op::Filter(Filter::Grayscale)], &fonts);
        let [r, g, b, _] = gray.get_pixel(0, 0).0;
        assert!(r == g && g == b);
        let brighter = apply(
            image,
            &[Op::Adjust {
                brightness: 0.4,
                contrast: 0.0,
                saturation: 0.0,
                sharpen: 0.0,
                blur: 0.0,
            }],
            &fonts,
        );
        assert!(brighter.get_pixel(0, 0).0[0] > 100);
    }

    #[test]
    fn shapes_highlight_and_border_paint_where_dragged() {
        let image = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
        let fonts = Fonts::new();
        let rect = apply(
            image.clone(),
            &[Op::Shape {
                kind: ShapeKind::Rectangle,
                from: Spot::new(0.1, 0.1),
                to: Spot::new(0.5, 0.5),
                color: 0xff_00_00,
                width: 0.02,
                filled: true,
            }],
            &fonts,
        );
        assert_eq!(rect.get_pixel(30, 30).0, [255, 0, 0, 255]);
        assert_eq!(rect.get_pixel(90, 90).0, [255, 255, 255, 255]);
        let washed = apply(
            image.clone(),
            &[Op::Highlight {
                area: Area {
                    x: 0.0,
                    y: 0.0,
                    w: 0.5,
                    h: 1.0,
                },
                color: 0xff_ff_00,
            }],
            &fonts,
        );
        assert!(washed.get_pixel(10, 50).0[2] < 255, "highlight tints");
        assert_eq!(washed.get_pixel(90, 50).0, [255, 255, 255, 255]);
        let framed = apply(
            image,
            &[Op::Border {
                color: 0x00_00_00,
                width: 0.1,
            }],
            &fonts,
        );
        assert_eq!(framed.get_pixel(2, 50).0, [0, 0, 0, 255]);
        assert_eq!(framed.get_pixel(50, 50).0, [255, 255, 255, 255]);
    }

    #[test]
    fn straightening_grows_the_canvas_and_the_eraser_lifts_marks() {
        let image = RgbaImage::from_pixel(100, 50, Rgba([255, 255, 255, 255]));
        let turned = apply(image, &[Op::Straighten(10.0)], &Fonts::new());
        assert!(turned.width() > 100 && turned.height() > 50);
        let ops = vec![
            Op::Stroke {
                points: vec![Spot::new(0.1, 0.5), Spot::new(0.9, 0.5)],
                color: 0xff_00_00,
                width: 0.02,
            },
            Op::Rotate,
        ];
        let left = erased(&ops, &[Spot::new(0.5, 0.5)], 0.03);
        assert_eq!(left, vec![Op::Rotate], "the mark goes, the turn stays");
    }
}
