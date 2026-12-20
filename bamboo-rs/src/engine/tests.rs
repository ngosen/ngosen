// SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::nearby::{Slip, WordNear};
use super::*;
use bamboo_core::BracketMode;

pub fn new_test_engine(dict: &[&str], spell_check_with_dicts: bool) -> BambooEngine {
    let dictionary = dict.iter().map(|w| w.to_string()).collect();
    let mut e = BambooEngine::new(
        input_method_by_name("Telex"),
        Arc::new(dictionary),
        Arc::default(),
    );
    e.spell_check_with_dicts = spell_check_with_dicts;
    e
}

pub fn type_keys(e: &mut BambooEngine, keys: &str) {
    for c in keys.chars() {
        e.process_key_event(c as u32, 0);
    }
}

pub fn macro_table(pairs: &[(&str, &str)]) -> Arc<MacroTable> {
    let table = pairs.iter().map(|&(k, v)| (k.to_string(), v.to_string()));
    Arc::new(MacroTable::new(table))
}

/// Chat abbreviations that count nothing until a test turns learning on.
fn shorthand(pairs: &[(&str, &str)]) -> Arc<Shorthand> {
    let table = pairs.iter().map(|&(k, v)| (k.to_string(), v.to_string()));
    Arc::new(Shorthand::new(MacroTable::new(table)))
}

const SHIFT_MASK: u32 = 1 << 0;

/// Checks `s` against a shape such as "dd:dd", where `d` stands for a digit.
fn has_shape(s: &str, shape: &str) -> bool {
    s.chars().count() == shape.chars().count()
        && s.chars()
            .zip(shape.chars())
            .all(|(c, p)| if p == 'd' { c.is_ascii_digit() } else { c == p })
}

#[test]
fn test_determine_macro_case() {
    let cases = [
        ("abc", MacroCase::AllSmall),
        ("ABC", MacroCase::AllCapital),
        ("aBc", MacroCase::NoChange),
        ("Abc", MacroCase::Capitalized),
        ("ABc", MacroCase::NoChange),
        ("Đô", MacroCase::Capitalized),
        ("123", MacroCase::NoChange),
        ("", MacroCase::NoChange),
        ("áộ", MacroCase::AllSmall),
        ("ÁỘ", MacroCase::AllCapital),
    ];
    for (input, want) in cases {
        assert_eq!(
            determine_macro_case(input),
            want,
            "determine_macro_case({input:?})"
        );
    }
}

#[test]
fn test_get_last_rune() {
    assert_eq!(get_last_rune(""), '\0');
    assert_eq!(get_last_rune("abc"), 'c');
    assert_eq!(get_last_rune("tắk"), 'k');
}

#[test]
fn test_in_key_list() {
    let list = ['a', 'w', 's'];
    assert!(in_key_list(&list, 'a'));
    assert!(!in_key_list(&list, 'z'));
    assert!(!in_key_list(&[], 'a'));
}

#[test]
fn test_format_time() {
    assert_eq!(format_time(""), "");
    assert_eq!(format_time("no placeholders"), "no placeholders");
    assert!(has_shape(&format_time("%H:%M"), "dd:dd"));
    assert!(has_shape(&format_time("%d/%m/%Y"), "dd/dd/dddd"));
    let fallback = format_time("%Q");
    assert!(!fallback.is_empty() && fallback != "%Q", "got {fallback:?}");
}

#[test]
fn test_expand_macro() {
    let mut e = new_test_engine(&[], false);
    e.time_format.clear();
    e.date_format.clear();
    assert_eq!(e.expand_macro("VN", "Việt Nam"), "Việt Nam");
    e.auto_capitalize_macro = true;
    assert_eq!(e.expand_macro("vn", "Việt Nam"), "Việt Nam");
    assert_eq!(e.expand_macro("blackpink", "BLACKPINK"), "BLACKPINK");
    assert_eq!(e.expand_macro("kg", "khô gà"), "khô gà");
    assert_eq!(e.expand_macro("VN", "việt nam"), "VIỆT NAM");
    assert_eq!(e.expand_macro("Vn", "Việt Nam"), "Việt Nam");
    assert_eq!(e.expand_macro("Ko", "không"), "Không");
    assert_eq!(e.expand_macro("kO", "không"), "không");
    for (text, want) in [
        ("iPhone", "iPhone"),
        ("iOS", "iOS"),
        ("ßa", "ßa"),
        ("đi", "Đi"),
    ] {
        assert_eq!(e.expand_macro("Ab", text), want, "{text}");
    }
    e.auto_capitalize_macro = false;
    e.time_format = "%H:%M".to_string();
    let now = e.expand_macro("now", "giờ $TIME");
    assert!(now.chars().any(|c| c.is_ascii_digit()), "got {now:?}");
    e.time_format.clear();
    assert_eq!(e.expand_macro("now", "giờ $TIME"), "giờ $TIME");
    e.date_format = "%d/%m/%Y".to_string();
    assert!(e.expand_macro("now", "$DATE").contains('/'));
}

#[test]
fn test_update_preedit_clears_both() {
    let mut e = new_test_engine(&[], false);
    e.output_charset.clear();
    e.preedit_text = "x".to_string();
    e.commit_text = "y".to_string();
    e.update_preedit("");
    assert_eq!(e.preedit_text, "");
    assert_eq!(e.commit_text, "");
}

#[test]
fn test_encode_charsets() {
    // "VNI" and "TCVN3" are not charset names, so the text passes through.
    for cs in ["Unicode", "VNI", "TCVN3"] {
        assert_eq!(encode(cs, "tôi"), "tôi", "encode({cs})");
    }
}

#[test]
fn test_preedit_telex_composition() {
    for (keys, want) in [("aw", "ă"), ("dd", "đ"), ("tooi", "tôi"), ("chaof", "chào")] {
        let mut e = new_test_engine(&[], false);
        type_keys(&mut e, keys);
        assert_eq!(e.preedit_text, want, "type {keys}");
    }
}

#[test]
fn test_word_break_commit() {
    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "chao");
    assert!(e.process_key_event(KEY_SPACE, 0));
    assert_eq!(e.commit_text, "chao ");
    assert_eq!(e.preedit_text, "");
}

#[test]
fn test_auto_restore_dict_mode() {
    let mut e = new_test_engine(&["chào"], true);
    type_keys(&mut e, "chaof");
    assert_eq!(e.preedit_text, "chào");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "chào ", "dict hit");

    let mut e = new_test_engine(&["chào"], true);
    type_keys(&mut e, "chaf");
    assert_eq!(e.preedit_text, "chà");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "chaf ", "dict miss restores the keys");
}

#[test]
fn test_dict_mode_accepts_either_tone_position() {
    let mut e = new_test_engine(&["loá"], true);
    type_keys(&mut e, "loas");
    assert_eq!(e.preedit_text, "lóa");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(
        e.commit_text, "lóa ",
        "old style against a modern-style entry"
    );

    let mut e = new_test_engine(&["thủy"], true);
    e.preeditor
        .set_config(Config::builder().tone_style(ToneStyle::Traditional).build());
    type_keys(&mut e, "thuyr");
    assert_eq!(e.preedit_text, "thuỷ");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(
        e.commit_text, "thuỷ ",
        "modern style against an old-style entry"
    );
}

#[test]
fn test_auto_restore_rules_mode() {
    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "tak");
    assert!(e.must_fallback_to_english(), "tak breaks the rules");
    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "tooi");
    assert!(!e.must_fallback_to_english(), "tooi");
    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "boawjm");
    assert_eq!(e.preedit_text, "boặm");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "boặm ");
}

#[test]
fn test_dd_free_style() {
    let mut e = new_test_engine(&[], true);
    type_keys(&mut e, "dd");
    assert!(!e.must_fallback_to_english(), "dd free style on");
    e.dd_free_style = false;
    assert!(e.must_fallback_to_english(), "dd free style off");
}

#[test]
fn test_auto_non_vn_restore_disabled() {
    let mut e = new_test_engine(&[], true);
    e.auto_non_vn_restore = false;
    type_keys(&mut e, "boawjm");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "boặm ");
}

#[test]
fn test_restore_word_before_digits_with_macros() {
    for (keys, want) in [
        ("Sose2026", "Sose2026 "),
        ("sose2", "sose2 "),
        ("tooi2", "tôi2 "),
        ("2026", "2026 "),
    ] {
        let mut e = new_test_engine(&["tôi"], true);
        e.macro_enabled = true;
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, want, "{keys}");
    }
}

#[test]
fn test_english_word_keeps_a_letter_telex_undid() {
    for word in [
        "issue",
        "sorry",
        "coffee",
        "different",
        "mess",
        "tests",
        "costs",
    ] {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, word);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{word} "));
    }
}

#[test]
fn test_english_word_keeps_its_case() {
    for word in ["Issue", "ISSUE"] {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, word);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{word} "));
    }
}

#[test]
fn test_english_word_is_kept_at_tab_and_enter() {
    for key in [KEY_TAB, KEY_RETURN] {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, "issue");
        e.process_key_event(key, 0);
        assert_eq!(e.commit_text, "issue");
    }
}

#[test]
fn test_doubled_key_still_undoes_a_tone() {
    // How people type an English word that would otherwise take a tone.
    for (keys, shown) in [
        ("tesst", "test"),
        ("besst", "best"),
        ("iss", "is"),
        ("thiss", "this"),
        ("off", "of"),
        ("ass", "as"),
        ("rooom", "room"),
        ("dowwn", "down"),
    ] {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{shown} "), "keys {keys}");
    }
}

#[test]
fn test_doubled_key_still_types_a_capitalized_name() {
    for (keys, shown) in [("Marry", "Mary"), ("Loss", "Los"), ("Less", "Les")] {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{shown} "), "keys {keys}");
    }
    let mut e = new_test_engine(&[], true);
    type_keys(&mut e, "loss");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "loss ");
}

#[test]
fn test_doubled_key_still_types_a_short_word() {
    let mut e = new_test_engine(&[], true);
    type_keys(&mut e, "arr");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "ar ");
}

#[test]
fn test_english_word_with_a_digit_after_it() {
    let mut e = new_test_engine(&[], true);
    e.macro_enabled = true;
    type_keys(&mut e, "issue1");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "issue1 ");
}

#[test]
fn test_english_word_is_kept_when_committed_without_a_break() {
    let mut e = new_test_engine(&[], true);
    type_keys(&mut e, "issue");
    e.commit_preedit();
    assert_eq!(e.commit_text, "issue");

    let mut e = new_test_engine(&[], true);
    type_keys(&mut e, "issue");
    e.process_key_event(KEY_RETURN, CONTROL_MASK);
    assert_eq!(e.commit_text, "issue");
}

#[test]
fn test_english_word_list_needs_auto_restore() {
    let mut e = new_test_engine(&[], true);
    e.auto_non_vn_restore = false;
    type_keys(&mut e, "issue");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "isue ");
}

#[test]
fn test_english_word_list_is_typed_back() {
    for word in ENGLISH_WORDS.lines() {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, word);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{word} "));
    }
}

// Prints what each word in NGOSEN_WORDS shows before its word ends, for misc/gen-english-words.py.
#[test]
#[ignore = "generator input, not a check"]
fn print_shown_words() {
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    for word in std::fs::read_to_string(path).unwrap().lines() {
        let mut e = new_test_engine(&[], true);
        type_keys(&mut e, word);
        println!("SHOWN\t{word}\t{}", e.preedit_text);
    }
}

/// The engine the settings' defaults and the shipped dictionary give.
fn engine_with_default_settings(method: &str) -> BambooEngine {
    let dictionary: Vec<&str> = include_str!("../../../data/dictionaries/vietnamese.cm.dict")
        .lines()
        .collect();
    let mut e = new_test_engine(&dictionary, true);
    // What EngineSetOption builds from the settings' defaults.
    let config = Config::builder()
        .free_tone_marking(true)
        .tone_style(ToneStyle::Traditional)
        .auto_correct(false)
        .w2u_mode(W2uMode::NonStart)
        .bracket_mode(BracketMode::Disabled)
        .build();
    e.preeditor = Engine::with_config(input_method_by_name(method), config);
    e.macro_enabled = true;
    e
}

// Prints the Telex words on each line of NGOSEN_WORDS that a space would retone if they were not
// in english-retone-lookalikes.txt, for misc/gen-english-words.py.
#[test]
#[ignore = "measurement input, not a check"]
fn print_retone_lookalikes() {
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    let mut e = engine_with_default_settings("Telex");
    for word in std::fs::read_to_string(path).unwrap().lines() {
        e.reset();
        type_keys(&mut e, word);
        if let Some(retoned) = e.retoned_word_of(word) {
            println!("LOOKALIKE\t{word}\t{retoned}");
        }
    }
}

// Prints the words on each line of NGOSEN_WORDS that a space would give marks if they were not
// in english-mark-lookalikes.txt, for misc/gen-english-words.py.
#[test]
#[ignore = "measurement input, not a check"]
fn print_mark_lookalikes() {
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    let mut e = engine_with_default_settings("Telex");
    for word in std::fs::read_to_string(path).unwrap().lines() {
        e.reset();
        type_keys(&mut e, word);
        if let Some(marked) = e.auto_marked_word_of(word) {
            println!("LOOKALIKE\t{word}\t{marked}");
        }
    }
}

// Prints what the keys on each line of NGOSEN_WORDS commit when a space ends them, with the
// default settings and dictionary, for misc/check-word-endings.py. NGOSEN_SPACE set to `plain` or
// `fix` loads the keep list as the apps do, and `fix` lets Space fix a kept word as it does in a
// field that can take the rewrite. NGOSEN_TEENCODE=1 turns teencode mode on.
#[test]
#[ignore = "measurement input, not a check"]
fn print_committed_words() {
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    let method = std::env::var("NGOSEN_INPUT_METHOD").unwrap_or_else(|_| "Telex".to_string());
    let space = std::env::var("NGOSEN_SPACE").unwrap_or_default();
    let mut e = engine_with_default_settings(&method);
    e.english_words = shipped_english_words();
    e.teencode = std::env::var("NGOSEN_TEENCODE").is_ok_and(|v| v == "1");
    match space.as_str() {
        "" => {}
        "plain" | "fix" => {
            let words = include_str!("../../../data/keep-words.txt");
            e.keep_guard = Arc::new(words.lines().map(str::to_string).collect());
        }
        other => panic!("NGOSEN_SPACE={other}: expected plain or fix"),
    }
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let keys = line.split('\t').next().unwrap_or_default();
        e.reset();
        type_keys(&mut e, keys);
        e.drop_kept_tail = space == "fix";
        e.process_key_event(KEY_SPACE, 0);
        // Debug format, so a lost or doubled space shows.
        println!("COMMITTED\t{keys}\t{:?}", e.commit_text);
    }
}

/// What `keys` commit when `end` ends the word, with the settings' defaults.
fn committed_with(method: &str, keys: &str, end: u32) -> String {
    let mut e = engine_with_default_settings(method);
    type_keys(&mut e, keys);
    e.process_key_event(end, 0);
    e.commit_text
}

#[test]
fn test_marks_added_to_rimes_that_always_have_them() {
    for (keys, word) in [
        ("benhj", "bệnh"),
        ("luanj", "luận"),
        ("cuops", "cướp"),
        ("khuays", "khuấy"),
        ("quyets", "quyết"),
        ("NGUYENX", "NGUYỄN"),
        ("ddieuf", "điều"),
        ("dieuf", "diều"),
        ("ruouj", "rượu"),
    ] {
        assert_eq!(
            committed_with("Telex", keys, KEY_SPACE),
            format!("{word} "),
            "{keys}"
        );
    }
    // A digit tone in VNI could be a number, and `user` has its tone key between the vowels.
    for (method, keys) in [
        ("VNI", "tien2"),
        ("Telex + VNI", "tien2"),
        ("Telex", "user"),
        ("Telex", "techs"),
        ("Telex", "Hersch"),
    ] {
        assert_eq!(
            committed_with(method, keys, KEY_SPACE),
            format!("{keys} "),
            "{method} {keys}"
        );
    }
    // Sentence punctuation ends a word; a digit, @ or _ may go on with a name or a handle.
    for end in ['.', '"', ')'] {
        assert_eq!(
            committed_with("Telex", "tienf", end as u32),
            format!("tiền{end}"),
            "tienf{end}"
        );
    }
    for end in ['@', '_'] {
        assert_eq!(
            committed_with("Telex", "tuans", end as u32),
            format!("tuans{end}"),
            "tuans{end}"
        );
    }
    // Without spell checking luạn is a valid syllable, but the dictionary still has luận.
    let mut e = engine_with_default_settings("Telex");
    e.spell_check_with_dicts = false;
    type_keys(&mut e, "luanj");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "luận ");
    // Macros keep a digit in the word, so they are off for the digit to end it.
    let mut e = engine_with_default_settings("Telex");
    e.macro_enabled = false;
    type_keys(&mut e, "tuans");
    e.process_key_event('2' as u32, 0);
    assert_eq!(e.commit_text, "tuans2");
}

#[test]
fn test_tone_typed_after_a_final_the_rules_reject() {
    for (keys, word) in [
        ("peks", "pék"),
        ("PEKS", "PÉK"),
        ("ngokj", "ngọk"),
        ("puchs", "púch"),
        ("tehr", "tẻh"),
        ("tringj", "trịng"),
        ("eengf", "ềng"),
    ] {
        assert_eq!(
            committed_with("Telex", keys, KEY_SPACE),
            format!("{word} "),
            "{keys}"
        );
    }
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    type_keys(&mut e, "peks");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "pék ", "with the English list");
    // The last s of hursts undoes the tone its r put on, so it must not put one back.
    for keys in ["hursts", "Burnss", "barff", "sends", "peksx"] {
        let text = committed_with("Telex", keys, KEY_SPACE);
        assert_eq!(without_tones(&text.to_lowercase()).1, 0, "{keys}: {text}");
    }
    assert_eq!(committed_with("Telex", "tehr", '.' as u32), "tẻh.");
    assert_eq!(committed_with("Telex", "peks", KEY_RETURN), "pék");
    // EHR is an English abbreviation as well as the keys of ẻh.
    for keys in ["ehr", "EHR"] {
        assert_eq!(committed_with("Telex", keys, KEY_SPACE), format!("{keys} "));
    }
    assert_eq!(committed_with("Telex", "peks", '@' as u32), "peks@");
}

#[test]
fn test_tone_changed_after_final_consonant() {
    for (keys, word) in [
        ("dduoxwcj", "được"),
        ("DDUOXWCJ", "ĐƯỢC"),
        ("Dduoxwcj", "Được"),
        ("thwxcs", "thức"),
        ("dduowcxj", "được"),
        ("mootxj", "một"),
        ("hocxj", "học"),
    ] {
        assert_eq!(
            committed_with("Telex", keys, KEY_SPACE),
            format!("{word} "),
            "{keys}"
        );
        assert_eq!(
            committed_with("Telex", keys, ',' as u32),
            format!("{word},"),
            "{keys}"
        );
        assert_eq!(committed_with("Telex", keys, KEY_RETURN), word, "{keys}");
    }
    for (keys, word) in [
        ("d9uo37c5", "được"),
        ("d9uo7c35", "được"),
        ("mo6t45", "một"),
    ] {
        assert_eq!(
            committed_with("VNI", keys, KEY_SPACE),
            format!("{word} "),
            "{keys}"
        );
    }
}

#[test]
fn test_tone_change_keeps_other_words() {
    for keys in [
        "hists",
        "carr",
        "parts",
        "texts",
        "nextjs",
        "expressjs",
        "sexxts",
    ] {
        let shown = committed_with("Telex", keys, KEY_SPACE);
        assert!(shown.is_ascii(), "{keys} gave {shown}");
    }
    assert_eq!(committed_with("Telex", "chuwaxs", KEY_SPACE), "chứa ");
    assert_eq!(committed_with("Telex", "dduowcj", KEY_SPACE), "được ");
}

// Misspelt dictionary entries made these keys commit the misspelling instead of the keys typed.
#[test]
fn test_misspelt_words_commit_the_keys() {
    let wrong: Vec<String> = [
        "moot",
        "nhieet",
        "bieet",
        "vieec",
        "luwc",
        "coot",
        "teet",
        "laap",
        "tienr",
        "khyeenr",
        "quuyeets",
        "tryeenf",
        "nghoeof",
        "ngeof",
        "ngeechj",
        "ngetj",
        "geenhf",
        "nghieenh",
        "ngiuj",
        "gems",
        "nghueechs",
    ]
    .iter()
    .filter_map(|keys| {
        let shown = committed_with("Telex", keys, KEY_SPACE);
        (shown != format!("{keys} ")).then(|| format!("{keys} gave {shown:?}"))
    })
    .collect();
    assert!(wrong.is_empty(), "{} wrong: {wrong:?}", wrong.len());
}

#[test]
fn test_tone_change_needs_dictionary_word_without_spell_check() {
    for (keys, want) in [
        ("ports", "ports "),
        ("gifts", "gifts "),
        ("dduoxwcj", "được "),
    ] {
        let mut e = engine_with_default_settings("Telex");
        e.spell_check_with_dicts = false;
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, want, "{keys}");
    }
}

#[test]
fn test_english_word_list_is_typed_back_with_default_settings() {
    let mut e = engine_with_default_settings("Telex");
    for word in ENGLISH_WORDS.lines() {
        e.reset();
        type_keys(&mut e, word);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{word} "));
    }
}

// Gõ Sen keeps the shown word on these keys, so Preedit must too.
#[test]
fn test_tone_change_waits_for_space_or_enter() {
    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "dduoxwcj");
    assert!(e.preedit_text.is_ascii(), "{}", e.preedit_text);
    e.commit_preedit();
    assert!(e.commit_text.is_ascii(), "{}", e.commit_text);
    assert!(committed_with("Telex", "dduoxwcj", KEY_TAB).is_ascii());
    assert!(
        committed_with("Telex", "dduoxwcj", 0xff1b).is_ascii(),
        "Escape"
    );
}

#[test]
fn test_tone_change_needs_free_marking_and_restore() {
    for off in [
        |e: &mut BambooEngine| e.auto_non_vn_restore = false,
        |e: &mut BambooEngine| {
            let config = Config {
                free_tone_marking: false,
                ..e.preeditor.config()
            };
            e.preeditor = Engine::with_config(input_method_by_name("Telex"), config);
        },
    ] {
        let mut e = engine_with_default_settings("Telex");
        off(&mut e);
        type_keys(&mut e, "dduoxwcj");
        e.process_key_event(KEY_SPACE, 0);
        assert_ne!(e.commit_text, "được ");
    }
}

#[test]
fn test_retone_lookalikes_are_listed_once_in_order() {
    let words: Vec<&str> = ENGLISH_RETONE_LOOKALIKES.lines().collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    for word in words {
        assert!(
            committed_with("Telex", word, KEY_SPACE).is_ascii(),
            "{word}"
        );
        let mut e = engine_with_default_settings("Telex");
        type_keys(&mut e, word);
        assert!(
            e.retoned_word_of(word).is_some() || e.late_tone_word_of(word).is_some(),
            "{word} is not typed like a retone"
        );
    }
}

#[test]
fn test_mark_lookalikes_are_listed_once_in_order() {
    let words: Vec<&str> = ENGLISH_MARK_LOOKALIKES.lines().collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    for word in words {
        assert_eq!(committed_with("Telex", word, KEY_SPACE), format!("{word} "));
        let mut e = engine_with_default_settings("Telex");
        type_keys(&mut e, word);
        assert!(
            e.auto_marked_word_of(word).is_some(),
            "{word} would not get marks anyway"
        );
    }
}

#[test]
fn test_to_upper() {
    let mut e = new_test_engine(&[], false);
    assert_eq!(e.to_upper('b'), 'b');
    assert_eq!(e.to_upper('['), '[', "bracket mode off");
    let config = Config {
        bracket_mode: BracketMode::Everywhere,
        ..e.preeditor.config()
    };
    e.preeditor.set_config(config);
    for (input, want) in [('[', '{'), (']', '}'), ('{', '['), ('}', ']')] {
        assert_eq!(e.to_upper(input), want, "to_upper({input})");
    }
}

#[test]
fn test_backspace() {
    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "aw");
    assert!(e.process_key_event(KEY_BACKSPACE, 0));
    assert_eq!((e.commit_text.as_str(), e.preedit_text.as_str()), ("", ""));

    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "chao");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "cha");

    let mut e = new_test_engine(&[], false);
    assert!(!e.process_key_event(KEY_BACKSPACE, 0), "empty engine");
}

#[test]
fn test_tab_macro_expansion() {
    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("vn", "Việt Nam")]);
    type_keys(&mut e, "vn");
    assert!(e.process_key_event(KEY_TAB, 0));
    assert_eq!(e.commit_text, "Việt Nam");

    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("vn", "Việt Nam")]);
    type_keys(&mut e, "xx");
    assert!(!e.process_key_event(KEY_TAB, 0), "no macro match");
    assert_eq!(e.commit_text, "xx");
}

#[test]
fn enter_commits_macro_expansion() {
    // Enter still goes to the app, after the expansion.
    for enter in [KEY_RETURN, KEY_KP_ENTER] {
        let mut e = new_test_engine(&[], false);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("dc", "được")]);
        type_keys(&mut e, "dc");
        assert!(!e.process_key_event(enter, 0));
        assert_eq!(e.commit_text, "được");
    }

    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("dc", "được")]);
    type_keys(&mut e, "xx");
    assert!(!e.process_key_event(KEY_RETURN, 0));
    assert_eq!(e.commit_text, "xx", "no macro match");

    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("dc", "được")]);
    type_keys(&mut e, "dc");
    assert!(!e.process_key_event(KEY_RETURN, CONTROL_MASK));
    assert_eq!(e.commit_text, "dc", "Ctrl+Enter keeps the typed text");
}

#[test]
fn backspace_deletes_digit_in_macro_mode() {
    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    type_keys(&mut e, "xij1");
    assert_eq!(e.preedit_text, "xị1");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "xị");
    type_keys(&mut e, "1n");
    assert_eq!(e.preedit_text, "xị1n");
}

#[test]
fn a_macro_for_keys_shown_as_typed_expands_at_tab_and_enter() {
    // `rose` shows as typed while its keys compose `roé`; Space looks up what shows, so must these.
    for key in [KEY_SPACE, KEY_TAB, KEY_RETURN] {
        let mut e = new_test_engine(&["rose"], true);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("rose", "X")]);
        type_keys(&mut e, "rose");
        assert_eq!(e.get_preedit_string(), "rose");
        e.process_key_event(key, 0);
        assert!(
            e.commit_text.starts_with('X'),
            "{key:#x}: {:?}",
            e.commit_text
        );
    }
}

#[test]
fn tab_expands_digit_macro() {
    // Digits end the crate's syllable, so the macro key spans committed text.
    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("123", "Mixed Case")]);
    type_keys(&mut e, "123");
    assert!(e.process_key_event(KEY_TAB, 0));
    assert_eq!(e.commit_text, "Mixed Case");
}

#[test]
fn test_tab_time_macro() {
    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    // Macro keys match the composed text: "now" composes to "nơ".
    e.macro_table = macro_table(&[("nơ", "$TIME giờ")]);
    e.time_format = "%H:%M".to_string();
    type_keys(&mut e, "now");
    e.process_key_event(KEY_TAB, 0);
    let time = e.commit_text.strip_suffix(" giờ").unwrap_or_default();
    assert!(has_shape(time, "dd:dd"), "got {:?}", e.commit_text);
}

/// An engine as the apps set it up, expanding the shipped chat abbreviations.
fn shorthand_engine(method: &str) -> BambooEngine {
    let mut e = engine_with_default_settings(method);
    e.english_words = shipped_english_words();
    let pairs: Vec<_> = include_str!("../../../data/chat-shorthand.tsv")
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    e.shorthand = shorthand(&pairs);
    e
}

#[test]
fn the_first_abbreviation_expanded_is_held_for_the_front_end() {
    for (keys, want) in [("ko ", ("ko", "không")), ("Dc.", ("Dc", "Được"))] {
        let mut e = shorthand_engine("Telex");
        e.shorthand.await_use();
        type_keys(&mut e, "toi ");
        assert_eq!(e.shorthand.take_first_use(), None, "{keys}");
        type_keys(&mut e, keys);
        type_keys(&mut e, "dc ");
        let first = Some((want.0.to_string(), want.1.to_string()));
        assert_eq!(e.shorthand.take_first_use(), first, "{keys}");
    }

    let mut e = shorthand_engine("Telex");
    e.shorthand.await_use();
    type_keys(&mut e, "ko");
    e.process_key_event(KEY_RETURN, 0);
    let first = Some(("ko".to_string(), "không".to_string()));
    assert_eq!(e.shorthand.take_first_use(), first);

    let mut e = shorthand_engine("Telex");
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("ko", "khong co")]);
    e.shorthand.await_use();
    type_keys(&mut e, "ko ");
    assert_eq!(e.shorthand.take_first_use(), None);
}

#[test]
fn shorthand_expands_at_a_word_end() {
    for (keys, want) in [
        ("ko ", "không "),
        ("Ko ", "Không "),
        ("hnay?", "hôm nay?"),
        ("tq,", "Trung Quốc,"),
        ("Tq ", "Trung Quốc "),
        ("ddc ", "được "),
        ("Ddc ", "Được "),
    ] {
        let mut e = shorthand_engine("Telex");
        type_keys(&mut e, keys);
        assert_eq!(e.commit_text, want, "{keys}");
    }
}

#[test]
fn shorthand_in_capitals_stays_as_typed() {
    for (keys, want) in [
        ("KO ", "KO "),
        ("kO ", "kO "),
        ("TQ ", "TQ "),
        ("DDC ", "ĐC "),
    ] {
        let mut e = shorthand_engine("Telex");
        type_keys(&mut e, keys);
        assert_eq!(e.commit_text, want, "{keys}");
    }
}

#[test]
fn every_shipped_abbreviation_can_be_typed() {
    for (method, d_stroke) in [("Telex", "dd"), ("VNI", "d9")] {
        let mut e = shorthand_engine(method);
        for line in include_str!("../../../data/chat-shorthand.tsv").lines() {
            let (key, text) = line.split_once('\t').unwrap();
            for end in [' ', '.', ',', '?'] {
                e.reset();
                type_keys(&mut e, &key.replace('đ', d_stroke));
                e.process_key_event(end as u32, 0);
                assert_eq!(e.commit_text, format!("{text}{end}"), "{method} {key}");
            }
        }
    }
}

#[test]
fn shorthand_leaves_a_longer_own_macro_reachable() {
    for (method, keys) in [("Telex", "ddagw "), ("VNI", "d9agw ")] {
        let mut e = shorthand_engine(method);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("đagw", "working")]);
        type_keys(&mut e, keys);
        assert_eq!(e.commit_text, "working ", "{method}");
    }
}

/// What the front end does on Backspace right after an expansion: the field shows `key` again and
/// the word reopens.
fn take_back(e: &mut BambooEngine, key: &str) {
    assert_eq!(e.dropped_word, key);
    e.pull_commit();
    e.reopen_committed(key);
    assert_eq!(e.get_preedit_string(), key);
}

#[test]
fn backspace_gives_an_abbreviation_back() {
    for (keys, key) in [("ko ", "ko"), ("Hnay ", "Hnay"), ("ddag ", "đag")] {
        let mut e = shorthand_engine("Telex");
        type_keys(&mut e, keys);
        take_back(&mut e, key);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{key} "), "the key taken back stays");
        type_keys(&mut e, keys);
        assert_ne!(e.commit_text, keys, "the next one expands again");
    }
}

#[test]
fn a_key_given_back_stays_when_its_word_is_reopened() {
    let mut e = shorthand_engine("Telex");
    type_keys(&mut e, "ko ");
    take_back(&mut e, "ko");
    e.process_key_event(KEY_SPACE, 0);
    e.pull_commit();
    assert!(!e.process_key_event(KEY_BACKSPACE, 0));
    e.reopen_committed("ko");
    e.process_key_event('.' as u32, 0);
    assert_eq!(e.commit_text, "ko.");
}

