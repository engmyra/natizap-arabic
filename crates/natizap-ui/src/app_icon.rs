//! YAYAChats' icon: the green tile, white bubble and green Y, as
//! `brand/yayachats-icon.svg` draws it. It does not follow the theme.

use std::sync::{Arc, LazyLock};

use gpui::prelude::*;
use gpui::{Image, ImageFormat, Img, img};

use crate::theme::Theme;

/// The brand icon as a picture, decoded once and shared by every place
/// that draws it.
static BRAND: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../brand/yayachats-icon-256.png").to_vec(),
    ))
});

/// YAYAChats' icon filling the square it is put in, in its own colours.
/// A picture, not an `svg()`: GPUI paints an SVG in the one colour its
/// `text_color` names, which flattened the green tile, white bubble and
/// green Y into a solid accent-coloured square.
#[must_use]
pub fn brand_icon() -> Img {
    img(BRAND.clone()).size_full().flex_none()
}

/// YAYAChats' icon, as `side`×`side` RGBA pixels. The theme is kept in
/// the signature for its callers; the brand icon is not recoloured.
#[must_use]
pub fn app_icon(_theme: Theme, side: u32) -> Vec<u8> {
    let brand = match image::load_from_memory_with_format(
        include_bytes!("../../../brand/yayachats-icon.png"),
        image::ImageFormat::Png,
    ) {
        Ok(brand) => brand,
        Err(error) => {
            // Bundled at build time, so this cannot happen with a sound
            // build; a blank icon still marks the place.
            tracing::error!(%error, "could not read the bundled app icon");
            return vec![0; (side * side * 4) as usize];
        }
    };
    brand
        .resize_exact(side, side, image::imageops::FilterType::Lanczos3)
        .into_rgba8()
        .into_raw()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::NATIVE;

    fn at(pixels: &[u8], side: u32, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * side + x) * 4) as usize;
        [
            pixels[start],
            pixels[start + 1],
            pixels[start + 2],
            pixels[start + 3],
        ]
    }

    #[test]
    fn draws_the_yayachats_icon() {
        let side = 128;
        for (name, theme) in NATIVE {
            let pixels = app_icon(theme, side);
            assert_eq!(pixels.len(), (side * side * 4) as usize, "{name}");
            // The green tile, left of the bubble.
            assert_eq!(
                at(&pixels, side, 8, side / 2),
                [0x12, 0xb8, 0x86, 255],
                "{name}: tile"
            );
            // The rounded corner stays see-through.
            assert_eq!(at(&pixels, side, 0, 0)[3], 0, "{name}: corner");
        }
    }
}
