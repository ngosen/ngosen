// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, open, type_key};
use super::*;

/// Types `keys`, letting Space shorten words, with typos fixed as on Linux.
fn spaced(t: &mut Typing, keys: &str) -> String {
    let mut text = String::new();
    for c in keys.chars() {
        t.set_drop_kept_tail(c == ' ');
        type_key(t, &mut text, key_of(c));
    }
    text
}

fn fixing(store: &Store, fixing: Fixing) -> Typing {
    let mut t = telex();
    t.set_guessing(Guessing {
        adds_marks: false,
        fixing,
        ..Guessing::default()
    });
    t.set_store(Some(store));
    t.set_wide_fixing(true);
    t
}

#[test]
fn a_slip_inside_a_word_is_fixed_rather_than_cut_off() {
    let dir = TempDir::new("kept-tail");
    let store = open(&dir.learned());
    for (keys, text) in [
        ("vowj choodng ", "vợ chồng "),
        ("vowj choodngf ", "vợ chồng "),
        ("anh khoodng ", "anh không "),
        ("vowj choogng ", "vợ chồng "),
        ("anh dduowcjd ", "anh được "),
        ("anh coongty ", "anh công ty "),
    ] {
        let typed = spaced(&mut fixing(&store, Fixing::Strong), keys);
        assert_eq!(typed, text, "{keys}");
    }
}

#[test]
fn an_unclear_slip_stays_as_typed_and_is_offered() {
    let dir = TempDir::new("kept-tail-unclear");
    let store = open(&dir.learned());
    let mut t = fixing(&store, Fixing::Strong);
    t.set_slip_choosing(true);
    assert_eq!(spaced(&mut t, "choodng "), "chôdng ");
    let offered: Vec<String> = t.slip_choices().into_iter().map(|(_, new)| new).collect();
    assert!(offered.contains(&"chồng ".to_string()), "{offered:?}");
    // With nothing fixing typos the keys stay too.
    assert_eq!(
        spaced(&mut fixing(&store, Fixing::Off), "vowj khoodng "),
        "vợ khôdng "
    );
}
