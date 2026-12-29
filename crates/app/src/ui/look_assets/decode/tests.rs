use super::decode;

const NESTED_SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\">
        <image href=\"data:image/svg+xml;base64,PHN2Zy8+\"/></svg>";
const WIDE_SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20000\" height=\"2\"/>";

#[test]
fn s251_readers_refuse_truncated_files_oversize_headers_and_drawings_within_drawings() {
    let mut bmp = vec![0; 54];
    bmp[..2].copy_from_slice(b"BM");
    bmp[10] = 54;
    bmp[14] = 40;
    bmp[18..22].copy_from_slice(&16384u32.to_le_bytes());
    bmp[22..26].copy_from_slice(&16384u32.to_le_bytes());
    bmp[26] = 1;
    bmp[28] = 24;
    for file in [bmp.as_slice(), b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff\xe0", NESTED_SVG, WIDE_SVG] {
        let failure = decode(file, 32).err().expect("a refusal");
        assert!(!failure.said("picture").in_english().is_empty());
    }
}

#[test]
fn a_sideways_photo_keeps_its_oriented_size_when_scaled_down() {
    use image::codecs::jpeg::JpegEncoder;
    let mut jpeg = Vec::new();
    let mut pixels = vec![0u8; 32 * 16 * 3];
    for row in pixels.as_chunks_mut::<{ 32 * 3 }>().0 {
        row[..16 * 3].fill(255);
    }
    JpegEncoder::new(&mut jpeg).encode(&pixels, 32, 16, image::ExtendedColorType::Rgb8).unwrap();
    // TIFF orientation 6 turns the white left half to the top.
    jpeg.splice(2..2, *b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
    let result = decode(&jpeg, 16).unwrap();
    assert_eq!(result.original, [16., 32.]);
    assert_eq!(result.pixels.dimensions(), (8, 16));
    assert!(result.pixels[(4, 2)][0] > 240);
    assert!(result.pixels[(4, 14)][0] < 15);
}

#[test]
fn transparent_blue_does_not_enter_a_downsampled_red_edge() {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 0])
        .unwrap()
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let result = decode(bytes.get_ref(), 1).unwrap();
    let [red, _, blue, alpha] = result.pixels[(0, 0)].0;
    assert_eq!(blue, 0);
    assert_eq!(red, alpha);
    assert!(alpha.abs_diff(128) <= 1);
}
