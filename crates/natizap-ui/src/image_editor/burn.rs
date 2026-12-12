//! Lines and words drawn into a photo's pixels, smooth-edged, through the
//! SVG renderer GPUI already carries.

use std::fmt::Write as _;
use std::sync::Arc;

use crate::PICTURE_FONTS;
use crate::theme::{EMOJI_FONT, UI_FONT};
use image::RgbaImage;
use resvg::tiny_skia::{self, LineCap, LineJoin, Paint, Pixmap, Stroke, Transform};
use resvg::usvg::{self, fontdb};

use super::edit::{float, whole};

/// The typefaces words are written into photos in.
#[derive(Debug, Clone)]
pub(crate) struct Fonts(Arc<fontdb::Database>);

impl Fonts {
    pub(crate) fn new() -> Self {
        let mut database = fontdb::Database::new();
        for bytes in PICTURE_FONTS {
            database.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
        }
        Self(Arc::new(database))
    }
}

/// Draws a line through `points` (in pixels), `width` pixels wide, round
/// at its ends and bends.
pub(crate) fn stroke(image: &mut RgbaImage, points: &[(f32, f32)], color: u32, width: f32) {
    let Some(&(first_x, first_y)) = points.first() else {
        return;
    };
    let reach = width / 2.0 + 1.0;
    let (mut left, mut top, mut right, mut bottom) = (first_x, first_y, first_x, first_y);
    for &(x, y) in points {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    let Some(patch) = Patch::around(
        image,
        left - reach,
        top - reach,
        right + reach,
        bottom + reach,
    ) else {
        return;
    };
    let mut line = tiny_skia::PathBuilder::new();
    line.move_to(first_x, first_y);
    if points.len() == 1 {
        // A click leaves a dot: a line too short to see, with round ends.
        line.line_to(first_x + 0.01, first_y);
    }
    for &(x, y) in &points[1..] {
        line.line_to(x, y);
    }
    let Some(line) = line.finish() else {
        return;
    };
    let mut pixmap = patch.pixmap;
    pixmap.stroke_path(
        &line,
        &paint(color),
        &Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        },
        patch.offset,
        None,
    );
    blend(image, &pixmap, patch.left, patch.top);
}

/// The part of a picture something is drawn on: a transparent pixmap no
/// bigger than what it covers, so a stroke on a large photo does not take
/// a second photo's worth of memory.
struct Patch {
    pixmap: Pixmap,
    left: u32,
    top: u32,
    /// Moves drawing from the picture's pixels onto the patch's.
    offset: Transform,
}

impl Patch {
    fn around(image: &RgbaImage, left: f32, top: f32, right: f32, bottom: f32) -> Option<Self> {
        let (width, height) = image.dimensions();
        let clamp = |value: f32, most: u32| value.max(0.0).min(float(most));
        let (left, top) = (clamp(left, width).floor(), clamp(top, height).floor());
        let (right, bottom) = (clamp(right, width).ceil(), clamp(bottom, height).ceil());
        let pixmap = Pixmap::new(whole(right - left), whole(bottom - top))?;
        Some(Self {
            pixmap,
            left: whole(left),
            top: whole(top),
            offset: Transform::from_translate(-left, -top),
        })
    }
}

fn paint(color: u32) -> Paint<'static> {
    let [_, red, green, blue] = color.to_be_bytes();
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, 255);
    paint.anti_alias = true;
    paint
}

/// Lays `pixmap` over the picture with its top left corner at `left`,
/// `top`.
fn blend(image: &mut RgbaImage, pixmap: &Pixmap, left: u32, top: u32) {
    let width = pixmap.width();
    for ((x, y), source) in (0..pixmap.height())
        .flat_map(|y| (0..width).map(move |x| (left + x, top + y)))
        .zip(pixmap.pixels())
    {
        let alpha = source.alpha();
        if alpha == 0 {
            continue;
        }
        let Some(pixel) = image.get_pixel_mut_checked(x, y) else {
            continue;
        };
        // The pixmap's colors are already multiplied by their alpha.
        let over = |premultiplied: u8, under: u8| {
            let mixed = u32::from(premultiplied) + u32::from(under) * u32::from(255 - alpha) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        let [red, green, blue, under_alpha] = pixel.0;
        pixel.0 = [
            over(source.red(), red),
            over(source.green(), green),
            over(source.blue(), blue),
            over(alpha, under_alpha),
        ];
    }
}

/// Where words sit against the point they are put at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchor {
    Start,
    Center,
    End,
}

impl Anchor {
    fn svg(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "middle",
            Self::End => "end",
        }
    }
}

