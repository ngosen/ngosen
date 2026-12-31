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
