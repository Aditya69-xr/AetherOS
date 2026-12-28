use crate::codec::{ivf::IvfReader, Decoder};

fn rgb(y: u8, u: u8, v: u8) -> u32 {
    // Limited-range BT.601, with fixed-point coefficients.
    let l = 298 * (y as i32 - 16) + 128;
    let u = u as i32 - 128;
    let v = v as i32 - 128;
    let channel = |c: i32| (c >> 8).clamp(0, 255) as u32;
    (channel(l + 409 * v) << 16) | (channel(l - 100 * u - 208 * v) << 8) | channel(l + 516 * u)
}

pub fn play(mut send: impl FnMut(&[u32])) {
    let reader = IvfReader::new(include_bytes!("../dusk.ivf")).unwrap();
    let h = reader.header();
    assert_eq!(h.fourcc, *b"VP80");
    assert_eq!(
        (h.width, h.height, h.timebase, h.frame_count),
        (320, 180, (1, 20), 160)
    );
    let mut decoder = Decoder::new();
    decoder.set_max_pixels(320 * 180);
    let mut pixels = [0u32; 1024];
    let mut count = 0;
    for packet in reader {
        let packet = packet.unwrap();
        assert!(count < 160 && packet.timestamp == count);
        let frame = decoder.decode(packet.data).unwrap().unwrap();
        assert_eq!((frame.width, frame.height), (320, 180));
        let mut used = 0;
        for y in 0..180 {
            for x in 0..320 {
                let uv = (y / 2) * frame.uv_stride + x / 2;
                pixels[used] = rgb(frame.y[y * frame.y_stride + x], frame.u[uv], frame.v[uv]);
                used += 1;
                if used == pixels.len() {
                    send(&pixels);
                    used = 0;
                }
            }
        }
        if used > 0 {
            send(&pixels[..used]);
        }
        count += 1;
    }
    assert_eq!(count, 160);
}