#[test]
fn an_abbreviation_kept_as_typed_stays_so() {
    let mut e = shorthand_engine("Telex");
    e.shorthand.keep_as_typed("ko").unwrap();
    type_keys(&mut e, "ko ");
    assert_eq!(e.commit_text, "ko ");
    type_keys(&mut e, "dc ");
    assert_eq!(e.commit_text, "được ", "the others still expand");
}

#[test]
fn an_abbreviation_ended_by_punctuation_is_not_given_back() {
    let mut e = shorthand_engine("Telex");
    type_keys(&mut e, "ko,");
    assert_eq!(e.commit_text, "không,");
    assert_eq!(e.dropped_word, "");
}

#[test]
fn an_own_macro_is_not_given_back() {
    let mut e = shorthand_engine("Telex");
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("ko", "kansas")]);
    type_keys(&mut e, "ko ");
    assert_eq!(e.commit_text, "kansas ");
    assert_eq!(e.dropped_word, "");
}

#[test]
fn shorthand_is_off_without_a_table() {
    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "ko ");
    assert_eq!(e.commit_text, "ko ");
}

#[test]
fn own_macro_wins_over_shorthand() {
    let mut e = shorthand_engine("Telex");
    e.macro_table = macro_table(&[("ko", "Kansas")]);
    type_keys(&mut e, "ko ");
    assert_eq!(e.commit_text, "Kansas ");

    // The abbreviations do not need the user's macros turned on.
    e.macro_enabled = false;
    type_keys(&mut e, "ko ");
    assert_eq!(e.commit_text, "không ");
}

#[test]
fn enter_commits_shorthand_and_tab_does_not() {
    let mut e = shorthand_engine("Telex");
    type_keys(&mut e, "ko");
    assert!(!e.process_key_event(KEY_RETURN, 0));
    assert_eq!(e.commit_text, "không");

    let mut e = shorthand_engine("Telex");
    type_keys(&mut e, "ko");
    assert!(!e.process_key_event(KEY_TAB, 0), "Tab goes to the app");
    assert_eq!(e.commit_text, "ko");
}

#[test]
fn a_command_line_expands_shorthand_only_at_space() {
    for (keys, want) in [
        ("ko ", "không "),
        ("ko.", "ko."),
        ("ko/", "ko/"),
        ("dc ", "dc "),
        ("Vk ", "Vk "),
    ] {
        let mut e = shorthand_engine("Telex");
        e.in_shell = true;
        type_keys(&mut e, keys);
        assert_eq!(e.commit_text, want, "{keys}");
    }

    let mut e = shorthand_engine("Telex");
    e.in_shell = true;
    type_keys(&mut e, "ko");
    e.process_key_event(KEY_RETURN, 0);
    assert_eq!(e.commit_text, "ko");

    let mut e = shorthand_engine("Telex");
    e.in_shell = true;
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("dc", "da co")]);
    type_keys(&mut e, "dc.");
    assert_eq!(
        e.commit_text, "da co.",
        "a user's own macro is theirs to keep"
    );
}

fn shell_fixing_engine(on: bool) -> BambooEngine {
    let mut e = shorthand_engine("Telex");
    e.in_shell = true;
    if on {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
        let table = timsen::Table::open(path).unwrap();
        let dictionary = timsen::Dictionary::new(Arc::new(table));
        e.shell_fixing = Some(Arc::new(std::sync::Mutex::new(dictionary)));
    }
    e
}

#[test]
fn a_command_line_fixes_only_keys_swapped_or_one_too_many_and_adds_no_marks() {
    let committed = |on: bool, keys: &str| {
        let mut e = shell_fixing_engine(on);
        type_keys(&mut e, keys);
        e.commit_text.clone()
    };
    for (keys, want) in [
        ("xin hcaof ", "chào "),
        ("toi khoong beiets ", "biết "),
        ("suwar loioix ", "lỗi "),
        ("vieetj Nma ", "Nam "),
        ("hocj snih ", "sinh "),
        ("nawmf retne ", "trên "),
        // là, làm and mà are each one slip away, and nothing comes before to choose.
        ("lmaf ", "lmaf "),
        // The fix would need marks no key typed: thấy.
        ("tooi tahy ", "tahy "),
        ("chucs mnug ", "mnug "),
        ("cos tehe ", "tehe "),
        ("ddi hcoj ", "hcoj "),
        ("less ", "less "),
        ("XIN HCAOF ", "HCAOF "),
        // A key typed twice is meant: looix would be lỗi.
        ("suwar looiix ", "looiix "),
        // Only words a space ends are what came before.
        ("xin/hcaof ", "hcaof "),
    ] {
        assert_eq!(committed(true, keys), want, "{keys}");
    }
    assert_ne!(
        committed(false, "xin hcaof "),
        "chào ",
        "only when it is on"
    );
    assert_eq!(
        committed(true, "xin hcaof."),
        committed(false, "xin hcaof."),
        "only at Space"
    );
}

#[test]
fn backspace_right_after_a_slip_fixed_on_a_command_line_gives_the_keys_back() {
    let mut e = shell_fixing_engine(true);
    type_keys(&mut e, "xin hcaof ");
    assert_eq!(e.commit_text, "chào ");
    take_back(&mut e, "hcaof");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "hcaof ", "taken back stays");
}

#[test]
fn a_command_line_slip_fix_keeps_keys_other_than_letters() {
    for (keys, want) in [
        // Replaying the keys commits xx1 early; the fix must not drop it.
        ("xin xx1chaof ", "xx1chào "),
        // A word with a digit is not one that came before.
        ("xin9 hcaof ", "hcaof "),
    ] {
        let mut e = shell_fixing_engine(true);
        e.macro_enabled = true;
        type_keys(&mut e, keys);
        let plain = {
            let mut e = shell_fixing_engine(false);
            e.macro_enabled = true;
            type_keys(&mut e, keys);
            e.commit_text.clone()
        };
        assert_eq!(e.commit_text, plain, "{keys} (want {want})");
    }
}

#[test]
fn a_command_line_word_glued_to_a_key_passed_on_is_not_fixed() {
    // With macros off the engine passes a digit on, so the word after it starts on its own.
    let committed = |keys: &str| {
        let mut e = shell_fixing_engine(true);
        e.macro_enabled = false;
        type_keys(&mut e, keys);
        e.commit_text.clone()
    };
    assert_eq!(committed("xin hcaof "), "chào ");
    assert_eq!(committed("xin 9hcaof "), "hcaof ");
    assert_eq!(committed("9 xin hcaof "), "chào ", "a space between");
    assert_eq!(committed("9xin hcaof "), "chào ", "a word between");
}

#[test]
fn a_command_line_word_kept_and_reopened_is_not_fixed_on_the_next_space() {
    let mut e = shell_fixing_engine(true);
    type_keys(&mut e, "tooi xin hcaof ");
    assert_eq!(e.commit_text, "hcaof ");
    e.pull_commit();
    e.reopen_committed("hcaof");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "hcaof ");
}

#[test]
fn test_can_process_key() {
    let e = new_test_engine(&[], false);
    for kv in [KEY_SPACE, KEY_BACKSPACE, ',' as u32, 'a' as u32, 'w' as u32] {
        assert!(e.can_process_key(kv), "can_process_key({kv})");
    }
    // Not a letter, not punctuation, not a Vietnamese letter.
    assert!(!e.can_process_key('€' as u32));
}

#[test]
fn test_super_shortcut_goes_to_app() {
    let mut e = new_test_engine(&[], false);
    type_keys(&mut e, "Loi");
    // Super+Q with Num Lock on, as fcitx5 reports it.
    assert!(!e.process_key_event('q' as u32, MOD4_MASK | (1 << 4)));
    assert!(!e.process_key_event('w' as u32, MOD4_MASK));
    assert_eq!(
        e.commit_text, "Loi",
        "the word is committed, as before Ctrl"
    );
    assert_eq!(e.get_preedit_string(), "");
}

#[test]
fn test_is_valid_state() {
    assert!(BambooEngine::is_valid_state(0));
    assert!(BambooEngine::is_valid_state(SHIFT_MASK), "shift is allowed");
    for mask in [
        CONTROL_MASK,
        MOD1_MASK,
        MOD4_MASK,
        IGNORED_MASK,
        SUPER_MASK,
        HYPER_MASK,
        META_MASK,
    ] {
        assert!(!BambooEngine::is_valid_state(mask), "mask {mask}");
    }
}

#[test]
fn test_english_number_w2u_in_macro_mode() {
    let mut e = new_test_engine(&[], false);
    e.macro_enabled = true;
    type_keys(&mut e, "qwen2");
    assert_eq!(e.preedit_text, "qwen2");
    e.commit_preedit_and_reset(String::new());
    type_keys(&mut e, "new1");
    assert_eq!(e.preedit_text, "new1");
}

#[test]
fn test_word_before_digits_shown_as_typed() {
    let mut e = engine_with_default_settings("Telex");
    let mut shown = Vec::new();
    for key in "suoos2026".chars() {
        e.process_key_event(key as u32, 0);
        shown.push(e.preedit_text.clone());
    }
    assert_eq!(
        shown,
        [
            "s",
            "su",
            "suo",
            "suô",
            "suố",
            "suoos2",
            "suoos20",
            "suoos202",
            "suoos2026"
        ]
        .map(String::from)
    );
}

#[test]
fn test_non_dictionary_prefix_shown_as_typed() {
    let mut e = engine_with_default_settings("Telex");
    let mut shown = Vec::new();
    for key in "roses".chars() {
        e.process_key_event(key as u32, 0);
        shown.push(e.preedit_text.clone());
    }
    assert_eq!(shown, ["r", "ro", "ró", "rose", "roses"].map(String::from));
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "roses ");

    for (keys, want) in [
        ("rose", "rose"),
        ("Sose2026", "Sose2026"),
        ("more", "more"),
        ("case", "case"),
        ("cases", "cases"),
        ("house", "house"),
        ("moses", "moses"),
        ("poisson", "poisson"),
        ("lose", "loé"),
        ("khuyr", "khuỷ"),
        ("khuyru", "khuỷu"),
        ("tienf", "tièn"),
    ] {
        let mut e = engine_with_default_settings("Telex");
        type_keys(&mut e, keys);
        assert_eq!(e.preedit_text, want, "{keys}");
    }
}

#[test]
fn test_backspace_keeps_non_dictionary_prefix_as_typed() {
    // As for a word in the English list: Backspace takes the last key shown, and the next key
    // decides the marks.
    for (method, keys, backspaces, shown, spaced, typed_on, then) in [
        ("Telex", "Sose", 1, "Sos", "Sos ", "t", "Sót"),
        ("Telex", "Sose", 2, "So", "So ", "s", "Só"),
        ("VNI", "ro1e", 1, "ro1", "ro1 ", "t", "rót"),
    ] {
        let label = format!("{method} {keys} + {backspaces} Backspace");
        let mut e = engine_with_default_settings(method);
        type_keys(&mut e, keys);
        for _ in 0..backspaces {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        assert_eq!(e.preedit_text, shown, "{label}");
        let mut next = engine_with_default_settings(method);
        type_keys(&mut next, keys);
        for _ in 0..backspaces {
            next.process_key_event(KEY_BACKSPACE, 0);
        }
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, spaced, "{label}, Space");
        type_keys(&mut next, typed_on);
        assert_eq!(next.preedit_text, then, "{label}, {typed_on}");
    }
}

#[test]
fn test_repeated_tone_key_keeps_a_macro() {
    let mut e = engine_with_default_settings("Telex");
    e.macro_table = macro_table(&[("roes", "X")]);
    type_keys(&mut e, "roess");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "X ");
}

#[test]
fn test_vietnamese_word_before_digits_keeps_its_marks() {
    for (keys, want) in [
        ("tooi2", "tôi2"),
        ("as2", "á2"),
        ("off2", "of2"),
        ("2026", "2026"),
    ] {
        let mut e = engine_with_default_settings("Telex");
        type_keys(&mut e, keys);
        assert_eq!(e.preedit_text, want, "{keys}");
    }
}

#[test]
fn test_digit_restore_follows_the_space_rules() {
    let mut e = engine_with_default_settings("Telex");
    e.auto_non_vn_restore = false;
    type_keys(&mut e, "Sose2");
    assert_eq!(e.preedit_text, "Soé2", "restore off");

    let mut e = engine_with_default_settings("Telex");
    e.macro_table = macro_table(&[("soé2", "x")]);
    type_keys(&mut e, "Sose2");
    assert_eq!(e.preedit_text, "Soé2", "macro key");

    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "Sose2a");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "Soé2a ", "letters after the digits");
}

#[test]
fn test_backspace_keeps_word_shown_as_typed() {
    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "Sose2");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "Sose");
    e.process_key_event('2' as u32, 0);
    assert_eq!(e.preedit_text, "Sose2");

    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "ban2");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_keys(&mut e, "s");
    assert_eq!(e.preedit_text, "bán", "a plain word still takes a tone");

    // The app keeps the marks it shows, so they stay until the next key.
    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "Sose2a");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "Soé2");
    e.process_key_event('6' as u32, 0);
    assert_eq!(e.preedit_text, "Sose26");
}

#[test]
fn test_backspace_keeps_typed_part_before_digit() {
    for (keys, want) in [
        ("thuwcx2tooi2", "thuwcx2tôi"),
        ("considered2tooi2", "considered2tôi"),
        ("tooi2tooi2", "tôi2tôi"),
    ] {
        let mut e = engine_with_default_settings("Telex");
        type_keys(&mut e, keys);
        e.process_key_event(KEY_BACKSPACE, 0);
        assert_eq!(e.preedit_text, want, "{keys} + Backspace");
    }
}

#[test]
fn test_word_before_digits_shown_as_space_commits() {
    for keys in ["tooi2Sose2", "Sose2tooi2", "Sose2a", "dd2"] {
        let mut shown = engine_with_default_settings("Telex");
        type_keys(&mut shown, keys);
        let mut spaced = engine_with_default_settings("Telex");
        type_keys(&mut spaced, keys);
        spaced.process_key_event(KEY_SPACE, 0);
        assert_eq!(
            format!("{} ", shown.preedit_text),
            spaced.commit_text,
            "{keys}"
        );
    }
}

#[test]
fn test_reopened_word_before_digits_backspaces_as_shown() {
    let mut e = engine_with_default_settings("Telex");
    e.rebuild_from_text("Sose2026");
    assert_eq!(e.preedit_text, "Sose2026");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "Sose202");
}

#[test]
fn test_reopened_word_keeps_its_marks_when_a_digit_is_deleted() {
    let mut e = engine_with_default_settings("Telex");
    e.rebuild_from_text("tôi2");
    assert_eq!(e.preedit_text, "tôi2");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "tôi");
}

/// The English list the apps load next to the dictionary.
fn shipped_english_words() -> Arc<WordList> {
    let words = include_str!("../../../data/english-common.txt");
    Arc::new(words.lines().map(str::to_string).collect())
}

#[test]
fn test_shipped_lists_keep_doubled_keys_and_names() {
    for (keys, shown) in [
        ("tesst", "test"),
        ("iss", "is"),
        ("off", "of"),
        ("ass", "as"),
        ("suss", "sus"),
        ("Marry", "Mary"),
        ("Loss", "Los"),
        ("cross", "cross"),
        ("dds", "đs"),
        ("draw", "draw"),
        ("drawng", "drăng"),
        ("ploong", "plông"),
        ("grats", "grát"),
        ("slinf", "slìn"),
        ("sreepoocs", "srêpốc"),
    ] {
        let mut e = engine_with_default_settings("Telex");
        e.english_words = shipped_english_words();
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{shown} "), "keys {keys}");
    }
}

#[test]
fn test_shipped_dictionary_has_place_and_ethnic_names() {
    for (keys, shown) in [
        ("ddakroong", "đakrông"),
        ("mnoong", "mnông"),
        ("kmawl", "kmăl"),
        ("knoops", "knốp"),
    ] {
        let mut e = engine_with_default_settings("Telex");
        e.english_words = shipped_english_words();
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{shown} "), "keys {keys}");
    }
}

#[test]
fn test_english_keys_keep_a_doubled_tone_key_after_a_name() {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    type_keys(&mut e, "grass");
    assert_eq!(e.preedit_text, "grass");
    for word in ["jussive", "justs"] {
        let mut e = engine_with_english(&[word]);
        type_keys(&mut e, word);
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.commit_text, format!("{word} "));
    }
}

#[test]
fn test_backspace_into_a_name_keeps_what_the_app_shows() {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    type_keys(&mut e, "grats");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "grá");
    type_keys(&mut e, "t");
    assert_eq!(e.preedit_text, "grát");
}

#[test]
fn test_handle_keys_do_not_end_a_name() {
    for (keys, end) in [("croo", '@'), ("croo", '_')] {
        let mut e = engine_with_default_settings("Telex");
        e.english_words = shipped_english_words();
        type_keys(&mut e, keys);
        e.process_key_event(end as u32, 0);
        assert_eq!(e.commit_text, format!("{keys}{end}"));
    }
}

#[test]
fn test_dictionary_names_need_an_english_list() {
    let mut e = engine_with_default_settings("Telex");
    type_keys(&mut e, "draw");
    assert_eq!(e.preedit_text, "draw");
    e.reset();
    type_keys(&mut e, "broom");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "broom ");
}

#[test]
fn test_enter_keeps_english_keys_that_spell_no_name() {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    type_keys(&mut e, "gras");
    e.process_key_event(KEY_RETURN, 0);
    assert_eq!(e.commit_text, "gras");
}

#[test]
fn test_z_still_removes_the_tone_of_a_name() {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    type_keys(&mut e, "grasz");
    assert_eq!(e.preedit_text, "gra");
}

#[test]
fn test_dictionary_names_need_spell_checking() {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    e.spell_check_with_dicts = false;
    type_keys(&mut e, "ploo");
    assert_eq!(e.preedit_text, "ploo");
    type_keys(&mut e, "ng");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "ploong ");
}

#[test]
fn test_dictionary_prefix_keeps_typed_marks() {
    let dictionary: Dictionary = ["plông", "nêu"].into_iter().map(String::from).collect();
    assert!(dictionary.starts_word("plo"));
    assert!(dictionary.starts_word("plô"));
    assert!(!dictionary.starts_word("plơ"));
    assert!(dictionary.starts_word("ne"));
    assert!(!dictionary.starts_word("neư"));
    let dictionary: Dictionary = ["grát", "crông"].into_iter().map(String::from).collect();
    assert!(dictionary.starts_word("grat"));
    assert!(dictionary.starts_word("grá"));
    assert!(!dictionary.starts_word("grà"));
    assert!(!dictionary.starts_word("cró"));
}

#[test]
fn test_dictionary_prefix_waits_for_english_keys_to_end() {
    let mut e = engine_with_english(&["draw", "drawn"]);
    type_keys(&mut e, "draw");
    assert_eq!(e.preedit_text, "draw");
    type_keys(&mut e, "n");
    assert_eq!(e.preedit_text, "drawn");
    type_keys(&mut e, "g");
    assert_eq!(e.preedit_text, "drăng");
    e.reset();
    type_keys(&mut e, "ploo");
    assert_eq!(e.preedit_text, "plô");
}

#[test]
fn test_name_ends_as_composed_when_keys_only_start_english() {
    let mut e = engine_with_english(&["canoodle", "draw"]);
    type_keys(&mut e, "canoo");
    assert_eq!(e.preedit_text, "canoo");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "canô ");
    e.reset();
    type_keys(&mut e, "canoo");
    e.process_key_event(KEY_RETURN, 0);
    assert_eq!(e.commit_text, "canô");
    e.reset();
    type_keys(&mut e, "draw");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.commit_text, "draw ");
}

fn engine_with_english(words: &[&str]) -> BambooEngine {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = Arc::new(words.iter().map(|w| w.to_string()).collect());
    e
}

#[test]
fn test_backspace_keeps_english_keys_as_typed() {
    // `ar` alone composes ả; the app still shows the keys of `are` minus one.
    let mut e = engine_with_english(&["are", "perl"]);
    type_keys(&mut e, "are");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "ar");

    let mut e = engine_with_english(&["are", "perl"]);
    type_keys(&mut e, "Perl");
    e.process_key_event(KEY_BACKSPACE, 0);
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "Pe");
}

#[test]
fn test_backspace_composes_keys_that_are_not_english() {
    let mut e = engine_with_english(&["are", "perl"]);
    type_keys(&mut e, "dduoxwc");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "đưỡ");
    assert!(!e.shown_as_typed());
}

#[test]
fn test_backspace_after_a_d_keeps_the_stroke() {
    // The last d takes the stroke off đ while the keys are shown as typed (#202).
    for (keys, left) in [
        ("dduowjcd", "được"),
        ("Dduowjcd", "Được"),
        ("ddeerd", "để"),
        ("ddiajd", "địa"),
    ] {
        let mut e = engine_with_english(&["are", "perl"]);
        type_keys(&mut e, keys);
        assert!(e.shown_as_typed(), "keys {keys}");
        e.process_key_event(KEY_BACKSPACE, 0);
        assert_eq!(e.preedit_text, left, "keys {keys}");
    }
}

fn engine_keeping_words(method: &str, guard: &[&str]) -> BambooEngine {
    let mut e = engine_with_default_settings(method);
    e.english_words = Arc::new(["are", "perl"].iter().map(|w| w.to_string()).collect());
    e.keep_guard = Arc::new(guard.iter().map(|w| w.to_string()).collect());
    e
}

fn commit_of(e: &mut BambooEngine, keys: &str) -> String {
    e.reset();
    type_keys(e, keys);
    e.process_key_event(KEY_SPACE, 0);
    e.pull_commit()
}

#[test]
fn test_kept_words_telex_drops_a_letter_from_stay_as_typed() {
    let kept = [
        "cassis",
        "ruffianisms",
        "dissyllable",
        "hests",
        "iss",
        "orff",
        "bas",
        "soms",
    ];
    let mut e = engine_keeping_words("Telex", &kept);
    for keys in [
        "cassis",
        "ruffianisms",
        "dissyllable",
        "hests",
        "iss",
        "orff",
    ] {
        assert_eq!(commit_of(&mut e, keys), format!("{keys} "), "{keys}");
    }
    // A tone the keys type is Vietnamese typing, kept word or not.
    assert_eq!(commit_of(&mut e, "bas"), "bá ");
    assert_eq!(commit_of(&mut e, "soms"), "sóm ");
}

#[test]
fn test_digits_typed_as_marks_stay_out_of_kept_words() {
    let mut e = engine_keeping_words("VNI", &["ai", "cassis"]);
    // 1 adds the tone and 0 takes it off, so no digit shows.
    assert_eq!(commit_of(&mut e, "ai10"), "ai ");
    let mut e = engine_keeping_words("Telex + VNI", &["a21s"]);
    assert_eq!(commit_of(&mut e, "a21s"), "as ");
    assert_eq!(commit_of(&mut e, "a21s2"), "as2 ");
    let mut e = engine_keeping_words("Telex", &["cassis"]);
    e.macro_enabled = true;
    assert_eq!(commit_of(&mut e, "cassis2"), "cassis2 ");
}

#[test]
fn test_key_breaking_a_word_keeps_it() {
    for (method, keys, kept) in [
        ("Telex", "dduowjcd", "đượcd"),
        ("Telex", "Dduowjcd", "Đượcd"),
        ("Telex", "dduowcjdi", "đượcdi"),
        ("Telex", "yeeuvn", "yêuvn"),
        ("VNI", "d9u7o7c5d", "đượcd"),
    ] {
        let mut e = engine_keeping_words(method, &["bank"]);
        type_keys(&mut e, keys);
        assert_eq!(e.preedit_text, kept, "{method} {keys}");
        assert!(!e.shown_as_typed(), "{method} {keys}");
        assert_eq!(
            commit_of(&mut e, keys),
            format!("{kept} "),
            "{method} {keys}"
        );
    }
}

#[test]
fn test_kept_word_left_alone_where_today_it_is_not() {
    for (guard, keys, typed) in [
        // The guard list starts with these keys.
        (&["axit"][..], "axit", "axit "),
        // An empty guard list turns keeping off, as in builds that do not load it.
        (&[][..], "dduowjcd", "dduowjcd "),
        // All caps, as abbreviations are typed.
        (&["bank"][..], "DDUOWJCD", "DDUOWJCD "),
    ] {
        let mut e = engine_keeping_words("Telex", guard);
        assert_eq!(commit_of(&mut e, keys), typed, "{guard:?} {keys}");
    }
    let mut e = engine_keeping_words("Telex", &["bank"]);
    assert_eq!(commit_of(&mut e, "axit"), "ãit ");
}

#[test]
fn test_backspace_into_a_kept_word_composes_it_again() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    type_keys(&mut e, "dduowjcdi");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "đượcd");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "được");
    // Composing goes on as for any word: a tone key retones it.
    type_keys(&mut e, "s");
    assert_eq!(e.preedit_text, "đước");
}

#[test]
fn test_kept_word_commits_on_enter_and_tab() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    type_keys(&mut e, "dduowjcd");
    e.commit_preedit();
    assert_eq!(e.pull_commit(), "đượcd");
    type_keys(&mut e, "dduowjcd");
    e.process_key_event(KEY_TAB, 0);
    assert_eq!(e.pull_commit(), "đượcd");
}

#[test]
fn test_kept_at_last_key_only_on_the_breaking_key() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    type_keys(&mut e, "dduowjc");
    assert!(!e.kept_at_last_key());
    type_keys(&mut e, "d");
    assert!(e.kept_at_last_key());
    type_keys(&mut e, "i");
    assert!(!e.kept_at_last_key());
}

#[test]
fn test_kept_word_review_cases() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    e.rebuild_from_text("tôi");
    type_keys(&mut e, "q");
    e.backspace();
    assert_eq!(e.preedit_text, "tôi", "rebuilt word");
    e.reset();
    type_keys(&mut e, "AWG");
    assert_eq!(e.preedit_text, "AWG", "all-caps keys");
    for (keys, want) in [("ROMraid", "ROMraid"), ("ROMr", "RỎM"), ("OFun", "OFun")] {
        e.reset();
        type_keys(&mut e, keys);
        assert_eq!(e.preedit_text, want, "all-caps word");
    }
    let mut e = engine_keeping_words("VNI", &["bank"]);
    type_keys(&mut e, "O6sin");
    assert_eq!(e.preedit_text, "Ôsin", "a digit is not a capital");
    e.reset();
    type_keys(&mut e, "A8G");
    assert_eq!(e.preedit_text, "A8G", "all-caps VNI keys");
}

#[test]
fn test_kept_word_takes_its_macro_like_any_word() {
    for key in [KEY_SPACE, KEY_RETURN, KEY_TAB] {
        let mut e = engine_keeping_words("Telex", &["bank"]);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("đượcd", "được đâu")]);
        type_keys(&mut e, "dduowjcd");
        e.process_key_event(key, 0);
        assert!(
            e.commit_text.starts_with("được đâu"),
            "{key}: {}",
            e.commit_text
        );
    }
}

#[test]
fn test_backspace_after_restored_keys_keeps_reopened_text() {
    for (im, text, keys, left) in [
        ("Telex", "tooi2", "asq", "tooi2á"),
        ("Telex", "tôi", "q", "tôi"),
        ("VNI", "tôi", "q", "tôi"),
        ("VNI", "1", "a6q", "1â"),
        ("VIQR", "'", "a^q", "'â"),
    ] {
        let mut e = engine_with_default_settings(im);
        e.rebuild_from_text(text);
        type_keys(&mut e, keys);
        e.process_key_event(KEY_BACKSPACE, 0);
        assert_eq!(e.preedit_text, left, "{im} {text} {keys}");
    }
}

#[test]
fn test_key_after_kept_english_keys_composes_again() {
    let mut e = engine_with_english(&["are"]);
    type_keys(&mut e, "are");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_keys(&mut e, "s");
    let mut typed = engine_with_english(&["are"]);
    type_keys(&mut typed, "ars");
    assert_eq!(e.preedit_text, typed.preedit_text);
}

#[test]
fn test_dictionary_has_no_unmarked_rimes() {
    // These rimes are only ever written with ê, ơ or ư, so a line without them is a typo.
    const UNMARKED: [&str; 25] = [
        "ien", "ieu", "iem", "ieng", "iet", "iep", "iec", "yen", "yeu", "yem", "yet", "uyen",
        "uyet", "enh", "eu", "ech", "ue", "uech", "uenh", "uan", "uat", "uay", "uu", "uou", "uop",
    ];
    let dictionary = include_str!("../../../data/dictionaries/vietnamese.cm.dict");
    let typos: Vec<&str> = dictionary
        .lines()
        .filter(|word| {
            let (plain, _) = without_tones(&word.to_lowercase());
            // gi and qu read as one consonant: giếng is gi + ếng, quan is qu + an.
            let rime = match plain.strip_prefix("gi").or(plain.strip_prefix("qu")) {
                Some(rest) if !rest.is_empty() => rest,
                _ => plain.trim_start_matches(|c: char| "bcdđghklmnpqrstvx".contains(c)),
            };
            UNMARKED.contains(&rime)
        })
        .collect();
    assert!(typos.is_empty(), "{typos:?}");
}

#[test]
fn test_reopened_kept_word_keeps_its_text() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    e.rebuild_from_text("đượcd");
    assert_eq!(e.preedit_text, "đượcd");
    type_keys(&mut e, "x");
    assert_eq!(e.preedit_text, "đượcdx");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.pull_commit(), "đượcdx ");
}

#[test]
fn test_backspace_into_a_reopened_kept_word() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    e.rebuild_from_text("đượcdi");
    e.backspace();
    assert_eq!(e.preedit_text, "đượcd");
    e.backspace();
    assert_eq!(e.preedit_text, "được");
    type_keys(&mut e, "s");
    assert_eq!(e.preedit_text, "đước");
}

#[test]
fn test_reopened_word_in_another_tone_style_is_not_kept() {
    for (im, text, key) in [
        ("Telex", "hòa", "s"),
        ("Telex", "HÒA", "s"),
        ("Telex", "hòa2", "s"),
        ("VNI", "hòa", "1"),
    ] {
        let mut plain = engine_keeping_words(im, &[]);
        plain.rebuild_from_text(text);
        type_keys(&mut plain, key);
        let mut e = engine_keeping_words(im, &["bank"]);
        e.rebuild_from_text(text);
        type_keys(&mut e, key);
        assert_eq!(e.preedit_text, plain.preedit_text, "{im} {text}");
    }
}

/// [`commit_dropping`] with the touch of each `key` saying `meant` may have been meant, at `odds`.
fn commit_tapping(e: &mut BambooEngine, keys: &str, (key, meant, odds): (char, u8, f64)) -> String {
    e.reset();
    for c in keys.chars() {
        if c == key {
            e.next_tap = Some(vec![(meant, odds)]);
        }
        type_keys(e, &c.to_string());
    }
    e.drop_kept_tail = true;
    e.process_key_event(KEY_SPACE, 0);
    e.pull_commit()
}

#[test]
fn test_a_touch_that_makes_the_whole_word_comes_before_splitting_it() {
    let mut e = engine_keeping_words("Telex", &["axit"]);
    // `y` beside `t`: ngọt was meant, not ngọ then y.
    assert_eq!(commit_tapping(&mut e, "ngojy", ('y', b't', 0.5)), "ngọt ");
    assert_eq!(commit_dropping(&mut e, "ngojy").0, "ngọ y ", "no touch");
    assert_eq!(
        commit_tapping(&mut e, "ngojy", ('y', b't', 0.01)),
        "ngọ y ",
        "far from t"
    );
    // A touch that makes no word leaves the split as it was.
    assert_eq!(
        commit_tapping(&mut e, "coongty", ('y', b'u', 0.5)),
        "công ty "
    );
}

