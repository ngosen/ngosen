// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use std::collections::HashMap;

use super::*;
use crate::engine::bian::layout::BianLayout;
use crate::engine::bian::shortcuts::BianLevel;
use crate::engine::{KEY_RETURN, WordList};

fn engine() -> BambooEngine {
    BambooEngine::new_bian(Arc::default(), Arc::default())
}

/// The field after `keys`, with `<` for Backspace and `^` for the next word in Telex. Backspace
/// right after a word opens it again, as a front end that knows the field's text does.
fn typed(engine: &mut BambooEngine, keys: &str) -> String {
    let mut text = String::new();
    for c in keys.chars() {
        if c == '^' {
            engine.type_telex_word();
            text.push_str(&engine.pull_commit());
            continue;
        }
        if c == '<' && engine.preedit_text.is_empty() {
            let last = engine.bian_last_ended().unwrap_or_default();
            assert!(text.ends_with(&last), "{text:?} should end with {last:?}");
            engine.reopen_committed(&last);
            if engine.preedit_text == last {
                text.truncate(text.len() - last.len());
            }
        }
        let key = match c {
            '<' => KEY_BACKSPACE,
            '\n' => KEY_RETURN,
            c => c as u32,
        };
        let before = engine.preedit_text.clone();
        let used = engine.process_key_event(key, 0);
        let commit = engine.pull_commit();
        text.push_str(&commit);
        if let Some((old, new)) = engine.pull_field_change() {
            assert!(text.ends_with(&old), "{text:?} should end with {old:?}");
            text.truncate(text.len() - old.len());
            text.push_str(&new);
        }
        if !commit.is_empty() {
            engine.end_word();
        } else if !used && c != '<' {
            assert_eq!(before, "", "{keys:?} lost its word");
        }
        match c {
            '<' if !used => drop(text.pop()),
            '<' => {}
            c if !used => text.push(c),
            _ => {}
        }
    }
    text + &engine.preedit_text
}

fn at(level: BianLevel) -> BambooEngine {
    let mut engine = engine();
    engine.bian_level = level;
    engine
}

fn check(cases: &[(&str, &str)]) {
    check_at(BianLevel::Full, cases);
}

fn check_at(level: BianLevel, cases: &[(&str, &str)]) {
    for (keys, want) in cases {
        assert_eq!(typed(&mut at(level), keys), *want, "{keys:?}");
    }
}

fn short_reach(level: BianLevel) -> BambooEngine {
    let mut engine = at(level);
    engine.bian_layout = BianLayout::ShortReach;
    engine
}

#[test]
fn short_reach_moves_four_vowel_keys() {
    for (keys, want) in [
        ("kkg ", "không "),
        ("lgns", "lớn "),
        ("klr", "khỏe "),
        ("KKG ", "KHÔNG "),
        // A code without the tone key it lacks.
        ("mkt ", "một "),
        ("hkm ykm", "hôm ôm"),
        // Only the vowel key moves.
        ("lak ", "lak "),
        ("vagf", "vàng "),
        // Backspace opens the word again and shows its vowels.
        ("lgns<<<", "lơ"),
    ] {
        assert_eq!(
            typed(&mut short_reach(BianLevel::Full), keys),
            want,
            "{keys:?}"
        );
    }
    let mut combined = short_reach(BianLevel::CombinedKeys);
    assert_eq!(typed(&mut combined, "kkd "), "không ");
}

#[test]
fn short_reach_has_its_own_english() {
    let word = |layout, keys| {
        let mut engine = at(BianLevel::Full);
        engine.bian_layout = layout;
        typed(&mut engine, keys)
    };
    for keys in ["test ", "docs ", "github ", "ok "] {
        assert_eq!(word(BianLayout::ShortReach, keys), keys, "{keys:?}");
    }
}

#[test]
fn short_reach_hints_its_own_keys() {
    let mut engine = short_reach(BianLevel::Full);
    typed(&mut engine, "k");
    let hints = engine.bian_hints().unwrap();
    let key_of = |sound| hints.next.iter().find(|next| next.sound == sound).unwrap();
    assert_eq!(
        (key_of("ô").key, key_of("ô").example.as_str()),
        ('k', "không")
    );
    typed(&mut engine, "k");
    let hints = engine.bian_hints().unwrap();
    assert_eq!(hints.shown, "khô");
    assert!(hints.next.iter().any(|next| next.key == 'g'));
}