/// The words `text` as SVG text at `start`, escaped.
fn text_svg(
    start: (f32, f32),
    text: &str,
    color: u32,
    size: f32,
    anchor: Anchor,
    alpha: f32,
) -> String {
    let mut svg = format!(
        "<text x=\"{}\" y=\"{}\" font-family=\"{UI_FONT}, {EMOJI_FONT}\" font-weight=\"700\" \
         font-size=\"{size}\" fill=\"#{color:06x}\" fill-opacity=\"{alpha}\" text-anchor=\"{}\" \
         dominant-baseline=\"central\" xml:space=\"preserve\">",
        start.0,
        start.1,
        anchor.svg()
    );
    for character in text.chars() {
        match character {
            '&' => svg.push_str("&amp;"),
            '<' => svg.push_str("&lt;"),
            '>' => svg.push_str("&gt;"),
            other => {
                let _ = svg.write_char(other);
            }
        }
    }
    svg.push_str("</text>");
    svg
}

/// Renders the SVG `body` (in picture pixels) over `image`, on a patch no
/// bigger than `bounds` (left, top, right, bottom).
fn render_svg(
    image: &mut RgbaImage,
    body: &str,
    bounds: (f32, f32, f32, f32),
    fonts: Option<&Fonts>,
) {
    let (width, height) = image.dimensions();
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\">{body}</svg>"
    );
    let options = usvg::Options {
        fontdb: fonts.map_or_else(
            || Arc::new(fontdb::Database::new()),
            |fonts| Arc::clone(&fonts.0),
        ),
        font_family: UI_FONT.to_owned(),
        ..usvg::Options::default()
    };
    let tree = match usvg::Tree::from_str(&svg, &options) {
        Ok(tree) => tree,
        Err(error) => {
            tracing::warn!(%error, "could not lay out a mark drawn on a photo");
            return;
        }
    };
    let Some(patch) = Patch::around(
        image,
        bounds.0 - 1.0,
        bounds.1 - 1.0,
        bounds.2 + 1.0,
        bounds.3 + 1.0,
    ) else {
        return;
    };
    let mut pixmap = patch.pixmap;
    resvg::render(&tree, patch.offset, &mut pixmap.as_mut());
    blend(image, &pixmap, patch.left, patch.top);
}

/// Words with the choices the editor offers: anchored at `start`, maybe on
/// a dark pill behind them, maybe see-through.
#[expect(
    clippy::too_many_arguments,
    reason = "the choices one piece of writing is drawn with"
)]
pub(crate) fn text_styled(
    image: &mut RgbaImage,
    start: (f32, f32),
    text: &str,
    color: u32,
    size: f32,
    fonts: &Fonts,
    anchor: Anchor,
    pill: bool,
    alpha: f32,
) {
    let body = text_svg(start, text, color, size, anchor, alpha);
    // Measure first, so the patch and the pill hug the words.
    let (width, height) = image.dimensions();
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\">{body}</svg>"
    );
    let options = usvg::Options {
        fontdb: Arc::clone(&fonts.0),
        font_family: UI_FONT.to_owned(),
        ..usvg::Options::default()
    };
    let bounds = match usvg::Tree::from_str(&svg, &options) {
        Ok(tree) => tree.root().abs_layer_bounding_box(),
        Err(error) => {
            tracing::warn!(%error, "could not lay out words written on a photo");
            return;
        }
    };
    let pad = size * 0.35;
    let body = if pill {
        format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" \
             fill=\"#000000\" fill-opacity=\"0.55\"/>{body}",
            bounds.left() - pad,
            bounds.top() - pad * 0.6,
            bounds.width() + pad * 2.0,
            bounds.height() + pad * 1.2,
            size * 0.45,
        )
    } else {
        body
    };
    render_svg(
        image,
        &body,
        (
            bounds.left() - pad,
            bounds.top() - pad,
            bounds.right() + pad,
            bounds.bottom() + pad,
        ),
        Some(fonts),
    );
}

/// A rectangle (left, top, width, height in pixels), filled or outlined,
/// `alpha` opaque: a highlight is a filled one see-through.
pub(crate) fn rect(
    image: &mut RgbaImage,
    (x, y, w, h): (f32, f32, f32, f32),
    color: u32,
    width: f32,
    filled: bool,
    alpha: f32,
) {
    let paint = if filled {
        format!("fill=\"#{color:06x}\" fill-opacity=\"{alpha}\"")
    } else {
        format!(
            "fill=\"none\" stroke=\"#{color:06x}\" stroke-opacity=\"{alpha}\" stroke-width=\"{width}\""
        )
    };
    let body = format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" {paint}/>");
    let reach = width / 2.0 + 1.0;
    render_svg(
        image,
        &body,
        (x - reach, y - reach, x + w + reach, y + h + reach),
        None,
    );
}

