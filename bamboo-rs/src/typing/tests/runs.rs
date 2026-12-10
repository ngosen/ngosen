// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A front end that starts each word afresh, as the Windows one does, still guesses a sentence.

use super::store::{TempDir, guessing, open, type_key};
use super::*;

/// Types `keys` into `text`, ending each word after its Space with `end_word`, or with `reset`.
fn type_word_by_word(t: &mut Typing, text: &mut String, keys: &str, end_word: bool) {
    for c in keys.chars() {
        type_key(t, text, key_of(c));
        if c == ' ' {
            if end_word {
                t.end_word();
            } else {
                t.reset();
            }
        }
    }
}

#[test]
fn a_sentence_goes_on_across_words_ended_one_by_one() {
    let dir = TempDir::new("runs-end-word");
    let store = open(&dir.learned());
    for (end_word, expected) in [(true, "toi đi học "), (false, "toi di hoc ")] {
        let mut text = String::new();
        type_word_by_word(&mut guessing(&store), &mut text, "toi di hoc ", end_word);
        assert_eq!(text, expected, "end_word: {end_word}");
    }
}

#[test]
fn rebuilding_the_word_being_typed_keeps_the_sentence() {
    let dir = TempDir::new("runs-rebuild");
    let store = open(&dir.learned());
    for (reset, expected) in [(false, "toi đi học "), (true, "toi di học ")] {
        let mut t = guessing(&store);
        let mut text = String::new();
        type_word_by_word(&mut t, &mut text, "toi dix", true);
        // Backspace inside the word, which the front end replays by rebuilding it.
        if reset {
            t.reset();
        }
        t.rebuild("di");
        assert_eq!(t.preedit(), "di");
        type_word_by_word(&mut t, &mut text, " hoc ", true);
        assert_eq!(text, expected, "reset: {reset}");
    }
}

#[test]
fn a_peek_tells_what_guessing_would_change() {
    let dir = TempDir::new("runs-peek");
    let store = open(&dir.learned());
    for end_word in [true, false] {
        let mut t = guessing(&store);
        let mut text = String::new();
        for c in "toi di hoc ".chars() {
            let peek = t.peek(key_of(c));
            assert_eq!(t.take_change(), None, "the peek changed nothing");
            if text == "toi " && t.preedit() == "di" {
                assert_eq!(peek.change, Some(("di ".into(), "đi ".into())));
            }
            t.key(key_of(c));
            text += &t.take_commit();
            let change = t.take_change();
            assert_eq!(peek.change, change, "at {c:?}, end_word: {end_word}");
            if let Some((old, new)) = change {
                text.truncate(text.len() - old.len());
                text += &new;
            }
            if c == ' ' && end_word {
                t.end_word();
            }
        }
        assert_eq!(text, "toi đi học ", "end_word: {end_word}");
    }
}
