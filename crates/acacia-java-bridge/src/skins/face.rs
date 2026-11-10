//! Persona animated faces: Bedrock sends the head's face as a separate texture of square frames stacked top to bottom
//! (`PlayerSkin::face`). Java has no animation, so the first frame is box-filtered onto the head's front face (8x8
//! at 8,8 of a 64-wide skin) wherever it is not transparent. Not checked against a real animated-face skin.

use acacia_bot::state::SkinTexture;

use super::image::{Image, downscale};

const FACE_X: usize = 8;
const FACE_Y: usize = 8;
const FACE_SIZE: u32 = 8;

/// Draws the first frame of `face` over the front of the head in `skin` (64 wide). Frames that are not square, or
/// whose side is not a multiple of 8, are ignored.
pub fn overlay_first_frame(skin: &mut Image, face: &SkinTexture) {
    let side = face.width;
    if skin.width != 64 || side == 0 || side % FACE_SIZE != 0 || face.height < side || face.rgba.len() != (face.width * face.height * 4) as usize {
        return;
    }
    let frame = &face.rgba[..(side * side * 4) as usize];
    let small = downscale(frame, side, FACE_SIZE, FACE_SIZE);
    for y in 0..FACE_SIZE as usize {
        for x in 0..FACE_SIZE as usize {
            let src = (y * FACE_SIZE as usize + x) * 4;
            let dst = ((FACE_Y + y) * skin.width as usize + FACE_X + x) * 4;
            blend(&mut skin.rgba[dst..dst + 4], &small[src..src + 4]);
        }
    }
}

/// `over` on `under` (straight alpha); the result is opaque whenever `under` is, as the Java base layer needs.
fn blend(under: &mut [u8], over: &[u8]) {
    let a = u32::from(over[3]);
    if a == 0 {
        return;
    }
    let ua = u32::from(under[3]);
    for c in 0..3 {
        under[c] = ((u32::from(over[c]) * a + u32::from(under[c]) * (255 - a) * ua / 255) / (a + (255 - a) * ua / 255).max(1)) as u8;
    }
    under[3] = (a + (255 - a) * ua / 255) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin() -> Image {
        Image { width: 64, height: 64, rgba: [10, 20, 30, 255].repeat(64 * 64) }
    }

    fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
        let i = (y * image.width as usize + x) * 4;
        image.rgba[i..i + 4].try_into().unwrap()
    }

    #[test]
    fn first_frame_covers_the_face_only() {
        let mut image = skin();
        let mut rgba = [200, 0, 0, 255].repeat(16 * 16);
        rgba.extend([0, 200, 0, 255].repeat(16 * 16));
        overlay_first_frame(&mut image, &SkinTexture { width: 16, height: 32, rgba });
        assert_eq!(pixel(&image, 8, 8), [200, 0, 0, 255]);
        assert_eq!(pixel(&image, 15, 15), [200, 0, 0, 255]);
        assert_eq!(pixel(&image, 7, 8), [10, 20, 30, 255]);
        assert_eq!(pixel(&image, 16, 8), [10, 20, 30, 255]);
    }

    #[test]
    fn transparent_pixels_keep_the_skin_and_half_alpha_mixes() {
        let mut image = skin();
        let mut rgba = [0, 0, 0, 0].repeat(16 * 16);
        rgba[0..4].copy_from_slice(&[255, 255, 255, 255]);
        overlay_first_frame(&mut image, &SkinTexture { width: 16, height: 16, rgba });
        assert_eq!(pixel(&image, 9, 9), [10, 20, 30, 255]);
        let mut half = skin();
        overlay_first_frame(&mut half, &SkinTexture { width: 8, height: 8, rgba: [210, 210, 210, 128].repeat(64) });
        let p = pixel(&half, 8, 8);
        assert_eq!(p[3], 255);
        assert!(p[0] > 100 && p[0] < 130, "{p:?}");
    }

    #[test]
    fn odd_frames_are_ignored() {
        let mut image = skin();
        overlay_first_frame(&mut image, &SkinTexture { width: 12, height: 12, rgba: [255; 12 * 12 * 4].to_vec() });
        overlay_first_frame(&mut image, &SkinTexture { width: 16, height: 8, rgba: [255; 16 * 8 * 4].to_vec() });
        assert_eq!(pixel(&image, 8, 8), [10, 20, 30, 255]);
    }
}
