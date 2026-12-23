// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, guessing, marking, open, pick_into};
use super::*;

fn offering(store: &Store) -> Typing {
    let mut t = guessing(store);
    t.set_guessing(Guessing::default());
    t.set_suggesting(true);
    t.set_offering_english(true);
    t
}

/// What the box offers with `keys` typed in a new field.
fn offered(store: &Store, keys: &str) -> Vec<String> {
    let mut t = offering(store);
    field(&mut t, keys);
    t.suggestions()
}

#[test]
fn keys_that_no_longer_compose_still_grow_into_english_words() {
    let dir = TempDir::new("english-raw");
    let store = open(&dir.learned());
    assert_eq!(offered(&store, "goog"), ["google"]);
    assert_eq!(offered(&store, "tooi meeti"), ["meeting"]);
}

#[test]
fn words_offered_for_keys_take_their_case() {
    let dir = TempDir::new("english-case");
    let store = open(&dir.learned());
    assert_eq!(offered(&store, "Goog"), ["Google"]);
    assert_eq!(offered(&store, "GOOG"), ["GOOGLE"]);
}

#[test]
fn keys_shown_offer_nothing_unless_english_words_are_on() {
    let dir = TempDir::new("english-off");
    let store = open(&dir.learned());
    let mut t = offering(&store);
    t.set_offering_english(false);
    field(&mut t, "goog");
    assert_eq!(t.suggestions(), Vec::<String>::new());
}

#[test]
fn no_english_word_is_offered_in_a_private_field_or_over_a_macro() {
    let dir = TempDir::new("english-private");
    let store = open(&dir.learned());
    let mut t = telex();
    t.set_private();
    t.set_store(Some(&store));
    t.set_suggesting(true);
    t.set_offering_english(true);
    field(&mut t, "goog");
    assert_eq!(t.suggestions(), Vec::<String>::new());
    let mut t = offering(&store);
    t.set_macros(Some(&Macros::new([("goog", "tìm kiếm")], true)));
    field(&mut t, "goog");
    assert_eq!(t.suggestions(), Vec::<String>::new());
}

#[test]
fn typing_goes_on_from_the_keys_after_a_pick_is_taken_back() {
    let dir = TempDir::new("english-take-back");
    let store = open(&dir.learned());
    for (keys, word, more, text) in [
        ("goog", "google", "le ", "google "),
        ("Goog", "Google", "le ", "Google "),
        ("goog", "google", "⌫d ", "good "),
        ("meeti", "meeting", "ng ", "meeting "),
    ] {
        let mut t = offering(&store);
        let mut shown = field(&mut t, keys);
        t.suggestions();
        pick_into(&mut t, &mut shown, word);
        assert_eq!(t.take_back_pick(), Some(format!("{word} ")));
        assert_eq!(t.preedit(), keys);
        assert_eq!(field(&mut t, more), text, "{keys} then {more}");
    }
}

#[test]
fn keys_shown_after_english_words_offer_only_words_that_begin_so() {
    let dir = TempDir::new("english-context");
    let store = open(&dir.learned());
    let mut t = offering(&store);
    t.set_guessing(marking());
    field(&mut t, "the is");
    assert_eq!(t.preedit(), "is");
    let words = t.suggestions();
    assert!(words.contains(&"island".to_string()), "{words:?}");
    assert!(words.iter().all(|w| w.starts_with("is")), "{words:?}");
}

#[test]
fn an_empty_box_offers_common_english_words_the_table_lacks() {
    let dir = TempDir::new("english-listed");
    let store = open(&dir.learned());
    assert!(offered(&store, "tooi deadl").contains(&"deadline".to_string()));
    assert_eq!(offered(&store, "Beca"), ["Because"]);
    assert_eq!(offered(&store, "BECA"), ["BECAUSE"]);
    let mut t = offering(&store);
    let mut text = field(&mut t, "tooi beca");
    pick_into(&mut t, &mut text, "because");
    assert_eq!(text, "tôi because ");
}

#[test]
fn listed_english_words_join_no_other_suggestion() {
    let dir = TempDir::new("english-joined");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.set_guessing(Guessing::default());
    t.set_suggesting(true);
    field(&mut t, "shop");
    let without = t.suggestions();
    assert!(!without.is_empty());
    assert_eq!(offered(&store, "shop"), without);
}

#[test]
fn listed_english_words_leave_vietnamese_words_and_short_starts_alone() {
    let dir = TempDir::new("english-vietnamese");
    let store = open(&dir.learned());
    // vui is a whole word, though it begins vuitton.
    assert_eq!(offered(&store, "tooi vui"), Vec::<String>::new());
    assert_eq!(offered(&store, "xq"), Vec::<String>::new());
    let mut t = offering(&store);
    t.set_macros(Some(&Macros::new([("beca", "bé ca")], true)));
    field(&mut t, "beca");
    assert_eq!(t.suggestions(), Vec::<String>::new());
}