/// An ellipse inside the rectangle (left, top, width, height), filled or
/// outlined.
pub(crate) fn ellipse(
    image: &mut RgbaImage,
    (x, y, w, h): (f32, f32, f32, f32),
    color: u32,
    width: f32,
    filled: bool,
) {
    let paint = if filled {
        format!("fill=\"#{color:06x}\"")
    } else {
        format!("fill=\"none\" stroke=\"#{color:06x}\" stroke-width=\"{width}\"")
    };
    let body = format!(
        "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {paint}/>",
        x + w / 2.0,
        y + h / 2.0,
        w / 2.0,
        h / 2.0
    );
    let reach = width / 2.0 + 1.0;
    render_svg(
        image,
        &body,
        (x - reach, y - reach, x + w + reach, y + h + reach),
        None,
    );
}

/// An arrow from `from` to `to` (pixels), its head sized by the line's
/// `width`.
pub(crate) fn arrow(
    image: &mut RgbaImage,
    from: (f32, f32),
    to: (f32, f32),
    color: u32,
    width: f32,
) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx.hypot(dy).max(1.0);
    let (ux, uy) = (dx / length, dy / length);
    let head = (width * 4.0).max(10.0).min(length * 0.6);
    let base = (to.0 - ux * head, to.1 - uy * head);
    let side = head * 0.45;
    let left = (base.0 - uy * side, base.1 + ux * side);
    let right = (base.0 + uy * side, base.1 - ux * side);
    let body = format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#{color:06x}\" \
         stroke-width=\"{width}\" stroke-linecap=\"round\"/>\
         <polygon points=\"{},{} {},{} {},{}\" fill=\"#{color:06x}\"/>",
        from.0, from.1, base.0, base.1, to.0, to.1, left.0, left.1, right.0, right.1
    );
    let reach = head + width;
    render_svg(
        image,
        &body,
        (
            from.0.min(to.0) - reach,
            from.1.min(to.1) - reach,
            from.0.max(to.0) + reach,
            from.1.max(to.1) + reach,
        ),
        None,
    );
}

/// A numbered marker: a filled circle at `center` (pixels) of `radius`,
/// the number in white on it.
pub(crate) fn marker(
    image: &mut RgbaImage,
    center: (f32, f32),
    radius: f32,
    color: u32,
    number: u32,
    fonts: &Fonts,
) {
    let body = format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"{radius}\" fill=\"#{color:06x}\" \
         stroke=\"#ffffff\" stroke-width=\"{}\"/>{}",
        center.0,
        center.1,
        (radius * 0.12).max(1.5),
        text_svg(
            center,
            &number.to_string(),
            0x00ff_ffff,
            radius * 1.15,
            Anchor::Center,
            1.0
        )
    );
    render_svg(
        image,
        &body,
        (
            center.0 - radius - 2.0,
            center.1 - radius - 2.0,
            center.0 + radius + 2.0,
            center.1 + radius + 2.0,
        ),
        Some(fonts),
    );
}

/// `text` written small in one corner of the photo (0 top left, 1 top
/// right, 2 bottom left, 3 bottom right), white with a dark edge so it
/// reads on anything, `opacity` opaque.
pub(crate) fn watermark(
    image: &mut RgbaImage,
    text: &str,
    corner: u8,
    opacity: f32,
    fonts: &Fonts,
) {
    let (width, height) = image.dimensions();
    let shorter = float(width.min(height));
    let size = (shorter * 0.045).max(10.0);
    let margin = shorter * 0.03 + size * 0.5;
    let (x, anchor) = if corner % 2 == 1 {
        (float(width) - margin, Anchor::End)
    } else {
        (margin, Anchor::Start)
    };
    let y = if corner >= 2 {
        float(height) - margin
    } else {
        margin
    };
    let mut body = text_svg((x, y), text, 0x00ff_ffff, size, anchor, opacity);
    // A dark edge under the white, at half the opacity.
    body = body.replace(
        "xml:space=\"preserve\">",
        &format!(
            "stroke=\"#000000\" stroke-opacity=\"{}\" stroke-width=\"{}\" \
             paint-order=\"stroke\" xml:space=\"preserve\">",
            opacity * 0.6,
            (size * 0.08).max(1.0)
        ),
    );
    render_svg(
        image,
        &body,
        (0.0, y - size, float(width), y + size),
        Some(fonts),
    );
}
