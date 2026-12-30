use super::*;
#[test]
fn switching_preserves_notes() {
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.key(Key::Alt(b'1'));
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
        Key::Alt(b'1'),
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
    assert!(small.spaces[0].terminal.pane().output.is_empty());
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
        dy: dock(FILES, 400).y + 22 - 200,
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
fn type_ascii(d: &mut Desktop, s: &str) {
    for ch in s.bytes() {
        d.key(Key::Text(ch))
    }
}

#[test]
fn terminal_text_tools_receive_only_the_selected_text_and_recover() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.key(Alt(b't'));
    let sample = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n";
    d.spaces[0].note.text = sample.into();
    for bad in [None, Some(u64::MAX), Some(0)] {
        type_ascii(&mut d, "wc Study.txt");
        d.key_with_worker(Enter, |job| {
            assert!(matches!(job,Job::Text(s) if s==sample));
            bad
        });
        let p = d.spaces[d.space].terminal.pane();
        assert!(p.error && p.output.len() == 1);
        assert_eq!(p.output[0].0, "Text worker failed.");
    }
    type_ascii(&mut d, "echo alpha beta > /tmp/count");
    d.key(Enter);
    type_ascii(&mut d, "wc /tmp/count");
    d.key(Enter);
    assert_eq!(
        d.spaces[d.space].terminal.pane().output[0].0,
        "1 line  2 words  11 bytes"
    );
    type_ascii(&mut d, "wc /tmp/absent");
    d.key_with_worker(Enter, |_| panic!("invalid path reached worker"));
    for (command, first, last, rows) in [
        ("head Study.txt", "a", "j", 10),
        ("tail Study.txt", "c", "l", 10),
        (
            "wc Study.txt",
            "12 lines  12 words  24 bytes",
            "12 lines  12 words  24 bytes",
            1,
        ),
    ] {
        type_ascii(&mut d, command);
        d.key(Enter);
        let p = d.spaces[d.space].terminal.pane();
        assert!(!p.error);
        assert_eq!(p.output.len(), rows);
        assert_eq!(p.output[0].0, first);
        assert_eq!(p.output[rows - 1].0, last);
    }
}

#[test]
fn terminal_line_editing_completion_and_paste_guards() {
    use Key::*;
    let mut d = Desktop::new(640, 400, Stats::default());
    d.load_notes([None, None, None]);
    d.key(Alt(b't'));
    type_ascii(&mut d, "cat s");
    d.key(Tab);
    assert_eq!(d.spaces[0].terminal.pane().line, "cat Study.txt");
    d.key(Ctrl(b'u'));
    type_ascii(&mut d, "echo hllo");
    d.key(Home);
    d.key(WordRight);
    d.key(Right);
    d.key(Text(b'e'));
    d.key(Enter);
    assert_eq!(
        d.spaces[0].terminal.pane().output.back().unwrap().0,
        "hello"
    );
    d.key(Up);
    assert_eq!(d.spaces[0].terminal.pane().line, "echo hello");
    d.key(Down);
    d.clipboard = "echo one\nclear".into();
    d.key(ShiftCtrl(b'v'));
    assert!(d.spaces[0].terminal.pane().line.is_empty());
    d.clipboard = "echo pasted".into();
    d.key(ShiftCtrl(b'v'));
    assert_eq!(d.spaces[0].terminal.pane().line, "echo pasted");
    d.key(Enter);
    type_ascii(&mut d, "hello");
    d.key(Ctrl(b'r'));
    assert_eq!(d.spaces[0].terminal.pane().line, "echo hello");
}

