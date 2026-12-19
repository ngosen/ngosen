// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::fixing::telex_keys;
use super::*;

fn short(lists: &Lists) -> Typing {
    let settings = Settings {
        short_telex_finals: true,
        ..Settings::default()
    };
    Typing::new(&settings, lists)
}

fn lists() -> Lists {
    Lists::new(ENGLISH, KEEP)
}

#[test]
fn one_key_types_a_final_of_two() {
    let mut t = short(&lists());
    for (keys, word) in [
        ("khoog", "không"),
        ("khogo", "không"),
        ("ah", "anh"),
        ("Ah", "Anh"),
        ("AH", "ANH"),
        ("thuowgf", "thường"),
        ("thuogwf", "thường"),
        ("saks", "sách"),
        ("thisk", "thích"),
        ("dduwowgf", "đường"),
        ("dagwd", "đăng"),
        ("hoatj", "hoạt"),
    ] {
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{word} "));
        assert_eq!(typed(&mut t, &format!("{keys},")), format!("{word},"));
        typed(&mut t, keys);
        assert_eq!(t.preedit(), word, "{keys}");
        assert_eq!(typed(&mut t, "⏎"), word, "{keys} then Enter");
    }
}

#[test]
fn keys_that_make_no_word_with_a_short_final_stay_as_before() {
    let mut on = short(&lists());
    let mut off = telex();
    for keys in [
        "ddawks", "ak", "ok", "oh", "sak", "quh", "google", "logo", "siege", "facebook", "sign",
        "blog", "nghir", "thanh", "nhah2", "ghe",
    ] {
        let text = typed(&mut on, &format!("{keys} "));
        assert_eq!(text, typed(&mut off, &format!("{keys} ")), "{keys}");
    }
    assert_eq!(typed(&mut on, "DDawks Lawks "), "Đắk Lắk ");
}

#[test]
fn off_or_in_another_input_method_the_final_stays() {
    assert_eq!(typed(&mut telex(), "bag ah "), "bag ah ");
    let vni = Settings {
        input_method: "VNI".to_string(),
        short_telex_finals: true,
        ..Settings::default()
    };
    assert_eq!(typed(&mut typing(vni), "bag ah "), "bag ah ");
}

#[test]
fn backspace_takes_one_letter_shown() {
    let mut t = short(&lists());
    for (keys, shown, raw) in [
        ("khoog⌫", "khôn", "khoon"),
        ("khoog⌫⌫", "khô", "khoo"),
        ("khoog⌫g", "không", "khoong"),
        ("saks⌫", "sác", "sacs"),
        ("ah⌫", "an", "an"),
    ] {
        typed(&mut t, keys);
        assert_eq!(t.preedit(), shown, "{keys}");
        assert_eq!(t.engine.raw_text(), raw, "{keys}");
        t.reset();
    }
}

#[test]
fn a_word_taken_back_from_the_field_takes_a_short_final() {
    let mut t = short(&lists());
    for (word, keys, shown) in [
        ("khô", "g", "không"),
        ("thươ", "gf", "thường"),
        ("sá", "k", "sách"),
    ] {
        t.rebuild(word);
        typed(&mut t, keys);
        assert_eq!(t.preedit(), shown, "{word} then {keys}");
        assert_eq!(typed(&mut t, " "), format!("{shown} "));
    }
}

#[test]
fn keys_the_user_gave_a_meaning_keep_it() {
    let mut t = short(&lists().with_dictionary_edits("bag", ""));
    assert_eq!(typed(&mut t, "bag tag "), "bag tang ");
    let mut t = short(&lists());
    t.set_macros(Some(&Macros::new([("ah", "anh hai")], true)));
    assert_eq!(typed(&mut t, "ah "), "anh hai ");
}

#[test]
fn every_word_typed_in_full_is_typed_as_before() {
    let lists = lists();
    let (mut on, mut off) = (short(&lists), telex());
    let mut wrong = Vec::new();
    for word in LISTED_WORDS.lines() {
        let keys = telex_keys(word) + " ";
        let (got, want) = (typed(&mut on, &keys), typed(&mut off, &keys));
        if got != want {
            wrong.push(word);
        }
    }
    // Only these slang words end in a single letter the option reads as two.
    assert_eq!(wrong, ["ìh", "ảh", "đêh"]);
}

#[test]
fn every_word_takes_a_short_final_as_it_takes_the_full_one() {
    let (mut on, mut off) = (short(&lists()), telex());
    let mut checked = 0;
    for word in LISTED_WORDS.lines() {
        let (plain, tone) = crate::text::without_tones(word);
        let Some((stem, full, final_key)) = [("ng", "g"), ("nh", "h"), ("ch", "k")]
            .into_iter()
            .find_map(|(full, key)| Some((plain.strip_suffix(full)?, full, key)))
        else {
            continue;
        };
        let stem = telex_keys(stem);
        let tone = if tone > 0 {
            telex_keys(word).split_off(telex_keys(word).len() - 1)
        } else {
            String::new()
        };
        typed(&mut off, &format!("{stem}{full}{tone}"));
        let composes = off.preedit() == word;
        let in_full = typed(&mut off, " ");
        if composes {
            let text = typed(&mut on, &format!("{stem}{final_key}{tone} "));
            assert_eq!(text, in_full, "{word}");
            checked += 1;
        }
    }
    assert!(checked > 1000, "{checked}");
}
