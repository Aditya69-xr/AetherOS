use super::*;
#[test]
fn switching_preserves_notes() {
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.key(Key::Text(b'a'));
    d.key(Key::Alt(b'3'));
    d.key(Key::Text(b'b'));
    d.key(Key::Alt(b'1'));
    assert_eq!(d.spaces[0].note.text, "a");
    assert_eq!(d.spaces[2].note.text, "b");
}

#[test]
fn clipboard_undo_and_capacity() {
    let mut d = Desktop::new(640, 400, Stats::default());
    for k in [
        Key::Text(b'h'),
        Key::Enter,
        Key::Text(b'i'),
        Key::Ctrl(b'a'),
        Key::Ctrl(b'x'),
    ] {
        d.key(k);
    }
    assert!(d.spaces[0].note.text.is_empty());
    d.key(Key::Ctrl(b'z'));
    assert_eq!(d.spaces[0].note.text, "h\ni");
    d.key(Key::Ctrl(b'y'));
    assert!(d.spaces[0].note.text.is_empty());
    d.key(Key::Alt(b'3'));
    d.key(Key::Ctrl(b'v'));
    assert_eq!(d.spaces[2].note.text, "h\ni");
    d.clipboard = "W".repeat(8192);
    d.key(Key::Ctrl(b'v'));
    d.key(Key::Text(b'q'));
    assert_eq!(d.spaces[2].note.text.len(), 8192);
    d.redraw(Stats::default());
    assert!(d.spaces[2].note.top > 0);
}

#[test]
fn failed_save_keeps_both_edits_and_previous_copy() {
    let mut d = Desktop::new(640, 400, Stats::default());
    d.load_notes([Some("old".into()), None, None]);
    d.key(Key::Text(b'!'));
    d.key(Key::Ctrl(b's'));
    d.save_pending(|id, text| {
        assert_eq!((id, text), (0, "old!"));
        false
    });
    let n = &d.spaces[0].note;
    assert!(n.failed && !n.pending);
    assert_eq!(n.text, "old!");
    assert_eq!(n.saved.as_deref(), Some("old"));
    d.key(Key::Ctrl(b'r'));
    assert_eq!(d.spaces[0].note.text, "old");
    d.key(Key::Ctrl(b'z'));
    d.key(Key::Ctrl(b's'));
    d.save_pending(|_, _| true);
    assert!(!d.spaces[0].note.failed);
    assert_eq!(d.spaces[0].note.saved.as_deref(), Some("old!"));
}

#[test]
fn layout_is_validated_before_application_and_fits_smaller_screens() {
    let mut d = Desktop::new(1280, 720, Stats::default());
    for k in [
        Key::Text(b'j'),
        Key::Alt(b'l'),
        Key::Alt(b't'),
        Key::Text(b'q'),
        Key::Enter,
        Key::Alt(b's'),
        Key::Text(b'3'),
    ] {
        d.key(k)
    }
    let layout = d.layout();
    assert!(!layout.contains(['j', 'q']));
    let mut small = Desktop::new(640, 400, Stats::default());
    let initial = small.layout();
    for bad in [
        format!("{layout} extra"),
        layout[..layout.len() - 4].into(),
        layout.replace("1280", "-5"),
    ] {
        assert!(small.restore_layout(&bad).is_none());
        assert_eq!(small.layout(), initial);
    }
    small.restore_layout(&layout).unwrap();
    assert_eq!(small.theme, 2);
    assert_eq!(small.spaces[0].active(), Some(TERM));
    assert!(small.spaces[0].history.is_empty());
    for s in &small.spaces {
        for win in s.win {
            let r = win.r;
            assert!(r.x >= DOCK && r.y >= TOP && r.x + r.w <= 640 && r.y + r.h <= 400);
        }
    }
    for k in [
        Key::Alt(b's'),
        Key::Alt(b'f'),
        Key::Alt(b'n'),
        Key::Alt(b'l'),
        Key::Menu,
        Key::Alt(b'm'),
    ] {
        small.key(k);
        assert_eq!(small.redraw(Stats::default()), Damage::Full);
    }
}

#[test]
fn dock_and_clock_damage() {
    let mut d = Desktop::new(640, 400, Stats::default());
    let mut s = Stats::default();
    assert_eq!(d.redraw(s), Damage::Full);
    let old = d.pixels().to_vec();
    d.motion(Motion {
        dx: 34 - 320,
        dy: dock(FILES).y + 22 - 200,
        buttons: 0,
    });
    assert_eq!(d.redraw(s), Damage::None);
    s.seconds = 59;
    assert_eq!(d.redraw(s), Damage::Clock);
    assert_ne!(d.pixels(), old);
    for (i, p) in old.iter().enumerate() {
        if i % 640 < 555 || !(14..38).contains(&(i / 640)) {
            assert_eq!(*p, d.pixels()[i]);
        }
    }
    d.motion(Motion {
        dx: 0,
        dy: 0,
        buttons: 1,
    });
    assert_eq!(d.spaces[0].active(), Some(FILES));
    d.key(Key::Text(b'2'));
    assert_eq!(d.space, 1);
    assert_eq!(d.spaces[1].active(), Some(NOTES));
}
