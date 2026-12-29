//! Two separable box filters approximate a soft falloff. The moving sums
//! keep work linear even when the radius spans the entire picture.
use image::RgbaImage;

pub(super) fn soften(mut pixels: RgbaImage, share: f32) -> RgbaImage {
    if share == 0. {
        return pixels;
    }
    let (w, h) = pixels.dimensions();
    let radius = ((w.max(h) as f32 * share * 0.5).round() as usize).max(1);
    let mut scratch = vec![0; pixels.len()];
    for _ in 0..2 {
        transpose_blur(&pixels, &mut scratch, w as usize, radius);
        transpose_blur(&scratch, &mut pixels, h as usize, radius);
    }
    pixels
}

fn transpose_blur(src: &[u8], dst: &mut [u8], width: usize, radius: usize) {
    let height = src.len() / 4 / width;
    for (y, row) in src.chunks_exact(width * 4).enumerate() {
        let mut sum = [0u32; 4];
        let mut right = 0;
        for x in 0..width {
            let left = x.saturating_sub(radius);
            while right < (x + radius + 1).min(width) {
                for i in 0..4 {
                    sum[i] += u32::from(row[right * 4 + i]);
                }
                right += 1;
            }
            let count = (right - left) as u32;
            for i in 0..4 {
                if x > radius {
                    sum[i] -= u32::from(row[(left - 1) * 4 + i]);
                }
                dst[(x * height + y) * 4 + i] = ((sum[i] + count / 2) / count) as u8;
            }
        }
    }
}

#[test]
fn blurred_pixels_mix_at_an_edge_even_on_a_one_row_image() {
    let sharp = RgbaImage::from_fn(32, 1, |x, _| image::Rgba([if x < 16 { 0 } else { 255 }; 4]));
    assert_eq!(soften(sharp.clone(), 0.), sharp);
    let blurred = soften(sharp, 0.25);
    assert!(blurred[(15, 0)][0] > 60 && blurred[(16, 0)][0] < 190);
    assert_eq!(blurred[(0, 0)][0], 0);
    assert_eq!(blurred[(31, 0)][0], 255);
}
