// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Space typed one key early or late, so a key of one word lands in the next.

use super::store::{TempDir, open, type_key};
use super::*;

fn fixing(store: &Store) -> Typing {
    let mut t = telex();
    t.set_store(Some(store));
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    t
}

/// Types `keys` as the Linux addon does, letting a word-ending key drop a kept word's tail.
fn type_all(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        t.set_drop_kept_tail(true);
        type_key(t, text, key_of(c));
    }
}

fn typed_with(store: &Store, keys: &str) -> String {
    let mut text = String::new();
    type_all(&mut fixing(store), &mut text, keys);
    text
}

#[test]
fn a_tone_key_after_the_space_goes_back_at_once() {
    let dir = TempDir::new("slip-tone");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    assert_eq!((text.as_str(), t.preedit()), ("trước ", ""));
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "trước đi ");
}

#[test]
fn a_final_consonant_after_the_space_goes_back_at_once() {
    let dir = TempDir::new("slip-final");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "vieej c"), "việc ");
    assert_eq!(typed_with(&store, "vieej clamf "), "việc làm ");
}

#[test]
fn a_hook_after_the_space_goes_back_once_the_next_word_ends() {
    let dir = TempDir::new("slip-hook");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "nguoif wddi "), "người đi ");
}

#[test]
fn a_key_before_the_space_goes_on_once_the_next_word_ends() {
    let dir = TempDir::new("slip-late");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "lamfv ieecj "), "làm việc ");
    assert_eq!(typed_with(&store, "lamfvv ieecj "), "làm việc ");
    let mut t = fixing(&store);
    t.set_slip_fixing(Some(4.0));
    let mut text = String::new();
    type_all(&mut t, &mut text, "lamfv ieecj ");
    assert_eq!(text, "làm việc ", "with slip fixing");
}

#[test]
fn a_key_that_marks_the_word_before_stays_with_it() {
    let dir = TempDir::new("slip-mark-key");
    let store = open(&dir.learned());
    // The e after tienf marks tiền, so it does not begin eng.
    assert_eq!(typed_with(&store, "tienfe ng "), "tiền ng ");
}

#[test]
fn a_key_that_starts_a_word_is_shared_with_the_word_left_wrong() {
    // The key mended the word before at once and still starts the next one.
    let dir = TempDir::new("slip-share");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "truowc sao "), "trước sao ");
    assert_eq!(typed_with(&store, "hieeu rooif "), "hiểu rồi ");
    assert_eq!(typed_with(&store, "truowc sddi "), "trước đi ");
}

#[test]
fn a_key_is_shared_only_when_the_next_word_reads_better_with_it() {
    let dir = TempDir::new("slip-share-weigh");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "ddaas trung leen "), "đất rung lên ");
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "ddaas trung du ");
    assert_eq!(text, "đất trung du ");
}

#[test]
fn a_valid_next_word_keeps_its_letter_without_a_clear_win() {
    let dir = TempDir::new("slip-share-tie");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "truowc suts bongs "), "trước sút bóng ");
    assert_eq!(typed_with(&store, "truowc sau "), "trước sau ");
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc suts bongs ");
    assert_eq!(text, "trước sút bóng ");
}

#[test]
fn a_backspace_inside_the_next_word_keeps_the_key_to_share() {
    let dir = TempDir::new("slip-share-bs");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "hieeu rooik⌫f "), "hiểu rồi ");
}

#[test]
fn a_shared_word_the_field_did_not_take_is_not_learned() {
    let dir = TempDir::new("slip-share-learn");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "hieeu rooif");
    t.key(Key::Char('.'));
    text += &t.take_commit();
    assert!(t.take_change().is_some());
    t.edit_dropped();
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(!kept.contains("rồi"), "{kept:?}");
}

#[test]
fn backspace_after_a_shared_key_leaves_it_to_the_word_before() {
    let dir = TempDir::new("slip-share-undo");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "hieeu ruwngf ");
    let (old, new) = t.undo_space_slip().expect("an undo");
    assert_eq!((old.as_str(), new.as_str()), ("hiểu rừng ", "hiểu ừng "));
}

