// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::corrections::{correcting, erase_after, learning};
use super::store::{TempDir, field, guessing, open, type_key};
use super::*;

/// Puts a swiped `word` into a field holding `text`, as a touch keyboard does: a Space first
/// unless the field is empty or ends in one.
fn swipe(t: &mut Typing, text: &mut String, word: &str) {
    if !t.preedit().is_empty() || !(text.is_empty() || text.ends_with(' ')) {
        type_key(t, text, Key::Char(' '));
    }
    assert!(t.put_swiped(word, false), "{word} not put");
}

/// What the field shows: its text and the word being typed.
fn shown(t: &Typing, text: &str) -> String {
    format!("{text}{}", t.preedit())
}

fn learned_text(store: &Store, dir: &TempDir) -> String {
    store.save_and_wait().unwrap();
    std::fs::read_to_string(dir.learned()).unwrap_or_default()
}

#[test]
fn a_tapped_tone_key_changes_the_swiped_word() {
    let mut t = telex();
    assert!(t.put_swiped("tôi", false));
    assert_eq!(t.preedit(), "tôi");
    t.key(Key::Char('s'));
    assert_eq!(t.preedit(), "tối");
    let mut t = telex();
    assert!(t.put_swiped("Tôi", false));
    t.key(Key::Char('s'));
    assert_eq!(t.preedit(), "Tối", "capital kept");
}

#[test]
fn a_second_swipe_adds_one_space() {
    let mut t = telex();
    let mut text = String::new();
    swipe(&mut t, &mut text, "tôi");
    swipe(&mut t, &mut text, "đi");
    assert_eq!(shown(&t, &text), "tôi đi");
}

#[test]
fn a_swipe_after_punctuation_or_a_tapped_word_gets_a_space() {
    let mut t = telex();
    let mut text = String::new();
    swipe(&mut t, &mut text, "tôi");
    type_key(&mut t, &mut text, Key::Char('.'));
    assert_eq!(shown(&t, &text), "tôi.", "the mark sticks to the word");
    swipe(&mut t, &mut text, "đi");
    assert_eq!(shown(&t, &text), "tôi. đi");
    let mut t = telex();
    let mut text = field(&mut t, "toi");
    swipe(&mut t, &mut text, "đi");
    assert_eq!(shown(&t, &text), "toi đi");
}

#[test]
fn put_swiped_refuses_while_a_word_is_typed_or_in_a_private_field() {
    let mut t = telex();
    field(&mut t, "to");
    assert!(!t.put_swiped("đi", false));
    assert_eq!(t.preedit(), "to");
    let mut t = telex();
    t.set_private();
    assert!(!t.put_swiped("đi", false));
    assert_eq!(t.preedit(), "");
    // A commit not yet taken would be lost.
    let mut t = telex();
    field(&mut t, "to");
    t.key(Key::Char(' '));
    assert!(!t.put_swiped("đi", false));
}

#[test]
fn backspace_right_after_a_swipe_drops_the_whole_word() {
    let mut t = telex();
    let mut text = String::new();
    swipe(&mut t, &mut text, "tôi");
    swipe(&mut t, &mut text, "đi");
    assert_eq!(t.take_back_swipe().as_deref(), Some("đi"));
    assert_eq!(shown(&t, &text), "tôi ");
    assert_eq!(t.take_back_swipe(), None, "only once");
    // After a tapped key it is an ordinary Backspace.
    let mut t = telex();
    assert!(t.put_swiped("tôi", false));
    t.key(Key::Char('s'));
    assert_eq!(t.take_back_swipe(), None);
}

#[test]
fn a_word_chosen_in_place_of_the_swipe_is_dropped_whole_too() {
    let mut t = telex();
    assert!(t.put_swiped("tôi", false));
    assert_eq!(t.take_back_swipe().as_deref(), Some("tôi"));
    assert!(t.put_swiped("tối", true));
    assert_eq!(t.preedit(), "tối");
    assert_eq!(t.take_back_swipe().as_deref(), Some("tối"));
}

