// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Two stores on one file stand for two apps, as every app on Windows opens its own.

use super::corrections::{correcting, learning, type_over};
use super::store::{TempDir, field, guessing, learned_ban, open, teach_ban, type_key};
use super::*;

/// The marks the personal dictionary alone gives `chat` after `tôi`, learned or not.
fn learned_chat(store: &Store) -> String {
    let personal = (store.0.dictionary.lock().unwrap()).snapshot();
    personal.restore(&["toi", "chat", "banh", "mi"], timsen::ToneStyle::New)[1].clone()
}

/// Types `chắt` after `tôi` often enough to outweigh the table.
fn teach_chat(store: &Store) {
    for _ in 0..3 {
        let text = field(&mut guessing(store), "toi chawts banhs mif. ");
        assert_eq!(text, "toi chắt bánh mì. ");
    }
}

/// Types `keys` and puts Đoán dấu's change to its last word back.
fn put_back(store: &Store, keys: &str) {
    let mut t = guessing(store);
    let mut text = String::new();
    for c in keys.chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    let shown = t.undo_fix().expect("a change to put back");
    text.truncate(text.len() - shown.len());
    type_key(&mut t, &mut text, key_of(' '));
}

fn kept_after(dir: &TempDir, times: u8) -> Store {
    let store = learning(dir);
    store.set_kept_after(times);
    store
}

#[test]
fn two_apps_keep_the_words_each_learned() {
    let dir = TempDir::new("shared-words");
    let (a, b) = (learning(&dir), learning(&dir));
    teach_ban(&a);
    teach_chat(&b);
    a.save_and_wait().unwrap();
    b.save_and_wait().unwrap();
    let c = open(&dir.learned());
    assert_eq!(learned_ban(&c), "bàn", "what the app saving first learned");
    assert_eq!(learned_chat(&c), "chắt");
    assert_eq!(learned_ban(&b), "bàn", "the app saving last takes it in");
}

#[test]
fn two_apps_keep_the_corrections_each_learned() {
    let dir = TempDir::new("shared-corrections");
    let (a, b) = (learning(&dir), learning(&dir));
    let (mut ta, mut tb) = (correcting(&a), correcting(&b));
    for _ in 0..2 {
        type_over(&mut ta, "ohim", "phims");
        type_over(&mut tb, "cvais", "cais");
    }
    a.save_and_wait().unwrap();
    b.save_and_wait().unwrap();
    let c = learning(&dir);
    assert_eq!(typed(&mut correcting(&c), "ohim "), "phím ");
    assert_eq!(typed(&mut correcting(&c), "cvais "), "cái ");
}

#[test]
fn counts_toward_a_correction_add_up_across_apps() {
    let dir = TempDir::new("shared-typed-over");
    let (a, b) = (learning(&dir), learning(&dir));
    type_over(&mut correcting(&a), "ohim", "phims");
    type_over(&mut correcting(&b), "ohim", "phims");
    a.save_and_wait().unwrap();
    b.save_and_wait().unwrap();
    assert_eq!(typed(&mut correcting(&b), "ohim "), "phím ");
    let c = learning(&dir);
    assert_eq!(typed(&mut correcting(&c), "ohim "), "phím ");
}

#[test]
fn two_apps_keep_the_words_each_put_back() {
    let dir = TempDir::new("shared-kept");
    let (a, b) = (kept_after(&dir, 1), kept_after(&dir, 1));
    put_back(&a, "toi chat ");
    put_back(&b, "toi di ");
    a.save_and_wait().unwrap();
    b.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned().with_file_name("learned.kept")).unwrap();
    let words: Vec<_> = kept.lines().skip(1).collect();
    assert_eq!(words, ["chat", "di"]);
}

#[test]
fn take_backs_in_two_apps_add_up() {
    let dir = TempDir::new("shared-put-back");
    let (a, b) = (kept_after(&dir, 2), kept_after(&dir, 2));
    put_back(&a, "toi chat ");
    put_back(&b, "toi chat ");
    a.save_and_wait().unwrap();
    b.save_and_wait().unwrap();
    assert_eq!(field(&mut guessing(&b), "toi chat "), "toi chat ");
    let c = kept_after(&dir, 2);
    assert_eq!(field(&mut guessing(&c), "toi chat "), "toi chat ");
}

#[test]
fn a_take_back_count_outlives_the_program() {
    let dir = TempDir::new("put-back-restart");
    {
        let a = kept_after(&dir, 2);
        put_back(&a, "toi chat ");
        a.save_and_wait().unwrap();
    }
    let b = kept_after(&dir, 2);
    put_back(&b, "toi chat ");
    assert_eq!(field(&mut guessing(&b), "toi chat "), "toi chat ");
}

#[test]
fn a_forgotten_take_back_count_starts_again() {
    let dir = TempDir::new("put-back-forget");
    let a = kept_after(&dir, 2);
    put_back(&a, "toi chat ");
    a.save_and_wait().unwrap();
    a.forget().unwrap();
    put_back(&a, "toi chat ");
    assert_eq!(field(&mut guessing(&a), "toi chat "), "toi chất ");
}