#[test]
fn without_moving_at_once_a_key_that_starts_a_word_is_shared() {
    let dir = TempDir::new("slip-share-wait");
    let store = open(&dir.learned());
    for (keys, want) in [("truowc sau ", "trước sau "), ("hieeu rooif ", "hiểu rồi ")] {
        let mut t = moving_as_words_end(&store);
        let mut text = String::new();
        type_all(&mut t, &mut text, keys);
        assert_eq!(text, want);
    }
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc sau ");
    let (old, new) = t.undo_space_slip().expect("an undo");
    assert_eq!((old.as_str(), new.as_str()), ("trước sau ", "truowc sau "));
}

#[test]
fn backspace_right_after_the_key_goes_back_puts_both_back() {
    let dir = TempDir::new("slip-undo-now");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    let (old, new) = t.undo_space_slip().expect("an undo");
    assert_eq!((old.as_str(), new.as_str()), ("trước ", "truowc "));
    assert_eq!(t.preedit(), "s");
    text.truncate(text.len() - old.len());
    text += &new;
    // Taken back once, the word stays as typed.
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "truowc sddi ");
}

/// Types `truowc s`, which moves the `s` back at once, and puts it back with Backspace.
fn put_s_back(t: &mut Typing) -> String {
    let mut text = String::new();
    type_all(t, &mut text, "truowc s");
    let (old, new) = t.undo_space_slip().expect("an undo");
    text.truncate(text.len() - old.len());
    text + &new
}

#[test]
fn a_word_started_by_a_key_put_back_stays_under_wide_fixing() {
    let dir = TempDir::new("slip-undo-now-wide");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_wide_fixing(true);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "truowc sddi ");
    // Backspace has no fix to take back.
    assert_eq!(t.undo_fix(), None);
    // The next word is fixed again.
    type_all(&mut t, &mut text, "phmi ");
    assert_eq!(text, "truowc sddi phim ");
    type_all(&mut t, &mut text, "sddi ");
    assert_eq!(text, "truowc sddi phim đi ");
    // Its key holds nothing after the word it began: a space slipped there moves back.
    let mut t = fixing(&store);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddi sawc s");
    assert_eq!((text.as_str(), t.preedit()), ("truowc sddi sắc ", ""));
    // A front end that replays the keys left to Backspace one rebuilds the word they start.
    let mut t = fixing(&store);
    t.set_wide_fixing(true);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddix");
    t.rebuild("");
    type_all(&mut t, &mut text, "sddi ");
    assert_eq!(text, "truowc sddi ");
    // A word that marks itself keeps them, and the words after it read it as typed.
    let mut t = fixing(&store);
    t.set_guessing(super::store::marking());
    t.set_wide_fixing(true);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "oos may ");
    assert_eq!(text, "truowc số may ");
    // Nor does a fix kept from the field lead the next word's guess.
    let mut t = fixing(&store);
    t.set_guessing(super::store::marking());
    t.set_wide_fixing(true);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddi cho ");
    assert_eq!(text, "truowc sddi cho ");
}

#[test]
fn a_word_started_by_a_key_put_back_stays_when_reopened() {
    let dir = TempDir::new("slip-undo-reopen");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_wide_fixing(true);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddi ");
    // Backspace deletes the Space and opens the word again.
    text.truncate(text.len() - "sddi ".len());
    t.reopen_committed("sddi");
    type_all(&mut t, &mut text, " ");
    assert_eq!(text, "truowc sddi ");
}

#[test]
fn a_word_started_by_a_key_put_back_stays_when_rebuilt() {
    let dir = TempDir::new("slip-undo-rebuilt");
    let store = open(&dir.learned());
    // Backspace that the front end applies by rebuilding the word.
    let mut t = fixing(&store);
    t.set_wide_fixing(true);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddix");
    t.rebuild("sddi");
    type_all(&mut t, &mut text, " ");
    assert_eq!(text, "truowc sddi ");
    // A key shown as another letter, as `w` for ư.
    let mut t = typing(Settings {
        w2u: W2uMode::Everywhere,
        ..Settings::default()
    });
    t.set_store(Some(&store));
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    t.set_guessing(super::store::marking());
    let mut text = String::new();
    type_all(&mut t, &mut text, "nguoif w");
    let (old, new) = t.undo_space_slip().expect("an undo");
    text.truncate(text.len() - old.len());
    text += &new;
    type_all(&mut t, &mut text, "ng ");
    assert_eq!(text, "nguoif ưng ");
    text.truncate(text.len() - "ưng ".len());
    t.reopen_committed("ưng");
    type_all(&mut t, &mut text, " ");
    assert_eq!(text, "nguoif ưng ");
}