#[test]
fn a_swiped_word_is_never_guessed_but_a_word_typed_after_it_is() {
    let dir = TempDir::new("swipe-guess");
    let store = open(&dir.learned());
    // Typed, `ban` before the full stop gets marks: see never_changes_a_word_before_the_last.
    let mut t = guessing(&store);
    let mut text = String::new();
    swipe(&mut t, &mut text, "ta");
    swipe(&mut t, &mut text, "ban");
    type_key(&mut t, &mut text, Key::Char('.'));
    assert_eq!(text, "ta ban.");
    let mut t = guessing(&store);
    let mut text = String::new();
    swipe(&mut t, &mut text, "tôi");
    for c in " di hoc ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "tôi đi học ");
}

#[test]
fn a_swiped_word_is_not_learned_but_a_chosen_one_is() {
    for (tap, chosen, learned) in [("", false, false), ("s", false, false), ("", true, true)] {
        let dir = TempDir::new(&format!("swipe-learn-{}{chosen}", tap.len()));
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = guessing(&store);
        let mut text = field(&mut t, "toi ");
        let word = if tap.is_empty() { "viết" } else { "viêt" };
        assert!(t.put_swiped(word, chosen));
        // A pick is learned once typed on, as Backspace may still take it back.
        for c in format!("{tap} rooif. ").chars() {
            type_key(&mut t, &mut text, key_of(c));
        }
        assert_eq!(text, "toi viết rồi. ");
        let kept = learned_text(&store, &dir);
        assert_eq!(kept.contains("viết"), learned, "{tap:?} {chosen}: {kept:?}");
    }
}

#[test]
fn a_swipe_over_an_erased_word_makes_no_correction() {
    // Typed over twice, `ohim` would be corrected to `phim`: see corrections.rs.
    let dir = TempDir::new("swipe-correction");
    let store = learning(&dir);
    let mut t = correcting(&store);
    for chosen in [false, true, true] {
        erase_after(&mut t, "ohim");
        assert!(t.put_swiped("phim", chosen));
        typed(&mut t, " ");
    }
    assert_eq!(typed(&mut t, "ohim "), "ohim ");
    assert!(store.corrections().is_empty(), "{:?}", store.corrections());
}

#[test]
fn rank_words_weighs_by_the_word_before() {
    let dir = TempDir::new("swipe-rank");
    let store = open(&dir.learned());
    let words = ["học", "nhà"];
    let t = guessing(&store);
    let [hoc0, nha0] = t.rank_words(&words, true)[..] else {
        panic!()
    };
    let mut t = guessing(&store);
    let mut text = String::new();
    swipe(&mut t, &mut text, "đi");
    type_key(&mut t, &mut text, Key::Char(' '));
    let [hoc, nha] = t.rank_words(&words, true)[..] else {
        panic!()
    };
    assert!(hoc0 > 0.0 && nha0 > 0.0 && nha > 0.0, "{hoc0} {nha0} {nha}");
    assert!(hoc / nha > 2.0 * (hoc0 / nha0), "{hoc} {nha} {hoc0} {nha0}");
    assert_eq!(telex().rank_words(&words, true), [0.0, 0.0], "no store");
}

#[test]
fn word_counts_reads_the_table() {
    let dir = TempDir::new("swipe-counts");
    let store = open(&dir.learned());
    let t = guessing(&store);
    let [khong, khong_up, khong_tone, none] =
        t.word_counts(&["không", "Không", "khống", "xyzq"])[..]
    else {
        panic!()
    };
    assert!(khong > 100.0 * khong_tone, "{khong} {khong_tone}");
    assert_eq!(khong, khong_up);
    assert_eq!(none, 0.0);
    assert_eq!(telex().word_counts(&["không"]), [0.0], "no store");
}

#[test]
fn the_table_holds_no_phrase_written_as_one_word() {
    let dir = TempDir::new("swipe-joined");
    let store = open(&dir.learned());
    let t = guessing(&store);
    // Run-together phrases would be offered to a swipe in place of the words.
    let joined = t.word_counts(&["khoahoc", "dulich", "sinhvien", "vaobo"]);
    assert_eq!(joined, [0.0; 4]);
    // Site names written that way stay.
    assert!(
        t.word_counts(&["tuoitre", "phuongnam"])
            .iter()
            .all(|&c| c > 0.0)
    );
}

