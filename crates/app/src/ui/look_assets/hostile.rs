//! The largest allowed progressive photograph, decoded under a process limit.
use super::decode;
use std::process::Command;

const KIB: u64 = 1024;
const GIB: u64 = KIB * KIB * KIB;
const CHILD: &str = "YORI_TEST_PICTURE_MEMORY";

#[test]
fn s251_progressive_photo_has_less_than_a_gibibyte_of_headroom() {
    capped("s251_progressive_photo_has_less_than_a_gibibyte_of_headroom", || {
        let bytes = progressive();
        let picture = decode::decode(&bytes, 4096).unwrap();
        assert_eq!(picture.original, [8192.; 2]);
        assert_eq!(picture.pixels.dimensions(), (4096, 4096));
        assert_eq!(picture.pixels.get_pixel(2048, 2048).0, [128, 128, 128, 255]);
    });
}

#[test]
fn s251_svg_intermediates() {
    capped("s251_svg_intermediates", || {
        // Each tile is 4096 square, within the limit on its own. The
        // fifth use exceeds the cumulative allowance.
        let painted = r##"<rect width="8" height="8" fill="url(#p)"/>"##.repeat(5);
        let repeated = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">
          <pattern id="p" patternUnits="userSpaceOnUse" width="8" height="8"><circle r="1"/></pattern>{painted}</svg>"#
        );
        assert!(decode::decode(repeated.as_bytes(), 4096).is_err());
        for body in [
            r##"<pattern id="p" patternUnits="userSpaceOnUse" width="8" height="8" patternTransform="scale(4096)"><circle r="1"/></pattern><rect width="8" height="8" fill="url(#p)"/>"##,
            r#"<g opacity=".5"><rect width="65536" height="65536"/><circle r="2"/></g>"#,
            r##"<filter id="b"><feGaussianBlur stdDeviation="10"/></filter><rect width="65536" height="65536" filter="url(#b)"/>"##,
        ] {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">{body}</svg>"#);
            assert!(decode::decode(svg.as_bytes(), 4096).is_err());
        }
    });
}

#[test]
fn s251_truncated_webp_exif() {
    capped("s251_truncated_webp_exif", || {
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x08\0\0\0\0\0\0\0\0\0".to_vec();
        let mut file = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(1, 1).write_to(&mut file, image::ImageFormat::WebP).unwrap();
        webp.extend_from_slice(&file.get_ref()[12..]);
        webp.extend_from_slice(b"EXIF\0\0\0\x60");
        let size = (webp.len() - 8) as u32;
        webp[4..8].copy_from_slice(&size.to_le_bytes());
        assert!(decode::decode(&webp, 32).is_err());
        assert!(decode::decode(file.get_ref(), 32).is_ok());
        let mut lossy = b"RIFF\x28\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec();
        lossy.extend_from_slice(b"VP8 \x0a\0\0\0\0\0\0\x9d\x01\x2a\xff\x3f\xff\x3f");
        assert!(super::webp::validate(&lossy).is_none());
        lossy[44..].copy_from_slice(&[1, 0, 1, 0]);
        assert!(super::webp::validate(&lossy).is_some());
    });
}

fn capped(test: &str, run: impl FnOnce()) {
    if std::env::var_os(CHILD).is_none() {
        let name = format!("{}::{test}", module_path!().split_once("::").unwrap().1);
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let message = String::from_utf8_lossy(&output.stdout);
        println!("{message}");
        assert!(
            output.status.success() && message.contains("peak increase"),
            "{:?} {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let before = memory("VmRSS:");
    let limit = memory("VmSize:") + GIB;
    let cap = libc::rlimit { rlim_cur: limit, rlim_max: limit };
    // SAFETY: the limit is lowered only in this isolated test process.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_AS, &cap) }, 0);
    run();
    let extra = memory("VmHWM:").saturating_sub(before);
    println!("peak increase {} KiB", extra / KIB);
    assert!(extra < GIB);
}

fn memory(key: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let row = status.lines().find(|l| l.starts_with(key)).unwrap();
    row.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() * KIB
}

/// A flat grey JPEG, 4:4:4, 8192 squared. One DC scan of all planes,
/// then each plane's AC scan. Both Huffman tables have just the single
/// one-bit code 0 (zero difference, or end of block).
fn progressive() -> Vec<u8> {
    fn segment(out: &mut Vec<u8>, code: u8, body: &[u8]) {
        out.extend([0xff, code]);
        out.extend(((body.len() + 2) as u16).to_be_bytes());
        out.extend(body);
    }
    let mut out = vec![0xff, 0xd8];
    let mut quant = [1; 65];
    quant[0] = 0;
    segment(&mut out, 0xdb, &quant);
    segment(&mut out, 0xc2, &[8, 32, 0, 32, 0, 3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
    for table in [0, 16] {
        let mut h = [0; 18];
        h[0] = table;
        h[1] = 1;
        segment(&mut out, 0xc4, &h);
    }
    const SCAN_BYTES: usize = (8192 / 8) * (8192 / 8) / 8;
    segment(&mut out, 0xda, &[3, 1, 0, 2, 0, 3, 0, 0, 0, 0]);
    out.resize(out.len() + 3 * SCAN_BYTES, 0);
    for plane in 1..=3 {
        segment(&mut out, 0xda, &[1, plane, 0, 1, 63, 0]);
        out.resize(out.len() + SCAN_BYTES, 0);
    }
    out.extend([0xff, 0xd9]);
    out
}