#[test]
fn privacy_control_resets_every_workspace_without_saving_or_removing_notes() {
    use Key::*;
    let mut d = Desktop::new(640, 400, Stats::default());
    d.load_notes([Some("keep".into()), None, None]);
    for digit in b'1'..=b'3' {
        d.key(Alt(digit));
        d.key(Alt(b't'));
        type_ascii(&mut d, "echo canary");
        d.key(Enter);
        d.key(ShiftCtrl(b'd'));
        d.key(ShiftCtrl(b't'));
        type_ascii(&mut d, "canary");
    }
    d.clipboard = "canary".into();
    assert!(!d.layout().contains("canary"));
    d.key(Alt(b'p'));
    d.key(ShiftCtrl(b'k'));
    d.key(Esc);
    assert!(d.clipboard.is_empty());
    for digit in b'1'..=b'3' {
        d.key(Alt(digit));
        d.key(Up);
        let t = &d.spaces[d.space].terminal;
        assert_eq!((t.count(), t.panes().len()), (1, 1));
        assert!(t.pane().output.is_empty() && t.pane().line.is_empty());
    }
    assert_eq!(d.spaces[0].note.text, "keep");
    d.save_pending(|_, _| panic!("privacy action wrote to disk"));
}

#[test]
fn partial_render_matches_full_render_on_edits_and_wrapped_lines() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    let mut stats = Stats::default();
    d.redraw(stats);
    let mut narrow = 0;
    for k in [
        Text(b'h'),
        Text(b'e'),
        Tab,
        Enter,
        Text(b'x'),
        Back,
        ShiftCtrl(b'd'),
        Text(b'l'),
        Text(b's'),
        Enter,
        Up,
        Home,
        Right,
        Delete,
        Alt(b'1'),
        Text(b'x'),
        Text(b'y'),
        Text(b'z'),
        Back,
        Enter,
        Text(b'k'),
    ] {
        let prior = d.pixels().to_vec();
        d.key(k);
        if k == Back {
            stats.seconds += 1
        }
        if let Damage::Region(r) = d.redraw(stats) {
            if r.h <= 40 {
                narrow += 1
            }
            for (i, &before) in prior.iter().enumerate() {
                let (x, y) = (i as i32 % d.w, i as i32 / d.w);
                if !(r.contains(x, y) || rect(d.w - 85, 14, 85, 24).contains(x, y)) {
                    assert_eq!(before, d.pixels()[i], "outside damage for {k:?} at {x},{y}")
                }
            }
            let partial = d.pixels().to_vec();
            d.dirty = true;
            d.redraw(stats);
            assert!(partial == d.pixels(), "stale pixels after {k:?}");
        }
    }
    assert!(narrow >= 6);
}

#[test]
fn bounded_terminal_buffers_and_tab_limits() {
    let mut d = Desktop::new(640, 400, Stats::default());
    d.load_notes([Some("z".repeat(8192)), None, None]);
    d.key(Key::Alt(b't'));
    for _ in 0..12 {
        type_ascii(&mut d, "cat Study.txt");
        d.key(Key::Enter);
    }
    let p = d.spaces[0].terminal.pane();
    assert!(p.output.iter().map(|a| a.0.capacity()).sum::<usize>() <= 16384);
    for _ in 0..8 {
        d.key(Key::ShiftCtrl(b't'))
    }
    assert_eq!(d.spaces[0].terminal.count(), 4);
    type_ascii(&mut d, &"x".repeat(400));
    assert_eq!(d.spaces[0].terminal.pane().line.len(), 256);
    d.key(Key::Alt(b'w'));
    d.key(Key::Alt(b't'));
    d.key(Key::Up);
    assert!(d.spaces[0].terminal.pane().line.is_empty());
}