#[test]
fn a_forget_in_one_app_is_not_undone_by_another() {
    let dir = TempDir::new("shared-forget");
    let (a, b) = (learning(&dir), kept_after(&dir, 1));
    teach_ban(&b);
    put_back(&b, "toi chat ");
    b.save_and_wait().unwrap();
    // Learned before the forget and not saved by then: gone with the rest.
    teach_chat(&b);
    a.forget().unwrap();
    b.save_and_wait().unwrap();
    let c = learning(&dir);
    assert_ne!(learned_ban(&c), "bàn");
    assert_ne!(learned_chat(&c), "chắt");
    assert_eq!(field(&mut guessing(&c), "toi chat "), "toi chất ");
    assert_ne!(learned_ban(&b), "bàn", "the other app forgets too");
    assert_ne!(learned_chat(&b), "chắt");
    assert_eq!(field(&mut guessing(&b), "toi chat "), "toi chất ");
}

#[test]
fn an_app_with_nothing_to_save_still_forgets() {
    let dir = TempDir::new("shared-forget-idle");
    let (a, b) = (learning(&dir), learning(&dir));
    teach_ban(&b);
    b.save_and_wait().unwrap();
    a.forget().unwrap();
    assert!(!b.0.save(true), "nothing to save");
    assert_ne!(learned_ban(&b), "bàn");
}

#[test]
fn what_is_learned_after_a_forget_elsewhere_is_kept() {
    let dir = TempDir::new("shared-after-forget");
    let (a, b) = (learning(&dir), learning(&dir));
    a.forget().unwrap();
    // What is learned before the forget shows is dropped with the rest.
    b.reload().unwrap();
    teach_ban(&b);
    b.save_and_wait().unwrap();
    teach_chat(&b);
    b.save_and_wait().unwrap();
    let c = open(&dir.learned());
    assert_eq!(
        (learned_ban(&c), learned_chat(&c)),
        ("bàn".into(), "chắt".into())
    );
}

#[test]
fn a_reload_takes_in_what_another_app_saved() {
    let dir = TempDir::new("shared-reload");
    let (a, b) = (learning(&dir), learning(&dir));
    teach_ban(&a);
    a.save_and_wait().unwrap();
    b.reload().unwrap();
    assert_eq!(learned_ban(&b), "bàn");
}

#[test]
fn a_reload_after_a_forget_elsewhere_drops_what_was_learned() {
    let dir = TempDir::new("shared-reload-forget");
    let (a, b) = (learning(&dir), learning(&dir));
    teach_ban(&b);
    b.save_and_wait().unwrap();
    teach_chat(&b);
    a.forget().unwrap();
    b.reload().unwrap();
    assert_ne!(learned_ban(&b), "bàn");
    assert_ne!(learned_chat(&b), "chắt");
    b.save_and_wait().unwrap();
    assert_ne!(learned_chat(&open(&dir.learned())), "chắt");
}

#[test]
fn recency_is_written_unless_turned_off() {
    for on in [true, false] {
        let dir = TempDir::new(&format!("recency-{on}"));
        let store = learning(&dir);
        if !on {
            store.set_saving_recency(false);
        }
        teach_ban(&store);
        store.save_and_wait().unwrap();
        assert!(dir.learned().exists());
        assert_eq!(dir.learned().with_file_name("learned.recent").exists(), on);
    }
}

#[test]
fn a_count_saved_after_a_forget_outlives_the_app_that_forgot() {
    let dir = TempDir::new("shared-count-after-forget");
    let a = kept_after(&dir, 2);
    put_back(&a, "toi chat ");
    a.save_and_wait().unwrap();
    a.forget().unwrap();
    let b = kept_after(&dir, 2);
    put_back(&b, "toi chat ");
    b.save_and_wait().unwrap();
    teach_ban(&a);
    a.save_and_wait().unwrap();
    let c = kept_after(&dir, 2);
    put_back(&c, "toi chat ");
    assert_eq!(field(&mut guessing(&c), "toi chat "), "toi chat ");
}

#[test]
fn forgetting_the_files_reaches_an_open_store() {
    let dir = TempDir::new("shared-forget-files");
    let a = kept_after(&dir, 2);
    teach_ban(&a);
    put_back(&a, "toi chat ");
    a.save_and_wait().unwrap();
    teach_chat(&a);
    Store::forget_files(dir.learned()).unwrap();
    assert!(!dir.learned().with_file_name("learned.put-back").exists());
    a.save_and_wait().unwrap();
    assert_ne!(learned_ban(&a), "bàn");
    assert_ne!(learned_chat(&a), "chắt", "learned since the save: gone too");
    put_back(&a, "toi chat ");
    assert_eq!(field(&mut guessing(&a), "toi chat "), "toi chất ");
}

