// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A tap that keeps one word as typed in BiAn.

use super::bian_words::{shown, type_into};
use super::*;

fn bian() -> Typing {
    let settings = Settings {
        input_method: BIAN.to_string(),
        ..Settings::default()
    };
    Typing::new(&settings, &Lists::new("test cost", ""))
}

/// Types `keys`, `^` being a tap.
pub(super) fn after(t: &mut Typing, keys: &str) -> String {
    let mut text = String::new();
    for part in keys.split_inclusive('^') {
        type_into(t, &mut text, part.trim_end_matches('^'));
        if part.ends_with('^') {
            t.tap_as_typed();
            text += &t.take_commit();
            if let Some((old, new)) = t.take_change() {
                assert!(text.ends_with(&old), "{text:?} should end with {old:?}");
                text.truncate(text.len() - old.len());
                text += &new;
            }
        }
    }
    shown(t, &text)
}

fn check(cases: &[(&str, &str, bool)]) {
    for &(keys, want, on) in cases {
        let mut t = bian();
        assert_eq!(after(&mut t, keys), want, "{keys:?}");
        assert_eq!(t.as_typed(), on, "{keys:?}");
    }
}

#[test]
fn a_tap_before_a_word_keeps_it_as_typed() {
    check(&[
        ("^", "", true),
        ("^uesugi", "uesugi", true),
        ("^uesugi ", "uesugi ", false),
        ("^uesugi nam ", "uesugi nam ", false),
        ("^test ", "test ", false),
        ("^Uesugi, nam ", "Uesugi, nam ", false),
        ("^k ", "k ", false),
        ("^4k nam ", "4k nam ", false),
        ("kkg ^", "không ", true),
        ("kkg ^uesugi ", "không uesugi ", false),
        // The letters before are no part of it: cost is a listed word.
        ("cos ^t nam ", "có t nam ", false),
        ("^ues<<<", "", true),
        ("^ues<<<vvtj ", "vvtj ", false),
        ("kkg (^ues) nam ", "không (ues) nam ", false),
        // A second tap turns it off.
        ("^^ues", "tré ", false),
        ("^ues ^^ues", "ues tré ", false),
    ]);
}

#[test]
fn a_tap_after_a_word_gives_it_back() {
    check(&[
        ("uesugi^", "uesugi", true),
        ("uesugi^s", "uesugis", true),
        ("uesugi^ nam ", "uesugi nam ", false),
        ("ues^", "ues", true),
        ("ues^ugi nam ", "uesugi nam ", false),
        ("kkg uesugi^, nam ", "không uesugi, nam ", false),
        ("cosmiftest^ ", "có mì test ", false),
        ("vvt^", "vvt", true),
        ("vvt^<<", "v", true),
        ("uesugi^^", "tré trơi", false),
        ("uesugi^^ ", "tré trơi ", false),
        ("ues^^", "tré ", false),
        ("ues^^^nam ", "tré nam ", false),
    ]);
}

#[test]
fn a_word_cut_in_two_comes_back_whole() {
    check(&[
        ("vvtjuesugi^", "việt uesugi", true),
        ("cosuesugi^ nam ", "có uesugi nam ", false),
        ("awfuesugi^", "chừ uesugi", true),
        ("cosues^^ugi ", "có uesugi ", false),
        // It may start elsewhere, which the next taps try before they undo it.
        ("cosmifuesugi^", "có mì uesugi", true),
        ("cosmifuesugi^^", "có mifuesugi", true),
        ("cosmifuesugi^^^", "có mì tré ugi", true),
        ("cosmifuesugi^^^^", "có mì tré trơi", false),
        ("cosmifuesugi^^^nam ", "có mì tré uginam ", false),
    ]);
}

#[test]
fn a_short_word_comes_back_without_the_one_before() {
    check(&[
        ("ldkjck^", "lệch ck", true),
        ("ldkjck^ nam ", "lệch ck nam ", false),
        ("vvtjok^", "việt ok", true),
        ("cosb^", "có b", true),
        ("ldkjck^^", "lệch cô", false),
    ]);
}

#[test]
fn a_tap_after_a_vietnamese_word_is_for_the_next() {
    check(&[
        ("cos^", "có ", true),
        ("cos^uesugi nam ", "có uesugi nam ", false),
        ("cos^^", "có ", false),
        ("cos^^^", "cos", true),
        ("cos^^^^", "có ", false),
        // Also where its keys look like another word.
        ("max^qr ", "mã qr ", false),
        ("kkg max^qr ", "không mã qr ", false),
        ("car^test ", "cả test ", false),
        // A rare one was mostly typed for that other word.
        ("box^", "box", true),
        ("ues^ugi ", "uesugi ", false),
        ("max^^", "mã ", false),
        ("max^^^", "max", true),
        ("max^^^ nam ", "max nam ", false),
    ]);
}

#[test]
fn a_tap_in_a_word_kept_as_typed_ends_it_there() {
    check(&[
        ("^bian^", "bian", false),
        ("^bian^ vvtj", "bian việt ", false),
        ("^bian^, vvtj", "bian, việt ", false),
        // What comes next is a word of its own.
        ("^bian^vvtj", "bianviệt ", false),
        ("^bian^vvtj nam ", "bianviệt nam ", false),
        ("kkg ^bian^ nam ", "không bian nam ", false),
        ("cos^bian^ nam ", "có bian nam ", false),
        ("ues^ugi^ nam ", "uesugi nam ", false),
        // One more tap goes on with it.
        ("^bian^^", "bian", true),
        ("^bian^^ca ", "bianca ", false),
        ("^bian^^^ vvtj", "bian việt ", false),
        ("cos^bian^^ca ", "có bianca ", false),
        // Erased into, it goes on as any word kept as typed.
        ("^bian^<n vvtj", "bian việt ", false),
        ("^bian^ <ca vvtj", "bianca việt ", false),
        ("^bian^<<<<vvtj", "việt ", false),
        ("kkg ^bian^<<<<<vvtj", "khôngviệt ", false),
    ]);
}

#[test]
fn nothing_is_offered_or_hinted_then() {
    let mut t = bian();
    after(&mut t, "kkg ^u");
    assert!(t.key_hints().is_none());
    assert!(t.suggestions().is_empty());
    assert!(t.composes_with(Key::Char('4')));
    t.reset();
    assert!(!t.as_typed());
    assert!(t.key_hints().is_some());
}
