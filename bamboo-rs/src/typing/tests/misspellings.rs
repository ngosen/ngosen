// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::fixing::telex_keys;
use super::short_typing::vni_keys;
use super::store::{TempDir, open, type_key};
use super::*;
use crate::text::without_tone_position;

const MISSPELLINGS: &str = include_str!("../../../../data/misspellings.tsv");

fn pairs() -> impl Iterator<Item = (&'static str, &'static str)> {
    MISSPELLINGS.lines().map(|line| {
        let mut fields = line.split('\t');
        (fields.next().unwrap(), fields.next().unwrap())
    })
}

fn with(settings: Settings, lists: &Lists) -> Typing {
    let mut t = Typing::new(&settings, lists);
    t.set_fixing_misspellings(true);
    t
}

fn fixing() -> Typing {
    with(Settings::default(), &Lists::new(ENGLISH, KEEP))
}

/// Types `keys` into `field` where every key ending a word may replace it.
fn type_into(t: &mut Typing, field: &mut String, keys: &str) {
    for c in keys.chars() {
        if c == '⌫'
            && let Some(shown) = t.take_back_word()
        {
            assert!(
                field.ends_with(&shown),
                "{field:?} does not end with {shown:?}"
            );
            field.truncate(field.len() - shown.len());
            continue;
        }
        t.set_drop_kept_tail(true);
        type_key(t, field, key_of(c));
    }
}

fn field(t: &mut Typing, keys: &str) -> String {
    let mut field = String::new();
    type_into(t, &mut field, keys);
    field + t.preedit()
}

#[test]
fn a_misspelt_word_becomes_the_one_meant() {
    for (keys, text) in [
        ("choor ", "chỗ "),
        ("choor, ", "chỗ, "),
        ("choor. ", "chỗ. "),
        ("choor⏎", "chỗ"),
        ("cuax ", "của "),
        ("nguyeern vawn ", "nguyễn văn "),
        ("mootj choor suwax ", "một chỗ sữa "),
    ] {
        assert_eq!(field(&mut fixing(), keys), text, "{keys}");
    }
}

#[test]
fn every_misspelling_is_fixed_in_either_tone_place() {
    let lists = Lists::new(ENGLISH, KEEP);
    for modern_tone_place in [false, true] {
        let settings = Settings {
            input_method: "VNI".to_string(),
            modern_tone_place,
            ..Settings::default()
        };
        let place = |text: &str| crate::text::without_tone_position(text);
        for (word, meant) in pairs() {
            let mut t = with(settings.clone(), &lists);
            let text = field(&mut t, &format!("{} ", vni_keys(word)));
            assert_eq!(place(text.trim_end()), place(meant), "{word}");
        }
    }
    let mut t = with(
        Settings {
            modern_tone_place: true,
            ..Settings::default()
        },
        &lists,
    );
    assert_eq!(field(&mut t, "huyx "), "huỷ ");
}

#[test]
fn the_list_holds_no_word_that_is_right() {
    let lists = Lists::new("", "");
    // The spelling list has these as names or as ends of longer words.
    let known = ["ãnh", "ẳm", "ỗn", "ỗng", "ỡ"];
    let place = crate::text::without_tone_position;
    let right: Vec<String> = words_of(LISTED_WORDS).map(|w| place(&w)).collect();
    for (word, meant) in pairs() {
        assert!(
            lists.dictionary.contains(word) == known.contains(&word),
            "{word}"
        );
        assert!(right.contains(&place(meant)), "{meant}");
    }
    let words: Vec<&str> = pairs().map(|(word, _)| word).collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
}

#[test]
fn backspace_gives_the_misspelt_word_back() {
    assert_eq!(field(&mut fixing(), "ddi choor ⌫"), "đi chổ");
    assert_eq!(field(&mut fixing(), "ddi choor ⌫ "), "đi chổ ");
    assert_eq!(field(&mut fixing(), "ddi choor ⌫."), "đi chổ.");
    // Only that word stays: the next one is fixed again.
    assert_eq!(field(&mut fixing(), "ddi choor ⌫ choor "), "đi chổ chỗ ");
}