#[test]
fn a_word_rebuilt_in_place_of_a_swipe_is_typed_again() {
    let dir = TempDir::new("swipe-rebuilt");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let mut text = field(&mut t, "ta ");
    assert!(t.put_swiped("ban", false));
    t.rebuild("");
    for c in "ban .".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "ta bản .");
}

#[test]
fn a_swipe_taken_back_leaves_no_state_for_the_next_word() {
    let mut t = typing(Settings {
        short_finals: true,
        ..Settings::default()
    });
    assert!(t.put_swiped("tôi", false));
    assert!(t.take_back_swipe().is_some());
    assert_eq!(typed(&mut t, "ah "), "anh ");
    // A `/` that started the field before the swipe still does.
    let mut t = typing(Settings {
        raw_after_slash: true,
        ..Settings::default()
    });
    assert!(t.put_swiped("tôi", false));
    assert!(t.take_back_swipe().is_some());
    assert!(!t.key(Key::Char('/')), "the / goes to the app as typed");
}

#[test]
fn a_swiped_word_reopened_is_still_not_learned() {
    let dir = TempDir::new("swipe-reopen");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = guessing(&store);
    let mut text = field(&mut t, "toi ");
    assert!(t.put_swiped("viết", false));
    type_key(&mut t, &mut text, Key::Char(' '));
    // Backspace erased the Space and the front end reopened the word.
    text.pop();
    text.truncate(text.len() - "viết".len());
    t.reopen_committed("viết");
    for c in " rooif. ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "toi viết rồi. ");
    let kept = learned_text(&store, &dir);
    assert!(!kept.contains("viết"), "{kept:?}");
}

#[test]
fn a_swiped_word_is_not_expanded_at_space() {
    let mut t = telex();
    t.set_macros(Some(&Macros::new([("ban", "bạn bè")], true)));
    assert_eq!(typed(&mut t, "ban "), "bạn bè ", "typed, it expands");
    assert!(t.put_swiped("ban", false));
    assert_eq!(typed(&mut t, " "), "ban ");
}

#[test]
fn space_after_a_swiped_word_is_weighed() {
    let dir = TempDir::new("swipe-rank-space");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    field(&mut t, "toi ");
    assert!(t.put_swiped("co", false));
    let ranks = t.rank_keys(&[Key::Char(' '), Key::Char('n')], true);
    assert!(ranks[0] > 0.0, "{ranks:?}");
}

#[test]
fn no_rule_rewrites_a_swiped_word() {
    // Typed, `ips` ends as `íp`; a decoder may give it as a word of the table.
    assert_eq!(typed(&mut telex(), "ips "), "íp ");
    let mut t = telex();
    assert!(t.put_swiped("ips", false));
    assert_eq!(typed(&mut t, " "), "ips ");
    // A chosen word reopened stays a swipe.
    let mut t = telex();
    t.set_macros(Some(&Macros::new([("ban", "bạn bè")], true)));
    assert!(t.put_swiped("ban", true));
    assert_eq!(typed(&mut t, " "), "ban ");
    t.reopen_committed("ban");
    assert_eq!(typed(&mut t, " "), "ban ");
}

#[test]
fn a_swiped_word_is_not_expanded_or_rewritten_at_enter() {
    let enter = |swiped: Option<&str>, keys: &str| {
        let mut t = telex();
        t.set_macros(Some(&Macros::new([("ban", "bạn bè")], true)));
        let mut text = String::new();
        match swiped {
            Some(word) => assert!(t.put_swiped(word, false)),
            None => text = field(&mut t, keys),
        }
        type_key(&mut t, &mut text, Key::Enter);
        text.trim_end_matches('\n').to_string()
    };
    assert_eq!(enter(None, "ban"), "bạn bè", "typed, it expands");
    assert_eq!(enter(Some("ban"), ""), "ban");
    assert_eq!(enter(None, "ips"), "íp", "typed, it is rewritten");
    assert_eq!(enter(Some("ips"), ""), "ips");
}