#[test]
fn malformed_layout_records_are_atomic() {
    let mut d = Desktop::new(640, 400, Stats::default());
    let valid = d.layout();
    for i in 0..valid.len() {
        let mut mutation = valid.clone();
        mutation.replace_range(i..i + 1, "!");
        assert!(d.restore_layout(&mutation).is_none());
        assert_eq!(d.layout(), valid);
    }
}
#[test]
fn private_commands_and_discard_confirmation() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.key(Alt(b't'));
    for cmd in ["echo canary > /tmp/x", "type /tmp/x", "uname"] {
        type_ascii(&mut d, cmd);
        d.key(Enter);
        d.key(Up);
        assert!(d.spaces[d.space].terminal.pane().line.is_empty());
    }
    let p = d.spaces[d.space].terminal.pane();
    assert!(p.output.len() == 1 && !p.output[0].0.contains("canary"));
    assert_eq!(d.scratch.read("/tmp/x"), Ok("canary\n"));
    d.key(Alt(b'n'));
    d.key(Ctrl(b'a'));
    type_ascii(&mut d, "secret");
    d.key(Ctrl(b's'));
    d.clipboard = "secret".into();
    d.key(Alt(b'p'));
    assert!(!d.confirms_private_reset(Enter));
    d.key(ShiftCtrl(b'x'));
    assert!(!d.confirms_private_reset(Esc));
    assert!(d.confirms_private_reset(Enter));
    d.key(Esc);
    assert!(!d.confirms_private_reset(Enter));
    assert_eq!(d.spaces[d.space].note.text, "secret");
    d.key(Alt(b'p'));
    d.key(ShiftCtrl(b'x'));
    d.key(Enter);
    assert!(d.clipboard.is_empty() && d.scratch.len() == 0 && !d.privacy);
    assert!(!d.spaces[d.space].note.text.contains("secret"));
    assert!(!d.layout().contains("canary"));
    d.save_pending(|_, _| panic!("private reset wrote data"));
}
#[test]
fn persistent_notes_cannot_be_reset_from_privacy_panel() {
    use Key::*;
    let mut d = Desktop::new(640, 400, Stats::default());
    d.load_notes([Some("keep".into()), None, None]);
    d.key(Alt(b'p'));
    d.key(ShiftCtrl(b'x'));
    d.key(Enter);
    assert!(d.privacy && !d.reset_armed);
    assert!(!d.confirms_private_reset(Enter));
    assert_eq!(d.spaces[0].note.text, "keep");
}

