extern crate std;
use super::*;
use std::vec;

#[test]
fn padded_last_pixel_and_clipping() {
    for (format, expected) in [(Format::Bgr, [3, 2, 1]), (Format::Rgb, [1, 2, 3])] {
        for step in [3, 4] {
            let mut data = [0x77; 32];
            let mut screen = Screen::new(&mut data, 2, 2, 3, step, format).unwrap();
            screen.pixel(1, 1, [1, 2, 3]);
            screen.pixel(2, 1, [4, 5, 6]);
            screen.pixel(0, 2, [1; 3]);
            screen.pixel(usize::MAX, usize::MAX, [0; 3]);
            let mut want = [0x77; 32];
            want[4 * step..4 * step + 3].copy_from_slice(&expected);
            assert_eq!(data, want);
        }
    }
}

#[test]
fn rejects_invalid_geometry() {
    for (w, h, stride, step) in [
        (0, 1, 1, 3),
        (1, 0, 1, 3),
        (2, 1, 1, 3),
        (1, 1, 1, 2),
        (1, 1, 1, 5),
        (3, 1, 3, 3),
        (1, 1, usize::MAX, 4),
        (1, usize::MAX, 1, 3),
    ] {
        assert!(Screen::new(&mut [0; 8], w, h, stride, step, Format::Rgb).is_err());
    }
    assert!(Screen::new(&mut [0; 4], 1, 1, 1, 4, Format::Unsupported).is_err());
}

#[test]
fn complete_frames_respect_padding_and_reserved_byte() {
    for (w, h) in [(360, 180), (640, 480), (801, 601), (1280, 720), (1024, 768)] {
        let pitch = (w + 2) * 4;
        let mut buf = vec![0xcc; pitch * h];
        Screen::new(&mut buf, w, h, w + 2, 4, Format::Bgr)
            .unwrap()
            .splash("0.1.0")
            .unwrap();
        for row in buf.chunks_exact(pitch) {
            assert_eq!(&row[w * 4..], &[0xcc; 8]);
            assert!(row[..w * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[3] == 0xcc && p[..3] != [0xcc; 3]));
        }
        for rgb in [[202, 228, 141], [255, 248, 237], [246, 164, 124]] {
            assert!(buf.as_chunks::<4>().0.iter().any(|p| p[..3] == rgb));
        }
    }
}

#[test]
fn errors_before_painting() {
    let mut buf = vec![0; 360 * 180 * 3];
    for (w, h, version) in [
        (359, 180, "0.1.0"),
        (360, 179, "0.1.0"),
        (360, 180, "a version too long to fit in the fixed storage"),
    ] {
        assert!(Screen::new(&mut buf, w, h, w, 3, Format::Rgb)
            .unwrap()
            .splash(version)
            .is_err());
    }
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn partial_present_matches_full_frame_even_at_edges() {
    for format in [Format::Bgr, Format::Rgb] {
        for step in [3, 4] {
            let mut buf = vec![0x77; 104 * 48 * step];
            let mut expected = buf.clone();
            let mut s = Screen::new(&mut buf, 100, 48, 104, step, format).unwrap();
            let mut pixels = vec![0x123456; 100 * 48];
            s.present(&pixels, None, (21, 17));
            for row in pixels.as_chunks_mut::<100>().0.iter_mut().skip(14).take(24) {
                row[15..].fill(0xabcdef)
            }
            s.update_clock(&pixels);
            s.present(&pixels, Some((21, 17)), (99, 47));
            Screen::new(&mut expected, 100, 48, 104, step, format)
                .unwrap()
                .present(&pixels, None, (99, 47));
            assert_eq!(buf, expected);
        }
    }
}
#[test]
fn clipped_region_preserves_other_pixels_and_padding() {
    for format in [Format::Rgb, Format::Bgr] {
        for step in [3, 4] {
            let mut pixels = vec![0xee; 8 * 6 * step];
            let mut expected = pixels.clone();
            let mut screen = Screen::new(&mut pixels, 6, 6, 8, step, format).unwrap();
            screen.update_area(&[0x123456; 36], 3, 2, usize::MAX, 3);
            let mut reference = Screen::new(&mut expected, 6, 6, 8, step, format).unwrap();
            for y in 2..5 {
                for x in 3..6 {
                    reference.pixel(x, y, [0x12, 0x34, 0x56]);
                }
            }
            assert_eq!(pixels, expected);
        }
    }
}
#[test]
fn xrgb_fast_path_matches_reference_and_respects_pitch() {
    let mut fast = vec![0u8; 67 * 39 * 4];
    let mut normal = fast.clone();
    let mut screen = Screen::new(&mut fast, 64, 39, 67, 4, Format::Bgr).unwrap();
    screen.use_xrgb();
    let mut image = vec![0x435612; 64 * 39];
    screen.present(&image, None, (0, 0));
    image[10 * 64 + 61] = 0x110aff;
    screen.update_area(&image, 61, 10, usize::MAX, 1);
    screen.present(&image, Some((0, 0)), (61, 10));
    Screen::new(&mut normal, 64, 39, 67, 4, Format::Bgr)
        .unwrap()
        .present(&image, None, (61, 10));
    assert_eq!(fast, normal);
}