#[test]
fn a_capital_inside_a_sentence_keeps_its_spelling() {
    for (keys, text) in [
        ("Choor nayf ", "Chỗ này "),
        ("ddi. Choor nayf ", "đi. Chỗ này "),
        ("ddi⏎Choor nayf ", "điChỗ này "),
        ("ddi. \"Choor nayf ", "đi. \"Chỗ này "),
    ] {
        assert_eq!(field(&mut fixing(), keys), text, "{keys}");
    }
    for keys in [
        "anh Nguyeern ",
        "anh, Nguyeern ",
        "anh \"Nguyeern ",
        "ddi (anh) Nguyeern ",
        "CHOOR ",
    ] {
        let mut off = telex();
        assert_eq!(field(&mut fixing(), keys), field(&mut off, keys), "{keys}");
    }
}

#[test]
fn english_words_and_shell_commands_stay() {
    for keys in ["door ", "nix ", "tox ", "bern ", "door. "] {
        assert_eq!(field(&mut fixing(), keys), keys);
    }
}

#[test]
fn a_field_that_may_not_change_the_word_keeps_it() {
    let keys = "choor ";
    let as_before = field(&mut telex(), keys);
    let mut private = fixing();
    private.set_private();
    assert_eq!(field(&mut private, keys), keys);
    // The Linux addon sets this without asking whether the field is private.
    let mut private = fixing();
    private.set_private();
    let mut text = typed(&mut private, "choor");
    private.engine.drop_kept_tail = true;
    text += &typed(&mut private, " ");
    assert_eq!(text, keys);
    let mut off = fixing();
    off.set_fixing_misspellings(false);
    assert_eq!(field(&mut off, keys), as_before);
    let mut fixed = fixing();
    assert_eq!(typed(&mut fixed, keys), as_before, "no key may replace it");
}

#[test]
fn a_word_the_user_added_stays() {
    let lists = Lists::new(ENGLISH, KEEP);
    for own in [
        lists.with_dictionary_edits("chổ", ""),
        lists
            .with_dictionary_edits("chổ", "")
            .with_kept_words("chổ"),
    ] {
        let mut t = with(Settings::default(), &own);
        assert_eq!(field(&mut t, "choor "), "chổ ");
        assert_eq!(field(&mut t, "cuax "), "của ");
    }
}

/// Changing the list on Linux copies it whole, so the copy may be of one that had these as right.
#[test]
fn a_copy_of_an_older_list_does_not_keep_its_misspellings() {
    let older: Vec<&str> = (MISSPELLINGS.lines())
        .filter_map(|line| line.strip_suffix("\tolder")?.split('\t').next())
        .collect();
    assert!(older.contains(&"chổ") && !older.contains(&"cũa"));
    let edited = older.join("\n") + "\ncũa";
    let lists = Lists::new(ENGLISH, KEEP).with_dictionary_edits(&edited, "");
    let mut t = with(Settings::default(), &lists);
    assert_eq!(field(&mut t, "choor "), "chỗ ");
    // The older list lacked this one, so the user added it.
    assert_eq!(field(&mut t, "cuax "), "cũa ");
    // Common misspellings stay as written, but the older list had them, so the user removed these.
    assert_eq!(field(&mut t, "phaafm mooij "), "phaafm mooij ");
    let mut t = with(Settings::default(), &Lists::new(ENGLISH, KEEP));
    assert_eq!(field(&mut t, "phaafm mooij "), "phầm mội ");
    t.set_private();
    assert_eq!(field(&mut t, "phaafm "), "phaafm ");
}

#[test]
fn a_fix_leaves_doan_dau_the_word_meant() {
    let dir = TempDir::new("misspellings");
    let store = open(&dir.learned());
    let mut t = fixing();
    t.set_guessing(Guessing {
        adds_marks: true,
        fixing: Fixing::Strong,
        ..Guessing::default()
    });
    t.set_store(Some(&store));
    assert_eq!(
        field(&mut t, "tooi khoong bieets choor nayf "),
        "tôi không biết chỗ này "
    );
    assert_eq!(field(&mut t, "ddi choor ⌫ nayf "), "đi chổ này ");
}

#[test]
fn a_word_of_the_users_own_file_stays() {
    let dir = TempDir::new("misspellings-own");
    std::fs::write(dir.0.join("my-words"), "ngosen-my-words 1\nNguyển\nhũy\n").unwrap();
    let store = open(&dir.learned());
    store.load_mine().unwrap();
    let mut t = fixing();
    t.set_store(Some(&store));
    assert_eq!(field(&mut t, "nguyeern "), "nguyển ");
    // Listed with the tone in the other place.
    assert!(MISSPELLINGS.contains("\nhuỹ\t"));
    assert_eq!(field(&mut t, "huyx "), "huỹ ");
    assert_eq!(field(&mut t, "choor "), "chỗ ");
}