#[test]
fn one_key_types_a_common_word() {
    check(&[("k ", "k "), ("cs", "cs"), ("y  ", "y  "), ("kkw", "kkw")]);
    check_at(
        BianLevel::Shortcuts,
        &[
            ("k ", "không "),
            ("e ", "ngay "),
            ("t ", "tôi "),
            ("tr", "tưởng "),
            ("K ", "Không "),
            ("k,", "không,"),
            ("k ,", "không,"),
            ("cs", "có "),
            ("csk ", "có không "),
            ("j ", "gì "),
            ("k5 ", "k5 "),
            ("as ", "chắc "),
            ("ask ", "chắc không "),
            ("free ", "free "),
            ("kkw ", "kkw "),
        ],
    );
}

#[test]
fn a_second_space_gives_another_word() {
    check_at(
        BianLevel::Shortcuts,
        &[
            ("y  ", "anh "),
            ("Y  ", "Anh "),
            ("y  ,", "anh,"),
            ("y   ", "anh  "),
            ("j  ", "giúp "),
            ("csy  l ", "có anh lên "),
            ("kkg  ", "không  "),
            ("cs  ", "có  "),
        ],
    );
}

#[test]
fn a_third_key_types_the_final_and_the_tone() {
    check_at(
        BianLevel::CombinedKeys,
        &[
            ("kkw", "khống "),
            ("kkd", "không "),
            ("kkd ,", "không,"),
            ("Kkd.", "Không."),
            ("KKD ", "KHÔNG "),
            ("ban ", "ban "),
            ("vvtj", "việt "),
        ],
    );
}

#[test]
fn a_shorter_word_opens_again_as_its_full_code() {
    check_at(
        BianLevel::CombinedKeys,
        &[
            ("k <<", "kh"),
            ("k <<kg ", "không "),
            ("cs<<", "c"),
            ("y  <<k", "ô"),
            ("kkd<<", "khô"),
            ("kkw<<", "không"),
            ("kkw<<r", "khổng "),
            ("KKW<<", "KHÔNG"),
            ("KKW<<R", "KHỔNG "),
        ],
    );
}

#[test]
fn tells_a_shorter_way_right_after_the_word() {
    let way = |level: BianLevel, keys: &str| {
        let mut engine = at(level);
        typed(&mut engine, keys);
        engine.bian_shorter_way().map(|way| (way.word, way.keys))
    };
    let some = |word: &str, keys: &str| Some((word.to_owned(), keys.to_owned()));
    assert_eq!(way(BianLevel::Full, "kkg "), None);
    assert_eq!(way(BianLevel::Shortcuts, "kkg "), some("không", "k "));
    assert_eq!(way(BianLevel::Shortcuts, "Kkg "), some("Không", "k "));
    assert_eq!(way(BianLevel::Shortcuts, "KKG "), None);
    assert_eq!(way(BianLevel::Shortcuts, "yah "), some("anh", "y  "));
    assert_eq!(way(BianLevel::Shortcuts, "kkg n"), None);
    assert_eq!(way(BianLevel::Shortcuts, "k "), None);
    assert_eq!(way(BianLevel::Shortcuts, "vvtj"), None);
    assert_eq!(way(BianLevel::CombinedKeys, "kkgs"), some("khống", "kkw"));
}

#[test]
fn every_shortcut_types_its_word() {
    for line in include_str!("../bian/shortcuts.tsv").lines() {
        let (code, word) = line.split_once('\t').expect("a code and a word");
        let keys = code.replace('_', " ");
        let text = typed(&mut at(BianLevel::Shortcuts), &keys);
        assert_eq!(text.trim_end(), word, "{code}");
    }
}

#[test]
fn types_words_with_the_space_after_a_tone_added() {
    check(&[
        ("vvt", "viêt"),
        ("vvtj", "việt "),
        ("vvtj ", "việt "),
        ("vvtjkkg ", "việt không "),
        ("Vvtj Nam ", "Việt Nam "),
        ("vvtj5 ", "việt 5 "),
        ("vvtj\n", "việt \n"),
        ("j\n", "gì\n"),
        ("5 ", "5 "),
        ("github ", "github "),
        ("vvt ", "vvt "),
    ]);
}

#[test]
fn a_mark_takes_the_place_of_the_space() {
    check(&[
        ("vvtj,", "việt,"),
        ("vvtj.", "việt."),
        ("vvtj!", "việt!"),
        ("vvtj(", "việt ("),
        ("vvtj ,", "việt,"),
        ("kkg , vvtj", "không, việt "),
        ("kkg . ", "không. "),
        ("kkg !", "không !"),
        ("kkg  .", "không  ."),
        ("git add .", "git add ."),
    ]);
}

#[test]
fn backspace_takes_one_key() {
    check(&[
        ("kkg<", "khô"),
        ("kkg<<<", ""),
        ("kkg<<<<", ""),
        ("vvtjn<", "việt "),
        ("vvtjn<<", "việt"),
        ("vvtj<", "việt"),
    ]);
}

