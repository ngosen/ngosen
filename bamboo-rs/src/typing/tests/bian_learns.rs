// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! What BiAn learns from the words typed.

use super::bian_swap::swap;
use super::bian_words::{pick, type_into};
use super::store::{TempDir, open};
use super::*;

fn typing(store: &Store) -> Typing {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_offers_words: true,
        bian_level: BianLevel::Shortcuts,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &Lists::new("test", ""));
    t.set_store(Some(store));
    t.set_suggesting(true);
    t
}

/// How often each word was learned, from the counts the store keeps.
pub(super) fn learned(store: &Store) -> Vec<(String, u64)> {
    let mut words: Vec<(String, u64)> = (store.0.dictionary.lock().unwrap().snapshot())
        .learned_words()
        .into_iter()
        .map(|(word, times)| (word.to_owned(), times))
        .collect();
    words.sort();
    words
}

fn counts(words: &str) -> Vec<(String, u64)> {
    let mut counts = std::collections::BTreeMap::new();
    for word in words.split_whitespace() {
        *counts.entry(word.to_owned()).or_default() += 1;
    }
    counts.into_iter().collect()
}

#[test]
fn learns_words_left_alone() {
    for (keys, want) in [
        // The open sentence waits, for a word to be put right.
        ("vvtjnam kkg ", ""),
        ("vvtjnam.", ""),
        ("vvtjnam.kkg ", "việt nam"),
        ("vvtjnam kkg⏎", "việt nam không"),
        ("vvtj⏎", "việt"),
        // One word with two in it.
        ("cry vvtj⏎", "của em việt"),
        // Erased and typed again.
        ("vvtjnam <<<<kkg⏎", "việt không"),
        // English, a word in no list and a number are not learned.
        ("vvtjgithub nam 5 kkg⏎", "việt nam không"),
    ] {
        let dir = TempDir::new("bian-learns");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = typing(&store);
        type_into(&mut t, &mut String::new(), keys);
        assert_eq!(learned(&store), counts(want), "{keys:?}");
    }
}

#[test]
fn leaving_the_field_learns_all_but_the_last_word() {
    type Leave = fn(&mut Typing);
    let leave: [(Leave, &str); 4] = [
        (|t| t.reset(), "việt nam"),
        (
            |t| {
                t.commit_word();
                t.reset();
            },
            "việt nam",
        ),
        (|t| t.message_sent(), "việt nam không"),
        (
            |t| {
                t.commit_word();
                t.message_sent();
            },
            "việt nam không",
        ),
    ];
    for (at, (leave, want)) in leave.into_iter().enumerate() {
        let dir = TempDir::new("bian-learns-leave");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = typing(&store);
        type_into(&mut t, &mut String::new(), "vvtjnam kkg ");
        leave(&mut t);
        assert_eq!(learned(&store), counts(want), "{at}");
    }
}

#[test]
fn learns_the_reading_the_user_chose() {
    for (keys, want) in [("ios ", "nhó việt"), ("ver", "việt")] {
        let dir = TempDir::new("bian-learns-swap");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = typing(&store);
        let mut text = String::new();
        type_into(&mut t, &mut text, keys);
        assert!(swap(&mut t, &mut text));
        type_into(&mut t, &mut text, "vvtj⏎");
        assert_eq!(learned(&store), counts(want), "{keys:?}");
    }
}

#[test]
fn a_long_sentence_is_learned_once() {
    let dir = TempDir::new("bian-learns-long");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store);
    type_into(&mut t, &mut String::new(), &"vvtj".repeat(100));
    type_into(&mut t, &mut String::new(), "⏎");
    assert_eq!(learned(&store), [("việt".to_owned(), 100)]);
}

#[test]
fn learns_nothing_in_private_or_with_learning_off() {
    let changes: [fn(&mut Typing, &Store); 4] = [
        |t, _| t.set_private(),
        |_, store| store.set_learning(false),
        |_, store| {
            store.set_learning(false);
            store.set_learning(true);
        },
        |_, store| store.forget().unwrap(),
    ];
    for (at, change) in changes.iter().enumerate() {
        let dir = TempDir::new("bian-learns-off");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = typing(&store);
        type_into(&mut t, &mut String::new(), "vvtjnam kkg ");
        change(&mut t, &store);
        type_into(&mut t, &mut String::new(), "⏎");
        assert_eq!(learned(&store), [], "change {at}");
    }
    // It goes on with the words typed after a forget.
    let dir = TempDir::new("bian-learns-again");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store);
    type_into(&mut t, &mut String::new(), "vvtj");
    store.forget().unwrap();
    type_into(&mut t, &mut String::new(), "nam kkg⏎");
    assert_eq!(learned(&store), counts("nam không"));
}

#[test]
fn trying_a_key_learns_nothing() {
    let dir = TempDir::new("bian-learns-peek");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store);
    type_into(&mut t, &mut String::new(), "vvtjnam");
    t.peek(Key::Enter);
    assert_eq!(learned(&store), []);
}

#[test]
fn offers_what_it_learned() {
    let dir = TempDir::new("bian-learns-offers");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store);
    let place = |t: &mut Typing| {
        type_into(t, &mut String::new(), "vvtj");
        let at = t.suggestions().iter().position(|word| word == "cong");
        t.reset();
        at
    };
    assert_eq!(place(&mut t), None);
    for _ in 0..12 {
        type_into(&mut t, &mut String::new(), "vvtjcog ⏎");
    }
    assert!(place(&mut t).is_some(), "{:?}", learned(&store));
    let mut text = String::new();
    type_into(&mut t, &mut text, "vvtj");
    pick(&mut t, &mut text, "cong");
}

#[test]
fn an_open_word_counts_when_the_text_is_sent() {
    for (keys, want) in [
        ("vvtjnam", "việt nam"),
        ("nam", "nam"),
        // No word as shown, or English.
        ("vvtjvvt", "việt"),
        ("vvtjtest", "việt"),
    ] {
        let dir = TempDir::new("bian-learns-open");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = typing(&store);
        type_into(&mut t, &mut String::new(), keys);
        t.commit_word();
        t.message_sent();
        assert_eq!(learned(&store), counts(want), "{keys:?}");
    }
}

#[test]
fn a_telex_word_keeps_the_words_before_it() {
    let dir = TempDir::new("bian-learns-telex");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store);
    type_into(&mut t, &mut String::new(), "vvtjnam ");
    t.type_telex_word();
    type_into(&mut t, &mut String::new(), "kkg");
    t.commit_word();
    t.message_sent();
    let words = learned(&store);
    for word in counts("việt nam") {
        assert!(words.contains(&word), "{words:?}");
    }
}
