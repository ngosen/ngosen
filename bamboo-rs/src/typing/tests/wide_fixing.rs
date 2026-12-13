// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, open, type_key};
use super::*;

fn with(store: &Store, settings: Settings, wide: bool) -> Typing {
    let mut t = typing(settings);
    t.set_store(Some(store));
    t.set_wide_fixing(wide);
    t
}

/// What a new Telex field shows after `keys`, with wide fixing on or off.
fn typed_wide(store: &Store, wide: bool, keys: &str) -> String {
    field(&mut with(store, Settings::default(), wide), keys)
}

/// What wide fixing off shows for the sentences below: the slips stay as typed.
fn keys_shown(keys: &str) -> &'static str {
    match keys {
        "chungs ta hrnj gawpj nhau " => "chúng ta hrnj gặp nhau ",
        "lhoong " => "lhoong ",
        "hoom nay laf rhyws hai " => "hôm nay là rhyws hai ",
        "con meof mhayt leen banf " => "con mèo mhayt lên bàn ",
        _ => unreachable!("{keys}"),
    }
}

#[test]
fn is_off_until_asked_for() {
    let dir = TempDir::new("wide-default");
    let store = open(&dir.learned());
    let mut t = typing(Settings::default());
    t.set_store(Some(&store));
    assert_eq!(field(&mut t, "lhoong "), "lhoong ");
    t.set_wide_fixing(true);
    assert_eq!(field(&mut t, "lhoong "), "không ");
}

#[test]
fn fixes_a_syllable_one_key_off_that_keeping_beat() {
    let dir = TempDir::new("wide-one-key");
    let store = open(&dir.learned());
    for (keys, want) in [
        ("chungs ta hrnj gawpj nhau ", "chúng ta hẹn gặp nhau "),
        ("lhoong ", "không "),
    ] {
        assert_eq!(typed_wide(&store, false, keys), keys_shown(keys), "{keys}");
        assert_eq!(typed_wide(&store, true, keys), want, "{keys}");
    }
}

#[test]
fn fixes_a_syllable_two_keys_off() {
    let dir = TempDir::new("wide-two-keys");
    let store = open(&dir.learned());
    for (keys, want) in [
        ("hoom nay laf rhyws hai ", "hôm nay là thứ hai "),
        // The t beside r types the hỏi of nhảy: a mark the keys typed, kept without added marks.
        ("con meof mhayt leen banf ", "con mèo nhảy lên bàn "),
    ] {
        assert_eq!(typed_wide(&store, false, keys), keys_shown(keys), "{keys}");
        assert_eq!(typed_wide(&store, true, keys), want, "{keys}");
    }
}

#[test]
fn fixes_a_long_syllable_three_keys_off() {
    let dir = TempDir::new("wide-three-keys");
    let store = open(&dir.learned());
    // f for t, f for r and h for n: trường.
    let keys = "tooi ddi hocj ffuwowhgf ";
    assert_eq!(typed_wide(&store, false, keys), "tôi đi học ffuwowhgf ");
    assert_eq!(typed_wide(&store, true, keys), "tôi đi học trường ");
}

#[test]
fn a_key_hit_for_a_mark_key_adds_its_mark_only_where_marks_are_added() {
    let dir = TempDir::new("wide-mark-key");
    let store = open(&dir.learned());
    let mut t = with(&store, Settings::default(), true);
    t.set_guessing(super::store::marking());
    // `t` for the `r` of nhảy: without added marks, the fix keeps only the marks the keys typed.
    assert_eq!(
        field(&mut t, "con meof mhayt leen banf "),
        "con mèo nhảy lên bàn "
    );
}

#[test]
fn leaves_foreign_words_and_names_as_typed() {
    let dir = TempDir::new("wide-foreign");
    let store = open(&dir.learned());
    for keys in [
        "toi xem nest ",
        "anh too ",
        "mowr chat nhanh ",
        "dungf github ",
        "sua file config ",
        "chayj npm install ",
        "xem Netflix toois nay ",
        "hojc Python ",
        "mowr thuw mucj src ",
        "ddi Seoul ",
        "dungf linux ",
        "goij Grab ",
        "bawts ddaauf deploy ",
        "anh Minh ",
        "covid ",
    ] {
        let off = typed_wide(&store, false, keys);
        assert_eq!(typed_wide(&store, true, keys), off, "{keys}");
    }
}