#[test]
fn backspace_opens_the_last_word_again() {
    check(&[
        ("vvtj<<", "viêt"),
        ("vvtj<<s", "viết "),
        ("vvtj<<<", "via"),
        ("vvtj <<s", "viết "),
        ("nam <<", "na"),
        ("nam <<i ", "nai "),
        ("Vvtj<<S", "Viết "),
        ("mkt <<s", "mốt "),
        ("j <<", "gi"),
        ("vvtjkkg <<", "việt khô"),
        ("vvtj<l", "việtl"),
        ("vvtj<,", "việt,"),
    ]);
}

#[test]
fn a_word_opened_again_keeps_its_tone_until_a_key_changes_it() {
    let reopened = |keys: &str| {
        let mut engine = engine();
        typed(&mut engine, "vvtj<");
        engine.reopen_committed("việt");
        assert_eq!(engine.preedit_text, "việt");
        typed(&mut engine, keys)
    };
    assert_eq!(reopened("s"), "viết ");
    assert_eq!(reopened("l"), "việtl");
    assert_eq!(reopened(" "), "việt ");
    assert_eq!(reopened(","), "việt,");
    assert_eq!(reopened("5"), "việt5");
}

#[test]
fn only_the_last_word_opens_again() {
    let mut engine = engine();
    typed(&mut engine, "vvtj<");
    engine.reopen_committed("nam");
    assert_eq!(engine.preedit_text, "");
    typed(&mut engine, "vvtj");
    engine.reopen_committed("việt");
    assert_eq!(engine.preedit_text, "", "the Space is still there");
}

#[test]
fn puts_back_english() {
    check(&[
        ("tes", "té "),
        ("test", "té t"),
        ("test ", "test "),
        ("Test.", "Test."),
        ("test<<<", "te"),
        ("docs ", "docs "),
        ("this ", "this "),
        ("this, ", "this, "),
        ("this (", "this ("),
        ("abstract\n", "abstract\n"),
        ("tes ", "té "),
        ("vvtjtest ", "việt test "),
        ("vvtjthis.", "việt this."),
    ]);
}

#[test]
fn keeps_the_words_of_the_shared_list() {
    let with_lists = |own: &str| {
        let list =
            |words: &str| Arc::new(words.split(' ').map(str::to_owned).collect::<WordList>());
        let mut engine = engine();
        engine.english_words = list("dashboard chef toan eats");
        engine.own_words = if own.is_empty() {
            Arc::default()
        } else {
            list(own)
        };
        engine
    };
    let cases = [
        ("dashboard ", "dashboard "),
        ("Dashboard, ", "Dashboard, "),
        ("vvtjdashboard ", "việt dashboard "),
        ("ver ", "vẻ "),
        // Listed too, but far rarer than the Vietnamese.
        ("eats ", "ngát "),
    ];
    for (keys, want) in cases {
        assert_eq!(typed(&mut with_lists(""), keys), want, "{keys:?}");
    }
    assert_eq!(typed(&mut engine(), "dashboard "), "đá hboard ");
    assert_eq!(typed(&mut with_lists("ver"), "ver "), "ver ");
    // Part of a phrase of theirs, not an English word.
    assert_eq!(typed(&mut with_lists("do đó"), "do "), "đo ");
    assert_eq!(typed(&mut with_lists("do"), "do "), "đo ");
}

#[test]
fn the_more_common_word_wins() {
    check(&[
        ("ios ", "ios "),
        ("iOS ", "iOS "),
        ("rom ", "rom "),
        ("sex ", "sẽ "),
        ("yah ", "anh "),
        ("aws ", "chứ "),
        ("dns ", "đứa "),
    ]);
    // A full code still types its word where a shortcut is shorter.
    check_at(
        BianLevel::Shortcuts,
        &[
            ("ts ", "tới "),
            ("js ", "giá "),
            ("cry ", "của em "),
            ("sex ", "sẽ "),
        ],
    );
}

#[test]
fn capitals_tell_english_apart() {
    let cases = [
        ("TV ", "TV "),
        ("TP ", "TP "),
        ("FPT, ", "FPT, "),
        ("vvtjTV ", "việt TV "),
        // In a heading the keys are more likely Vietnamese.
        ("EOS ", "EOS "),
        ("CANON EOS ", "CANON NGÓ "),
        ("CANON, EOS ", "CANON, EOS "),
        ("fan ", "fan "),
        ("Fan ", "Phan "),
        ("Jun ", "Jun "),
        ("jun ", "giun "),
        ("xOs ", "xOs "),
        ("HafNoij ", "Hà Nọi "),
        ("vvtJNam ", "việt Nam "),
        ("vvTJNam ", "việt Nam "),
        ("FAn ", "Phan "),
        ("MUA MB ", "MUA MUA "),
        ("VVTJ ", "VIỆT "),
    ];
    check(&cases);
}

