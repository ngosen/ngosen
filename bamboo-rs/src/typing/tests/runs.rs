// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A front end that starts each word afresh, as the Windows one does, still guesses a sentence.

use super::store::{TempDir, field, guessing, open, type_key};
use super::*;

/// How many times `word` was learned.
fn times_learned(store: &Store, word: &str) -> u64 {
    let mut out = Vec::new();
    store.0.dictionary.lock().unwrap().save(&mut out).unwrap();
    let saved = String::from_utf8(out).unwrap();
    let line = saved.lines().find_map(|l| {
        let mut parts = l.split('\t');
        (parts.next() == Some("1"))
            .then(|| (parts.next(), parts.next()))
            .filter(|(_, w)| *w == Some(word))
    });
    line.and_then(|(count, _)| count?.parse().ok()).unwrap_or(0)
}

/// Types `keys` into `text`, ending each word after its Space with `end_word`, or with `reset`.
fn type_word_by_word(t: &mut Typing, text: &mut String, keys: &str, end_word: bool) {
    for c in keys.chars() {
        type_key(t, text, key_of(c));
        if c == ' ' {
            if end_word {
                t.end_word();
            } else {
                t.reset();
            }
        }
    }
}

#[test]
fn a_sentence_goes_on_across_words_ended_one_by_one() {
    let dir = TempDir::new("runs-end-word");
    let store = open(&dir.learned());
    for (end_word, expected) in [(true, "toi đi học "), (false, "toi di hoc ")] {
        let mut text = String::new();
        type_word_by_word(&mut guessing(&store), &mut text, "toi di hoc ", end_word);
        assert_eq!(text, expected, "end_word: {end_word}");
    }
}

#[test]
fn rebuilding_the_word_being_typed_keeps_the_sentence() {
    let dir = TempDir::new("runs-rebuild");
    let store = open(&dir.learned());
    for (reset, expected) in [(false, "toi đi học "), (true, "toi di học ")] {
        let mut t = guessing(&store);
        let mut text = String::new();
        type_word_by_word(&mut t, &mut text, "toi dix", true);
        // Backspace inside the word, which the front end replays by rebuilding it.
        if reset {
            t.reset();
        }
        t.rebuild("di");
        assert_eq!(t.preedit(), "di");
        type_word_by_word(&mut t, &mut text, " hoc ", true);
        assert_eq!(text, expected, "reset: {reset}");
    }
}

#[test]
fn a_peek_tells_what_guessing_would_change() {
    let dir = TempDir::new("runs-peek");
    let store = open(&dir.learned());
    for end_word in [true, false] {
        let mut t = guessing(&store);
        let mut text = String::new();
        for c in "toi di hoc ".chars() {
            let peek = t.peek(key_of(c));
            assert_eq!(t.take_change(), None, "the peek changed nothing");
            if text == "toi " && t.preedit() == "di" {
                assert_eq!(peek.change, Some(("di ".into(), "đi ".into())));
            }
            t.key(key_of(c));
            text += &t.take_commit();
            let change = t.take_change();
            assert_eq!(peek.change, change, "at {c:?}, end_word: {end_word}");
            if let Some((old, new)) = change {
                text.truncate(text.len() - old.len());
                text += &new;
            }
            if c == ' ' && end_word {
                t.end_word();
            }
        }
        assert_eq!(text, "toi đi học ", "end_word: {end_word}");
    }
}

#[test]
fn a_dropped_edit_teaches_no_guess() {
    for dropped in [false, true] {
        let dir = TempDir::new("runs-dropped");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = guessing(&store);
        assert_eq!(field(&mut t, "toi go phim."), "toi gõ phím.");
        if dropped {
            t.edit_dropped();
        }
        t.reset();
        // Guesses left alone are learned once the next sentence ends by typing.
        field(&mut t, "toi ban.");
        let learned = times_learned(&store, "gõ");
        assert_eq!(learned, u64::from(!dropped), "dropped: {dropped}");
    }
}

#[test]
fn plain_words_count_only_where_asked() {
    // Off set before the store and after it.
    for (counting, before_store) in [(true, false), (false, true), (false, false)] {
        let dir = TempDir::new("runs-plain");
        let store = open(&dir.learned());
        store.set_learning(true);
        for _ in 0..3 {
            let mut t = telex();
            if before_store {
                t.set_counting_plain_words(counting);
            }
            t.set_store(Some(&store));
            if !before_store {
                t.set_counting_plain_words(counting);
            }
            assert_eq!(field(&mut t, "vscode."), "vscode.");
        }
        let learned = times_learned(&store, "vscode") > 0;
        assert_eq!(learned, counting, "before the store: {before_store}");
    }
}