#[test]
fn gxsink_and_terminal_clipping_match_full_repaint() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.key(Alt(b't'));
    d.redraw(Stats::default());
    for k in [
        Text(b'l'),
        Text(b's'),
        Enter,
        Alt(b'g'),
        Text(b'3'),
        Ctrl(b'l'),
        Text(b'x'),
        Back,
        Enter,
        Alt(b'w'),
    ] {
        d.key(k);
        let damage = d.redraw(Stats::default());
        if k == Text(b'x') {
            assert!(matches!(damage,Damage::Region(r) if r.h<=40))
        }
        let actual = d.pixels().to_vec();
        d.dirty = true;
        d.redraw(Stats::default());
        assert!(actual == d.pixels(), "stale pixels after {k:?}")
    }
    assert!(d.browser.is_none());
}
#[test]
fn reader_scroll_and_address_updates_are_local_and_pixel_exact() {
    use Key::*;
    for (w, h) in [(640, 400), (1280, 720), (1600, 900), (1920, 1080)] {
        let mut d = Desktop::new(w, h, Stats::default());
        d.enable_reader("Cloudflare");
        d.key(Ctrl(b'l'));
        for b in b"example.com" {
            d.key(Text(*b));
        }
        d.key_with_router(Enter, |_| Some(5));
        let (id, _) = d.take_request().unwrap();
        d.receive_page(
            id,
            &format!(
                "TLSv1.3|Title|{}|https://example.com/a",
                "sample document ".repeat(280)
            ),
        );
        d.redraw(Stats::default());
        for k in [
            PgDown,
            Down,
            Up,
            PgUp,
            Text(b'1'),
            Esc,
            Ctrl(b'l'),
            Text(b'a'),
            Back,
            Esc,
        ] {
            let prior = d.pixels().to_vec();
            d.key(k);
            let Damage::Region(area) = d.redraw(Stats::default()) else {
                panic!("expected partial update")
            };
            let r = gxsink::window(w, h);
            assert!(area.w * area.h < r.w * r.h * 3 / 5);
            for (i, (&old, &new)) in prior.iter().zip(d.pixels()).enumerate() {
                if old != new {
                    assert!(
                        area.contains(i as i32 % w, i as i32 / w),
                        "outside {area:?} on {k:?}"
                    );
                }
            }
            let partial = d.pixels().to_vec();
            d.dirty = true;
            d.redraw(Stats::default());
            assert!(partial == d.pixels(), "{w}x{h} {k:?}");
            assert!(d.take_request().is_none());
        }
    }
}
#[test]
fn reader_requires_ram_and_ignores_stale_replies() {
    let mut d = Desktop::new(1600, 900, Stats::default());
    d.spaces[0].note.persistent = true;
    d.enable_reader("Cloudflare");
    assert!(d.resolver.is_none());
    d.spaces[0].note.persistent = false;
    d.enable_reader("Cloudflare");
    let mut last = 0;
    for _ in 0..2 {
        d.key(Key::Ctrl(b'l'));
        for b in b"example.com" {
            d.key(Key::Text(*b));
        }
        assert!(d.take_request().is_none());
        d.key_with_router(Key::Enter, |_| Some(5));
        let (id, url) = d.take_request().unwrap();
        assert_eq!(url, "https://example.com");
        assert!(d.take_request().is_none());
        d.receive_page(last, "TLSv1.3|Stale|Old");
        assert_eq!(
            d.browser.as_ref().unwrap().remote.as_ref().unwrap().serial,
            Some(id)
        );
        d.key(Key::Alt(b'w'));
        d.receive_page(id, "TLSv1.3|Stale|Old");
        assert!(d.browser.is_none());
        d.key(Key::Alt(b'g'));
        last = id;
    }
}
#[test]
fn home_is_transactional_and_absent_in_private_mode() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.mount_home(None);
    assert!(d.home.is_none());
    d.load_notes([None, None, None]);
    d.mount_home(None);
    d.key(Alt(b't'));
    type_ascii(&mut d, "echo build > /home/a");
    d.key(Enter);
    assert_eq!(d.home.as_ref().unwrap().len(), 0);
    let mut saved = String::new();
    d.save_pending(|i, s| {
        assert_eq!(i, 4);
        saved = s.into();
        true
    });
    assert_eq!(
        ramfs::Files::unpack(&saved).unwrap().lookup("a").unwrap(),
        "build\n"
    );
    type_ascii(&mut d, "rm /home/a");
    d.key(Enter);
    d.save_pending(|_, _| false);
    assert!(d.home.is_none());
    for record in [
        "",
        "HOME1\n../x 0\n",
        "HOME1\na 1\n",
        "HOME1\na 0\na 0\n",
        "HOME1\nx 9999999999\nx",
    ] {
        assert!(ramfs::Files::unpack(record).is_none())
    }
}

#[test]
fn reader_tabs_keep_results_separate_and_close_together() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader("Cloudflare");
    d.key(Ctrl(b'l'));
    type_ascii(&mut d, "python");
    d.key_with_router(Enter, |_| Some(5));
    let (id, url) = d.take_request().unwrap();
    assert_eq!(url, "https://www.python.org");
    d.key(Ctrl(b't'));
    d.redraw(Stats::default());
    d.receive_page(id, "TLSv1.3|Title|Text");
    assert!(matches!(d.redraw(Stats::default()), Damage::None));
    assert!(d.browser.as_ref().unwrap().remote.is_none());
    d.key(Ctrl(b'\t'));
    assert_eq!(
        d.browser.as_ref().unwrap().remote.as_ref().unwrap().title,
        "Title"
    );
    for _ in 0..8 {
        d.key(Ctrl(b't'))
    }
    assert_eq!(d.tabs.len(), 3);
    d.key(Alt(b'w'));
    assert!(d.browser.is_none() && d.tabs.is_empty());
}

