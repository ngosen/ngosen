// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::fixing::telex_keys;
use super::store::{TempDir, open};
use super::*;

fn short(lists: &Lists) -> Typing {
    let settings = Settings {
        short_finals: true,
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
        ("rask", "rách"),
        ("kish", "kính"),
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
        "ddawks", "ak", "ok", "oh", "sak", "quh", "google", "logo", "siege", "xargs", "borgs",
        "agas", "facebook", "sign", "blog", "nghir", "thanh", "ghe",
    ] {
        let text = typed(&mut on, &format!("{keys} "));
        assert_eq!(text, typed(&mut off, &format!("{keys} ")), "{keys}");
    }
    assert_eq!(typed(&mut on, "DDawks Lawks "), "Đắk Lắk ");
}

#[test]
fn off_or_in_another_input_method_the_final_stays() {
    assert_eq!(typed(&mut telex(), "bag ah "), "bag ah ");
    let both = Settings {
        input_method: "Telex + VNI".to_string(),
        short_finals: true,
        ..Settings::default()
    };
    assert_eq!(typed(&mut typing(both), "bag ah "), "bag ah ");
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
fn backspace_into_an_english_word_adds_no_letter() {
    let mut t = short(&lists());
    typed(&mut t, "dogma⌫⌫");
    assert_eq!(t.preedit(), "dog");
    assert_eq!(typed(&mut t, " "), "dog ");
    t.rebuild("logo");
    typed(&mut t, "⌫");
    assert_eq!(t.preedit(), "log");
    assert_eq!(typed(&mut t, " "), "log ");
    t.rebuild("bag");
    assert_eq!(t.preedit(), "bag");
}

#[test]
fn a_tone_taken_off_or_a_digit_keeps_the_final() {
    let mut t = short(&lists());
    assert_eq!(
        typed(&mut t, "saksz khoogfz khoog1 saksz1 "),
        "sach không không1 sach1 "
    );
    t.set_macros(Some(&Macros::new([("x1", "y")], true)));
    assert_eq!(typed(&mut t, "khoog1 "), "không1 ");
}

#[test]
fn a_mark_left_out_is_added_as_to_the_word_in_full() {
    let mut t = short(&lists());
    for (keys, full) in [("tiegs ", "tiengs "), ("eegf, ", "eengf, ")] {
        assert_eq!(typed(&mut t, keys), typed(&mut telex(), full), "{keys}");
    }
    assert_eq!(typed(&mut t, "tiegs "), "tiếng ");
    assert_eq!(typed(&mut t, "tiegs⏎"), "tiếng");
    assert_eq!(typed(&mut t, "tiegs1 "), "tiegs1 ");
}

#[test]
fn a_macro_of_the_word_shown_expands_on_tab() {
    let mut t = short(&lists());
    t.set_macros(Some(&Macros::new([("anh", "anh hai")], true)));
    typed(&mut t, "ah");
    assert!(t.engine.process_key_event(0xff09, 0)); // Tab
    assert_eq!(t.take_commit(), "anh hai");
}

#[test]
fn the_next_key_is_weighed_by_the_word_in_full() {
    let dir = TempDir::new("short-final-rank");
    let store = open(&dir.learned());
    let mut t = short(&lists());
    t.set_store(Some(&store));
    typed(&mut t, "khoo");
    let weights = t.rank_keys(&[Key::Char('g'), Key::Char('f')], false);
    assert!(weights[0] > weights[1], "{weights:?}");
}

#[test]
fn a_touch_beside_the_short_final_still_fixes_it() {
    let dir = TempDir::new("short-final-touch");
    let store = open(&dir.learned());
    let text = |settings: Settings, keys: &str| {
        let mut t = Typing::new(&settings, &lists());
        t.set_guessing(Guessing {
            fixing: Fixing::Cautious,
            ..Guessing::default()
        });
        t.set_slip_fixing(Some(1.0));
        t.set_store(Some(&store));
        let mut field = String::new();
        for c in keys.chars() {
            let near: &[(char, f64)] = if c == 'g' { &[('h', 0.9)] } else { &[] };
            t.key_tapped(Key::Char(c), near);
            field += &t.take_commit();
            if let Some((old, new)) = t.take_change() {
                field.truncate(field.len() - old.len());
                field += &new;
            }
        }
        field
    };
    let on = Settings {
        short_finals: true,
        ..Settings::default()
    };
    let full = text(Settings::default(), "awn cangs gaf ");
    assert_eq!(full, "ăn cánh gà ");
    assert_eq!(text(on, "awn cags gaf "), full);
}

#[test]
fn the_box_offers_the_same_words() {
    let dir = TempDir::new("short-final-box");
    let store = open(&dir.learned());
    let offered = |settings: Settings, keys: &str| {
        let mut t = Typing::new(&settings, &lists());
        t.set_store(Some(&store));
        t.set_suggesting(true);
        typed(&mut t, keys);
        t.suggestions()
    };
    let on = Settings {
        short_finals: true,
        ..Settings::default()
    };
    let full = offered(Settings::default(), "anh");
    assert!(!full.is_empty());
    assert_eq!(offered(on, "ah"), full);
}

#[test]
fn a_word_taken_back_from_the_field_takes_a_short_final() {
    let mut t = short(&lists());
    for (word, keys, shown) in [
        ("khô", "g", "không"),
        ("thươ", "gf", "thường"),
        ("sá", "k", "sách"),
        ("sá", "kz", "sach"),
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
    assert_eq!(wrong, ["ìh", "ẻh", "ảh", "đêh"]);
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

/// Types `keys` as a front end does, with a Space where a tone key ended the word.
fn typed_by_tone(t: &mut Typing, keys: &str) -> String {
    let mut out = String::new();
    for c in keys.chars() {
        if t.tone_ends_word_before(key_of(c)) {
            t.key(Key::Char(' '));
            out += &t.take_commit();
        }
        t.key(key_of(c));
        out += &t.take_commit();
    }
    out
}

fn tone_ends(lists: &Lists, short_finals: bool) -> Typing {
    let settings = Settings {
        tone_ends_word: true,
        short_finals,
        ..Settings::default()
    };
    Typing::new(&settings, lists)
}

#[test]
fn the_tone_key_ends_a_word() {
    let mut t = tone_ends(&lists(), false);
    for (keys, text) in [
        ("cosnhaf", "có nhà "),
        ("cos nhaf", "có nhà "),
        ("tieengsvieetj", "tiếng việt "),
        ("cacssachs", "các sách "),
        ("bacssix", "bác sĩ "),
        ("COSNHAF", "CÓ NHÀ "),
        ("cos,nhaf", "có,nhà "),
        ("dduowcjw", "được w "),
    ] {
        assert_eq!(typed_by_tone(&mut t, &format!("{keys} ")), text, "{keys}");
    }
}

#[test]
fn a_tone_key_ends_only_a_word_meant_as_vietnamese() {
    let mut on = tone_ends(&lists(), false);
    let mut off = telex();
    for keys in [
        "of", "offer", "is", "island", "this", "bus", "busy", "has", "hash", "person", "windows",
        "class", "toiz",
    ] {
        let text = typed_by_tone(&mut on, &format!("{keys} "));
        assert_eq!(text, typed(&mut off, &format!("{keys} ")), "{keys}");
    }
}

#[test]
fn backspace_takes_up_a_word_its_tone_ended() {
    let mut t = tone_ends(&lists(), false);
    // The raw keys still end with the tone key after the letter goes.
    assert_eq!(typed_by_tone(&mut t, "tieengs⌫g "), "tiếng ");
    assert_eq!(typed_by_tone(&mut t, "cos⌫of "), "cò ");
}

#[test]
fn a_tone_key_ends_a_word_with_a_short_final() {
    let mut t = tone_ends(&lists(), true);
    assert_eq!(typed_by_tone(&mut t, "thuowgfsaks "), "thường sách ");
}

#[test]
fn a_tone_key_leaves_the_users_own_keys_whole() {
    let mut t = tone_ends(&lists(), false);
    t.set_macros(Some(&Macros::new([("cas", "ca sĩ")], true)));
    typed(&mut t, "cas");
    assert!(!t.tone_ends_word_before(Key::Char('n')));
}

#[test]
fn a_private_field_gets_no_space_from_a_tone_key() {
    let mut t = tone_ends(&lists(), false);
    t.set_private();
    typed(&mut t, "cos");
    assert!(!t.tone_ends_word_before(Key::Char('n')));
}

#[test]
fn a_word_taken_back_goes_on_with_the_next_letter() {
    let dir = TempDir::new("tone-taken-back");
    let store = open(&dir.learned());
    let mut t = tone_ends(&lists(), false);
    t.set_store(Some(&store));
    t.set_suggesting(true);
    typed(&mut t, "nhaf");
    assert!(t.tone_ends_word_before(Key::Char('n')));
    assert!(!t.suggestions().is_empty());
    assert!(t.pick(0));
    assert!(t.take_back_pick().is_some());
    assert_eq!(t.preedit(), "nhà");
    assert!(!t.tone_ends_word_before(Key::Char('n')));
}

#[test]
fn the_tone_key_ends_a_word_in_any_charset() {
    let settings = Settings {
        tone_ends_word: true,
        output_charset: "VNI Windows".to_string(),
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &lists());
    typed(&mut t, "cos");
    assert!(t.tone_ends_word_before(Key::Char('n')));
}

fn onsets(finals: bool) -> Typing {
    let settings = Settings {
        short_onsets: true,
        short_finals: finals,
        ..Settings::default()
    };
    Typing::new(&settings, &lists())
}

#[test]
fn one_key_types_an_onset_of_two() {
    let mut t = onsets(false);
    for (keys, word) in [
        ("zi", "đi"),
        ("Zi", "Đi"),
        ("ZI", "ĐI"),
        ("zuowcj", "được"),
        ("fair", "phải"),
        ("Fair", "Phải"),
        ("FAIR", "PHẢI"),
        ("jowf", "giờ"),
        ("jif", "gì"),
        ("jinf", "gìn"),
        ("jieesng", "giếng"),
        ("jeesng", "giếng"),
        ("jos", "gió"),
        ("qas", "quá"),
        ("Qas", "Quá"),
        ("qua", "qua"),
        ("quas", "quá"),
        ("quyeenr", "quyển"),
        ("ddi", "đi"),
        ("phair", "phải"),
        ("giowf", "giờ"),
    ] {
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{word} "));
        assert_eq!(typed(&mut t, &format!("{keys},")), format!("{word},"));
        typed(&mut t, keys);
        assert_eq!(t.preedit(), word, "{keys}");
        assert_eq!(typed(&mut t, "⏎"), word, "{keys} then Enter");
    }
}

#[test]
fn keys_that_make_no_word_with_a_short_onset_stay_as_typed() {
    for finals in [false, true] {
        let mut t = onsets(finals);
        for keys in [
            "zalo", "Zalo", "facebook", "Facebook", "for", "from", "js", "json", "java", "fb", "z",
            "f", "j", "q", "zero", "zone", "file", "jpg", "qr", "jack", "free", "final", "focus",
            "Jasper", "Forbes", "Jasmine", "fossil", "qatar", "Jira", "Jisung", "Fasty", "Zustand",
            "Joomla",
        ] {
            assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{keys} "));
        }
    }
    assert_eq!(typed(&mut telex(), "zi qas "), "zi qas ");
}

#[test]
fn a_short_onset_and_final_meet_in_one_word() {
    let mut t = onsets(true);
    for (keys, word) in [
        ("zag", "đang"),
        ("zuwngf", "đừng"),
        ("zuwgf", "đừng"),
        ("fogf", "phòng"),
        ("jah", "gianh"),
        ("qagr", "quảng"),
        ("zuowgf", "đường"),
        ("zawks", "đắk"),
        ("zak", "đach"),
    ] {
        let want = if word == "đach" { "zak" } else { word };
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{want} "));
    }
}

#[test]
fn backspace_in_a_word_with_a_short_onset_takes_one_letter_shown() {
    let mut t = onsets(true);
    for (keys, shown, raw) in [
        ("zi⌫", "đ", "dd"),
        ("zi⌫uowcj", "được", "dduowcj"),
        ("fair⌫", "phả", "phar"),
        ("zag⌫", "đan", "ddan"),
        ("qas⌫", "qu", "qu"),
        ("zal⌫", "đa", "dda"),
        ("zalo⌫⌫", "za", "za"),
        ("zalo⌫⌫i", "đai", "zai"),
        ("fal⌫", "fa", "fa"),
        ("fal⌫ir", "phải", "fair"),
        ("fb⌫air", "phải", "fair"),
    ] {
        typed(&mut t, keys);
        assert_eq!(t.preedit(), shown, "{keys}");
        assert_eq!(t.engine.raw_text(), raw, "{keys}");
        t.reset();
    }
    // A word read from the field keeps its marks.
    t.rebuild("zậ");
    typed(&mut t, "y");
    assert_eq!(t.preedit(), "zậy");
}

#[test]
fn the_tone_of_a_word_with_a_short_onset_ends_it() {
    let settings = Settings {
        short_onsets: true,
        tone_ends_word: true,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &lists());
    for keys in ["fair", "zuowcj", "qas"] {
        typed(&mut t, keys);
        assert!(t.tone_ends_word_before(Key::Char('d')), "{keys}");
        t.reset();
    }
    typed(&mut t, "for");
    assert!(!t.tone_ends_word_before(Key::Char('m')));
}

#[test]
fn a_short_onset_leaves_the_users_own_keys_alone() {
    let mut t = onsets(false);
    t.set_macros(Some(&Macros::new([("fa", "một mình")], true)));
    assert_eq!(typed(&mut t, "fa fai "), "một mình phai ");
    let own = lists().with_dictionary_edits("zun", "");
    let settings = Settings {
        short_onsets: true,
        ..Settings::default()
    };
    assert_eq!(typed(&mut Typing::new(&settings, &own), "zun "), "zun ");
}

#[test]
fn a_short_onset_changes_nothing_in_another_input_method() {
    let both = |short_onsets| Settings {
        input_method: "Telex + VNI".to_string(),
        short_onsets,
        ..Settings::default()
    };
    for keys in ["za8c1b", "fa3i", "ja1c", "qa1"] {
        let [on, off] = [true, false].map(|on| {
            let mut t = Typing::new(&both(on), &lists());
            typed(&mut t, keys);
            t.preedit().to_string()
        });
        assert_eq!(on, off, "{keys}");
    }
}

#[test]
fn a_slip_into_a_short_onset_is_weighed_without_a_mark_too() {
    let t = onsets(false);
    let near = |keys: &str, word: &str| {
        let mut engine = t.engine.clone();
        for key in keys.chars() {
            engine.process_key_event(key as u32, 0);
        }
        engine.words_near(keys).iter().any(|near| near.word == word)
    };
    assert!(near("gai", "phai"));
    assert!(near("gari", "phải"));
}

#[test]
fn a_bracket_typed_for_a_vowel_starts_a_word_after_the_tone() {
    let with = |brackets| {
        let settings = Settings {
            brackets,
            tone_ends_word: true,
            ..Settings::default()
        };
        Typing::new(&settings, &lists())
    };
    let mut everywhere = with(BracketMode::Everywhere);
    assert_eq!(typed_by_tone(&mut everywhere, "cos[r "), "có ở ");
    assert_eq!(typed_by_tone(&mut everywhere, "laf]f "), "là ừ ");
    // Inside words only, or not at all, a bracket starts no word.
    for mode in [BracketMode::NonStart, BracketMode::Disabled] {
        assert_eq!(typed_by_tone(&mut with(mode), "cos[0] "), "có[0] ");
    }
}

#[test]
fn a_short_onset_goes_before_a_bracket_typed_for_a_vowel() {
    let settings = |brackets| Settings {
        brackets,
        short_onsets: true,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings(BracketMode::NonStart), &lists());
    for (keys, word) in [
        ("z][cj", "được"),
        ("j[f", "giờ"),
        ("f][ng", "phương"),
        ("Z][ngf", "Đường"),
        ("F}{NG", "PHƯƠNG"),
        ("f][ngf", "phường"),
    ] {
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{word} "));
    }
    let mut off = Typing::new(&settings(BracketMode::Disabled), &lists());
    for keys in ["z][cj ", "f[0] ", "j[ "] {
        assert_eq!(typed(&mut off, keys), keys);
    }
}

/// VNI keys for `word`: letters with their marks, then the tone key.
fn vni_keys(word: &str) -> String {
    let (mut keys, mut tone) = (String::new(), None);
    for c in word.chars() {
        let telex = telex_keys(&c.to_string());
        let base = telex.chars().next().unwrap_or(c);
        keys.push(base);
        for mark in telex.chars().skip(1) {
            match mark {
                'd' => keys.push('9'),
                'w' => keys.push(if base == 'a' { '8' } else { '7' }),
                'a' | 'e' | 'o' => keys.push('6'),
                _ => tone = "sfrxj".find(mark).map(|at| char::from(b'1' + at as u8)),
            }
        }
    }
    keys.extend(tone);
    keys
}

fn vni(short_onsets: bool, short_finals: bool, tone_ends_word: bool) -> Typing {
    let settings = Settings {
        input_method: "VNI".to_string(),
        short_onsets,
        short_finals,
        tone_ends_word,
        ..Settings::default()
    };
    Typing::new(&settings, &lists())
}

#[test]
fn vni_types_the_same_short_words() {
    let mut t = vni(true, true, false);
    for (keys, word) in [
        ("kho6g", "không"),
        ("khog6", "không"),
        ("sa1k", "sách"),
        ("sak1", "sách"),
        ("ba1h", "bánh"),
        ("Ah", "Anh"),
        ("AH", "ANH"),
        ("zi", "đi"),
        ("ZI", "ĐI"),
        ("zuo75c", "được"),
        ("ZUO7C5", "ĐƯỢC"),
        ("zuog72", "đường"),
        ("duo7g29", "đường"),
        ("fai3", "phải"),
        ("jo72", "giờ"),
        ("ji2", "gì"),
        ("jie61g", "giếng"),
        ("qa1", "quá"),
        ("d9i", "đi"),
        ("d9uo7ng2", "đường"),
        ("sa1k0", "sach"),
        ("kho6g9", "không9"),
    ] {
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{word} "));
        assert_eq!(typed(&mut t, &format!("{keys},")), format!("{word},"));
        typed(&mut t, keys);
        assert_eq!(t.preedit(), word, "{keys}");
        assert_eq!(typed(&mut t, "⏎"), word, "{keys} then Enter");
    }
    // The later of two tones wins at the end, as for `sach21`.
    assert_eq!(typed(&mut t, "sak21 "), "sách ");
}

#[test]
fn vni_keys_that_make_no_short_word_stay_as_typed() {
    let mut on = vni(true, true, true);
    let mut off = vni(false, false, false);
    for keys in [
        "fat2", "oak2", "bak2", "zap2", "bag7", "f5", "j2ee", "zalo", "facebook", "5kg", "h2o",
        "b52a", "u23", "covid19", "mp3", "sad", "sas",
    ] {
        let text = typed_by_tone(&mut on, &format!("{keys} "));
        assert_eq!(text, typed(&mut off, &format!("{keys} ")), "{keys}");
    }
}

#[test]
fn backspace_in_a_short_vni_word_takes_one_letter_shown() {
    let mut t = vni(true, true, false);
    for (keys, shown, raw) in [
        ("kho6g⌫", "khôn", "kho6n"),
        ("kho6g⌫g", "không", "kho6ng"),
        ("zi⌫", "đ", "d9"),
        ("zi⌫uo7c5", "được", "d9uo7c5"),
        ("fai3⌫", "phả", "pha3"),
    ] {
        typed(&mut t, keys);
        assert_eq!(t.preedit(), shown, "{keys}");
        assert_eq!(t.engine.raw_text(), raw, "{keys}");
        t.reset();
    }
}

#[test]
fn a_vni_tone_key_ends_a_word() {
    let mut t = vni(true, true, true);
    for (keys, text) in [
        ("co1nha2", "có nhà "),
        ("CO1NHA2", "CÓ NHÀ "),
        ("fai3zi", "phải đi "),
        ("bah1mi2", "bánh mì "),
        ("tie6ng1vie6t5", "tiếng việt "),
    ] {
        assert_eq!(typed_by_tone(&mut t, &format!("{keys} ")), text, "{keys}");
    }
    // Another mark after the tone, or the tone taken off, leaves the word open.
    for keys in ["tie16", "ca10"] {
        typed(&mut t, keys);
        assert!(!t.tone_ends_word_before(Key::Char('n')), "{keys}");
        t.reset();
    }
    // Telex tone letters are letters here, and digits are no tone in Telex.
    typed(&mut t, "cos");
    assert!(!t.tone_ends_word_before(Key::Char('n')));
    let mut t = tone_ends(&lists(), false);
    typed(&mut t, "co1");
    assert!(!t.tone_ends_word_before(Key::Char('n')));
}

#[test]
fn a_short_vni_onset_goes_before_a_bracket_typed_for_a_vowel() {
    let settings = Settings {
        input_method: "VNI".to_string(),
        brackets: BracketMode::NonStart,
        short_onsets: true,
        short_finals: true,
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &lists());
    for (keys, word) in [
        ("z][5c", "được"),
        ("j[2", "giờ"),
        ("f][ng2", "phường"),
        ("f][2g", "phường"),
        ("Z][g2", "Đường"),
    ] {
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{word} "));
    }
}

#[test]
fn short_vni_keys_the_user_gave_a_meaning_keep_it() {
    let mut t = vni(true, true, true);
    t.set_macros(Some(&Macros::new(
        [("fa", "một mình"), ("ca1", "ca sáng")],
        true,
    )));
    assert_eq!(typed(&mut t, "fa ah "), "một mình anh ");
    typed(&mut t, "ca1");
    assert!(!t.tone_ends_word_before(Key::Char('n')));
}

#[test]
fn a_macro_goes_on_past_the_word_a_short_final_makes() {
    let macros = Macros::new(
        [
            ("bah1a", "bánh An"),
            ("caskg", "ký"),
            ("banh1a", "X"),
            ("nawmt", "Y"),
        ],
        true,
    );
    let typed_with = |method: &str, short_finals, keys: &str| {
        let mut t = typing(Settings {
            input_method: method.to_string(),
            short_finals,
            ..Settings::default()
        });
        t.set_macros(Some(&macros));
        typed(&mut t, keys)
    };
    assert_eq!(typed_with("VNI", true, "bah1a "), "bánh An ");
    assert_eq!(typed_with("Telex", true, "caskg "), "ký ");
    // Other words are kept, with the setting on or off.
    for (method, keys, text) in [
        ("VNI", "banh1a ", "bánha "),
        ("Telex", "nawmt ", "nămt "),
        ("Telex + VNI", "banh1a ", "bánha "),
    ] {
        for on in [true, false] {
            assert_eq!(typed_with(method, on, keys), text, "{method} {on}: {keys}");
        }
    }
}

#[test]
fn every_word_typed_in_full_in_vni_is_typed_as_before() {
    let (mut on, mut off) = (vni(false, true, false), vni(false, false, false));
    let mut wrong = Vec::new();
    for word in LISTED_WORDS.lines() {
        let keys = vni_keys(word) + " ";
        if typed(&mut on, &keys) != typed(&mut off, &keys) {
            wrong.push(word);
        }
    }
    assert_eq!(wrong, ["ìh", "ảh", "đêh"]);
}

fn all_short(input_method: &str) -> Typing {
    let short = Settings {
        input_method: input_method.to_string(),
        short_finals: true,
        short_onsets: true,
        ..Settings::default()
    };
    Typing::new(&short, &lists())
}

#[test]
fn kg_after_a_short_final_is_a_unit() {
    let mut wrong = Vec::new();
    for (input_method, keys, want) in [
        ("Telex", "caskg ", "caskg "),
        ("VNI", "ca1kg ", "ca1kg "),
        ("VNI", "A1kg ", "A1kg "),
        // A stray key still leaves the word.
        ("Telex", "casckg ", "cáckg "),
        ("Telex", "saksb ", "sáchb "),
        ("Telex", "khoogg ", "khôngg "),
        // Typed in full, the k is no short final.
        ("Telex", "Lawskg ", "Lắkg "),
        ("VNI", "La81kg ", "Lắkg "),
    ] {
        let text = typed(&mut all_short(input_method), keys);
        if text != want {
            wrong.push((keys, text));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn kg_after_a_word_taken_back_keeps_its_marks() {
    for (input_method, word) in [("Telex", "Lắk"), ("VNI", "Lắk")] {
        let mut t = all_short(input_method);
        t.rebuild(word);
        assert_eq!(typed(&mut t, "g "), "Lắkg ", "{input_method}");
    }
}

#[test]
fn backspace_over_a_stray_key_brings_the_short_word_back() {
    let mut wrong = Vec::new();
    for (input_method, keys, want) in [
        ("VNI", "fai39⌫", "phải"),
        ("Telex", "fairb⌫", "phải"),
        ("Telex", "fairbb⌫⌫", "phải"),
        ("Telex", "zuowcjb⌫", "được"),
        ("Telex", "jowfb⌫", "giờ"),
        ("Telex", "Fairb⌫", "Phải"),
        ("Telex", "caskg⌫", "cách"),
        ("Telex", "fairb⌫⌫", "phả"),
        // The keys are those typed, so what they may go on as still works.
        ("Telex", "fairb⌫b", "fairb"),
        ("Telex", "fairn⌫ness", "fairness"),
        ("Telex", "zaws1a⌫⌫k", "đắk"),
        ("Telex", "casb⌫kg⌫", "cách"),
        ("VNI", "ca1b⌫kg⌫", "cách"),
        // An English word goes back to its own letters.
        ("Telex", "fairy⌫", "fair"),
        ("Telex", "fairne⌫⌫", "fair"),
        ("Telex", "zalo⌫⌫", "za"),
        ("Telex", "dogma⌫⌫", "dog"),
    ] {
        let mut t = all_short(input_method);
        typed(&mut t, keys);
        let shown = t.preedit().to_string();
        let text = typed(&mut t, " ");
        if shown != want || text != format!("{want} ") {
            wrong.push((keys, shown, text));
        }
    }
    // A word taken back from the field has no keys to read again.
    let mut t = all_short("Telex");
    typed(&mut t, "fairb ");
    t.rebuild("fairb");
    typed(&mut t, "⌫");
    if t.preedit() != "fair" {
        wrong.push(("fairb", t.preedit().to_string(), String::new()));
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn own_keys_well_past_a_short_final_stay_whole() {
    let mut wrong = Vec::new();
    for (input_method, own) in [("VNI", "bah1ab"), ("Telex", "bahsab"), ("Telex", "saksabc")] {
        let mut t = all_short(input_method);
        t.set_macros(Some(&Macros::new([(own, "ký")], true)));
        let expanded = typed(&mut t, &format!("{own} "));
        if expanded != "ký " {
            wrong.push((own, expanded));
        }
        let short = Settings {
            input_method: input_method.to_string(),
            short_finals: true,
            ..Settings::default()
        };
        let mut t = Typing::new(&short, &lists().with_dictionary_edits(own, ""));
        let kept = typed(&mut t, &format!("{own} "));
        if kept != format!("{own} ") {
            wrong.push((own, kept));
        }
    }
    // Backspace takes the macro apart one key at a time, and it can be typed again.
    for (input_method, own, keys, want) in [
        ("VNI", "bah1a", "bah1a⌫a ", "ký "),
        ("Telex", "fairb", "fairb⌫b ", "ký "),
        ("Telex", "saksab", "saksab⌫ ", "sácha "),
        ("Telex", "saksab", "saksab⌫⌫ ", "sách "),
        ("Telex", "saksab", "saksabc⌫⌫⌫ ", "sách "),
        ("Telex", "saksab", "saksab⌫b ", "ký "),
        ("VNI", "bah1ab", "bah1ab⌫⌫ ", "bánh "),
        ("Telex", "fairab", "fairab⌫⌫ab ", "ký "),
        ("VNI", "tie6g11a", "tie6g11a⌫⌫1a ", "ký "),
        ("Telex", "lawskg", "lawskg ", "ký "),
    ] {
        let mut t = all_short(input_method);
        t.set_macros(Some(&Macros::new([(own, "ký")], true)));
        let text = typed(&mut t, keys);
        if text != want {
            wrong.push((keys, text));
        }
    }
    let mut t = all_short("Telex");
    let both = [("saksab", "ký"), ("saksabc", "tên"), ("saksabcde", "ba")];
    t.set_macros(Some(&Macros::new(both, true)));
    for (keys, want) in [
        ("saksabc ", "tên "),
        ("saksabc⌫ ", "ký "),
        ("saksabc⌫⌫ ", "sácha "),
        ("saksabcde⌫⌫⌫ ", "ký "),
    ] {
        let text = typed(&mut t, keys);
        if text != want {
            wrong.push((keys, text));
        }
    }
    // Until the keys are the macro, a stray one still leaves the word.
    let mut t = all_short("Telex");
    t.set_macros(Some(&Macros::new([("saksabc", "ký")], true)));
    let text = typed(&mut t, "saksab ");
    if text != "sáchab " {
        wrong.push(("saksab", text));
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
