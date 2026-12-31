// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, open, type_key};
use super::*;

fn on_command_line(store: &Store) -> Typing {
    let mut t = telex();
    t.set_command_line_fixing(Some(store));
    t
}

/// Backspace right after a Space: takes the word back into the preedit.
fn take_back(t: &mut Typing, text: &mut String) {
    let shown = t.take_back_word().expect("something to take back");
    assert!(text.ends_with(&shown), "{text:?} ends with {shown:?}");
    text.truncate(text.len() - shown.len());
}

#[test]
fn a_slip_is_fixed_only_while_the_field_is_a_command_line() {
    let dir = TempDir::new("command-line");
    let store = open(&dir.learned());
    let mut t = on_command_line(&store);
    assert_eq!(field(&mut t, "xin hcaof "), "xin chào ");
    assert_eq!(field(&mut t, "git tahy "), "git tahy ", "no marks typed");
    t.set_command_line_fixing(None);
    t.reset();
    assert_eq!(field(&mut t, "xin hcaof "), "xin hcaof ");
    assert!(!t.engine.in_shell);
}

#[test]
fn a_peek_tells_the_fix_and_backspace_gives_the_keys_back() {
    let dir = TempDir::new("command-line-back");
    let store = open(&dir.learned());
    let mut t = on_command_line(&store);
    let mut text = field(&mut t, "xin hcaof");
    let peek = t.peek(Key::Char(' '));
    assert_eq!((peek.commit.as_str(), peek.change), ("chào ", None));
    type_key(&mut t, &mut text, Key::Char(' '));
    assert_eq!(text, "xin chào ");
    take_back(&mut t, &mut text);
    assert_eq!((text.as_str(), t.preedit()), ("xin ", "hcaof"));
    type_key(&mut t, &mut text, Key::Char(' '));
    assert_eq!(text, "xin hcaof ", "taken back stays");
}

#[test]
fn setting_the_same_store_again_keeps_the_words_before() {
    let dir = TempDir::new("command-line-again");
    let store = open(&dir.learned());
    let mut t = on_command_line(&store);
    let mut text = field(&mut t, "xin ");
    t.set_command_line_fixing(Some(&store.clone()));
    for c in "hcaof ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "xin chào ");
}

#[test]
fn a_word_typed_over_twice_is_learned_until_taken_back() {
    let dir = TempDir::new("command-line-learn");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = on_command_line(&store);
    for _ in 0..2 {
        let mut text = field(&mut t, "cvais ");
        let typed = text.trim_end().to_string();
        text.clear();
        t.reopen_committed(&typed);
        for _ in typed.chars() {
            t.key(Key::Backspace);
        }
        for c in "cais ".chars() {
            type_key(&mut t, &mut text, key_of(c));
        }
        assert_eq!(text, "cái ");
    }
    let mut text = field(&mut t, "cvais ");
    assert_eq!(text, "cái ");
    take_back(&mut t, &mut text);
    type_key(&mut t, &mut text, Key::Char(' '));
    assert_ne!(text, "cái ", "taken back");
    assert_ne!(field(&mut t, "cvais "), "cái ", "for good");
}

#[test]
fn a_private_command_line_fixes_nothing() {
    let dir = TempDir::new("command-line-private");
    let store = open(&dir.learned());
    let mut t = telex();
    t.set_private();
    t.set_command_line_fixing(Some(&store));
    assert_eq!(field(&mut t, "xin hcaof "), "xin hcaof ");
}

#[test]
fn a_new_command_line_starts_with_no_words_before() {
    let dir = TempDir::new("command-line-enter");
    let store = open(&dir.learned());
    let mut t = on_command_line(&store);
    assert_eq!(field(&mut t, "hcaof "), "hcaof ", "nothing before");
    t.reset();
    field(&mut t, "xin ");
    t.key(Key::Enter);
    assert_eq!(field(&mut t, "hcaof "), "hcaof ");
}

#[test]
fn a_fix_is_not_taken_back_from_another_store() {
    let (a, b) = (
        TempDir::new("command-line-a"),
        TempDir::new("command-line-b"),
    );
    let (a, b) = (open(&a.learned()), open(&b.learned()));
    for store in [&a, &b] {
        store.set_learning(true);
        for _ in 0..2 {
            store.0.learning.count_typed_over("cvais", "cái");
        }
    }
    let mut t = on_command_line(&a);
    assert_eq!(field(&mut t, "cvais "), "cái ");
    t.set_command_line_fixing(Some(&b));
    assert_eq!(t.take_back_word(), None);
    t.reopen_committed("cvais");
    assert!(b.0.learning.correction("cvais").is_some());
}

