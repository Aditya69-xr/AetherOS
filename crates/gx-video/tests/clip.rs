use vp8_decoder as codec;
#[path = "../src/run.rs"]
mod run;

#[test]
fn complete_changing_frames() {
    let mut left = 320 * 180;
    let mut frames = 0;
    let mut hash = 0u64;
    let mut previous = None;
    run::play(|pixels| {
        assert_eq!(pixels.len(), left.min(1024));
        for &p in pixels {
            assert!(p <= 0xffffff);
            hash = hash.wrapping_mul(31).wrapping_add(p as u64);
        }
        left -= pixels.len();
        if left == 0 {
            assert_ne!(previous, Some(hash));
            previous = Some(hash);
            hash = 0;
            frames += 1;
            left = 320 * 180;
        }
    });
    assert_eq!(frames, 160);
    assert_eq!(left, 320 * 180);
}
