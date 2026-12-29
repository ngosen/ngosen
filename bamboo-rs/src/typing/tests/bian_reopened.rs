// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A BiAn word goes on after Backspace took the Space behind it.

use super::bian_words::{pick, shown, type_into, typing};
use super::store::{TempDir, open};
use super::*;

/// Types `keys` as a front end that opens a word again as soon as the Space behind it is gone.
fn type_and_open(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        type_into(t, text, &c.to_string());
        if c == '<'
            && t.preedit().is_empty()
            && let Some(last) = t.last_ended()
        {
            text.truncate(text.len() - last.len());
            t.reopen_committed(&last);
        }
    }
}

fn after(t: &mut Typing, keys: &str) -> String {
    let mut text = String::new();
    type_and_open(t, &mut text, keys);
    shown(t, &text)
}

#[test]
fn a_word_ended_too_early_goes_on() {
    let dir = TempDir::new("bian-reopened");
    let store = open(&dir.learned());
    for (level, keys, want) in [
        // The tone key came too early.
        (BianLevel::Full, "mif<", "mì"),
        (BianLevel::Full, "mif<h ", "minh "),
        (BianLevel::Full, "mif<hf", "mình "),
        (BianLevel::Full, "Mif<hf", "Mình "),
        (BianLevel::Full, "cosmif<hf", "có mình "),
        (BianLevel::Full, "mif<h<", "mi"),
        // The Space did.
        (BianLevel::Full, "mi <hf", "mình "),
        (BianLevel::Full, "kkg mi <hf", "không mình "),
        // After a shortcut and before a key that ends the word too.
        (BianLevel::Shortcuts, "cs<o ", "co "),
        (BianLevel::CombinedKeys, "tif<a", "tin "),
        // Right after the tone key it did, but letters typed since may be of an English word.
        (BianLevel::Full, "mas<t ", "mat "),
        (BianLevel::Full, "tesn<<t ", "test "),
        // As before: another tone, the word left as it is, a key that goes on to no word.
        (BianLevel::Full, "mif<j", "mị "),
        (BianLevel::Full, "mif< ", "mì "),
        (BianLevel::Full, "mif<<", "mi"),
        (BianLevel::Full, "vvtj<nam ", "việtnam "),
    ] {
        let mut t = typing(&store, |s| s.bian_level = level);
        assert_eq!(after(&mut t, keys), want, "{keys:?}");
    }
}

#[test]
fn hints_tell_what_the_keys_do_then() {
    let dir = TempDir::new("bian-reopened-hints");
    let store = open(&dir.learned());
    for start in ["mif<", "mi <"] {
        for level in [BianLevel::Full, BianLevel::CombinedKeys] {
            let mut t = typing(&store, |s| s.bian_level = level);
            let word = after(&mut t, start);
            let hints = t.key_hints().unwrap();
            assert_eq!(hints.shown, word);
            assert!(hints.next.iter().any(|next| next.key == 'h'), "{start:?}");
            for next in &hints.next {
                let mut t = typing(&store, |s| s.bian_level = level);
                let got = after(&mut t, &format!("{start}{}", next.key));
                let straight = after(
                    &mut typing(&store, |s| s.bian_level = level),
                    &format!("mi{}", next.key),
                );
                assert_eq!(got, straight, "{start:?} {}", next.key);
            }
            assert!(hints.ends.len() > 4);
            for end in &hints.ends {
                let mut t = typing(&store, |s| s.bian_level = level);
                let got = after(&mut t, &format!("{start}{}", end.key));
                assert_eq!(got, format!("{} ", end.word), "{start:?} {}", end.key);
            }
        }
    }
}

#[test]
fn offers_and_weighs_words_from_the_keys_without_the_tone() {
    let dir = TempDir::new("bian-reopened-words");
    let store = open(&dir.learned());
    let mut t = typing(&store, |_| {});
    let mut text = String::new();
    type_and_open(&mut t, &mut text, "cosmif<");
    let [minh, none, space] = t.rank_keys(&[key_of('h'), key_of('b'), key_of(' ')], false)[..]
    else {
        panic!()
    };
    assert!(
        minh > space && space > 0.0 && none == 0.0,
        "{minh} {none} {space}"
    );
    pick(&mut t, &mut text, "mình");
    assert_eq!(shown(&t, &text), "có mình ");
}
