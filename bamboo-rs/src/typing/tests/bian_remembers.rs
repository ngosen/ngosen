// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The words BiAn keeps as typed after a tap gave them back once.

use super::bian_as_typed::after;
use super::bian_swap::swap;
use super::bian_words::{shown, type_into};
use super::store::{TempDir, open};
use super::*;

fn learns(dir: &TempDir) -> Store {
    let store = open(&dir.learned());
    store.set_learning(true);
    store
}

fn typing(store: &Store, level: BianLevel) -> Typing {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_level: level,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &Lists::new("test", ""));
    t.set_store(Some(store));
    t
}

/// What the keys of `again` give in a new field once `first` was typed, `^` being a tap.
fn then(level: BianLevel, first: &str, again: &str) -> String {
    let dir = TempDir::new("bian-remembers");
    let store = learns(&dir);
    after(&mut typing(&store, level), first);
    after(&mut typing(&store, level), again)
}

#[test]
fn a_word_given_back_stays_as_typed_the_next_time() {
    for (first, again, want) in [
        ("", "uesugi ", "tré trơi "),
        ("uesugi^ nam ", "uesugi ", "uesugi "),
        ("uesugi^⏎", "uesugi ", "uesugi "),
        ("uesugi^, nam ", "Uesugi, ", "Uesugi, "),
        ("vvtjuesugi^ nam ", "vvtjuesugi ", "việt uesugi "),
        // The word goes on after the tap.
        ("ues^ugi nam ", "uesugi ", "uesugi "),
        // Put right after the tap.
        ("uesuti^<<gi nam ", "uesugi ", "uesugi "),
    ] {
        assert_eq!(then(BianLevel::Full, first, again), want, "{first:?}");
    }
}

#[test]
fn the_last_word_counts_when_the_field_closes() {
    let leaves: [fn(&mut Typing); 3] = [
        |t| t.reset(),
        |t| {
            t.commit_word();
            t.reset();
        },
        |t| {
            t.commit_word();
            t.message_sent();
        },
    ];
    for (at, leave) in leaves.into_iter().enumerate() {
        for first in ["uesugi^ ", "kkg uesugi^ ", "uesugi^"] {
            // A reset with the word open tells nothing of it.
            if at == 0 && first.ends_with('^') {
                continue;
            }
            let dir = TempDir::new("bian-remembers-last");
            let store = learns(&dir);
            let mut t = typing(&store, BianLevel::Full);
            after(&mut t, first);
            leave(&mut t);
            let mut t = typing(&store, BianLevel::Full);
            assert_eq!(after(&mut t, "uesugi "), "uesugi ", "{at} {first:?}");
        }
    }
}

#[test]
fn forgetting_covers_the_word_still_open() {
    for first in ["uesugi^", "uesugi^ ", "uesugi^^^"] {
        let dir = TempDir::new("bian-remembers-open");
        let store = learns(&dir);
        let mut t = typing(&store, BianLevel::Full);
        after(&mut t, first);
        store.forget().unwrap();
        after(&mut t, "s nam ");
        for keys in ["uesugi", "uesugis"] {
            assert!(!store.0.learning.keeps_bian_keys(keys), "{first:?} {keys}");
        }
    }
}

#[test]
fn a_word_taken_back_erased_or_still_open_is_not_remembered() {
    for first in [
        "uesugi^^ nam ",
        "uesugi^",
        "uesugi^<<<<<<nam ",
        "uesugi^ <<<<<<<nam ",
        // The next word kept as typed changed nothing.
        "^uesugi nam ",
        "^uesugi^ nam ",
    ] {
        let again = then(BianLevel::Full, first, "uesugi ");
        assert_eq!(again, "tré trơi ", "{first:?}");
    }
}

#[test]
fn the_keys_of_one_vietnamese_word_are_not_remembered() {
    for (level, first, again, want) in [
        (BianLevel::Full, "ver^ nam ", "ver ", "vẻ "),
        (BianLevel::Shortcuts, "cs^ nam ", "cs ", "có "),
        (BianLevel::CombinedKeys, "kkd^ nam ", "kkd ", "không "),
        // Too short to tell inside Vietnamese.
        (BianLevel::Full, "ck^ nam ", "ck ", "cô "),
    ] {
        assert_eq!(then(level, first, again), want, "{first:?}");
    }
}

