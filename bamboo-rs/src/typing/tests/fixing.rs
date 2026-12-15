// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, marking, open, type_key};
use super::*;

fn at(fixing: Fixing) -> Guessing {
    Guessing {
        fixing,
        ..Guessing::default()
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
fn fixing_off_leaves_a_slip_as_typed() {
    let dir = TempDir::new("fixing-off");
    let store = open(&dir.learned());
    assert_eq!(
        typed_with(&store, at(Fixing::Off), "xem phmi "),
        "xem phmi "
    );
}

#[test]
fn cautious_fixes_a_clear_slip_and_is_the_default() {
    let dir = TempDir::new("fixing-cautious");
    let store = open(&dir.learned());
    assert_eq!(Guessing::default().fixing, Fixing::Cautious);
    let fixed = typed_with(&store, at(Fixing::Cautious), "xem phmi ");
    assert_eq!(fixed, "xem phim ");
}

#[test]
fn bolder_levels_fix_what_cautious_leaves() {
    let dir = TempDir::new("fixing-bolder");
    let store = open(&dir.learned());
    for (keys, cautious, medium, strong) in [
        ("xem lma ", "xem lma ", "xem lam ", "xem lam "),
        ("xem nhahn ", "xem nhahn ", "xem nhahn ", "xem nhanh "),
    ] {
        for (fixing, want) in [
            (Fixing::Cautious, cautious),
            (Fixing::Medium, medium),
            (Fixing::Strong, strong),
        ] {
            assert_eq!(typed_with(&store, at(fixing), keys), want, "{fixing:?}");
        }
    }
}

#[test]
fn fixing_off_still_adds_marks_when_asked() {
    let dir = TempDir::new("fixing-off-marks");
    let store = open(&dir.learned());
    let guessing = Guessing {
        fixing: Fixing::Off,
        ..marking()
    };
    assert_eq!(typed_with(&store, guessing, "toi di hoc "), "toi đi học ");
    assert_eq!(typed_with(&store, guessing, "xem phmi "), "xem phmi ");
}

#[test]
fn a_new_level_applies_after_a_full_stop() {
    let dir = TempDir::new("fixing-switch");
    let store = open(&dir.learned());
    for (from, to, first, second) in [
        (Fixing::Cautious, Fixing::Off, "xem phim", "xem phmi "),
        (Fixing::Off, Fixing::Cautious, "xem phmi", "xem phim "),
    ] {
        let mut t = with(&store, at(from));
        let mut text = field(&mut t, "xem ");
        t.set_guessing(at(to));
        type_on(&mut t, &mut text, "phmi. xem phmi ");
        assert_eq!(text, format!("{first}. {second}"), "{from:?} to {to:?}");
    }
}

#[test]
fn added_marks_switch_at_once_in_a_sentence() {
    let dir = TempDir::new("fixing-marks-switch");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "toi ");
    t.set_guessing(marking());
    type_on(&mut t, &mut text, "di hoc ");
    assert_eq!(text, "toi đi học ");
    // The last word may still change after its Space, and does so with the new setting.
    for (guessing, want) in [(Guessing::default(), "ta ban "), (marking(), "ta bản ")] {
        let mut t = with(&store, Guessing::default());
        let mut text = field(&mut t, "ta ban ");
        t.set_guessing(guessing);
        type_on(&mut t, &mut text, "⏎");
        assert_eq!(text, want);
    }
}

fn type_on(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        type_key(t, text, key_of(c));
    }
}

#[test]
fn a_letter_key_works_out_the_shown_word_twice() {
    use crate::engine::SHOWN_BY_RULES_RUNS;
    let dir = TempDir::new("fixing-shown-twice");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "em ");
    // Once before the key and once after it; the slip search types each slip the same way.
    for c in "localhost".chars() {
        SHOWN_BY_RULES_RUNS.with(|n| n.set(0));
        type_key(&mut t, &mut text, key_of(c));
        assert_eq!(SHOWN_BY_RULES_RUNS.with(|n| n.get()), 2, "key {c}");
    }
}

#[test]
fn space_searches_slips_once() {
    use crate::engine::WORDS_NEAR_RUNS;
    let dir = TempDir::new("fixing-search-once");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "em vscode");
    WORDS_NEAR_RUNS.with(|n| n.set(0));
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(WORDS_NEAR_RUNS.with(|n| n.get()), 1);
}

#[test]
fn space_types_no_row_slips_of_a_long_kept_word() {
    use crate::engine::SLIPS_TYPED;
    let dir = TempDir::new("fixing-long-kept");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "em offishnesses");
    SLIPS_TYPED.with(|n| n.set(0));
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(SLIPS_TYPED.with(|n| n.get()), 0);
}

#[test]
fn a_short_kept_word_is_still_fixed() {
    let dir = TempDir::new("fixing-short-kept");
    let store = open(&dir.learned());
    let fixed = typed_with(&store, Guessing::default(), "tooi ddang abos ");
    assert_eq!(fixed, "tôi đang báo ");
}

#[test]
fn a_touch_on_a_long_kept_word_is_still_weighed() {
    use crate::engine::SLIPS_TYPED;
    let dir = TempDir::new("fixing-long-kept-touch");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    for c in "offishnesses".chars() {
        let near: &[(char, f64)] = if c == 'n' { &[('m', 0.5)] } else { &[] };
        t.key_tapped(key_of(c), near);
    }
    SLIPS_TYPED.with(|n| n.set(0));
    t.engine.words_near("offishnesses");
    assert!(SLIPS_TYPED.with(|n| n.get()) >= 1);
}
