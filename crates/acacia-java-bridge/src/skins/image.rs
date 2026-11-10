//! Bedrock skin and cape pixels → what Java draws: 64x64 (or 64x32) skins and 64x32 capes.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use acacia_bot::state::SkinTexture;

/// Java skins are 64 wide, capes 64x32.
const JAVA_WIDTH: u32 = 64;
/// Bedrock's HD skins stop at 512; anything larger is refused before it is scanned or copied.
const MAX_SIDE: u32 = 512;

/// A finished texture ready to be encoded.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.width, self.height, &self.rgba).hash(&mut hasher);
        hasher.finish()
    }
}

/// 64x64 or 64x32 as is, a 64-multiple square box-filtered to 64x64. `None` for odd sizes and for an all-transparent
/// image (a persona skin that was never baked).
pub fn java_skin(t: &SkinTexture) -> Option<Image> {
    let image = match (t.width, t.height) {
        (JAVA_WIDTH, 64 | 32) => Image { width: t.width, height: t.height, rgba: t.rgba.clone() },
        (w, h) if w == h && fits(w) => scaled(t, JAVA_WIDTH, JAVA_WIDTH),
        _ => return None,
    };
    visible(&image).then_some(image)
}

/// 64x32 or a 64-multiple of it, box-filtered to 64x32.
pub fn java_cape(t: &SkinTexture) -> Option<Image> {
    let image = match (t.width, t.height) {
        (JAVA_WIDTH, 32) => Image { width: t.width, height: t.height, rgba: t.rgba.clone() },
        (w, h) if h * 2 == w && fits(w) => scaled(t, JAVA_WIDTH, JAVA_WIDTH / 2),
        _ => return None,
    };
    visible(&image).then_some(image)
}

fn fits(width: u32) -> bool {
    width % JAVA_WIDTH == 0 && width <= MAX_SIDE
}

fn visible(image: &Image) -> bool {
    image.rgba.chunks_exact(4).any(|p| p[3] != 0)
}

fn scaled(t: &SkinTexture, width: u32, height: u32) -> Image {
    Image { width, height, rgba: downscale(&t.rgba, t.width, width, height) }
}

/// Averages `width / out_width` square blocks, weighting colour by alpha so transparent pixels don't darken the edges.
pub(super) fn downscale(rgba: &[u8], width: u32, out_width: u32, out_height: u32) -> Vec<u8> {
    let factor = (width / out_width) as usize;
    let (width, out_width, out_height) = (width as usize, out_width as usize, out_height as usize);
    let mut out = Vec::with_capacity(out_width * out_height * 4);
    for y in 0..out_height {
        for x in 0..out_width {
            let mut sum = [0u32; 3];
            let mut alpha = 0u32;
            for (dy, dx) in (0..factor).flat_map(|dy| (0..factor).map(move |dx| (dy, dx))) {
                let i = ((y * factor + dy) * width + x * factor + dx) * 4;
                let a = u32::from(rgba[i + 3]);
                (0..3).for_each(|c| sum[c] += u32::from(rgba[i + c]) * a);
                alpha += a;
            }
            let area = (factor * factor) as u32;
            out.extend((0..3).map(|c| if alpha == 0 { 0 } else { (sum[c] / alpha) as u8 }));
            out.push((alpha / area) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(width: u32, height: u32, pixel: [u8; 4]) -> SkinTexture {
        SkinTexture { width, height, rgba: pixel.repeat((width * height) as usize) }
    }

    #[test]
    fn downscale_halves_and_ignores_transparent_pixels() {
        let rgba = [200, 100, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(downscale(&rgba, 2, 1, 1), vec![200, 100, 0, 63]);
    }

    #[test]
    fn skins_keep_java_sizes_and_shrink_hd_squares() {
        assert_eq!(java_skin(&texture(64, 32, [1, 2, 3, 255])).map(|i| (i.width, i.height)), Some((64, 32)));
        let hd = java_skin(&texture(128, 128, [9, 8, 7, 255])).unwrap();
        assert_eq!((hd.width, hd.height, &hd.rgba[..4]), (64, 64, &[9, 8, 7, 255][..]));
    }

    #[test]
    fn odd_oversized_and_blank_skins_are_refused() {
        assert!(java_skin(&texture(100, 100, [1, 1, 1, 255])).is_none());
        assert!(java_skin(&texture(128, 64, [1, 1, 1, 255])).is_none());
        assert!(java_skin(&texture(1024, 1024, [1, 1, 1, 255])).is_none());
        assert!(java_skin(&texture(64, 64, [9, 9, 9, 0])).is_none());
    }

    #[test]
    fn capes_are_64x32_or_a_multiple() {
        assert_eq!(java_cape(&texture(64, 32, [1, 1, 1, 255])).map(|i| (i.width, i.height)), Some((64, 32)));
        assert_eq!(java_cape(&texture(256, 128, [1, 1, 1, 255])).map(|i| (i.width, i.height)), Some((64, 32)));
        assert!(java_cape(&texture(64, 64, [1, 1, 1, 255])).is_none());
        assert!(java_cape(&texture(1024, 512, [1, 1, 1, 255])).is_none());
        assert!(java_cape(&texture(64, 32, [0, 0, 0, 0])).is_none());
    }

    #[test]
    fn hash_follows_the_pixels() {
        let a = java_skin(&texture(64, 64, [1, 1, 1, 255])).unwrap();
        let b = java_skin(&texture(64, 64, [1, 1, 2, 255])).unwrap();
        assert_ne!(a.hash(), b.hash());
    }
}