#[test]
fn an_english_word_before_tips_the_scale() {
    check(&[
        ("new ver ", "new ver "),
        ("ios ver ", "ios ver "),
        ("github Ver ", "github Ver "),
        ("game on ", "game on "),
        ("co ver ", "co vẻ "),
        ("ver ", "vẻ "),
        ("new, ver ", "new, vẻ "),
        ("new  ver ", "new  ver "),
        ("new vvtjver ", "new việt vẻ "),
        ("new vet<r ", "new ver "),
    ]);
}

#[test]
fn erasing_back_finds_the_words_before() {
    let cases = [
        ("vvtj kkg nam <<<<<<g ", "việt không "),
        ("mixed nam <<<<<<r ", "mixer "),
        ("vvtjnam <<<<<<s ", "viết "),
        ("vvtq <<j", "việt "),
        // The word before still counts for the next one.
        ("new nam <<<<ver ", "new ver "),
        ("CANON < EOS ", "CANON NGÓ "),
        ("CANON  EOS ", "CANON  NGÓ "),
        ("CANON !<EOS ", "CANON NGÓ "),
        ("CANON EOS <<S ", "CANON NGÓ "),
        // An English word erased halfway and typed on.
        ("dashb<<<hboard ", "dashboard "),
        ("dashb<<<<shboard ", "dashboard "),
        ("vvtj dashboard <<<<<oard ", "việt dashboard "),
        ("dashboard nam <<<<<<<<ard ", "dashboard "),
        // Too little is left to tell, so the keys decide anew.
        ("test <<<<<vvtj", "việt "),
        ("test <<<<gnj ", "tợn "),
    ];
    let mut wrong = Vec::new();
    for (keys, want) in cases {
        let mut engine = engine();
        engine.english_words = Arc::new(["dashboard".to_owned()].into_iter().collect());
        let shown = typed(&mut engine, keys);
        if shown != want {
            wrong.push((keys, shown, want));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    check_at(BianLevel::Shortcuts, &[("12k <<k ", "12k ")]);
}

#[test]
fn a_word_in_no_list_stays_as_typed() {
    let cases = [
        ("kurosaki ", "kurosaki "),
        ("nam kurosaki.", "nam kurosaki."),
        ("Moka ", "Moka "),
        ("vvtj kurosaki nam ", "việt kurosaki nam "),
        ("vvtjkurosaki ", "việt kurosaki "),
        // What is left of it is read afresh.
        ("kurosaki <<<<<<<<<vvtj", "việt "),
        // Vietnamese words typed one right after the other.
        ("cosvvtj", "có việt "),
        ("nam hocj ", "nam học "),
        ("kkk ", "kkk "),
    ];
    for (keys, want) in cases {
        assert_eq!(typed(&mut engine(), keys), want, "{keys:?}");
    }
}

#[test]
fn vietnamese_shortened_for_chat_gives_way_to_the_word_of_its_keys() {
    let cases = [
        ("ko ", "kho "),
        ("Ko ", "Kho "),
        ("vvtj ko.", "việt kho."),
        ("hoc ", "học "),
        ("cac ", "các "),
        ("ok ", "ok "),
        ("kkk ", "kkk "),
        ("ddk ", "đk "),
    ];
    for level in [
        BianLevel::Full,
        BianLevel::Shortcuts,
        BianLevel::CombinedKeys,
    ] {
        for (keys, want) in cases {
            let mut engine = engine();
            engine.bian_level = level;
            assert_eq!(typed(&mut engine, keys), want, "{level:?} {keys:?}");
        }
    }
}

#[test]
fn a_word_shown_early_goes_on_after_a_long_run() {
    for words in 28..36 {
        let mut engine = engine();
        engine.bian_level = BianLevel::CombinedKeys;
        engine.english_words =
            Arc::new(["aisle", "aisles"].map(str::to_owned).into_iter().collect());
        let want = "việt ".repeat(words) + "aisles ";
        assert_eq!(
            typed(&mut engine, &("vvtj".repeat(words) + "aisles ")),
            want
        );
    }
}

#[test]
fn an_english_word_shows_before_the_key_that_ends_it() {
    let cases = [
        ("mixed", "mixed"),
        ("vvtj mixed", "việt mixed"),
        ("vvtjmixed", "việt mixed"),
        ("mixed ", "mixed "),
        ("mixed, nam ", "mixed, nam "),
        ("mixed<", "mixe"),
        ("mixed<r ", "mixer "),
        ("mixed<<<<<vvtj", "việt "),
        ("mixed <<<<<<vvtj", "việt "),
        ("mixed nam ", "mixed nam "),
        // No list has it here, so the keys are Vietnamese after all.
        ("abstracts ", "chúa tracts "),
    ];
    for (keys, want) in cases {
        assert_eq!(typed(&mut engine(), keys), want, "{keys:?}");
    }
}

#[test]
fn letters_go_on_with_a_word_cut_short() {
    let erased = |keys: &str, erased: usize, more: &str| {
        let mut engine = engine();
        engine.english_words = Arc::new(["dashboard".to_owned()].into_iter().collect());
        let mut text = typed(&mut engine, keys);
        // A held Backspace takes characters off the field without opening the word.
        for _ in 0..erased {
            let used = engine.process_key_event(KEY_BACKSPACE, 0);
            assert!(!used || text.ends_with(' '), "{keys:?}");
            text.pop();
        }
        if let Some(word) = engine.bian_cut_word() {
            assert!(text.ends_with(&word), "{text:?} should end with {word:?}");
            text.truncate(text.len() - word.len());
            engine.reopen_committed(&word);
        }
        text + &typed(&mut engine, more)
    };
    assert_eq!(erased("vvtj nam ", 6, "tj "), "việt ");
    assert_eq!(erased("vvtj nam ", 8, "vtj "), "việt ");
    assert_eq!(erased("vvtj dashboard nam ", 9, "oard "), "việt dashboard ");
    assert_eq!(erased("nam ddk ", 2, "t "), "nam đt ");
    assert_eq!(erased("nam sddt ", 2, "k "), "nam sđk ");
    assert_eq!(erased("vvtj dashboard ", 9, "gif "), "việt đời ");
}

#[test]
fn a_cut_word_opens_in_any_charset_or_not_at_all() {
    for (charset, want) in [("Unicode", Some("việ")), ("VNI Windows", None)] {
        let mut engine = engine();
        engine.output_charset = charset.into();
        for c in "vvtj n".chars() {
            engine.process_key_event(c as u32, 0);
        }
        for _ in 0..3 {
            engine.process_key_event(KEY_BACKSPACE, 0);
        }
        assert_eq!(engine.bian_cut_word().as_deref(), want, "{charset}");
    }
}

#[test]
fn the_text_before_the_cursor_counts() {
    let after = |text: &str, keys: &str| {
        let mut engine = engine();
        engine.english_words = Arc::new(["dashboard".to_owned()].into_iter().collect());
        engine.note_text_before(text);
        typed(&mut engine, keys)
    };
    assert_eq!(after("một new ", "ver "), "ver ");
    assert_eq!(after("một nam ", "ver "), "vẻ ");
    assert_eq!(after("một ", "ver "), "vẻ ");
    assert_eq!(after("cái dashb", "vvtj "), "việt ");
    assert_eq!(after("cái dash", "board "), "board ");
    assert_eq!(after("cái dashbo", "ard "), "ard ");
    // A late report may tell of another place, so its text never goes into a change.
    let mut engine = at(BianLevel::Phrases);
    engine.note_text_before("io");
    assert_eq!(typed(&mut engine, "n;"), "n;");
}

#[test]
fn an_english_word_gets_no_space_of_its_own() {
    check(&[
        ("docs-site ", "docs-site "),
        ("fix(ios) ", "fix(ios) "),
        ("test/docs ", "test/docs "),
        ("vvtj(kkg) ", "việt (không) "),
    ]);
}

#[test]
fn a_unit_after_a_number_stays_as_typed() {
    check_at(
        BianLevel::Shortcuts,
        &[
            ("200k ", "200k "),
            ("100ml, ", "100ml, "),
            ("100ml ver ", "100ml vẻ "),
            ("5 k ", "5 không "),
            ("vvtj5tb ", "việt 5tb "),
            ("mp3 ", "mp3 "),
            ("2nd<k ", "2nk "),
            ("12<k ", "1k "),
            ("12k<o ", "12o "),
            ("12ml vvtj", "12ml việt "),
            ("1<k ", "không "),
            ("5y  ", "5y  "),
            ("5< k ", " không "),
        ],
    );
}

#[test]
fn an_english_word_opens_again_as_typed() {
    let cases = [
        ("mixed <<r ", "mixer "),
        ("mixed <<<<<", "m"),
        ("mixed <<<<<<nam ", "nam "),
        ("ios <<n ", "ion "),
        ("ios <s ", "ioss "),
        ("ios <5 ", "ios5 "),
        ("virus <<s vvtj", "virus việt "),
        ("cos virus <<<s ", "có virs "),
        ("test .", "test ."),
        ("test ,", "test ,"),
        ("test  ", "test  "),
    ];
    check(&cases);
    check_at(BianLevel::Phrases, &cases);
    let mut engine = engine();
    typed(&mut engine, "ios <<");
    assert_eq!(engine.bian_hints(), None);
}

#[test]
fn tells_the_vietnamese_an_english_word_stands_for() {
    let kept = |keys: &str| {
        let mut engine = engine();
        typed(&mut engine, keys);
        engine.bian_kept_english()
    };
    let pair = |english: &str, vietnamese: &str| Some((english.into(), vietnamese.into()));
    assert_eq!(kept("ios "), pair("ios ", "nhó "));
    assert_eq!(kept("Ios,"), pair("Ios,", "Nhó,"));
    assert_eq!(kept("vvtjtest "), pair("test ", "té t "));
    assert_eq!(kept("ok "), pair("ok ", "thô "));
    assert_eq!(kept("ios n"), None);
    assert_eq!(kept("ios <"), None);
    assert_eq!(kept("github "), None);
    assert_eq!(kept("vvtj "), None);
}

#[test]
fn adds_the_tone_a_code_lacks() {
    check(&[
        ("mkt ", "một "),
        ("Mkt,", "Một,"),
        ("MKT ", "MKT "),
        ("vn ", "vn "),
    ]);
    let mut engine = engine();
    engine.bian_adds_missing_tone = false;
    assert_eq!(typed(&mut engine, "mkt "), "mkt ");
}

#[test]
fn a_doubled_d_starts_an_abbreviation() {
    let cases = [
        ("ddk ", "đk "),
        ("vvtj ddk, ddt.", "việt đk, đt."),
        ("Ddk DDK ", "Đk ĐK "),
        ("sddt ddky ddc ", "sđt đky đc "),
        ("ddk <<t ", "đt "),
        ("ddk<", "đê"),
        // Words of BiAn, and keys that may be English or a command.
        ("ddm dds", "đêm đế "),
        ("hdd add ddos daddy ", "hdd add ddos daddy "),
    ];
    check(&cases);
    check_at(BianLevel::CombinedKeys, &cases);
}

#[test]
fn types_one_word_in_telex() {
    check(&[
        ("^dduwowcj kkg ", "được không "),
        ("vvtj^Ddoongf kkg ", "việt Đồng không "),
    ]);
}

#[test]
fn a_shortcut_or_a_lost_focus_leaves_the_word_as_shown() {
    let mut engine = engine();
    typed(&mut engine, "vvt");
    let control = 1 << 2;
    assert!(!engine.process_key_event('c' as u32, control));
    assert_eq!(engine.pull_commit(), "viêt");
    assert_eq!(engine.preedit_text, "");
    typed(&mut engine, "vvt");
    engine.commit_preedit();
    assert_eq!(engine.pull_commit(), "viêt");
}

#[test]
fn tells_the_keys_of_words_run_together() {
    let words = |keys: &str| {
        let mut engine = engine();
        typed(&mut engine, keys);
        engine.bian_words().into_iter().next()
    };
    let pair = |keys: &str, text: &str| Some((keys.to_owned(), text.to_owned()));
    assert_eq!(words("tes"), pair("tes", "té "));
    assert_eq!(words("test"), pair("test", "té t"));
    assert_eq!(words("tes "), None);
    assert_eq!(words("tes<"), None);
    assert_eq!(words(""), None);
}

#[test]
fn gives_back_only_the_last_word() {
    let words = |keys: &str| {
        let mut engine = engine();
        typed(&mut engine, keys);
        let words = engine.bian_words().into_iter();
        words
            .map(|(keys, _)| keys.trim_start().to_owned())
            .collect::<Vec<_>>()
    };
    // Listed, a name, in no list, alone, and Vietnamese after all.
    for (keys, first) in [
        ("cosmiftest", "test"),
        ("cosmifUesugi", "Uesugi"),
        ("cosmiftokugawa", "tokugawa"),
        ("uesugi", "uesugi"),
        ("cosvvtj", "vvtj"),
    ] {
        assert_eq!(words(keys)[0], first, "{keys}");
    }
    // Any other start is there for the next tap.
    let mut starts = words("cosmifuesugi");
    starts.sort_by_key(String::len);
    assert_eq!(starts, ["ugi", "uesugi", "mifuesugi", "cosmifuesugi"]);
}

#[test]
fn hints_at_the_keys_that_lead_to_words() {
    let hints = |keys: &str| {
        let mut engine = engine();
        typed(&mut engine, keys);
        engine.bian_hints().expect("BiAn has the word")
    };
    let next = |keys: &str| -> Vec<String> {
        let next = hints(keys).next;
        next.iter()
            .map(|n| format!("{} {} {}", n.key, n.sound, n.example))
            .collect()
    };
    let ends = |keys: &str| -> Vec<String> {
        let ends = hints(keys).ends;
        ends.iter()
            .map(|e| format!("{} {}", e.key, e.word))
            .collect()
    };
    assert!(next("").iter().any(|key| key.starts_with("o th ")));
    assert!(next("v").contains(&"v iê việc".to_owned()));
    assert!(next("kk").contains(&"g ng không".to_owned()));
    assert_eq!(ends("kk"), ["  khô", "s khố", "r khổ", "j khộ"]);
    assert_eq!(ends("Vvt"), ["s Viết", "j Việt"]);
    assert_eq!(hints("Vvt").shown, "Viêt");
    let none = hints("vvq");
    assert!(none.next.is_empty() && none.ends.is_empty());
}

struct EnglishFiles {
    layout: BianLayout,
    full: &'static str,
    shortcuts: &'static str,
    combined_keys: &'static str,
    vietnamese_first: &'static str,
}

macro_rules! english_files {
    ($layout:expr, $directory:literal) => {
        EnglishFiles {
            layout: $layout,
            full: include_str!(concat!($directory, "english.txt")),
            shortcuts: include_str!(concat!($directory, "english-shortcuts.txt")),
            combined_keys: include_str!(concat!($directory, "english-combined-keys.txt")),
            vietnamese_first: include_str!(concat!($directory, "vietnamese-first.tsv")),
        }
    };
}

#[test]
fn every_english_word_of_the_tables_stays() {
    let files = english_files!(BianLayout::ShortReach, "../bian/short-reach/");
    english_words_stay(&files);
}

#[test]
fn every_english_word_of_the_standard_tables_stays() {
    english_words_stay(&english_files!(BianLayout::Standard, "../bian/"));
}

fn english_words_stay(files: &EnglishFiles) {
    let at = |level| {
        let mut engine = at(level);
        engine.bian_layout = files.layout;
        engine
    };
    let engine = || at(BianLevel::Full);
    let higher = [
        (BianLevel::Shortcuts, files.shortcuts),
        (BianLevel::CombinedKeys, files.combined_keys),
    ];
    let first = files.vietnamese_first;
    let first: HashMap<&str, &str> = first.lines().filter_map(|l| l.split_once('\t')).collect();
    // The Vietnamese its keys type comes first at that level.
    let beaten = |word: &str, level: &str| first.get(word).is_some_and(|from| *from <= level);
    for (level, words) in higher {
        let at_level = if level == BianLevel::Shortcuts {
            "2"
        } else {
            "3"
        };
        for word in words.lines().filter(|word| !beaten(word, at_level)) {
            assert_eq!(
                typed(&mut at(level), &format!("{word} ")),
                format!("{word} ")
            );
        }
    }
    let english: Vec<&str> = files.full.lines().collect();
    let english: Vec<&str> = (english.into_iter())
        .filter(|word| !beaten(word, "1"))
        .collect();
    for word in &english {
        assert_eq!(
            typed(&mut engine(), &format!("{word} ")),
            format!("{word} ")
        );
    }
    for code in include_str!("../bian/missing-tones.txt").lines() {
        // The list has the codes of the standard layout.
        let code = files.layout.standard(code);
        if english.contains(&&code[..code.len() - 1]) {
            continue;
        }
        let with_tone = typed(&mut engine(), &code);
        let without = typed(&mut engine(), &format!("{} ", &code[..code.len() - 1]));
        assert_eq!(without, with_tone, "{code}");
    }
}

#[test]
fn every_line_of_the_next_keys_is_a_hint() {
    for line in include_str!("../bian/next-keys.tsv").lines() {
        let (keys, items) = line.split_once('\t').expect("keys and what follows them");
        let mut engine = engine();
        // The list has the keys of the standard layout.
        typed(&mut engine, &BianLayout::default().standard(keys));
        let next = engine.bian_hints().expect("BiAn has the word").next;
        assert_eq!(next.len(), items.split(' ').count(), "{keys:?}");
    }
}

/// `typed` checks that each change finds its text and that no word is lost.
#[test]
fn any_keys_leave_the_field_and_the_engine_in_step() {
    const KEYS: &[u8] = b"vvtjklgsfrxjaeiounmtdw,. ;;<<5(\nTES";
    let mut seed: u32 = 1;
    let levels = [
        BianLevel::Full,
        BianLevel::Shortcuts,
        BianLevel::CombinedKeys,
        BianLevel::Phrases,
    ];
    for level in levels.into_iter().cycle().take(6000) {
        let keys: String = (0..14)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                KEYS[(seed >> 16) as usize % KEYS.len()] as char
            })
            .collect();
        let mut engine = at(level);
        typed(&mut engine, &keys);
        assert!(engine.preedit_text.trim_start().chars().all(|c| c != ' '));
        // A line further on, nothing of these keys is left.
        engine.process_key_event(KEY_RETURN, 0);
        engine.pull_commit();
        engine.pull_field_change();
        assert_eq!(
            typed(&mut engine, "vvtj kkg."),
            "việt không.",
            "after {keys:?}"
        );
    }
}