#[test]
fn test_a_key_beside_a_tone_key_that_makes_the_whole_word_comes_before_splitting_it() {
    let mut e = fixing_keeping_words(&["axit"]);
    // `a` beside `s`: hướng was meant, not huơ then ang.
    assert_eq!(commit_dropping(&mut e, "huowang").0, "hướng ");
    // A touch in the middle of a, naming no other key, leaves the rows' guess.
    assert_eq!(
        commit_tapping(&mut e, "huowang", ('a', b'q', 0.5)),
        "hướng "
    );
    // One that names s as unlikely rules it out, and huơ ang hardly go together.
    assert_eq!(
        commit_tapping(&mut e, "huowang", ('a', b's', 0.0)),
        "huơang "
    );
    // Neither t nor y is a tone key, so neither is read as one without a touch.
    assert_eq!(commit_dropping(&mut e, "ngojy").0, "ngọ ");
    assert_eq!(commit_dropping(&mut e, "coongty").0, "công ty ");
}

#[test]
fn test_a_tone_key_read_for_a_key_beside_it_loses_no_keys() {
    let mut e = fixing_keeping_words(&["axit"]);
    // v beside f and n beside j: in bowfow and cowmjo a later o turns ơ into ô, so bờ and cộm
    // would drop keys.
    assert_eq!(commit_dropping(&mut e, "bowvow").0, "bơ vơ ");
    assert_eq!(commit_dropping(&mut e, "cowmno").0, "cơm no ");
    assert_eq!(commit_tapping(&mut e, "bowvow", ('v', b'f', 0.5)), "bơ vơ ");
    assert_eq!(
        commit_tapping(&mut e, "cowmno", ('n', b'j', 0.5)),
        "cơm no "
    );
    // w after t read as f would turn tầm into tằm, though tw alone is tư.
    assert_eq!(commit_dropping(&mut e, "taamtw").0, "tâm tư ");
    // o after toof adds a letter but takes the circumflex off: tòo.
    assert_eq!(commit_dropping(&mut e, "toovong").0, "tôvong ");
    // o after ddof adds no letter: it marks the o as typing ddoo would.
    assert_eq!(commit_dropping(&mut e, "ddovo").0, "đovo ");
    assert_eq!(commit_dropping(&mut e, "ddanva").0, "đan va ");
    // o touched for i would turn tồ into tòo, taking off the circumflex typed before it.
    assert_eq!(
        commit_tapping(&mut e, "toofing", ('i', b'o', 0.5)),
        "tồing "
    );
    // z touched for a would take the grave of mè off.
    assert_eq!(commit_tapping(&mut e, "mefan", ('a', b'z', 0.5)), "mèan ");
}

/// A Telex engine whose Đoán dấu fixes typos, as by default, with `guard` kept as typed.
fn fixing_keeping_words(guard: &[&str]) -> BambooEngine {
    let mut e = engine_keeping_words("Telex", guard);
    // The shipped table, which tells words that go together from one word with a slip.
    let table = include_bytes!("../../../data/diacritics.timsen").to_vec();
    let table = Arc::new(timsen::Table::from_bytes(table).unwrap());
    let dictionary = timsen::Dictionary::new(table);
    e.set_diacritics(Arc::new(Mutex::new(dictionary)), learning_on());
    e
}

#[test]
fn test_a_capital_right_after_a_small_letter_is_not_read_as_a_tone_key() {
    let mut e = fixing_keeping_words(&["axit"]);
    assert_eq!(commit_dropping(&mut e, "cooAn").0, "cô An ");
    assert_eq!(commit_dropping(&mut e, "Huowang").0, "Hướng ");
    // Caps Lock on after the first letter.
    assert_eq!(commit_dropping(&mut e, "hUOWANG").0, "hƯỚNG ");
    assert_eq!(commit_dropping(&mut e, "hUOwANG").0, "hƯỚNG ");
    // `At` is no word to split off.
    assert_eq!(commit_dropping(&mut e, "tooAt").0, "tốt ");
}

#[test]
fn test_a_key_beside_a_tone_key_is_not_read_as_it_while_fixing_is_off() {
    let mut e = fixing_keeping_words(&["axit"]);
    e.set_fixing(None);
    assert_eq!(commit_dropping(&mut e, "huowang").0, "huơang ");
    // Before the store is attached, as set.
    let mut e = engine_keeping_words("Telex", &["axit"]);
    assert_eq!(commit_dropping(&mut e, "huowang").0, "hướng ");
    e.set_fixing(None);
    assert_eq!(commit_dropping(&mut e, "huowang").0, "huơ ang ");
}

fn commit_dropping(e: &mut BambooEngine, keys: &str) -> (String, String) {
    e.reset();
    type_keys(e, keys);
    e.drop_kept_tail = true;
    e.process_key_event(KEY_SPACE, 0);
    (e.pull_commit(), std::mem::take(&mut e.dropped_word))
}

#[test]
fn test_space_drops_keys_after_a_kept_word() {
    let mut e = engine_keeping_words("Telex", &["axit", "lênin"]);
    for (keys, commit, dropped) in [
        ("dduowjcd", "được ", "đượcd"),
        ("dduowjcdi", "được di ", "đượcdi"),
        ("Dduowjcd", "Được ", "Đượcd"),
        ("coongty", "công ty ", "côngty"),
        ("coongtys", "công tý ", "côngtys"),
        ("khoonggian", "không gian ", "khônggian"),
        ("nguwowfii", "người ", "ngườii"),
        ("thaaysy", "thấy y ", "thấyy"),
        ("coongTy", "công Ty ", "côngTy"),
        ("Leenin", "Lênin ", ""),
        ("axit", "axit ", ""),
        // Several keys are the rest of a mistyped word, not stray ones.
        ("khoodng", "khôdng ", ""),
        ("choodngf", "chôdngf ", ""),
    ] {
        assert_eq!(
            commit_dropping(&mut e, keys),
            (commit.to_string(), dropped.to_string()),
            "{keys}"
        );
    }
    let mut e = engine_keeping_words("VNI", &["bank"]);
    assert_eq!(commit_dropping(&mut e, "d9u7o7c5d").0, "được ");
    assert_eq!(commit_dropping(&mut e, "co6ngty1").0, "công tý ");
    assert_eq!(commit_dropping(&mut e, "mi29").0, "mì ", "VNI keys go");
    let mut e = engine_keeping_words("Telex", &["bank"]);
    assert_eq!(
        commit_dropping(&mut e, "dduowjcd2").0,
        "đượcd2 ",
        "digits stay"
    );
}

#[test]
fn test_space_reads_g_as_ng() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    for (keys, commit, dropped) in [
        ("nhuwg", "nhưng ", "nhưg"),
        ("Nhuwg", "Nhưng ", "Nhưg"),
        ("khoog", "không ", "khôg"),
        ("cuxg", "cũng ", "cũg"),
        ("ddoog", "đông ", "đôg"),
        ("ddugs", "đúng ", "đugs"),
        ("nhuwgx", "những ", "nhưgx"),
        ("gieefgs", "giếng ", "giềgs"),
        ("ddugws", "đứng ", "đugws"),
        ("dduowjcg", "được ", "đượcg"),
        ("dduowjcgi", "được gi ", "đượcgi"),
    ] {
        assert_eq!(
            commit_dropping(&mut e, keys),
            (commit.to_string(), dropped.to_string()),
            "{keys}"
        );
    }
    let mut e = engine_keeping_words("VNI", &["bank"]);
    assert_eq!(commit_dropping(&mut e, "nhu7g").0, "nhưng ");
    assert_eq!(commit_dropping(&mut e, "gie62g1").0, "giếng ");
    assert_eq!(commit_dropping(&mut e, "d9ug71").0, "đứng ");
    // Backspace brings the word back from its text, whose keys no longer carry the marks.
    for (method, toned) in [("Telex", "đugs"), ("VNI", "đug1")] {
        let mut e = engine_keeping_words(method, &["bank"]);
        for (text, commit) in [("nhưg", "nhưng "), ("cũg", "cũng "), (toned, "đúng ")] {
            e.reset();
            e.rebuild_from_text(text);
            e.drop_kept_tail = true;
            e.process_key_event(KEY_SPACE, 0);
            assert_eq!(e.pull_commit(), commit, "{method} {text}");
        }
    }
}

#[test]
fn test_keys_after_a_kept_word_stay_unless_asked() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    assert_eq!(commit_of(&mut e, "dduowjcd"), "đượcd ");
    // Only the key right after the request may drop them.
    e.reset();
    type_keys(&mut e, "dduowjc");
    e.drop_kept_tail = true;
    type_keys(&mut e, "d");
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.pull_commit(), "đượcd ");
    // Space, Enter and punctuation end the word; Tab leaves it as shown.
    for (key, want) in [
        (KEY_RETURN, "được"),
        (u32::from(b'.'), "được."),
        (KEY_TAB, "đượcd"),
    ] {
        e.reset();
        type_keys(&mut e, "dduowjcd");
        e.drop_kept_tail = true;
        e.process_key_event(key, 0);
        assert_eq!(e.pull_commit(), want, "{key}");
    }
}

#[test]
fn test_space_keeps_a_tail_of_several_words() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    e.macro_enabled = true;
    assert_eq!(commit_dropping(&mut e, "coongty2me").0, "côngty2me ");
}

#[test]
fn test_space_keeps_stretched_words() {
    let mut e = engine_keeping_words("Telex", &["bank"]);
    for (keys, commit) in [
        ("uwfaaa", "ừaaa "),
        ("owfaaa", "ờaaa "),
        ("vuwfaaa", "vừaaa "),
        ("muwaaaa", "mưaaaa "),
        ("uwfeee", "ừeee "),
        ("owiii", "ơiii "),
        ("trowifii", "trờiii "),
        ("trowifiii", "trờiiii "),
        ("nayfyyy", "nàyyyy "),
        ("khoonggg", "khônggg "),
    ] {
        assert_eq!(
            commit_dropping(&mut e, keys),
            (commit.to_string(), String::new()),
            "{keys}"
        );
    }
    // Two-letter second words and bounced consonant keys still split or trim.
    assert_eq!(commit_dropping(&mut e, "caisoo").0, "cái ô ");
    assert_eq!(commit_dropping(&mut e, "dduowjcc").0, "được ");
    assert_eq!(commit_dropping(&mut e, "dduowjctt").0, "được ");

    let mut vni = engine_keeping_words("VNI", &["bank"]);
    assert_eq!(commit_dropping(&mut vni, "u72aaa").0, "ừaaa ");
    assert_eq!(commit_dropping(&mut vni, "o72aaa").0, "ờaaa ");

    e.reset();
    e.rebuild_from_text("ừaaa");
    e.drop_kept_tail = true;
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.pull_commit(), "ừaaa ");
}

fn teencode_engine(on: bool) -> BambooEngine {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    e.teencode = on;
    e
}

#[test]
fn test_teencode_keeps_words_typed_online() {
    let mut e = teencode_engine(true);
    for (keys, word) in [
        ("zaayj", "zậy"),
        ("fair", "fải"),
        ("was", "wá"),
        ("ddag", "đag"),
        ("nhuwg", "nhưg"),
        ("nhuwgx", "nhữg"),
        ("khoong", "không"),
        ("tienf", "tiền"),
    ] {
        assert_eq!(commit_of(&mut e, keys), format!("{word} "), "{keys}");
    }
    e.reset();
    type_keys(&mut e, "zaayj");
    assert_eq!(e.preedit_text, "zậy");
}

#[test]
fn test_teencode_leaves_english_loanwords_and_tangles() {
    let mut e = teencode_engine(true);
    for keys in ["tons", "her", "moto", "caras", "cerfs"] {
        assert_eq!(commit_of(&mut e, keys), format!("{keys} "), "{keys}");
    }
}

#[test]
fn test_teencode_off_shows_the_keys() {
    let mut e = teencode_engine(false);
    for keys in ["zuwowngf", "fair", "was", "nhuwgx"] {
        assert_eq!(commit_of(&mut e, keys), format!("{keys} "), "{keys}");
    }
}

#[test]
fn test_teencode_lets_stretched_words_end_as_before() {
    let mut on = teencode_engine(true);
    let mut off = teencode_engine(false);
    for keys in ["nhaa", "dduowjcc"] {
        assert_eq!(
            commit_of(&mut on, keys),
            commit_of(&mut off, keys),
            "{keys}"
        );
    }
}

#[test]
fn test_teencode_keeps_held_letters() {
    let mut e = teencode_engine(true);
    for (keys, word) in [
        ("nhaaa", "nhaaa"),
        ("chaiiif", "chàiii"),
        ("kiaaaf", "kìaaa"),
        ("chaammms", "chấmmm"),
        ("chowttttts", "chớttttt"),
        ("dzowiiiif", "dzờiiii"),
        ("khoonggg", "khônggg"),
    ] {
        assert_eq!(commit_of(&mut e, keys), format!("{word} "), "{keys}");
    }
    let mut off = teencode_engine(false);
    assert_eq!(commit_of(&mut off, "chaiiif"), "chàiii ");
    // An acronym in capitals takes no tone from its last letter.
    assert_eq!(commit_of(&mut e, "WAAAF"), commit_of(&mut off, "WAAAF"));
}

#[test]
fn test_backspace_keeps_the_tone_of_a_stretched_or_teencode_word() {
    for (teencode, keys, after) in [
        (false, "chaiiif", "chàii"),
        (false, "aaaf", "àa"),
        (true, "chaiiif", "chàii"),
        (true, "fair", "fả"),
        (true, "nhuwgx", "nhữ"),
    ] {
        let mut e = teencode_engine(teencode);
        type_keys(&mut e, keys);
        e.process_key_event(KEY_BACKSPACE, 0);
        assert_eq!(e.preedit_text, after, "{keys}");
        e.process_key_event(KEY_SPACE, 0);
        assert_eq!(e.pull_commit(), format!("{after} "), "{keys}");
    }
    let mut e = teencode_engine(false);
    type_keys(&mut e, "chaiiif");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_keys(&mut e, "i");
    assert_eq!(e.preedit_text, "chàiii");
    e.drop_kept_tail = true;
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.pull_commit(), "chàiii ");
}

#[test]
fn test_teencode_keeps_abbreviated_phrases() {
    let mut e = teencode_engine(true);
    for (keys, word) in [
        ("cgais", "cgái"),
        ("bthuwowngf", "bthường"),
        ("ddthoaij", "đthoại"),
        ("ctrinhf", "ctrình"),
        ("ngddos", "ngđó"),
    ] {
        assert_eq!(commit_of(&mut e, keys), format!("{word} "), "{keys}");
    }
}

#[test]
fn test_teencode_abbreviations_leave_english_and_one_syllable() {
    let mut on = teencode_engine(true);
    let mut off = teencode_engine(false);
    // English clusters, acronyms and titles.
    for keys in ["Blas", "Stans", "fstore", "CMOS", "BPharm"] {
        assert_eq!(
            commit_of(&mut on, keys),
            commit_of(&mut off, keys),
            "{keys}"
        );
    }
    // One syllable is not split into a prefix and a word.
    assert_eq!(commit_of(&mut on, "nghieemr"), "nghiểm ");
    assert_eq!(commit_of(&mut on, "chawc"), "chăc ");
}

#[test]
fn test_retyped_tone_after_a_final_is_not_kept() {
    let mut e = engine_keeping_words("Telex", &["axit"]);
    for (keys, word) in [
        ("mooxtj", "một"),
        ("toorts", "tốt"),
        ("ddaafts", "đất"),
        ("gheefchs", "ghếch"),
        ("ddacxs", "đác"),
    ] {
        assert_eq!(commit_of(&mut e, keys), format!("{word} "), "{keys}");
        assert_eq!(
            commit_dropping(&mut e, keys).0,
            format!("{word} "),
            "{keys}"
        );
    }
}

#[test]
fn only_input_methods_with_digit_keys_compose_with_digits() {
    for (name, digits) in [
        ("Telex", false),
        ("Telex W", false),
        ("Telex 2", false),
        ("VIQR", false),
        ("VNI", true),
        ("Telex + VNI", true),
        ("Telex + VNI + VIQR", true),
    ] {
        let e = BambooEngine::new(input_method_by_name(name), Arc::default(), Arc::default());
        assert_eq!(e.composes_with('1' as u32), digits, "{name}");
        assert!(e.composes_with('a' as u32), "{name}");
    }
}

fn finished_word(keys: &str) -> (String, String) {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    type_keys(&mut e, keys);
    let shown = e.preedit_text.clone();
    e.process_key_event(KEY_SPACE, 0);
    (shown, e.commit_text.clone())
}

#[test]
fn test_held_last_letter_repeats_without_marks() {
    for (keys, word) in [
        ("afaaa", "àaaa"),
        ("ooiiiii", "ôiiiii"),
        ("ddusngggg", "đúngggg"),
        ("quasaaa", "quáaaa"),
        ("chafooo", "chàooo"),
        ("AFAAA", "ÀAAA"),
        ("Owsoo", "Ớoo"),
        ("quasaa", "quáaa"),
        ("aaaaaaaf", "àaaaaaa"),
        ("chaooof", "chàooo"),
        ("quaaaas", "quáaaa"),
        ("ddungggggs", "đúnggggg"),
    ] {
        let (shown, committed) = finished_word(keys);
        assert_eq!(shown, word, "{keys} while typing");
        assert_eq!(committed, format!("{word} "), "{keys}");
    }
}

#[test]
fn test_english_words_with_doubled_ends_stay_english() {
    for keys in [
        "all", "add", "free", "coffee", "kiss", "boss", "buzz", "jazz", "wee", "fee", "www",
        "besttt", "thereee", "cheeseee", "afrooo", "boommm",
    ] {
        assert_eq!(finished_word(keys).1, format!("{keys} "), "{keys}");
    }
}

#[test]
fn test_tone_key_after_undone_mark_adds_one_letter() {
    // The third o took the circumflex off, so the s after boot must not bring that o back (#959).
    for (keys, word) in [
        ("booots", "boots"),
        ("roooms", "rooms"),
        ("rooomf", "roomf"),
        ("Booots", "Boots"),
        // A word that still composes after a removed tone keeps its marks.
        ("asznhs", "ánh"),
    ] {
        assert_eq!(
            finished_word(keys),
            (word.into(), format!("{word} ")),
            "{keys}"
        );
    }
}

fn no_words_near(_keys: &str) -> Vec<WordNear> {
    Vec::new()
}

fn learning_on() -> Arc<Learning> {
    Arc::new(Learning::new(true))
}

fn shared_dictionary() -> Arc<std::sync::Mutex<timsen::Dictionary>> {
    let table = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
    Arc::new(std::sync::Mutex::new(timsen::Dictionary::new(Arc::new(
        table,
    ))))
}

/// What the front end does with the changes: each counted back from the cursor, and only where
/// the old text still stands.
fn apply_changes(changes: Vec<FieldChange>, field: &mut [String]) {
    for FieldChange { change, after } in changes {
        let end = field.len() - after;
        let first = end - change.old.len();
        assert_eq!(field[first..end], change.old, "{change:?}");
        field[first..end].clone_from_slice(&change.new);
    }
}

fn commit_into(e: &mut BambooEngine, field: &mut Vec<String>) {
    let committed = e.pull_commit();
    field.extend(
        diacritics::words_of(&committed)
            .into_iter()
            .map(str::to_string),
    );
}

/// Types each word and the key after it, applying the changes after each.
fn type_into(e: &mut BambooEngine, field: &mut Vec<String>, words: &[(&str, char)]) {
    for &(keys, after) in words {
        type_keys(e, keys);
        e.process_key_event(after as u32, 0);
        commit_into(e, field);
        apply_changes(e.pull_changes(), field);
    }
}

fn engine_on(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> BambooEngine {
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(dictionary), learning_on());
    e
}

#[test]
fn a_slip_that_marks_an_english_word_is_not_learned() {
    let dictionary = shared_dictionary();
    let english: Arc<WordList> = Arc::new(["apps".to_string()].into_iter().collect());
    let mut e = keeping_slips(engine_on(&dictionary));
    e.set_english_words(Arc::clone(&english));
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("maays", ' '), ("aspps", '.')].repeat(3),
    );
    assert_eq!(field[1], "ápps");
    assert_eq!(times_learned(&dictionary, "ápps"), 0);

    let mut e = engine_on(&dictionary);
    e.set_english_words(english);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("may", ' '), ("apps", ' '), ("nay", ' ')],
    );
    assert_eq!(field[2], "apps");
}

#[test]
fn a_learned_english_slip_left_as_guessed_is_not_learned_again() {
    let dictionary = shared_dictionary();
    let learning = learning_on();
    for _ in 0..3 {
        learning.teach(
            &mut dictionary.lock().unwrap(),
            &[Some("mấy"), Some("ápps")],
        );
    }
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(&dictionary), learning);
    e.set_english_words(Arc::new(["apps".to_string()].into_iter().collect()));
    let mut field = Vec::new();
    let typed = [("toi", ' '), ("may", ' '), ("apps", ' '), ("nay", '.')];
    type_into(&mut e, &mut field, &typed.repeat(3));
    assert_eq!(field[2], "ápps");
    assert_eq!(times_learned(&dictionary, "ápps"), 3);
}

#[test]
fn a_dictionary_word_english_without_marks_is_learned() {
    let dictionary = shared_dictionary();
    let mut e = keeping_slips(new_test_engine(&["hmông"], false));
    e.set_diacritics(Arc::clone(&dictionary), learning_on());
    e.set_english_words(Arc::new(["hmong".to_string()].into_iter().collect()));
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("nguwowfi", ' '), ("hmoong", '.')].repeat(2),
    );
    assert_eq!(field[1], "hmông");
    assert_eq!(times_learned(&dictionary, "hmông"), 2);
}

#[test]
fn word_ends_restore_the_run_through_timsen() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
}

#[test]
fn the_first_word_of_a_run_is_not_given_marks() {
    for whole in [true, false] {
        let mut e = engine_on(&shared_dictionary());
        e.set_whole_run(whole);
        let mut field = Vec::new();
        let typed = [
            ("toi", ' '),
            ("go", ' '),
            ("phim", '.'),
            ("ban", ' '),
            ("phim", ' '),
        ];
        type_into(&mut e, &mut field, &typed);
        assert_eq!(
            field,
            ["toi", "gõ", "phím", "ban", "phím"],
            "whole run {whole}"
        );
    }
    let mut field = Vec::new();
    type_into(
        &mut engine_on(&shared_dictionary()),
        &mut field,
        &[("phmi", ' '), ("nay", '.')],
    );
    assert_eq!(field, ["phím", "này"], "a slip is still fixed");
}

#[test]
fn a_listed_name_keeps_its_marks_as_a_sentence_s_first_word() {
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\ngỗ bán\n";
    let typed = [("Go", ' '), ("Ban", ' '), ("toi", '.')];
    let first = |names: Option<&str>, typed: &[(&str, char)]| {
        let mut table = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
        if let Some(names) = names {
            table.load_extras(names.as_bytes()).unwrap();
        }
        let dictionary = timsen::Dictionary::new(Arc::new(table));
        let mut e = engine_on(&Arc::new(std::sync::Mutex::new(dictionary)));
        let mut field = Vec::new();
        type_into(&mut e, &mut field, typed);
        field[..2].to_vec()
    };
    assert_eq!(first(Some(names), &typed), ["Gỗ", "Bán"]);
    assert_eq!(first(None, &typed)[0], "Go", "a guess still leaves it");
    let lower = [("go", ' '), ("ban", ' '), ("toi", '.')];
    assert_eq!(first(Some(names), &lower)[0], "go", "not typed as a name");
}

#[test]
fn a_first_word_goes_back_as_typed_when_its_name_is_erased() {
    let mut table = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\ngõ bàn\n";
    table.load_extras(names.as_bytes()).unwrap();
    let dictionary = Arc::new(std::sync::Mutex::new(timsen::Dictionary::new(Arc::new(
        table,
    ))));
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("Go", ' '), ("Ban", ' ')]);
    assert_eq!(field, ["Gõ", "Bàn"]);
    assert!(undo_with_backspace(&mut e, &mut field));
    for _ in 0..3 {
        e.process_key_event(KEY_BACKSPACE, 0);
    }
    type_keys(&mut e, "phim");
    commit_reopened(&mut e, &mut field);
    assert_eq!(field[0], "Go", "{field:?}");
}

#[test]
fn a_first_word_shows_as_typed_unless_a_slip_or_a_name_changes_it() {
    let change = |first, old: &[&str], new: &[&str]| timsen::Change {
        first,
        old: old.iter().map(|w| w.to_string()).collect(),
        new: new.iter().map(|w| w.to_string()).collect(),
    };
    let first = |c, typed| diacritics::unmarked_first(c, typed);
    assert_eq!(
        first(change(0, &["Go", "ban"], &["Gõ", "bán"]), "Go"),
        Some(change(1, &["ban"], &["bán"]))
    );
    assert_eq!(first(change(0, &["Go"], &["Gõ"]), "Go"), None);
    // Marks a name gave it go once the name no longer matches.
    assert_eq!(
        first(change(0, &["Gỗ"], &["Gõ"]), "Go"),
        Some(change(0, &["Gỗ"], &["Go"]))
    );
    assert_eq!(
        first(change(0, &["Gó"], &["Gõ"]), "Gó"),
        None,
        "typed marks stay"
    );
    assert_eq!(
        first(change(0, &["phmi"], &["phím"]), "phmi"),
        Some(change(0, &["phmi"], &["phím"])),
        "a slip is still fixed"
    );
}

#[test]
fn a_syllable_nothing_knows_reaches_the_field_fixed() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
}

#[test]
fn a_word_one_slip_from_the_keys_of_another_is_fixed_to_it() {
    // A neighbouring key, two keys swapped, a key hit twice, and a stray key.
    for typo in ["mguoiwf", "gnuoiwf", "nguoiwff", "nguwowpif", "Mguoiwf"] {
        let mut e = engine_on(&shared_dictionary());
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("ta", '.'), (typo, ' ')]);
        let fixed = if typo.starts_with('M') {
            "Người"
        } else {
            "người"
        };
        assert_eq!(field, ["ta", fixed], "{typo}");
    }
}

#[test]
fn a_word_with_no_word_near_its_keys_stays_as_typed() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("xyzzy", ' '), ("commit", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "xyzzy", "commit"]);
}

#[test]
fn the_text_of_a_macro_is_not_fixed_by_its_keys() {
    let mut e = engine_on(&shared_dictionary());
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("mguoiwf", "xyzzy")]);
    let mut field = Vec::new();
    type_keys(&mut e, "mguoiwf");
    // Tab commits the text while the engine still holds the keys.
    e.process_key_event(KEY_TAB, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["xyzzy"]);
}

#[test]
fn words_near_the_keys_come_with_the_cost_of_the_slip() {
    let e = new_test_engine(&[], false);
    let cost = |keys: &str| {
        (e.words_near(keys).into_iter()).find_map(|w| (w.word == "người").then_some(w.slip.cost))
    };
    assert_eq!(cost("Mguoiwf"), Some(1.0));
    assert_eq!(cost("nguwowpif"), Some(4.0));
    assert!(e.words_near("nguoi72").is_empty());
}

/// Backspace right after a commit, as the front end handles it: the field loses the text the
/// engine names, which holds the last word, and the engine shows the word as typed.
fn undo_with_backspace(e: &mut BambooEngine, field: &mut Vec<String>) -> bool {
    let Some(shown) = e.undo_fix() else {
        return false;
    };
    assert_eq!(diacritics::words_of(&shown), [field.pop().unwrap()]);
    true
}

/// Space after the reopened word, applying the changes.
fn commit_reopened(e: &mut BambooEngine, field: &mut Vec<String>) {
    e.process_key_event(KEY_SPACE, 0);
    commit_into(e, field);
    apply_changes(e.pull_changes(), field);
}

#[test]
fn backspace_right_after_a_fix_reopens_the_word_as_typed() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert!(undo_with_backspace(&mut e, &mut field));
    assert_eq!(e.get_preedit_string(), "phmi");
    commit_reopened(&mut e, &mut field);
    assert_eq!(
        field,
        ["toi", "gõ", "phmi"],
        "committed again, it stays as typed"
    );
    type_into(&mut e, &mut field, &[("rat", '.')]);
    assert_eq!(field[2], "phmi");
    let mut again = Vec::new();
    type_into(
        &mut e,
        &mut again,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(again[2], "phím", "not learned after once");
    assert!(undo_with_backspace(&mut e, &mut again));
    commit_reopened(&mut e, &mut again);
    type_into(&mut e, &mut again, &[("rat", '.')]);
    let mut again = Vec::new();
    type_into(
        &mut e,
        &mut again,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(again[2], "phmi", "learned as typed, so not fixed again");
}

#[test]
fn backspace_right_after_a_guessed_mark_reopens_the_word_as_typed() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    assert_eq!(field, ["toi", "gõ"]);
    assert!(undo_with_backspace(&mut e, &mut field));
    assert_eq!(e.get_preedit_string(), "go");
    commit_reopened(&mut e, &mut field);
    assert_eq!(field, ["toi", "go"], "committed again, it stays as typed");
    assert!(
        e.undo_fix().is_none(),
        "a word shown as typed has nothing to give back"
    );
}

#[test]
fn backspace_after_a_word_typed_with_marks_is_left_to_the_app() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("tooi", ' '), ("gox", ' ')]);
    assert_eq!(field, ["tôi", "gõ"]);
    assert!(e.undo_fix().is_none());
}

#[test]
fn backspace_after_the_punctuation_that_ended_the_run_reopens_the_word() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", '.')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert!(undo_with_backspace(&mut e, &mut field));
    commit_reopened(&mut e, &mut field);
    assert_eq!(field, ["toi", "gõ", "phmi"]);
    assert_eq!(
        e.diacritics.as_ref().unwrap().run_len(),
        3,
        "the run goes on"
    );
    type_into(&mut e, &mut field, &[("rat", '.')]);
    let mut again = Vec::new();
    type_into(
        &mut e,
        &mut again,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(again[2], "phím", "not learned after once");
}

#[test]
fn a_reopened_word_typed_again_differently_is_guessed_afresh() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phimm", ' ')],
    );
    assert!(undo_with_backspace(&mut e, &mut field));
    e.process_key_event(KEY_BACKSPACE, 0);
    commit_reopened(&mut e, &mut field);
    assert_eq!(
        field,
        ["toi", "gõ", "phím"],
        "phim is no longer the word reopened, so it is guessed in turn"
    );
}

#[test]
fn only_the_key_right_after_the_fix_undoes_it() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    assert!(e.undo_fix().is_none(), "nothing typed");
    type_into(&mut e, &mut field, &[("tooi", ' '), ("gox", ' ')]);
    assert!(e.undo_fix().is_none(), "nothing guessed");
    type_into(&mut e, &mut field, &[("phmi", ' '), ("raats", ' ')]);
    assert!(e.undo_fix().is_none(), "a word came after the fix");
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    e.process_key_event(0xff50, 0); // Home, which the app moves the cursor with
    assert!(e.undo_fix().is_none(), "a key came after the fix");
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' '), ("", ' ')],
    );
    assert!(e.undo_fix().is_none(), "a second space came after the fix");
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    type_keys(&mut e, "phmi");
    e.process_key_event(0xff50, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field.last().map(String::as_str), Some("phím"));
    assert!(
        e.undo_fix().is_none(),
        "the key that fixed it went to the app"
    );
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    type_keys(&mut e, "phmi");
    e.process_key_event(KEY_TAB, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field.last().map(String::as_str), Some("phím"));
    assert!(
        e.undo_fix().is_none(),
        "Tab, which the app gets, came after it"
    );
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    type_keys(&mut e, "r");
    assert!(e.undo_fix().is_none(), "a letter came after the fix");
    e.reset();
    e.macro_enabled = true;
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' '), ("", ' ')],
    );
    assert!(
        e.undo_fix().is_none(),
        "a second space, which macros let the engine take"
    );
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    e.reset();
    assert!(e.undo_fix().is_none(), "the cursor moved");
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert!(e.undo_fix().is_some());
    assert!(e.undo_fix().is_none(), "one fix, undone once");
}

