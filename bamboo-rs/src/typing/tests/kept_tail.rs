// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, open, type_key};
use super::*;

/// Types `keys`, letting Space shorten words, with typos fixed as on Linux.
fn spaced(t: &mut Typing, keys: &str) -> String {
    let mut text = String::new();
    for c in keys.chars() {
        t.set_drop_kept_tail(c == ' ');
        type_key(t, &mut text, key_of(c));
    }
    text
}

fn fixing(store: &Store, fixing: Fixing) -> Typing {
    let mut t = telex();
    t.set_guessing(Guessing {
        adds_marks: false,
        fixing,
        ..Guessing::default()
    });
    t.set_store(Some(store));
    t.set_wide_fixing(true);
    t
}

#[test]
fn a_slip_inside_a_word_is_fixed_rather_than_cut_off() {
    let dir = TempDir::new("kept-tail");
    let store = open(&dir.learned());
    for (keys, text) in [
        ("vowj choodng ", "vợ chồng "),
        ("vowj choodngf ", "vợ chồng "),
        ("anh khoodng ", "anh không "),
        ("vowj choogng ", "vợ chồng "),
        ("anh dduowcjd ", "anh được "),
        ("anh coongty ", "anh công ty "),
    ] {
        let typed = spaced(&mut fixing(&store, Fixing::Strong), keys);
        assert_eq!(typed, text, "{keys}");
    }
}

#[test]
fn an_unclear_slip_stays_as_typed_and_is_offered() {
    let dir = TempDir::new("kept-tail-unclear");
    let store = open(&dir.learned());
    let mut t = fixing(&store, Fixing::Strong);
    t.set_slip_choosing(true);
    assert_eq!(spaced(&mut t, "coodng "), "côdng ");
    let offered: Vec<String> = t.slip_choices().into_iter().map(|(_, new)| new).collect();
    assert!(offered.contains(&"cống ".to_string()), "{offered:?}");
    // With nothing fixing typos the keys stay too.
    assert_eq!(
        spaced(&mut fixing(&store, Fixing::Off), "vowj khoodng "),
        "vợ khôdng "
    );
}

/// [`fixing`] with the English words the app ships.
fn fixing_with_shipped_words(store: &Store) -> Typing {
    let english = include_str!("../../../../data/english-common.txt");
    let mut t = Typing::new(&Settings::default(), &Lists::new(english, KEEP));
    t.set_guessing(Guessing {
        adds_marks: false,
        fixing: Fixing::Strong,
        ..Guessing::default()
    });
    t.set_store(Some(store));
    t.set_wide_fixing(true);
    t
}

#[test]
fn two_words_typed_without_a_space_are_split() {
    let dir = TempDir::new("kept-tail-glued");
    let store = open(&dir.learned());
    for (keys, text) in [
        ("duwjans ", "dự án "),
        ("boornhieemj ", "bổ nhiệm "),
        ("nhafowr ", "nhà ở "),
        ("Duwjans ", "Dự án "),
        // The typo fix would make lần and giả, but these words clearly go together.
        ("lanfda ", "làn da "),
        ("mua hosting giasrer ", "mua hosting giá rẻ "),
        // The table would fix trip alone to tri.
        ("cuartrip ", "của trip "),
    ] {
        let typed = spaced(&mut fixing_with_shipped_words(&store), keys);
        assert_eq!(typed, text, "{keys}");
    }
}

#[test]
fn a_word_of_the_user_split_off_gets_no_marks() {
    let dir = TempDir::new("kept-tail-own");
    let store = open(&dir.learned());
    let english = include_str!("../../../../data/english-common.txt");
    let lists = Lists::new(english, KEEP).with_dictionary_edits("hoc", "");
    let mut t = Typing::new(&Settings::default(), &lists);
    t.set_guessing(Guessing {
        adds_marks: true,
        fixing: Fixing::Strong,
        ..Guessing::default()
    });
    t.set_store(Some(&store));
    t.set_wide_fixing(true);
    t.engine.set_whole_run(true);
    assert_eq!(spaced(&mut t, "toi hocsuwcs "), "toi hoc sức ");
}