#[test]
fn a_phrase_takes_the_place_of_its_words() {
    check_at(
        BianLevel::CombinedKeys,
        &[("dj;", "được;"), ("on;", "thưa;")],
    );
    check_at(
        BianLevel::Phrases,
        &[
            ("on;", "thế nào "),
            ("On;", "Thế nào "),
            ("on;,", "thế nào,"),
            ("on; l ", "thế nào lên "),
            ("dj", "được "),
            ("dj;", "đơn giản "),
            ("vvtjdj;", "việt đơn giản "),
            ("vvtjon;", "việt thế nào "),
            ("vvtj on;", "việt thế nào "),
            ("kkg;", "không;"),
            ("vvtj;", "việt;"),
            ("dj ;", "được ;"),
            ("; ", "; "),
            ("dj;;", "đơn giản;"),
            ("dj;<<", "dj"),
        ],
    );
}

#[test]
fn a_phrase_swaps_back_to_its_keys() {
    let mut engine = at(BianLevel::Phrases);
    typed(&mut engine, "ls;");
    let words = engine.bian_words();
    let words = words.first().expect("the phrase just typed");
    assert_eq!(words, &("ls;".to_owned(), "làm sao ".to_owned()));
}

#[test]
fn every_phrase_is_typed_and_hinted() {
    for line in include_str!("../bian/phrases.tsv").lines() {
        let (code, phrase) = line.split_once('\t').expect("a code and a phrase");
        let text = typed(&mut at(BianLevel::Phrases), &format!("{code};"));
        assert_eq!(text, format!("{phrase} "), "{code}");
    }
    let mut engine = at(BianLevel::Phrases);
    typed(&mut engine, "o");
    let phrases = engine.bian_hints().expect("BiAn has the word").phrases;
    assert!(
        phrases
            .iter()
            .any(|hint| hint.keys == "on;" && hint.phrase == "thế nào")
    );
}