#[test]
fn takes_no_effect_with_vni() {
    let dir = TempDir::new("wide-vni");
    let store = open(&dir.learned());
    let vni = Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    };
    let keys = "khong bieet ";
    // Telex fixes this with wide fixing, so the same keys in VNI would show the switch.
    assert_ne!(
        typed_wide(&store, true, keys),
        typed_wide(&store, false, keys)
    );
    let off = field(&mut with(&store, vni.clone(), false), keys);
    let on = field(&mut with(&store, vni, true), keys);
    assert_eq!(on, off);
}

#[test]
fn a_fixed_word_stays_once_the_sentence_goes_on() {
    let dir = TempDir::new("wide-stays");
    let store = open(&dir.learned());
    let text = typed_wide(&store, true, "hoom nay laf rhyws hai, tooi ddi hojc ");
    assert_eq!(text, "hôm nay là thứ hai, tôi đi học ");
}

#[test]
fn a_word_put_back_often_enough_stays_as_typed() {
    let dir = TempDir::new("wide-put-back");
    let store = open(&dir.learned());
    store.set_learning(true);
    store.set_kept_after(1);
    let keys = "hoom nay laf rhyws ";
    assert_eq!(typed_wide(&store, true, keys), "hôm nay là thứ ");
    let mut t = with(&store, Settings::default(), true);
    let mut text = field(&mut t, keys);
    let shown = t.undo_fix().expect("a fix to put back");
    text.truncate(text.len() - shown.len());
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(text, "hôm nay là rhyws ");
    assert_eq!(typed_wide(&store, true, keys), "hôm nay là rhyws ");
}

#[test]
fn switching_off_mid_sentence_fixes_as_if_never_on() {
    let dir = TempDir::new("wide-switch-off");
    let store = open(&dir.learned());
    let mut t = with(&store, Settings::default(), true);
    let mut text = field(&mut t, "chungs ta ");
    t.set_wide_fixing(false);
    for c in "hrnj gawpj nhau ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "chúng ta hrnj gặp nhau ");
}

#[test]
fn the_tone_key_that_broke_the_word_is_the_slip() {
    let dir = TempDir::new("wide-mend");
    let store = open(&dir.learned());
    // s for a after c, f for d at the start: cắm is two keys off, and dịp is rare.
    assert_eq!(typed_wide(&store, true, "cswsn "), "cắn ");
    assert_eq!(typed_wide(&store, true, "fipj "), "dịp ");
    assert_eq!(typed_wide(&store, false, "cswsn "), "cswsn ");
}

#[test]
fn commands_that_break_no_word_stay_as_typed() {
    let dir = TempDir::new("wide-mend-commands");
    let store = open(&dir.learned());
    for keys in [
        "ls ", "ssh ", "rsync ", "fsck ", "jsx ", "src ", "kmod ", "Fio ",
    ] {
        assert_eq!(typed_wide(&store, true, keys), keys);
    }
    // Short keys after a word stay too, and frap is on the keep list.
    assert_eq!(typed_wide(&store, true, "chayj df "), "chạy df ");
    assert_eq!(typed_wide(&store, true, "mowr src "), "mở src ");
    assert_eq!(typed_wide(&store, true, "mowr frap "), "mở frap ");
    assert_eq!(typed_wide(&store, true, "fraps "), "fraps ");
    // Without wide fixing the keep list does not stop a fix the sentence asks for.
    assert_eq!(typed_wide(&store, false, "em kieemr fra "), "em kiểm tra ");
}

#[test]
fn a_touch_on_the_key_that_broke_the_word_keeps_its_bonus() {
    let dir = TempDir::new("wide-mend-touch");
    let store = open(&dir.learned());
    let tapped = |keys: &str, near: (char, f64)| {
        let mut t = with(&store, Settings::default(), true);
        for (i, c) in keys.chars().enumerate() {
            let near = if i == 1 { vec![near] } else { vec![] };
            t.key_tapped(Key::Char(c), &near);
        }
        let mut text = String::new();
        type_key(&mut t, &mut text, Key::Char(' '));
        text
    };
    assert_eq!(tapped("cswsn", ('a', 1.0)), "cắn ");
    // lwoon spells luôn as luoon does. A touch near j reaches u as well, and names every key it
    // reaches: a neighbour it leaves out was not meant.
    let mut t = with(&store, Settings::default(), true);
    for (i, c) in "ljoon".chars().enumerate() {
        let near = if i == 1 {
            vec![('w', 1.0), ('u', 0.5)]
        } else {
            vec![]
        };
        t.key_tapped(Key::Char(c), &near);
    }
    let mut text = String::new();
    type_key(&mut t, &mut text, Key::Char(' '));
    assert_eq!(text, "luôn ");
    // A touch far from a says a was not meant.
    assert_eq!(tapped("cswsn", ('a', 0.01)), "cswsn ");
}
