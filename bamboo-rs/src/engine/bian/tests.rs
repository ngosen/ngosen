// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use std::collections::{BTreeMap, HashSet};

use bamboo_core::ToneStyle;

use super::hints::goes_on;
use super::layout::BianLayout;
use super::shortcuts::BianLevel;
use super::{Spelling, code_of, shown, syllable, with_case_of, word};
use crate::engine::LISTED_WORDS;
use crate::syllable::is_syllable;
use crate::text::without_tone_position;

const RELEASED: &str = include_str!("../../../tests/corpus/bian-words.tsv");
/// Named by bamboo_core the other way round from the usual terms.
const HOA_ON_O: Spelling = Spelling {
    tone_style: ToneStyle::Modern,
    y: false,
    level: BianLevel::Full,
    layout: BianLayout::Standard,
};
const HOA_ON_A: Spelling = Spelling {
    tone_style: ToneStyle::Traditional,
    y: false,
    level: BianLevel::Full,
    layout: BianLayout::Standard,
};

/// The word a code types, `_` at its end standing for Space.
fn typed(code: &str, spelling: Spelling) -> Option<String> {
    let end = code.chars().next_back()?;
    let keys = &code[..code.len() - 1];
    word(keys, (end != '_').then_some(end), spelling)
}

fn every_code() -> impl Iterator<Item = String> {
    let letters = || (b'a'..=b'z').map(char::from);
    let one = letters().map(String::from);
    let two = letters().flat_map(move |a| letters().map(move |b| format!("{a}{b}")));
    let three = letters().flat_map(move |a| {
        letters().flat_map(move |b| letters().map(move |c| format!("{a}{b}{c}")))
    });
    let four = letters().flat_map(move |a| {
        letters().flat_map(move |d| letters().map(move |c| format!("{a}o{d}{c}")))
    });
    (one.chain(two).chain(three).chain(four))
        .flat_map(|keys| "_sfrxj".chars().map(move |end| format!("{keys}{end}")))
}

