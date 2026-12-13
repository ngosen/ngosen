// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, open, type_key};
use super::*;

fn choosing(store: &Store) -> Typing {
    let mut t = telex();
    t.set_store(Some(store));
    t.set_wide_fixing(true);
    t.set_slip_choosing(true);
    t
}

/// The words offered right after `keys`, as the text that becomes each.
fn choices_after(t: &mut Typing, keys: &str) -> (String, Vec<(String, String)>) {
    let text = field(t, keys);
    (text, t.slip_choices())
}

#[test]
fn a_slip_too_close_to_call_offers_the_words_it_may_be() {
    let dir = TempDir::new("choices-close");
    let store = open(&dir.learned());
    // nữa, z typed for x, is far likelier than any other, but not by enough to be made.
    let (text, choices) = choices_after(&mut choosing(&store), "nuwaz ");
    assert_eq!(text, "nuwaz ", "offered, never made unasked");
    let words: Vec<&str> = choices.iter().map(|(_, new)| new.as_str()).collect();
    assert_eq!(words.first(), Some(&"nữa "), "{words:?}");
    assert!(words.len() > 1, "{words:?}");
    // Without the w, nuaz shows nua: z asks for no marks, so it is no reading of nửa.
    assert!(!words.contains(&"nửa "), "{words:?}");
    assert!(words.len() <= 3, "{words:?}");
    assert!(
        choices.iter().all(|(old, _)| old == "nuwaz "),
        "{choices:?}"
    );
}

#[test]
fn a_choice_taken_replaces_the_word_and_stays() {
    let dir = TempDir::new("choices-take");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let (mut text, choices) = choices_after(&mut t, "nuwaz ");
    let second = choices.get(1).expect("a second word").clone();
    assert_eq!(t.take_slip_choice(1), Some(second.clone()));
    let (old, new) = second;
    text.truncate(text.len() - old.len());
    text += &new;
    for c in "ddi ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, format!("{new}đi "));
}

#[test]
fn no_choices_for_a_slip_fixed_or_with_choosing_off() {
    let dir = TempDir::new("choices-none");
    let store = open(&dir.learned());
    let (text, choices) = choices_after(&mut choosing(&store), "ddi nuwaz ");
    assert_eq!((text.as_str(), choices.len()), ("đi nữa ", 0));
    let mut off = choosing(&store);
    off.set_slip_choosing(false);
    let (text, choices) = choices_after(&mut off, "nuwaz ");
    assert_eq!((text.as_str(), choices.len()), ("nuwaz ", 0));
}

#[test]
fn choices_last_for_the_next_key_only() {
    let dir = TempDir::new("choices-key");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let (_, choices) = choices_after(&mut t, "nuwaz ");
    assert!(!choices.is_empty());
    t.key(key_of('n'));
    assert!(t.slip_choices().is_empty());
    assert_eq!(t.take_slip_choice(0), None);
}