#[test]
fn an_undo_names_the_text_to_delete() {
    for (after, text) in [(' ', "phím "), ('.', "phím.")] {
        let mut e = engine_on(&shared_dictionary());
        let mut field = Vec::new();
        type_into(
            &mut e,
            &mut field,
            &[("toi", ' '), ("go", ' '), ("phmi", after)],
        );
        assert_eq!(e.undo_fix().as_deref(), Some(text));
    }
    let mut e = engine_on(&shared_dictionary());
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("tgp", "toi go phmi")]);
    let mut field = Vec::new();
    type_keys(&mut e, "tgp");
    e.process_key_event(KEY_TAB, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert_eq!(
        e.undo_fix().as_deref(),
        Some("phím"),
        "Tab adds nothing after it"
    );
}

#[test]
fn a_fix_not_applied_yet_is_not_undone() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    type_keys(&mut e, "phmi");
    e.process_key_event(KEY_SPACE, 0);
    commit_into(&mut e, &mut field);
    assert!(e.undo_fix().is_none(), "the field still shows phmi");
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(
        field,
        ["toi", "gõ", "phím"],
        "the fix is still there to apply"
    );
}

#[test]
fn an_undo_names_the_text_in_the_charset_of_the_field() {
    let mut e = engine_on(&shared_dictionary());
    e.output_charset = "VIQR".to_string();
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    let text = e.undo_fix().unwrap();
    assert_ne!(text, "phím ");
    assert_eq!(text, encode("VIQR", "phím "));
}

#[test]
fn a_word_taken_back_from_the_field_ends_the_run() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    e.rebuild_from_text("ngo");
    assert!(e.undo_fix().is_none(), "the field changed under the fix");
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
}

#[test]
fn a_tone_removed_from_the_word_being_typed_keeps_the_run() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "gox");
    e.rebuild_from_text("go");
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 1);
}

#[test]
fn backspace_the_app_gets_ends_the_run() {
    let mut e = engine_on(&shared_dictionary());
    // With macros on, the engine takes Backspace itself rather than passing it on unseen.
    e.macro_enabled = true;
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    assert!(
        !e.process_key_event(KEY_BACKSPACE, 0),
        "the app deletes the space"
    );
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
}

/// What the front end does with a key's commit and changes: the field must end with the old text,
/// which then makes way for the new.
fn commit_text_into(e: &mut BambooEngine, field: &mut String) {
    field.push_str(&e.pull_commit());
    if let Some((old, new)) = e.pull_field_change() {
        assert!(field.ends_with(&old), "{field:?} does not end with {old:?}");
        field.truncate(field.len() - old.len());
        field.push_str(&new);
    }
}

fn type_text(e: &mut BambooEngine, field: &mut String, words: &[(&str, char)]) {
    for &(keys, after) in words {
        type_keys(e, keys);
        e.process_key_event(after as u32, 0);
        commit_text_into(e, field);
    }
}

#[test]
fn changes_as_text_reach_the_words_pull_changes_reaches() {
    let typed: &[&[(&str, char)]] = &[
        &[("toi", ' '), ("go", ' '), ("phmi", '.')],
        &[("ban", ' '), ("thich", ' '), ("go", '.')],
        &[("toi", ' '), ("go", ' '), ("phim", ' ')],
    ];
    for &words in typed {
        let (mut e, mut twin) = (
            engine_on(&shared_dictionary()),
            engine_on(&shared_dictionary()),
        );
        let (mut text, mut field) = (String::new(), Vec::new());
        type_text(&mut e, &mut text, words);
        type_into(&mut twin, &mut field, words);
        assert_eq!(owned_words(&text), field, "{words:?}");
    }
}

#[test]
fn changes_as_text_are_in_the_charset_of_the_field() {
    let words = [("toi", ' '), ("go", ' '), ("phmi", '.')];
    let (mut e, mut twin) = (
        engine_on(&shared_dictionary()),
        engine_on(&shared_dictionary()),
    );
    e.output_charset = "VIQR".to_string();
    let (mut viqr, mut text) = (String::new(), String::new());
    type_text(&mut e, &mut viqr, &words);
    type_text(&mut twin, &mut text, &words);
    assert_eq!(viqr, encode("VIQR", &text));
    assert_ne!(viqr, text);
}

#[test]
fn a_change_as_text_keeps_what_lies_between_the_words() {
    let mut d = Diacritics::new(shared_dictionary(), learning_on());
    let mut field = "ban  thich go. ".to_string();
    d.committed(&field, "", true, &no_words_near, None);
    let (old, new) = d.pull_field_change().unwrap();
    assert!(field.ends_with(&old));
    field.truncate(field.len() - old.len());
    field.push_str(&new);
    assert_eq!(field, "ban  thích gỗ. ");
}

#[test]
fn a_change_after_the_cap_still_finds_its_text() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = String::new();
    type_text(&mut e, &mut field, &vec![("ta", ' '); timsen::MAX_RUN + 1]);
    type_text(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", '.')],
    );
    assert!(field.ends_with("ta tôi gõ phím."), "{field:?}");
}

#[test]
fn guessed_words_follow_the_tone_placement_setting() {
    for (style, shown) in [
        (ToneStyle::Modern, "ta hòa bình"),
        (ToneStyle::Traditional, "ta hoà bình"),
    ] {
        let mut e = engine_on(&shared_dictionary());
        let config = Config::builder()
            .free_tone_marking(true)
            .tone_style(style)
            .auto_correct(false)
            .w2u_mode(W2uMode::Everywhere)
            .build();
        e.preeditor.set_config(config);
        let mut field = String::new();
        type_text(
            &mut e,
            &mut field,
            &[("ta", ' '), ("hoa", ' '), ("binh", '.')],
        );
        assert!(field.starts_with(shown), "{style:?}: {field:?}");
    }
}

#[test]
fn only_the_word_that_ended_changes_without_the_whole_run() {
    for (whole, shown) in [(true, "ta bàn phím."), (false, "ta bạn phím.")] {
        let mut e = engine_on(&shared_dictionary());
        e.set_whole_run(whole);
        let mut field = String::new();
        type_text(
            &mut e,
            &mut field,
            &[("ta", ' '), ("ban", ' '), ("phim", '.')],
        );
        assert_eq!(field, shown, "whole run {whole}");
    }
}

#[test]
fn removing_diacritics_learns_the_run_and_guesses_nothing_after() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = String::new();
    type_text(&mut e, &mut field, &[("ngos", ' '), ("sen", ' ')]);
    e.remove_diacritics();
    assert!(!dictionary.lock().unwrap().is_empty(), "the run ended");
    type_text(&mut e, &mut field, &[("toi", ' '), ("go", '.')]);
    assert_eq!(field, "ngó sen toi go.");
}

#[test]
fn the_first_fix_after_a_sentence_can_be_undone() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("ta", '.'), ("mguoifw", ' ')]);
    assert_eq!(field.last().map(String::as_str), Some("người"));
    assert!(e.undo_fix().is_some());
}

/// A slip short of the fixing margin when its word ends, then a word that settles it.
const SHORT_THEN_SETTLED: [(&str, char); 3] = [("ta", '.'), ("goz", ' '), ("phim", ' ')];

#[test]
fn a_word_short_of_the_margin_is_fixed_once_the_next_word_ends() {
    for whole in [true, false] {
        let mut e = engine_on(&shared_dictionary());
        e.set_whole_run(whole);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &SHORT_THEN_SETTLED[..2]);
        assert_eq!(field, ["ta", "goz"], "not when it ends");
        type_into(&mut e, &mut field, &SHORT_THEN_SETTLED[2..]);
        let fixed = if whole { "gõ" } else { "goz" };
        assert_eq!(field, ["ta", fixed, "phím"], "whole run {whole}");
    }
}

#[test]
fn a_field_that_shows_its_text_from_the_second_word_gets_the_later_fix() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    e.set_whole_run(false);
    type_into(&mut e, &mut field, &[("ta", ' '), ("go", ' ')]);
    e.set_whole_run(true);
    // goz, typed with a mark key, was not left plain, so a later word may still fix it.
    type_into(&mut e, &mut field, &[("goz", ' ')]);
    assert_eq!(field, ["ta", "gõ", "goz"], "not when it ends");
    type_into(&mut e, &mut field, &[("phim", ' ')]);
    assert_eq!(field, ["ta", "gõ", "gõ", "phím"]);
}

/// z takes tones off, so it makes no tone a later fix could be told by.
#[test]
fn a_z_touched_near_s_still_gives_its_tone_to_a_later_fix() {
    let mut e = engine_on(&shared_dictionary());
    e.set_whole_run(true);
    e.set_adding_marks(false);
    let mut field = Vec::new();
    for c in "phimz raats ".chars() {
        let near = if c == 'z' { vec![(b's', 0.05)] } else { vec![] };
        e.next_tap = Some(near.into_iter().collect());
        e.process_key_event(c as u32, 0);
        if c == ' ' {
            commit_into(&mut e, &mut field);
            apply_changes(e.pull_changes(), &mut field);
        }
    }
    assert_eq!(field, ["phím", "rất"]);
}

#[test]
fn a_later_word_gives_no_marks_to_a_word_left_plain() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("go", ' '), ("ggo", ' ')]);
    assert_eq!(field, ["go", "ggo"], "not when it ends");
    type_into(&mut e, &mut field, &[("phim", ' ')]);
    assert_eq!(field, ["go", "ggo", "phím"]);
}

#[test]
fn a_later_fix_kept_back_offers_no_earlier_undo() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("go", ' '), ("ggo", ' '), ("phim", ' ')],
    );
    assert_eq!(field, ["go", "ggo", "phím"]);
    assert_eq!(e.earlier_fix_shown(), None);
}

#[test]
fn a_word_ending_a_full_run_keeps_its_own_end_when_the_next_word_rolls_it_over() {
    let mut e = engine_on(&real_dictionary());
    let mut field = Vec::new();
    let words: Vec<(&str, char)> = std::iter::repeat_n(("x", ' '), 198)
        .chain([("ta", ' '), ("cho", ' ')])
        .collect();
    type_into(&mut e, &mut field, &words);
    assert_eq!(field[199], "cho", "not when it ends");
    type_into(&mut e, &mut field, &[("x", ' ')]);
    assert_eq!(field[199], "cho");
}

#[test]
fn a_macro_that_begins_with_a_stop_is_the_key_after_the_word_before() {
    for whole in [false, true] {
        let field = |words: &[(&str, char)]| {
            let mut e = engine_on(&real_dictionary());
            e.set_whole_run(whole);
            e.macro_enabled = true;
            e.macro_table = macro_table(&[("zz", ". xin")]);
            let mut field = String::new();
            type_text(&mut e, &mut field, words);
            field
        };
        // As `ta ban .` typed: the stop is the key right after `ban`, which may still mark it.
        let expanded = field(&[("ta", ' '), ("ban", ' '), ("zz", ' ')]);
        assert_eq!(expanded, "ta bản . xin ", "whole run: {whole}");
    }
}

#[test]
fn a_word_left_last_by_backspace_is_marked_at_the_next_stop_in_the_last_word_only() {
    for (whole, expected) in [(false, "ta bản ."), (true, "ta ban .")] {
        let mut e = engine_on(&real_dictionary());
        e.set_whole_run(whole);
        let mut field = String::new();
        type_text(
            &mut e,
            &mut field,
            &[("ta", ' '), ("ban", ' '), ("phim", ' ')],
        );
        let shown = e.undo_fix().expect("phim was given marks");
        field.truncate(field.len() - shown.len());
        for _ in "phim".chars() {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        assert!(!e.process_key_event('.' as u32, 0));
        commit_text_into(&mut e, &mut field);
        // The app types the stop the engine forwards.
        field.push('.');
        assert_eq!(field, expected, "whole run: {whole}");
    }
}

#[test]
fn a_word_a_macro_wrote_is_left_plain_once_later_words_come() {
    let mut e = engine_on(&real_dictionary());
    e.set_whole_run(true);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("zz", "con ")]);
    let mut field = String::new();
    type_text(&mut e, &mut field, &[("Mai", ' ')]);
    // The trigger's keys are no mark typed for `con`.
    type_keys(&mut e, "zz");
    assert!(e.process_key_event(KEY_TAB, 0));
    commit_text_into(&mut e, &mut field);
    assert_eq!(field, "Mai con ");
    type_text(&mut e, &mut field, &[("phai", ' ')]);
    assert_eq!(field, "Mai con phải ");
}

#[test]
fn the_words_of_a_macro_ended_by_enter_end_together() {
    let mut e = engine_on(&real_dictionary());
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("zz", "ban oi")]);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("ta", ' ')]);
    type_keys(&mut e, "zz");
    e.process_key_event(KEY_RETURN, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["ta", "bạn", "ơi"]);
}

/// Backspace after the fix a later word made: what the field shows from the fixed word on becomes
/// what was typed there.
fn undo_earlier_with_backspace(e: &mut BambooEngine, field: &mut Vec<String>) -> bool {
    let Some(old) = e.earlier_fix_shown() else {
        return false;
    };
    assert_eq!(e.earlier_fix_shown(), Some(old.clone()), "only looks");
    let new = e.undo_earlier_fix().unwrap();
    assert_eq!(e.earlier_fix_shown(), None);
    let (old, new) = (diacritics::words_of(&old), diacritics::words_of(&new));
    let from = field.len() - old.len();
    assert_eq!(field[from..], old);
    field.truncate(from);
    field.extend(new.into_iter().map(str::to_string));
    true
}

#[test]
fn backspace_right_after_a_later_fix_takes_it_back() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &SHORT_THEN_SETTLED);
    assert_eq!(field, ["ta", "gõ", "phím"]);
    assert!(
        e.undo_fix().is_none(),
        "the fix before the marked last word goes first"
    );
    assert!(undo_earlier_with_backspace(&mut e, &mut field));
    assert_eq!(field, ["ta", "goz", "phím"]);
    assert!(!undo_earlier_with_backspace(&mut e, &mut field), "once");
    type_into(&mut e, &mut field, &[("nay", '.')]);
    assert_eq!(field, ["ta", "goz", "phím", "này"]);
    let mut later = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut later, &mut field, &SHORT_THEN_SETTLED);
    assert_eq!(field, ["ta", "gõ", "phím"], "not learned after once");
}

/// An engine on the same table and learning as another, as in another field.
fn engine_sharing(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    learning: &Arc<Learning>,
) -> BambooEngine {
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(dictionary), Arc::clone(learning));
    e
}

/// Types `SHORT_THEN_SETTLED` in another field, puts its fix back when `back`, and ends the run.
/// Returns what the field showed before that.
fn later_fix_round(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    learning: &Arc<Learning>,
    back: bool,
) -> Vec<String> {
    let mut e = engine_sharing(dictionary, learning);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &SHORT_THEN_SETTLED);
    let shown = field.clone();
    if back {
        assert!(undo_earlier_with_backspace(&mut e, &mut field));
    }
    type_into(&mut e, &mut field, &[("nay", '.')]);
    shown
}

#[test]
fn a_later_fix_put_back_twice_is_kept() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    for round in 1..=2 {
        let shown = later_fix_round(&dictionary, &learning, true);
        assert_eq!(shown, ["ta", "gõ", "phím"], "round {round}");
    }
    let shown = later_fix_round(&dictionary, &learning, false);
    assert_eq!(shown, ["ta", "goz", "phím"]);
}

#[test]
fn a_last_word_fixed_before_punctuation_put_back_twice_is_kept() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let typed = [("toi", ' '), ("go", ' '), ("phmi", '.')];
    for round in 1..=2 {
        let mut e = engine_sharing(&dictionary, &learning);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &typed);
        assert_eq!(field[2], "phím", "round {round}");
        assert!(undo_with_backspace(&mut e, &mut field));
        commit_reopened(&mut e, &mut field);
        type_into(&mut e, &mut field, &[("rat", '.')]);
    }
    let mut e = engine_sharing(&dictionary, &learning);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field[2], "phmi");
}

#[test]
fn a_later_fix_before_punctuation_put_back_twice_is_kept() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let typed = [("goz", ' '), ("phim", '.')];
    for round in 1..=2 {
        let mut e = engine_sharing(&dictionary, &learning);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &typed);
        assert_eq!(field, ["gõ", "phím"], "round {round}");
        assert!(e.undo_earlier_fix().is_some());
        e.reset();
    }
    let mut e = engine_sharing(&dictionary, &learning);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["goz", "phím"]);
}

fn go_near(_: &str) -> Vec<WordNear> {
    let slip = Slip {
        cost: 1.0,
        swapped: false,
        beside: false,
        touched: false,
        no_onset: false,
        carried: 0.0,
        mends: false,
    };
    vec![WordNear {
        word: "gõ".to_string(),
        slip,
    }]
}

/// Commits tôi and then ngo, a macro's text or typed, which is fixed; undoes the fix and commits
/// ngo again unchanged.
fn ngo_put_back(d: &mut Diacritics, typed: bool) {
    let mut field = Vec::new();
    d.committed("toi ", "toi ", true, &no_words_near, None);
    field.push("toi".to_string());
    let keys = if typed { "ngo " } else { "" };
    d.committed("ngo ", keys, typed, &go_near, None);
    field.push("ngo".to_string());
    apply_changes(d.pull_changes(), &mut field);
    assert_eq!(field, ["toi", "gõ"], "fixed");
    assert!(d.undo_fix().is_some());
    d.committed("ngo.", "ngo.", true, &no_words_near, None);
}

#[test]
fn a_macro_word_put_back_does_not_count_toward_keeping_a_word() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    for typed in [false, false, true] {
        let mut d = Diacritics::new(Arc::clone(&dictionary), Arc::clone(&learning));
        ngo_put_back(&mut d, typed);
    }
    let mut d = Diacritics::new(Arc::clone(&dictionary), Arc::clone(&learning));
    let mut field = vec!["toi".to_string(), "ngo".to_string()];
    d.committed("toi ", "toi ", true, &no_words_near, None);
    d.committed("ngo ", "ngo ", true, &go_near, None);
    apply_changes(d.pull_changes(), &mut field);
    assert_eq!(field, ["toi", "gõ"], "put back once only");
}

#[test]
fn take_backs_count_with_a_fix_left_alone_between_them() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    for back in [true, false, true] {
        let shown = later_fix_round(&dictionary, &learning, back);
        assert_eq!(shown, ["ta", "gõ", "phím"]);
    }
    let shown = later_fix_round(&dictionary, &learning, false);
    assert_eq!(shown, ["ta", "goz", "phím"]);
}

#[test]
fn forgetting_starts_the_count_again() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    later_fix_round(&dictionary, &learning, true);
    learning.forgot();
    later_fix_round(&dictionary, &learning, true);
    let shown = later_fix_round(&dictionary, &learning, false);
    assert_eq!(shown, ["ta", "gõ", "phím"]);
}

#[test]
fn the_first_word_of_a_field_still_empty_when_it_ends_gets_the_later_fix() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    e.set_whole_run(false);
    type_into(&mut e, &mut field, &[("goz", ' ')]);
    e.set_whole_run(true);
    type_into(&mut e, &mut field, &[("phim", ' ')]);
    assert_eq!(field, ["gõ", "phím"]);
}

#[test]
fn taking_a_later_fix_back_changes_that_word_alone() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    // phums, typed with a mark key, was not left plain, so the next word may still fix it.
    let typed = [("ta", ' '), ("ban", ' '), ("phums", ' '), ("nay", ' ')];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["ta", "bàn", "phím", "này"]);
    assert!(undo_earlier_with_backspace(&mut e, &mut field));
    // Without phím after it the run reads bạn again, but the field was checked for one word.
    assert_eq!(field, ["ta", "bàn", "phúm", "này"]);
}

#[test]
fn a_fix_shown_before_a_forget_can_still_be_taken_back() {
    let learning = learning_on();
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(shared_dictionary(), Arc::clone(&learning));
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("goz", ' '), ("phim", '.')]);
    assert_eq!(field, ["gõ", "phím"]);
    learning.forgot();
    assert_eq!(e.undo_earlier_fix(), Some("goz phím.".to_string()));
}

#[test]
fn a_later_fix_is_taken_back_after_the_key_that_ended_its_run() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("goz", ' '), ("phim", '.')]);
    assert_eq!(field, ["gõ", "phím"]);
    assert_eq!(e.earlier_fix_shown(), Some("gõ phím.".to_string()));
    assert_eq!(e.undo_earlier_fix(), Some("goz phím.".to_string()));
    let mut later = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut later, &mut field, &[("goz", ' '), ("phim", '.')]);
    assert_eq!(field, ["gõ", "phím"], "not learned after once");
}

#[test]
fn a_later_fix_is_taken_back_only_by_the_next_key() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &SHORT_THEN_SETTLED);
    type_into(&mut e, &mut field, &[("nay", ' ')]);
    assert_eq!(e.undo_earlier_fix(), None, "after another word");
    let mut e = engine_on(&shared_dictionary());
    type_into(&mut e, &mut Vec::new(), &SHORT_THEN_SETTLED);
    e.process_key_event(KEY_RETURN, 0);
    assert_eq!(e.undo_earlier_fix(), None, "after a key that ends the run");
    let mut e = engine_on(&shared_dictionary());
    type_into(&mut e, &mut Vec::new(), &SHORT_THEN_SETTLED);
    e.set_private(true);
    assert_eq!(e.undo_earlier_fix(), None, "in a private field");
    let mut e = engine_on(&shared_dictionary());
    type_into(&mut e, &mut Vec::new(), &SHORT_THEN_SETTLED[..2]);
    type_keys(&mut e, "phim ");
    assert_eq!(e.undo_earlier_fix(), None, "before the field shows the fix");
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    let fixed_at_its_end = [("toi", ' '), ("go", ' '), ("phmi", ' '), ("nay", ' ')];
    type_into(&mut e, &mut field, &fixed_at_its_end);
    assert_eq!(field[2], "phím");
    assert_eq!(e.undo_earlier_fix(), None, "a fix made when its word ended");
}

/// gỗ typed where the words around it want gõ: one o too many.
const MARK_SLIPPED: [(&str, char); 3] = [("tooi", ' '), ("goox", ' '), ("phim", ' ')];

fn marks_on(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> BambooEngine {
    let mut e = engine_on(dictionary);
    e.set_fix_marks(true);
    e
}

#[test]
fn a_word_with_its_marks_mistyped_is_fixed_once_the_next_word_ends() {
    let mut e = marks_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARK_SLIPPED[..2]);
    assert_eq!(field, ["tôi", "gỗ"], "not when it ends");
    type_into(&mut e, &mut field, &MARK_SLIPPED[2..]);
    assert_eq!(field, ["tôi", "gõ", "phím"]);
}

#[test]
fn marks_are_fixed_only_when_asked_for_and_with_the_whole_run() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARK_SLIPPED);
    assert_eq!(field, ["tôi", "gỗ", "phím"], "off");
    let mut e = marks_on(&shared_dictionary());
    e.set_fixing(None);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARK_SLIPPED);
    assert_eq!(field, ["tôi", "gỗ", "phím"], "without fixing");
    let mut e = marks_on(&shared_dictionary());
    e.set_whole_run(false);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARK_SLIPPED);
    assert_eq!(field, ["tôi", "gỗ", "phím"], "last word only");
}

#[test]
fn a_word_whose_marks_fit_the_words_around_it_is_kept() {
    let mut e = marks_on(&shared_dictionary());
    let mut field = Vec::new();
    let typed = [
        ("tooi", ' '),
        ("gox", ' '),
        ("phim", ' '),
        ("banf", ' '),
        ("goox", ' '),
    ];
    type_into(&mut e, &mut field, &typed);
    type_into(&mut e, &mut field, &[("lim", ' ')]);
    assert_eq!(field, ["tôi", "gõ", "phím", "bàn", "gỗ", "lim"]);
}

#[test]
fn a_mistyped_word_is_still_fixed_from_keys_near_it_with_marks_on() {
    let mut e = marks_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &SHORT_THEN_SETTLED);
    assert_eq!(field, ["ta", "gõ", "phím"]);
}

#[test]
fn backspace_after_a_marks_fix_twice_keeps_the_word() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    for round in 1..=2 {
        let mut e = engine_sharing(&dictionary, &learning);
        e.set_fix_marks(true);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &MARK_SLIPPED);
        assert_eq!(field, ["tôi", "gõ", "phím"], "round {round}");
        assert!(undo_earlier_with_backspace(&mut e, &mut field));
        assert_eq!(field, ["tôi", "gỗ", "phím"]);
        type_into(&mut e, &mut field, &[("nay", '.')]);
    }
    let mut e = engine_sharing(&dictionary, &learning);
    e.set_fix_marks(true);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARK_SLIPPED);
    assert_eq!(field, ["tôi", "gỗ", "phím"], "learned as typed");
}

#[test]
fn a_viqr_word_begun_before_a_forget_is_not_learned() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut e = engine_sharing(&dictionary, &learning);
    e.output_charset = "VIQR".to_string();
    let mut field = String::new();
    type_keys(&mut e, "zef");
    learning.forgot();
    type_text(&mut e, &mut field, &[("n", '.')]);
    assert_eq!(new_weight(&dictionary), 0, "{field:?}");
}

#[test]
fn a_charset_change_ends_the_run_kept_in_the_old_one() {
    let mut e = engine_on(&shared_dictionary());
    e.output_charset = "VIQR".to_string();
    let mut field = String::new();
    type_text(&mut e, &mut field, &[("ta", ' '), ("ban", ' ')]);
    e.set_output_charset("Unicode".to_string());
    type_text(&mut e, &mut field, &[("ta", ' '), ("phim", '.')]);
    assert_eq!(field, format!("{}ta phím.", encode("VIQR", "ta bạn ")));
}

#[test]
fn changes_as_text_hold_a_tab_a_macro_committed() {
    let mut e = engine_on(&shared_dictionary());
    e.diacritics_mut()
        .unwrap()
        .committed("ta toi\tgo. ", "", true, &no_words_near, None);
    let text = e.pull_changes_text();
    let (length, rest) = text.split_once('\t').unwrap();
    let (old, new) = rest.split_at(length.parse().unwrap());
    assert_eq!((old, new), ("toi\tgo. ", "tôi\tgo. "));
}

#[test]
fn ending_a_word_keeps_the_run_that_a_reset_ends() {
    for end_word in [true, false] {
        let mut e = engine_on(&shared_dictionary());
        let mut field = String::new();
        for (keys, after) in [("toi", ' '), ("go", ' '), ("phmi", ' ')] {
            type_text(&mut e, &mut field, &[(keys, after)]);
            if end_word {
                e.end_word();
            } else {
                e.reset();
            }
        }
        let run = e.diacritics.as_ref().unwrap().run_len();
        assert_eq!(run, if end_word { 3 } else { 0 });
        assert_eq!(e.undo_fix().is_some(), end_word);
    }
}

#[test]
fn a_private_field_undoes_nothing() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    e.set_private(true);
    assert!(e.undo_fix().is_none());
}

#[test]
fn fixing_switched_off_leaves_the_typo_from_the_next_run() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    e.set_fixing(None);
    type_into(&mut e, &mut field, &[("phmi", '.')]);
    assert_eq!(field[2], "phím", "the run already open still fixes");
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field[5], "phmi");
}

#[test]
fn each_fixing_margin_fixes_only_what_wins_by_it() {
    // cno is fixed from the middle margin down, ggo only at the lowest.
    let typos: [(&[(&str, char)], &str); 2] = [
        (&[("ta", ' ')], "cno"),
        (&[("toi", ' '), ("go", ' ')], "ggo"),
    ];
    for (margin, fixed) in [
        (Some(4.0), ["cno", "ggo"]),
        (Some(3.0), ["có", "ggo"]),
        (Some(2.0), ["có", "gõ"]),
        (None, ["cno", "ggo"]),
    ] {
        for ((before, typo), fixed) in typos.into_iter().zip(fixed) {
            let mut e = engine_on(&shared_dictionary());
            e.set_fixing(margin);
            let mut field = Vec::new();
            type_into(&mut e, &mut field, before);
            type_into(&mut e, &mut field, &[(typo, '.')]);
            assert_eq!(
                field.last().map(String::as_str),
                Some(fixed),
                "{typo} at {margin:?}"
            );
        }
    }
}

#[test]
fn fixing_switched_off_holds_past_the_cap() {
    for on in [true, false] {
        let mut e = engine_on(&shared_dictionary());
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &vec![("ta", ' '); timsen::MAX_RUN]);
        e.set_fixing(on.then_some(timsen::FIX_MARGIN));
        type_into(
            &mut e,
            &mut field,
            &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
        );
        let fixed = if on { "phím" } else { "phmi" };
        assert_eq!(
            field[timsen::MAX_RUN + 2],
            fixed,
            "the run after the cap, fixing {on}"
        );
    }
}

#[test]
fn changes_pulled_late_still_find_their_words() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    for keys in ["toi", "go", "phim"] {
        type_keys(&mut e, keys);
        e.process_key_event(KEY_SPACE, 0);
        commit_into(&mut e, &mut field);
    }
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["toi", "gõ", "phím"]);
}

#[test]
fn punctuation_ends_the_run_and_learns_only_words_typed_with_marks() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", '.')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert!(
        dictionary.lock().unwrap().is_empty(),
        "guessed words are not learned"
    );
    type_into(&mut e, &mut field, &[("ngos", ' '), ("sen", ' ')]);
    assert!(
        dictionary.lock().unwrap().is_empty(),
        "nothing learned before the run ends"
    );
    type_into(&mut e, &mut field, &[("toi", '.')]);
    assert!(!dictionary.lock().unwrap().is_empty());
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
}

#[test]
fn enter_and_a_forwarded_symbol_end_the_run() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    type_into(&mut e, &mut Vec::new(), &[("ngos", ' ')]);
    type_keys(&mut e, "sen");
    e.process_key_event(KEY_RETURN, 0);
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
    assert!(!dictionary.lock().unwrap().is_empty());
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    type_into(&mut e, &mut Vec::new(), &[("ngos", ' '), ("sen", ' ')]);
    e.process_key_event('.' as u32, 0);
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
    assert!(!dictionary.lock().unwrap().is_empty());
}

#[test]
fn a_reset_ends_the_run_without_changing_the_field() {
    let mut ended = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut ended,
        &mut field,
        &[("ban", ' '), ("thich", ' '), ("go", '.')],
    );
    let mut e = engine_on(&shared_dictionary());
    let mut open = Vec::new();
    type_into(
        &mut e,
        &mut open,
        &[("ban", ' '), ("thich", ' '), ("go", ' ')],
    );
    assert_ne!(field, open, "ending the run would change the field");
    e.reset();
    assert!(e.pull_changes().is_empty());
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
}

#[test]
fn a_private_field_never_reaches_timsen() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("ngos", ' '), ("sen", ' ')]);
    e.set_private(true);
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", '.')],
    );
    assert_eq!(field, ["ngó", "sen", "toi", "go", "phim"]);
    assert!(
        dictionary.lock().unwrap().is_empty(),
        "what waited was dropped"
    );
    e.set_private(false);
    type_into(&mut e, &mut field, &[("go", ' ')]);
    assert_eq!(field[5], "go", "a field once private stays off");
}

#[test]
fn a_word_half_typed_in_a_private_field_is_never_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    type_keys(&mut e, "ngos");
    e.set_private(true);
    e.set_private(false);
    type_into(&mut e, &mut Vec::new(), &[("", ' '), ("sen", '.')]);
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn what_one_field_learns_the_next_run_in_another_restores() {
    let dictionary = shared_dictionary();
    let (mut first, mut second) = (engine_on(&dictionary), engine_on(&dictionary));
    let mut field = Vec::new();
    let typed = [("ta", ' '), ("ngo", ' '), ("sen", '.')];
    type_into(&mut second, &mut field, &typed);
    // The table lacks ngo, so it stays as typed until the dictionary learns ngó.
    assert_eq!(
        field,
        ["ta", "ngo", "sen"],
        "the table alone does not restore it"
    );
    type_into(&mut first, &mut Vec::new(), &[("ngos", ' '), ("sen", '.')]);
    field.clear();
    type_into(&mut second, &mut field, &typed);
    assert_eq!(field, ["ta", "ngó", "sen"]);
}

fn engine_learning(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    learning: &Arc<Learning>,
) -> BambooEngine {
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(dictionary), Arc::clone(learning));
    e
}