/// Backspace back to where `keys` left off must leave nothing behind, whatever was typed since.
fn typed_with_slip(right: &str, slip: &str, rest: &str) -> Option<String> {
    let mut engine = engine();
    engine.english_words = Arc::new(["dashboard".to_owned()].into_iter().collect());
    let mut text = typed(&mut engine, right);
    let want = text.clone();
    let mut go = |engine: &mut BambooEngine, keys: &str| {
        for c in keys.chars() {
            let open = engine.preedit_text.len();
            let mut field = std::mem::take(&mut text);
            field.truncate(field.len() - open);
            if c == '<' && open == 0 {
                let last = engine.bian_last_ended().unwrap_or_default();
                engine.reopen_committed(&last);
                if !last.is_empty() {
                    field.truncate(field.len() - last.len());
                }
            }
            let used = engine.process_key_event(if c == '<' { KEY_BACKSPACE } else { c as u32 }, 0);
            field.push_str(&engine.pull_commit());
            if let Some((old, new)) = engine.pull_field_change() {
                assert!(field.ends_with(&old), "{field:?} should end with {old:?}");
                field.truncate(field.len() - old.len());
                field.push_str(&new);
            }
            match c {
                '<' if !used => drop(field.pop()),
                c if !used => field.push(c),
                _ => {}
            }
            text = field + &engine.preedit_text;
        }
        text.clone()
    };
    let mut shown = go(&mut engine, slip);
    for _ in 0..80 {
        if shown == want {
            return Some(go(&mut engine, rest));
        }
        shown = go(&mut engine, "<");
    }
    None
}