#[test]
fn a_capital_after_text_already_in_the_field_keeps_its_spelling() {
    for (before, fixed) in [
        ("", true),
        ("xong. ", true),
        ("xong.\n- ", true),
        ("anh ", false),
        ("anh, \"", false),
    ] {
        let mut t = fixing();
        t.note_text_before(before);
        let want = if fixed { "Nguyễn " } else { "Nguyeern " };
        assert_eq!(field(&mut t, "Nguyeern "), want, "{before:?}");
    }
}

#[test]
fn moving_the_cursor_forgets_the_sentence() {
    let mut t = fixing();
    assert_eq!(field(&mut t, "anh "), "anh ");
    t.reset();
    assert_eq!(field(&mut t, "Choor "), "Chỗ ");
}

#[test]
fn a_kept_word_is_not_fixed_whichever_vowel_carries_its_tone() {
    let lists = Lists::new(ENGLISH, KEEP).with_kept_words("hũy");
    let mut t = with(Settings::default(), &lists);
    // The spelling list still lacks it, so its keys come back.
    assert_eq!(field(&mut t, "huyx "), "huyx ");
}

#[test]
fn every_kept_misspelling_stays_however_the_word_ends() {
    let lists = Lists::new(ENGLISH, KEEP);
    let mut wrong = Vec::new();
    for word in include_str!("../../../../data/kept-misspellings.txt").lines() {
        for (method, keys) in [("Telex", telex_keys(word)), ("VNI", vni_keys(word))] {
            for end in [" ", ".", "⏎"] {
                let settings = Settings {
                    input_method: method.into(),
                    ..Settings::default()
                };
                let mut t = with(settings, &lists);
                t.set_fixing_misspellings(false);
                let text = typed(&mut t, &format!("{keys}{end}"));
                let shown = text.trim_end_matches([' ', '.', '\n']);
                if without_tone_position(shown) != without_tone_position(word) {
                    wrong.push((word, method, end, text));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn english_words_macros_and_removed_words_beat_a_kept_misspelling() {
    let lists = Lists::new(ENGLISH, KEEP);
    // dêp would begin đệp.
    for keys in ["deep", "disa", "turan"] {
        for end in [" ", "⏎"] {
            let text = typed(
                &mut with(Settings::default(), &lists),
                &format!("{keys}{end}"),
            );
            assert_eq!(text.trim_end(), keys);
        }
    }
    // Gõ ngắn reads these as xỏng and đừa.
    let short = Settings {
        short_onsets: true,
        short_finals: true,
        ..Settings::default()
    };
    assert_eq!(typed(&mut with(short, &lists), "xorg zuwaf "), "xorg zừa ");
    let mut t = with(Settings::default(), &lists);
    t.set_macros(Some(&Macros::new([("phaafm", "phần mềm")], true)));
    assert_eq!(typed(&mut t, "phaafm "), "phần mềm ");
    let removed = lists.with_dictionary_edits("", "phầm");
    let mut t = with(Settings::default(), &removed);
    assert_eq!(typed(&mut t, "phaafm mooij "), "phaafm mội ");
    assert_eq!(typed(&mut t, "phaafm⏎").trim_end(), "phaafm");
    let own = lists
        .with_dictionary_edits("phaafm", "")
        .with_kept_words("phaafm");
    for keys in ["phaafm ", "phaafm⏎"] {
        let text = typed(&mut with(Settings::default(), &own), keys);
        assert_eq!(text.trim_end(), "phaafm", "{keys}");
    }
}

#[test]
fn what_the_user_taught_beats_a_kept_misspelling() {
    let dir = TempDir::new("taught-misspellings");
    std::fs::write(dir.0.join("my-words"), "ngosen-my-words 1\nmowi\n").unwrap();
    let store = open(&dir.learned());
    store.load_mine().unwrap();
    store.set_learning(true);
    for _ in 0..2 {
        store.0.learning.count_typed_over("gaij", "gài");
    }
    assert_eq!(store.corrections(), [("gaij".into(), "gài".into())]);
    let mut wrong = Vec::new();
    for (keys, text) in [
        ("gaij ", "gài "),
        ("Gaij ", "Gài "),
        ("mowi ", "mowi "),
        ("Mowi ", "Mowi "),
        ("mooij ", "mội "),
    ] {
        let field_of = || {
            let mut t = with(Settings::default(), &Lists::new(ENGLISH, KEEP));
            t.set_store(Some(&store));
            t.set_correcting(true);
            t.set_guessing(Guessing {
                fixing: Fixing::Off,
                ..Guessing::default()
            });
            t
        };
        // Only the first may replace a word already committed.
        for got in [field(&mut field_of(), keys), typed(&mut field_of(), keys)] {
            if got.trim_end() != text.trim_end() {
                wrong.push((keys, got));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_typo_that_composes_a_kept_misspelling_is_still_fixed() {
    let dir = TempDir::new("typo-misspellings");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for (keys, text) in [
        ("ddi trowis ", "đi tới "),
        // Only the word after tells what was meant.
        ("beens ninhf yeen ", "bến bình yên "),
        ("beens ninhf ", "bến nình "),
        ("phaanf phaafm ", "phần phầm "),
    ] {
        for adds_marks in [false, true] {
            let mut t = with(Settings::default(), &Lists::new(ENGLISH, KEEP));
            t.set_store(Some(&store));
            t.set_guessing(Guessing {
                adds_marks,
                ..Guessing::default()
            });
            t.engine.set_whole_run(true);
            let got = field(&mut t, keys);
            if got != text {
                wrong.push((keys, adds_marks, got));
            }
            if keys == "ddi trowis " {
                assert_eq!(t.undo_fix().as_deref(), Some("tới "));
                assert_eq!(t.preedit(), "trới");
                assert_eq!(typed(&mut t, " "), "trới ");
                assert_eq!(t.take_change(), None);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A field that fixes typos anywhere in the sentence, with `store`.
fn fixing_typos(settings: Settings, store: &Store) -> Typing {
    let mut t = with(settings, &Lists::new(ENGLISH, KEEP));
    t.set_store(Some(store));
    t.set_guessing(Guessing {
        adds_marks: true,
        ..Guessing::default()
    });
    t.engine.set_whole_run(true);
    t
}

#[test]
fn undoing_a_fix_made_by_the_next_word_gives_the_misspelling_back() {
    let dir = TempDir::new("undo-misspellings");
    let store = open(&dir.learned());
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "beens ninhf yeen "), "bến bình yên ");
    assert_eq!(t.engine.undo_earlier_fix().as_deref(), Some("nình yên "));
}

#[test]
fn a_misspelling_a_chat_rule_ends_is_context_for_the_next_word() {
    let dir = TempDir::new("teencode-misspellings");
    let store = open(&dir.learned());
    let settings = Settings {
        teencode: true,
        ..Settings::default()
    };
    let mut t = fixing_typos(settings, &store);
    assert_eq!(field(&mut t, "ninhf yen "), "nình yên ");
}

#[test]
fn a_misspelling_the_user_added_or_kept_is_not_fixed() {
    let dir = TempDir::new("own-misspellings");
    std::fs::write(dir.0.join("my-words"), "ngosen-my-words 1\ntrới\n").unwrap();
    let store = open(&dir.learned());
    store.load_mine().unwrap();
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "ddi trowis "), "đi trới ");

    let dir = TempDir::new("kept-misspellings");
    let store = open(&dir.learned());
    store.set_learning(true);
    for _ in 0..2 {
        let mut t = fixing_typos(Settings::default(), &store);
        assert_eq!(field(&mut t, "ddi trowis "), "đi tới ");
        assert!(t.undo_fix().is_some());
        assert_eq!(typed(&mut t, " "), "trới ");
    }
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "ddi trowis "), "đi trới ");
}

#[test]
fn a_misspelling_left_alone_is_not_learned_while_typos_are_fixed() {
    let dir = TempDir::new("left-misspellings");
    let store = open(&dir.learned());
    store.set_learning(true);
    for _ in 0..4 {
        let mut t = fixing_typos(Settings::default(), &store);
        assert_eq!(field(&mut t, "trowis. "), "trới. ");
    }
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "ddi trowis "), "đi tới ");
    // With no fixing on, what is typed is what is meant.
    let mut t = with(Settings::default(), &Lists::new(ENGLISH, KEEP));
    t.set_store(Some(&store));
    t.set_guessing(Guessing {
        fixing: Fixing::Off,
        ..Guessing::default()
    });
    assert_eq!(field(&mut t, "trowis. "), "trới. ");
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "ddi trowis "), "đi trới ");
}

#[test]
fn a_misspelling_beside_a_digit_is_not_learned_either() {
    for keys in ["trowis1. ", "1trowis. ", "abc1trowis. "] {
        let dir = TempDir::new("digit-misspellings");
        let store = open(&dir.learned());
        store.set_learning(true);
        for _ in 0..4 {
            let mut t = fixing_typos(Settings::default(), &store);
            field(&mut t, keys);
        }
        let mut t = fixing_typos(Settings::default(), &store);
        assert_eq!(field(&mut t, "ddi trowis "), "đi tới ", "{keys}");
    }
}

#[test]
fn a_misspelling_typed_with_digits_is_not_learned_either() {
    let dir = TempDir::new("vni-misspellings");
    let store = open(&dir.learned());
    store.set_learning(true);
    let vni = || Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    };
    for _ in 0..4 {
        let mut t = fixing_typos(vni(), &store);
        assert_eq!(field(&mut t, "tro7i1. "), "trới. ");
    }
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "ddi trowis "), "đi tới ");
}

