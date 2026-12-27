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

#[test]
fn a_vowel_typed_again_takes_the_hat_off() {
    let dir = TempDir::new("hat-off");
    let store = open(&dir.learned());
    for (keys, text) in [
        ("keeep ", "keep "),
        ("Keeep ", "Keep "),
        ("keeeps ", "keeps "),
        ("cheeek ", "cheek "),
        ("queeen ", "queen "),
        // Until another letter follows, the vowel may as well be held for feeling.
        ("keee ", "keee "),
        ("xeee ", "xeee "),
        // A stray key still leaves the word alone.
        ("dduowcjd ", "đượcd "),
        ("khoonggg ", "khônggg "),
    ] {
        let mut plain = Typing::new(
            &Settings::default(),
            &Lists::new(include_str!("../../../../data/english-common.txt"), KEEP),
        );
        let mut typed = String::new();
        for c in keys.chars() {
            if c == ' ' {
                assert_eq!(plain.preedit(), text.trim_end(), "{keys} before Space");
            }
            type_key(&mut plain, &mut typed, key_of(c));
        }
        assert_eq!(typed, text, "{keys}");
        if !keys.starts_with("dd") {
            assert_eq!(
                spaced(&mut fixing_with_shipped_words(&store), keys),
                text,
                "{keys} with typos fixed"
            );
        }
    }
}