#[test]
fn nothing_is_learned_while_learning_is_off() {
    let dictionary = shared_dictionary();
    let mut e = engine_learning(&dictionary, &Arc::new(Learning::new(false)));
    type_into(&mut e, &mut Vec::new(), &[("ngos", ' '), ("sen", '.')]);
    e.reset();
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn a_run_open_when_learning_is_turned_off_is_never_learned() {
    for back_on in [false, true] {
        let dictionary = shared_dictionary();
        let learning = Arc::new(Learning::new(true));
        let mut e = engine_learning(&dictionary, &learning);
        type_into(&mut e, &mut Vec::new(), &[("ngos", ' ')]);
        learning.set(false);
        if back_on {
            learning.set(true);
        }
        type_into(&mut e, &mut Vec::new(), &[("sen", '.')]);
        assert!(dictionary.lock().unwrap().is_empty(), "back on: {back_on}");
        // The next run starts after the change and learns again.
        learning.set(true);
        type_into(&mut e, &mut Vec::new(), &[("ngos", ' '), ("sen", '.')]);
        assert!(!dictionary.lock().unwrap().is_empty(), "back on: {back_on}");
    }
}

#[test]
fn a_full_run_typed_while_learning_was_off_is_never_learned() {
    let dictionary = shared_dictionary();
    let learning = Arc::new(Learning::new(true));
    let mut e = engine_learning(&dictionary, &learning);
    type_into(&mut e, &mut Vec::new(), &[("ngos", ' ')]);
    learning.set(false);
    // Past the cap the run goes on as a new one, started while learning was off.
    let words = vec![("ngos", ' '); timsen::MAX_RUN + 5];
    type_into(&mut e, &mut Vec::new(), &words);
    learning.set(true);
    type_into(&mut e, &mut Vec::new(), &[("sen", '.')]);
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn a_macro_is_never_learned_whichever_key_expands_it() {
    for key in [KEY_SPACE, '.' as u32, KEY_TAB, KEY_RETURN] {
        let dictionary = shared_dictionary();
        let mut e = engine_on(&dictionary);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("nsen", "ngó sen")]);
        type_keys(&mut e, "nsen");
        e.process_key_event(key, 0);
        assert!(e.pull_commit().starts_with("ngó sen"), "{key}");
        e.reset();
        assert!(dictionary.lock().unwrap().is_empty(), "{key}");
    }
}

#[test]
fn a_chat_abbreviation_is_never_guessed_again() {
    let mut e = engine_on(&shared_dictionary());
    e.shorthand = shorthand(&[("bn", "ban")]);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("bn", ' '), ("phim", '.')]);
    assert_eq!(field, ["ban", "phím"]);
}

#[test]
fn an_abbreviation_taken_back_is_not_guessed_or_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.shorthand = shorthand(&[("toi", "tao")]);
    type_keys(&mut e, "toi ");
    take_back(&mut e, "toi");
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("", ' '), ("go", '.')]);
    assert_eq!(field[0], "toi");
    e.reset();
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn a_chat_abbreviation_is_never_learned() {
    for key in [KEY_SPACE, '.' as u32, KEY_RETURN] {
        let dictionary = shared_dictionary();
        let mut e = engine_on(&dictionary);
        e.shorthand = shorthand(&[("nsen", "ngó sen")]);
        type_keys(&mut e, "nsen");
        e.process_key_event(key, 0);
        assert!(e.pull_commit().starts_with("ngó sen"), "{key}");
        e.reset();
        assert!(dictionary.lock().unwrap().is_empty(), "{key}");
    }
}

/// Commits `keys` ended by `end`, then does what the front end does on Backspace right after: the
/// app deletes the last character, and the word before the cursor, `taken`, is taken back to type
/// on. It is ended by '.'.
fn take_back_and_end(e: &mut BambooEngine, keys: &str, end: u32, taken: &str) {
    type_keys(e, keys);
    e.process_key_event(end, 0);
    e.pull_commit();
    assert!(!e.process_key_event(KEY_BACKSPACE, 0));
    e.reopen_committed(taken);
    e.process_key_event('.' as u32, 0);
    e.reset();
}

#[test]
fn a_macro_word_taken_back_by_backspace_is_never_learned() {
    // A Space or Tab after the word is deleted; with none, its last letter is.
    for (expansion, end, taken) in [
        ("ngó", KEY_SPACE, "ngó"),
        ("ngó1", KEY_SPACE, "ngó1"),
        ("ngón", KEY_TAB, "ngó"),
    ] {
        let dictionary = shared_dictionary();
        let mut e = engine_on(&dictionary);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("nsen", expansion)]);
        take_back_and_end(&mut e, "nsen", end, taken);
        assert!(dictionary.lock().unwrap().is_empty(), "{expansion}");
    }
}

#[test]
fn a_letter_taken_back_after_a_macro_is_still_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("nsen", "ngó thư")]);
    type_keys(&mut e, "nsen");
    e.process_key_event(KEY_SPACE, 0);
    e.pull_commit();
    // A new cell shows the letter whose key went to the app before the field.
    e.reset();
    e.rebuild_from_text("n");
    type_keys(&mut e, "gos");
    e.process_key_event('.' as u32, 0);
    e.reset();
    assert!(!dictionary.lock().unwrap().is_empty());
}

/// A macro's word fixed and the fix undone, as the engine does when the key after it is Backspace.
fn undone_macro_word(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> Diacritics {
    let mut d = Diacritics::new(Arc::clone(dictionary), learning_on());
    let mut field = Vec::new();
    d.committed("toi ", "toi ", true, &no_words_near, None);
    field.push("toi".to_string());
    d.committed("ngo ", "", false, &no_words_near, None);
    field.push("ngo".to_string());
    apply_changes(d.pull_changes(), &mut field);
    assert_eq!(field, ["toi", "gõ"], "the macro's word is fixed");
    assert!(d.undo_fix().is_some());
    d
}

#[test]
fn an_undone_macro_word_is_never_learned() {
    let dictionary = shared_dictionary();
    let mut d = undone_macro_word(&dictionary);
    d.committed("ngo.", "ngo.", true, &no_words_near, None);
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn a_word_typed_after_an_undone_macro_word_is_learned() {
    let dictionary = shared_dictionary();
    let mut d = undone_macro_word(&dictionary);
    // The reopened word is erased and another typed in its place.
    d.committed("ngó.", "ngos.", true, &no_words_near, None);
    assert!(!dictionary.lock().unwrap().is_empty());
}

#[test]
fn words_typed_beside_a_macro_are_still_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("nsen", "ngó sen")]);
    type_into(&mut e, &mut Vec::new(), &[("nsen", ' '), ("ngos", '.')]);
    assert!(!dictionary.lock().unwrap().is_empty());
}

/// Types `rest` into `field`, then `last` ended by the key `end`.
fn type_ending(
    e: &mut BambooEngine,
    field: &mut Vec<String>,
    rest: &[(&str, char)],
    last: &str,
    end: u32,
) {
    type_into(e, field, rest);
    type_keys(e, last);
    e.process_key_event(end, 0);
    commit_into(e, field);
    apply_changes(e.pull_changes(), field);
}

/// A field whose run opened with `opening`, while the dictionary held ngó sen, goes on after
/// everything learned is forgotten. Returns the field and whether anything was learned.
fn typed_across_a_forget(
    opening: &[(&str, char)],
    go_on: impl FnOnce(&mut BambooEngine, &mut Vec<String>),
) -> (Vec<String>, bool) {
    let dictionary = shared_dictionary();
    let learning = learning_on();
    let mut teacher = engine_learning(&dictionary, &learning);
    type_into(
        &mut teacher,
        &mut Vec::new(),
        &[("ngos", ' '), ("sen", '.')],
    );
    let mut e = engine_learning(&dictionary, &learning);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, opening);
    dictionary.lock().unwrap().clear();
    learning.forgot();
    go_on(&mut e, &mut field);
    e.reset();
    let learned = !dictionary.lock().unwrap().is_empty();
    (field, learned)
}

#[test]
fn a_run_open_across_a_forget_stops_guessing_with_what_was_forgotten() {
    for end in ['.' as u32, KEY_TAB] {
        let mut never_learned = Vec::new();
        let mut e = engine_on(&shared_dictionary());
        type_ending(
            &mut e,
            &mut never_learned,
            &[("ta", ' '), ("ngo", ' ')],
            "sen",
            end,
        );
        let (field, _) = typed_across_a_forget(&[("ta", ' ')], |e, field| {
            type_ending(e, field, &[("ngo", ' ')], "sen", end);
        });
        assert_eq!(field, never_learned, "{end}");
    }
}

#[test]
fn a_run_open_across_a_forget_learns_nothing() {
    let (_, learned) = typed_across_a_forget(&[("ngos", ' ')], |e, field| {
        type_into(e, field, &[("sen", '.')]);
    });
    assert!(!learned, "typing on");
    // Turning Đoán dấu off ends the run with nothing committed first.
    let (_, learned) = typed_across_a_forget(&[("ngos", ' ')], |e, _| e.remove_diacritics());
    assert!(!learned, "turned off");
}

#[test]
fn a_run_goes_on_past_the_cap() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    let words = vec![("ta", ' '); timsen::MAX_RUN + 1];
    type_into(&mut e, &mut field, &words);
    assert_eq!(field.len(), timsen::MAX_RUN + 1);
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 1);
}

#[test]
fn a_commit_across_the_cap_restores_both_runs() {
    let mut d = Diacritics::new(shared_dictionary(), learning_on());
    let mut field = Vec::new();
    for _ in 0..timsen::MAX_RUN - 1 {
        d.committed("ta ", "ta ", true, &no_words_near, None);
        field.push("ta".to_string());
    }
    // A macro can commit several words at once; the first fills the run, the second starts the next.
    d.committed("toi go ", "toi go ", true, &no_words_near, None);
    field.extend(["toi".to_string(), "go".to_string()]);
    apply_changes(d.pull_changes(), &mut field);
    assert_eq!(field[timsen::MAX_RUN - 1..], ["tôi", "gõ"]);
}

#[test]
fn digits_split_words_and_end_the_run() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("ta", ' '), ("toi1", ' ')]);
    assert_eq!(field, ["ta", "tôi"]);
    assert_eq!(e.diacritics.as_ref().unwrap().run_len(), 0);
}

fn owned_words(text: &str) -> Vec<String> {
    diacritics::words_of(text)
        .into_iter()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_commit_of_two_sentences_ends_the_run_between_them() {
    let mut whole = Diacritics::new(shared_dictionary(), learning_on());
    let mut parts = Diacritics::new(shared_dictionary(), learning_on());
    let (mut one, mut two) = (Vec::new(), Vec::new());
    whole.committed("ban thich go. phim ", "", true, &no_words_near, None);
    one.extend(owned_words("ban thich go. phim "));
    apply_changes(whole.pull_changes(), &mut one);
    for text in ["ban thich go.", " phim "] {
        parts.committed(text, "", true, &no_words_near, None);
        two.extend(owned_words(text));
        apply_changes(parts.pull_changes(), &mut two);
    }
    assert_eq!(one, two);
    assert_eq!(one[2], "gỗ");
}

#[test]
fn a_private_word_reopened_after_its_commit_is_never_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.set_private(true);
    type_keys(&mut e, "ngos");
    e.set_private(false);
    e.process_key_event(KEY_SPACE, 0);
    e.rebuild_from_text("ngó");
    e.process_key_event(KEY_SPACE, 0);
    type_into(&mut e, &mut Vec::new(), &[("sen", '.')]);
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn a_digit_inside_a_commit_ends_the_run_there() {
    let mut d = Diacritics::new(shared_dictionary(), learning_on());
    let mut field = Vec::new();
    // A macro can commit a digit inside the text; the run ends at it, as at a period.
    d.committed("ban thich go1 ", "", true, &no_words_near, None);
    field.extend(owned_words("ban thich go1 "));
    apply_changes(d.pull_changes(), &mut field);
    assert_eq!(field, ["ban", "thích", "gỗ"]);
}

#[test]
fn a_private_word_rebuilt_by_backspace_is_still_never_learned() {
    let dictionary = shared_dictionary();
    let mut e = new_test_engine(&["tôi"], true);
    e.keep_guard = Arc::new(["zzz".to_string()].into_iter().collect());
    e.set_diacritics(Arc::clone(&dictionary), learning_on());
    e.set_private(true);
    e.rebuild_from_text("tôi");
    e.set_private(false);
    type_keys(&mut e, "q");
    e.process_key_event(KEY_BACKSPACE, 0);
    e.process_key_event('.' as u32, 0);
    assert!(
        e.pull_commit().contains("tôi"),
        "the word is committed after all"
    );
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn restoring_text_reads_each_stretch_between_punctuation_as_one_run() {
    let runs = std::cell::RefCell::new(Vec::new());
    let out = diacritics::restore_runs("Toi, go  phim! 12 ab", |words| {
        runs.borrow_mut().push(words.join(" "));
        words.iter().map(|w| w.to_uppercase()).collect()
    });
    assert_eq!(
        out, "TOI, GO  PHIM! 12 AB",
        "what lies between the words stays"
    );
    assert_eq!(runs.into_inner(), ["Toi", "go phim", "ab"]);
}

#[test]
fn text_typed_without_marks_gets_them_for_cuu_chu() {
    let mut e = engine_on(&shared_dictionary());
    assert_eq!(
        e.restore_text("toi go phim").as_deref(),
        Some("tôi gõ phím")
    );
    assert_eq!(e.restore_text("ban phim.").as_deref(), Some("bàn phím."));
    assert_eq!(e.restore_text("tôi"), None, "nothing to change");
    e.set_private(true);
    assert_eq!(
        e.restore_text("toi go phim"),
        None,
        "never in a private field"
    );
}

#[test]
fn a_selection_keeps_what_lies_between_its_words() {
    let pieces = diacritics::selection_pieces("Toi, go  phim! 12 ab", |words| {
        (words.iter())
            .map(|w| diacritics::Piece::Word {
                typed: w.to_string(),
                shown: w.to_uppercase(),
                sure: true,
                choices: vec![w.to_string()],
            })
            .collect()
    });
    let text: String = pieces.iter().map(diacritics::Piece::text).collect();
    assert_eq!(text, "TOI, GO  PHIM! 12 AB");
    let kept: Vec<&str> = (pieces.iter())
        .filter_map(|p| match p {
            diacritics::Piece::Kept(t) => Some(t.as_str()),
            diacritics::Piece::Word { .. } => None,
        })
        .collect();
    assert_eq!(kept, [", ", "  ", "! 12 "]);
}

#[test]
fn a_selection_leaves_its_chat_words_as_they_are() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
    let table = timsen::Table::open(path).unwrap();
    let dictionary = Arc::new(std::sync::Mutex::new(timsen::Dictionary::new(Arc::new(
        table,
    ))));
    let e = engine_on(&dictionary);
    let pieces = e.restore_selection("tôi huông rồi").unwrap();
    let text: String = pieces.iter().map(diacritics::Piece::text).collect();
    assert_eq!(text, "tôi huông rồi");
    let huong = pieces.iter().find(|p| p.text() == "huông");
    assert!(
        matches!(huong, Some(diacritics::Piece::Word { choices, .. }) if choices.is_empty()),
        "{huong:?}"
    );
}

#[test]
fn a_selection_gets_marks_and_says_which_words_to_ask_about() {
    let mut e = engine_on(&shared_dictionary());
    let pieces = e.restore_selection("toi go phim.").unwrap();
    let text: String = pieces.iter().map(diacritics::Piece::text).collect();
    assert_eq!(text, "tôi gõ phím.");
    assert!(pieces.iter().all(|p| match p {
        diacritics::Piece::Word { sure, choices, .. } => *sure && !choices.is_empty(),
        diacritics::Piece::Kept(_) => true,
    }));
    e.set_private(true);
    assert_eq!(
        e.restore_selection("toi go phim"),
        None,
        "never in a private field"
    );
    let mut viqr = engine_on(&shared_dictionary());
    viqr.set_output_charset("VIQR".to_string());
    assert_eq!(viqr.restore_selection("yoga."), None, "Unicode output only");
    assert_eq!(
        new_test_engine(&[], false).restore_selection("toi"),
        None,
        "needs a table"
    );
}

#[test]
fn a_selected_word_with_a_combining_mark_stays_as_it_is() {
    let e = engine_on(&shared_dictionary());
    let pieces = e.restore_selection("toi go\u{303} phim").unwrap();
    let text: String = pieces.iter().map(diacritics::Piece::text).collect();
    assert_eq!(text, "tôi go\u{303} phím", "no second tone");
}

#[test]
fn restoring_text_needs_diacritics() {
    let e = new_test_engine(&[], false);
    assert_eq!(e.restore_text("toi go phim"), None);
}

/// Đoán dấu for a field that counts words without marks, as the front end asks for outside a
/// command line.
fn counting(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    learning: &Arc<Learning>,
) -> Diacritics {
    let mut d = Diacritics::new(Arc::clone(dictionary), Arc::clone(learning));
    d.set_counting_plain(true);
    d
}

/// Types `word` as a sentence of its own, `times` times.
fn type_alone(d: &mut Diacritics, word: &str, times: usize) {
    let sentence = format!("{word}.");
    for _ in 0..times {
        d.committed(&sentence, &sentence, true, &no_words_near, None);
    }
}

/// Whether a run started now would leave `word` alone as a word it knows.
fn knows(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>, word: &str) -> bool {
    let typing = dictionary.lock().unwrap().typing();
    !timsen::Run::new(typing, 0.99)
        .fixing(Some(timsen::FIX_MARGIN))
        .may_fix(word)
}

#[test]
fn a_plain_word_nothing_knows_is_learned_the_third_time_it_is_left_alone() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    assert!(!knows(&dictionary, "khum"));
    type_alone(&mut d, "khum", 2);
    assert!(dictionary.lock().unwrap().is_empty(), "twice is not meant");
    // The count is the user's, whichever field and whichever capitals.
    type_alone(&mut counting(&dictionary, &learning), "Khum", 1);
    assert!(knows(&dictionary, "khum"));
    let mut saved = Vec::new();
    dictionary.lock().unwrap().save(&mut saved).unwrap();
    let saved = String::from_utf8(saved).unwrap();
    assert!(saved.contains("khum"), "the file, which View reads, has it");
}

#[test]
fn a_word_is_left_alone_only_once_the_user_typed_on() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    for _ in 0..3 {
        d.committed("khum ", "khum ", true, &no_words_near, None);
        // Backspace, a click or leaving the field: the word may be about to go.
        d.reset();
    }
    assert!(dictionary.lock().unwrap().is_empty());
    for _ in 0..3 {
        d.committed("khum ", "khum ", true, &no_words_near, None);
        d.committed("oki ", "oki ", true, &no_words_near, None);
        d.reset();
    }
    assert!(knows(&dictionary, "khum"), "another word followed it");
    assert!(!knows(&dictionary, "oki"));
    for _ in 0..3 {
        d.committed("oki ", "oki ", true, &no_words_near, None);
        d.ended_at_key(true);
    }
    assert!(knows(&dictionary, "oki"), "Enter followed it");
    for _ in 0..3 {
        d.committed("uki ", "uki ", true, &no_words_near, None);
        d.ended_at_key(false);
    }
    assert!(!knows(&dictionary, "uki"), "Delete followed it");
}

#[test]
fn only_a_typed_word_of_two_to_ten_letters_can_be_meant() {
    for (word, meant) in [
        ("q", false),
        ("zz", true),
        ("abcdefghij", true),
        ("abcdefghijk", false),
    ] {
        let (dictionary, learning) = (shared_dictionary(), learning_on());
        type_alone(&mut counting(&dictionary, &learning), word, 3);
        assert_eq!(!dictionary.lock().unwrap().is_empty(), meant, "{word}");
    }
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    // The table has ta: a word it knows may be one typed without its marks.
    type_alone(&mut d, "ta", 3);
    d.committed("khum.", "", false, &no_words_near, None);
    d.committed_as_written("khum.");
    type_alone(&mut d, "khum", 1);
    assert!(
        dictionary.lock().unwrap().is_empty(),
        "a macro's text and an abbreviation's are not typed"
    );
}

#[test]
fn a_learned_plain_word_counts_on_only_where_new_plain_words_would() {
    let weight_after = |set: &dyn Fn(&mut Diacritics, &Learning)| {
        let (dictionary, learning) = (shared_dictionary(), learning_on());
        dictionary.lock().unwrap().learn(&[Some("gemini")]);
        let mut d = counting(&dictionary, &learning);
        set(&mut d, &learning);
        type_alone(&mut d, "gemini", 3);
        dictionary.lock().unwrap().snapshot().new_weight()
    };
    assert_eq!(weight_after(&|_, _| {}), 4, "counted each time");
    assert_eq!(
        weight_after(&|d, _| d.set_counting_plain(false)),
        1,
        "command line"
    );
    assert_eq!(
        weight_after(&|d, _| d.set_fixing(None)),
        1,
        "typos not fixed"
    );
    assert_eq!(weight_after(&|_, l| l.set(false)), 1, "learning off");
}

#[test]
fn backspace_after_a_learned_plain_word_keeps_the_sightings_before_it() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    type_alone(&mut d, "gemini", 2);
    // Learned in another field meanwhile, then typed here once more and erased.
    dictionary.lock().unwrap().learn(&[Some("gemini")]);
    type_alone(&mut d, "gemini", 1);
    d.erased_back();
    // A fade took it out of the dictionary: the two sightings still count.
    *dictionary.lock().unwrap() = timsen::Dictionary::new(Arc::new(
        timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap(),
    ));
    type_alone(&mut d, "gemini", 1);
    assert!(knows(&dictionary, "gemini"));
}

#[test]
fn plain_words_waiting_to_count_are_dropped_once_the_field_may_be_a_command_line() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    dictionary.lock().unwrap().learn(&[Some("gemini")]);
    let mut d = counting(&dictionary, &learning);
    d.committed("gemini ", "gemini ", true, &no_words_near, None);
    d.committed("gemini ", "gemini ", true, &no_words_near, None);
    d.set_counting_plain(false);
    d.typed_on();
    assert_eq!(dictionary.lock().unwrap().snapshot().new_weight(), 1);
}

#[test]
fn plain_words_count_only_where_asked_and_only_while_typos_are_fixed() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut command_line = Diacritics::new(Arc::clone(&dictionary), Arc::clone(&learning));
    type_alone(&mut command_line, "khum", 3);
    let mut unfixed = counting(&dictionary, &learning);
    unfixed.set_fixing(None);
    type_alone(&mut unfixed, "khum", 3);
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn the_counts_of_plain_words_end_with_a_forget_and_with_learning_off() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    type_alone(&mut d, "khum", 2);
    learning.forgot();
    type_alone(&mut d, "khum", 2);
    assert!(dictionary.lock().unwrap().is_empty(), "counted afresh");
    learning.set(false);
    type_alone(&mut d, "khum", 3);
    learning.set(true);
    type_alone(&mut d, "khum", 2);
    assert!(
        dictionary.lock().unwrap().is_empty(),
        "nothing counted while off, nor kept from before"
    );
    type_alone(&mut d, "khum", 1);
    assert!(knows(&dictionary, "khum"));
}

#[test]
fn a_backspace_does_not_take_back_a_word_counted_after_a_forget() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut first = counting(&dictionary, &learning);
    type_alone(&mut first, "khum", 1);
    learning.forgot();
    let mut second = counting(&dictionary, &learning);
    type_alone(&mut second, "khum", 1);
    // The first field erases the word it counted before the forget.
    first.erased_back();
    type_alone(&mut second, "khum", 2);
    assert!(knows(&dictionary, "khum"), "three times after the forget");
}

#[test]
fn the_engine_counts_plain_words_where_the_front_end_asks() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("khum", '.'); 3]);
    assert!(dictionary.lock().unwrap().is_empty(), "not asked for");
    e.set_counting_plain_words(true);
    // With macros on the engine handles Backspace itself, otherwise it forwards the key.
    for macros in [false, true] {
        e.macro_enabled = macros;
        for _ in 0..3 {
            type_into(&mut e, &mut field, &[("khum", ' ')]);
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        assert!(dictionary.lock().unwrap().is_empty(), "{macros}");
    }
    type_into(&mut e, &mut field, &[("khum", '.'); 3]);
    assert_eq!(field, ["khum"; 12]);
    assert!(knows(&dictionary, "khum"));
}

#[test]
fn a_word_reopened_and_ended_again_is_left_alone_once() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.set_counting_plain_words(true);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("khum", '.')]);
    for _ in 0..2 {
        // Backspace right after the full stop: the front end deletes it and reopens the word,
        // without the key reaching the engine.
        e.reopen_committed("khum");
        e.process_key_event('.' as u32, 0);
        commit_into(&mut e, &mut field);
    }
    type_into(&mut e, &mut field, &[("khum", '.')]);
    assert!(
        dictionary.lock().unwrap().is_empty(),
        "typed twice, however often it was ended"
    );
    type_into(&mut e, &mut field, &[("khum", '.')]);
    assert!(knows(&dictionary, "khum"));
}

#[test]
fn a_macro_word_taken_back_from_its_fix_does_not_count() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    for _ in 0..2 {
        let mut field = Vec::new();
        d.committed("toi ", "toi ", true, &no_words_near, None);
        field.push("toi".to_string());
        d.committed("ngo ", "", false, &no_words_near, None);
        field.push("ngo".to_string());
        apply_changes(d.pull_changes(), &mut field);
        assert_eq!(field, ["toi", "gõ"], "the macro's word is fixed");
        assert!(d.undo_fix().is_some());
        d.committed("ngo.", "ngo.", true, &no_words_near, None);
    }
    type_alone(&mut d, "ngo", 1);
    assert!(dictionary.lock().unwrap().is_empty());
}

#[test]
fn only_the_word_that_just_ended_is_taken_back() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut d = counting(&dictionary, &learning);
    type_alone(&mut d, "khum", 1);
    d.committed("ta ", "ta ", true, &no_words_near, None);
    // The cursor went back to the earlier word, which had been left alone.
    d.taken_back("khum");
    type_alone(&mut d, "khum", 2);
    assert!(knows(&dictionary, "khum"));
}

#[test]
fn a_word_erased_right_after_it_ended_was_not_left_alone() {
    // With macros on the engine handles Backspace itself, otherwise it forwards the key.
    for macros in [false, true] {
        let dictionary = shared_dictionary();
        let mut e = engine_on(&dictionary);
        e.set_counting_plain_words(true);
        e.macro_enabled = macros;
        let mut field = Vec::new();
        for _ in 0..2 {
            type_into(&mut e, &mut field, &[("khum", '.')]);
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_into(&mut e, &mut field, &[("khum", '.')]);
        assert!(dictionary.lock().unwrap().is_empty(), "{macros}");
        type_into(&mut e, &mut field, &[("khum", '.'); 2]);
        assert!(knows(&dictionary, "khum"), "{macros}");
    }
}

#[test]
fn an_abbreviation_kept_as_typed_is_not_guessed() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.shorthand = shorthand(&[("toi", "tao")]);
    e.shorthand.keep_as_typed("toi").unwrap();
    let mut field = vec!["toi".to_string(); 2];
    type_into(&mut e, &mut field, &[("toi", ' '), ("phim", '.')]);
    assert_eq!(field[..3], ["toi", "toi", "toi"]);
    e.reset();
    assert!(dictionary.lock().unwrap().is_empty());
}

/// The revert key: what the field shows from the first word it changes on becomes the text it
/// gives back. False when it changes nothing.
fn revert_with_key(e: &mut BambooEngine, field: &mut Vec<String>) -> bool {
    let Some(old) = e.revert_shown() else {
        return false;
    };
    let new = e.revert().unwrap();
    let (old, new) = (diacritics::words_of(&old), diacritics::words_of(&new));
    let from = field.len() - old.len();
    assert_eq!(field[from..], old);
    field.truncate(from);
    field.extend(new.into_iter().map(str::to_string));
    true
}

fn reverting(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    scope: RevertScope,
) -> BambooEngine {
    let mut e = engine_on(dictionary);
    e.set_revert_scope(Some(scope));
    e
}

/// tôi typed with marks, then two words Đoán dấu marks.
const MARKED_THEN_GUESSED: [(&str, char); 3] = [("tooi", ' '), ("ban", ' '), ("phim", ' ')];

#[test]
fn the_revert_key_puts_the_changed_words_back_and_again_brings_the_guess_back() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Run);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARKED_THEN_GUESSED);
    assert_eq!(field, ["tôi", "bàn", "phím"]);
    assert_eq!(e.revert_shown(), Some("bàn phím ".to_string()));
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["tôi", "ban", "phim"]);
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["tôi", "bàn", "phím"]);
    assert!(revert_with_key(&mut e, &mut field));
    type_into(&mut e, &mut field, &[("rat", ' ')]);
    assert_eq!(
        field[..3],
        ["tôi", "ban", "phim"],
        "kept as typed after the next word"
    );
}

#[test]
fn the_revert_key_does_nothing_until_a_word_ends_or_when_off() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Run);
    type_into(&mut e, &mut Vec::new(), &MARKED_THEN_GUESSED);
    type_keys(&mut e, "r");
    assert_eq!(e.revert_shown(), None, "a word under way");
    let mut e = engine_on(&shared_dictionary());
    type_into(&mut e, &mut Vec::new(), &MARKED_THEN_GUESSED);
    assert_eq!(e.revert_shown(), None, "no scope set");
    let mut e = reverting(&shared_dictionary(), RevertScope::Run);
    type_into(&mut e, &mut Vec::new(), &MARKED_THEN_GUESSED);
    e.set_private(true);
    assert_eq!(e.revert(), None, "in a private field");
}

#[test]
fn the_revert_key_works_after_punctuation_until_the_next_word() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Run);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("tooi", ' '), ("ban", ' '), ("phim", '.')],
    );
    assert_eq!(e.revert_shown(), Some("bàn phím.".to_string()));
    assert_eq!(e.revert(), Some("ban phim.".to_string()));
}

#[test]
fn in_a_run_typed_without_marks_the_revert_key_puts_back_only_fixed_letters() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Run);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["toi", "gõ", "phmi"]);
}

#[test]
fn in_a_run_typed_without_marks_and_no_fixes_the_revert_key_puts_back_the_marks() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Run);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["toi", "go", "phim"]);
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["toi", "gõ", "phím"]);
}

#[test]
fn the_revert_key_reaches_only_the_last_words_asked_for() {
    let mut e = reverting(&shared_dictionary(), RevertScope::LastWords(3));
    let mut field = Vec::new();
    let typed = [
        ("tooi", ' '),
        ("ban", ' '),
        ("phim", ' '),
        ("cuar", ' '),
        ("toi", ' '),
    ];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["tôi", "bàn", "phím", "của", "tôi"]);
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["tôi", "bàn", "phim", "của", "toi"]);
}

#[test]
fn a_fix_before_the_last_words_keeps_their_guessed_marks_in_a_run_without_marks() {
    let mut e = reverting(&shared_dictionary(), RevertScope::LastWords(3));
    let mut field = Vec::new();
    let typed = [
        ("toi", ' '),
        ("go", ' '),
        ("phmi", ' '),
        ("toi", ' '),
        ("ban", ' '),
        ("phim", ' '),
    ];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["toi", "gõ", "phím", "tôi", "bàn", "phím"]);
    assert!(!revert_with_key(&mut e, &mut field));
}

#[test]
fn an_unsure_scope_puts_back_a_guess_not_nearly_sure() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Unsure);
    let mut field = Vec::new();
    let typed = [
        ("tooi", ' '),
        ("ban", ' '),
        ("phim", ' '),
        ("cuar", ' '),
        ("toi", ' '),
    ];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["tôi", "bàn", "phím", "của", "tôi"]);
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field, ["tôi", "ban", "phím", "của", "tôi"]);
}

#[test]
fn an_unsure_scope_puts_back_a_fix_whatever_its_confidence() {
    let mut e = reverting(&shared_dictionary(), RevertScope::Unsure);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("tooi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field[2], "phím");
    assert!(revert_with_key(&mut e, &mut field));
    assert_eq!(field[2], "phmi");
}

/// Types `MARKED_THEN_GUESSED` in another field, presses the revert key `presses` times, and
/// ends the run. Returns what the field showed before that.
fn revert_round(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    learning: &Arc<Learning>,
    presses: usize,
) -> Vec<String> {
    let mut e = engine_sharing(dictionary, learning);
    e.set_revert_scope(Some(RevertScope::Run));
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &MARKED_THEN_GUESSED);
    let shown = field.clone();
    for _ in 0..presses {
        assert!(revert_with_key(&mut e, &mut field));
    }
    e.reset();
    shown
}