#[test]
fn a_slip_of_one_word_is_not_split_into_two() {
    let dir = TempDir::new("kept-tail-one-word");
    let store = open(&dir.learned());
    for (keys, text) in [
        // The typo fix makes these, though hu ình and te ọng are words too.
        ("mootj thaan huifnh ", "một thân hình "),
        ("sang teojng ", "sang trọng "),
        // Chư anh go together a little, not enough to beat the fix.
        ("nuwowsc coots chwanh ", "nước cốt chanh "),
        // Not sure of chức here, and chu ắc hardly go together.
        ("cawn cuws chuawcs ", "căn cứ chưacs "),
        // Thư e, nhơ e, tôi e.
        ("thuwe ", "thư "),
        ("nhowe ", "nhơ "),
        ("tooie ", "tôi "),
        // Đê o and chưa a go together in the table, but the one letter is a slip.
        ("ddeeo ", "đê "),
        ("chuawa ", "chưa "),
    ] {
        let typed = spaced(&mut fixing_with_shipped_words(&store), keys);
        assert_eq!(typed, text, "{keys}");
    }
}

#[test]
fn of_several_splits_the_words_that_go_together_are_taken() {
    let dir = TempDir::new("kept-tail-two-ways");
    let store = open(&dir.learned());
    for (keys, text) in [
        // Cống uất, cống ức, cánh ân.
        ("coongsuaats ", "công suất "),
        ("coongsuwcs ", "công sức "),
        ("casnhaan ", "cá nhân "),
    ] {
        let typed = spaced(&mut fixing_with_shipped_words(&store), keys);
        assert_eq!(typed, text, "{keys}");
    }
}

#[test]
fn backspace_takes_a_split_back() {
    let dir = TempDir::new("kept-tail-split-back");
    let store = open(&dir.learned());
    let mut t = fixing_with_shipped_words(&store);
    assert_eq!(spaced(&mut t, "duwjans "), "dự án ");
    assert_eq!(t.take_back_word().as_deref(), Some("dự án "));
    assert_eq!(t.preedit(), "dựans");
}

#[test]
fn a_split_taken_back_is_not_learned() {
    let dir = TempDir::new("kept-tail-unlearned");
    let store = open(&dir.learned());
    store.set_learning(true);
    let learned = |keys: &str| {
        let mut t = fixing_with_shipped_words(&store);
        spaced(&mut t, "casi ");
        spaced(&mut t, keys);
        if keys.starts_with("du") {
            assert!(t.take_back_word().is_some());
        }
        t.end_word();
        t.reset();
        let mut saved = Vec::new();
        store.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
        String::from_utf8(saved).unwrap()
    };
    let saved = learned("duwjans ");
    assert!(saved.contains("cái"), "{saved}");
    assert!(!saved.contains("dự") && !saved.contains("án"), "{saved}");
    assert!(learned("boornhieemj ").contains("nhiệm"));
}

#[test]
fn a_macro_of_several_words_still_gets_marks() {
    let dir = TempDir::new("kept-tail-macro");
    let store = open(&dir.learned());
    let mut t = fixing_with_shipped_words(&store);
    t.set_guessing(Guessing {
        adds_marks: true,
        fixing: Fixing::Strong,
        ..Guessing::default()
    });
    t.set_macros(Some(&Macros::new([("qqq", "tôi đi hoc")], false)));
    assert_eq!(spaced(&mut t, "qqq "), "tôi đi học ");
}

#[test]
fn a_word_of_a_macro_that_nothing_knows_stays_as_written() {
    let dir = TempDir::new("kept-tail-macro-word");
    let store = open(&dir.learned());
    for adds_marks in [false, true] {
        let mut t = fixing_with_shipped_words(&store);
        t.set_guessing(Guessing {
            adds_marks,
            fixing: Fixing::Strong,
            ..Guessing::default()
        });
        t.set_macros(Some(&Macros::new(
            [("qqq", "tbong"), ("qqw", "Wrong"), ("qqx", "đi tbong")],
            false,
        )));
        assert_eq!(spaced(&mut t, "qqq "), "tbong ");
        assert_eq!(spaced(&mut t, "qqw "), "Wrong ");
        assert_eq!(spaced(&mut t, "qqx "), "đi tbong ");
        // Typed, it is a slip.
        let mut t = fixing_with_shipped_words(&store);
        t.set_guessing(Guessing {
            adds_marks,
            fixing: Fixing::Strong,
            ..Guessing::default()
        });
        assert_ne!(spaced(&mut t, "tbong "), "tbong ");
    }
}

