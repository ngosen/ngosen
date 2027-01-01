// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Picking an English word for the keys typed so far in BiAn.

use super::bian_learns::learned;
use super::bian_words::{pick, shown, type_into};
use super::store::{TempDir, open};
use super::*;

fn typing(store: &Store) -> Typing {
    let mut t = super::bian_words::typing(store, |_| {});
    t.set_offering_english(true);
    t
}

/// Types `keys`, with `!` for Ctrl.
fn after(t: &mut Typing, keys: &str) -> String {
    let mut text = String::new();
    for (at, part) in keys.split('!').enumerate() {
        if at > 0 {
            t.tap_as_typed();
            text += &t.take_commit();
            assert_eq!(t.take_change(), None);
        }
        type_into(t, &mut text, part);
    }
    text
}

#[test]
fn offers_english_where_no_vietnamese_word_goes_on() {
    let dir = TempDir::new("bian-english-offers");
    let store = open(&dir.learned());
    for (keys, first) in [
        ("vid", Some("video")),
        ("Vid", Some("Video")),
        ("vvtjvid", Some("video")),
        ("!g", Some("game")),
        ("!G", Some("Game")),
        ("!GA", Some("GAME")),
        ("vvtj!vers", Some("version")),
        ("vi", None),
        ("gam", None),
        ("!", None),
        ("vvtj", None),
        ("100vid", None),
        ("test ", None),
        // The word is in the field again only once a letter goes.
        ("test <", None),
        ("test <<", Some("test")),
        ("!vers.", None),
        ("!zzz", None),
    ] {
        let mut t = typing(&store);
        after(&mut t, keys);
        let offered = t.suggestions();
        let english = |word: &str| first.is_none_or(|first| first == word);
        match first {
            Some(_) => assert!(
                offered.first().is_some_and(|w| english(w)),
                "{keys:?} {offered:?}"
            ),
            None => assert!(
                !["game", "video"]
                    .iter()
                    .any(|w| offered.iter().any(|o| o == w)),
                "{keys:?} {offered:?}"
            ),
        }
        if first.is_some() {
            t.set_offering_english(false);
            assert!(t.suggestions().is_empty(), "{keys:?}");
            t.set_offering_english(true);
            t.set_private();
            assert!(t.suggestions().is_empty(), "{keys:?}");
        }
    }
}

#[test]
fn offers_no_english_while_keys_end_a_vietnamese_word() {
    let dir = TempDir::new("bian-english-ends");
    let store = open(&dir.learned());
    let mut t = typing(&store);
    type_into(&mut t, &mut String::new(), "adm");
    assert!(!t.key_hints().unwrap().ends.is_empty());
    assert_eq!(t.suggestions(), Vec::<String>::new());
    let mut t = typing(&store);
    after(&mut t, "!adm");
    assert_eq!(t.suggestions()[0], "admin");
}

#[test]
fn offers_nothing_without_a_store() {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_offers_words: true,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &Lists::new("", ""));
    t.set_suggesting(true);
    t.set_offering_english(true);
    type_into(&mut t, &mut String::new(), "vid");
    assert!(t.suggestions().is_empty());
}

#[test]
fn a_picked_english_word_goes_on_as_a_typed_one() {
    let dir = TempDir::new("bian-english-pick");
    let store = open(&dir.learned());
    for (then, want) in [
        ("", "việt version "),
        (",", "việt version,"),
        (" ", "việt version "),
        ("kkg", "việt version không"),
        ("vvtj", "việt version việt "),
        ("<", "việt version"),
        ("<<", "việt versio"),
        ("<<n ", "việt version "),
        ("<s ", "việt versions "),
        ("<io ", "việt versionio "),
        ("< vvtj", "việt version việt "),
        ("test ", "việt version test "),
    ] {
        let mut t = typing(&store);
        let mut text = after(&mut t, "vvtj!vers");
        pick(&mut t, &mut text, "version");
        assert!(!t.as_typed());
        type_into(&mut t, &mut text, then);
        assert_eq!(shown(&t, &text), want, "{then:?}");
    }
}

#[test]
fn an_old_english_list_is_not_picked_from() {
    let dir = TempDir::new("bian-english-old");
    let store = open(&dir.learned());
    let changes: [fn(&mut Typing); 4] = [
        |t| assert!(t.key(Key::Char('i'))),
        |t| t.reset(),
        |t| t.set_private(),
        |t| assert!(t.key(Key::Backspace)),
    ];
    for (at, change) in changes.iter().enumerate() {
        let mut t = typing(&store);
        after(&mut t, "!vers");
        assert!(!t.suggestions().is_empty());
        change(&mut t);
        assert!(!t.pick(0), "change {at}");
    }
}

#[test]
fn a_picked_english_word_takes_the_case_shown() {
    let dir = TempDir::new("bian-english-case");
    let store = open(&dir.learned());
    let mut t = typing(&store);
    let mut text = after(&mut t, "!vers");
    assert_eq!(t.suggestions()[0], "version");
    assert!(t.pick_as(0, "VERSION"));
    text += &t.take_commit();
    type_into(&mut t, &mut text, "<<");
    assert_eq!(shown(&t, &text), "VERSIO");
}

#[test]
fn a_picked_english_word_is_not_learned() {
    let dir = TempDir::new("bian-english-learn");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store);
    let mut text = after(&mut t, "vvtj!vers");
    pick(&mut t, &mut text, "version");
    type_into(&mut t, &mut text, "nam . kkg ");
    t.reset();
    let learned: Vec<String> = learned(&store).into_iter().map(|(word, _)| word).collect();
    assert!(learned.contains(&"việt".to_owned()), "{learned:?}");
    assert!(!learned.contains(&"version".to_owned()), "{learned:?}");
}
