// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, marking, open};
use super::*;

/// A store that learns, kept in `dir`.
pub(super) fn learning(dir: &TempDir) -> Store {
    let store = open(&dir.learned());
    store.set_learning(true);
    store
}

/// A field that learns corrections from `store` and offers suggestions.
pub(super) fn correcting(store: &Store) -> Typing {
    let mut t = telex();
    t.set_guessing(marking());
    t.set_store(Some(store));
    t.set_suggesting(true);
    t.set_correcting(true);
    t
}

/// Types `keys` and Space, then, as the front end does on Backspace right after, reopens the word
/// committed and erases it.
pub(super) fn erase_after(t: &mut Typing, keys: &str) {
    let word = typed(t, &format!("{keys} "));
    let word = word.trim_end();
    t.reopen_committed(word);
    for _ in word.chars() {
        t.key(Key::Backspace);
    }
}

/// Picks `word` from the box in place of what is being typed.
fn pick(t: &mut Typing, word: &str) {
    let offered = t.suggestions();
    let i = offered.iter().position(|w| w == word);
    assert!(t.pick(i.unwrap_or(usize::MAX)), "{word} not in {offered:?}");
    t.take_commit();
}

/// Types `keys` and Space, then erases that word and types `over` and Space instead.
pub(super) fn type_over(t: &mut Typing, keys: &str, over: &str) {
    erase_after(t, keys);
    typed(t, &format!("{over} "));
}

/// Types `keys` and Space, then erases that word, types `start` and picks `word` from the box.
fn pick_over(t: &mut Typing, keys: &str, start: &str, word: &str) {
    erase_after(t, keys);
    typed(t, start);
    pick(t, word);
}

#[test]
fn a_typo_typed_over_twice_is_corrected_from_then_on() {
    let dir = TempDir::new("corrected-typed-over");
    let store = learning(&dir);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "ohim ", "once is not enough");
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "phím ");
    // Backspace right after gives the word back and forgets the correction.
    assert_eq!(t.take_back_word().as_deref(), Some("phím "));
    typed(&mut t, " ");
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}

#[test]
fn a_typo_replaced_by_a_suggestion_twice_is_corrected_from_then_on() {
    let dir = TempDir::new("corrected-picked");
    let store = learning(&dir);
    let mut t = correcting(&store);
    pick_over(&mut t, "ohim", "ph", "phim");
    assert_eq!(typed(&mut t, "ohim "), "ohim ", "once is not enough");
    pick_over(&mut t, "ohim", "ph", "phim");
    assert_eq!(typed(&mut t, "ohim "), "phim ");
}

#[test]
fn a_word_completed_from_the_box_is_no_typo() {
    let dir = TempDir::new("completed-picked");
    let store = learning(&dir);
    let mut t = correcting(&store);
    for _ in 0..2 {
        typed(&mut t, "ph");
        pick(&mut t, "phim");
    }
    assert_eq!(typed(&mut t, "ph "), "ph ");
}

#[test]
fn nothing_is_learned_with_learning_off_or_in_a_private_field() {
    let dir = TempDir::new("corrected-off");
    let store = learning(&dir);
    store.set_learning(false);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phims");
    type_over(&mut t, "ohim", "phims");
    store.set_learning(true);
    assert_eq!(typed(&mut t, "ohim "), "ohim ", "learning off");

    let mut private = correcting(&store);
    private.set_private();
    type_over(&mut private, "ohim", "phims");
    type_over(&mut private, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "ohim ", "private field");
}

#[test]
fn a_field_left_off_neither_learns_nor_corrects() {
    let dir = TempDir::new("corrected-not-asked");
    let store = learning(&dir);
    let mut t = correcting(&store);
    t.set_correcting(false);
    type_over(&mut t, "ohim", "phims");
    type_over(&mut t, "ohim", "phims");
    t.set_correcting(true);
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}

#[test]
fn the_count_toward_a_correction_outlives_the_program() {
    let dir = TempDir::new("corrected-restart");
    {
        let store = learning(&dir);
        type_over(&mut correcting(&store), "ohim", "phims");
        store.save_and_wait().unwrap();
    }
    let store = learning(&dir);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "phím ");
}

/// A store in `dir` that already counts `ohim` typed over as `phím` once.
fn counted_once(dir: &TempDir) {
    let store = learning(dir);
    type_over(&mut correcting(&store), "ohim", "phims");
    store.save_and_wait().unwrap();
}