#[test]
fn the_search_for_a_split_is_not_made_again_by_the_commit() {
    use crate::engine::WORDS_NEAR_RUNS;
    let dir = TempDir::new("kept-tail-once");
    let store = open(&dir.learned());
    let mut t = fixing_with_shipped_words(&store);
    spaced(&mut t, "cawn cuws chuawcs");
    WORDS_NEAR_RUNS.with(|n| n.set(0));
    assert_eq!(spaced(&mut t, " "), "chưacs ");
    assert_eq!(WORDS_NEAR_RUNS.with(|n| n.get()), 0);
}

/// Types `keys`, `⌫` for Backspace, and returns the field with the word being typed.
fn field(t: &mut Typing, drops_tail: bool, keys: &str) -> String {
    let mut text = String::new();
    for c in keys.chars() {
        t.set_drop_kept_tail(drops_tail && matches!(c, ' ' | '.'));
        let key = if c == '⌫' {
            Key::Backspace
        } else {
            key_of(c)
        };
        type_key(t, &mut text, key);
    }
    text + t.preedit()
}

/// Checks `keys` with stray keys dropped, with and without typos fixed.
fn check_fields(cases: &[(&str, &str)]) {
    let dir = TempDir::new("unmarked");
    let store = open(&dir.learned());
    let english = include_str!("../../../../data/english-common.txt");
    for (keys, text) in cases {
        let mut plain = Typing::new(&Settings::default(), &Lists::new(english, KEEP));
        assert_eq!(field(&mut plain, true, keys), *text, "{keys}");
        let mut fixing = fixing_with_shipped_words(&store);
        assert_eq!(field(&mut fixing, true, keys), *text, "{keys}, fixing");
    }
}

#[test]
fn a_vowel_typed_again_takes_the_hat_off_an_english_word() {
    check_fields(&[
        ("keee", "kee"),
        ("keeep", "keep"),
        ("keeep ", "keep "),
        ("Keeep ", "Keep "),
        ("keeeps ", "keeps "),
        ("keeeper.", "keeper."),
        ("cheeek ", "cheek "),
        ("cheeers ", "cheers "),
        ("cheeese ", "cheese "),
        ("queeen ", "queen "),
    ]);
}

#[test]
fn backspace_after_a_hat_taken_off_deletes_one_letter() {
    check_fields(&[
        ("keee⌫", "ke"),
        ("keee⌫⌫", "k"),
        ("keee⌫e", "kê"),
        ("keeep⌫", "kee"),
        ("keeep⌫p ", "keep "),
    ]);
}

#[test]
fn a_vowel_typed_again_before_no_english_word_is_read_as_before() {
    check_fields(&[
        ("queeem ", "quê em "),
        ("cheeem ", "chê em "),
        ("quee ", "quê "),
        ("queee ", "quê "),
        ("keeee ", "kêee "),
    ]);
}

#[test]
fn a_hat_taken_off_stays_off_where_no_key_is_dropped() {
    let english = include_str!("../../../../data/english-common.txt");
    for (keys, text) in [("keee ", "kee "), ("keee.", "kee.")] {
        let mut t = Typing::new(&Settings::default(), &Lists::new(english, KEEP));
        assert_eq!(field(&mut t, false, keys), text, "{keys}");
    }
}

#[test]
fn a_word_left_with_its_hat_off_does_not_come_back_in_the_next_field() {
    let english = include_str!("../../../../data/english-common.txt");
    let mut t = Typing::new(&Settings::default(), &Lists::new(english, KEEP));
    assert_eq!(field(&mut t, true, "keee"), "kee");
    t.reset();
    assert_eq!(field(&mut t, true, "em "), "em ");
}

