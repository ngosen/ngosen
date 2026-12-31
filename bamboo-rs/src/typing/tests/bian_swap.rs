// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Changing the last word between English and Vietnamese in BiAn.

use super::bian_words::{shown, type_into};
use super::*;

fn typing(level: BianLevel) -> Typing {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_level: level,
        ..Settings::default()
    };
    Typing::new(&settings, &Lists::new("test", ""))
}

pub(super) fn swap(t: &mut Typing, text: &mut String) -> bool {
    if !t.swap_reading() {
        return false;
    }
    let (old, new) = t.take_change().unwrap();
    assert!(text.ends_with(&old), "{text:?} should end with {old:?}");
    text.truncate(text.len() - old.len());
    *text += &new;
    assert_eq!(t.take_commit(), "");
    true
}

#[test]
fn changes_a_word_to_the_other_language_and_back() {
    for (keys, was, other, now) in [
        ("ios ", "ios ", "nhó", "nhó "),
        ("Ios,", "Ios,", "Nhó", "Nhó,"),
        ("vvtjtest ", "việt test ", "té t", "việt té t "),
        ("ver", "vẻ ", "ver", "ver "),
        ("ver ", "vẻ ", "ver", "ver "),
        ("cos ver.", "có vẻ.", "ver", "có ver."),
    ] {
        let mut t = typing(BianLevel::Full);
        let mut text = String::new();
        type_into(&mut t, &mut text, keys);
        assert_eq!(shown(&t, &text), was, "{keys:?}");
        assert_eq!(t.other_reading().as_deref(), Some(other), "{keys:?}");
        for want in [now, was, now] {
            assert!(swap(&mut t, &mut text));
            assert_eq!(shown(&t, &text), want, "{keys:?}");
        }
    }
}

#[test]
fn goes_on_after_a_change_as_if_typed_so() {
    for (keys, then, want) in [
        ("ios ", "vvtj", "nhó việt "),
        ("ios ", ",", "nhó,"),
        ("ios ", "<<", "nho"),
        ("ver", "<", "ver"),
        ("ver", "<s ", "vers "),
        ("ver", ",", "ver,"),
        ("ver", "vvtj", "ver việt "),
    ] {
        let mut t = typing(BianLevel::Full);
        let mut text = String::new();
        type_into(&mut t, &mut text, keys);
        assert!(swap(&mut t, &mut text));
        type_into(&mut t, &mut text, then);
        assert_eq!(shown(&t, &text), want, "{keys:?} then {then:?}");
    }
}

#[test]
fn has_no_other_reading_where_there_is_no_doubt() {
    for keys in [
        "", "vvtj", "vvt", "github ", "iosn", "ios n", "ios <", "ver<",
    ] {
        let mut t = typing(BianLevel::Full);
        type_into(&mut t, &mut String::new(), keys);
        assert_eq!(t.other_reading(), None, "{keys:?}");
        assert!(!t.swap_reading(), "{keys:?}");
    }
    let mut t = typing(BianLevel::Full);
    type_into(&mut t, &mut String::new(), "ver");
    t.set_private();
    assert_eq!(t.other_reading(), None);
}

#[test]
fn offers_english_only_where_the_keys_often_are() {
    let lists = Lists::new("ef\ncr\ndj\ncar\nor\nof\nedge", "");
    let other = |level, layout, keys: &str| {
        let settings = Settings {
            input_method: BIAN.to_string(),
            bian_level: level,
            bian_layout: layout,
            ..Settings::default()
        };
        let mut t = Typing::new(&settings, &lists);
        type_into(&mut t, &mut String::new(), keys);
        t.other_reading()
    };
    for layout in [BianLayout::Standard, BianLayout::ShortReach] {
        for keys in ["ef", "cr", "dj", "or", "Cr"] {
            assert_eq!(other(BianLevel::Shortcuts, layout, keys), None, "{keys:?}");
        }
        for (keys, word) in [("of", "of"), ("ver", "ver")] {
            let offered = other(BianLevel::Shortcuts, layout, keys);
            assert_eq!(offered.as_deref(), Some(word), "{keys:?}");
        }
        assert_eq!(other(BianLevel::Full, layout, "car"), None);
    }
}

#[test]
fn changes_and_keys_leave_the_field_and_the_engine_in_step() {
    const WORDS: &[&str] = &[
        "ios", "ver", "ko", "test", "mixed", "vvtj", "kkg", "server", "can", "fan", " ", " ", ",",
        "<", "<", "T", "s", "5", "!", "!", "!", "!", "!", "!",
    ];
    let (mut seed, mut swaps) = (11_u32, 0);
    let mut random = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) as usize
    };
    let levels = [BianLevel::Full, BianLevel::CombinedKeys];
    let mut each = levels.map(typing);
    for round in 0..1500 {
        let t = &mut each[round % 2];
        t.reset();
        let (mut text, mut keys) = (String::new(), String::new());
        for _ in 0..12 {
            let next = WORDS[random() % WORDS.len()];
            keys += next;
            if next != "!" {
                type_into(t, &mut text, next);
                continue;
            }
            let was = shown(t, &text);
            let Some(other) = t.other_reading() else {
                continue;
            };
            assert!(swap(t, &mut text), "{keys:?}");
            let now = shown(t, &text);
            assert!(
                now != was && now.contains(&other),
                "{keys:?}: {was:?} {now:?}"
            );
            assert!(swap(t, &mut text));
            assert_eq!(shown(t, &text), was, "{keys:?}");
            if random() % 2 == 0 {
                assert!(swap(t, &mut text));
            }
            swaps += 1;
        }
    }
    assert!(swaps > 300, "{swaps}");
}