#[test]
fn a_pick_taken_back_does_not_count() {
    let dir = TempDir::new("corrected-pick-taken-back");
    let store = learning(&dir);
    let mut t = correcting(&store);
    for _ in 0..2 {
        pick_over(&mut t, "ohim", "ph", "phim");
        assert!(t.take_back_pick().is_some());
        typed(&mut t, "ims ");
    }
    assert_eq!(typed(&mut t, "ohim "), "phím ");
}

#[test]
fn turning_learning_off_drops_the_counts_read() {
    let dir = TempDir::new("corrected-off-drops");
    counted_once(&dir);
    let store = open(&dir.learned());
    store.set_learning(false);
    store.save_and_wait().unwrap();
    let store = learning(&dir);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}

#[test]
fn a_word_typed_over_while_learning_is_off_leaves_the_counts_read() {
    let dir = TempDir::new("corrected-off-keeps");
    counted_once(&dir);
    let store = open(&dir.learned());
    type_over(&mut correcting(&store), "ohim", "xyz");
    store.set_learning(true);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "phím ");
}

#[test]
fn a_word_reopened_before_a_forget_does_not_count() {
    let dir = TempDir::new("corrected-forget-while-open");
    let store = learning(&dir);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phims");
    erase_after(&mut t, "ohim");
    typed(&mut t, "ph");
    store.forget().unwrap();
    pick(&mut t, "phim");
    type_over(&mut t, "ohim", "phim");
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}

#[test]
fn a_pick_taken_back_after_a_forget_brings_nothing_back() {
    let dir = TempDir::new("corrected-taken-back-after-forget");
    let store = learning(&dir);
    let mut t = correcting(&store);
    pick_over(&mut t, "ohim", "ph", "phim");
    pick_over(&mut t, "ohim", "ph", "phim");
    store.forget().unwrap();
    assert!(t.take_back_pick().is_some());
    typed(&mut t, "im ");
    type_over(&mut t, "ohim", "phim");
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}

#[test]
fn a_pick_taken_back_leaves_what_another_field_learned() {
    let dir = TempDir::new("corrected-taken-back-other-field");
    let store = learning(&dir);
    let mut a = correcting(&store);
    let mut b = correcting(&store);
    pick_over(&mut a, "ohim", "ph", "phim");
    type_over(&mut b, "ohim", "phims");
    type_over(&mut b, "ohim", "phims");
    assert!(a.take_back_pick().is_some());
    assert_eq!(typed(&mut b, "ohim "), "phím ");
}

#[test]
fn a_pick_taken_back_after_a_forget_brings_no_count_back() {
    let dir = TempDir::new("corrected-cleared-taken-back-after-forget");
    let store = learning(&dir);
    let mut t = correcting(&store);
    type_over(&mut t, "ohim", "phim");
    pick_over(&mut t, "ohim", "ph", "phần");
    store.forget().unwrap();
    assert!(t.take_back_pick().is_some());
    typed(&mut t, "im ");
    type_over(&mut t, "ohim", "phim");
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}

#[test]
fn an_unknown_charset_name_types_unicode_and_keeps_corrections() {
    // An alias the engine reads, as well as a name it does not.
    for name in ["nonsense", "TCVN3", "unicode"] {
        unknown_charset_keeps_corrections(name);
    }
}

fn unknown_charset_keeps_corrections(name: &str) {
    let dir = TempDir::new("corrected-unknown-charset");
    let store = learning(&dir);
    let mut t = Typing::new(
        &Settings {
            output_charset: name.to_string(),
            ..Settings::default()
        },
        &Lists::new(super::ENGLISH, super::KEEP),
    );
    t.set_guessing(marking());
    t.set_store(Some(&store));
    t.set_suggesting(true);
    t.set_correcting(true);
    type_over(&mut t, "ohim", "phims");
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "phím ", "{name}");
}

#[test]
fn a_settings_page_lists_corrections_and_stops_one_while_learning_is_frozen() {
    let dir = TempDir::new("manage-corrections");
    let store = learning(&dir);
    let mut t = correcting(&store);
    for _ in 0..2 {
        type_over(&mut t, "ohim", "phims");
    }
    assert_eq!(
        store.corrections(),
        [("ohim".to_string(), "phím".to_string())]
    );
    store.set_learning_mode(LearningMode::Frozen);
    store.drop_correction("ohim").unwrap();
    assert!(store.corrections().is_empty());
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
}
