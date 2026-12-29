use vp8_decoder as codec;
#[path = "../src/webm.rs"]
mod webm;

#[test]
fn webm_matches_every_original_packet() {
    let mut source = codec::ivf::IvfReader::new(include_bytes!("../dusk.ivf")).unwrap();
    webm::frames(include_bytes!("../dusk.webm"), |frame| {
        assert_eq!(source.next().unwrap().unwrap().data, frame);
    })
    .unwrap();
    assert!(source.next().is_none());
}

#[test]
fn reject_wrong_profile_and_bad_lengths() {
    let data = include_bytes!("../dusk.webm");
    for cutoff in (0..data.len()).step_by(31) {
        assert!(webm::frames(&data[..cutoff], |_| panic!()).is_err());
    }
    for needle in [
        &b"webm"[..],
        b"V_VP8",
        &[0x81, 0, 0, 0x80, 0x30, 0x9d],
        &[0x9d, 1, 0x2a, 0x40, 1, 0xb4, 0],
    ] {
        let pos = data
            .windows(needle.len())
            .position(|w| w == needle)
            .unwrap();
        let mut bad = data.to_vec();
        bad[pos] ^= 1;
        assert!(webm::frames(&bad, |_| panic!()).is_err());
    }
    for pos in (0..512).chain((512..data.len()).step_by(1237)) {
        let mut bad = data.to_vec();
        for v in [0, 255, 128, 1] {
            bad[pos] = v;
            let mut count = 0;
            let _ = webm::frames(&bad, |_| count += 1);
            assert!(count <= 160);
        }
    }
}

#[test]
fn fragmented_media_delivers_before_eof_and_rejects_truncation() {
    let data = include_bytes!("../dusk.webm");
    for size in [1, 3, 127, 4096, 16383] {
        let mut source = codec::ivf::IvfReader::new(include_bytes!("../dusk.ivf")).unwrap();
        let mut stream = webm::Stream::default();
        let mut early = false;
        for (index, chunk) in data.chunks(size).enumerate() {
            stream
                .push(chunk, |frame| {
                    assert_eq!(source.next().unwrap().unwrap().data, frame);
                    early |= (index + 1) * size < data.len();
                })
                .unwrap();
        }
        stream.finish().unwrap();
        assert!(early && source.next().is_none());
    }
    let mut stream = webm::Stream::default();
    stream.push(&data[..data.len() - 1], |_| {}).unwrap();
    assert!(stream.finish().is_err());
    let mut stream = webm::Stream::default();
    assert!(stream.push(&[0], |_| panic!()).is_err());
    assert!(stream.push(data, |_| panic!()).is_err());
    assert!(stream.finish().is_err());
    let mut stream = webm::Stream::default();
    stream.push(data, |_| {}).unwrap();
    assert!(stream.push(&[1], |_| panic!()).is_err());
}