#[test]
fn a_word_started_by_a_key_put_back_takes_no_key_after_its_space() {
    let dir = TempDir::new("slip-undo-no-move");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "awc s");
    assert_eq!((text.as_str(), t.preedit()), ("truowc sawc ", "s"));
}

#[test]
fn a_key_put_back_holds_only_for_the_word_it_starts() {
    let dir = TempDir::new("slip-undo-other-word");
    let store = open(&dir.learned());
    let fresh = || {
        let mut t = fixing(&store);
        t.set_wide_fixing(true);
        let text = put_s_back(&mut t);
        (t, text)
    };
    // The field rebuilds another word.
    let (mut t, mut text) = fresh();
    t.rebuild("sd");
    type_all(&mut t, &mut text, "di ");
    assert_eq!(text, "truowc đi ");
    // Or the word is emptied and Enter ends it before the next.
    let (mut t, mut text) = fresh();
    t.rebuild("");
    t.key(Key::Enter);
    text += &t.take_commit();
    type_all(&mut t, &mut text, "sddi ");
    assert_eq!(text, "truowc đi ");
    // Or a key the front end keeps, a shortcut or Enter it handles itself, comes first.
    for kept_key in [true, false] {
        let (mut t, mut text) = fresh();
        t.rebuild("");
        if kept_key {
            t.engine.typed_on();
        } else {
            t.engine
                .process_key_event('s' as u32, crate::engine::CONTROL_MASK);
        }
        type_all(&mut t, &mut text, "sddi ");
        assert_eq!(text, "truowc đi ", "typed on: {kept_key}");
    }
}

#[test]
fn a_correction_learned_leaves_a_word_started_by_a_key_put_back() {
    let dir = TempDir::new("slip-undo-correction");
    let store = super::corrections::learning(&dir);
    let mut t = super::corrections::correcting(&store);
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    for _ in 0..2 {
        super::corrections::type_over(&mut t, "sddi", "ddi");
    }
    let mut text = String::new();
    type_all(&mut t, &mut text, "sddi ");
    assert_eq!(text, "đi ");
    let mut text = put_s_back(&mut t);
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "truowc sddi ");
}

/// A field whose front end applies a change only with a commit, as the Linux addon until it
/// moves keys at once.
fn moving_as_words_end(store: &Store) -> Typing {
    let mut t = fixing(store);
    t.engine.space_slip.at_once = false;
    t
}

#[test]
fn without_moving_at_once_the_key_moves_as_the_next_word_ends() {
    let dir = TempDir::new("slip-wait");
    let store = open(&dir.learned());
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    assert_eq!(text, "truowc ");
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "trước đi ");
    let mut text = String::new();
    type_all(&mut moving_as_words_end(&store), &mut text, "nguoif wddi ");
    assert_eq!(text, "người đi ");
}

#[test]
fn backspace_right_after_the_next_word_puts_both_back() {
    let dir = TempDir::new("slip-undo-wait");
    let store = open(&dir.learned());
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "nguoif wddi ");
    let (old, new) = t.undo_space_slip().expect("an undo");
    assert_eq!((old.as_str(), new.as_str()), ("người đi ", "nguoif wddi "));
    assert_eq!(t.preedit(), "");

    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "lamfv ieecj ");
    let (old, new) = t.undo_space_slip().expect("an undo");
    assert_eq!((old.as_str(), new.as_str()), ("làm việc ", "làm ieecj "));
    type_all(&mut t, &mut text, "x");
    assert_eq!(t.undo_space_slip(), None, "after another key");
}

