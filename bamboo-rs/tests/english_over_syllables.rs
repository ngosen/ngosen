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

fn preferring_english(keys: &str) -> String {
    let settings = Settings {
        prefers_english: true,
        ..Settings::default()
    };
    field(&mut Typing::new(&settings, &shipped_lists()), keys)
}

#[test]
fn a_common_english_word_stays_as_typed() {
    for keys in ["is ", "of ", "If ", "HERE ", "tooi is ddi "] {
        let want = keys.replace("tooi", "tôi").replace("ddi", "đi");
        assert_eq!(preferring_english(keys), want);
    }
}

#[test]
fn the_syllable_comes_first_unless_english_is_preferred() {
    assert_eq!(typed("is ows quen Tips banhs "), "í ớ quen Típ bánh ");
    assert_eq!(typed("this is one of us "), "thí is one of us ");
    assert_eq!(typed("most of. Best of "), "mót of. Bét of ");
    assert_eq!(typed("hoo hets room "), "hô hét rôm ");
    assert_eq!(typed("heets room soos tips "), "hết room số tips ");
    assert_eq!(typed("iss tesst uss orff "), "is test us orff ");
}

/// Types `keys` with the table, which may change a word after its Space.
fn typed_with(table: &Store, adds_marks: bool, prefers_english: bool, keys: &str) -> String {
    let settings = Settings {
        prefers_english,
        ..Settings::default()
    };
    let mut typing = Typing::new(&settings, &shipped_lists());
    typing.set_guessing(Guessing {
        adds_marks,
        changes_nothing: false,
        ..Guessing::default()
    });
    typing.set_store(Some(table));
    let mut text = String::new();
    for key in keys.split_inclusive(' ') {
        text += &field(&mut typing, key);
        if let Some((old, new)) = typing.take_change() {
            text = text.strip_suffix(&old).unwrap().to_string() + &new;
        }
    }
    text
}

#[test]
fn a_word_after_a_foreign_name_stays_english() {
    let table = shipped_table();
    for keys in [
        "Windows is great ",
        "Fedora is running ",
        "Linux or macOS ",
        "ubuntu is running ",
    ] {
        assert_eq!(typed(keys), keys);
        for adds_marks in [true, false] {
            assert_eq!(typed_with(&table, adds_marks, false, keys), keys);
        }
    }
    // The tone may stand on either vowel of a Vietnamese word.
    assert_eq!(typed("hoaf is khoer is "), "hoà í khoẻ í ");
}

#[test]
fn a_vietnamese_word_typed_without_marks_is_no_foreign_name() {
    for before in ["hoc", "viec", "nguoi", "duoc", "thuyen"] {
        let keys = format!("toi {before} most ");
        assert_eq!(typed(&keys), format!("toi {before} mót "));
    }
    assert_eq!(typed("the net is "), "the net is ");
}

#[test]
fn a_number_or_closing_quote_after_a_name_keeps_the_english() {
    let table = shipped_table();
    for keys in [
        "Windows 11 is great ",
        "Windows 10 or macOS ",
        "\"Windows\" is the default ",
        "“Windows” is the default ",
    ] {
        assert_eq!(typed(keys), keys);
        for adds_marks in [true, false] {
            assert_eq!(typed_with(&table, adds_marks, false, keys), keys);
        }
    }
    assert_eq!(typed("Windows, is "), "Windows, í ");
    assert_eq!(typed("chij 11 is "), "chị 11 í ");
}

#[test]
fn a_name_or_acronym_that_reads_as_unmarked_vietnamese_keeps_the_english() {
    for keys in [
        "NAT is enabled ",
        "The PoC is ready ",
        "Tien is here ",
        "VPN is on ",
        "The LAN is down ",
        "CEO of ABC ",
    ] {
        assert_eq!(typed(keys), keys);
    }
    assert_eq!(typed("Em is "), "Em í ");
    assert_eq!(typed("EM IS "), "EM Í ");
}

#[test]
fn an_opening_quote_parts_a_word_from_the_one_before() {
    assert_eq!(typed("search \"this nghieemj\" "), "search \"thí nghiệm\" ");
    assert_eq!(typed("Windows \"is "), "Windows \"í ");
    assert_eq!(typed("Windows “is "), "Windows “í ");
    assert_eq!(typed("\"Windows 11\" is "), "\"Windows 11\" is ");
}

#[test]
fn the_syllable_comes_first_while_marks_are_added() {
    let table = shipped_table();
    let typed = |adds_marks, prefers_english, keys: &str| {
        typed_with(&table, adds_marks, prefers_english, keys)
    };
    for (keys, syllable) in [
        ("best", "bét"),
        ("boom", "bôm"),
        ("born", "bỏn"),
        ("box", "bõ"),
        ("days", "dáy"),
        ("er", "ẻ"),
        ("how", "hơ"),
        ("if", "ì"),
        ("is", "í"),
        ("most", "mót"),
        ("of", "ò"),
        ("or", "ỏ"),
        ("room", "rôm"),
        ("tips", "típ"),
        ("turn", "tủn"),
        ("us", "ú"),
    ] {
        // Fixing typos alone, too, may change a word after its Space.
        for adds_marks in [true, false] {
            let typed = |prefers_english| typed(adds_marks, prefers_english, &format!("{keys} "));
            assert_eq!(typed(false), format!("{syllable} "));
            assert_eq!(typed(true), format!("{keys} "));
        }
    }
    assert_eq!(typed(true, false, "Is "), "Í ");
    assert_eq!(typed(true, false, "he is "), "he is ");
}

#[test]
fn a_word_whose_keys_type_no_syllable_in_use_stays_english_either_way() {
    for keys in [
        "down ", "door\n", "rooms ", "gas ", "test ", "taxi ", "virus ", "refers ",
    ] {
        assert_eq!(typed(keys), keys);
        assert_eq!(preferring_english(keys), keys);
    }
}

#[test]
fn keys_typed_on_compose_the_syllable_again() {
    assert_eq!(typed("ist usc nowr tets "), "ít úc nở tét ");
}

#[test]
fn backspace_then_the_key_again_asks_for_the_syllable() {
    assert_eq!(preferring_english("is⌫s of⌫f "), "í ò ");
    // A word typed afresh is English again.
    assert_eq!(preferring_english("is⌫⌫is "), "is ");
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
    assert_eq!(field(&mut typing(), "vuwowngs virus "), "vướng víu ");
    assert_eq!(field(&mut typing(), "chayj virus "), "chạy virus ");
    let mut private = typing();
    private.set_private();
    assert_eq!(field(&mut private, "vuwowngs virus "), "vướng virus ");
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
fn the_word_before_asks_for_a_syllable_rarer_than_the_english_word() {
    assert_eq!(
        preferring_english("con reset banhs test "),
        "con rết bánh tét "
    );
    assert_eq!(
        preferring_english("em is nawmf if phaans room "),
        "em í nằm ì phấn rôm "
    );
    assert_eq!(typed("hoofn visa hori visa "), "hồn vía hỏi visa ");
    assert_eq!(typed("heets visa nuts reset "), "hết visa nút reset ");
}

#[test]
fn a_syllable_about_as_common_as_the_english_word_comes_first() {
    assert_eq!(
        typed("now tree seen nor thawts now "),
        "nơ trê sên nỏ thắt nơ "
    );
    assert_eq!(
        typed("right now neither this nor that "),
        "right now neither this nor that "
    );
    assert_eq!(typed("I see "), "I see ");
    assert_eq!(typed("ddax seen gias cost "), "đã seen giá cost ");
    assert_eq!(typed("norr cais norr noww "), "nor cái nor now ");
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