#[test]
fn a_word_remembered_at_one_level_gives_way_to_a_code_of_another() {
    let dir = TempDir::new("bian-remembers-level");
    let store = learns(&dir);
    store.0.learning.keep_bian_keys("kkd", true);
    let mut t = typing(&store, BianLevel::CombinedKeys);
    assert_eq!(after(&mut t, "kkd "), "không ");
}

#[test]
fn changing_it_to_vietnamese_forgets_it() {
    for (taps, want) in [(1, "tré trơi "), (2, "uesugi ")] {
        let dir = TempDir::new("bian-remembers-not");
        let store = learns(&dir);
        after(&mut typing(&store, BianLevel::Full), "uesugi^ nam ");
        let mut t = typing(&store, BianLevel::Full);
        let mut text = String::new();
        type_into(&mut t, &mut text, "uesugi ");
        assert_eq!(shown(&t, &text), "uesugi ");
        for _ in 0..taps {
            assert!(swap(&mut t, &mut text));
        }
        type_into(&mut t, &mut text, "⏎");
        let mut next = typing(&store, BianLevel::Full);
        assert_eq!(after(&mut next, "uesugi "), want, "{taps}");
    }
}

#[test]
fn a_front_end_that_swaps_on_its_own_has_it_remembered() {
    let dir = TempDir::new("bian-remembers-swap");
    let store = learns(&dir);
    let types = |keys: &str| after(&mut typing(&store, BianLevel::Full), keys);
    let mut t = typing(&store, BianLevel::Full);
    // As the Linux addon does: reset, then tell what the field shows.
    t.reset();
    t.engine.go_on_as_typed("ues");
    after(&mut t, "ugi nam ");
    assert_eq!(types("uesugi "), "uesugi ");
    t.reset();
    t.engine.bian_went_back("uesugi ");
    t.reset();
    after(&mut t, "nam ");
    assert_eq!(types("uesugi "), "uesugi ", "swapped back again");
    t.reset();
    t.engine.bian_went_back("uesugi ");
    after(&mut t, "nam ");
    assert_eq!(types("uesugi "), "tré trơi ");
    // An app may reset right after the swap, in the middle of the word.
    t.reset();
    t.engine.go_on_as_typed("ues");
    t.reset();
    assert!(!store.0.learning.keeps_bian_keys("ues"));
    t.engine.go_on_as_typed("uesugi");
    after(&mut t, " ");
    t.reset();
    assert_eq!(types("uesugi "), "uesugi ");
}

#[test]
fn nothing_is_remembered_in_private_or_with_learning_off() {
    let changes: [fn(&mut Typing, &Store); 3] = [
        |t, _| t.set_private(),
        |_, store| store.set_learning(false),
        |_, store| store.set_kept_after(0),
    ];
    for (at, change) in changes.into_iter().enumerate() {
        let dir = TempDir::new("bian-remembers-private");
        let store = learns(&dir);
        let mut t = typing(&store, BianLevel::Full);
        change(&mut t, &store);
        after(&mut t, "uesugi^ nam ");
        store.set_learning(true);
        let mut t = typing(&store, BianLevel::Full);
        assert_eq!(after(&mut t, "uesugi "), "tré trơi ", "{at}");
    }
}

#[test]
fn it_lasts_in_the_file_until_forgotten() {
    let forgets: [fn(&Store); 2] = [
        |store| store.forget().unwrap(),
        |store| assert!(store.forget_word("uesugi").unwrap()),
    ];
    for forget in forgets {
        let dir = TempDir::new("bian-remembers-file");
        let store = learns(&dir);
        after(&mut typing(&store, BianLevel::Full), "uesugi^ nam ");
        store.save_and_wait().unwrap();
        let again = |want: &str| {
            let store = learns(&dir);
            let mut t = typing(&store, BianLevel::Full);
            assert_eq!(after(&mut t, "uesugi "), want);
        };
        again("uesugi ");
        forget(&store);
        again("tré trơi ");
    }
}
