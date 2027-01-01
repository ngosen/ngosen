// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Letters on their own that BiAn would read as a word typed with one key.

use super::bian_as_typed::after;
use super::*;

fn typing() -> Typing {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_level: BianLevel::Shortcuts,
        ..Settings::default()
    };
    Typing::new(&settings, &Lists::new("hasn", ""))
}

#[test]
fn a_letter_joined_to_a_mark_stays_a_letter() {
    for (keys, want) in [
        ("C++ ", "C++ "),
        ("c++ nam ", "c++ nam "),
        ("vvtj C#, nam ", "việt C#, nam "),
        ("vvtjc++ ", "việt c++ "),
        ("a+b ", "a+b "),
        ("R&D ", "R&D "),
        ("80km/h ", "80km/h "),
        ("e-mail ", "e-mail "),
        ("Ctrl+C ", "Ctrl+C "),
        ("x=k, ", "x=k, "),
        ("O'Brien ", "O'Brien "),
        ("hasn't ", "hasn't "),
        // Anywhere else it is the word.
        ("c nam ", "con nam "),
        ("c, ", "con, "),
        ("C: ", "Con: "),
        ("- c ", "- con "),
        ("nam - c ", "nam - con "),
        ("nam 'c' ", "nam 'con' "),
        ("cos/vvtj ", "có/việt "),
    ] {
        assert_eq!(after(&mut typing(), keys), want, "{keys:?}");
    }
}

#[test]
fn the_word_can_still_be_had() {
    let mut t = typing();
    assert_eq!(after(&mut t, "C+"), "C+");
    let kept = t.kept_english();
    assert_eq!(kept, Some(("C+".to_owned(), "Con+".to_owned())));
}
