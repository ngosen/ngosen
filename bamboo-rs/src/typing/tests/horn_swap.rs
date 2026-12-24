// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! w on a word in ông or ôc types the word in ưng or ưc.

use super::reopened::{reopening, ways};
use super::*;
use std::collections::HashSet;

const TONED: [(&str, &str); 6] = [
    ("ô", "ư"),
    ("ồ", "ừ"),
    ("ố", "ứ"),
    ("ổ", "ử"),
    ("ỗ", "ữ"),
    ("ộ", "ự"),
];

fn with(method: &str, lists: &Lists) -> Typing {
    let settings = Settings {
        input_method: method.to_string(),
        ..Settings::default()
    };
    Typing::new(&settings, lists)
}

#[test]
fn every_listed_word_swaps_when_the_other_is_a_word() {
    let lists = Lists::new(ENGLISH, KEEP);
    let listed: HashSet<&str> = LISTED_WORDS.lines().map(str::trim).collect();
    let (mut swapped, mut wrong) = (0, Vec::new());
    for word in &listed {
        let Some((o, u)) = (TONED.iter())
            .find(|(o, _)| word.ends_with(&format!("{o}ng")) || word.ends_with(&format!("{o}c")))
        else {
            continue;
        };
        let (onset, last) = word.split_once(o).unwrap();
        let known = |(_, u): &(&str, &str)| listed.contains(format!("{onset}{u}{last}").as_str());
        if onset.ends_with('u') || onset.contains(' ') || !TONED.iter().any(known) {
            continue;
        }
        swapped += 1;
        let want = format!("{onset}{u}{last}");
        for (method, vni, horn) in [
            ("Telex", false, "w"),
            ("VNI", true, "7"),
            ("Telex + VNI", false, "w"),
            ("Telex + VNI", true, "7"),
        ] {
            for keys in ways(word, vni) {
                for between in ["", "␣"] {
                    let typed = format!("{keys}{between}{horn}");
                    let got = reopening(&mut with(method, &lists), &typed);
                    if got != want {
                        wrong.push(format!("{method} {typed}: {got}, not {want}"));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
    assert_eq!(swapped, 129);
}

#[test]
fn the_horn_goes_with_the_other_keys() {
    let lists = Lists::new(ENGLISH, KEEP);
    for (keys, text) in [
        // The report: cộng, Space, Backspace.
        ("coongj␣w", "cựng"),
        ("coongj␣wx", "cững"),
        ("coongj␣ws", "cứng"),
        ("coongj␣ws ", "cứng "),
        ("Ddoongfw", "Đừng"),
        ("DDOONGFW", "ĐỪNG"),
        ("Coongw ", "Cưng "),
        // Typed again, the key takes the horn back.
        ("coongww", "coongw"),
        ("coongjww", "coongjw"),
        ("coongw⌫", "cưn"),
        // The other vowels keep what they have.
        ("luoongw", "lương"),
        ("quoocsw", "quoocsw"),
        ("poongw", "pơng"),
        ("tooiw", "tơi"),
        ("cuwngw", "cungw"),
    ] {
        let mut t = with("Telex", &lists);
        assert_eq!(reopening_with_erasing(&mut t, keys), text, "{keys}");
    }
}

fn reopening_with_erasing(t: &mut Typing, keys: &str) -> String {
    if !keys.contains('⌫') {
        return reopening(t, keys);
    }
    for c in keys.chars() {
        t.key(key_of(c));
    }
    t.preedit().to_string()
}
