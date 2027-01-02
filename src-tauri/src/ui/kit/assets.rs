//! Rasterized icons, images and gradients, cached because the renderer keys
//! textures by pixel identity.

use super::style::fade;
use crate::ui::icons::asset;
use gaf::{Color, RasterImage};
use image::{imageops::FilterType, DynamicImage};
use std::{cell::RefCell, collections::HashMap};

/// Icons are rasterized above their logical size so they stay sharp when the
/// display scales them.
const ICON_SCALE: f32 = 3.;

#[derive(Default)]
struct Cache {
    icons: HashMap<(String, u32, [u8; 4], u32), Option<RasterImage>>,
    images: HashMap<(String, u32), Option<RasterImage>>,
    gradients: HashMap<[[u8; 4]; 4], RasterImage>,
    /// Source and faded copy by source pixel address and alpha. Holding the
    /// source keeps its address from being reused by another image.
    faded: HashMap<(usize, u8), (RasterImage, RasterImage)>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/// Frames in one turn of a spinning icon.
pub const SPIN_STEPS: u32 = 24;

/// The icon turned by `step` of [`SPIN_STEPS`]; the renderer cannot rotate.
pub fn icon(name: &str, size: f32, color: Color, step: u32) -> Option<RasterImage> {
    let pixels = (size * ICON_SCALE).round().max(1.) as u32;
    let key = (name.to_owned(), pixels, color.channels(), step);
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .icons
            .entry(key)
            .or_insert_with(|| rasterize(name, pixels, color, step))
            .clone()
    })
}

fn rasterize(name: &str, pixels: u32, color: Color, step: u32) -> Option<RasterImage> {
    let svg = asset(&format!("bi/{name}.svg"))?;
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pixels, pixels)?;
    let size = tree.size();
    let scale = pixels as f32 / size.width().max(size.height());
    let center = pixels as f32 / 2.;
    let degrees = step as f32 * 360. / SPIN_STEPS as f32;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale)
        .post_concat(resvg::tiny_skia::Transform::from_rotate_at(
            degrees, center, center,
        ));
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let [r, g, b, a] = color.channels();
    let colored = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            let coverage = u16::from(pixel[3]) * u16::from(a) / 255;
            Color::rgba(r, g, b, coverage as u8)
        })
        .collect();
    RasterImage::new(pixels, pixels, colored).ok()
}

/// Decodes PNG or JPEG bytes.
pub fn decode(bytes: &[u8]) -> Option<RasterImage> {
    raster(image::load_from_memory(bytes).ok()?)
}

fn raster(image: DynamicImage) -> Option<RasterImage> {
    let image = image.into_rgba8();
    let (width, height) = image.dimensions();
    let pixels = image
        .pixels()
        .map(|p| Color::rgba(p.0[0], p.0[1], p.0[2], p.0[3]))
        .collect();
    RasterImage::new(width, height, pixels).ok()
}

/// An embedded asset scaled down for drawing at `size`, decoded once. The
/// sources are far larger than they are drawn.
pub fn embedded(path: &str, size: f32) -> Option<RasterImage> {
    let limit = (size * ICON_SCALE).round().max(1.) as u32;
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .images
            .entry((path.to_owned(), limit))
            .or_insert_with(|| {
                let mut image = image::load_from_memory(asset(path)?).ok()?;
                if image.width().max(image.height()) > limit {
                    image = image.resize(limit, limit, FilterType::Lanczos3);
                }
                raster(image)
            })
            .clone()
    })
}

/// The image with its alpha scaled by `opacity`.
pub fn faded(image: &RasterImage, opacity: f32) -> Option<RasterImage> {
    let alpha = (opacity.clamp(0., 1.) * 255.).round() as u8;
    let key = (image.pixels().as_ptr() as usize, alpha);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, copy)) = cache.faded.get(&key) {
            return Some(copy.clone());
        }
        if cache.faded.len() >= 256 {
            cache.faded.clear();
        }
        let pixels = image
            .pixels()
            .iter()
            .map(|color| fade(*color, f32::from(alpha) / 255.))
            .collect();
        let copy = RasterImage::new(image.width(), image.height(), pixels).ok()?;
        cache.faded.insert(key, (image.clone(), copy.clone()));
        Some(copy)
    })
}

/// A 2x2 image whose texels are the corner colors; sampled linearly between
/// texel centers it reproduces a linear gradient exactly.
pub fn gradient(corners: [Color; 4]) -> Option<RasterImage> {
    let key = corners.map(Color::channels);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(image) = cache.gradients.get(&key) {
            return Some(image.clone());
        }
        if cache.gradients.len() > 512 {
            cache.gradients.clear();
        }
        let image = RasterImage::new(2, 2, corners.to_vec()).ok()?;
        cache.gradients.insert(key, image.clone());
        Some(image)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fading_an_image_again_reuses_its_pixels() {
        let source = RasterImage::new(1, 1, vec![Color::rgba(10, 20, 30, 200)]).unwrap();
        let first = faded(&source, 0.5).unwrap();
        let again = faded(&source, 0.5).unwrap();
        assert!(std::ptr::eq(first.pixels(), again.pixels()));
        assert!(!std::ptr::eq(
            first.pixels(),
            faded(&source, 0.25).unwrap().pixels()
        ));
    }
}
