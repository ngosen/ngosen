// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, learned_ban, marking, open, pick_into, type_key};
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
fn by_default_slips_are_fixed_and_no_marks_added() {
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

#[test]
fn the_word_before_asks_for_the_syllable_of_a_borrowed_word() {
    let dir = TempDir::new("marks-borrowed");
    let store = open(&dir.learned());
    let nothing = Guessing {
        changes_nothing: true,
        ..Guessing::default()
    };
    for (keys, text) in [
        ("thowr honor heenr ", "thở hổn hển "),
        ("mua honor ", "mua honor "),
        ("banhs testt⌫ ", "bánh tét "),
        ("honor heenr ", "honor hển "),
    ] {
        assert_eq!(typed_with(&store, nothing, keys), text, "{keys}");
    }
}

#[test]
fn an_english_word_among_english_keeps_no_marks() {
    let dir = TempDir::new("marks-english");
    let store = open(&dir.learned());
    for keys in [
        "hear it ",
        "i don t want to hear it peter ",
        "that ain t yours ",
    ] {
        assert_eq!(typed_with(&store, marking(), keys), keys);
    }
}

#[test]
fn a_vietnamese_word_that_spells_an_english_one_still_gets_marks() {
    let dir = TempDir::new("marks-english-vietnamese");
    let store = open(&dir.learned());
    assert_eq!(
        typed_with(&store, marking(), "toi it khi di "),
        "toi ít khi đi "
    );
    // No chain: a word kept as typed does not keep the next one plain.
    assert_eq!(
        typed_with(&store, marking(), "chung ta tap hop tat ca o day "),
        "chung ta tập hợp tất cả ở đây "
    );
    // Marks typed elsewhere: many leave a few words' marks to the keyboard.
    assert_eq!(
        typed_with(&store, marking(), "mootj nguowfi rat toots "),
        "một người rất tốt "
    );
}

fn offering_marks(store: &Store, guessing: Guessing) -> Typing {
    let mut t = with(store, guessing);
    t.set_suggesting(true);
    t.set_offering_marks(true);
    t
}

/// The box after `keys` in a new field.
fn offered(mut t: Typing, keys: &str) -> Vec<String> {
    field(&mut t, keys);
    t.suggestions()
}

fn holds(words: &[String], word: &str) -> bool {
    words.iter().any(|w| w == word)
}

#[test]
fn a_plain_word_within_a_run_is_offered_with_marks_when_set() {
    let dir = TempDir::new("offer-marks");
    let store = open(&dir.learned());
    for keys in ["tooi khoong biet", "toi khong biet"] {
        let mut off = with(&store, fixing_only());
        off.set_suggesting(true);
        assert!(!holds(&offered(off, keys), "biết"), "{keys}");
        let words = offered(offering_marks(&store, fixing_only()), keys);
        assert_eq!(words.first().map(String::as_str), Some("biết"), "{words:?}");
    }
    let nothing = Guessing {
        changes_nothing: true,
        ..marking()
    };
    let words = offered(offering_marks(&store, nothing), "toi khong biet");
    assert!(holds(&words, "biết"), "{words:?}");
}

#[test]
fn offered_marks_follow_the_words_before() {
    let dir = TempDir::new("offer-marks-context");
    let store = open(&dir.learned());
    for (keys, word) in [("ddi hoc", "học"), ("uoongs nuoc", "nước")] {
        let words = offered(offering_marks(&store, fixing_only()), keys);
        assert_eq!(words.first().map(String::as_str), Some(word), "{words:?}");
    }
    let best = |keys: &str| {
        let words = offered(offering_marks(&store, fixing_only()), keys);
        let whole = |w: &&String| crate::text::without_diacritics(w) == "ban";
        words.iter().find(whole).cloned()
    };
    assert_ne!(best("casi ban"), best("casc ban"));
}

#[test]
fn letters_that_mostly_begin_a_longer_word_keep_it_first_within_a_run() {
    let dir = TempDir::new("offer-marks-row");
    let store = open(&dir.learned());
    let keys = "hoom nay tooi ha";
    let mut off = with(&store, fixing_only());
    off.set_suggesting(true);
    let longer = offered(off, keys);
    let words = offered(offering_marks(&store, fixing_only()), keys);
    let at = words
        .iter()
        .position(|w| crate::text::without_diacritics(w) == "ha");
    assert_eq!(at, Some(6 - 1), "{words:?}");
    assert_eq!(words[..6 - 1], longer[..6 - 1]);
}

#[test]
fn words_that_get_marks_are_not_offered_them() {
    let dir = TempDir::new("offer-marks-adding");
    let store = open(&dir.learned());
    let mut off = with(&store, marking());
    off.set_suggesting(true);
    let keys = "tooi khoong biet";
    assert_eq!(
        offered(offering_marks(&store, marking()), keys),
        offered(off, keys)
    );
}

#[test]
fn marks_are_not_offered_in_a_private_field_or_over_a_macro() {
    let dir = TempDir::new("offer-marks-private");
    let store = open(&dir.learned());
    let mut private = offering_marks(&store, fixing_only());
    private.set_private();
    assert!(offered(private, "tooi khoong biet").is_empty());
    let mut t = offering_marks(&store, fixing_only());
    t.set_macros(Some(&Macros::new([("biet", "biet thu")], true)));
    let mut text = field(&mut t, "tooi khoong biet");
    assert!(!holds(&t.suggestions(), "biết"));
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(text, "tôi không biet thu ");
}

#[test]
fn backspace_after_picking_offered_marks_brings_back_the_letters_typed() {
    let dir = TempDir::new("offer-marks-back");
    let store = open(&dir.learned());
    let mut t = offering_marks(&store, fixing_only());
    let mut text = field(&mut t, "tooi khoong biet");
    pick_into(&mut t, &mut text, "biết");
    assert_eq!(text, "tôi không biết ");
    assert_eq!(t.take_back_pick().as_deref(), Some("biết "));
    assert_eq!(t.preedit(), "biet");
    assert!(holds(&t.suggestions(), "biết"));
}

#[test]
fn a_plain_word_picked_is_not_read_with_marks_for_the_next() {
    let dir = TempDir::new("offer-marks-picked");
    let store = open(&dir.learned());
    let mut t = offering_marks(&store, fixing_only());
    let mut text = field(&mut t, "tooi co");
    pick_into(&mut t, &mut text, "con");
    assert_eq!(field(&mut t, "dieu"), "");
    assert_eq!(t.suggestions().first().map(String::as_str), Some("diều"));
}

#[test]
fn after_a_forget_a_word_is_offered_marks_as_a_first_one() {
    let dir = TempDir::new("offer-marks-forget");
    let store = open(&dir.learned());
    let first = offered(offering_marks(&store, fixing_only()), "ha");
    let mut t = offering_marks(&store, fixing_only());
    field(&mut t, "hoom nay tooi ha");
    store.forget().unwrap();
    assert_eq!(t.suggestions(), first);
}
