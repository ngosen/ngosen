// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! English words far more common than the syllable their keys compose stay English, with the
//! lists and the table the apps ship.

use std::path::{Path, PathBuf};

use ngosen_bamboo::typing::{Guessing, Key, Lists, Settings, Store, Typing};

fn data_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../data")
        .join(name)
}

fn shipped_lists() -> Lists {
    let read = |name: &str| std::fs::read_to_string(data_file(name)).unwrap();
    Lists::new(&read("english-common.txt"), &read("keep-words.txt"))
}

fn shipped_table() -> Store {
    let read = |name: &str| std::fs::read(data_file(name)).unwrap();
    let learned = std::env::temp_dir().join(format!("over-syllables-{}", std::process::id()));
    Store::open(
        read("diacritics.timsen"),
        &read("diacritics.names"),
        learned,
    )
    .unwrap()
}

/// Types `keys`, `⌫` for Backspace, and returns the field.
fn field(typing: &mut Typing, keys: &str) -> String {
    let mut field = String::new();
    for c in keys.chars() {
        let key = if c == '⌫' {
            Key::Backspace
        } else {
            Key::Char(c)
        };
        let took = typing.key(key);
        field += &typing.take_commit();
        if !took {
            field.push(c);
        }
    }
    field
}

fn typed(keys: &str) -> String {
    field(
        &mut Typing::new(&Settings::default(), &shipped_lists()),
        keys,
    )
}

#[test]
fn a_common_english_word_stays_as_typed() {
    for keys in ["is ", "of ", "Now ", "HERE ", "tooi is ddi "] {
        let want = keys.replace("tooi", "tôi").replace("ddi", "đi");
        assert_eq!(typed(keys), want);
    }
}

#[test]
fn keys_typed_on_compose_the_syllable_again() {
    assert_eq!(typed("ist usc nowr tets "), "ít úc nở tét ");
}

#[test]
fn backspace_then_the_key_again_asks_for_the_syllable() {
    assert_eq!(typed("is⌫s of⌫f "), "í ò ");
    // A word typed afresh is English again.
    assert_eq!(typed("is⌫⌫is "), "is ");
}

#[test]
fn restoring_turned_off_composes_the_syllable() {
    let settings = Settings {
        restore_non_vietnamese: false,
        ..Settings::default()
    };
    let mut typing = Typing::new(&settings, &shipped_lists());
    assert_eq!(field(&mut typing, "is "), "í ");
}

#[test]
fn the_word_before_asks_for_the_syllable() {
    let table = shipped_table();
    let typing = || {
        let mut typing = Typing::new(&Settings::default(), &shipped_lists());
        typing.set_guessing(Guessing {
            changes_nothing: true,
            ..Guessing::default()
        });
        typing.set_store(Some(&table));
        typing
    };
    assert_eq!(field(&mut typing(), "banhs test "), "bánh tét ");
    assert_eq!(field(&mut typing(), "chayj test "), "chạy test ");
    let mut private = typing();
    private.set_private();
    assert_eq!(field(&mut private, "banhs test "), "bánh test ");
}

#[test]
fn a_word_like_a_common_syllable_stays_english_after_an_english_word() {
    assert_eq!(typed("I think this has "), "I think this has ");
    assert_eq!(typed("thij this "), "thị thí ");
    assert_eq!(typed("this "), "thí ");
    // A syllable about as common as the English word is not given up: service bên ngoài.
    assert_eq!(typed("service been "), "service bên ");
}

#[test]
fn only_the_word_right_before_counts() {
    assert_eq!(typed("think, this "), "think, thí ");
    assert_eq!(typed("think cuar this "), "think của thí ");
    let mut typing = Typing::new(&Settings::default(), &shipped_lists());
    field(&mut typing, "think ");
    typing.reset();
    assert_eq!(field(&mut typing, "this "), "thí ");
}

#[test]
fn a_word_encyclopedias_favour_leaves_the_syllable() {
    assert_eq!(typed("reef raf rows vaof "), "rề rà rớ vào ");
    assert_eq!(typed("coral reef "), "coral reef ");
}

#[test]
fn a_loanword_in_a_vietnamese_sentence_leaves_the_particle() {
    assert_eq!(typed("beeps gas as "), "bếp gas á ");
    assert_eq!(typed("ddoongf crypto has "), "đồng crypto há ");
    assert_eq!(typed("the gas has "), "the gas has ");
    assert_eq!(typed("chayj command as "), "chạy command as ");
    assert_eq!(typed("Nooji airport has "), "Nội airport has ");
}

#[test]
fn nor_after_a_word_for_it_is_the_crossbow() {
    assert_eq!(typed("cais nor "), "cái nỏ ");
    assert_eq!(typed("Nooji nor "), "Nội nor ");
    assert_eq!(typed("neither this nor that "), "neither this nor that ");
}

#[test]
fn names_and_technical_words_stay_as_typed() {
    for keys in [
        "Lisa ",
        "pest ",
        "sass ",
        "heroku ",
        "terraform ",
        "sofa\n",
        "donors\n",
    ] {
        assert_eq!(typed(keys), keys);
    }
    // The second s takes the tone back.
    assert_eq!(typed("ddi xe buss "), "đi xe bus ");
}

#[test]
fn everyday_words_vietnamese_borrows_count_as_english() {
    assert_eq!(
        typed("check has share this baking as "),
        "check has share this baking as "
    );
    assert_eq!(
        typed("The coupon has cyber arm "),
        "The coupon has cyber arm "
    );
    assert_eq!(typed("check hangf "), "check hàng ");
}

#[test]
fn backspace_asks_for_the_syllable_after_an_english_word_too() {
    assert_eq!(typed("think this⌫s "), "think thí ");
}

#[test]
fn a_name_keeps_its_doubled_letter() {
    assert_eq!(
        typed("Russia larry Mississippi "),
        "Russia larry Mississippi "
    );
    // The shorter word is the common one, so the doubled key still undoes the tone.
    assert_eq!(typed("tesst thiss "), "test this ");
}