#[test]
fn a_sentence_keeps_its_fixing_level_for_misspellings() {
    let dir = TempDir::new("level-misspellings");
    let store = open(&dir.learned());
    let level = |fixing| Guessing {
        adds_marks: true,
        fixing,
        ..Guessing::default()
    };
    for (first, then, want) in [
        (Fixing::Cautious, Fixing::Off, "đi tới "),
        (Fixing::Off, Fixing::Cautious, "đi trới "),
    ] {
        let mut t = fixing_typos(Settings::default(), &store);
        t.set_guessing(level(first));
        let mut shown = String::new();
        type_into(&mut t, &mut shown, "ddi ");
        t.set_guessing(level(then));
        type_into(&mut t, &mut shown, "trowis ");
        assert_eq!(shown, want, "{first:?} then {then:?}");
    }
}

#[test]
fn a_slip_to_a_misspelling_is_fixed_in_the_first_word_too() {
    let dir = TempDir::new("first-misspellings");
    let store = open(&dir.learned());
    let mut t = fixing_typos(Settings::default(), &store);
    assert_eq!(field(&mut t, "nguwowir daan "), "người dân ");
}

#[test]
fn a_typo_is_never_fixed_to_a_misspelling() {
    let dir = TempDir::new("fixed-to-misspellings");
    let store = open(&dir.learned());
    let mut t = fixing_typos(Settings::default(), &store);
    let shown = field(&mut t, "ngooif hcoor ");
    assert!(!shown.contains("chổ"), "{shown}");
}