/// Types `toi di `, whose `đi ` the field then may not show.
fn type_toi_di(t: &mut Typing, dropped: bool) {
    assert_eq!(typed(t, "toi di "), "toi di ");
    assert_eq!(t.take_change(), Some(("di ".into(), "đi ".into())));
    if dropped {
        t.edit_dropped();
    }
}

#[test]
fn a_legacy_charset_puts_no_guess_back() {
    let dir = TempDir::new("runs-legacy-undo");
    let store = open(&dir.learned());
    let settings = Settings {
        output_charset: "TCVN3 (ABC)".to_string(),
        ..Settings::default()
    };
    let mut t = Typing::new(&settings, &Lists::new(ENGLISH, KEEP));
    t.set_guessing(super::store::marking());
    t.set_store(Some(&store));
    assert_eq!(typed(&mut t, "toi di "), "toi di ");
    assert_eq!(t.take_change(), Some(("di ".into(), "®i ".into())));
    t.end_word();
    assert_eq!(t.undo_fix(), None);

    let mut t = Typing::new(&settings, &Lists::new(ENGLISH, KEEP));
    t.set_store(Some(&store));
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    assert_eq!(typed(&mut t, "truowc s"), "tr\u{ad}¬c ");
    assert!(t.take_change().is_some());
    assert_eq!(t.undo_space_slip(), None);
}

#[test]
fn an_empty_rebuild_keeps_the_sentence_in_every_charset() {
    let dir = TempDir::new("runs-empty-rebuild");
    let store = open(&dir.learned());
    for (charset, hoc) in [
        ("Unicode", "học "),
        ("VIQR", "ho.c "),
        ("TCVN3 (ABC)", "häc "),
    ] {
        let settings = Settings {
            output_charset: charset.to_string(),
            ..Settings::default()
        };
        let mut t = Typing::new(&settings, &Lists::new(ENGLISH, KEEP));
        t.set_guessing(super::store::marking());
        t.set_store(Some(&store));
        typed(&mut t, "toi ddi h");
        // As the Windows front end replays keys after Backspace.
        t.rebuild("");
        typed(&mut t, "hoc ");
        let guessed = t.take_change().map(|(_, new)| new);
        assert_eq!(guessed.as_deref(), Some(hoc), "{charset}");
    }
}

#[test]
fn a_dropped_edit_cannot_be_undone() {
    let dir = TempDir::new("runs-dropped-undo");
    let store = open(&dir.learned());
    for dropped in [false, true] {
        let mut t = guessing(&store);
        type_toi_di(&mut t, dropped);
        t.end_word();
        let expected = (!dropped).then(|| "đi ".to_string());
        assert_eq!(t.undo_fix(), expected, "dropped: {dropped}");
    }
}

#[test]
fn a_dropped_edit_takes_no_word_back() {
    let dir = TempDir::new("runs-dropped-take-back");
    let store = open(&dir.learned());
    for dropped in [false, true] {
        let mut t = guessing(&store);
        assert_eq!(typed(&mut t, "toi dafgz"), "toi ");
        t.set_drop_kept_tail(true);
        assert_eq!(typed(&mut t, " "), "dang ");
        assert_eq!(t.take_change(), Some(("dang ".into(), "đang ".into())));
        if dropped {
            t.edit_dropped();
        }
        let expected = (!dropped).then(|| "đang ".to_string());
        assert_eq!(t.take_back_word(), expected, "dropped: {dropped}");
    }
}

#[test]
fn a_dropped_edit_takes_no_pick_back() {
    let dir = TempDir::new("runs-dropped-pick");
    let tiny = include_bytes!("../../engine/tiny.timsen").to_vec();
    let store = Store::open(tiny, &[], dir.learned()).unwrap();
    for dropped in [false, true] {
        let mut t = guessing(&store);
        t.set_suggesting(true);
        t.engine.spell_check_with_dicts = false;
        // The pick then changes the word before it.
        t.engine.set_whole_run(true);
        assert_eq!(field(&mut t, "ta. goz ph"), "ta. goz ");
        let offered = t.suggestions();
        let i = offered.iter().position(|w| w == "phím");
        assert!(t.pick(i.unwrap_or(usize::MAX)), "{offered:?}");
        assert_eq!(t.take_commit(), "phím ");
        assert_eq!(
            t.take_change(),
            Some(("goz phím ".into(), "gõ phím ".into()))
        );
        if dropped {
            t.edit_dropped();
        }
        let expected = (!dropped).then(|| "phím ".to_string());
        assert_eq!(t.take_back_pick(), expected, "dropped: {dropped}");
    }
}