#[test]
fn typing_on_after_erasing_a_slip_is_as_without_it() {
    let words =
        "vvtj nam kkg dashboard test docs oks tki mixed ios new ver abstract 12k hcj CANON EOS";
    let words: Vec<&str> = words.split(' ').collect();
    let pick = |seed: usize, n: usize| {
        let words = (0..n).map(|i| words[(seed / 7usize.pow(i as u32) + i * 5) % words.len()]);
        words.collect::<Vec<_>>().join(" ") + " "
    };
    let (mut tried, mut never, mut wrong) = (0, 0, Vec::new());
    for seed in 0..6000 {
        let line = pick(seed, 4);
        let at = 1 + seed * 13 % (line.len() - 1);
        let slip = pick(seed * 31 + 3, 1 + seed % 3);
        let slip = &slip[..slip.len() - seed % 4 % slip.len()];
        let (right, rest) = line.split_at(at);
        let want = typed_with_slip(&line, "", "");
        tried += 1;
        match typed_with_slip(right, slip, rest) {
            None => never += 1,
            shown if shown != want => wrong.push((
                right.to_owned(),
                slip.to_owned(),
                rest.to_owned(),
                shown,
                want,
            )),
            _ => {}
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
    assert!(never * 20 < tried, "{never} of {tried} never got back");
}
