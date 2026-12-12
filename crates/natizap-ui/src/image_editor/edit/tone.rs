//! What is done to the whole photo, or brushed over it: turning it a
//! little, filters, brightness and the like, mosaic squares and a frame.

use image::{Rgba, RgbaImage, imageops};

use super::{Filter, Spot, float, whole};

/// `image` turned by `degrees`, on a canvas grown to hold it, the new
/// corners white.
pub(super) fn straighten(image: &RgbaImage, degrees: f32) -> RgbaImage {
    let (width, height) = image.dimensions();
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    let grown_w = whole(float(width) * cos + float(height) * sin).max(1);
    let grown_h = whole(float(width) * sin + float(height) * cos).max(1);
    let (sin, cos) = degrees.to_radians().sin_cos();
    RgbaImage::from_fn(grown_w, grown_h, |x, y| {
        // Where this pixel sat before the turn, about the centers.
        let dx = float(x) - float(grown_w) / 2.0;
        let dy = float(y) - float(grown_h) / 2.0;
        let source_x = dx * cos + dy * sin + float(width) / 2.0;
        let source_y = -dx * sin + dy * cos + float(height) / 2.0;
        sample(image, source_x, source_y)
    })
}

/// The color at (`x`, `y`) in `image`, smoothed between pixels, white
/// outside it.
fn sample(image: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let (width, height) = image.dimensions();
    if x < 0.0 || y < 0.0 || x > float(width - 1) || y > float(height - 1) {
        return Rgba([255, 255, 255, 255]);
    }
    let (left, top) = (
        whole(x.floor()).min(width - 1),
        whole(y.floor()).min(height - 1),
    );
    let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
    let (fx, fy) = (x - float(left), y - float(top));
    let mix = |a: u8, b: u8, c: u8, d: u8| {
        let value = float(u32::from(a)) * (1.0 - fx) * (1.0 - fy)
            + float(u32::from(b)) * fx * (1.0 - fy)
            + float(u32::from(c)) * (1.0 - fx) * fy
            + float(u32::from(d)) * fx * fy;
        u8::try_from(whole(value)).unwrap_or(u8::MAX)
    };
    let (a, b) = (image.get_pixel(left, top).0, image.get_pixel(right, top).0);
    let (c, d) = (
        image.get_pixel(left, bottom).0,
        image.get_pixel(right, bottom).0,
    );
    Rgba([
        mix(a[0], b[0], c[0], d[0]),
        mix(a[1], b[1], c[1], d[1]),
        mix(a[2], b[2], c[2], d[2]),
        mix(a[3], b[3], c[3], d[3]),
    ])
}

pub(super) fn filter_image(image: &mut RgbaImage, filter: Filter) {
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let (r, g, b) = (
            float(u32::from(red)),
            float(u32::from(green)),
            float(u32::from(blue)),
        );
        let byte = |value: f32| u8::try_from(whole(value.clamp(0.0, 255.0))).unwrap_or(u8::MAX);
        pixel.0 = match filter {
            Filter::Grayscale => {
                let gray = byte(0.299 * r + 0.587 * g + 0.114 * b);
                [gray, gray, gray, alpha]
            }
            Filter::Sepia => [
                byte(0.393 * r + 0.769 * g + 0.189 * b),
                byte(0.349 * r + 0.686 * g + 0.168 * b),
                byte(0.272 * r + 0.534 * g + 0.131 * b),
                alpha,
            ],
            Filter::Invert => [255 - red, 255 - green, 255 - blue, alpha],
        };
    }
}

/// Brightness, contrast and saturation per pixel, then blur, then
/// sharpening, each only as far as asked.
pub(super) fn adjust(
    image: &RgbaImage,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    sharpen: f32,
    blur: f32,
) -> RgbaImage {
    let mut image = image.clone();
    if brightness != 0.0 || contrast != 0.0 || saturation != 0.0 {
        for pixel in image.pixels_mut() {
            let [red, green, blue, alpha] = pixel.0;
            let tone = |value: u8| {
                ((float(u32::from(value)) / 255.0 - 0.5) * (1.0 + contrast)
                    + 0.5
                    + brightness * 0.5)
                    * 255.0
            };
            let (r, g, b) = (tone(red), tone(green), tone(blue));
            let gray = 0.299 * r + 0.587 * g + 0.114 * b;
            let byte = |value: f32| {
                u8::try_from(whole(
                    (gray + (value - gray) * (1.0 + saturation)).clamp(0.0, 255.0),
                ))
                .unwrap_or(u8::MAX)
            };
            pixel.0 = [byte(r), byte(g), byte(b), alpha];
        }
    }
    let shorter = float(image.width().min(image.height()));
    if blur > 0.0 {
        image = imageops::blur(&image, (blur * shorter * 0.008).max(0.1));
    }
    if sharpen > 0.0 {
        image = imageops::unsharpen(&image, 0.5 + sharpen * 2.0, 1);
    }
    image
}

/// Big squares brushed along `points`: each square takes the average of
/// what the photo held there before the brush passed.
pub(super) fn mosaic_stroke(image: &mut RgbaImage, points: &[Spot], brush: f32) {
    let before = image.clone();
    let (width, height) = image.dimensions();
    let square = whole(brush).max(4);
    let stamp = |image: &mut RgbaImage, spot: Spot| {
        let x = whole(spot.x * float(width)).saturating_sub(square / 2);
        let y = whole(spot.y * float(height)).saturating_sub(square / 2);
        let area = (
            x.min(width.saturating_sub(1)),
            y.min(height.saturating_sub(1)),
            square.min(width - x.min(width.saturating_sub(1))),
            square.min(height - y.min(height.saturating_sub(1))),
        );
        // Average from `before`, written into `image`.
        let (ax, ay, aw, ah) = area;
        let mut sum = [0u64; 4];
        for py in ay..ay + ah {
            for px in ax..ax + aw {
                for (total, channel) in sum.iter_mut().zip(before.get_pixel(px, py).0) {
                    *total += u64::from(channel);
                }
            }
        }
        let count = u64::from(aw * ah).max(1);
        let average = Rgba(sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX)));
        for py in ay..ay + ah {
            for px in ax..ax + aw {
                image.put_pixel(px, py, average);
            }
        }
    };
    for pair in points.windows(2) {
        let steps = whole(
            ((pair[1].x - pair[0].x) * float(width)).hypot((pair[1].y - pair[0].y) * float(height))
                / float(square / 2).max(1.0),
        )
        .max(1);
        for step in 0..=steps {
            let along = float(step) / float(steps);
            stamp(
                image,
                Spot::new(
                    pair[0].x + (pair[1].x - pair[0].x) * along,
                    pair[0].y + (pair[1].y - pair[0].y) * along,
                ),
            );
        }
    }
    if let [only] = points {
        stamp(image, *only);
    }
}

/// A frame of `color`, `frame` pixels thick, inside the edges.
pub(super) fn border(image: &mut RgbaImage, color: u32, frame: u32) {
    let [_, red, green, blue] = color.to_be_bytes();
    let paint = Rgba([red, green, blue, 255]);
    let (width, height) = image.dimensions();
    for y in 0..height {
        for x in 0..width {
            if x < frame
                || y < frame
                || x >= width.saturating_sub(frame)
                || y >= height.saturating_sub(frame)
            {
                image.put_pixel(x, y, paint);
            }
        }
    }
}
