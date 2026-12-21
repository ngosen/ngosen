//! Words typed by hand without marks that the table lacks or barely knows, learned once the user
//! leaves them alone twice, for a keyboard that adds them to what a swipe can give.

use super::store::{TempDir, field, open, type_key};
use super::*;

fn counting(store: &Store) -> Typing {
    let mut t = telex();
    t.set_store(Some(store));
    t
}

fn typed(store: &Store) -> Vec<String> {
    store.typed_words().into_iter().map(|(w, _)| w).collect()
}

#[test]
fn a_word_the_table_lacks_is_learned_after_two_sentences() {
    let dir = TempDir::new("hand-lacks");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    field(&mut t, "tooi dungf vscode nhes. ");
    assert!(typed(&store).is_empty());
    field(&mut t, "tooi dungf vscode nhes. ");
    field(&mut t, "xong. ");
    assert_eq!(typed(&store), ["vscode"]);
}

#[test]
fn a_word_the_table_barely_knows_is_listed_too() {
    let dir = TempDir::new("hand-rare");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    assert!(t.word_counts(&["phuongnam"])[0] > 0.0, "the table holds it");
    for _ in 0..2 {
        field(&mut t, "ddi awn quans phuongnam nhes. ");
    }
    field(&mut t, "xong. ");
    assert_eq!(typed(&store), ["phuongnam"]);
    // A word the table knows well is left to the table.
    for _ in 0..3 {
        field(&mut t, "tooi dungf google nhes. ");
    }
    assert_eq!(typed(&store), ["phuongnam"]);
}

#[test]
fn the_last_word_of_a_sent_message_counts() {
    let dir = TempDir::new("hand-sent");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    for _ in 0..2 {
        let mut text = field(&mut t, "tooi dungf vscode");
        t.commit_word();
        text += &t.take_commit();
        assert_eq!(text, "tôi dùng vscode");
        t.message_sent();
    }
    assert_eq!(typed(&store), ["vscode"]);
}

#[test]
fn a_reset_does_not_count_the_last_word() {
    let dir = TempDir::new("hand-reset");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    for _ in 0..3 {
        field(&mut t, "tooi dungf vscode");
        t.commit_word();
        t.take_commit();
        // Backspace may still take the word back after a reset.
        t.reset();
    }
    assert!(typed(&store).is_empty());
}

#[test]
fn nothing_is_counted_where_learning_is_off() {
    let dir = TempDir::new("hand-off");
    let store = open(&dir.learned());
    store.set_learning(false);
    let mut t = counting(&store);
    for _ in 0..3 {
        field(&mut t, "tooi dungf vscode nhes. ");
    }
    assert!(typed(&store).is_empty());
}

#[test]
fn the_generation_moves_when_the_list_changes() {
    let dir = TempDir::new("hand-generation");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    let empty = store.typed_words_generation();
    field(&mut t, "tooi dungf vscode nhes. ");
    assert_eq!(
        store.typed_words_generation(),
        empty,
        "counted once, not learned"
    );
    field(&mut t, "tooi dungf vscode nhes. ");
    field(&mut t, "xong. ");
    let learned = store.typed_words_generation();
    assert_ne!(learned, empty);
    assert_eq!(store.forget_word("vscode"), Ok(true));
    assert_eq!(store.typed_words_generation(), empty);
}

#[test]
fn backspace_in_the_emptied_field_keeps_a_sent_word_counted() {
    let dir = TempDir::new("hand-sent-backspace");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    for _ in 0..2 {
        field(&mut t, "tooi dungf vscode");
        t.commit_word();
        t.take_commit();
        t.message_sent();
        // The field is empty after sending: Backspace erases nothing.
        type_key(&mut t, &mut String::new(), Key::Backspace);
    }
    assert_eq!(typed(&store), ["vscode"]);
}

#[test]
fn consonant_only_names_count_too() {
    let dir = TempDir::new("hand-consonants");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    for _ in 0..2 {
        field(&mut t, "tooi dungf gpt nhes. ");
    }
    field(&mut t, "xong. ");
    assert_eq!(typed(&store), ["gpt"]);
}

#[test]
fn a_rare_word_once_learned_counts_each_time() {
    let dir = TempDir::new("hand-rare-again");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    for _ in 0..3 {
        field(&mut t, "ddi awn quans phuongnam nhes. ");
    }
    field(&mut t, "xong. ");
    assert_eq!(store.typed_words(), [("phuongnam".to_string(), 2)]);
}

#[test]
fn a_frozen_field_between_two_sightings_keeps_the_first() {
    let dir = TempDir::new("hand-frozen-between");
    let store = open(&dir.learned());
    let mut t = counting(&store);
    for _ in 0..2 {
        store.set_learning_mode(LearningMode::Learn);
        t.reset();
        field(&mut t, "ddi awn quans phuongnam nhes ");
        t.reset();
        store.set_learning_mode(LearningMode::Frozen);
        t.reset();
    }
    store.set_learning_mode(LearningMode::Learn);
    field(&mut t, "xong ");
    t.reset();
    assert_eq!(typed(&store), ["phuongnam"]);
}

#[test]
fn a_field_that_counts_nothing_between_two_sightings_keeps_the_first() {
    let dir = TempDir::new("hand-uncounted-between");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    for _ in 0..2 {
        t.set_counting_plain_words(true);
        field(&mut t, "ddi awn quans phuongnam nhes ");
        t.reset();
        t.set_counting_plain_words(false);
        field(&mut t, "example ");
        t.reset();
    }
    t.set_counting_plain_words(true);
    field(&mut t, "xong ");
    t.reset();
    assert_eq!(typed(&store), ["phuongnam"]);
}

#[test]
fn turning_learning_off_after_a_frozen_field_forgets_the_sightings() {
    let dir = TempDir::new("hand-frozen-off");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = counting(&store);
    field(&mut t, "ddi awn quans phuongnam nhes ");
    t.reset();
    store.set_learning_mode(LearningMode::Frozen);
    store.set_learning_mode(LearningMode::Off);
    store.set_learning_mode(LearningMode::Learn);
    field(&mut t, "ddi awn quans phuongnam nhes ");
    field(&mut t, "xong ");
    t.reset();
    assert!(typed(&store).is_empty());
}

#[test]
fn a_frozen_field_counts_no_sighting_of_its_own() {
    let dir = TempDir::new("hand-frozen-counts");
    let store = open(&dir.learned());
    store.set_learning_mode(LearningMode::Frozen);
    let mut t = counting(&store);
    for _ in 0..2 {
        field(&mut t, "ddi awn quans phuongnam nhes ");
    }
    t.reset();
    store.set_learning_mode(LearningMode::Learn);
    field(&mut t, "ddi awn quans phuongnam nhes ");
    field(&mut t, "xong ");
    t.reset();
    assert!(typed(&store).is_empty());
}