#[test]
fn types_the_released_words_and_no_others() {
    let mut released = BTreeMap::new();
    for row in RELEASED.lines() {
        let mut columns = row.split('\t');
        let (code, on_o) = (columns.next().unwrap(), columns.next().unwrap());
        released.insert(code.to_owned(), (on_o, columns.next().unwrap_or(on_o)));
    }
    let mut wrong = Vec::new();
    for code in every_code() {
        let want = released.remove(&code);
        let got = (typed(&code, HOA_ON_O), typed(&code, HOA_ON_A));
        if got != (want.map(|w| w.0.to_owned()), want.map(|w| w.1.to_owned())) {
            wrong.push(format!("{code}: {got:?}, released {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} codes: {:#?}", wrong.len(), wrong);
    assert!(released.is_empty(), "never typed: {released:?}");
}

/// The released code with ô and oe, and ơ and oă, on each other's keys.
fn short_reach_code(code: &str) -> String {
    let swapped = |key| match key {
        'l' => 'k',
        'k' => 'l',
        'p' => 'g',
        'g' => 'p',
        key => key,
    };
    let last = code.len() - 1;
    let key = |(at, key)| {
        if at == 1 && at < last {
            swapped(key)
        } else {
            key
        }
    };
    code.chars().enumerate().map(key).collect()
}

#[test]
fn short_reach_types_the_same_words() {
    let spelling = Spelling {
        layout: BianLayout::ShortReach,
        ..HOA_ON_O
    };
    for row in RELEASED.lines() {
        let mut columns = row.split('\t');
        let (code, want) = (columns.next().unwrap(), columns.next());
        let code = short_reach_code(code);
        assert_eq!(typed(&code, spelling).as_deref(), want, "{code}");
    }
    let count = |spelling| {
        every_code()
            .filter(|code| typed(code, spelling).is_some())
            .count()
    };
    assert_eq!(count(spelling), count(HOA_ON_O));
}

#[test]
fn spells_the_syllable_from_its_parts() {
    for (keys, want) in [
        ("vvt", "viêt"),
        ("cv", "kia"),
        ("ev", "nghia"),
        ("ge", "ghe"),
        ("yvn", "yên"),
        ("yi", "y"),
        ("yii", "i"),
        ("miy", "my"),
        ("wi", "quy"),
        ("wvn", "quyên"),
        ("jio", ""),
        ("jiu", "giu"),
        ("jdg", "giêng"),
        ("ono", "thuơ"),
        ("boog", "boong"),
        ("dqk", "đăk"),
        ("qon", "kon"),
        ("kcy", ""),
        ("kc", "khuya"),
    ] {
        let keys: Vec<char> = keys.chars().collect();
        assert_eq!(syllable(&keys).unwrap_or_default(), want, "{keys:?}");
    }
}

#[test]
fn shows_a_word_from_its_first_key() {
    let steps = |keys: &str| -> Vec<String> {
        (1..=keys.len())
            .map(|n| shown(&keys[..n], BianLayout::Standard))
            .collect()
    };
    assert_eq!(steps("vvt"), ["v", "via", "viêt"]);
    assert_eq!(steps("klg"), ["kh", "khô", "không"]);
    assert_eq!(steps("yah"), ["y", "a", "anh"]);
    assert_eq!(steps("kc"), ["kh", "khuya"]);
    // Keys that spell nothing show as typed.
    assert_eq!(steps("thx"), ["t", "toa", "thx"]);
    // So does a syllable no word has.
    assert_eq!(steps("kkkk"), ["kh", "khoe", "kkk", "kkkk"]);
    // One some tone makes a word of shows without it.
    assert_eq!(steps("vvn"), ["v", "via", "viên"]);
    assert_eq!(steps("hhh"), ["h", "hoa", "hoanh"]);
    assert!(
        every_code()
            .all(|keys| !shown(keys.trim_end_matches('_'), BianLayout::Standard).is_empty())
    );
}

#[test]
fn writes_y_for_i_when_asked() {
    let y = Spelling {
        y: true,
        ..HOA_ON_O
    };
    for (code, usual, with_y) in [
        ("lis", "lí", "lý"),
        ("liys", "lý", "lí"),
        ("cix", "kĩ", "kỹ"),
        ("si_", "si", "si"),
    ] {
        assert_eq!(typed(code, HOA_ON_O).as_deref(), Some(usual), "{code}");
        assert_eq!(typed(code, y).as_deref(), Some(with_y), "{code}");
    }
}

#[test]
fn takes_the_case_of_the_keys() {
    for (keys, want) in [
        ("vvtj", "việt"),
        ("Vvtj", "Việt"),
        ("VVTJ", "VIỆT"),
        ("VVtj", "Việt"),
        ("vVtj", "việt"),
        ("A", "Việt"),
    ] {
        assert_eq!(with_case_of("việt", keys), want, "{keys}");
    }
}

/// Words without a code have to be typed in Telex, so none may join these unnoticed.
#[test]
fn has_a_code_for_every_listed_syllable_but_a_few() {
    let typed: HashSet<String> = (RELEASED.lines())
        .filter_map(|row| row.split('\t').nth(1))
        .map(without_tone_position)
        .collect();
    let missing: Vec<&str> = (LISTED_WORDS.lines())
        .filter(|w| is_syllable(w) && !typed.contains(&without_tone_position(w)))
        // Written z for d or gi, online.
        .filter(|w| !w.starts_with('z'))
        .collect();
    let known = "cíu cẹc gen iêm iêu krái krôm krông ngệ niê quoăng quoẹt quọ roòn ry thým trý týp xy \
                 ým ýnh ýp ýt đynh ỳnh ỵt ỷnh";
    assert_eq!(missing, known.split(' ').collect::<Vec<_>>());
}

#[test]
fn finds_the_code_of_every_word() {
    let spellings = [
        HOA_ON_O,
        HOA_ON_A,
        Spelling {
            y: true,
            ..HOA_ON_O
        },
        Spelling {
            layout: BianLayout::ShortReach,
            ..HOA_ON_O
        },
    ];
    for spelling in spellings {
        for code in RELEASED.lines().filter_map(|row| row.split('\t').next()) {
            let Some(want) = typed(code, spelling) else {
                continue;
            };
            let (keys, toned) = code_of(&want, spelling).unwrap_or_else(|| panic!("{want}"));
            let end = if toned { "" } else { "_" };
            let got = typed(&format!("{keys}{end}"), spelling);
            assert_eq!(got.as_deref(), Some(want.as_str()), "{keys}");
        }
    }
    assert_eq!(code_of("việt", HOA_ON_O), Some(("vvtj".to_owned(), true)));
    assert_eq!(code_of("krông", HOA_ON_O), None);
}

#[test]
fn the_next_keys_lead_to_every_released_word() {
    let mut missing = BTreeMap::new();
    for row in RELEASED.lines() {
        let mut columns = row.split('\t');
        let (code, word) = (columns.next().unwrap(), columns.next().unwrap());
        let keys = &code[..code.len() - 1];
        for (at, key) in keys.char_indices().skip(1) {
            if !goes_on(&keys[..at], key, HOA_ON_O) {
                missing.entry(&keys[..=at]).or_insert(word);
            }
        }
    }
    assert!(missing.is_empty(), "{} missing: {missing:?}", missing.len());
}