#[test]
fn words_typed_without_marks_stay() {
    let dir = TempDir::new("slip-plain");
    let store = open(&dir.learned());
    for keys in ["biet sao ", "nhieu rau ", "tuan sau ", "dau dau "] {
        assert_eq!(typed_with(&store, keys), keys);
    }
}

#[test]
fn words_typed_right_stay() {
    let dir = TempDir::new("slip-right");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "awn sau "), "ăn sau ");
    assert_eq!(typed_with(&store, "ra xa "), "ra xa ");
    assert_eq!(typed_with(&store, "tooi sex "), "tôi sẽ ");
    // A word before that is right keeps its own marks: tồi đi is not what was typed.
    assert_eq!(typed_with(&store, "tooi fddi "), "tôi fddi ");
}

#[test]
fn english_words_stay() {
    let dir = TempDir::new("slip-english");
    let store = open(&dir.learned());
    for keys in ["to see ", "the sun ", "show me "] {
        assert_eq!(typed_with(&store, keys), keys);
    }
}

#[test]
fn nothing_moves_with_fixing_off() {
    let dir = TempDir::new("slip-off");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_guessing(Guessing {
        fixing: Fixing::Off,
        ..Guessing::default()
    });
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc sddi ");
    assert_eq!(text, "truowc sddi ");
}

#[test]
fn a_move_at_once_the_field_could_not_take_waits_for_the_next_word() {
    let dir = TempDir::new("slip-dropped");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc ");
    t.key(Key::Char('s'));
    text += &t.take_commit();
    assert!(t.take_change().is_some());
    t.edit_dropped();
    assert_eq!((text.as_str(), t.preedit()), ("truowc ", "s"));
    assert_eq!(t.undo_space_slip(), None);
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "trước đi ");
}

#[test]
fn a_macro_the_next_word_expands_stays() {
    let dir = TempDir::new("slip-macro");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_macros(Some(&Macros::new([("ieecj", "X")], false)));
    let mut text = String::new();
    type_all(&mut t, &mut text, "lamfv ieecj ");
    assert_eq!(text, "làm X ");
}

#[test]
fn nothing_moves_where_guesses_change_nothing() {
    let dir = TempDir::new("slip-learn-only");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_guessing(Guessing {
        changes_nothing: true,
        ..Guessing::default()
    });
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc sddi ");
    assert_eq!(text, "truowc sddi ");
}

#[test]
fn a_field_turned_private_cannot_put_a_move_back() {
    let dir = TempDir::new("slip-private");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    t.set_private();
    assert_eq!(t.undo_space_slip(), None);
}

#[test]
fn words_put_back_stay_as_typed() {
    let dir = TempDir::new("slip-undo-guess");
    let store = open(&dir.learned());
    let mut t = moving_as_words_end(&store);
    t.set_guessing(Guessing {
        fixing: Fixing::Strong,
        ..Guessing::default()
    });
    t.set_wide_fixing(true);
    let mut text = String::new();
    type_all(&mut t, &mut text, "hoom truowc sddi ");
    let (old, new) = t.undo_space_slip().expect("an undo");
    assert!(text.ends_with(&old), "{text:?} {old:?}");
    text.truncate(text.len() - old.len());
    text += &new;
    type_all(&mut t, &mut text, "a ");
    assert!(text.ends_with("sddi a "), "{text:?}");
}

#[test]
fn a_macro_the_key_may_start_waits_for_the_word() {
    let dir = TempDir::new("slip-macro-start");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_macros(Some(&Macros::new([("sddi", "CUSTOM")], false)));
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc sddi ");
    assert_eq!(text, "truowc CUSTOM ");
}

#[test]
fn settings_changed_since_a_move_cannot_put_it_back() {
    let dir = TempDir::new("slip-settings");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    t.set_guessing(Guessing {
        changes_nothing: true,
        ..Guessing::default()
    });
    assert_eq!(t.undo_space_slip(), None);
}

#[test]
fn rebuilding_the_preedit_ends_the_undo() {
    let dir = TempDir::new("slip-rebuild");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    t.rebuild("test");
    assert_eq!(t.undo_space_slip(), None);
}