#[test]
fn words_put_back_by_the_revert_key_are_learned_after_the_times_set() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    learning.set_kept_after(2);
    assert_eq!(revert_round(&dictionary, &learning, 1)[1], "bàn");
    let pressed_back = revert_round(&dictionary, &learning, 2);
    assert_eq!(pressed_back[1], "bàn", "not counted");
    assert_eq!(revert_round(&dictionary, &learning, 1)[1], "bàn");
    assert_eq!(
        revert_round(&dictionary, &learning, 0)[1..],
        ["ban", "phim"]
    );
}

#[test]
fn a_word_begun_before_a_forget_and_put_back_does_not_count_toward_keeping_it() {
    for forgot in [false, true] {
        let (dictionary, learning) = (shared_dictionary(), learning_on());
        learning.set_kept_after(1);
        let mut e = engine_sharing(&dictionary, &learning);
        e.set_revert_scope(Some(RevertScope::Run));
        let mut field = Vec::new();
        type_keys(&mut e, "phmi");
        if forgot {
            learning.forgot();
        }
        type_into(&mut e, &mut field, &[("", '.')]);
        assert!(revert_with_key(&mut e, &mut field));
        assert_eq!(field, ["phmi"]);
        e.reset();
        assert_eq!(
            new_weight(&dictionary),
            u64::from(!forgot),
            "forgot: {forgot}"
        );
    }
}

#[test]
fn words_put_back_are_learned_the_second_time_unless_set_otherwise() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    assert_eq!(revert_round(&dictionary, &learning, 1)[1], "bàn");
    assert_eq!(revert_round(&dictionary, &learning, 1)[1], "bàn");
    assert_eq!(
        revert_round(&dictionary, &learning, 0)[1..],
        ["ban", "phim"]
    );
}

#[test]
fn words_put_back_are_never_learned_when_set_so() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    learning.set_kept_after(0);
    for _ in 0..4 {
        revert_round(&dictionary, &learning, 1);
    }
    assert_eq!(revert_round(&dictionary, &learning, 0)[1], "bàn");
}

fn suggesting_on(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> BambooEngine {
    let mut e = engine_on(dictionary);
    e.set_suggesting(true);
    e
}

#[test]
fn suggestions_grow_the_word_being_typed_after_the_words_shown() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "g");
    let words = e.suggestions();
    assert!(words.contains(&"gõ".to_string()), "{words:?}");
    assert!(words.len() <= suggest::SUGGESTIONS);
    assert!(
        words
            .iter()
            .all(|w| w.starts_with('g') && w.chars().count() > 1),
        "{words:?}"
    );
}

#[test]
fn a_whole_word_typed_is_not_offered_far_rarer_longer_ones() {
    let dictionary = real_dictionary();
    for (keys, rare, kept) in [
        ("nhaan", "nhâng", None),
        ("chaan", "châng", None),
        ("daan", "đâng", Some("dâng")),
        ("vaan", "", Some("vâng")),
        ("xin", "", Some("xinh")),
    ] {
        let mut e = suggesting_on(&dictionary);
        type_into(&mut e, &mut Vec::new(), &[("toi", ' ')]);
        type_keys(&mut e, keys);
        let words = e.suggestions();
        assert!(!words.iter().any(|w| w == rare), "{keys}: {words:?}");
        if let Some(kept) = kept {
            assert!(words.iter().any(|w| w == kept), "{keys}: {words:?}");
        }
    }
    // A rarer word the context calls for stays.
    let mut e = suggesting_on(&dictionary);
    type_into(&mut e, &mut Vec::new(), &[("tee", ' ')]);
    type_keys(&mut e, "cos");
    let words = e.suggestions();
    assert!(words.iter().any(|w| w == "cóng"), "{words:?}");
}

#[test]
fn a_plain_first_word_is_offered_with_its_marks() {
    let dictionary = real_dictionary();
    for (typed, offered) in [
        ("viet", "việt"),
        ("Viet", "Việt"),
        ("toi", "tôi"),
        ("nguoi", "người"),
    ] {
        let mut e = suggesting_on(&dictionary);
        type_keys(&mut e, typed);
        let words = e.suggestions();
        assert_eq!(
            words.first().map(String::as_str),
            Some(offered),
            "{typed}: {words:?}"
        );
    }
    // A run ended by a full stop: the next word starts one again.
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("ok", '.')]);
    type_keys(&mut e, " toi");
    assert_eq!(e.suggestions().first().map(String::as_str), Some("tôi"));
}

#[test]
fn a_plain_first_word_is_offered_with_the_name_it_begins() {
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 2\nviệt nam\nhà nội\n";
    let open = |names: Option<&str>| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
        let mut table = timsen::Table::open(path).unwrap();
        if let Some(names) = names {
            table.load_extras(names.as_bytes()).unwrap();
        }
        let dictionary = timsen::Dictionary::new(Arc::new(table));
        Arc::new(std::sync::Mutex::new(dictionary))
    };
    let offered = |dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>, typed: &str| {
        let mut e = suggesting_on(dictionary);
        type_keys(&mut e, typed);
        e.suggestions()
    };
    let with = open(Some(names));
    for (typed, word, name) in [
        ("viet", "việt", "Việt Nam"),
        ("Viet", "Việt", "Việt Nam"),
        ("VIET", "VIỆT", "VIỆT NAM"),
    ] {
        let words = offered(&with, typed);
        let at = words.iter().position(|w| w == word).unwrap();
        assert_eq!(
            words.get(at + 1).map(String::as_str),
            Some(name),
            "{words:?}"
        );
    }
    let mut e = suggesting_on(&with);
    type_keys(&mut e, "viet");
    let at = e
        .suggestions()
        .iter()
        .position(|w| w == "Việt Nam")
        .unwrap();
    assert!(e.pick(at));
    assert_eq!(e.pull_commit(), "Việt Nam ");
    let pairs = |words: Vec<String>| words.into_iter().filter(|w| w.contains(' ')).count();
    // `thành phố` follows often but is no listed name.
    assert_eq!(pairs(offered(&with, "thanh")), 0);
    assert_eq!(pairs(offered(&open(None), "viet")), 0);
    // A one-letter word in a heading is no capital of its own.
    let yen = open(Some(
        "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\ný yên\n",
    ));
    let after = |typed: &[(&str, char)]| {
        let mut e = suggesting_on(&yen);
        type_into(&mut e, &mut Vec::new(), typed);
        e.suggestions()
    };
    let capital = after(&[("huyeejn", ' '), ("Ys", ' ')]);
    assert!(capital.iter().any(|w| w == "Yên"), "{capital:?}");
    let heading = after(&[("HUYEEJN", ' '), ("YS", ' ')]);
    assert!(!heading.iter().any(|w| w == "Yên"), "{heading:?}");
}

#[test]
fn letters_that_mostly_begin_a_longer_word_keep_it_first() {
    let mut e = suggesting_on(&real_dictionary());
    type_keys(&mut e, "ha");
    let words = e.suggestions();
    assert_eq!(words.iter().position(|w| w == "hà"), Some(2), "{words:?}");
}

#[test]
fn a_plain_word_within_a_run_is_not_offered_with_marks() {
    let mut e = suggesting_on(&real_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "nguoi");
    let words = e.suggestions();
    assert!(!words.contains(&"người".to_string()), "{words:?}");
}

#[test]
fn a_first_word_picked_with_marks_is_typed_and_learned() {
    let dictionary = real_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    type_keys(&mut e, "toi");
    let row = e.suggestions().iter().position(|w| w == "tôi");
    assert!(e.pick(row.expect("offered")));
    commit_into(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("di", '.')]);
    assert_eq!(field[0], "tôi");
    assert_eq!(times_learned(&dictionary, "tôi"), 1);
}

#[test]
fn a_first_word_pick_taken_back_offers_its_marks_again() {
    let mut e = suggesting_on(&real_dictionary());
    let mut field = Vec::new();
    type_keys(&mut e, "toi");
    let row = e.suggestions().iter().position(|w| w == "tôi");
    assert!(e.pick(row.expect("offered")));
    commit_into(&mut e, &mut field);
    assert!(e.take_back_pick().is_some());
    assert_eq!(e.get_preedit_string(), "toi");
    assert!(e.suggestions().contains(&"tới".to_string()));
}

#[test]
fn the_marks_of_a_first_word_need_the_box_on() {
    let mut e = suggesting_on(&real_dictionary());
    e.set_suggesting(false);
    type_keys(&mut e, "toi");
    assert!(e.suggestions().is_empty());
    assert!(!e.pick(0));
}

#[test]
fn the_marks_of_a_first_word_are_only_words_the_box_offers() {
    let mut e = suggesting_on(&real_dictionary());
    type_keys(&mut e, "roet");
    assert!(!e.suggestions().contains(&"roẹt".to_string()));
}

#[test]
fn the_row_of_a_first_word_weighs_only_words_the_box_offers() {
    let mut e = suggesting_on(&real_dictionary());
    type_keys(&mut e, "op");
    let words = e.suggestions();
    assert_ne!(words.first().map(String::as_str), Some("ốp"), "{words:?}");
}

#[test]
fn a_users_macro_keeps_its_word_from_the_marks() {
    let mut e = suggesting_on(&real_dictionary());
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("nguoi", "nguoi dung")]);
    type_keys(&mut e, "nguoi");
    assert!(e.suggestions().is_empty());
}

#[test]
fn a_shorter_box_holds_the_first_words_of_a_longer_one() {
    let mut e = suggesting_on(&real_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    for key in "nghi".chars() {
        type_keys(&mut e, &key.to_string());
        let all = e.suggestions();
        let typed = e.get_processed_string(OutputOptions::FULL_TEXT);
        let keys = e.raw_text().to_lowercase();
        let style = e.guess_style();
        for rows in 1..=suggest::SUGGESTIONS {
            let d = e.diacritics.as_ref().unwrap();
            let some = d.suggestions(&typed, &keys, rows, style);
            assert_eq!(some, all[..rows.min(all.len())], "{typed} {rows}");
        }
    }
}

#[test]
fn suggestions_offer_words_learned_after_the_words_shown() {
    let dictionary = shared_dictionary();
    let learn = |times: u64| {
        for _ in 0..times {
            let mut d = dictionary.lock().unwrap();
            d.learn(&[Some("tôi"), Some("gemini")]);
        }
    };
    let offered = || {
        let mut e = suggesting_on(&dictionary);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("toi", ' ')]);
        type_keys(&mut e, "g");
        e.suggestions()
    };
    let learned = "gemini".to_string();
    assert!(!offered().contains(&learned), "nothing learned");
    // One slip is not offered back.
    learn(timsen::MIN_LEARNED_COUNT - 1);
    assert!(!offered().contains(&learned), "learned too few times");
    learn(1);
    assert_eq!(offered()[0], learned);
    dictionary.lock().unwrap().clear();
    assert!(!offered().contains(&learned), "forgotten");
}

#[test]
fn suggestions_offer_a_word_typed_with_marks_often_enough() {
    let offered = |times: u64| {
        let dictionary = shared_dictionary();
        let mut e = suggesting_on(&dictionary);
        let mut field = Vec::new();
        for _ in 0..times {
            type_into(&mut e, &mut field, &[("ghees", '.')]);
        }
        type_into(&mut e, &mut field, &[("toi", ' ')]);
        type_keys(&mut e, "g");
        e.suggestions()
    };
    let learned = "ghế".to_string();
    assert!(!offered(timsen::MIN_LEARNED_COUNT - 1).contains(&learned));
    assert_eq!(offered(timsen::MIN_LEARNED_COUNT)[0], learned);
}

/// Words the table lacks, each learned once: `count` of them weigh `count`.
fn learn_fillers(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>, count: usize) {
    let letters: Vec<char> = ('a'..='z').collect();
    let mut d = dictionary.lock().unwrap();
    for i in 0..count {
        let word = format!("zq{}{}", letters[i / 26 % 26], letters[i % 26]);
        d.learn(&[Some(word.as_str())]);
    }
}

fn fading_dictionary() -> Arc<std::sync::Mutex<timsen::Dictionary>> {
    let table = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
    let dictionary = diacritics::fading(timsen::Dictionary::new(Arc::new(table)));
    Arc::new(std::sync::Mutex::new(dictionary))
}

fn offered_after_toi(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> Vec<String> {
    let mut e = suggesting_on(dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "g");
    e.suggestions()
}

#[test]
fn suggestions_offer_a_plain_word_typed_five_times() {
    let offered = |times: usize| {
        let dictionary = shared_dictionary();
        let mut e = engine_on(&dictionary);
        e.set_counting_plain_words(true);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &vec![("gemini", '.'); times]);
        offered_after_toi(&dictionary)
    };
    let learned = "gemini".to_string();
    // Learned the third time it is left alone, then once more each time it is typed again.
    assert!(!offered(4).contains(&learned), "{:?}", offered(4));
    assert!(offered(5).contains(&learned), "{:?}", offered(5));
}

#[test]
fn a_slip_learned_five_times_leaves_the_box_once_new_words_pass_the_cap() {
    let dictionary = fading_dictionary();
    for _ in 0..5 {
        dictionary
            .lock()
            .unwrap()
            .learn(&[Some("tôi"), Some("gemini")]);
    }
    let learned = "gemini".to_string();
    assert!(offered_after_toi(&dictionary).contains(&learned));
    learn_fillers(&dictionary, diacritics::NEW_WORDS_CAP as usize);
    assert!(!offered_after_toi(&dictionary).contains(&learned));
}

#[test]
fn a_word_faded_to_nothing_is_unknown_again() {
    let dictionary = fading_dictionary();
    dictionary.lock().unwrap().learn(&[Some("khum")]);
    assert!(knows(&dictionary, "khum"));
    learn_fillers(&dictionary, diacritics::NEW_WORDS_CAP as usize);
    assert!(!knows(&dictionary, "khum"));
}

#[test]
fn no_suggestions_with_the_box_off_nothing_typed_or_a_private_field() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    type_keys(&mut e, "g");
    assert!(e.suggestions().is_empty(), "off");
    let mut e = suggesting_on(&dictionary);
    assert!(e.suggestions().is_empty(), "nothing typed");
    e.set_private(true);
    type_keys(&mut e, "g");
    assert!(e.suggestions().is_empty(), "private");
}

#[test]
fn after_a_space_the_box_offers_the_next_word() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("ban", ' ')],
    );
    // The test table saw only thích after bàn.
    assert_eq!(e.suggestions(), ["thích"]);
    assert!(e.pick(0));
    commit_into(&mut e, &mut field);
    assert_eq!(field.last().map(String::as_str), Some("thích"));
    type_into(&mut e, &mut field, &[("", '.')]);
    assert_eq!(times_learned(&dictionary, "thích"), 1);
}

#[test]
fn after_a_capitalized_word_the_box_offers_the_rest_of_its_name_with_a_capital() {
    let offered = |names: Option<&str>, typed: &[(&str, char)]| {
        let mut table = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
        if let Some(names) = names {
            table.load_extras(names.as_bytes()).unwrap();
        }
        let dictionary = timsen::Dictionary::new(Arc::new(table));
        let mut e = suggesting_on(&Arc::new(std::sync::Mutex::new(dictionary)));
        type_into(&mut e, &mut Vec::new(), typed);
        e.suggestions()
    };
    let names = Some("timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\nbạn thích\n");
    let capital = [("toi", ' '), ("go", ' '), ("Ban", ' ')];
    let lower = [("toi", ' '), ("go", ' '), ("ban", ' ')];
    assert_eq!(offered(names, &capital), ["Thích"]);
    let heading = [("TOI", ' '), ("GO", ' '), ("BAN", ' ')];
    assert_eq!(
        offered(names, &heading),
        ["thích"],
        "a heading keeps the user's case"
    );
    assert_eq!(offered(names, &lower), ["thích"]);
    assert_eq!(offered(None, &capital), ["thích"]);
}

#[test]
fn a_name_is_told_whichever_tone_style_its_marks_are_in() {
    let mut table = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\nhoà bình\n";
    table.load_extras(names.as_bytes()).unwrap();
    assert!(diacritics::makes_name(&table, "Hoà", "bình"));
    assert!(diacritics::makes_name(&table, "Hòa", "bình"));
    assert!(!diacritics::makes_name(&table, "Hoa", "bình"));
    let mut mixed = timsen::Table::from_bytes(include_bytes!("tiny.timsen").to_vec()).unwrap();
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\nthuỷ hoà\n";
    mixed.load_extras(names.as_bytes()).unwrap();
    assert!(
        diacritics::makes_name(&mixed, "Thủy", "hoà"),
        "old style, then new"
    );
}

fn sayings_dictionary(sayings: bool) -> Arc<std::sync::Mutex<timsen::Dictionary>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
    let mut table = timsen::Table::open(path).unwrap();
    if sayings {
        let list = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.sayings");
        table
            .load_extras(std::fs::read(list).unwrap().as_slice())
            .unwrap();
    }
    Arc::new(std::sync::Mutex::new(timsen::Dictionary::new(Arc::new(
        table,
    ))))
}

#[test]
fn after_the_first_words_of_a_saying_the_box_offers_the_rest_of_it() {
    let dictionary = sayings_dictionary(true);
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    let typed = [("mot", ' '), ("con", ' '), ("sau", ' '), ("lam", ' ')];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["một", "con", "sâu", "làm"]);
    assert_eq!(
        e.suggestions().first().map(String::as_str),
        Some("rầu nồi canh")
    );
    assert!(e.pick(0));
    commit_into(&mut e, &mut field);
    assert_eq!(field[4..], ["rầu", "nồi", "canh"]);
    assert_eq!(e.take_back_pick().as_deref(), Some("rầu nồi canh "));
    // A line the list holds more than once is still offered.
    let mut e = suggesting_on(&dictionary);
    let listed_twice = [("ba", ' '), ("cay", ' '), ("chum", ' '), ("lai", ' ')];
    type_into(&mut e, &mut Vec::new(), &listed_twice);
    assert_eq!(
        e.suggestions().first().map(String::as_str),
        Some("nên hòn núi cao")
    );
    // Variants of a line are offered side by side, in the list's order.
    let mut e = suggesting_on(&dictionary);
    let variants = [("cong", ' '), ("cha", ' '), ("nhu", ' '), ("nui", ' ')];
    type_into(&mut e, &mut Vec::new(), &variants);
    let offered = e.suggestions();
    assert_eq!(offered[..2], ["thái sơn", "ngất trời"], "{offered:?}");
    // A copy with a typo in the sources does not give the line a second reading.
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    let kieu = [("hai", ' '), ("duong", ' '), ("la", ' '), ("ngon", ' ')];
    type_into(&mut e, &mut field, &kieu);
    assert_eq!(field, ["hải", "đường", "lả", "ngọn"]);
    assert_eq!(
        e.suggestions().first().map(String::as_str),
        Some("đông lân")
    );
    // With no next word sure enough, the saying is offered alone.
    let mut e = suggesting_on(&dictionary);
    let unsure = [("khi", ' '), ("troi", ' '), ("gio", ' '), ("bao", ' ')];
    type_into(&mut e, &mut Vec::new(), &unsure);
    assert_eq!(e.suggestions(), ["ầm ầm"]);
    // A one-word rest the table also offers takes one row.
    let mut e = suggesting_on(&dictionary);
    let one = [("rox", ' '), ("rangf", ' '), ("nhuw", ' '), ("ban", ' ')];
    type_into(&mut e, &mut Vec::new(), &one);
    let offered = e.suggestions();
    assert_eq!(offered.first().map(String::as_str), Some("ngày"));
    assert_eq!(offered.iter().filter(|w| *w == "ngày").count(), 1);
    // A listed name the rest goes on gets its capital.
    let mut e = suggesting_on(&dictionary);
    let name = [("aos", ' '), ("nhung", ' '), ("trao", ' '), ("Quan", ' ')];
    type_into(&mut e, &mut Vec::new(), &name);
    assert_eq!(
        e.suggestions().first().map(String::as_str),
        Some("Vũ từ đây")
    );
    let mut e = suggesting_on(&sayings_dictionary(false));
    type_into(&mut e, &mut Vec::new(), &typed);
    assert!(
        !e.suggestions().iter().any(|w| w.contains(' ')),
        "no saying with the list off"
    );
}

#[test]
fn with_adding_marks_off_the_box_reads_plain_words_with_their_marks() {
    let dictionary = sayings_dictionary(false);
    // Fixing on, then learning alone, where no word changes.
    for learning_only in [false, true] {
        let mut e = suggesting_on(&dictionary);
        e.set_adding_marks(false);
        if learning_only {
            e.set_fixing(None);
            e.diacritics_mut().unwrap().set_changes_nothing(true);
        }
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("toi", ' '), ("di", ' ')]);
        type_keys(&mut e, "h");
        assert_eq!(field, ["toi", "di"], "learning only: {learning_only}");
        let offered = e.suggestions();
        assert!(
            offered.iter().any(|w| w == "học"),
            "learning only: {learning_only}: {offered:?}"
        );
    }
}

fn offered_marks_off(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    words: &[(&str, char)],
    keys: &str,
) -> Vec<String> {
    let mut e = suggesting_on(dictionary);
    e.set_adding_marks(false);
    type_into(&mut e, &mut Vec::new(), words);
    type_keys(&mut e, keys);
    e.suggestions()
}

#[test]
fn with_adding_marks_off_a_lone_first_word_stays_plain_for_phrases() {
    let mut e = suggesting_on(&sayings_dictionary(false));
    e.set_adding_marks(false);
    e.set_phrase_words(2);
    type_into(&mut e, &mut Vec::new(), &[("toi", ' ')]);
    type_keys(&mut e, "kh");
    let words = e.suggestions();
    assert!(words.contains(&"không có".to_string()), "{words:?}");
}

#[test]
fn with_adding_marks_off_a_picked_word_is_read_as_picked() {
    let dictionary = sayings_dictionary(false);
    let mut e = suggesting_on(&dictionary);
    e.set_adding_marks(false);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("cho", ' ')]);
    type_keys(&mut e, "na");
    let at = e.suggestions().iter().position(|w| w == "nam");
    assert!(e.pick(at.expect("nam is offered")));
    commit_into(&mut e, &mut field);
    assert_eq!(field, ["cho", "nam"]);
    let marked = offered_marks_off(&dictionary, &[("cho", ' '), ("nawm", ' ')], "");
    assert_ne!(e.suggestions(), marked);
}

#[test]
fn with_adding_marks_off_a_saying_typed_plain_is_offered() {
    let dictionary = sayings_dictionary(true);
    let mut e = suggesting_on(&dictionary);
    e.set_adding_marks(false);
    let mut field = Vec::new();
    let typed = [("mot", ' '), ("con", ' '), ("sau", ' '), ("lam", ' ')];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["mot", "con", "sau", "lam"]);
    assert_eq!(
        e.suggestions().first().map(String::as_str),
        Some("rầu nồi canh")
    );
}

#[test]
fn a_saying_typed_with_marks_is_offered_with_adding_marks_off() {
    let mut e = suggesting_on(&sayings_dictionary(true));
    e.set_adding_marks(false);
    let mut field = Vec::new();
    let typed = [("mootj", ' '), ("con", ' '), ("saau", ' '), ("lafm", ' ')];
    type_into(&mut e, &mut field, &typed);
    assert_eq!(field, ["một", "con", "sâu", "làm"]);
    assert_eq!(
        e.suggestions().first().map(String::as_str),
        Some("rầu nồi canh")
    );
}

#[test]
fn a_saying_is_not_offered_after_words_common_in_prose_but_one_word_on() {
    let dictionary = sayings_dictionary(true);
    let offered = |typed: &[(&str, char)]| {
        let mut e = suggesting_on(&dictionary);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, typed);
        (field, e.suggestions())
    };
    let (field, words) = offered(&[("co", ' '), ("the", ' '), ("thay", ' '), ("doi", ' ')]);
    assert_eq!(field, ["có", "thể", "thay", "đổi"]);
    assert!(!words.iter().any(|w| w.contains(' ')), "{words:?}");
    let quote = [
        ("tien", ' '),
        ("bac", ' '),
        ("co", ' '),
        ("the", ' '),
        ("thay", ' '),
    ];
    let (field, words) = offered(&quote);
    assert_eq!(field, ["tiền", "bạc", "có", "thể", "thay"]);
    assert_eq!(words.first().map(String::as_str), Some("đổi luật pháp"));
    let past = [
        ("hai", ' '),
        ("ban", ' '),
        ("tay", ' '),
        ("trang", ' '),
        ("lam", ' '),
    ];
    let (field, words) = offered(&past);
    assert_eq!(field, ["hai", "bàn", "tay", "trắng", "làm"]);
    assert_eq!(words.first().map(String::as_str), Some("nên cơ đồ"));
    // A note on a poem is no saying.
    let (_, words) = offered(&[("la", ' '), ("mot", ' '), ("trong", ' '), ("nhung", ' ')]);
    assert!(!words.iter().any(|w| w.contains(' ')), "{words:?}");
}

#[test]
fn every_run_held_back_opens_a_listed_saying() {
    let dictionary = sayings_dictionary(true);
    let table = Arc::clone(dictionary.lock().unwrap().table());
    for run in include_str!("saying-prose.txt").lines() {
        let words: Vec<&str> = run.split(' ').collect();
        assert!(
            table.saying_rest(&words, timsen::ToneStyle::New).is_some(),
            "{run}"
        );
    }
}

#[test]
fn a_next_word_pick_is_taken_back_whole() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("ban", ' ')],
    );
    e.suggestions();
    assert!(e.pick(0));
    commit_into(&mut e, &mut field);
    assert_eq!(e.take_back_pick().as_deref(), Some("thích "));
    assert_eq!(e.get_preedit_string(), "");
}

#[test]
fn no_next_words_after_a_sentence_end() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("ban", '.')],
    );
    assert!(e.suggestions().is_empty());
}

/// Every word the box can offer after `typed`, best first, with nothing learned.
fn every_offer(completer: &timsen::Completer, typed: &str) -> Vec<String> {
    let dictionary = real_dictionary();
    let table = Arc::clone(dictionary.lock().unwrap().table());
    completer.complete(&table, &[], typed, typed, 100_000, timsen::ToneStyle::New)
}

/// A table written by `research.train` and `research.table` of Tim Sen from 40 times the lines `đâu đâuo
/// lại laị`, `hoán hóan hoá gì gịa` and `đường đuờng đó`: the shipped one holds no such word.
fn misspelled_table() -> Arc<timsen::Table> {
    let bytes = include_bytes!("misspelled.timsen").to_vec();
    Arc::new(timsen::Table::from_bytes(bytes).unwrap())
}

#[test]
fn the_shipped_table_holds_no_misspelled_word_with_marks() {
    let table = Arc::clone(real_dictionary().lock().unwrap().table());
    let words = timsen::Personal::new(table.as_ref());
    for word in ["đâuo", "laị", "hóan", "gịa", "đuờng", "đc", "đt", "rùi"] {
        assert!(!words.knows(word), "{word}");
    }
    for word in ["đường", "lại", "giắc", "krông", "facebook", "dc"] {
        assert!(words.knows(word), "{word}");
    }
}

#[test]
fn the_box_offers_no_misspelled_word_with_marks() {
    let table = misspelled_table();
    let (all, ruled) = (timsen::Completer::new(&table), offered::completer(&table));
    let offers = |completer: &timsen::Completer, typed: &str| {
        completer.complete(&table, &[], typed, typed, 100, timsen::ToneStyle::New)
    };
    for (typed, word, wrong) in [
        ("đ", "đâu", "đâuo"),
        ("Đ", "Đâu", "Đâuo"),
        ("la", "lại", "laị"),
        ("ho", "hoán", "hóan"),
        ("g", "gì", "gịa"),
        ("đ", "đường", "đuờng"),
    ] {
        let (word, wrong) = (word.to_string(), wrong.to_string());
        assert!(offers(&all, typed).contains(&wrong), "{wrong} in the table");
        assert!(!offers(&ruled, typed).contains(&wrong), "{wrong}");
        assert!(offers(&ruled, typed).contains(&word), "{word}");
    }
}

#[test]
fn the_box_offers_no_misspelled_word_of_the_table() {
    let dictionary = real_dictionary();
    let table = Arc::clone(dictionary.lock().unwrap().table());
    let (all, ruled) = (timsen::Completer::new(&table), offered::completer(&table));
    for (typed, word) in [
        ("th", "that"),
        ("m", "my"),
        ("ng", "nguyen"),
        ("kh", "khoong"),
        ("cu", "cuatrec"),
        ("ph", "philipin"),
        ("se", "sex"),
    ] {
        let word = word.to_string();
        assert!(
            every_offer(&all, typed).contains(&word),
            "{word} in the table"
        );
        assert!(!every_offer(&ruled, typed).contains(&word), "{word}");
    }
    for (typed, word) in [
        ("đ", "đâu"),
        ("Đ", "Đâu"),
        ("gi", "giếng"),
        ("ho", "hoán"),
        ("ho", "hoà"),
        ("nho", "nhoé"),
        ("kh", "khươu"),
        ("ca", "café"),
        ("ph", "phan"),
        ("te", "team"),
        ("ip", "iphone"),
        ("bp", "bphone"),
        ("ku", "kuala"),
    ] {
        assert!(
            every_offer(&ruled, typed).contains(&word.to_string()),
            "{word}"
        );
    }
}

#[test]
fn the_box_never_shows_one_word_in_two_tone_places() {
    let dictionary = real_dictionary();
    let table = Arc::clone(dictionary.lock().unwrap().table());
    let twins = |completer: &timsen::Completer, table: &timsen::Table| -> usize {
        ('a'..='z')
            .map(|c| c.to_string())
            .chain(["đ".to_string()])
            .map(|typed| {
                let style = timsen::ToneStyle::New;
                let words = completer.complete(table, &[], &typed, &typed, 100_000, style);
                let places: std::collections::HashSet<String> =
                    words.iter().map(|w| without_tone_position(w)).collect();
                words.len() - places.len()
            })
            .sum()
    };
    assert_eq!(twins(&offered::completer(&table), &table), 0);
    let table = misspelled_table();
    assert!(twins(&timsen::Completer::new(&table), &table) > 0);
    assert_eq!(twins(&offered::completer(&table), &table), 0);
}

#[test]
fn two_spellings_of_one_word_take_one_row() {
    let dictionary = real_dictionary();
    let table = Arc::clone(dictionary.lock().unwrap().table());
    let (all, ruled) = (timsen::Completer::new(&table), offered::completer(&table));
    for (y, i) in [
        ("lý", "lí"),
        ("kỹ", "kĩ"),
        ("quý", "quí"),
        ("sỹ", "sĩ"),
        ("tỷ", "tỉ"),
        ("mỳ", "mì"),
        ("quýt", "quít"),
        ("quỵt", "quịt"),
    ] {
        let start = y.chars().next().unwrap().to_string();
        let rows = |completer: &timsen::Completer| {
            let words = every_offer(completer, &start);
            words.iter().filter(|w| *w == y || *w == i).count()
        };
        assert_eq!((rows(&all), rows(&ruled)), (2, 1), "{y} {i}");
    }
}

#[test]
fn another_word_takes_the_row_of_a_second_spelling() {
    let mut e = suggesting_on(&real_dictionary());
    type_into(&mut e, &mut Vec::new(), &[("bacs", ' ')]);
    type_keys(&mut e, "s");
    assert_eq!(e.suggestions()[..3], ["sĩ", "sẽ", "sáu"]);
}