#[test]
fn a_dropped_edit_leaves_the_next_change_on_the_words_shown() {
    let dir = TempDir::new("runs-dropped-next");
    let store = open(&dir.learned());
    for dropped in [false, true] {
        let mut t = guessing(&store);
        let mut text = typed(&mut t, "ta dong ");
        assert_eq!(t.take_change(), Some(("dong ".into(), "đồng ".into())));
        if dropped {
            t.edit_dropped();
        } else {
            text = "ta đồng ".into();
        }
        let peek = t.peek(Key::Enter);
        t.key(Key::Enter);
        text += &t.take_commit();
        let change = t.take_change();
        assert_eq!(peek.change, change, "dropped: {dropped}");
        // The key after a word's Space may still change it.
        let (old, new) = change.expect("Enter changes the word");
        assert!(text.ends_with(&old), "{text:?} does not end with {old:?}");
        assert_eq!(new, "đông ");
    }
}

#[test]
fn a_dropped_edit_after_no_change_keeps_the_one_before() {
    let dir = TempDir::new("runs-dropped-after-none");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    assert_eq!(field(&mut t, "ta dong "), "ta đồng ");
    assert_eq!(t.take_change(), None);
    t.edit_dropped();
    t.key(Key::Enter);
    let (old, _) = t.take_change().expect("Enter changes the word");
    assert_eq!(old, "đồng ");
}

/// Erases `ohim` right after its Space and types `phims` and Space over it, peeking at that Space.
fn type_over_peeking(t: &mut Typing) {
    assert_eq!(field(t, "ohim "), "ohim ");
    t.reopen_committed("ohim");
    for _ in 0.."ohim".len() {
        t.key(Key::Backspace);
    }
    field(t, "phims");
    t.peek(Key::Char(' '));
    assert_eq!(field(t, " "), "phím ");
}

#[test]
fn a_peek_counts_no_typed_over_word() {
    let dir = TempDir::new("runs-peek-typed-over");
    let store = open(&dir.learned());
    store.set_learning(true);
    let correcting = || {
        let mut t = guessing(&store);
        t.set_correcting(true);
        t
    };
    type_over_peeking(&mut correcting());
    assert_eq!(
        field(&mut correcting(), "ohim "),
        "ohim ",
        "typed over once"
    );
    type_over_peeking(&mut correcting());
    assert_eq!(
        field(&mut correcting(), "ohim "),
        "phím ",
        "typed over twice"
    );
}

#[test]
fn a_peek_teaches_nothing() {
    for real in [false, true] {
        let dir = TempDir::new("runs-peek-teach");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = guessing(&store);
        assert_eq!(field(&mut t, "toi bafn"), "toi ");
        // A full stop ends the sentence, which learns `bàn` as typed with marks.
        if real {
            t.key(Key::Char('.'));
        } else {
            t.peek(Key::Char('.'));
        }
        t.reset();
        assert_eq!(times_learned(&store, "bàn") > 0, real, "real: {real}");
    }
}

#[test]
fn a_whole_run_gives_no_marks_to_a_word_left_plain_once_later_words_come() {
    let dir = TempDir::new("runs-left-plain");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.engine.set_whole_run(true);
    // The words after it read còn, but con was left plain when its Space came.
    assert_eq!(field(&mut t, "Mai con "), "Mai con ");
    let mut text = "Mai con ".to_string();
    for c in "phai di lam⏎".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "Mai con phải đi làm");
}

#[test]
fn a_whole_run_still_changes_a_word_given_marks_once_later_words_come() {
    let dir = TempDir::new("runs-marked-changes");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.engine.set_whole_run(true);
    let mut text = field(&mut t, "Oh chua ");
    assert_eq!(text, "Oh chưa ");
    for c in "oi!⏎".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "Oh chúa ơi!");
}