#[test]
fn a_misspelling_typed_with_punctuation_is_not_weighed_as_letters() {
    let dir = TempDir::new("viqr-misspellings");
    let store = open(&dir.learned());
    let viqr = Settings {
        input_method: "VIQR".to_string(),
        ..Settings::default()
    };
    let mut t = fixing_typos(viqr, &store);
    assert_eq!(field(&mut t, "co' chat. "), "có chạt ");
}

#[test]
fn a_misspelling_after_a_digit_is_learned_by_the_level_of_its_own_sentence() {
    for (first, then, want) in [
        (Fixing::Off, Fixing::Cautious, "đi tới "),
        (Fixing::Cautious, Fixing::Off, "đi trới "),
    ] {
        let dir = TempDir::new("digit-level-misspellings");
        let store = open(&dir.learned());
        store.set_learning(true);
        let level = |fixing| Guessing {
            adds_marks: true,
            fixing,
            ..Guessing::default()
        };
        for _ in 0..4 {
            let mut t = fixing_typos(Settings::default(), &store);
            t.set_guessing(level(first));
            field(&mut t, "ddi ");
            t.set_guessing(level(then));
            // The digit ends the sentence begun at the first level.
            field(&mut t, "1trowis. ");
        }
        let mut t = fixing_typos(Settings::default(), &store);
        assert_eq!(
            field(&mut t, "ddi trowis "),
            want,
            "{first:?} then {then:?}"
        );
    }
}

#[test]
fn teencode_leaves_a_word_of_the_users_own_file() {
    let dir = TempDir::new("teencode-own");
    std::fs::write(dir.0.join("my-words"), "ngosen-my-words 1\nvius\n").unwrap();
    let store = open(&dir.learned());
    store.load_mine().unwrap();
    let settings = Settings {
        teencode: true,
        ..Settings::default()
    };
    let lists = Lists::new(ENGLISH, KEEP);
    let mut t = Typing::new(&settings, &lists);
    assert_eq!(field(&mut t, "vius "), "víu ");
    t.set_store(Some(&store));
    assert_eq!(field(&mut t, "vius Vius zos "), "vius Vius zó ");
}