#[test]
fn two_words_that_differ_by_y_and_i_both_show() {
    let dictionary = real_dictionary();
    let table = Arc::clone(dictionary.lock().unwrap().table());
    let ruled = offered::completer(&table);
    for (y, i) in [
        ("hay", "hai"),
        ("tay", "tai"),
        ("ty", "ti"),
        ("ly", "li"),
        ("tỵ", "tị"),
        ("lỵ", "lị"),
    ] {
        let words = every_offer(&ruled, &y[..1]);
        for word in [y, i] {
            assert!(words.contains(&word.to_string()), "{word}");
        }
    }
}

/// Leaves a syllable no rule allows as composed, and places tones as the settings window does by
/// default (`hoà`).
fn keeping_slips(mut e: BambooEngine) -> BambooEngine {
    e.auto_non_vn_restore = false;
    let config = Config::builder()
        .free_tone_marking(true)
        .tone_style(ToneStyle::Traditional)
        .auto_correct(false)
        .build();
    e.preeditor.set_config(config);
    e
}

/// Types `keys` after `nó` `times` times, and checks that the field shows `word` and that it is learned.
fn learn_by_typing(
    dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>,
    keys: &str,
    word: &str,
    times: usize,
) {
    let mut e = keeping_slips(engine_on(dictionary));
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("nos", ' '), (keys, '.')].repeat(times),
    );
    assert_eq!(field, ["nó", word].repeat(times));
    assert_eq!(times_learned(dictionary, word), times as u64, "{word}");
}

/// The box once `keys` are typed after `nó`.
fn box_after(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>, keys: &str) -> Vec<String> {
    let mut e = keeping_slips(suggesting_on(dictionary));
    type_into(&mut e, &mut Vec::new(), &[("nos", ' ')]);
    type_keys(&mut e, keys);
    e.suggestions()
}

#[test]
fn a_learned_slip_that_is_no_syllable_stays_out_of_the_box() {
    for (keys, word, start) in [
        ("trowfii", "trờii", "trowf"),
        ("ddaauo", "đâuo", "ddaau"),
        ("jari", "jải", "ja"),
        ("quaa", "quâ", "qu"),
        ("chaws", "chắ", "ch"),
    ] {
        let dictionary = real_dictionary();
        learn_by_typing(&dictionary, keys, word, 6);
        let offered = box_after(&dictionary, start);
        assert!(!offered.contains(&word.to_string()), "{offered:?}");
    }
}

#[test]
fn a_learned_syllable_the_list_lacks_is_offered() {
    for (keys, word, start) in [("zuwowngf", "zường", "zư"), ("toej", "toẹ", "to")] {
        let dictionary = real_dictionary();
        let shown = |dictionary: &_| box_after(dictionary, start).contains(&word.to_string());
        learn_by_typing(
            &dictionary,
            keys,
            word,
            timsen::MIN_LEARNED_COUNT as usize - 1,
        );
        assert!(!shown(&dictionary), "{word} learned too few times");
        let dictionary = real_dictionary();
        learn_by_typing(&dictionary, keys, word, timsen::MIN_LEARNED_COUNT as usize);
        assert!(
            shown(&dictionary),
            "{word}: {:?}",
            box_after(&dictionary, start)
        );
        let mut saved = Vec::new();
        dictionary.lock().unwrap().save(&mut saved).unwrap();
        let table = Arc::clone(dictionary.lock().unwrap().table());
        let loaded = timsen::Dictionary::load(table, saved.as_slice()).unwrap();
        assert!(
            shown(&Arc::new(std::sync::Mutex::new(loaded))),
            "{word} loaded"
        );
    }
}

#[test]
fn suggestions_stay_on_when_the_run_is_dropped() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    // The front end drops a run by taking Đoán dấu off and putting it back.
    e.remove_diacritics();
    e.set_diacritics(Arc::clone(&dictionary), learning_on());
    type_keys(&mut e, "g");
    assert!(!e.suggestions().is_empty());
}

#[test]
fn suggestions_follow_the_tone_placement_setting() {
    for (style, word) in [(ToneStyle::Modern, "hòa"), (ToneStyle::Traditional, "hoà")] {
        let mut e = suggesting_on(&shared_dictionary());
        let config = Config::builder()
            .free_tone_marking(true)
            .tone_style(style)
            .build();
        e.preeditor.set_config(config);
        type_keys(&mut e, "ho");
        assert_eq!(e.suggestions(), [word], "{style:?}");
    }
}

#[test]
fn a_pick_commits_the_word_and_a_space() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "g");
    let words = e.suggestions();
    assert!(e.pick(words.iter().position(|w| w == "gõ").unwrap()));
    assert_eq!(e.pull_commit(), "gõ ");
    assert_eq!(e.get_preedit_string(), "");
    assert!(!e.pick(0), "one pick per list");
}

#[test]
fn backspace_right_after_a_pick_brings_back_what_was_typed() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "g");
    let words = e.suggestions();
    e.pick(words.iter().position(|w| w == "gõ").unwrap());
    commit_into(&mut e, &mut field);
    assert_eq!(e.take_back_pick().as_deref(), Some("gõ "));
    field.pop();
    assert_eq!(e.get_preedit_string(), "g");
    assert!(e.take_back_pick().is_none(), "once");
    type_into(&mut e, &mut field, &[("o", ' ')]);
    assert_eq!(
        field,
        ["toi", "gõ"],
        "typed on, the word is guessed as any other"
    );
}

/// Types `toi g` and picks gõ.
fn picked_go(e: &mut BambooEngine, field: &mut Vec<String>) {
    type_into(e, field, &[("toi", ' ')]);
    type_keys(e, "g");
    let words = e.suggestions();
    assert!(e.pick(words.iter().position(|w| w == "gõ").unwrap()));
    commit_into(e, field);
}

#[test]
fn a_picked_word_is_learned_with_its_run() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_go(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("phim", '.')]);
    assert_eq!(field, ["toi", "gõ", "phím"]);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
}

/// Types `toi viet` and picks the two words `Việt Nam`, as the box would offer a name.
fn picked_viet_nam(e: &mut BambooEngine, field: &mut Vec<String>) {
    type_into(e, field, &[("toi", ' ')]);
    type_keys(e, "viet");
    e.suggestions();
    e.suggested = vec!["Việt Nam".to_string()];
    assert!(e.pick(0));
    commit_into(e, field);
}

#[test]
fn every_word_of_a_pick_is_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_viet_nam(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("dep", '.')]);
    assert_eq!(field[1..3], ["Việt", "Nam"]);
    assert_eq!(times_learned(&dictionary, "việt"), 1);
    assert_eq!(times_learned(&dictionary, "nam"), 1);
}

#[test]
fn backspace_takes_back_every_word_of_a_pick() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_viet_nam(&mut e, &mut field);
    assert_eq!(e.take_back_pick().as_deref(), Some("Việt Nam "));
    assert_eq!(e.get_preedit_string(), "viet");
    field.truncate(1);
    type_into(&mut e, &mut field, &[("", '.')]);
    assert_eq!(times_learned(&dictionary, "nam"), 0);
}

#[test]
fn a_phrase_picked_before_a_reset_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_viet_nam(&mut e, &mut field);
    // Backspace may still take the whole pick back after a reset.
    e.reset();
    type_into(&mut e, &mut field, &[("toi", ' '), ("ban", '.')]);
    assert_eq!(times_learned(&dictionary, "việt"), 0);
    assert_eq!(times_learned(&dictionary, "nam"), 0);
}

fn picked_phrase(e: &mut BambooEngine, field: &mut Vec<String>, phrase: &str) {
    type_keys(e, "viet");
    e.suggestions();
    e.suggested = vec![phrase.to_string()];
    assert!(e.pick(0));
    commit_into(e, field);
}

#[test]
fn a_pick_across_a_run_end_is_not_taken_back() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_phrase(&mut e, &mut field, "Việt-Nam");
    assert_eq!(e.take_back_pick(), None);
}

#[test]
fn a_split_pick_before_a_reset_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_phrase(&mut e, &mut field, "Việt-Nam Giang");
    // The front end may still take the whole pick back after a reset.
    e.reset();
    type_into(&mut e, &mut field, &[("toi", ' '), ("ban", '.')]);
    assert_eq!(times_learned(&dictionary, "nam"), 0);
}

#[test]
fn a_failed_take_back_leaves_the_pick() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_phrase(&mut e, &mut field, "Việt  Nam");
    assert_eq!(e.take_back_pick(), None);
    type_into(&mut e, &mut field, &[("dep", '.')]);
    assert_eq!(times_learned(&dictionary, "nam"), 1);
}

#[test]
fn a_pick_taken_back_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_go(&mut e, &mut field);
    assert!(e.take_back_pick().is_some());
    field.pop();
    type_into(&mut e, &mut field, &[("i", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn a_picked_word_without_marks_is_learned_too() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "a");
    assert_eq!(e.suggestions(), ["anh"]);
    assert!(e.pick(0));
    commit_into(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("phim", '.')]);
    assert_eq!(times_learned(&dictionary, "anh"), 1);
}

#[test]
fn a_pick_last_in_a_run_that_stops_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_go(&mut e, &mut field);
    // Backspace may still take the pick back after a reset.
    e.reset();
    type_into(&mut e, &mut field, &[("toi", ' '), ("ban", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn a_pick_before_enter_is_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_go(&mut e, &mut field);
    e.process_key_event(KEY_RETURN, 0);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
}

#[test]
fn a_pick_in_a_run_whose_edit_was_dropped_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = suggesting_on(&dictionary);
    let mut field = Vec::new();
    picked_go(&mut e, &mut field);
    e.edit_dropped();
    type_into(&mut e, &mut field, &[("phim", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn a_pick_is_not_learned_with_learning_off() {
    let dictionary = shared_dictionary();
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(&dictionary), Arc::new(Learning::new(false)));
    e.set_suggesting(true);
    let mut field = Vec::new();
    picked_go(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("phim", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn only_the_key_right_after_a_pick_takes_it_back() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    type_keys(&mut e, "g");
    e.suggestions();
    e.pick(0);
    commit_into(&mut e, &mut field);
    type_keys(&mut e, "p");
    assert!(e.take_back_pick().is_none());
}

#[test]
fn no_suggestions_in_a_legacy_charset() {
    let mut e = suggesting_on(&shared_dictionary());
    e.set_output_charset("VNI Windows".to_string());
    type_keys(&mut e, "g");
    assert!(e.suggestions().is_empty());
}

#[test]
fn no_suggestions_while_the_field_shows_keys_as_typed() {
    let mut e = suggesting_on(&shared_dictionary());
    e.english_words = Arc::new(["phisk".to_string()].into_iter().collect());
    type_keys(&mut e, "phisk");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "phis");
    assert!(e.suggestions().is_empty(), "{:?}", e.suggestions());
}

#[test]
fn a_fix_a_pick_makes_before_it_can_be_taken_back() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &SHORT_THEN_SETTLED[..2]);
    type_keys(&mut e, "ph");
    let words = e.suggestions();
    let at = words.iter().position(|w| w == "phím");
    assert!(e.pick(at.unwrap()), "{words:?}");
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["ta", "gõ", "phím"]);
    assert!(e.earlier_fix_shown().is_some());
}

/// Types `ta ban ph` and picks phím, which the field shows with the space the pick added.
fn picked_phim(e: &mut BambooEngine, field: &mut String) {
    type_text(e, field, &[("ta", ' '), ("ban", ' ')]);
    type_keys(e, "ph");
    let words = e.suggestions();
    let at = words.iter().position(|w| w == "phím");
    assert!(e.pick(at.unwrap()), "{words:?}");
    commit_text_into(e, field);
    assert!(field.ends_with("phím "), "{field:?}");
}

#[test]
fn a_closing_mark_right_after_a_pick_takes_the_place_of_its_space() {
    for mark in ['.', ','] {
        let mut e = suggesting_on(&shared_dictionary());
        let mut field = String::new();
        picked_phim(&mut e, &mut field);
        field.pop();
        assert!(e.close_pick(mark as u32));
        let committed = e.pull_commit();
        field.push_str(if committed.is_empty() { "" } else { &committed });
        if committed.is_empty() {
            field.push(mark);
        }
        if let Some((old, new)) = e.pull_field_change() {
            assert!(field.ends_with(&old), "{field:?} does not end with {old:?}");
            field.truncate(field.len() - old.len());
            field.push_str(&new);
        }
        assert_eq!(
            field,
            format!("ta bàn phím{mark}"),
            "committed {committed:?}"
        );
        assert_eq!(
            e.diacritics.as_ref().unwrap().run_len(),
            0,
            "{mark} ends the run"
        );
    }
}

#[test]
fn only_the_key_right_after_a_pick_takes_its_space() {
    let mut e = suggesting_on(&shared_dictionary());
    let mut field = String::new();
    picked_phim(&mut e, &mut field);
    type_keys(&mut e, "a");
    assert!(!e.close_pick('.' as u32));
    let mut e = suggesting_on(&shared_dictionary());
    type_text(&mut e, &mut field, &[("ta", ' ')]);
    assert!(!e.close_pick('.' as u32), "no pick");
}

#[test]
fn a_key_the_engine_is_told_of_ends_the_take_back() {
    for notice in [BambooEngine::typed_on, BambooEngine::erased_back] {
        let mut e = suggesting_on(&shared_dictionary());
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("toi", ' ')]);
        type_keys(&mut e, "g");
        e.suggestions();
        assert!(e.pick(0));
        commit_into(&mut e, &mut field);
        apply_changes(e.pull_changes(), &mut field);
        notice(&mut e);
        assert!(e.take_back_pick().is_none());
    }
}

fn real_dictionary() -> Arc<std::sync::Mutex<timsen::Dictionary>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
    let table = timsen::Table::open(path).unwrap();
    Arc::new(std::sync::Mutex::new(timsen::Dictionary::new(Arc::new(
        table,
    ))))
}

#[test]
fn two_keys_typed_in_the_wrong_order_are_fixed_as_the_word_ends() {
    let dictionary = real_dictionary();
    for (typed, fixed) in [
        (&[("lmaf", ' ')][..], &["làm"][..]),
        (&[("toi", ' '), ("tahyas", ' ')], &["toi", "thấy"]),
    ] {
        let mut e = engine_on(&dictionary);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, typed);
        assert_eq!(field, fixed);
    }
}

#[test]
fn fixing_without_adding_marks_keeps_the_marks_typed() {
    let dictionary = real_dictionary();
    let typed = |adds_marks: bool, words: &[(&str, char)]| {
        let mut e = engine_on(&dictionary);
        e.set_adding_marks(adds_marks);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, words);
        field
    };
    let plain = [("anh", ' '), ("go", ' '), ("mac", ' '), ("hoai", '.')];
    assert_ne!(typed(true, &plain), ["anh", "go", "mac", "hoai"]);
    assert_eq!(typed(false, &plain), ["anh", "go", "mac", "hoai"]);
    for (words, fixed) in [
        (
            &[("toi", ' '), ("go", ' '), ("phmi", '.')][..],
            &["toi", "go", "phim"][..],
        ),
        (
            &[("tooi", ' '), ("gox", ' '), ("phmis", '.')],
            &["tôi", "gõ", "phím"],
        ),
        (&[("moij", ' '), ("mguoifw", '.')], &["mọi", "người"]),
        (&[("lmaf", ' ')], &["làm"]),
        (&[("nam", ' '), ("retne", ' ')], &["nam", "trên"]),
    ] {
        assert_eq!(typed(false, words), fixed);
    }
    let mut e = engine_on(&dictionary);
    e.set_adding_marks(false);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field, ["toi", "go", "phim"]);
    assert!(undo_with_backspace(&mut e, &mut field));
    assert_eq!(e.get_preedit_string(), "phmi");
}

/// Types `words` with the default settings and English list, fixing only or with no table.
fn typed_fixing_only(method: &str, fixing: bool, words: &[(&str, char)]) -> Vec<String> {
    let mut e = engine_with_default_settings(method);
    e.english_words = shipped_english_words();
    if fixing {
        e.set_diacritics(real_dictionary(), learning_on());
        e.set_adding_marks(false);
    }
    let mut field = Vec::new();
    type_into(&mut e, &mut field, words);
    field
}

#[test]
fn fixing_only_leaves_words_typed_right_as_without_the_table() {
    let typed = [("air", ' '), ("ddaauf", ' '), ("tieen", ' ')];
    assert_eq!(
        typed_fixing_only("Telex", true, &typed),
        typed_fixing_only("Telex", false, &typed)
    );
}

#[test]
fn fixing_only_keeps_marks_whatever_key_typed_them() {
    assert_eq!(typed_fixing_only("Telex", true, &[("lfam", ' ')]), ["làm"]);
}

/// Types `words` in `method` with the shipped table and English list, adding marks or not.
fn typed_with_table(method: &str, adding: bool, words: &[(&str, char)]) -> Vec<String> {
    let mut e = engine_with_default_settings(method);
    e.english_words = shipped_english_words();
    e.set_diacritics(real_dictionary(), learning_on());
    e.set_adding_marks(adding);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, words);
    field
}

#[test]
fn an_english_word_typed_right_is_not_fixed() {
    for adding in [false, true] {
        for keys in ["scar", "ensures"] {
            let field = typed_with_table("Telex", adding, &[("ok", ' '), (keys, ' ')]);
            assert_eq!(field, ["ok", keys], "adding marks: {adding}");
        }
    }
}

#[test]
fn a_word_kept_for_its_mark_digits_does_not_teach_that_it_is_meant() {
    let (dictionary, learning) = (real_dictionary(), learning_on());
    // Each line in a field of its own, as the app counts plain words outside command lines.
    let type_line = |keys: &str| {
        let mut e = engine_with_default_settings("VNI");
        e.set_diacritics(Arc::clone(&dictionary), Arc::clone(&learning));
        e.set_adding_marks(false);
        e.set_counting_plain_words(true);
        let mut field = Vec::new();
        let words: Vec<(&str, char)> = keys.split(' ').map(|w| (w, ' ')).collect();
        type_into(&mut e, &mut field, &words);
        field
    };
    for _ in 0..3 {
        type_line("toi go phmi1");
    }
    assert_eq!(type_line("toi go phmi"), ["toi", "go", "phim"]);
}

#[test]
fn a_word_typed_with_digit_keys_is_not_fixed_apart_from_them() {
    // The digits stay in the field after the word, so a fix of its letters would leave them there.
    for adding in [false, true] {
        for keys in ["mguoi72", "mguoi7"] {
            let field = typed_with_table("VNI", adding, &[("moi5", ' '), (keys, ' ')]);
            assert_eq!(field, ["mọi", "mguoi"], "adding marks: {adding}");
        }
        // A Telex digit is no mark key: the letters before it are fixed.
        let field = typed_with_table(
            "Telex",
            adding,
            &[("toi", ' '), ("go", ' '), ("phmi2", ' ')],
        );
        assert_eq!(
            field.last().map(|w| without_diacritics(w)),
            Some("phim".into())
        );
    }
}

#[test]
fn a_key_typed_two_places_off_is_fixed_at_its_space() {
    let dictionary = real_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("nam", ' '), ("retne", ' ')]);
    assert_eq!(field, ["nam", "trên"]);
}

#[test]
fn two_keys_typed_in_the_wrong_order_are_fixed_at_every_margin() {
    let dictionary = real_dictionary();
    for margin in [4.0, 3.0, 2.0] {
        let mut e = engine_on(&dictionary);
        e.set_fixing(Some(margin));
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("lmaf", ' ')]);
        assert_eq!(field, ["làm"], "at {margin}");
    }
}

#[test]
fn two_keys_typed_in_the_wrong_order_are_fixed_once_the_next_word_ends() {
    let mut e = engine_on(&real_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' '), ("bnaj", ' ')]);
    assert_eq!(field, ["toi", "bnaj"], "not when it ends");
    type_into(&mut e, &mut field, &[("bef", ' ')]);
    assert_eq!(field, ["toi", "bạn", "bè"]);
}

#[test]
fn the_strongest_margin_fixes_an_extra_key_at_least_as_the_middle_one() {
    let dictionary = real_dictionary();
    for margin in [3.0, 2.0] {
        let mut e = engine_on(&dictionary);
        e.set_fixing(Some(margin));
        let mut field = Vec::new();
        type_into(
            &mut e,
            &mut field,
            &[("bij", ' '), ("chweir", ' '), ("rooif", ' ')],
        );
        assert_eq!(field, ["bị", "chửi", "rồi"], "at {margin}");
    }
}

#[test]
fn an_extra_key_beside_another_is_fixed_below_the_cautious_margin_once_the_next_word_ends() {
    let dictionary = real_dictionary();
    for (margin, fixed) in [(4.0, "cvais"), (3.0, "cái"), (2.0, "cái")] {
        let mut e = engine_on(&dictionary);
        e.set_fixing(Some(margin));
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("tooi", ' '), ("cvais", ' ')]);
        assert_eq!(field[1], "cvais", "not when it ends, at {margin}");
        type_into(&mut e, &mut field, &[("nayf", ' ')]);
        assert_eq!(field, ["tôi", fixed, "này"], "at {margin}");
    }
}

#[test]
fn other_slips_get_no_bonus_at_the_middle_margin() {
    let dictionary = real_dictionary();
    for typo in ["ccais", "csais", "camis", "cqis"] {
        let mut e = engine_on(&dictionary);
        e.set_fixing(Some(3.0));
        let mut field = Vec::new();
        type_into(
            &mut e,
            &mut field,
            &[("tooi", ' '), (typo, ' '), ("nayf", ' ')],
        );
        assert_eq!(field, ["tôi", typo, "này"]);
    }
}

#[test]
fn an_extra_key_beside_another_is_fixed_by_the_margin_its_run_started_with() {
    let dictionary = real_dictionary();
    for (start, then, fixed) in [(3.0, 4.0, "cái"), (4.0, 3.0, "cvais")] {
        let mut e = engine_on(&dictionary);
        e.set_fixing(Some(start));
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("tooi", ' ')]);
        e.set_fixing(Some(then));
        type_into(&mut e, &mut field, &[("cvais", ' '), ("nayf", ' ')]);
        assert_eq!(field, ["tôi", fixed, "này"], "from {start} to {then}");
    }
}

/// What the word shows after each key of `keys`, typed after `before`.
fn shown_per_key(e: &mut BambooEngine, before: &[(&str, char)], keys: &str) -> Vec<String> {
    let mut field = Vec::new();
    type_into(e, &mut field, before);
    (keys.chars())
        .map(|c| {
            e.process_key_event(c as u32, 0);
            e.preedit_text.clone()
        })
        .collect()
}

#[test]
fn keys_show_as_typed_once_the_words_before_make_them_sure() {
    let mut e = engine_on(&real_dictionary());
    let shown = shown_per_key(&mut e, &[("vieets", ' ')], "test");
    assert_eq!(shown, ["t", "te", "tes", "test"]);
    let mut field = vec!["viết".to_string()];
    e.process_key_event(' ' as u32, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["viết", "test"]);
}

#[test]
fn keys_compose_where_the_words_before_do_not_make_them_sure() {
    let dictionary = real_dictionary();
    for before in [&[][..], &[("banhs", ' ')]] {
        let mut e = engine_on(&dictionary);
        let shown = shown_per_key(&mut e, before, "test");
        assert_eq!(shown, ["t", "te", "té", "tét"], "after {before:?}");
    }
}

/// With teencode on and the lists the apps load.
fn teencode_engine_on(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> BambooEngine {
    let mut e = engine_with_default_settings("Telex");
    e.english_words = shipped_english_words();
    e.keep_guard = Arc::new(
        include_str!("../../../data/keep-words.txt")
            .lines()
            .map(str::to_string)
            .collect(),
    );
    e.teencode = true;
    e.set_diacritics(Arc::clone(dictionary), learning_on());
    e
}

#[test]
fn a_teencode_word_is_not_erased_where_its_keys_are_sure() {
    let dictionary = real_dictionary();
    for (keys, word) in [("was", "wá"), ("kos", "kó"), ("kuwng", "kưng")] {
        for before in [&[][..], &[("nos", ' ')]] {
            let mut e = teencode_engine_on(&dictionary);
            let mut field = Vec::new();
            type_into(&mut e, &mut field, before);
            type_into(&mut e, &mut field, &[(keys, '.')]);
            assert_eq!(field.last().unwrap(), word, "after {before:?}");
        }
    }
}

#[test]
fn a_teencode_word_ended_by_enter_keeps_its_marks() {
    let dictionary = real_dictionary();
    for (keys, word) in [("was", "wá"), ("kos", "kó")] {
        let mut e = teencode_engine_on(&dictionary);
        type_keys(&mut e, keys);
        e.process_key_event(KEY_RETURN, 0);
        assert_eq!(e.pull_commit().trim_end(), word);
        assert!(e.pull_changes().is_empty(), "{word}");
    }
}

#[test]
fn a_capital_word_whose_keys_are_a_macro_is_still_teencode() {
    for end in [' ' as u32, KEY_RETURN] {
        let mut e = teencode_engine_on(&real_dictionary());
        e.macro_table = macro_table(&[("baw", "nghĩa")]);
        type_keys(&mut e, "BAW");
        e.process_key_event(end, 0);
        assert_eq!(e.pull_commit().trim_end(), "BĂ", "{end}");
    }
}

#[test]
fn a_key_too_many_after_a_kept_word_is_still_fixed() {
    let mut e = teencode_engine_on(&real_dictionary());
    let mut field = Vec::new();
    let words = [("toois", ' '), ("thifd", ' '), ("anh", ' '), ("ddi", '.')];
    type_into(&mut e, &mut field, &words);
    assert_eq!(field, ["tối", "thì", "anh", "đi"]);
}

#[test]
fn a_word_ended_after_backspace_is_still_fixed() {
    let mut e = engine_on(&shared_dictionary());
    e.set_whole_run(true);
    e.set_fix_marks(true);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("tooi", ' ')]);
    type_keys(&mut e, "gooxn");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_into(&mut e, &mut field, &[("", ' '), ("phim", '.')]);
    assert_eq!(field, ["tôi", "gõ", "phím"]);
}

#[test]
fn a_retoned_word_ended_by_enter_is_not_changed() {
    for end in [KEY_RETURN, '.' as u32] {
        let mut e = teencode_engine_on(&real_dictionary());
        type_keys(&mut e, "textj");
        e.process_key_event(end, 0);
        let mut field = Vec::new();
        commit_into(&mut e, &mut field);
        apply_changes(e.pull_changes(), &mut field);
        assert_eq!(field, ["tẹt"], "{end}");
    }
}

#[test]
fn a_stretched_word_shows_where_its_keys_are_sure() {
    let mut e = teencode_engine_on(&real_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("tenxnn", '.')]);
    assert_eq!(field, ["tẽnnn"]);
}

#[test]
fn a_macro_expands_where_its_keys_type_a_teencode_word() {
    for end in [' ', '.'] {
        let mut e = teencode_engine_on(&real_dictionary());
        e.macro_table = macro_table(&[("was", "nghĩa")]);
        type_keys(&mut e, "was");
        e.process_key_event(end as u32, 0);
        assert_eq!(e.pull_commit(), format!("nghĩa{end}"));
    }
}

#[test]
fn a_teencode_word_shows_while_typed_where_its_keys_are_sure() {
    let mut e = teencode_engine_on(&real_dictionary());
    assert_eq!(shown_per_key(&mut e, &[], "was").last().unwrap(), "wá");
}

#[test]
fn keys_shown_as_typed_stay_so_through_a_backspace() {
    let mut e = engine_on(&real_dictionary());
    shown_per_key(&mut e, &[("vieets", ' ')], "test");
    e.process_key_event(KEY_BACKSPACE, 0);
    assert_eq!(e.preedit_text, "tes");
    e.process_key_event('t' as u32, 0);
    assert_eq!(e.preedit_text, "test");
}

#[test]
fn keys_compose_while_typed_without_guessing() {
    let mut e = new_test_engine(&[], false);
    let shown = shown_per_key(&mut e, &[("vieets", ' ')], "test");
    assert_eq!(shown, ["t", "te", "té", "tét"]);
}

#[test]
fn keys_shown_as_typed_end_the_word_as_typed_after_a_backspace() {
    let dictionary = real_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("vieets", ' ')]);
    type_keys(&mut e, "test");
    e.process_key_event(KEY_BACKSPACE, 0);
    e.process_key_event(' ' as u32, 0);
    commit_into(&mut e, &mut field);
    apply_changes(e.pull_changes(), &mut field);
    assert_eq!(field, ["viết", "tes"]);
}

#[test]
fn the_word_after_keys_shown_as_typed_composes_again() {
    let mut e = engine_on(&real_dictionary());
    let shown = shown_per_key(&mut e, &[("vieets", ' '), ("test", ' ')], "tooi");
    assert_eq!(shown, ["t", "to", "tô", "tôi"]);
}

#[test]
fn a_field_turned_private_composes_the_word_being_typed() {
    let mut e = engine_on(&real_dictionary());
    shown_per_key(&mut e, &[("vieets", ' ')], "tes");
    assert_eq!(e.preedit_text, "tes");
    e.set_private(true);
    e.process_key_event('t' as u32, 0);
    assert_eq!(e.preedit_text, "tét");
}

#[test]
fn keys_shown_as_typed_keep_a_doubled_tone_key_through_later_words() {
    let mut e = engine_on(&real_dictionary());
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("vieets", ' '), ("tests", ' '), ("nayf", ' ')],
    );
    assert_eq!(field, ["viết", "tests", "này"]);
}

#[test]
fn a_word_rebuilt_while_keys_show_as_typed_shows_as_given() {
    let mut e = engine_on(&real_dictionary());
    shown_per_key(&mut e, &[("vieets", ' ')], "tes");
    assert_eq!(e.preedit_text, "tes");
    e.rebuild_from_text("tét");
    assert_eq!(e.preedit_text, "tét");
}

#[test]
fn a_macro_expanded_from_keys_shown_as_typed_is_never_learned() {
    let dictionary = real_dictionary();
    let mut e = engine_on(&dictionary);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("test", "ngó sen")]);
    type_into(&mut e, &mut Vec::new(), &[("vieets", ' ')]);
    type_keys(&mut e, "test");
    assert_eq!(e.preedit_text, "test");
    e.process_key_event(KEY_SPACE, 0);
    assert!(e.pull_commit().starts_with("ngó sen"));
    type_into(&mut e, &mut Vec::new(), &[("nayf", ' ')]);
    e.reset();
    let mut learned = Vec::new();
    dictionary.lock().unwrap().save(&mut learned).unwrap();
    let learned = String::from_utf8(learned).unwrap();
    assert!(learned.contains("viết"), "{learned}");
    assert!(!learned.contains("ngó"), "{learned}");
}

#[test]
fn keys_shown_as_typed_expand_their_macro_whichever_key_ends_them() {
    let dictionary = real_dictionary();
    for key in [KEY_SPACE, KEY_TAB, KEY_RETURN] {
        let mut e = engine_on(&dictionary);
        e.macro_enabled = true;
        e.macro_table = macro_table(&[("test", "ngó sen")]);
        type_into(&mut e, &mut Vec::new(), &[("vieets", ' ')]);
        type_keys(&mut e, "test");
        e.process_key_event(key, 0);
        assert!(e.pull_commit().starts_with("ngó sen"), "{key}");
    }
}

/// Whether the dictionary learned `word`, one the table lacks.
fn learned(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>, word: &str) -> bool {
    let typing = dictionary.lock().unwrap().typing();
    timsen::Run::new(typing, 0.99).learned_only(word)
}

fn new_weight(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>) -> u64 {
    dictionary.lock().unwrap().snapshot().new_weight()
}

/// What the front end does on Backspace right after a word: the app deletes what followed it, and
/// the word is reopened without the key reaching the engine.
fn reopen(e: &mut BambooEngine, word: &str) {
    e.reopen_committed(word);
}

#[test]
fn a_word_reopened_before_its_run_ends_is_learned_once() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("zef", ' ')]);
    reopen(&mut e, "zè");
    type_into(&mut e, &mut field, &[("", '.')]);
    assert_eq!(new_weight(&dictionary), 1);
}

#[test]
fn a_word_begun_before_a_forget_and_reopened_is_not_learned() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut e = engine_sharing(&dictionary, &learning);
    let mut field = Vec::new();
    type_keys(&mut e, "zef");
    learning.forgot();
    type_into(&mut e, &mut field, &[("", ' ')]);
    reopen(&mut e, "zè");
    type_into(&mut e, &mut field, &[("", '.')]);
    assert_eq!(new_weight(&dictionary), 0);
}