#[test]
fn clock_and_calculator_mouse_input() {
    let mut d = Desktop::new(1280, 720, Stats::default());
    let click = |d: &mut Desktop, x, y| {
        d.motion(Motion {
            dx: x - d.x,
            dy: y - d.y,
            buttons: 1,
        });
        d.motion(Motion {
            dx: 0,
            dy: 0,
            buttons: 0,
        });
    };
    click(&mut d, 1240, 22);
    assert!(d.date_open);
    click(&mut d, 1240, 22);
    assert!(!d.date_open);
    d.key(Key::Menu);
    let b = menu_item(5);
    click(&mut d, b.x + 15, b.y + 12);
    assert!(d.calc.is_some());
    click(&mut d, 70, 60);
    assert!(d.calc.is_none());
}
#[test]
fn cached_drags_are_pixel_exact() {
    for (app, key) in [(TERM, b't'), (NOTES, b'n')] {
        let mut d = Desktop::new(1280, 720, Stats::default());
        d.key(Key::Alt(key));
        d.redraw(Stats::default());
        let (x, y, _, _) = d.app_bounds(app);
        d.motion(Motion {
            dx: x + 88 - d.x,
            dy: y + 18 - d.y,
            buttons: 1,
        });
        d.redraw(Stats::default());
        for (dx, dy) in [
            (12, 0),
            (-12, 0),
            (54, 32),
            (-32, 20),
            (-40, -67),
            (200, 45),
            (-480, -300),
        ] {
            for _ in 0..2 {
                d.motion(Motion { dx, dy, buttons: 1 });
            }
            assert!(d.moved.is_some());
            let mut output = d.pixels().to_vec();
            let Damage::Region(area) = d.redraw(Stats::default()) else {
                panic!("expected local damage")
            };
            let mut sent = 0;
            d.scanout(area, |band| {
                assert_eq!(band.intersect(area), band);
                sent += band.w * band.h;
                for y in band.y..band.y + band.h {
                    let start = (y * d.w + band.x) as usize;
                    let line = start..start + band.w as usize;
                    output[line.clone()].copy_from_slice(&d.pixels()[line]);
                }
            });
            assert_eq!(
                output.iter().zip(d.pixels()).position(|(a, b)| a != b),
                None
            );
            if dx == 12 {
                assert!(
                    sent < area.w * area.h * 3 / 4,
                    "{app}: {sent}/{}",
                    area.w * area.h
                );
            }
            let cached = d.pixels().to_vec();
            d.dirty = true;
            d.redraw(Stats::default());
            assert!(cached == d.pixels(), "drag mismatch for {app} {dx} {dy}");
        }
    }
}

#[test]
fn lab_only_accepts_explicit_routed_local_request() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader(LAB);
    for (address, decision) in [("example.com", Some(5)), ("lab", None), ("lab", Some(6))] {
        d.key(Ctrl(b'l'));
        for b in address.bytes() {
            d.key(Text(b));
        }
        assert!(d.take_request().is_none());
        d.key_with_router(Enter, |url| {
            if address == "lab" {
                assert_eq!(url, LAB_URL);
            }
            decision
        });
        if decision != Some(6) {
            assert!(d.take_request().is_none());
        }
    }
    let (id, url) = d.take_request().unwrap();
    assert_eq!(url, LAB_URL);
    assert!(d.take_request().is_none());
    d.receive_page(id, "GX-LAB/1 9 Peer|Text");
    let page = d.browser.as_ref().unwrap().remote.as_ref().unwrap();
    assert_eq!(page.title, "Peer");
    assert!(page.tls.is_empty() && page.links.is_empty());
    d.key(Alt(b'w'));
    d.enable_reader("Google");
    d.key(Ctrl(b'l'));
    for b in LAB_URL.bytes() {
        d.key(Text(b));
    }
    d.key_with_router(Enter, |_| Some(6));
    assert!(d.take_request().is_none());
}

