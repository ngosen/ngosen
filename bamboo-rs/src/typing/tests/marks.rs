// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, learned_ban, marking, open};
use super::*;

fn fixing_only() -> Guessing {
    Guessing {
        adds_marks: false,
        ..marking()
    }
}

fn with(store: &Store, guessing: Guessing) -> Typing {
    let mut t = telex();
    t.set_guessing(guessing);
    t.set_store(Some(store));
    t
}

/// What a new field shows after `keys`.
fn typed_with(store: &Store, guessing: Guessing, keys: &str) -> String {
    field(&mut with(store, guessing), keys)
}

#[test]
fn without_added_marks_a_slip_is_fixed_as_typed() {
    let dir = TempDir::new("marks-off-fix");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, fixing_only(), "xem phmi "), "xem phim ");
    assert_eq!(
        typed_with(&store, fixing_only(), "tooi gox phmi "),
        "tôi gõ phim "
    );
    // A mark the keys typed stays with the fix.
    assert_eq!(
        typed_with(&store, fixing_only(), "tooi gox phmis "),
        "tôi gõ phím "
    );
}

#[test]
fn without_added_marks_words_stay_as_typed() {
    let dir = TempDir::new("marks-off-plain");
    let store = open(&dir.learned());
    assert_eq!(
        typed_with(&store, fixing_only(), "toi di hoc "),
        "toi di hoc "
    );
}

#[test]
fn with_added_marks_words_get_them() {
    let dir = TempDir::new("marks-on");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, marking(), "toi di hoc "), "toi đi học ");
    assert_eq!(
        typed_with(&store, marking(), "tooi gox phmi "),
        "tôi gõ phím "
    );
}

#[test]
fn adding_marks_can_be_turned_on_and_off_in_a_field() {
    let dir = TempDir::new("marks-switch");
    let store = open(&dir.learned());
    let mut t = with(&store, fixing_only());
    for (guessing, want) in [
        (marking(), "toi đi học "),
        (fixing_only(), "toi di hoc "),
        (marking(), "toi đi học "),
    ] {
        t.set_guessing(guessing);
        t.reset();
        assert_eq!(field(&mut t, "toi di hoc "), want);
    }
}

#[test]
fn by_default_slips_are_fixed_and_no_marks_added_as_on_linux() {
    let dir = TempDir::new("marks-default");
    let store = open(&dir.learned());
    let plain = || {
        let mut t = telex();
        t.set_store(Some(&store));
        t
    };
    assert_eq!(field(&mut plain(), "toi di hoc "), "toi di hoc ");
    assert_eq!(field(&mut plain(), "tooi gox phmi "), "tôi gõ phim ");
}

#[test]
fn without_added_marks_words_typed_with_marks_are_still_learned() {
    let dir = TempDir::new("marks-off-learn");
    let store = open(&dir.learned());
    store.set_learning(true);
    assert_ne!(learned_ban(&store), "bàn");
    for _ in 0..3 {
        let text = typed_with(&store, fixing_only(), "toi bafn banhs mif. ");
        assert_eq!(text, "toi bàn bánh mì. ");
    }
    assert_eq!(learned_ban(&store), "bàn");
}

#[test]
fn rank_keys_without_added_marks_scores_space_as_a_kept_word() {
    let dir = TempDir::new("marks-off-rank");
    let store = open(&dir.learned());
    let score = |guessing: Guessing| {
        let mut t = with(&store, guessing);
        field(&mut t, "toi co");
        t.rank_keys(&[Key::Char(' '), Key::Char('n')], true)
    };
    // `co` gets no marks, so Space is as sure as where no word changes.
    let kept = Guessing {
        changes_nothing: true,
        ..fixing_only()
    };
    let off = score(fixing_only());
    assert_eq!(off, score(kept));
    assert!(off[0] > 0.0, "{off:?}");
}
