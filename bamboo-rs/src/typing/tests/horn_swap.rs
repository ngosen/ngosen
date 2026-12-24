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
        // cựng is no word, yet loses only the letter the app deletes.
        ("coongjw⌫", "cựn"),
        ("coongjw⌫⌫", "cự"),
        ("coongjw⌫⌫⌫", "c"),
        ("Loongwriter⌫⌫⌫", "Loongwri"),
        ("Loongwriter⌫⌫⌫⌫⌫⌫", "Loong"),
        // More letters make another word of the keys.
        ("coongwo ", "công "),
        ("Loongwriter ", "Loongwriter "),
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

#[test]
fn the_keys_typed_are_kept() {
    let lists = Lists::new(ENGLISH, KEEP);
    let mut t = with("Telex", &lists);
    reopening(&mut t, "coongw");
    assert_eq!((t.preedit(), t.raw_text().as_str()), ("cưng", "coongw"));
    let mut t = with("Telex", &lists);
    reopening(&mut t, "coongww");
    assert_eq!((t.preedit(), t.raw_text().as_str()), ("coongw", "coongww"));
    // A word that is none after all shows the keys typed, not those that compose it.
    assert_eq!(
        reopening(&mut with("Telex", &lists), "coongjw "),
        "coongjw "
    );
    assert_eq!(
        reopening(&mut with("Telex", &lists), "Loongwriter "),
        "Loongwriter "
    );
    let mut shell = with("Telex", &lists);
    shell.engine.in_shell = true;
    assert_eq!(
        reopening(&mut shell, "git checkout Loongwriter "),
        "git checkout Loongwriter "
    );
}

#[test]
fn keys_of_the_users_own_stay() {
    let lists = Lists::new(ENGLISH, KEEP);
    let mut t = with("Telex", &lists);
    let macros = Macros::new([("coongw", "[text]")], false);
    t.set_macros(Some(&macros));
    assert_eq!(reopening(&mut t, "coongw "), "[text] ");
    for (keys, macro_of) in [
        ("coongws", "coongws"),
        ("coongw1", "coongw1"),
        ("coongw", "cơng"),
    ] {
        let mut t = with("Telex", &lists);
        let macros = Macros::new([(macro_of, "[text]")], false);
        t.set_macros(Some(&macros));
        assert_eq!(
            reopening(&mut t, &format!("{keys} ")),
            "[text] ",
            "{macro_of}"
        );
    }
    let own = lists.with_kept_words("coongw");
    assert_eq!(reopening(&mut with("Telex", &own), "coongw "), "coongw ");
}

#[test]
fn only_the_same_key_right_after_takes_the_horn_back() {
    let lists = Lists::new(ENGLISH, KEEP);
    let mut t = with("Telex + VNI", &lists);
    reopening(&mut t, "coongw7");
    assert_eq!(t.raw_text(), "coongw7");
    let mut t = with("Telex", &lists);
    reopening(&mut t, "coongw");
    t.reset();
    t.reopen_committed("cuwng");
    t.key(Key::Char('w'));
    assert_eq!(t.preedit(), "cuwngw");
}

#[test]
fn a_word_without_a_match_stays_with_the_dictionary_check_off() {
    let mut t = with("Telex", &Lists::new(ENGLISH, KEEP));
    t.engine.spell_check_with_dicts = false;
    assert_eq!(reopening(&mut t, "poongw"), "pơng");
}

#[test]
fn enter_commits_the_horn_as_shown() {
    let lists = Lists::new(ENGLISH, KEEP);
    for (method, keys, text) in [
        ("Telex", "coongw", "cưng"),
        ("Telex", "coongww", "coongw"),
        ("VNI", "co6ng77", "co6ng7"),
    ] {
        let mut t = with(method, &lists);
        reopening(&mut t, keys);
        assert_eq!(t.preedit(), text, "{keys}");
        t.key(Key::Enter);
        assert_eq!(t.take_commit(), text, "{keys}");
    }
}