#[test]
fn putting_a_moved_key_back_keeps_how_a_dot_is_read() {
    let dir = TempDir::new("command-line-dot");
    let store = open(&dir.learned());
    let moved = || {
        let mut t = telex();
        t.set_store(Some(&store));
        t.set_moving_slipped_keys(true);
        t.set_moving_keys_at_once(true);
        t
    };
    let ends = |mut t: Typing, how: &str| {
        t.reset();
        assert_eq!(field(&mut t, "barre"), "");
        assert_eq!(field(&mut t, "."), "barre.", "{how}");
    };
    let mut t = moved();
    assert_eq!(field(&mut t, "truowc s"), "trước ");
    t.set_dot_joins_words(true);
    assert!(t.undo_space_slip().is_some());
    ends(t, "by Backspace");

    let mut t = moved();
    field(&mut t, "truowc ");
    t.key(Key::Char('s'));
    assert!(t.take_change().is_some());
    t.set_dot_joins_words(true);
    t.edit_dropped();
    ends(t, "not shown");
}

#[test]
fn letters_after_a_deleted_space_are_not_fixed_as_a_word() {
    let dir = TempDir::new("command-line-erase");
    let store = open(&dir.learned());
    let mut t = on_command_line(&store);
    field(&mut t, "xin ");
    assert!(!t.key(Key::Backspace), "the field deletes the space");
    assert_eq!(field(&mut t, "hcaof "), "hcaof ");
    t.key(Key::Enter);
    assert_eq!(field(&mut t, "xin hcaof "), "xin chào ", "a new line");
}

/// Types `cvais`, reopens it, lets `between` run, then types `cái` over it.
fn type_over(t: &mut Typing, between: impl Fn(&mut Typing)) {
    let typed = field(t, "cvais ").trim_end().to_string();
    t.reopen_committed(&typed);
    between(t);
    for _ in typed.chars() {
        t.key(Key::Backspace);
    }
    assert_eq!(field(t, "cais "), "cái ");
}

#[test]
fn a_word_typed_over_counts_only_where_it_was_reopened_and_not_after_a_forget() {
    let (a, b) = (
        TempDir::new("command-line-over-a"),
        TempDir::new("command-line-over-b"),
    );
    let (a, b) = (open(&a.learned()), open(&b.learned()));
    let learned = |store: &Store| store.0.learning.correction("cvais").is_some();
    for store in [&a, &b] {
        store.set_learning(true);
        store.0.learning.count_typed_over("cvais", "cái");
    }
    let mut t = on_command_line(&a);
    type_over(&mut t, |t| t.set_command_line_fixing(Some(&b)));
    assert!(!learned(&b), "reopened in the other store");

    type_over(&mut t, |_| b.forget().unwrap());
    type_over(&mut t, |_| {});
    assert!(!learned(&b), "the one before the forget does not count");
    type_over(&mut t, |_| {});
    assert!(learned(&b));
}

/// Types `keys`, `⌫` for Backspace, into a field that also takes the keys passed on to it.
fn on_the_line(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        let key = if c == '⌫' {
            Key::Backspace
        } else {
            key_of(c)
        };
        let took = t.key(key);
        *text += &t.take_commit();
        match key {
            _ if took => {}
            Key::Backspace => _ = text.pop(),
            _ => text.push(c),
        }
    }
}

#[test]
fn letters_after_a_path_typed_as_it_is_go_on_it() {
    let dir = TempDir::new("command-line-path");
    let store = open(&dir.learned());
    store.set_learning(true);
    for _ in 0..2 {
        store.0.learning.count_typed_over("cvais", "cái");
    }
    let settings = Settings {
        raw_after_slash: true,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &Lists::new(ENGLISH, KEEP));
    t.set_command_line_fixing(Some(&store));
    t.set_at_word_start(true);
    let mut text = String::new();
    on_the_line(&mut t, &mut text, "/tmp/x ⌫");
    assert_eq!(text, "/tmp/x");
    on_the_line(&mut t, &mut text, "cvais ");
    assert_ne!(text, "/tmp/xcái ");
    on_the_line(&mut t, &mut text, "cvais ");
    assert!(text.ends_with(" cái "), "{text:?}");
}

#[test]
fn turning_command_line_fixing_off_forgets_the_line() {
    let dir = TempDir::new("command-line-off");
    let store = open(&dir.learned());
    store.set_learning(true);
    for _ in 0..2 {
        store.0.learning.count_typed_over("cvais", "cái");
    }
    let mut t = on_command_line(&store);
    let mut text = String::new();
    on_the_line(&mut t, &mut text, "foo.");
    t.set_command_line_fixing(None);
    on_the_line(&mut t, &mut text, "x ");
    t.set_command_line_fixing(Some(&store));
    on_the_line(&mut t, &mut text, "cvais ");
    assert_eq!(text, "foo.x cái ");
}