#[test]
fn a_word_reopened_to_be_changed_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("zef", ' ')]);
    reopen(&mut e, "zè");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_into(&mut e, &mut field, &[("af", '.')]);
    assert!(!learned(&dictionary, "zè"), "{field:?}");
    assert!(learned(&dictionary, "zà"), "{field:?}");
}

#[test]
fn a_word_erased_without_a_reopen_is_learned_again_when_typed_again() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("zef", '.')]);
    // Backspace the engine sees: the app erases with nothing reopened.
    e.process_key_event(KEY_BACKSPACE, 0);
    e.erased_back();
    type_into(&mut e, &mut field, &[("zef", '.')]);
    assert_eq!(new_weight(&dictionary), 2);
}

#[test]
fn a_word_reopened_then_left_is_learned_again_when_typed_again() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("zef", '.')]);
    reopen(&mut e, "zè");
    // A click elsewhere.
    e.reset();
    type_into(&mut e, &mut field, &[("zef", '.')]);
    assert_eq!(new_weight(&dictionary), 2);
}

#[test]
fn a_learned_word_reopened_and_changed_learns_the_new_word() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("zef", '.')]);
    reopen(&mut e, "zè");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_into(&mut e, &mut field, &[("af", '.')]);
    assert!(learned(&dictionary, "zà"), "{field:?}");
    assert_eq!(new_weight(&dictionary), 2);
    type_into(&mut e, &mut field, &[("zef", '.')]);
    assert_eq!(new_weight(&dictionary), 3, "typed again later");
}

#[test]
fn the_word_before_a_reopened_one_counts_as_left_alone() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    e.set_counting_plain_words(true);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("khum", '.'), ("khum", '.')]);
    type_into(&mut e, &mut field, &[("khum", ' '), ("zef", ' ')]);
    reopen(&mut e, "zè");
    assert!(
        learned(&dictionary, "khum"),
        "the third time it was typed on"
    );
    assert!(!learned(&dictionary, "zè"), "not ended yet");
}

/// How many times the dictionary learned `word` alone.
fn times_learned(dictionary: &Arc<std::sync::Mutex<timsen::Dictionary>>, word: &str) -> u64 {
    let mut out = Vec::new();
    dictionary.lock().unwrap().save(&mut out).unwrap();
    let saved = String::from_utf8(out).unwrap();
    let line = saved.lines().find_map(|l| {
        let mut parts = l.split('\t');
        (parts.next() == Some("1"))
            .then(|| (parts.next(), parts.next()))
            .filter(|(_, w)| *w == Some(word))
    });
    line.and_then(|(count, _)| count?.parse().ok()).unwrap_or(0)
}

/// `toi gõ phím.`: Đoán dấu marked the last two words.
fn type_guesses(e: &mut BambooEngine, field: &mut Vec<String>) {
    type_into(e, field, &[("toi", ' '), ("go", ' '), ("phim", '.')]);
    assert_eq!(field[field.len() - 3..], ["toi", "gõ", "phím"]);
}

/// Types a run that ends by typing, so the guesses before it are learned.
fn type_next_run(e: &mut BambooEngine, field: &mut Vec<String>) {
    type_into(e, field, &[("toi", ' '), ("ban", '.')]);
}

#[test]
fn a_guess_left_alone_is_learned_once_the_next_run_ends() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    assert_eq!(
        times_learned(&dictionary, "gõ"),
        0,
        "kept while the next run goes on"
    );
    type_into(&mut e, &mut field, &[("ban", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
    assert_eq!(times_learned(&dictionary, "phím"), 1);
    assert_eq!(
        times_learned(&dictionary, "toi"),
        0,
        "the first word shows no marks"
    );
}

#[test]
fn a_guess_retoned_after_two_resets_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    // Selecting the word moves the cursor, maybe twice, before Cứu dấu changes it.
    e.reset();
    e.reset();
    e.guess_changed("gõ");
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
    assert_eq!(times_learned(&dictionary, "phím"), 1);
}

#[test]
fn a_guess_taken_back_to_type_on_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    // Backspace erases the full stop and reopens the word.
    reopen(&mut e, "phím");
    e.reset();
    type_next_run(&mut e, &mut field);
    type_into(&mut e, &mut field, &[("toi", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
    assert_eq!(times_learned(&dictionary, "phím"), 0);
}

#[test]
fn a_guess_erased_with_ctrl_backspace_is_not_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    e.erased_back();
    e.reset();
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
    assert_eq!(times_learned(&dictionary, "phím"), 0);
}

#[test]
fn an_undone_guess_leaves_the_one_before_it_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    assert!(undo_with_backspace(&mut e, &mut field));
    // A click elsewhere.
    e.reset();
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
    assert_eq!(times_learned(&dictionary, "phím"), 0);
}

#[test]
fn no_guess_is_learned_from_a_run_whose_change_was_dropped() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    e.edit_dropped();
    e.reset();
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn reopening_a_word_keeps_an_earlier_one_spelled_alike_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("gox", ' '), ("gox", ' ')]);
    reopen(&mut e, "gõ");
    e.process_key_event(KEY_BACKSPACE, 0);
    type_into(&mut e, &mut field, &[("a", '.')]);
    assert_eq!(times_learned(&dictionary, "gõ"), 1, "{field:?}");
}

#[test]
fn guesses_are_not_learned_once_learning_is_turned_off() {
    let dictionary = shared_dictionary();
    let learning = learning_on();
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(&dictionary), Arc::clone(&learning));
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    e.reset();
    learning.set(false);
    learning.set(true);
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn an_undo_before_the_run_ends_leaves_the_words_before_it_learned() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", ' ')],
    );
    assert!(undo_with_backspace(&mut e, &mut field));
    e.reset();
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 1);
    assert_eq!(times_learned(&dictionary, "phím"), 0);
}

#[test]
fn a_backspace_once_the_run_is_gone_drops_every_waiting_guess() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    // A selection, then Backspace over it: which word went is not known.
    e.reset();
    e.erased_back();
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
    assert_eq!(times_learned(&dictionary, "phím"), 0);
}

#[test]
fn a_key_over_a_selection_drops_each_word_selected() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    e.reset();
    e.guess_changed("gõ phím");
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
    assert_eq!(times_learned(&dictionary, "phím"), 0);
}

#[test]
fn guesses_waiting_past_many_runs_are_learned_oldest_first() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    for _ in 0..=diacritics::MAX_LEFT_RUNS {
        type_into(
            &mut e,
            &mut field,
            &[("toi", ' '), ("go", ' '), ("phim", ' ')],
        );
        e.reset();
    }
    assert_eq!(
        times_learned(&dictionary, "gõ"),
        1,
        "the oldest, with no run ended by typing"
    );
}

#[test]
fn a_change_dropped_after_a_reset_drops_the_waiting_guesses() {
    let dictionary = shared_dictionary();
    let mut e = engine_on(&dictionary);
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phim", '.')],
    );
    // Enter's replacement starts after a reset, then focus leaves before the field shows it.
    e.reset();
    e.edit_dropped();
    type_next_run(&mut e, &mut field);
    assert_eq!(times_learned(&dictionary, "gõ"), 0);
}

#[test]
fn suggestions_offer_the_word_used_last_first_among_words_learned_as_often() {
    let offered = |first: &str, last: &str| {
        let (dictionary, learning) = (shared_dictionary(), learning_on());
        for word in [first, last] {
            let mut d = dictionary.lock().unwrap();
            for _ in 0..timsen::MIN_LEARNED_COUNT {
                learning.teach(&mut d, &[Some("tôi"), Some(word)]);
            }
        }
        let mut e = new_test_engine(&[], false);
        e.set_diacritics(dictionary, learning);
        e.set_suggesting(true);
        let mut field = Vec::new();
        type_into(&mut e, &mut field, &[("toi", ' ')]);
        type_keys(&mut e, "g");
        e.suggestions()
    };
    for (first, last) in [("gauss", "gemini"), ("gemini", "gauss")] {
        let words = offered(first, last);
        assert_eq!(words[..2], [last, first], "{last} learned last");
    }
}

#[test]
fn a_word_learned_as_typed_is_noted_as_used() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut e = new_test_engine(&[], false);
    e.set_diacritics(Arc::clone(&dictionary), Arc::clone(&learning));
    let mut field = Vec::new();
    for _ in 0..timsen::MIN_LEARNED_COUNT {
        type_into(&mut e, &mut field, &[("ghees", '.')]);
    }
    type_into(&mut e, &mut field, &[("toi", ' ')]);
    let kept = learning
        .recency_to_save(&dictionary.lock().unwrap().snapshot())
        .unwrap_or_default();
    assert!(kept.contains("ghế\t"), "{kept}");
}

#[test]
fn a_guess_left_alone_is_noted_as_used_once_learned() {
    let (dictionary, learning) = (shared_dictionary(), learning_on());
    let mut e = engine_sharing(&dictionary, &learning);
    let mut field = Vec::new();
    type_guesses(&mut e, &mut field);
    type_next_run(&mut e, &mut field);
    let kept = learning
        .recency_to_save(&dictionary.lock().unwrap().snapshot())
        .unwrap_or_default();
    assert!(kept.contains("phím\t"), "{kept}");
}

/// An engine guessing with the tiny table, whose spelling list holds `words`.
fn engine_correcting(words: &[&str], learning: Arc<Learning>) -> BambooEngine {
    let mut e = new_test_engine(words, false);
    e.set_diacritics(shared_dictionary(), learning);
    e.corrects = true;
    e
}

/// Types `keys` and Space, then, as the front end does on Backspace right after, reopens the word
/// committed, erases it and types `over` and Space instead. Returns the word first committed.
fn type_over(e: &mut BambooEngine, keys: &str, over: &str) -> String {
    type_keys(e, keys);
    e.process_key_event(KEY_SPACE, 0);
    let first = e.pull_commit();
    let word = first.trim_end().to_string();
    assert!(!e.process_key_event(KEY_BACKSPACE, 0));
    e.reopen_committed(&word);
    for _ in word.chars() {
        e.process_key_event(KEY_BACKSPACE, 0);
    }
    type_keys(e, over);
    e.process_key_event(KEY_SPACE, 0);
    e.pull_commit();
    word
}

/// Types `keys`, erases them with Backspace before any space, types `over` and Space.
fn erase_and_retype(e: &mut BambooEngine, keys: &str, erased: usize, over: &str) -> String {
    type_keys(e, keys);
    for _ in 0..erased {
        e.process_key_event(KEY_BACKSPACE, 0);
    }
    type_keys(e, over);
    e.process_key_event(KEY_SPACE, 0);
    e.pull_commit()
}

#[test]
fn a_slip_erased_and_retyped_twice_is_corrected_so() {
    let mut e = engine_correcting(&["chửi"], learning_on());
    assert_eq!(erase_and_retype(&mut e, "chweir", 6, "chuwir"), "chửi ");
    assert_eq!(commit_of(&mut e, "chweir"), "chweir ", "once is not enough");
    erase_and_retype(&mut e, "chweir", 6, "chuwir");
    assert_eq!(commit_of(&mut e, "chweir"), "chửi ");
}

#[test]
fn a_slip_two_keys_off_erased_and_retyped_twice_is_corrected_so() {
    let mut e = engine_correcting(&["chửi"], learning_on());
    for _ in 0..2 {
        erase_and_retype(&mut e, "xhweir", 6, "chwir");
    }
    assert_eq!(commit_of(&mut e, "xhweir"), "chửi ");
}

#[test]
fn a_slip_erased_then_rebuilt_from_the_field_is_not_learned() {
    let mut e = engine_correcting(&["cái"], learning_on());
    for _ in 0..3 {
        type_keys(&mut e, "cvais");
        for _ in 0..5 {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        e.rebuild_from_text("cái");
        e.process_key_event(KEY_SPACE, 0);
        e.pull_commit();
    }
    assert_eq!(commit_of(&mut e, "cvais"), "cvais ");
}

#[test]
fn a_word_typed_over_a_slip_and_erased_with_ctrl_backspace_is_not_learned() {
    let mut e = engine_correcting(&["cái"], learning_on());
    for _ in 0..3 {
        type_keys(&mut e, "cvais");
        for _ in 0..5 {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "cais");
        e.process_key_event(KEY_BACKSPACE, CONTROL_MASK);
        e.pull_commit();
        e.reset();
    }
    assert_eq!(commit_of(&mut e, "cvais"), "cvais ");
}

#[test]
fn a_word_typed_over_after_space_and_erased_with_ctrl_backspace_is_not_learned() {
    let mut e = engine_correcting(&["cái"], learning_on());
    for _ in 0..3 {
        type_keys(&mut e, "cvais");
        e.process_key_event(KEY_SPACE, 0);
        let word = e.pull_commit().trim_end().to_string();
        e.process_key_event(KEY_BACKSPACE, 0);
        e.reopen_committed(&word);
        for _ in word.chars() {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "cais");
        e.process_key_event(KEY_BACKSPACE, CONTROL_MASK);
        e.pull_commit();
        e.reset();
    }
    assert_eq!(commit_of(&mut e, "cvais"), "cvais ");
}

#[test]
fn a_slip_erased_needs_keys_near_the_word_typed_over_it() {
    let mut e = engine_correcting(&["tôi"], learning_on());
    for _ in 0..3 {
        erase_and_retype(&mut e, "qoi", 3, "tooi");
    }
    assert_eq!(commit_of(&mut e, "qoi"), "qoi ");
}

#[test]
fn the_last_slip_erased_is_the_one_typed_over() {
    let mut e = engine_correcting(&["chửi"], learning_on());
    for _ in 0..2 {
        type_keys(&mut e, "zzzzz");
        for _ in 0..5 {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        erase_and_retype(&mut e, "chweir", 6, "chuwir");
    }
    assert_eq!(commit_of(&mut e, "chweir"), "chửi ");
}

#[test]
fn a_slip_erased_keeps_needing_near_keys_after_another_word_is_erased() {
    let mut e = engine_correcting(&["tôi"], learning_on());
    for _ in 0..3 {
        type_keys(&mut e, "qoi");
        for _ in 0..3 {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "cais");
        for _ in 0..3 {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "tooi");
        e.process_key_event(KEY_SPACE, 0);
        e.pull_commit();
    }
    assert_eq!(commit_of(&mut e, "qoi"), "qoi ");
}

#[test]
fn a_word_typed_over_a_slip_and_erased_after_a_ctrl_press_is_not_learned() {
    const KEY_CONTROL_L: u32 = 0xffe3;
    let mut e = engine_correcting(&["cái"], learning_on());
    for _ in 0..3 {
        type_keys(&mut e, "cvais");
        for _ in 0..5 {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "cais");
        e.process_key_event(KEY_CONTROL_L, 0);
        e.process_key_event(KEY_BACKSPACE, CONTROL_MASK);
        e.pull_commit();
        e.reset();
    }
    assert_eq!(commit_of(&mut e, "cvais"), "cvais ");
}

#[test]
fn a_slip_erased_only_in_part_is_not_learned() {
    let mut e = engine_correcting(&["chửi"], learning_on());
    for _ in 0..3 {
        erase_and_retype(&mut e, "chweir", 3, "uwir");
    }
    assert_eq!(commit_of(&mut e, "chweir"), "chweir ");
}

#[test]
fn an_english_word_erased_and_retyped_is_not_learned() {
    let mut e = engine_correcting(&["chửi"], learning_on());
    e.english_words = Arc::new(["chweir".to_string()].into_iter().collect());
    for _ in 0..3 {
        erase_and_retype(&mut e, "chweir", 6, "chuwir");
    }
    assert_eq!(commit_of(&mut e, "chweir"), "chweir ");
}

#[test]
fn a_slip_erased_for_another_word_is_not_learned() {
    let mut e = engine_correcting(&["chửi", "mắng"], learning_on());
    for _ in 0..3 {
        erase_and_retype(&mut e, "chweir", 6, "mawngs");
    }
    assert_eq!(commit_of(&mut e, "chweir"), "chweir ");
}

#[test]
fn a_word_typed_over_twice_the_same_way_is_corrected_so() {
    let mut e = engine_correcting(&["cái"], learning_on());
    let typed = type_over(&mut e, "cvais", "cais");
    assert_eq!(
        commit_of(&mut e, "cvais"),
        format!("{typed} "),
        "once is not enough"
    );
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    assert_eq!(commit_of(&mut e, "Cvais"), "Cái ");
}

#[test]
fn backspace_takes_a_correction_back_for_good() {
    let mut e = engine_correcting(&["cái"], learning_on());
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    take_back(&mut e, &typed);
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.pull_commit(), format!("{typed} "));
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
}

/// A command line with Đoán dấu off in the field, learning through `learning`. Slips are not
/// fixed, as one would make cvais cái without anything learned.
fn shell_learning(words: &[&str], learning: Arc<Learning>) -> BambooEngine {
    let mut e = new_test_engine(words, false);
    e.in_shell = true;
    e.shell_learning = Some(learning);
    e
}

#[test]
fn a_command_line_learns_a_word_typed_over_only_with_marks() {
    let learning = learning_on();
    let mut e = shell_learning(&["cái", "main"], Arc::clone(&learning));
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    take_back(&mut e, &typed);
    e.process_key_event(KEY_SPACE, 0);
    assert_eq!(e.pull_commit(), format!("{typed} "), "taken back");
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "), "for good");
    // A command typed over stays as it is.
    type_over(&mut e, "mian", "main");
    type_over(&mut e, "mian", "main");
    assert_eq!(commit_of(&mut e, "mian"), "mian ");
    let mut chat = engine_correcting(&["main"], learning);
    assert_eq!(
        commit_of(&mut chat, "mian"),
        "mian ",
        "nor learned for elsewhere"
    );

    let mut off = shell_learning(&["cái"], Arc::new(Learning::new(false)));
    type_over(&mut off, "cvais", "cais");
    let typed = type_over(&mut off, "cvais", "cais");
    assert_eq!(
        commit_of(&mut off, "cvais"),
        format!("{typed} "),
        "learning off"
    );
}

#[test]
fn a_command_line_corrects_no_command_no_word_after_a_digit_and_learns_nothing_private() {
    let learning = learning_on();
    learning.load(
        crate::engine::Part::Corrections,
        "ngosen-corrections 1\nvk\tvợ\ncvais\tcái\n",
    );
    let mut e = shell_learning(&["cái", "vợ"], Arc::clone(&learning));
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    assert_eq!(commit_of(&mut e, "vk"), "vk ", "a command");
    assert!(!commit_of(&mut e, "9cvais").contains('á'), "after a digit");
    let fresh = learning_on();
    let mut private = shell_learning(&["cái"], Arc::clone(&fresh));
    private.set_private(true);
    type_over(&mut private, "cvais", "cais");
    type_over(&mut private, "cvais", "cais");
    assert_eq!(fresh.correction("cvais"), None, "private");
}

#[test]
fn a_command_line_uses_only_corrections_with_marks() {
    let learning = learning_on();
    let mut chat = engine_correcting(&["cái", "main"], Arc::clone(&learning));
    for (keys, over) in [
        ("cvais", "cais"),
        ("cvais", "cais"),
        ("mian", "main"),
        ("mian", "main"),
    ] {
        type_over(&mut chat, keys, over);
    }
    assert_eq!(commit_of(&mut chat, "mian"), "main ", "learned in chat");
    let mut e = shell_learning(&["cái", "main"], learning);
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    assert_eq!(commit_of(&mut e, "mian"), "mian ");
}

#[test]
fn only_a_slip_into_a_word_from_one_that_is_none_is_learned() {
    let cases = [
        // The word typed over is a word: rewritten on purpose.
        (&["hai", "hao"][..], "hai", "hao"),
        // Too far apart.
        (&["bạn"][..], "toi", "banj"),
        // The new word is none.
        (&["cái"][..], "cvais", "caif"),
        // Only marks differ: Đoán dấu tells those apart by the words around them.
        (&["đường"][..], "duong", "dduwowngf"),
    ];
    for (words, keys, over) in cases {
        let mut e = engine_correcting(words, learning_on());
        let typed = type_over(&mut e, keys, over);
        type_over(&mut e, keys, over);
        assert_eq!(
            commit_of(&mut e, keys),
            format!("{typed} "),
            "{keys} {over}"
        );
    }
}

#[test]
fn corrections_need_learning_and_go_with_a_forget() {
    let learning = Arc::new(Learning::new(false));
    let mut e = engine_correcting(&["cái"], Arc::clone(&learning));
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(
        commit_of(&mut e, "cvais"),
        format!("{typed} "),
        "learning off"
    );

    learning.set(true);
    type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    // Learning off stops using them; like the words learned, they stay until forgotten.
    learning.set(false);
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
    learning.set(true);
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
    learning.forgot();
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
}

#[test]
fn erasing_past_the_reopened_word_is_no_correction() {
    let mut e = engine_correcting(&["cái"], learning_on());
    let mut typed = String::new();
    for _ in 0..2 {
        type_keys(&mut e, "cvais");
        e.process_key_event(KEY_SPACE, 0);
        typed = e.pull_commit().trim_end().to_string();
        e.process_key_event(KEY_BACKSPACE, 0);
        e.reopen_committed(&typed);
        // One more than the word: the text before it goes too.
        for _ in 0..=typed.chars().count() {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "cais");
        e.process_key_event(KEY_SPACE, 0);
        e.pull_commit();
    }
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
}

#[test]
fn a_fix_undone_and_typed_over_twice_is_corrected_so() {
    let mut e = engine_correcting(&["phim"], learning_on());
    for _ in 0..2 {
        e.reset();
        let mut field = Vec::new();
        type_into(
            &mut e,
            &mut field,
            &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
        );
        assert_eq!(field, ["toi", "gõ", "phím"]);
        assert!(undo_with_backspace(&mut e, &mut field));
        for _ in "phmi".chars() {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "phim");
        commit_reopened(&mut e, &mut field);
        assert_eq!(
            field.last().map(String::as_str),
            Some("phím"),
            "guessed afresh"
        );
    }
    assert_eq!(commit_of(&mut e, "phmi"), "phim ");

    // The correction gets the marks the word typed in its place got.
    e.reset();
    let mut field = Vec::new();
    type_into(
        &mut e,
        &mut field,
        &[("toi", ' '), ("go", ' '), ("phmi", ' ')],
    );
    assert_eq!(field, ["toi", "gõ", "phím"]);
}

#[test]
fn words_typed_over_are_left_alone_where_the_field_takes_no_corrections() {
    let mut e = engine_correcting(&["cái"], learning_on());
    e.corrects = false;
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    e.corrects = true;
    assert_eq!(
        commit_of(&mut e, "cvais"),
        format!("{typed} "),
        "not learned there"
    );

    type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    e.corrects = false;
    assert_eq!(
        commit_of(&mut e, "cvais"),
        format!("{typed} "),
        "not applied there"
    );
}

#[test]
fn an_english_word_or_one_in_capitals_typed_over_is_no_typo() {
    for (keys, over, english) in [("dog", "dongf", &["dog"][..]), ("CVAIS", "CAIS", &[][..])] {
        let mut e = engine_correcting(&["dòng", "cái"], learning_on());
        e.english_words = Arc::new(english.iter().map(|w| w.to_string()).collect());
        let typed = type_over(&mut e, keys, over).to_lowercase();
        type_over(&mut e, keys, over);
        let lower = keys.to_lowercase();
        assert_eq!(commit_of(&mut e, &lower), format!("{typed} "), "{keys}");
    }
}

#[test]
fn a_word_the_field_did_not_show_whole_is_no_typo() {
    let mut e = engine_correcting(&["cái"], learning_on());
    for _ in 0..2 {
        // Space split côngty into two words, so Backspace restores a word the field never showed.
        commit_of(&mut e, "toi");
        e.process_key_event(KEY_BACKSPACE, 0);
        e.reopen_committed("cvais");
        for _ in "cvais".chars() {
            e.process_key_event(KEY_BACKSPACE, 0);
        }
        type_keys(&mut e, "cais");
        e.process_key_event(KEY_SPACE, 0);
        e.pull_commit();
    }
    assert_eq!(commit_of(&mut e, "cvais"), "cvais ");
}

#[test]
fn another_word_typed_over_in_between_starts_the_count_again() {
    let mut e = engine_correcting(&["cái"], learning_on());
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cvai");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), "cái ");
}

#[test]
fn a_correction_waits_for_space() {
    let mut e = engine_correcting(&["cái"], learning_on());
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    for end in ['.', ','] {
        e.reset();
        type_keys(&mut e, "cvais");
        e.process_key_event(end as u32, 0);
        assert_eq!(e.pull_commit(), format!("{typed}{end}"));
    }
}

#[test]
fn a_chat_abbreviation_typed_over_stays_the_users() {
    let mut e = engine_correcting(&["cái"], learning_on());
    e.shorthand = shorthand(&[("cvais", "cũng vậy")]);
    e.shorthand.keep_as_typed("cvais").unwrap();
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
}

#[test]
fn a_macro_typed_in_between_starts_the_count_again() {
    let mut e = engine_correcting(&["cái"], learning_on());
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("zz", "cà phê")]);
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "zz");
    type_over(&mut e, "cvais", "cais");
    assert_eq!(commit_of(&mut e, "cvais"), format!("{typed} "));
}

#[test]
fn a_correction_needs_unicode_to_be_given_back() {
    let mut e = engine_correcting(&["cái"], learning_on());
    let typed = type_over(&mut e, "cvais", "cais");
    type_over(&mut e, "cvais", "cais");
    e.output_charset = "VIQR".to_string();
    assert_eq!(
        commit_of(&mut e, "cvais"),
        e.encode_text(&format!("{typed} "))
    );
}

/// The shipped table with the listed names, which give phrases their capitals.
fn names_dictionary() -> Arc<std::sync::Mutex<timsen::Dictionary>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
    let mut table = timsen::Table::open(path).unwrap();
    let names = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.names");
    table
        .load_extras(std::fs::read(names).unwrap().as_slice())
        .unwrap();
    Arc::new(std::sync::Mutex::new(timsen::Dictionary::new(Arc::new(
        table,
    ))))
}

#[test]
fn with_phrases_on_the_box_offers_the_word_typed_and_what_follows_it() {
    let dictionary = names_dictionary();
    let offered = |words: usize, before: &[(&str, char)], keys: &str| {
        let mut e = suggesting_on(&dictionary);
        e.set_phrase_words(words);
        type_into(&mut e, &mut Vec::new(), before);
        type_keys(&mut e, keys);
        (e.suggestions(), e)
    };
    let (words, _) = offered(0, &[("cuar", ' ')], "cong");
    assert!(!words.iter().any(|w| w.contains(' ')), "off: {words:?}");
    // The first phrase takes the second row, which Tab picks.
    let (words, mut e) = offered(2, &[("cuar", ' ')], "cong");
    assert_eq!(
        words.get(1).map(String::as_str),
        Some("công ty"),
        "{words:?}"
    );
    // Up to four phrases, after the first row's single word.
    assert!(!words[0].contains(' '), "{words:?}");
    assert!(
        words.iter().filter(|w| w.contains(' ')).count() <= 4,
        "{words:?}"
    );
    assert!(words.contains(&"cộng đồng".to_string()), "{words:?}");
    assert!(words.len() <= suggest::SUGGESTIONS);
    assert!(e.pick(1));
    assert_eq!(e.pull_commit(), "công ty ");
    let (words, _) = offered(2, &[], "troi");
    assert!(words.contains(&"trời đất".to_string()), "{words:?}");
    // A listed name gets its capitals; a third word comes only when asked for and sure.
    let (words, _) = offered(2, &[("toi", ' '), ("o", ' ')], "viet");
    assert!(words.contains(&"Việt Nam".to_string()), "{words:?}");
    let (two, _) = offered(2, &[("o", ' '), ("ho", ' ')], "chi");
    let (three, _) = offered(3, &[("o", ' '), ("ho", ' ')], "chi");
    assert!(two.contains(&"Chí Minh".to_string()), "{two:?}");
    assert!(three.iter().all(|w| w.split(' ').count() <= 3), "{three:?}");
    // A first word left plain is no context: after it the table knows runs typed without marks.
    let (words, _) = offered(2, &[("ho", ' ')], "chi");
    assert!(!words.contains(&"chi minh".to_string()), "{words:?}");
    // One letter offers no phrase.
    let (words, _) = offered(2, &[("cuar", ' ')], "c");
    assert!(!words.iter().any(|w| w.contains(' ')), "{words:?}");
}

#[test]
fn phrases_keep_tab_for_macros_their_order_and_the_capitals_of_long_names() {
    let dictionary = names_dictionary();
    let offered = |words: usize, before: &[(&str, char)], keys: &str| {
        let mut e = suggesting_on(&dictionary);
        e.set_phrase_words(words);
        type_into(&mut e, &mut Vec::new(), before);
        type_keys(&mut e, keys);
        e.suggestions()
    };
    // Tab expands the user's own macro, so no phrase may take its row.
    let mut e = suggesting_on(&dictionary);
    e.set_phrase_words(2);
    e.macro_enabled = true;
    e.macro_table = macro_table(&[("troi", "trời ơi là trời")]);
    type_keys(&mut e, "troi");
    let words = e.suggestions();
    assert!(!words.iter().any(|w| w.contains(' ')), "{words:?}");
    // A phrase already offered as a name keeps its rank among the phrases.
    let words = offered(2, &[], "viet");
    let at = |w: &str| words.iter().position(|o| o == w);
    assert!(at("Việt Nam").is_some(), "{words:?}");
    assert!(
        at("viết tắt").is_none_or(|t| at("Việt Nam") < Some(t)),
        "{words:?}"
    );
    // A name of three words gets all its capitals.
    let words = offered(3, &[("thanh", ' '), ("pho", ' ')], "ho");
    assert!(words.contains(&"Hồ Chí Minh".to_string()), "{words:?}");
}

fn shipped_english() -> Vec<&'static str> {
    include_str!("../../../data/english-common.txt")
        .lines()
        .collect()
}

#[test]
fn backspace_after_a_key_that_took_a_mark_off_drops_both_keys() {
    // With the shipped list, `ish` starts English words, so the s left showed again as typed.
    for (keys, want) in [
        ("iss⌫h", "ih"),
        ("chaoss⌫h", "chaoh"),
        ("issue⌫⌫⌫h", "ih"),
        ("iss⌫s", "í"),
        ("grass2iss⌫", "grass2i"),
        ("isS⌫h", "ih"),
    ] {
        let mut e = engine_with_english(&shipped_english());
        for c in keys.chars() {
            if c == '⌫' {
                e.process_key_event(KEY_BACKSPACE, 0);
            } else {
                type_keys(&mut e, &c.to_string());
            }
        }
        assert_eq!(e.preedit_text, want, "{keys}");
    }
}

#[test]
fn a_copy_shares_the_guessing_state_until_it_writes() {
    let mut e = engine_on(&shared_dictionary());
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("toi", ' '), ("go", ' ')]);
    type_keys(&mut e, "phi");
    let shared = |e: &BambooEngine, copy: &BambooEngine| {
        Arc::ptr_eq(
            e.diacritics.as_ref().unwrap(),
            copy.diacritics.as_ref().unwrap(),
        )
    };
    let mut copy = e.clone();
    copy.process_key_event('m' as u32, 0);
    assert!(
        shared(&e, &copy),
        "a letter inside the word only reads Đoán dấu"
    );
    copy.process_key_event(' ' as u32, 0);
    assert!(!shared(&e, &copy), "a word end writes to the copy's own");
}

#[test]
fn a_fix_held_back_for_lacking_only_a_tone_offers_no_undo() {
    let dictionary = real_dictionary();
    let mut e = engine_on(&dictionary);
    e.set_adding_marks(false);
    e.set_fixing(Some(2.0));
    e.set_whole_run(true);
    let mut field = Vec::new();
    type_into(&mut e, &mut field, &[("vuaw", ' '), ("roi", ' ')]);
    assert_eq!(field, ["vưa", "roi"]);
    assert_eq!(e.earlier_fix_shown(), None);
}
