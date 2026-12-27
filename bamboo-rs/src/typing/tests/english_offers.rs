// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, guessing, marking, open, pick_into};
use super::*;

fn offering(store: &Store) -> Typing {
    offering_with(store, false)
}

fn offering_with(store: &Store, prefers_english: bool) -> Typing {
    let mut t = guessing(store);
    t.engine.prefers_english = prefers_english;
    t.set_guessing(Guessing::default());
    t.set_suggesting(true);
    t.set_offering_english(true);
    t
}

/// What the box offers with `keys` typed in a new field.
fn offered(store: &Store, keys: &str) -> Vec<String> {
    offered_with(store, false, keys)
}

fn offered_with(store: &Store, prefers_english: bool, keys: &str) -> Vec<String> {
    let mut t = offering_with(store, prefers_english);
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
    assert_eq!(words[0], "í");
    assert!(words[1..].iter().all(|w| w.starts_with("is")), "{words:?}");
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

#[test]
fn a_word_kept_as_english_offers_its_syllable_first() {
    let dir = TempDir::new("english-syllable");
    let store = open(&dir.learned());
    for (keys, syllable) in [
        ("is", "í"),
        ("Is", "Í"),
        ("if", "ì"),
        ("right now", "nơ"),
        ("cai of", "ò"),
        // Kept only for the English word before it.
        ("manage this", "thí"),
    ] {
        let words = offered_with(&store, true, keys);
        assert_eq!(words.first().map(String::as_str), Some(syllable), "{keys}");
        assert_eq!(words.iter().filter(|w| *w == syllable).count(), 1, "{keys}");
    }
    assert!(offered_with(&store, true, "is").contains(&"issue".to_string()));
    // The dictionary lacks đue and dổ.
    for (keys, syllable) in [("dude", "đue"), ("door", "dổ")] {
        let words = offered_with(&store, true, keys);
        assert!(!words.contains(&syllable.to_string()), "{keys}: {words:?}");
    }
}

#[test]
fn a_syllable_over_an_english_word_offers_that_word_first() {
    let dir = TempDir::new("syllable-english");
    let store = open(&dir.learned());
    for (keys, english) in [
        ("now", "now"),
        ("Now", "Now"),
        ("this", "this"),
        ("is", "is"),
        // The word before asked for the syllable.
        ("con reset", "reset"),
    ] {
        let words = offered(&store, keys);
        assert_eq!(words.first().map(String::as_str), Some(english), "{keys}");
        assert_eq!(words.iter().filter(|w| *w == english).count(), 1, "{keys}");
    }
    assert!(!offered(&store, "hori").contains(&"hori".to_string()));
}

#[test]
fn a_picked_english_word_replaces_the_syllable_and_can_be_taken_back() {
    let dir = TempDir::new("syllable-english-pick");
    let store = open(&dir.learned());
    let mut t = offering(&store);
    let mut shown = field(&mut t, "cai now");
    pick_into(&mut t, &mut shown, "now");
    assert_eq!(shown, "cai now ");
    assert_eq!(t.take_back_pick(), Some("now ".to_string()));
    assert_eq!(t.preedit(), "nơ");
    assert_eq!(field(&mut t, " "), "nơ ");
}

#[test]
fn a_picked_syllable_replaces_the_english_word_and_can_be_taken_back() {
    let dir = TempDir::new("english-syllable-pick");
    let store = open(&dir.learned());
    for (keys, word, text) in [
        ("is", "í", "í "),
        ("cai if", "ì", "cai ì "),
        // Kept only for the English word before it, which the pick must not lose.
        ("manage this", "thí", "manage thí "),
    ] {
        let mut t = offering_with(&store, true);
        let mut shown = field(&mut t, keys);
        pick_into(&mut t, &mut shown, word);
        assert_eq!(shown, text);
        assert_eq!(t.take_back_pick(), Some(format!("{word} ")));
        assert_eq!(
            field(&mut t, " "),
            format!("{} ", keys.rsplit(' ').next().unwrap()),
            "{keys}"
        );
    }
}

#[test]
fn no_syllable_is_offered_in_a_private_field_with_the_box_off_or_over_a_macro() {
    let dir = TempDir::new("english-syllable-off");
    let store = open(&dir.learned());
    let mut private = offering(&store);
    private.set_private();
    let mut off = offering(&store);
    off.set_suggesting(false);
    let mut expanding = offering(&store);
    expanding.set_macros(Some(&Macros::new([("now", "bây giờ")], true)));
    for mut t in [private, off, expanding] {
        field(&mut t, "now");
        assert_eq!(t.suggestions(), Vec::<String>::new());
    }
}

#[test]
fn a_word_taken_back_still_starts_its_sentence() {
    let dir = TempDir::new("english-syllable-start");
    let store = open(&dir.learned());
    let mut direct = offering(&store);
    field(&mut direct, "Hero");
    let mut t = offering(&store);
    let mut shown = field(&mut t, "Her");
    pick_into(&mut t, &mut shown, "Hẻ");
    t.take_back_pick();
    field(&mut t, "o");
    assert_eq!(t.preedit(), direct.preedit());
}

#[test]
fn a_word_rebuilt_without_its_keys_is_not_read_as_english() {
    let dir = TempDir::new("english-rebuilt");
    let store = open(&dir.learned());
    let mut t = offering(&store);
    let mut shown = field(&mut t, "manage bow");
    pick_into(&mut t, &mut shown, "bởi");
    t.take_back_pick();
    assert_eq!(field(&mut t, "ost "), "bốt ");
}

#[test]
fn a_macro_of_the_users_own_expands_over_the_syllable() {
    for (key, text) in [
        ("now", "bây giờ "),
        ("this", "bây giờ "),
        ("nơ", "bây giờ "),
    ] {
        let mut t = Typing::new(&Settings::default(), &Lists::new(ENGLISH, KEEP));
        t.set_macros(Some(&Macros::new([(key, "bây giờ")], true)));
        let keys = if key == "nơ" {
            "now "
        } else {
            &format!("{key} ")
        };
        assert_eq!(field(&mut t, keys), text, "{key}");
    }
}
