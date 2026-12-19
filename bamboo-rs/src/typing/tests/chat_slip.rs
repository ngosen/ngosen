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

#[test]
fn an_offer_is_taken_where_plain_words_are_meant() {
    let dir = TempDir::new("chat-slip-plain");
    let store = open(&dir.learned());
    let mut t = chatting(&store);
    t.set_guessing(Guessing {
        plain_words_meant: true,
        ..marking()
    });
    let (_, offered) = tapping(&mut t, "duyeejt om ", &[('k', 0.5)]);
    assert_eq!(offered, ["ok "]);
    assert_eq!(t.take_slip_choice(0), Some(("om ".into(), "ok ".into())));
    assert_eq!(tapping(&mut t, "nhes ", &[]).0, "nhé ");
}

#[test]
fn undoing_a_moved_key_brings_ok_back_with_it() {
    let dir = TempDir::new("chat-slip-moved");
    let store = open(&dir.learned());
    let mut t = chatting(&store);
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    let (text, _) = tapping(&mut t, "om chawj t", &[('k', 1.0)]);
    assert_eq!(text, "om chặt ");
    let (old, new) = t.undo_space_slip().expect("a move to undo");
    assert_eq!((old.as_str(), new.as_str()), ("om chặt ", "ok chawj "));
}

#[test]
fn om_put_back_is_not_learned() {
    let dir = TempDir::new("chat-slip-unlearned");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = chatting(&store);
    t.set_guessing(Guessing {
        plain_words_meant: true,
        ..marking()
    });
    assert_eq!(tapping(&mut t, "om sofm. ", &[('k', 1.0)]).0, "om sòm. ");
    let learned = learned_words(&store);
    assert!(learned.contains("sòm"), "{learned}");
    assert!(!learned.contains("om sòm"), "{learned}");
}

#[test]
fn a_touch_keeps_nothing_from_learning_with_slips_left_alone() {
    let dir = TempDir::new("chat-slip-neither");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = guessing(&store);
    t.set_guessing(Guessing {
        plain_words_meant: true,
        ..marking()
    });
    assert_eq!(tapping(&mut t, "om sofm. ", &[('k', 1.0)]).0, "om sòm. ");
    let learned = learned_words(&store);
    assert!(learned.contains("om sòm"), "{learned}");
}

#[test]
fn the_last_word_of_a_full_run_is_only_offered() {
    let dir = TempDir::new("chat-slip-full");
    let store = open(&dir.learned());
    let words = |n: usize| "a ".repeat(n) + "xong om ";
    for (before, fixed) in [(timsen::MAX_RUN - 3, true), (timsen::MAX_RUN - 2, false)] {
        let (text, offered) = tapping(&mut chatting(&store), &words(before), &[('k', 1.0)]);
        assert_eq!(text.ends_with(" ok "), fixed, "{before}");
        assert_eq!(offered.is_empty(), fixed, "{before}: {offered:?}");
    }
}

fn learned_words(store: &Store) -> String {
    let mut saved = Vec::new();
    store.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
    String::from_utf8(saved).unwrap().replace('\t', " ")
}

#[test]
fn om_is_not_learned_while_ok_is_offered() {
    let dir = TempDir::new("chat-slip-offered");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = chatting(&store);
    t.set_guessing(Guessing {
        plain_words_meant: true,
        ..marking()
    });
    let (_, offered) = tapping(&mut t, "duyeejt om.", &[('k', 0.5)]);
    assert_eq!(offered, ["ok."]);
    assert_eq!(t.take_slip_choice(0), Some(("om.".into(), "ok.".into())));
    let learned = learned_words(&store);
    assert!(learned.contains("duyệt"), "{learned}");
    assert!(!learned.contains("om"), "{learned}");
}