#[test]
fn a_word_kept_by_two_apps_is_learned_as_typed() {
    let dir = TempDir::new("shared-kept-learned");
    let (a, b) = (kept_after(&dir, 2), kept_after(&dir, 2));
    put_back(&a, "toi chat ");
    put_back(&b, "toi chat ");
    a.save_and_wait().unwrap();
    b.save_and_wait().unwrap();
    let c = kept_after(&dir, 2);
    let mut saved = Vec::new();
    c.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
    let saved = String::from_utf8(saved).unwrap();
    assert!(saved.lines().any(|l| l.ends_with("\tchat")), "{saved}");
}

/// A store in `dir` that applies what was learned and learns nothing; two put-backs keep a word.
fn frozen(dir: &TempDir) -> Store {
    let store = kept_after(dir, 2);
    store.set_learning_mode(LearningMode::Frozen);
    store
}

#[test]
fn an_app_frozen_and_learning_by_turns_leaves_counts_another_saved() {
    let dir = TempDir::new("shared-frozen-counts");
    let b = kept_after(&dir, 2);
    put_back(&b, "toi chat ");
    type_over(&mut correcting(&b), "ohim", "phims");
    b.save_and_wait().unwrap();
    let a = frozen(&dir);
    for _ in 0..2 {
        a.set_learning_mode(LearningMode::Learn);
        teach_ban(&a);
        a.set_learning_mode(LearningMode::Frozen);
        a.reload().unwrap();
        a.save_and_wait().unwrap();
    }
    let c = kept_after(&dir, 2);
    put_back(&c, "toi chat ");
    assert_eq!(
        field(&mut guessing(&c), "toi chat "),
        "toi chat ",
        "put back"
    );
    let mut t = correcting(&c);
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "phím ", "typed over");
    assert_eq!(learned_ban(&c), "bàn", "what the frozen app learned");
}

#[test]
fn a_frozen_app_applies_what_another_app_learned() {
    let dir = TempDir::new("shared-frozen-applies");
    let a = frozen(&dir);
    let b = kept_after(&dir, 1);
    put_back(&b, "toi chat ");
    let mut t = correcting(&b);
    for _ in 0..2 {
        type_over(&mut t, "ohim", "phims");
    }
    teach_ban(&b);
    b.save_and_wait().unwrap();
    a.reload().unwrap();
    assert_eq!(field(&mut guessing(&a), "toi chat "), "toi chat ", "kept");
    assert_eq!(typed(&mut correcting(&a), "ohim "), "phím ", "corrected");
    assert_eq!(learned_ban(&a), "bàn", "learned word");
}

#[test]
fn a_frozen_app_saves_nothing_of_its_own() {
    let dir = TempDir::new("shared-frozen-saves-nothing");
    let a = frozen(&dir);
    a.set_kept_after(1);
    teach_ban(&a);
    put_back(&a, "toi di ");
    let mut t = correcting(&a);
    for _ in 0..2 {
        type_over(&mut t, "cvais", "cais");
    }
    assert!(!a.0.save(true), "nothing to save");
    a.save_and_wait().unwrap();
    let c = kept_after(&dir, 1);
    assert_ne!(learned_ban(&c), "bàn");
    assert_eq!(field(&mut guessing(&c), "toi di "), "toi đi ");
    assert_eq!(typed(&mut correcting(&c), "cvais "), "cvais ");
}

#[test]
fn a_correction_taken_back_while_frozen_stays() {
    let dir = TempDir::new("shared-frozen-taken-back");
    let a = learning(&dir);
    let mut t = correcting(&a);
    for _ in 0..2 {
        type_over(&mut t, "ohim", "phims");
    }
    a.save_and_wait().unwrap();
    a.set_learning_mode(LearningMode::Frozen);
    let mut t = correcting(&a);
    assert_eq!(typed(&mut t, "ohim "), "phím ");
    assert_eq!(t.take_back_word().as_deref(), Some("phím "));
    typed(&mut t, " ");
    assert!(!a.0.save(true), "nothing to save");
    assert_eq!(typed(&mut correcting(&a), "ohim "), "phím ");
}

#[test]
fn a_word_kept_by_joining_while_frozen_is_learned_as_typed() {
    let dir = TempDir::new("shared-frozen-kept-learned");
    let (a, b) = (kept_after(&dir, 2), kept_after(&dir, 2));
    put_back(&a, "toi chat ");
    put_back(&b, "toi chat ");
    b.save_and_wait().unwrap();
    a.set_learning_mode(LearningMode::Frozen);
    a.reload().unwrap();
    a.save_and_wait().unwrap();
    let c = kept_after(&dir, 2);
    let mut saved = Vec::new();
    c.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
    let saved = String::from_utf8(saved).unwrap();
    assert!(saved.lines().any(|l| l.ends_with("\tchat")), "{saved}");
}

#[test]
fn a_sentence_open_across_frozen_learns_nothing() {
    let dir = TempDir::new("shared-frozen-open-run");
    let a = learning(&dir);
    let mut t = guessing(&a);
    field(&mut t, "toi bafn ");
    a.set_learning_mode(LearningMode::Frozen);
    a.set_learning_mode(LearningMode::Learn);
    field(&mut t, "banhs mif. ");
    assert!(a.0.dictionary.lock().unwrap().is_empty());
}