#[test]
fn a_chat_abbreviation_the_key_may_start_waits_for_the_word() {
    let dir = TempDir::new("slip-shorthand");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_shorthand(Some(&ChatShorthand::open(None)));
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc sx ");
    assert_eq!(text, "truowc sản xuất ");
}

#[test]
fn setting_the_same_store_again_keeps_the_undo() {
    let dir = TempDir::new("slip-same-store");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    t.set_store(Some(&store));
    assert!(t.undo_space_slip().is_some());
}

#[test]
fn moving_is_off_by_default() {
    let dir = TempDir::new("slip-default");
    let store = open(&dir.learned());
    let mut t = telex();
    t.set_store(Some(&store));
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    assert_eq!((text.as_str(), t.preedit()), ("truowc ", "s"));
    type_all(&mut t, &mut text, "ddi ");
    assert_eq!(text, "truowc sddi ");
}

#[test]
fn a_settings_change_still_lets_a_dropped_move_put_the_key_back() {
    let dir = TempDir::new("slip-drop-after-settings");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc ");
    t.key(Key::Char('s'));
    text += &t.take_commit();
    assert!(t.take_change().is_some());
    t.set_suggesting(true);
    t.edit_dropped();
    assert_eq!((text.as_str(), t.preedit()), ("truowc ", "s"));
}

#[test]
fn turning_moves_at_once_off_ends_the_undo() {
    let dir = TempDir::new("slip-at-once-off");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    t.set_moving_keys_at_once(false);
    assert_eq!(t.undo_space_slip(), None);
}

#[test]
fn a_word_picked_after_a_move_ends_the_undo() {
    let dir = TempDir::new("slip-pick");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_suggesting(true);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc s");
    assert!(!t.suggestions().is_empty(), "nothing offered");
    assert!(t.pick(0));
    assert_eq!(t.undo_space_slip(), None);
}

#[test]
fn a_dropped_move_keeps_moves_turned_off_since() {
    let dir = TempDir::new("slip-drop-off");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "truowc ");
    t.key(Key::Char('s'));
    text += &t.take_commit();
    assert!(t.take_change().is_some());
    t.set_moving_slipped_keys(false);
    t.edit_dropped();
    type_all(&mut t, &mut text, "ddi truowc s");
    assert_eq!((text.as_str(), t.preedit()), ("truowc sddi truowc ", "s"));
}

#[test]
fn a_word_that_only_lacks_a_mark_keeps_its_first_key() {
    let dir = TempDir::new("slip-unmarked");
    let store = open(&dir.learned());
    // Both words stay as typed, as with no move.
    assert_eq!(typed_with(&store, "hieeu rooi "), "hieeu rooi ");
    assert_eq!(typed_with(&store, "hieeu rooik⌫ "), "hieeu rooi ");
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "hieeu rooi ");
    assert_eq!(text, "hieeu rooi ");
}

