// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, marking, open};
use super::*;

/// Types `keys` into an empty field as an app would: a key the engine leaves goes in as typed.
fn in_app(t: &mut Typing, keys: &str) -> String {
    in_app_after(t, String::new(), keys)
}

fn in_app_after(t: &mut Typing, mut text: String, keys: &str) -> String {
    for c in keys.chars() {
        let key = key_of(c);
        let took = t.key(key);
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            text += &new;
        }
        if !took {
            match key {
                Key::Char(c) => text.push(c),
                Key::Backspace => {
                    text.pop();
                }
                Key::Enter => text.push('\n'),
            }
        }
    }
    text
}

fn raw() -> Typing {
    typing(Settings {
        raw_after_slash: true,
        ..Settings::default()
    })
}

#[test]
fn is_off_by_default() {
    assert_eq!(in_app(&mut telex(), "/dd "), "/đ ");
}

#[test]
fn a_word_starting_with_a_slash_stays_as_typed() {
    for keys in [
        "/dd ",
        "/resume ",
        "/cost ",
        "cd /usr/share ",
        "ls /home/u/.config/foo@bar/test ",
        "cd ./test ",
        "cd ../test ",
        "ls ~/test ",
        "`/cost` ",
        "(/usage) ",
    ] {
        assert_eq!(in_app(&mut raw(), keys), keys, "{keys}");
    }
}

#[test]
fn a_slash_inside_a_word_is_still_vietnamese() {
    for (keys, want) in [
        ("vaf/hoawcj ", "và/hoặc "),
        ("1/2 ngayf ", "1/2 ngày "),
        ("km/h ", "km/h "),
        ("xin chaof /resume ", "xin chào /resume "),
        ("/resume xin chaof ", "/resume xin chào "),
    ] {
        assert_eq!(in_app(&mut raw(), keys), want, "{keys}");
    }
}

#[test]
fn deleting_the_slash_types_vietnamese_again() {
    let mut t = raw();
    assert_eq!(in_app(&mut t, "/dd"), "/dd");
    assert_eq!(in_app_after(&mut t, "/dd".into(), "⌫⌫⌫vieetj "), "việt ");
}

#[test]
fn tab_ends_the_word_as_when_an_app_completes_the_command() {
    assert_eq!(in_app(&mut raw(), "/res\tvieetj "), "/res\tviệt ");
}

#[test]
fn enter_ends_the_word() {
    assert_eq!(in_app(&mut raw(), "/cost⏎vieetj "), "/cost\nviệt ");
}

#[test]
fn a_moved_cursor_is_not_at_a_word_start_unless_the_caller_says_so() {
    let mut t = raw();
    assert_eq!(in_app(&mut t, "xin "), "xin ");
    t.reset();
    assert_eq!(in_app(&mut t, "/dd "), "/đ ");
    t.reset();
    t.set_at_word_start(true);
    assert_eq!(in_app(&mut t, "/dd "), "/dd ");
}

#[test]
fn backspace_before_typing_keeps_the_word_start() {
    assert_eq!(in_app(&mut raw(), "⌫/cost "), "/cost ");
}

#[test]
fn a_peek_leaves_a_raw_key_to_the_app() {
    let mut t = raw();
    in_app(&mut t, "/d");
    let peek = t.peek(Key::Char('d'));
    assert!(!peek.took);
    assert_eq!(peek.preedit, "");
}

#[test]
fn a_slash_after_a_word_already_in_the_field_is_still_vietnamese() {
    let mut t = raw();
    t.rebuild("và");
    assert_eq!(in_app_after(&mut t, String::new(), "/hoawcj "), "và/hoặc ");
}

fn raw_with(store: &Store) -> Typing {
    let mut t = raw();
    t.set_guessing(marking());
    t.set_store(Some(store));
    t
}

#[test]
fn a_word_taken_from_the_field_ends_the_raw_word() {
    for reopen in [false, true] {
        let mut t = raw();
        in_app(&mut t, "/dd");
        if reopen {
            t.reopen_committed("và");
        } else {
            t.rebuild("và");
        }
        assert!(t.peek(Key::Char('s')).took, "reopen: {reopen}");
        assert!(t.key(Key::Char('s')), "reopen: {reopen}");
    }
}

#[test]
fn a_raw_tap_leaves_nothing_for_the_next_word() {
    let mut t = raw();
    in_app(&mut t, "/");
    assert!(!t.key_tapped(Key::Char('x'), &[('t', 1.0)]));
    assert!(t.engine.next_tap.is_none());
}

#[test]
fn keys_left_to_the_app_score_nothing() {
    let dir = TempDir::new("raw-rank");
    let store = open(&dir.learned());
    let mut t = raw_with(&store);
    in_app(&mut t, "/");
    assert_eq!(
        t.rank_keys(&[Key::Char('d'), Key::Char('h')], true),
        [0.0, 0.0]
    );
}

#[test]
fn a_pick_ends_the_word_as_a_space_does() {
    let dir = TempDir::new("raw-pick");
    let store = open(&dir.learned());
    let mut t = raw_with(&store);
    t.set_suggesting(true);
    let mut text = in_app(&mut t, "vie");
    let offered = t.suggestions();
    assert!(t.pick(0), "{offered:?}");
    text += &t.take_commit();
    assert!(text.ends_with(' '), "{text:?}");
    assert_eq!(
        in_app_after(&mut t, text.clone(), "/dd "),
        format!("{text}/dd ")
    );
}

#[test]
fn a_raw_key_drops_no_word() {
    let shorthand = ChatShorthand::open(None);
    let mut t = raw();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(in_app(&mut t, "ko "), "không ");
    in_app_after(&mut t, "không ".into(), "/");
    assert_eq!(t.take_dropped_word(), "");
}