#[test]
fn a_later_letter_that_rules_out_english_brings_the_word_back() {
    check_fields(&[("cheeerm ", "chê ẻm "), ("cheeerm⌫", "chêer")]);
}

#[test]
fn deleting_the_letter_that_ruled_out_english_goes_back_to_it() {
    check_fields(&[
        ("keeeo⌫", "kêe"),
        ("keeeo⌫ ", "kê "),
        ("keeeo⌫p ", "keep "),
        ("queeen⌫m ", "quê em "),
    ]);
}

#[test]
fn enter_ends_a_word_with_its_hat_off_as_space_does() {
    let english = include_str!("../../../../data/english-common.txt");
    for (keys, text) in [("keee", "kê"), ("keeep", "keep"), ("queeem", "quê em")] {
        let mut t = Typing::new(&Settings::default(), &Lists::new(english, KEEP));
        field(&mut t, true, keys);
        t.set_drop_kept_tail(true);
        t.key(Key::Enter);
        assert_eq!(t.take_commit().trim_end(), text, "{keys}");
    }
}

#[test]
fn backspace_shows_the_word_less_its_last_letter() {
    // In Gõ Sen the app deletes that letter itself, so any other text would not match the field.
    let english = include_str!("../../../../data/english-common.txt");
    for method in ["Telex", "Telex + VNI"] {
        for keys in [
            "keee", "keeep", "keeeo", "keeeop", "keee1", "keeep1", "queeem", "queeen", "cheeer",
            "cheeerm", "cheeese", "keeee",
        ] {
            let settings = Settings {
                input_method: method.into(),
                ..Settings::default()
            };
            let mut t = Typing::new(&settings, &Lists::new(english, KEEP));
            field(&mut t, true, keys);
            while !t.preedit().is_empty() {
                let mut left = t.preedit().to_string();
                left.pop();
                t.key(Key::Backspace);
                assert_eq!(t.preedit(), left, "{method} {keys}");
            }
        }
    }
}

#[test]
fn a_digit_after_a_hat_taken_off_leaves_an_english_word_alone() {
    check_fields(&[("keeep2 ", "keep2 ")]);
    let english = include_str!("../../../../data/english-common.txt");
    let settings = Settings {
        input_method: "Telex + VNI".into(),
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &Lists::new(english, KEEP));
    assert_eq!(field(&mut t, true, "keee1⌫ "), "kê ");
}

#[test]
fn backspace_after_space_brings_back_the_word_as_shown() {
    let english = include_str!("../../../../data/english-common.txt");
    let mut t = Typing::new(&Settings::default(), &Lists::new(english, KEEP));
    assert_eq!(field(&mut t, true, "keee "), "kê ");
    assert_eq!(t.take_dropped_word(), "kee");
}

#[test]
fn a_vowel_typed_again_takes_the_hat_off_with_teencode_too() {
    let english = include_str!("../../../../data/english-common.txt");
    let settings = Settings {
        teencode: true,
        ..Settings::default()
    };
    for (keys, text) in [
        ("teee", "tee"),
        ("teee ", "tee "),
        ("Seee ", "See "),
        ("tooo ", "too "),
        ("treee ", "tree "),
        ("beees ", "bees "),
        ("toooo ", "tooo "),
        ("teee⌫", "te"),
        // No English word starts this way, or the letter stands alone, so it is held.
        ("nhaaa ", "nhaaa "),
        ("taaa ", "taaa "),
        ("vaooo ", "vaooo "),
        ("seeef ", "sèee "),
        ("cheeef ", "chèee "),
        ("noooos ", "nóooo "),
        ("chooos ", "chóoo "),
        ("eee ", "eee "),
        ("ooo ", "ooo "),
    ] {
        for drops in [false, true] {
            let mut t = Typing::new(&settings, &Lists::new(english, KEEP));
            assert_eq!(field(&mut t, drops, keys), text, "{keys}, drops: {drops}");
        }
    }
    // Only kee could start an English word; where Space may change it, the letter was held.
    for (drops, text) in [(false, "kee "), (true, "keee ")] {
        let mut t = Typing::new(&settings, &Lists::new(english, KEEP));
        assert_eq!(field(&mut t, drops, "keee "), text, "drops: {drops}");
    }
}