#[test]
fn wide_fixing_leaves_a_word_that_only_lacks_its_tone() {
    // Guessing hiệu would leave no tone for the r that comes after the Space.
    let dir = TempDir::new("slip-unmarked-wide");
    let store = open(&dir.learned());
    let wide = |keys: &str| {
        let mut t = fixing(&store);
        t.set_wide_fixing(true);
        let mut text = String::new();
        type_all(&mut t, &mut text, keys);
        text
    };
    assert_eq!(wide("hieeu rooi "), "hieeu rooi ");
    assert_eq!(wide("hieeu rooif "), "hiểu rồi ");
    // A word in a later sentence is its own: a tone typed in it is still fixed.
    assert_eq!(wide("hieeuk "), "hiệu ");
    assert_eq!(wide("hieeu. hieeuk "), "hieeu. hiệu ");
    // Backspace has no fix to take back.
    let mut t = fixing(&store);
    t.set_wide_fixing(true);
    type_all(&mut t, &mut String::new(), "hieeu ");
    assert_eq!(t.undo_fix(), None);
    // A touch that names the tone key fixes the word.
    let mut t = fixing(&store);
    t.set_wide_fixing(true);
    let mut text = String::new();
    for (i, c) in "hieue ".chars().enumerate() {
        t.set_drop_kept_tail(true);
        match i {
            4 => t.key_tapped(key_of(c), &[('r', 0.5)]),
            _ => t.key(key_of(c)),
        };
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    assert_eq!(text, "hiểu ");
}

#[test]
fn a_word_with_a_tone_still_gives_its_first_key_back() {
    let dir = TempDir::new("slip-toned");
    let store = open(&dir.learned());
    assert_eq!(typed_with(&store, "vieej cowr nhaf "), "việc ở nhà ");
    // sem could be sém and sy sỹ, but the words the move leaves read better.
    for (keys, want) in [
        ("ddi truowc sem ", "đi trước em "),
        ("beenhj vieenj quooc sy ", "bệnh viện quốc y "),
    ] {
        assert_eq!(typed_with(&store, keys), want);
        let mut t = moving_as_words_end(&store);
        let mut text = String::new();
        type_all(&mut t, &mut text, keys);
        assert_eq!(text, want);
    }
    let mut t = moving_as_words_end(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "vieecjh ay ");
    assert_eq!(text, "việc hay ");
}

#[test]
fn a_word_given_its_key_back_keeps_macros_and_digits() {
    let dir = TempDir::new("slip-give-back");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    t.set_macros(Some(&Macros::new([("ôi", "CUSTOM")], false)));
    let mut text = String::new();
    type_all(&mut t, &mut text, "hieeu rooi ");
    assert_eq!(text, "hiểu CUSTOM ");
    let mut t = fixing(&store);
    t.set_macros(Some(&Macros::new([("zzz", "Z")], false)));
    let mut text = String::new();
    type_all(&mut t, &mut text, "hieeu rooi1⌫f ");
    assert_eq!(text, "hiểu rồi ");
}

#[test]
fn a_word_given_its_key_back_comes_back_as_typed() {
    let dir = TempDir::new("slip-give-back-macro");
    let store = open(&dir.learned());
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "hieeu r");
    t.set_macros(Some(&Macros::new([("hiêu", "HIEEU")], false)));
    type_all(&mut t, &mut text, "ooi ");
    assert_eq!(text, "hiểu ôi ");
}

#[test]
fn a_dropped_give_back_learns_nothing() {
    let dir = TempDir::new("slip-give-back-dry");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = fixing(&store);
    let mut text = String::new();
    type_all(&mut t, &mut text, "tooi hieeu r");
    t.set_macros(Some(&Macros::new([("hiêu", "CUSTOM.")], false)));
    type_all(&mut t, &mut text, "ooi.");
    let count = |w: &str| {
        store
            .0
            .dictionary
            .lock()
            .unwrap()
            .snapshot()
            .learned_count(w)
    };
    assert_eq!(count("tôi"), 1);
}

#[test]
fn a_word_started_by_a_key_put_back_is_learned_as_typed() {
    let dir = TempDir::new("slip-undo-now-learned");
    let store = open(&dir.learned());
    store.set_learning(true);
    for _ in 0..10 {
        let mut t = fixing(&store);
        t.set_wide_fixing(true);
        let mut text = put_s_back(&mut t);
        type_all(&mut t, &mut text, "alumi toio yeue banj. ");
        assert_eq!(text, "truowc salumi tôi yêu bạn. ");
    }
    let mut saved = Vec::new();
    store.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
    let saved = String::from_utf8(saved).unwrap();
    assert!(saved.lines().any(|l| l.ends_with("\tsalumi")), "{saved}");
}

#[test]
fn the_end_of_a_word_is_not_taken_for_a_whole_one() {
    let dir = TempDir::new("slip-ends");
    let store = open(&dir.learned());
    for (keys, words) in [
        ("raatst ieecs ", "rất tiếc "),
        ("lafl uoon ", "là luôn "),
        ("raatsq uaan ", "rất quân "),
    ] {
        assert_eq!(typed_with(&store, keys), words, "{keys}");
    }
    let mut t = typing(Settings {
        short_onsets: true,
        ..Settings::default()
    });
    t.set_store(Some(&store));
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(true);
    let mut text = String::new();
    type_all(&mut t, &mut text, "cosq yeenf ");
    assert_eq!(text, "có quyền ");
}