#[test]
fn youtube_preview_is_explicit_and_has_no_tracking_query() {
    use Key::*;
    for url in [
        "yt jNQXAC9IVRw",
        "https://youtu.be/jNQXAC9IVRw",
        "www.youtube.com/watch?v=jNQXAC9IVRw",
    ] {
        let mut d = Desktop::new(1280, 720, Stats::default());
        d.enable_reader("Cloudflare");
        d.key(Ctrl(b'l'));
        type_ascii(&mut d, url);
        assert!(d.take_request().is_none());
        d.key_with_router(Enter, |_| Some(5));
        assert_eq!(
            d.take_request().unwrap().1,
            "https://www.youtube.com/embed/jNQXAC9IVRw"
        );
        assert!(d.take_request().is_none());
    }
    for bad in [
        "yt jNQXAC9IVRw&more",
        "yt abc",
        "www.youtube.com/watch?v=jNQXAC9IVRw&tracking=1",
    ] {
        let mut d = Desktop::new(1280, 720, Stats::default());
        d.enable_reader("Cloudflare");
        d.key(Ctrl(b'l'));
        type_ascii(&mut d, bad);
        d.key_with_router(Enter, |_| Some(5));
        assert!(d.take_request().is_none());
    }
}

#[test]
fn dns_choice_is_explicit_and_a_closed_tab_has_no_pending_request() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader(NATIVE);
    assert!(!d.google_doh());
    d.key(Ctrl(b'd'));
    assert!(d.google_doh() && d.take_request().is_none());
    d.key(Ctrl(b'l'));
    type_ascii(&mut d, "example.org");
    d.key_with_router(Enter, |_| Some(5));
    let (id, url) = d.take_request().unwrap();
    assert_eq!(url, "https://example.org");
    d.key(Ctrl(b'd'));
    assert!(d.google_doh() && d.awaiting(id));
    d.key(Ctrl(b't'));
    assert!(d.awaiting(id));
    d.key(Ctrl(b'w'));
    assert!(d.awaiting(id));
    d.key(Alt(b'w'));
    assert!(!d.awaiting(id));
    d.receive_page(id, "TLSv1.3|Stale|Document");
    assert!(d.browser.is_none());
}

#[test]
fn net_command_reports_transport_without_requesting_a_page() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader(NATIVE);
    d.network_status("TLS 1.3 verified");
    d.key(Alt(b'w'));
    d.key(Alt(b't'));
    type_ascii(&mut d, "net");
    d.key(Enter);
    let lines = &d.spaces[d.space].terminal.pane().output;
    assert!(lines.iter().any(|s| s.0.contains("TLS 1.3 verified")));
    assert!(!lines.iter().any(|s| s.0.contains("Windows")));
    assert!(d.take_request().is_none());
}

#[test]
fn isolated_apps_request_switches_without_opening_foreign_windows() {
    use Key::*;
    let mut d = Desktop::new(1280, 800, Stats::default());
    d.isolate(SHELL, SHELL);
    for ws in &d.spaces {
        assert_eq!(ws.order, [TERM]);
    }
    d.key(Alt(b'n'));
    assert_eq!(d.take_switch(), EDITOR);
    d.key(Alt(b'g'));
    assert_eq!(d.take_switch(), WEB);
    assert!(d.browser.is_none());
    type_ascii(&mut d, "cat Build.txt");
    d.key(Enter);
    assert!(d.spaces[d.space]
        .terminal
        .pane()
        .output
        .iter()
        .any(|line| line.0.contains("Private to Notes")));
    let mut n = Desktop::new(1280, 800, Stats::default());
    n.isolate(EDITOR, EDITOR);
    n.key(Ctrl(b'a'));
    type_ascii(&mut n, "local content");
    n.key(Alt(b't'));
    assert_eq!(n.take_switch(), SHELL);
    n.resume_app(EDITOR);
    assert_eq!(n.spaces[n.space].note.text, "local content");
    assert!(n.spaces.iter().all(|ws| !ws.order.contains(&TERM)));
    let mut web = Desktop::new(1280, 800, Stats::default());
    web.isolate(WEB, WEB);
    web.key(Alt(b'w'));
    assert_eq!(web.take_switch(), SHELL);
    web.resume_app(WEB);
    assert!(web.browser.is_some());
}

