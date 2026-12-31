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
    let mut t = telex();
    t.set_store(Some(&open(&dir.learned())));
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    assert_eq!(field(&mut t, "truowc s"), "trước ");
    t.set_dot_joins_words(true);
    t.undo_space_slip();
    t.reset();
    assert_eq!(field(&mut t, "barre"), "");
    assert_eq!(field(&mut t, "."), "barre.");
}
