// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, guessing, marking, open};
use super::*;

fn chatting(store: &Store) -> Typing {
    let mut t = guessing(store);
    t.set_slip_fixing(Some(4.0));
    t.set_slip_choosing(true);
    t
}

/// Types `keys` with every key tapped, the m of the first `om` with `near` as its neighbours.
/// Returns the text and the words offered right after it.
fn tapping(t: &mut Typing, keys: &str, near: &[(char, f64)]) -> (String, Vec<String>) {
    let m = keys.to_lowercase().find("om").map(|at| at + 1);
    let mut text = String::new();
    for (i, c) in keys.chars().enumerate() {
        let near = if Some(i) == m { near } else { &[] };
        t.key_tapped(key_of(c), near);
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            assert!(text.ends_with(&old), "{text:?} does not end with {old:?}");
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    let offered = t.slip_choices().into_iter().map(|(_, new)| new).collect();
    (text, offered)
}

#[test]
fn a_touch_near_k_makes_om_ok_where_om_hardly_goes() {
    let dir = TempDir::new("chat-slip");
    let store = open(&dir.learned());
    for (keys, fixed) in [
        ("om ", "ok "),
        ("Om ", "Ok "),
        ("om, ", "ok, "),
        ("uwf om ", "ừ ok "),
        ("duyeejt om ", "duyệt ok "),
        ("om anh ", "ok anh "),
        ("om em ", "ok em "),
        ("om nhes ", "ok nhé "),
        ("om a ", "ok a "),
        ("em xong om ", "em xong ok "),
        ("om ddeer anh xem ", "ok để anh xem "),
    ] {
        for odds in [0.8, 0.95, 1.0] {
            let (text, offered) = tapping(&mut chatting(&store), keys, &[('k', odds)]);
            assert_eq!(text, fixed, "{keys:?} at {odds}");
            assert!(offered.is_empty(), "{keys:?}: {offered:?}");
        }
    }
}

#[test]
fn om_stays_where_it_goes_with_the_words_around_it() {
    let dir = TempDir::new("chat-slip-kept");
    let store = open(&dir.learned());
    for (keys, kept) in [
        ("cas om ", "cá om "),
        ("cas lawng om ", "cá lăng om "),
        ("anh om ", "anh ôm "),
        ("om sofm ", "om sòm "),
        ("Om sofm ", "Om sòm "),
        ("om sofm. ", "om sòm. "),
        ("om chawtj ", "om chặt "),
        ("OM ", "OM "),
        ("xom ", "xom "),
    ] {
        let (text, _) = tapping(&mut chatting(&store), keys, &[('k', 1.0)]);
        assert_eq!(text, kept, "{keys:?}");
    }
}

#[test]
fn a_touch_not_near_k_only_offers_ok() {
    let dir = TempDir::new("chat-slip-offer");
    let store = open(&dir.learned());
    let offered = |keys: &str, near: &[(char, f64)]| {
        let (text, offered) = tapping(&mut chatting(&store), keys, near);
        (text, offered.concat())
    };
    let pair = |text: &str, offered: &str| (text.to_string(), offered.to_string());
    assert_eq!(offered("om ", &[]), pair("om ", "ok "));
    assert_eq!(offered("om ", &[('k', 0.5)]), pair("om ", "ok "));
    assert_eq!(offered("om ", &[('n', 0.9)]), pair("om ", "ok "));
    assert_eq!(offered("Om ", &[]), pair("Om ", "Ok "));
    assert_eq!(offered("anh om ", &[('k', 1.0)]), pair("anh ôm ", "ok "));
    // Ruled out by the touch, or where om fits.
    assert_eq!(offered("om ", &[('k', 0.0)]), pair("om ", ""));
    assert_eq!(offered("anh om ", &[]), pair("anh ôm ", ""));
}

#[test]
fn ok_taken_from_the_offer_stays_whatever_follows() {
    let dir = TempDir::new("chat-slip-taken");
    let store = open(&dir.learned());
    let mut t = chatting(&store);
    tapping(&mut t, "om ", &[]);
    assert_eq!(t.take_slip_choice(0), Some(("om ".into(), "ok ".into())));
    assert_eq!(tapping(&mut t, "sofm ", &[]).0, "sòm ");
}

#[test]
fn backspace_takes_ok_back_to_om() {
    let dir = TempDir::new("chat-slip-undo");
    let store = open(&dir.learned());
    let mut t = chatting(&store);
    assert_eq!(tapping(&mut t, "Om ", &[('k', 1.0)]).0, "Ok ");
    let undone = t.undo_fix().expect("a fix to undo");
    assert!(undone.starts_with("Ok"), "{undone:?}");
    assert_eq!(t.preedit(), "Om");
    assert_eq!(tapping(&mut t, " ", &[]).0, "Om ");
}

#[test]
fn om_stays_where_nothing_may_change_it() {
    let dir = TempDir::new("chat-slip-off");
    let store = open(&dir.learned());
    let no_fixing = Guessing {
        fixing: Fixing::Off,
        ..marking()
    };
    let unchanging = Guessing {
        changes_nothing: true,
        ..marking()
    };
    for near in [&[('k', 1.0)][..], &[]] {
        for guessing in [no_fixing, unchanging] {
            let mut t = chatting(&store);
            t.set_guessing(guessing);
            let got = tapping(&mut t, "om ", near);
            assert_eq!(got, ("om ".to_string(), Vec::new()), "{guessing:?}");
        }
        let mut t = chatting(&store);
        t.set_private();
        let got = tapping(&mut t, "om ", near);
        assert_eq!(got, ("om ".to_string(), Vec::new()), "private");
    }
    // A keyboard gives no touches.
    let mut t = chatting(&store);
    for c in "om ".chars() {
        t.key(key_of(c));
    }
    assert_eq!((t.take_commit(), t.take_change()), ("om ".into(), None));
    assert!(t.slip_choices().is_empty());
}

#[test]
fn ok_typed_right_stays() {
    let dir = TempDir::new("chat-slip-right");
    let store = open(&dir.learned());
    let mut t = chatting(&store);
    for c in "ok ".chars() {
        let near: &[(char, f64)] = if c == 'k' { &[('m', 1.0)] } else { &[] };
        t.key_tapped(key_of(c), near);
    }
    assert_eq!((t.take_commit(), t.take_change()), ("ok ".into(), None));
}

#[test]
fn putting_om_back_teaches_nothing_but_backspace_does() {
    let dir = TempDir::new("chat-slip-learning");
    let store = open(&dir.learned());
    store.set_learning(true);
    let near = [('k', 1.0)];
    for _ in 0..3 {
        let (text, _) = tapping(&mut chatting(&store), "om sofm. ", &near);
        assert_eq!(text, "om sòm. ");
    }
    assert_eq!(tapping(&mut chatting(&store), "om ", &near).0, "ok ");
    for _ in 0..2 {
        let mut t = chatting(&store);
        tapping(&mut t, "om ", &near);
        t.undo_fix().expect("a fix to undo");
        tapping(&mut t, ". ", &[]);
    }
    assert_eq!(tapping(&mut chatting(&store), "om ", &near).0, "om ");
}