#[test]
fn native_html_navigation_requires_confirmation() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader("Cloudflare");
    d.key(Ctrl(b'l'));
    type_ascii(&mut d, "example.org");
    d.key_with_router(Enter, |_| Some(5));
    let (first, _) = d.take_request().unwrap();
    let html = r#"<title>Lab</title><p>See <a href="https://example.com/guide">Guide</a></p>
        <img src="https://example.com/auto"><a href="http://example.com">Unsafe</a>
        <a href="https://example.org/news">News</a>"#;
    let mut wire = b"\x02\x0bexample.org".to_vec();
    wire.extend_from_slice(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{html}",
            html.len()
        )
        .as_bytes(),
    );
    let mut out = [0; 4096];
    let n = gx_parser::parse(&wire, &mut out).unwrap();
    assert_eq!(aether_memory::document::document_kind(&out[..n]), 1);
    d.receive_page(first, core::str::from_utf8(&out[..n]).unwrap());
    assert!(d.take_request().is_none());
    d.key(Text(b'1'));
    assert!(d.take_request().is_none());
    d.key(Esc);
    assert!(d.take_request().is_none());
    d.key(Text(b'2'));
    assert!(d.take_request().is_none());
    d.key_with_router(Enter, |url| {
        assert_eq!(url, "https://example.org/news");
        Some(5)
    });
    let (next, url) = d.take_request().unwrap();
    assert_ne!(first, next);
    assert_eq!(url, "https://example.org/news");
    assert!(d.take_request().is_none());
}

#[test]
fn javascript_is_local_and_checks_worker_output() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader(NATIVE);
    for (count, value, expected) in [
        (Some(2), b"42", "42"),
        (Some(0), b"xx", "(empty string)"),
        (Some(193), b"xx", "Evaluation stopped"),
        (Some(2), b"x\n", "Evaluation stopped"),
        (None, b"xx", "Evaluation stopped"),
    ] {
        d.key(Ctrl(b'l'));
        type_ascii(&mut d, "js 6*7");
        d.key_with_worker(Enter, |job| {
            let Job::Script(code, dst) = job else {
                panic!()
            };
            assert_eq!(code, "6*7");
            dst[..2].copy_from_slice(value);
            count
        });
        assert!(d.take_request().is_none());
        let page = d.browser.as_ref().unwrap().remote.as_ref().unwrap();
        assert_eq!(page.url, "aether://js");
        assert!(page.text.starts_with(expected));
        assert!(page.links.is_empty());
    }
}

#[test]
fn dom_command_uses_a_single_digit_and_never_navigates() {
    use Key::*;
    let mut d = Desktop::new(1280, 720, Stats::default());
    d.enable_reader(NATIVE);
    for (input, expected) in [
        ("dom 9", ":dom9"),
        ("dom 99", ""),
        ("dom 9x", ""),
        ("dom", ":dom6"),
    ] {
        d.key(Ctrl(b'l'));
        type_ascii(&mut d, input);
        d.key_with_worker(Enter, |job| {
            let Job::Script(command, out) = job else {
                panic!()
            };
            assert_eq!(command, expected);
            if command.is_empty() {
                return None;
            }
            let text = if command == ":dom9" {
                b"Total 9 63"
            } else {
                b"Total 6 42"
            };
            out[..text.len()].copy_from_slice(text);
            Some(text.len() as u64)
        });
        assert!(d.take_request().is_none());
        let page = d.browser.as_ref().unwrap().remote.as_ref().unwrap();
        assert_eq!(page.url, "aether://dom");
        assert!(page.tls.is_empty() && page.links.is_empty());
        if expected.is_empty() {
            assert!(page.text.starts_with("Enter dom"));
        } else {
            assert_eq!(
                page.text,
                if expected == ":dom9" {
                    "9 x 7 = 63"
                } else {
                    "6 x 7 = 42"
                }
            );
        }
    }
}
