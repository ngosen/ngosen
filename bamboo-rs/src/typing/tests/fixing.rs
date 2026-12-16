// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, marking, open, type_key};
use super::*;
use std::time::Duration;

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

/// What Space gives after `keys`, and how many slips it typed, with `prepare` run between them.
fn space_after(keys: &str, guessing: Guessing, prepare: impl Fn(&mut Typing)) -> (String, usize) {
    use crate::engine::SLIPS_TYPED;
    let dir = TempDir::new("fixing-ahead");
    let store = open(&dir.learned());
    let mut t = with(&store, guessing);
    let mut text = field(&mut t, keys);
    prepare(&mut t);
    SLIPS_TYPED.with(|n| n.set(0));
    type_key(&mut t, &mut text, key_of(' '));
    (text, SLIPS_TYPED.with(|n| n.get()))
}

#[test]
fn space_after_a_search_ahead_types_no_slips() {
    let (plain, typed) = space_after("em localhost", Guessing::default(), |_| {});
    assert!(typed > 0);
    let (text, typed) = space_after("em localhost", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
    });
    assert_eq!((text, typed), (plain, 0));
}

#[test]
fn space_types_the_slips_a_search_ahead_left() {
    let (plain, all) = space_after("em localhost", Guessing::default(), |_| {});
    let (text, typed) = space_after("em localhost", Guessing::default(), |t| {
        assert!(!t.prepare_slips(Duration::ZERO));
    });
    assert_eq!((text, typed), (plain, all - 1));
}

#[test]
fn a_search_ahead_is_for_the_keys_it_saw() {
    let (plain, all) = space_after("em localhost", Guessing::default(), |_| {});
    let (text, typed) = space_after("em localhos", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
        t.key(key_of('t'));
    });
    assert_eq!((text, typed), (plain, all));
}

#[test]
fn a_search_ahead_is_for_the_settings_it_saw() {
    let marks = |t: &mut Typing| t.engine.set_fix_marks(true);
    let (plain, all) = space_after("em localhost", Guessing::default(), marks);
    let (text, typed) = space_after("em localhost", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
        marks(t);
    });
    assert_eq!((text, typed), (plain, all));
}

#[test]
fn no_search_ahead_where_nothing_is_fixed() {
    use crate::engine::SLIPS_TYPED;
    let dir = TempDir::new("fixing-ahead-off");
    let store = open(&dir.learned());
    let mut t = with(&store, at(Fixing::Off));
    field(&mut t, "em localhost");
    SLIPS_TYPED.with(|n| n.set(0));
    assert!(t.prepare_slips(Duration::from_secs(10)));
    assert_eq!(SLIPS_TYPED.with(|n| n.get()), 0);
}

#[test]
fn space_types_no_slips_where_nothing_is_fixed() {
    let guessing = Guessing {
        adds_marks: true,
        ..at(Fixing::Off)
    };
    for keys in ["em vscode", "em localhost"] {
        assert_eq!(space_after(keys, guessing, |_| {}).1, 0, "{keys}");
    }
}

#[test]
fn a_search_ahead_gives_the_fix_space_would() {
    let (plain, _) = space_after("xem phmi", Guessing::default(), |_| {});
    assert_ne!(plain, "xem phmi ");
    let (text, typed) = space_after("xem phmi", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
    });
    assert_eq!((text, typed), (plain, 0));
}

#[test]
fn a_search_ahead_is_for_the_touches_it_saw() {
    let retyped = |prepare: bool| {
        space_after("xem phm", Guessing::default(), |t| {
            t.key_tapped(key_of('i'), &[('o', 0.5)]);
            if prepare {
                assert!(t.prepare_slips(Duration::from_secs(10)));
            }
            t.key(Key::Backspace);
            t.key(key_of('i'));
        })
    };
    assert_eq!(retyped(true), retyped(false));
}

#[test]
fn a_search_ahead_covers_keys_that_start_no_word() {
    let (plain, typed) = space_after("em hmoong", Guessing::default(), |_| {});
    assert!(typed > 0);
    let (text, typed) = space_after("em hmoong", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
    });
    assert_eq!((text, typed), (plain, 0));
}
