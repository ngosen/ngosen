// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::*;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

fn table() -> Vec<u8> {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
    TABLE.get_or_init(|| std::fs::read(path).unwrap()).clone()
}

/// A directory of its own, removed when the test ends.
pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("ngosen-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub(super) fn learned(&self) -> PathBuf {
        self.0.join("learned")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn open(path: &Path) -> Store {
    Store::open(table(), &[], path).unwrap()
}

/// Types `key` into a field holding `text`, applying the commit and Đoán dấu's change.
pub(super) fn type_key(t: &mut Typing, text: &mut String, key: Key) {
    t.key(key);
    *text += &t.take_commit();
    if let Some((old, new)) = t.take_change() {
        assert!(text.ends_with(&old), "{text:?} does not end with {old:?}");
        text.truncate(text.len() - old.len());
        *text += &new;
    }
}

/// Types `keys` into an empty field and returns its text.
pub(super) fn field(t: &mut Typing, keys: &str) -> String {
    let mut text = String::new();
    for c in keys.chars() {
        type_key(t, &mut text, key_of(c));
    }
    text
}

/// Đoán dấu with marks added, which these tests were written for; the default adds none.
pub(super) fn marking() -> Guessing {
    Guessing {
        adds_marks: true,
        ..Guessing::default()
    }
}

pub(super) fn guessing(store: &Store) -> Typing {
    let mut t = telex();
    t.set_guessing(marking());
    t.set_store(Some(store));
    t
}

/// The marks the personal dictionary alone gives `bàn` after `tôi`, learned or not.
pub(super) fn learned_ban(store: &Store) -> String {
    let personal = (store.0.dictionary.lock().unwrap()).snapshot();
    personal.restore(&["toi", "ban", "banh", "mi"], timsen::ToneStyle::New)[1].clone()
}

/// Types `bàn` after `tôi` often enough to outweigh the table.
pub(super) fn teach_ban(store: &Store) {
    for _ in 0..3 {
        // A sentence ends at the full stop, which is when its words are learned.
        let text = field(&mut guessing(store), "toi bafn banhs mif. ");
        assert_eq!(text, "toi bàn bánh mì. ");
    }
}

#[test]
fn guesses_marks_for_the_word_just_ended() {
    let dir = TempDir::new("guess");
    let store = open(&dir.learned());
    // Nothing comes before the first word, so it keeps no marks, as on Linux.
    assert_eq!(field(&mut guessing(&store), "toi di hoc "), "toi đi học ");
    assert_eq!(field(&mut telex(), "toi di hoc "), "toi di hoc ");
}

#[test]
fn the_first_word_gets_marks_where_asked() {
    let dir = TempDir::new("first-marked");
    let store = open(&dir.learned());
    for (first_word_marked, toi, khong) in [
        (false, "toi đi học ", "Khong biết "),
        (true, "tôi đi học ", "Không biết "),
    ] {
        let typed = |keys| {
            let mut t = guessing(&store);
            t.set_guessing(Guessing {
                first_word_marked,
                ..marking()
            });
            field(&mut t, keys)
        };
        assert_eq!(
            typed("toi di hoc "),
            toi,
            "first word marked: {first_word_marked}"
        );
        assert_eq!(
            typed("Khong biet "),
            khong,
            "first word marked: {first_word_marked}"
        );
    }
}

#[test]
fn never_changes_a_word_before_the_last() {
    let dir = TempDir::new("reach");
    let store = open(&dir.learned());
    // Across the whole sentence, `này` would fix `phmi` to `phim`.
    assert_eq!(field(&mut guessing(&store), "phmi nay "), "phmi này ");
    // The last word can still change when the sentence ends after its Space.
    assert_eq!(field(&mut guessing(&store), "ta ban ."), "ta bản .");
    // A number is a word of its own, so the one before stays.
    assert_eq!(field(&mut guessing(&store), "ta de 2026 "), "ta để 2026 ");
}

#[test]
fn a_digit_right_after_a_committed_word_is_part_of_it() {
    let dir = TempDir::new("glued");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let mut text = field(&mut t, "ta ban");
    t.commit_word();
    text += &t.take_commit();
    for c in "2 ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "ta bản2 ");
}

#[test]
fn a_long_sentence_keeps_its_earlier_words_when_it_rolls_over() {
    let dir = TempDir::new("rollover");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    for c in "a ".repeat(198).chars() {
        t.key(Key::Char(c));
        t.take_commit();
        if let Some((old, _)) = t.take_change() {
            assert!(!old.trim_end().contains(' '), "changed {old:?}");
        }
    }
    // The run fills up here, and its last word is no longer the last one typed.
    assert_eq!(field(&mut t, "ta de hoc "), "ta để học ");
}

#[test]
fn a_failed_side_file_still_saves_the_dictionary() {
    let dir = TempDir::new("side");
    let store = open(&dir.learned());
    store.set_learning(true);
    teach_ban(&store);
    std::fs::create_dir(dir.0.join("learned.recent")).unwrap();
    assert!(store.save_and_wait().is_err());
    assert_eq!(learned_ban(&open(&dir.learned())), "bàn");
}

#[test]
fn stops_without_a_store_or_in_a_private_field() {
    let dir = TempDir::new("stop");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.set_store(None);
    assert_eq!(field(&mut t, "toi di hoc "), "toi di hoc ");
    let mut t = guessing(&store);
    t.set_private();
    assert_eq!(field(&mut t, "toi di hoc "), "toi di hoc ");
    let before = learned_ban(&store);
    store.set_learning(true);
    for _ in 0..3 {
        let mut t = telex();
        t.set_private();
        t.set_store(Some(&store));
        assert_eq!(field(&mut t, "toi di hoc "), "toi di hoc ");
        assert_eq!(field(&mut t, "toi bafn banhs mif. "), "toi bàn bánh mì. ");
    }
    assert_eq!(learned_ban(&store), before);
}

#[test]
fn learns_only_when_asked_and_keeps_it_on_the_disk() {
    let dir = TempDir::new("learn");
    let store = open(&dir.learned());
    let before = learned_ban(&store);
    assert_ne!(before, "bàn");
    teach_ban(&store);
    assert_eq!(learned_ban(&store), before);
    store.save_and_wait().unwrap();
    assert!(!dir.learned().exists());
    store.set_learning(true);
    teach_ban(&store);
    assert_eq!(learned_ban(&store), "bàn");
    store.save_and_wait().unwrap();
    assert_eq!(learned_ban(&open(&dir.learned())), "bàn");
}

#[test]
fn forgets_in_memory_and_on_the_disk() {
    let dir = TempDir::new("forget");
    let store = open(&dir.learned());
    let before = learned_ban(&store);
    store.set_learning(true);
    teach_ban(&store);
    store.save_and_wait().unwrap();
    assert_eq!(learned_ban(&open(&dir.learned())), "bàn");
    store.forget().unwrap();
    assert_eq!(learned_ban(&store), before);
    assert_eq!(learned_ban(&open(&dir.learned())), before);
}

#[test]
fn a_bad_table_does_not_open_and_a_bad_file_is_told() {
    let dir = TempDir::new("bad");
    assert!(Store::open(b"not a table".to_vec(), &[], dir.learned()).is_err());
    // A directory would be moved aside whole by `forget`.
    assert!(Store::open(table(), &[], &dir.0).is_err());
    std::fs::write(dir.learned(), "not a dictionary").unwrap();
    let store = open(&dir.learned());
    assert!(store.problem().is_some());
    // An unreadable file is set aside, never written over by a save.
    store.set_learning(true);
    teach_ban(&store);
    assert!(store.save_and_wait().is_err());
    assert_eq!(std::fs::read(dir.learned()).unwrap(), b"not a dictionary");
}

#[test]
fn a_bad_shared_table_is_refused_like_a_bad_own_one() {
    let dir = TempDir::new("bad-shared");
    let mut cut = table();
    cut.truncate(cut.len() / 2);
    for bad in [b"not a table".to_vec(), cut] {
        let own = Store::open(bad.clone(), &[], dir.learned()).err();
        let shared = Store::open_shared(Arc::new(bad), &[], dir.learned()).err();
        assert!(own.is_some());
        assert_eq!(own, shared);
    }
    assert!(Store::open_shared(Arc::new(table()), &[], &dir.0).is_err());
}

/// Types `keys` one at a time into fields on both stores, which must show and offer the same.
fn type_alike(own: &Store, shared: &Store, keys: &str) -> String {
    let (mut a, mut b) = (suggesting(own), suggesting(shared));
    let (mut text_a, mut text_b) = (String::new(), String::new());
    for c in keys.chars() {
        type_key(&mut a, &mut text_a, key_of(c));
        type_key(&mut b, &mut text_b, key_of(c));
        assert_eq!((&text_a, a.preedit()), (&text_b, b.preedit()), "{keys}");
        assert_eq!(a.suggestions(), b.suggestions(), "{keys}");
    }
    text_a
}

#[test]
fn a_store_on_shared_bytes_guesses_and_offers_like_one_of_its_own() {
    let dir = TempDir::new("shared");
    let names = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../data/diacritics.names"
    ))
    .unwrap();
    let own = Store::open(table(), &names, dir.0.join("own")).unwrap();
    let shared = Store::open_shared(Arc::new(table()), &names, dir.0.join("shared")).unwrap();
    assert_eq!(type_alike(&own, &shared, "toi di hoc "), "toi đi học ");
    assert_eq!(type_alike(&own, &shared, "phmi nay "), "phmi này ");
    for keys in [
        "toi hoc tieng vie",
        "ta de 2026 ",
        "chung toi rat vui duoc gap ban. ",
        "anh nguyen van an o ha noi ",
    ] {
        type_alike(&own, &shared, keys);
    }
    let mut t = suggesting(&shared);
    field(&mut t, "toi hoc tieng vie");
    assert!(t.suggestions().contains(&"việt".to_string()));
}

#[test]
fn a_shared_store_reads_the_table_it_was_given() {
    let dir = TempDir::new("given");
    let tiny = include_bytes!("../../engine/tiny.timsen").to_vec();
    let own = Store::open(tiny.clone(), &[], dir.0.join("own")).unwrap();
    let shared = Store::open_shared(Arc::new(tiny), &[], dir.0.join("shared")).unwrap();
    // The shipped table gives `bản` here, and other words after `có`.
    assert_eq!(type_alike(&own, &shared, "ta ban ."), "ta bạn .");
    type_alike(&own, &shared, "nha ta co ");
}

#[test]
fn a_shared_store_keeps_the_owner_until_it_is_dropped() {
    let dir = TempDir::new("owner");
    let owner = Arc::new(table());
    let weak = Arc::downgrade(&owner);
    let store = Store::open_shared(owner, &[], dir.learned()).unwrap();
    assert_eq!(field(&mut guessing(&store), "toi di hoc "), "toi đi học ");
    assert!(weak.upgrade().is_some(), "the store let go of its table");
    drop(store);
    assert!(
        weak.upgrade().is_none(),
        "the dropped store still holds its table"
    );
}

#[test]
fn a_background_save_never_waits_for_another_save() {
    let dir = TempDir::new("busy");
    let store = open(&dir.learned());
    store.set_learning(true);
    teach_ban(&store);
    // As while another clone waits for its save or forgets.
    let busy = store.0.saving.lock().unwrap();
    let (sent, got) = std::sync::mpsc::channel();
    let typing_thread = store.clone();
    std::thread::spawn(move || sent.send(typing_thread.save()).unwrap());
    let saved = got.recv_timeout(std::time::Duration::from_secs(2));
    drop(busy);
    assert_eq!(saved, Ok(false));
}

#[test]
fn a_save_that_fails_is_told() {
    let dir = TempDir::new("unsaved");
    let store = open(&dir.learned());
    store.set_learning(true);
    teach_ban(&store);
    // Nothing can be written where a directory stands.
    std::fs::create_dir(dir.learned()).unwrap();
    assert!(store.save_and_wait().is_err());
}

#[test]
fn peeking_changes_nothing_the_store_does() {
    let dir = TempDir::new("peek");
    let store = open(&dir.learned());
    store.set_learning(true);
    let (mut asked, mut left) = (guessing(&store), guessing(&store));
    let (mut asked_text, mut left_text) = (String::new(), String::new());
    for c in "toi bafn banhs mif. toi di hoc ".chars() {
        let key = key_of(c);
        asked.peek(Key::Char(' '));
        let peek = asked.peek(key);
        type_key(&mut asked, &mut asked_text, key);
        type_key(&mut left, &mut left_text, key);
        // Đoán dấu changes words only as they end, so the word being typed shows as peeked.
        assert_eq!(peek.preedit, asked.preedit(), "at {c:?}");
    }
    assert_eq!(asked_text, "toi bàn bánh mì. toi đi học ");
    assert_eq!(asked_text, left_text);
    assert_eq!(learned_ban(&store), "bàn");
}

#[test]
fn setting_the_same_store_again_keeps_the_sentence() {
    let dir = TempDir::new("again");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let mut text = field(&mut t, "toi ");
    t.set_store(Some(&store.clone()));
    for c in "di hoc ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "toi đi học ");
}

#[test]
fn a_forgotten_sentence_no_longer_shapes_the_next_word() {
    let dir = TempDir::new("forgot");
    let store = open(&dir.learned());
    // With neither the English lists nor restoring, only the words before can keep `test` as typed.
    let plain = || {
        let settings = Settings {
            restore_non_vietnamese: false,
            ..Settings::default()
        };
        let mut t = Typing::new(&settings, &Lists::new("", ""));
        t.set_guessing(marking());
        t.set_store(Some(&store));
        t
    };
    assert_eq!(field(&mut plain(), "test "), "tét ");
    assert_eq!(field(&mut plain(), "vieets test "), "viết test ");
    for set_again in [false, true] {
        let mut t = plain();
        field(&mut t, "vieets ");
        store.forget().unwrap();
        if set_again {
            t.set_store(Some(&store));
        }
        assert_eq!(field(&mut t, "test "), "tét ", "set again: {set_again}");
    }
    // A sentence begun after the forget is kept when the store is set again.
    let mut t = plain();
    store.forget().unwrap();
    let mut text = field(&mut t, "toi ");
    t.set_store(Some(&store));
    for c in "di hoc ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "toi đi học ");
}

#[test]
fn a_word_open_across_a_forget_is_not_learned() {
    let dir = TempDir::new("open-forget");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = guessing(&store);
    let mut text = field(&mut t, "toi bafn banhs mif");
    store.forget().unwrap();
    for c in ". ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(!kept.contains("mì"), "{kept:?}");
}

#[test]
fn a_fix_pending_at_a_forget_still_applies() {
    let dir = TempDir::new("forget-fix");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = guessing(&store);
    let mut text = field(&mut t, "lmaf");
    store.forget().unwrap();
    type_key(&mut t, &mut text, Key::Enter);
    assert_eq!(text, "làm");
}

#[test]
fn a_word_rebuilt_after_a_forget_is_learned() {
    let dir = TempDir::new("forget-rebuilt");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = guessing(&store);
    let mut text = String::new();
    // Enter on an empty field opens no word.
    type_key(&mut t, &mut text, Key::Enter);
    store.forget().unwrap();
    t.rebuild("v");
    for c in "ieets. ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(kept.contains("viết"), "{kept:?}");
}

#[test]
fn a_word_after_a_digit_typed_before_a_forget_is_learned() {
    let dir = TempDir::new("forget-digit");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = guessing(&store);
    t.set_macros(Some(&Macros::new([("vn", "Việt Nam")], true)));
    let mut text = field(&mut t, "1");
    store.forget().unwrap();
    for c in "vieets. ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(kept.contains("viết"), "{text:?} {kept:?}");
}

#[test]
fn a_word_typed_after_a_pick_taken_back_is_learned() {
    let dir = TempDir::new("forget-take-back");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "vie");
    store.forget().unwrap();
    pick_into(&mut t, &mut text, "việt");
    assert!(t.take_back_pick().is_some());
    for _ in 0..3 {
        t.key(Key::Backspace);
    }
    for c in "mif. ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(kept.contains("mì"), "{kept:?}");
}

#[test]
fn a_pick_taken_back_after_a_forget_is_still_not_learned() {
    let dir = TempDir::new("forget-reopen");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "vie");
    store.forget().unwrap();
    pick_into(&mut t, &mut text, "việt");
    assert!(t.take_back_pick().is_some());
    for c in "ts. ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(!kept.contains("viết"), "{kept:?}");
}

#[test]
fn a_pick_made_before_a_forget_and_taken_back_after_it_is_not_learned() {
    let dir = TempDir::new("forget-old-pick");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "vie");
    pick_into(&mut t, &mut text, "việt");
    store.forget().unwrap();
    assert!(t.take_back_pick().is_some());
    for c in "ts. ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(!kept.contains("viết"), "{kept:?}");
}

fn keys(text: &str) -> Vec<Key> {
    text.chars().map(key_of).collect()
}

#[test]
fn rank_keys_weighs_the_words_each_key_would_begin() {
    let dir = TempDir::new("rank");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    field(&mut t, "bafn ");
    // After `bàn`, `phím` and its kind make `p` far likelier than `o` or `q`.
    let [p, o, q] = t.rank_keys(&keys("poq"), true)[..] else {
        panic!()
    };
    assert!(p > 5.0 * o && o > q && q > 0.0, "{p} {o} {q}");
    // Within a word, a key no word grows from scores 0. Space weighs the rare word `vie` it ends.
    let mut t = guessing(&store);
    field(&mut t, "vie");
    let [tee, que, space] = t.rank_keys(&keys("tq "), true)[..] else {
        panic!()
    };
    assert!(
        tee > 100.0 * space && que == 0.0 && space > 0.0,
        "{tee} {que} {space}"
    );
    assert_eq!(t.preedit(), "vie", "trying keys types nothing");
    assert_eq!(telex().rank_keys(&keys("ab"), true), [0.0, 0.0], "no store");
}

#[test]
fn rank_keys_starts_from_the_word_shown() {
    let dir = TempDir::new("rank-live");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let mut text = field(&mut t, "vieets test");
    type_key(&mut t, &mut text, Key::Backspace);
    type_key(&mut t, &mut text, Key::Backspace);
    assert_eq!(t.preedit(), "te");
    assert!(t.rank_keys(&keys("n"), true)[0] > 0.0, "ten");
    // Shown as typed, `tes` still composes `té`, which `e` makes `tế`.
    let mut t = guessing(&store);
    field(&mut t, "vieets tes");
    assert_eq!(t.preedit(), "tes");
    assert!(t.rank_keys(&keys("e"), true)[0] > 0.0, "tết");
    // A number before the word is no part of it, in VNI too, where digits also type marks.
    let vni = Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    };
    for mut t in [guessing(&store), Typing::new(&vni, &Lists::new("", ""))] {
        t.set_guessing(marking());
        t.set_store(Some(&store));
        field(&mut t, "30nga");
        let [y, q] = t.rank_keys(&keys("yq"), true)[..] else {
            panic!()
        };
        assert!(y > q, "{y} {q}");
    }
    // A commit not taken yet is no commit of the key tried.
    let mut t = guessing(&store);
    for c in "bafn ".chars() {
        t.key(key_of(c));
    }
    assert!(t.rank_keys(&keys("p"), true)[0] > 0.0);
}

#[test]
fn rank_keys_tries_keys_on_the_field_as_it_is() {
    let dir = TempDir::new("rank-copy");
    let store = open(&dir.learned());
    // Backspace keeps the keys typed: `tess` then Backspace is `tes`, on its way to `test`.
    let mut t = guessing(&store);
    field(&mut t, "vieets tess⌫");
    let [tee, e] = t.rank_keys(&keys("te"), true)[..] else {
        panic!()
    };
    assert!(tee > e, "{tee} {e}");
}

#[test]
fn rank_keys_weighs_a_tone_mid_word_by_the_word_it_finishes() {
    let dir = TempDir::new("rank-tone");
    let store = open(&dir.learned());
    let score = |typed: &str, keys_tried: &str| {
        let mut t = guessing(&store);
        field(&mut t, typed);
        t.rank_keys(&keys(keys_tried), true)
    };
    // Most typists put the tone last, so a tone mid-word counts for the word it ends (`kí`), not for
    // every word that grows from it (kích, kín…). Taps from the Android keyboard's bench.
    for (typed, meant, tone) in [
        ("chij owi ngoaif kia cos caauf voongf ki", 'a', 's'),
        ("ngoaif trowif lan", 'h', 'j'),
        ("hoom qua em ddeer dda", 'a', 's'),
    ] {
        let [meant_score, tone_score] = score(typed, &format!("{meant}{tone}"))[..] else {
            panic!()
        };
        assert!(
            meant_score > tone_score,
            "{typed} {meant} {meant_score} {tone} {tone_score}"
        );
    }
    // The word a tone ends still counts: `có` after `tôi`.
    assert!(score("tooi co", "s")[0] > 0.0);
}

#[test]
fn rank_keys_keeps_a_tone_typed_after_its_vowel() {
    let dir = TempDir::new("rank-tone-vowel");
    let store = open(&dir.learned());
    // `nguowfi`, `dduowfng`: the tone comes before the last letters, so it finishes no word yet.
    for (typed, tone, next) in [("mootj nguow", 'f', 'c'), ("ddi treen dduow", 'f', 'c')] {
        let mut t = guessing(&store);
        field(&mut t, typed);
        let [tone_score, next_score] = t.rank_keys(&keys(&format!("{tone}{next}")), true)[..]
        else {
            panic!()
        };
        assert!(tone_score > next_score, "{typed} {tone_score} {next_score}");
    }
}

#[test]
fn rank_keys_scores_space_by_the_word_it_ends() {
    let dir = TempDir::new("rank-space");
    let store = open(&dir.learned());
    let score = |guessing_set: Guessing, typed: &str, keys_tried: &str| {
        let mut t = guessing(&store);
        t.set_guessing(guessing_set);
        field(&mut t, typed);
        t.rank_keys(&keys(keys_tried), true)
    };
    let changing = marking;
    // A thumb slips between Space and the letters above it: `là` is done, `muô` is not.
    let [space, n] = score(changing(), "anh aays laf", " n")[..] else {
        panic!()
    };
    assert!(space > 10.0 * n, "{space} {n}");
    let [space, n] = score(changing(), "tooi muoo", " n")[..] else {
        panic!()
    };
    assert!(space == 0.0 && n > 0.0, "{space} {n}");
    // Space counts the word as committed: `co` after `tôi` stays co, so `n` for con wins.
    let kept = Guessing {
        changes_nothing: true,
        ..changing()
    };
    let [space, n] = score(kept, "tooi co", " n")[..] else {
        panic!()
    };
    assert!(n > 10.0 * space, "co stays co: {space} {n}");
    let [space, x] = score(kept, "tooi da", " x")[..] else {
        panic!()
    };
    assert!(x > 1000.0 * space, "đã, not da: {space} {x}");
    // After `tôi` typed with marks, Đoán dấu keeps `co` too; after `toi` it may mark it, so the
    // call has no answer.
    let [space, n] = score(changing(), "tooi co", " n")[..] else {
        panic!()
    };
    assert!(n > 10.0 * space && space > 0.0, "co kept: {space} {n}");
    assert_eq!(score(changing(), "toi co", " n"), [0.0, 0.0]);
    let plain = Guessing {
        plain_words_meant: true,
        ..changing()
    };
    assert!(score(plain, "toi ban", " ")[0] > 0.0, "ban meant plain");
    // `tienf` shows tièn but Space commits tiền, as after `tieenf`.
    let late = score(changing(), "tienf", " ")[0];
    let marked = score(changing(), "tieenf", " ")[0];
    assert!(late > 0.0 && late == marked, "{late} {marked}");
    // Numbers typed before the word are not part of it.
    let [space, n] = score(kept, "30ban", " n")[..] else {
        panic!()
    };
    assert!(space > n && n > 0.0, "{space} {n}");
    assert_eq!(score(changing(), "", " n")[0], 0.0, "no word to end");
}

#[test]
fn rank_keys_has_no_answer_when_space_would_commit_two_words() {
    let dir = TempDir::new("rank-space-two");
    let store = open(&dir.learned());
    let kept = Guessing {
        changes_nothing: true,
        ..marking()
    };
    // `ban` is a word and grows into banh, so only the expansion makes these 0.
    let mut t = guessing(&store);
    t.set_macros(Some(&Macros::new([("ban", "bạn-bè")], true)));
    field(&mut t, "ban");
    assert_eq!(t.rank_keys(&keys(" h"), true), [0.0, 0.0]);
    assert!(t.rank_keys(&keys("h"), true)[0] > 0.0, "Space not tried");
    // Space commits công ty here; `ty` alone would score.
    let mut t = guessing(&store);
    t.set_guessing(kept);
    field(&mut t, "coongty");
    t.set_drop_kept_tail(true);
    assert_eq!(t.rank_keys(&keys(" "), true), [0.0]);
}

#[test]
fn rank_keys_scores_space_by_the_word_a_macro_commits() {
    let dir = TempDir::new("rank-space-macro");
    let store = open(&dir.learned());
    let score = |typed: &str| {
        let mut t = guessing(&store);
        t.set_macros(Some(&Macros::new([("kg", "không!")], true)));
        field(&mut t, typed);
        t.rank_keys(&keys(" "), true)[0]
    };
    let (short, whole) = (score("kg"), score("khoong"));
    assert!(short > 0.0 && short == whole, "{short} {whole}");
}

#[test]
fn rank_keys_scores_only_keys_that_type_a_letter() {
    let dir = TempDir::new("rank-letters");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    field(&mut t, "na");
    let scores = t.rank_keys(&[key_of('m'), Key::Backspace, Key::Enter], true);
    assert!(scores[0] > 0.0 && scores[1..] == [0.0, 0.0], "{scores:?}");
}

#[test]
fn rank_keys_scores_zero_for_a_key_that_changes_a_mark_shown() {
    let dir = TempDir::new("rank-reshape");
    let store = open(&dir.learned());
    let score = |typed: &str, key: char| {
        let mut t = guessing(&store);
        field(&mut t, typed);
        t.rank_keys(&[key_of(key)], true)[0]
    };
    // Someone who typed `w` for ơ, ă or ư hardly means ô, â or u instead, nor another tone.
    for (typed, key) in [
        ("phow", 'o'),
        ("nhawn", 'a'),
        ("muow", 'o'),
        ("dder", 'j'),
        ("cas", 'j'),
        ("vunf", 'z'),
    ] {
        assert_eq!(score(typed, key), 0.0, "{typed} {key}");
    }
    // Adding a mark or a letter is typing on, even where the tone moves (`hó` to `hoá`) or a
    // letter undoes a mark (`xô` to `xoo`).
    for (typed, key) in [
        ("phow", 'i'),
        ("ca", 'a'),
        ("tw", 'r'),
        ("go", 'o'),
        ("hos", 'a'),
        ("nhawn", 's'),
        ("cais xoo", 'o'),
    ] {
        assert!(score(typed, key) > 0.0, "{typed} {key}");
    }
    // Where the keys themselves grow into a word, the field may show them instead: `mạo` + `r` is
    // `major`.
    assert!(score("majo", 'r') > 0.0, "majo r");
    // A tone the field never showed is no mark shown: `is` and `arm` show as typed, on the way
    // to `issue` and `arms`.
    for typed in ["is", "arm"] {
        let mut t = Typing::new(&Settings::default(), &Lists::new(ENGLISH, KEEP));
        t.set_guessing(marking());
        t.set_store(Some(&store));
        field(&mut t, typed);
        assert_eq!(t.preedit(), typed);
        assert!(t.rank_keys(&[key_of('s')], true)[0] > 0.0, "{typed} s");
    }
}

#[test]
fn rank_keys_counts_learned_words_only_where_asked() {
    let dir = TempDir::new("rank-learned");
    let store = open(&dir.learned());
    store.set_learning(true);
    for _ in 0..5 {
        field(&mut guessing(&store), "tooi xeeps. ");
    }
    let mut t = guessing(&store);
    field(&mut t, "tooi ");
    let (with, without) = (
        t.rank_keys(&keys("x"), true)[0],
        t.rank_keys(&keys("x"), false)[0],
    );
    assert!(with > 2.0 * without && without > 0.0, "{with} {without}");
    t.set_private();
    field(&mut t, "tooi ");
    let private = t.rank_keys(&keys("x"), true)[0];
    assert_eq!(
        private,
        t.rank_keys(&keys("x"), false)[0],
        "a private field"
    );
}

#[test]
fn a_word_begun_before_a_forget_and_reopened_from_a_dropped_tail_is_not_learned() {
    for keep_shown in [false, true] {
        let dir = TempDir::new("forget-dropped-tail");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = guessing(&store);
        let mut text = field(&mut t, "toi dduowcjd");
        store.forget().unwrap();
        t.set_drop_kept_tail(true);
        type_key(&mut t, &mut text, key_of(' '));
        assert_eq!(text, "toi được ");
        if keep_shown {
            // The Linux addon and angosen take the dropped word and reopen it themselves.
            let dropped = t.take_dropped_word();
            assert_eq!(dropped, "đượcd");
            t.reopen_committed(&dropped);
            text.truncate(text.len() - "được ".len());
        } else {
            let shown = t.take_back_word().unwrap();
            text.truncate(text.len() - shown.len());
        }
        type_key(&mut t, &mut text, Key::Backspace);
        for c in ". ".chars() {
            type_key(&mut t, &mut text, key_of(c));
        }
        assert_eq!(text, "toi được. ");
        store.save_and_wait().unwrap();
        let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
        assert!(
            !kept.contains("được"),
            "reopened itself: {keep_shown} {kept:?}"
        );
    }
}

/// Space shortens the VNI `mi29` to `mì`, and Backspace reopens it with a digit last, which begins
/// no word.
fn vni_reopened_after_a_forget(store: &Store) -> Typing {
    let vni = Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    };
    let mut t = Typing::new(&vni, &Lists::new(ENGLISH, KEEP));
    t.set_guessing(marking());
    t.set_store(Some(store));
    field(&mut t, "mi29");
    store.forget().unwrap();
    t.set_drop_kept_tail(true);
    assert_eq!(field(&mut t, " "), "mì ");
    assert!(t.take_back_word().is_some());
    assert_eq!(t.preedit(), "mì9");
    t
}

#[test]
fn a_vni_word_reopened_with_a_digit_after_a_forget_is_not_learned() {
    for erased in [false, true] {
        let dir = TempDir::new("forget-vni-reopen");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = vni_reopened_after_a_forget(&store);
        let mut text = String::new();
        if erased {
            // Backspace shows the letters of the same word again.
            type_key(&mut t, &mut text, Key::Backspace);
            assert_eq!(t.preedit(), "mì");
        }
        for c in ". ".chars() {
            type_key(&mut t, &mut text, key_of(c));
        }
        store.save_and_wait().unwrap();
        let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
        assert!(!kept.contains("mì"), "erased: {erased} {text:?} {kept:?}");
    }
}

#[test]
fn a_vni_word_reopened_and_erased_before_a_forget_is_not_learned() {
    let dir = TempDir::new("forget-vni-erase");
    let store = open(&dir.learned());
    store.set_learning(true);
    let vni = Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    };
    let mut t = Typing::new(&vni, &Lists::new(ENGLISH, KEEP));
    t.set_guessing(marking());
    t.set_store(Some(&store));
    let mut text = field(&mut t, "mi29 ");
    assert_eq!(text, "mì9 ");
    t.reopen_committed("mì9");
    text.truncate(text.len() - "mì9 ".len());
    type_key(&mut t, &mut text, Key::Backspace);
    store.forget().unwrap();
    for c in ". ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "mì. ");
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(!kept.contains("mì"), "{kept:?}");
}

#[test]
fn a_word_typed_after_a_reopened_vni_word_is_reset_is_learned() {
    let dir = TempDir::new("forget-vni-reset");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = vni_reopened_after_a_forget(&store);
    t.reset();
    assert_eq!(field(&mut t, "Vie65t. "), "Việt. ");
    store.save_and_wait().unwrap();
    let kept = std::fs::read_to_string(dir.learned()).unwrap_or_default();
    assert!(kept.contains("việt"), "{kept:?}");
}

#[test]
fn a_guess_from_before_a_forget_is_not_given() {
    for set_again in [false, true] {
        let dir = TempDir::new("queued");
        let store = open(&dir.learned());
        store.set_learning(true);
        teach_ban(&store);
        let mut t = guessing(&store);
        for c in "toi ban ".chars() {
            t.key(key_of(c));
        }
        store.forget().unwrap();
        if set_again {
            t.set_store(Some(&store));
        }
        let change = t.take_change();
        assert!(change.is_none(), "set again: {set_again}: {change:?}");
    }
}

fn suggesting(store: &Store) -> Typing {
    let mut t = guessing(store);
    t.set_suggesting(true);
    t
}

#[test]
fn a_syllable_the_dictionary_lacks_is_offered_and_learned_once_picked() {
    let dir = TempDir::new("rule-spelling");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = String::new();
    // nhịnh breaks no spelling rule, but the dictionary lacks it: the box still offers to learn it.
    for c in "nhinhj".chars() {
        t.key(key_of(c));
    }
    assert_eq!(t.preedit(), "nhịnh");
    assert_eq!(t.suggestions().first().map(String::as_str), Some("nhịnh"));
    pick_into(&mut t, &mut text, "nhịnh");
    assert_eq!(text, "nhịnh ");
    // Picked once, it is typed as it is spelled once the sentence ends and is learned.
    assert_eq!(field(&mut t, "ddaay. nhinhj "), "đây. nhịnh ");
    // Keys that spell a listed English word are not offered as a syllable.
    let mut t = suggesting(&store);
    for c in "her".chars() {
        t.key(key_of(c));
    }
    assert!(!t.suggestions().contains(&"hẻ".to_string()));
}

#[test]
fn a_syllable_shown_while_typed_but_kept_as_keys_at_space_is_offered() {
    let dir = TempDir::new("rule-spelling-shown");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = String::new();
    // chạt shows while typed, but Space would put back the keys, as the dictionary lacks it.
    for c in "chatj".chars() {
        t.key(key_of(c));
    }
    assert_eq!(t.preedit(), "chạt");
    assert_eq!(t.suggestions().first().map(String::as_str), Some("chạt"));
    pick_into(&mut t, &mut text, "chạt");
    assert_eq!(text, "chạt ");
    // A syllable the dictionary holds is not offered as the word already shown.
    let mut t = suggesting(&store);
    for c in "cuar".chars() {
        t.key(key_of(c));
    }
    assert_eq!(t.preedit(), "của");
    assert!(!t.suggestions().contains(&"của".to_string()));
}

/// A store that learned `nhịnh` from the box.
fn learned_nhinh(store: &Store) {
    store.set_learning(true);
    let mut t = suggesting(store);
    let mut text = field(&mut t, "nhinhj");
    pick_into(&mut t, &mut text, "nhịnh");
    field(&mut t, "ddaay. ");
    assert_eq!(
        field(&mut suggesting(store), "ddaay. nhinhj "),
        "đây. nhịnh "
    );
}

#[test]
fn a_learned_syllable_stays_out_of_a_private_field() {
    let dir = TempDir::new("rule-private");
    let store = open(&dir.learned());
    learned_nhinh(&store);
    let mut t = telex();
    t.set_private();
    t.set_store(Some(&store));
    assert_eq!(field(&mut t, "ddaay. nhinhj "), "đây. nhinhj ");
}

#[test]
fn a_syllable_the_dictionary_lacks_is_not_offered_with_the_box_off() {
    let dir = TempDir::new("rule-box-off");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    field(&mut t, "nhinhj");
    assert_eq!(t.suggestions(), Vec::<String>::new());
    assert!(!t.pick(0));
}

#[test]
fn backspace_after_picking_a_syllable_leaves_it_open() {
    let dir = TempDir::new("rule-take-back");
    let store = open(&dir.learned());
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "nhinhj");
    pick_into(&mut t, &mut text, "nhịnh");
    assert_eq!(t.take_back_pick().as_deref(), Some("nhịnh "));
    assert_eq!(t.preedit(), "nhịnh");
    assert_eq!(field(&mut t, " "), "nhịnh ");
    // The keys still compose: a tone key typed after the take-back changes the tone.
    let mut text = field(&mut t, "nhinhj");
    pick_into(&mut t, &mut text, "nhịnh");
    t.take_back_pick();
    assert_eq!(field(&mut t, "s "), "nhính ");
}

#[test]
fn a_learned_syllable_leaves_an_english_word_as_typed() {
    let dir = TempDir::new("rule-english");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "gusn");
    pick_into(&mut t, &mut text, "gún");
    field(&mut t, "ddaay. ");
    let mut t = telex();
    t.set_store(Some(&store));
    assert_eq!(field(&mut t, "insert guns "), "insert guns ");
    assert_eq!(field(&mut t, "guns2 "), "guns2 ");
    assert_eq!(field(&mut t, "2guns "), "2guns ");
}

#[test]
fn a_learned_syllable_typed_with_a_vni_tone_digit_keeps_its_tone() {
    let dir = TempDir::new("rule-vni");
    let store = open(&dir.learned());
    store.set_learning(true);
    let vni = || {
        let mut t = typing(Settings {
            input_method: "VNI".to_string(),
            ..Settings::default()
        });
        t.set_guessing(marking());
        t.set_store(Some(&store));
        t.set_suggesting(true);
        t
    };
    let mut t = vni();
    let mut text = field(&mut t, "bin3");
    pick_into(&mut t, &mut text, "bỉn");
    field(&mut t, "d9a6y. ");
    assert_eq!(field(&mut vni(), "d9a6y. bin3 "), "đây. bỉn ");
}

#[test]
fn a_learned_syllable_leaves_a_macro_to_expand() {
    let dir = TempDir::new("rule-macro");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "choops");
    pick_into(&mut t, &mut text, "chốp");
    field(&mut t, "ddaay. ");
    let mut t = suggesting(&store);
    t.set_macros(Some(&Macros::new([("choops", "chói lọi")], true)));
    assert_eq!(field(&mut t, "ddaay. choops "), "đây. chói lọi ");
}

#[test]
fn a_picked_syllable_the_table_knows_is_learned_too() {
    let dir = TempDir::new("rule-in-table");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "choops");
    pick_into(&mut t, &mut text, "chốp");
    field(&mut t, "ddaay. ");
    assert_eq!(
        field(&mut suggesting(&store), "ddaay. choops "),
        "đây. chốp "
    );
}

#[test]
fn a_learned_syllable_is_typed_in_the_old_tone_place_too() {
    let dir = TempDir::new("rule-old-tone");
    let store = open(&dir.learned());
    store.set_learning(true);
    let old = || {
        let mut t = typing(Settings {
            modern_tone_place: false,
            ..Settings::default()
        });
        t.set_guessing(marking());
        t.set_store(Some(&store));
        t.set_suggesting(true);
        t
    };
    let mut t = old();
    let mut text = field(&mut t, "choer");
    let offered = t.suggestions();
    let word = offered.first().cloned().unwrap_or_default();
    pick_into(&mut t, &mut text, &word);
    field(&mut t, "ddaay. ");
    assert_eq!(field(&mut old(), "ddaay. choer "), format!("đây. {word} "));
}

/// Picks `word` from the box, as the front end does, into `text`.
pub(super) fn pick_into(t: &mut Typing, text: &mut String, word: &str) {
    let i = t.suggestions().iter().position(|w| w == word);
    assert!(t.pick(i.unwrap_or(usize::MAX)), "{word} not offered");
    *text += &t.take_commit();
}

/// Whether peek tells what the key then does.
fn peek_matches(t: &mut Typing, key: Key) {
    let asked = t.peek(key);
    let took = t.key(key);
    assert_eq!(asked.took, took);
    assert_eq!(asked.preedit, t.preedit());
    assert_eq!(asked.commit, t.take_commit());
}

#[test]
fn offers_words_and_picks_one() {
    let dir = TempDir::new("pick");
    let store = open(&dir.learned());
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "toi hoc tieng vie");
    assert!(t.suggestions().contains(&"việt".to_string()));
    pick_into(&mut t, &mut text, "việt");
    assert_eq!((text.as_str(), t.preedit()), ("toi học tiếng việt ", ""));
    assert!(!t.pick(usize::MAX));
    peek_matches(&mut t, key_of('a'));
}

#[test]
fn a_rare_foreign_word_is_not_offered_for_a_vietnamese_one() {
    let dir = TempDir::new("no-lama");
    let store = open(&dir.learned());
    for keys in ["lam", "toi lam"] {
        let mut t = suggesting(&store);
        field(&mut t, keys);
        assert!(!t.suggestions().contains(&"lama".to_string()), "{keys}");
    }
}

#[test]
fn backspace_right_after_a_pick_brings_back_what_was_typed() {
    let dir = TempDir::new("take-back");
    let store = open(&dir.learned());
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "toi hoc tieng vie");
    pick_into(&mut t, &mut text, "việt");
    assert_eq!(t.take_back_pick().as_deref(), Some("việt "));
    assert_eq!(t.preedit(), "vie");
    peek_matches(&mut t, key_of('t'));
    assert_eq!(t.take_back_pick(), None, "only right after the pick");
}

#[test]
fn a_closing_mark_takes_the_place_of_the_space_a_pick_added() {
    let dir = TempDir::new("close");
    let store = open(&dir.learned());
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "toi hoc tieng vie");
    pick_into(&mut t, &mut text, "việt");
    assert!(t.close_pick(key_of('.')));
    text.pop();
    text += &t.take_commit();
    assert_eq!(t.take_change(), None);
    assert_eq!(text, "toi học tiếng việt.");
    // On any later key the mark is typed as usual.
    let mut t = suggesting(&store);
    let mut text = field(&mut t, "toi hoc tieng vie");
    pick_into(&mut t, &mut text, "việt");
    type_key(&mut t, &mut text, key_of('a'));
    assert!(!t.close_pick(key_of('.')));
    // VIQR types a mark with `.`, so it closes nothing.
    let viqr = Settings {
        input_method: "VIQR".to_string(),
        ..Settings::default()
    };
    let mut t = Typing::new(&viqr, &Lists::new("", ""));
    t.set_guessing(marking());
    t.set_store(Some(&store));
    t.set_suggesting(true);
    let mut text = field(&mut t, "toi hoc tieng vie");
    pick_into(&mut t, &mut text, "việt");
    assert!(!t.close_pick(key_of('.')));
}

#[test]
fn backspace_right_after_a_guess_puts_the_word_back_as_typed() {
    let dir = TempDir::new("undo");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let mut text = field(&mut t, "toi di ");
    assert_eq!(text, "toi đi ");
    let shown = t.undo_fix().unwrap();
    text.truncate(text.len() - shown.len());
    assert_eq!((shown.as_str(), t.preedit()), ("đi ", "di"));
    peek_matches(&mut t, key_of('a'));
    let mut t = guessing(&store);
    let mut text = field(&mut t, "toi di ");
    let shown = t.undo_fix().unwrap();
    // The preedit shows `di` in its place.
    text.truncate(text.len() - shown.len());
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(text, "toi di ", "committed again unchanged, it stays");
    assert_eq!(t.undo_fix(), None, "only right after the key");
}

#[test]
fn no_box_without_a_store_or_in_a_private_field() {
    let mut t = telex();
    t.set_suggesting(true);
    field(&mut t, "vie");
    assert_eq!(t.suggestions(), Vec::<String>::new());
    assert!(!t.pick(0));
    let dir = TempDir::new("private-box");
    let store = open(&dir.learned());
    let mut t = suggesting(&store);
    t.set_private();
    field(&mut t, "vie");
    assert_eq!(t.suggestions(), Vec::<String>::new());
}

#[test]
fn a_word_put_back_often_enough_is_learned_as_typed() {
    for (times, learned) in [(0, false), (1, true)] {
        let dir = TempDir::new("kept");
        let store = open(&dir.learned());
        store.set_learning(true);
        store.set_kept_after(times);
        let mut t = guessing(&store);
        let mut text = field(&mut t, "toi di ");
        let shown = t.undo_fix().unwrap();
        text.truncate(text.len() - shown.len());
        for c in " nhe. ".chars() {
            type_key(&mut t, &mut text, key_of(c));
        }
        assert_eq!(text, "toi di nhé. ");
        let mut saved = Vec::new();
        store.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
        let saved = String::from_utf8(saved).unwrap();
        assert_eq!(
            saved.lines().any(|l| l.ends_with("\tdi")),
            learned,
            "kept after {times}"
        );
    }
}

#[test]
fn a_pick_from_an_old_list_does_nothing() {
    let dir = TempDir::new("stale");
    let store = open(&dir.learned());
    let offered = || {
        let mut t = suggesting(&store);
        field(&mut t, "toi hoc tieng vie");
        assert!(!t.suggestions().is_empty());
        t
    };
    let mut t = offered();
    t.rebuild("nam");
    assert!(!t.pick(0), "the word changed");
    let mut t = offered();
    t.set_private();
    assert!(!t.pick(0), "the field turned private");
    let mut t = offered();
    t.set_store(None);
    assert!(!t.pick(0), "the store is gone");
    let mut t = offered();
    store.forget().unwrap();
    assert!(!t.pick(0), "the store forgot since");
    assert_eq!(t.take_commit(), "");
}

#[test]
fn plain_words_that_are_words_stay_plain() {
    let dir = TempDir::new("plain");
    let store = open(&dir.learned());
    let meant = Guessing {
        plain_words_meant: true,
        ..marking()
    };
    for (keys, linux, phone) in [
        ("e an chua ", "e ăn chứa ", "e an chua "),
        ("ban oi ", "ban ơi ", "ban oi "),
        // A word that is none as typed still gets its marks.
        ("toi di hoc ", "toi đi học ", "toi di học "),
    ] {
        let mut t = guessing(&store);
        assert_eq!(field(&mut t, keys), linux);
        // Set before the store, it still holds.
        let mut t = telex();
        t.set_guessing(meant);
        t.set_store(Some(&store));
        assert_eq!(field(&mut t, keys), phone);
    }
}

#[test]
fn plain_words_meant_are_learned_as_typed() {
    for (plain_words_meant, learned) in [(false, false), (true, true)] {
        let dir = TempDir::new("plain-learned");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = guessing(&store);
        t.set_guessing(Guessing {
            plain_words_meant,
            ..marking()
        });
        field(&mut t, "toi an chua nhe. ");
        let mut saved = Vec::new();
        store.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
        let saved = String::from_utf8(saved).unwrap();
        assert_eq!(
            saved.lines().any(|l| l.ends_with("\tchua")),
            learned,
            "plain words meant: {plain_words_meant}"
        );
    }
}

#[test]
fn next_words_come_however_unsure_the_first_is() {
    let dir = TempDir::new("next");
    let store = open(&dir.learned());
    for (next_words_always, offered) in [(false, false), (true, true)] {
        let mut t = suggesting(&store);
        t.set_guessing(Guessing {
            next_words_always,
            ..marking()
        });
        field(&mut t, "tooi ");
        assert_eq!(
            !t.suggestions().is_empty(),
            offered,
            "always: {next_words_always}"
        );
    }
}

#[test]
fn a_key_after_the_space_leaves_the_word() {
    let dir = TempDir::new("settles");
    let store = open(&dir.learned());
    let settles = Guessing {
        space_settles: true,
        ..marking()
    };
    for (last, linux, phone) in [
        (Key::Char('.'), "ta bản .", "ta ban ."),
        (Key::Enter, "ta bản ", "ta ban "),
    ] {
        for (g, want) in [(marking(), linux), (settles, phone)] {
            let mut t = guessing(&store);
            t.set_guessing(g);
            let mut text = field(&mut t, "ta ban ");
            type_key(&mut t, &mut text, last);
            assert_eq!(text, want, "{g:?}");
        }
    }
    // Right after the word, the key still may change it.
    let mut t = guessing(&store);
    t.set_guessing(settles);
    assert_eq!(field(&mut t, "ta ban."), "ta bản.");
}

#[test]
fn a_field_that_changes_nothing_still_offers_words() {
    let dir = TempDir::new("nothing");
    let store = open(&dir.learned());
    let mut t = suggesting(&store);
    t.set_guessing(Guessing {
        changes_nothing: true,
        ..marking()
    });
    let mut text = String::new();
    for c in "toi an chua ta ban .".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "toi an chua ta ban .");
    let mut text = field(&mut t, " tieng vie");
    pick_into(&mut t, &mut text, "việt");
    assert_eq!(text, " tieng việt ");
}

#[test]
fn a_key_after_any_space_leaves_the_word_and_only_then() {
    let dir = TempDir::new("settles-space");
    let store = open(&dir.learned());
    let settles = || {
        let mut t = guessing(&store);
        t.set_guessing(Guessing {
            space_settles: true,
            ..marking()
        });
        t
    };
    let mut t = settles();
    let mut text = field(&mut t, "ta ban  ");
    type_key(&mut t, &mut text, Key::Enter);
    assert_eq!(text, "ta ban  ");
    // A word committed with nothing after it has had no Space yet.
    let mut t = settles();
    let mut text = field(&mut t, "ta ban");
    t.commit_word();
    text += &t.take_commit();
    type_key(&mut t, &mut text, key_of('.'));
    assert_eq!(text, "ta bản.");
}

#[test]
fn a_field_that_changes_nothing_types_as_one_without_a_store() {
    let dir = TempDir::new("nothing-keys");
    let store = open(&dir.learned());
    let mut plain = telex();
    let typed = field(&mut plain, "vieets test ");
    let mut t = guessing(&store);
    t.set_guessing(Guessing {
        changes_nothing: true,
        ..marking()
    });
    assert_eq!(field(&mut t, "vieets test "), typed);
}

#[test]
fn changing_nothing_holds_for_the_word_just_typed() {
    let dir = TempDir::new("nothing-late");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let mut text = field(&mut t, "ta ban ");
    t.set_guessing(Guessing {
        changes_nothing: true,
        ..marking()
    });
    type_key(&mut t, &mut text, key_of('.'));
    assert_eq!(text, "ta ban .");
}

#[test]
fn a_pick_after_an_abbreviation_ends_its_take_back() {
    let dir = TempDir::new("pick-after-ko");
    let store = open(&dir.learned());
    let shorthand = ChatShorthand::open(None);
    let mut t = suggesting(&store);
    t.set_guessing(Guessing {
        next_words_always: true,
        ..marking()
    });
    t.set_shorthand(Some(&shorthand));
    assert_eq!(field(&mut t, "toi ko "), "toi không ");
    assert!(!t.suggestions().is_empty());
    assert!(t.pick(0));
    assert_eq!(t.take_back_word(), None);
}

#[test]
fn a_word_is_taken_back_only_once_the_change_with_it_is_in() {
    let dir = TempDir::new("take-back-after-change");
    let store = open(&dir.learned());
    let shorthand = ChatShorthand::open(None);
    let mut t = guessing(&store);
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "toi ban ko "), "toi ban không ");
    assert_eq!(t.take_back_shown(), None);
    assert_eq!(t.take_back_word(), None);
    let change = ("ban không ".to_string(), "bán không ".to_string());
    assert_eq!(t.take_change(), Some(change));
    assert_eq!(t.take_back_word(), None, "the change took the word before");

    let mut t = guessing(&store);
    assert_eq!(typed(&mut t, "toi dafgz"), "toi ");
    t.set_drop_kept_tail(true);
    assert_eq!(typed(&mut t, " "), "dang ");
    let change = ("dang ".to_string(), "đang ".to_string());
    assert_eq!(t.take_change(), Some(change));
    assert_eq!(t.take_back_shown(), Some("đang "));
    assert_eq!(t.take_back_word().as_deref(), Some("đang "));
    assert_eq!(t.preedit(), "dàgz");
}

#[test]
fn backspace_keeps_a_doubled_letter_shown_as_typed() {
    let dir = TempDir::new("kiss");
    let store = open(&dir.learned());
    let mut t = Typing::new(&Settings::default(), &Lists::new("", KEEP));
    t.set_guessing(marking());
    t.set_store(Some(&store));
    assert_eq!(field(&mut t, "vieets kiss"), "viết ");
    assert_eq!(t.preedit(), "kiss");
    t.key(Key::Backspace);
    assert_eq!(t.preedit(), "kis");
}

/// Every file of the store in `dir`, by name.
fn store_files(dir: &TempDir) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(&path).unwrap_or_default())
        })
        .collect();
    files.sort();
    files
}

/// Types `keys` into a new field, `tap` giving the touch of each `key` taken: the letter it may
/// have meant and how likely that was. Returns the field's text.
fn type_tapping(store: &Store, keys: &str, tap: Option<(char, char, f64)>) -> String {
    let mut t = guessing(store);
    let mut text = String::new();
    for c in keys.chars() {
        match tap.filter(|&(key, _, _)| key == c) {
            Some((_, meant, odds)) => t.key_tapped(key_of(c), &[(meant, odds)]),
            None => t.key(key_of(c)),
        };
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            assert!(text.ends_with(&old), "{text:?} does not end with {old:?}");
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    text
}

#[test]
fn a_tap_near_the_key_meant_lets_its_slip_be_fixed() {
    let dir = TempDir::new("tap-slip");
    let store = open(&dir.learned());
    let type_line = |odds| type_tapping(&store, "anh dfons em nhes. ", Some(('f', 'd', odds)));
    assert_eq!(type_line(0.9), "anh đón em nhé. ");
    let untouched = type_tapping(&store, "anh dfons em nhes. ", None);
    assert_eq!(untouched, "anh dfons em nhé. ", "no touch, as today");
    assert_eq!(type_line(0.01), "anh dfons em nhé. ", "a touch far from d");
    // Keys taken back take their touches with them.
    let erased = type_tapping(&store, "anh fx⌫⌫dfons em nhes. ", Some(('f', 'd', 0.9)));
    assert_eq!(erased, "anh đón em nhé. ");
    let erased = type_tapping(&store, "anh dfonsx⌫ em nhes. ", Some(('f', 'd', 0.9)));
    assert_eq!(erased, "anh đón em nhé. ");
}

#[test]
fn a_touch_rules_out_the_neighbours_it_did_not_reach() {
    let dir = TempDir::new("tap-rivals");
    let store = open(&dir.learned());
    // Beside d, the f of `faan` cannot have been meant as t or v: tân and vân are no rivals.
    assert_eq!(type_tapping(&store, "faan ", Some(('f', 'd', 0.9))), "dân ");
    assert_eq!(type_tapping(&store, "Faan ", Some(('F', 'd', 0.9))), "Dân ");
    // Without a touch the rows guess, and tân stays as likely a start as dân.
    assert_eq!(type_tapping(&store, "faan ", None), "faan ");
}

#[test]
fn a_tap_lets_keys_that_spell_an_english_word_be_fixed() {
    let dir = TempDir::new("tap-english");
    let store = open(&dir.learned());
    assert_eq!(
        type_tapping(&store, "ddi hock ", None),
        "đi hock ",
        "no touch"
    );
    let tapped = type_tapping(&store, "ddi hock ", Some(('k', 'j', 1.0)));
    assert_eq!(tapped, "đi học ");
}

#[test]
fn a_touch_follows_its_key_and_no_other() {
    let dir = TempDir::new("tap-key");
    let store = open(&dir.learned());
    // Backspace takes `n` out of `thinf` and keeps the tone key after it.
    let tapped = type_tapping(&store, "anh thinf⌫ch em ", Some(('n', 's', 1.0)));
    assert_eq!(tapped, type_tapping(&store, "anh thinf⌫ch em ", None));
    // A word rebuilt from the field has no touches, whatever was typed before.
    let mut t = guessing(&store);
    let mut text = String::new();
    let mut take = |t: &mut Typing| {
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            text += &new;
        }
    };
    for c in "anh xflms".chars() {
        match c {
            'f' => t.key_tapped(key_of(c), &[('d', 0.9)]),
            _ => t.key(key_of(c)),
        };
        take(&mut t);
    }
    t.rebuild("dfons");
    for c in " em nhes. ".chars() {
        t.key(key_of(c));
        take(&mut t);
    }
    assert_eq!(text, "anh dfons em nhé. ");
}

/// Types `before` tapping `key` as maybe `meant`, ends that word with `end`, then types `after`
/// with no touches. Returns what `after` leaves in the field.
fn type_after_tapped_word(
    store: &Store,
    before: &str,
    (key, meant): (char, char),
    end: impl Fn(&mut Typing),
    after: &str,
) -> String {
    let mut t = suggesting(store);
    for c in before.chars() {
        match c == key {
            true => t.key_tapped(key_of(c), &[(meant, 1.0)]),
            false => t.key(key_of(c)),
        };
    }
    end(&mut t);
    t.take_commit();
    t.take_change();
    let mut text = String::new();
    for c in after.chars() {
        t.key(key_of(c));
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            assert!(text.ends_with(&old), "{text:?} does not end with {old:?}");
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    text
}

#[test]
fn a_touch_ends_with_its_word() {
    let dir = TempDir::new("tap-word");
    let store = open(&dir.learned());
    // A pick ends the word, and its Space, with no key.
    let pick = |t: &mut Typing| assert!(!t.suggestions().is_empty() && t.pick(0));
    let after_pick = type_after_tapped_word(&store, "m", ('m', 'n'), pick, "mguwowif em nhes. ");
    assert_eq!(after_pick, "mguwowif em nhé. ");
    // The same keys rebuilt are a word from the field, whose touches are not known.
    let rebuild = |t: &mut Typing| t.rebuild("dfons");
    let after_rebuild =
        type_after_tapped_word(&store, "anh dfons", ('f', 'd'), rebuild, " em nhes. ");
    assert_eq!(after_rebuild, "dfons em nhé. ");
}

#[test]
fn the_likelier_touch_picks_the_word() {
    let dir = TempDir::new("tap-likelier");
    let store = open(&dir.learned());
    let type_line = |near: &[(char, f64)]| {
        let mut t = guessing(&store);
        let mut text = String::new();
        for c in "ddang fawpj em nhes. ".chars() {
            match c {
                'f' => t.key_tapped(key_of(c), near),
                _ => t.key(key_of(c)),
            };
            text += &t.take_commit();
            if let Some((old, new)) = t.take_change() {
                text.truncate(text.len() - old.len());
                text += &new;
            }
        }
        text
    };
    assert_eq!(type_line(&[('c', 1.0), ('g', 0.01)]), "đang cặp em nhé. ");
    assert_eq!(type_line(&[('c', 0.01), ('g', 1.0)]), "đang gặp em nhé. ");
}

#[test]
fn a_touch_counts_when_another_slip_spells_the_word() {
    let dir = TempDir::new("tap-other-slip");
    let store = open(&dir.learned());
    // `biwets` is `biết` with `e` for `w`, and `biets` with `w` left out.
    let untouched = type_tapping(&store, "ai biwets ddaau ", None);
    assert_eq!(untouched, "ai biwets đâu ");
    let tapped = type_tapping(&store, "ai biwets ddaau ", Some(('w', 'e', 0.9)));
    assert_eq!(tapped, "ai biết đâu ");
    // `u` is also an extra key beside `i`, which earns no bonus at this margin.
    let untouched = type_tapping(&store, "ai biuets ddaau ", None);
    assert_eq!(untouched, "ai biuets đâu ");
    let tapped = type_tapping(&store, "ai biuets ddaau ", Some(('u', 'e', 0.9)));
    assert_eq!(tapped, "ai biết đâu ");
}

#[test]
fn an_unlikely_touch_leaves_other_fixes_alone() {
    let dir = TempDir::new("tap-unlikely");
    let store = open(&dir.learned());
    let untouched = type_tapping(&store, "anh jduowngf em nhes. ", None);
    assert_eq!(untouched, "anh dường em nhé. ");
    let tapped = type_tapping(&store, "anh jduowngf em nhes. ", Some(('j', 'd', 1e-9)));
    assert_eq!(tapped, untouched);
    let untouched = type_tapping(&store, "ddaay lqf mootj ", None);
    assert_eq!(untouched, "đây là một ");
    // The keyboard knows better than its rows that the finger was far from `a`.
    let tapped = type_tapping(&store, "ddaay lqf mootj ", Some(('q', 'a', 1e-9)));
    assert_eq!(tapped, "đây lqf một ");
    let ruled_out = type_tapping(&store, "ddaay lqf mootj ", Some(('q', 'a', 0.0)));
    assert_eq!(ruled_out, "đây lqf một ");
    let untouched = type_tapping(&store, "tooi gox phimw ", None);
    assert_eq!(untouched, "tôi gõ phimw ");
    let tapped = type_tapping(&store, "tooi gox phimw ", Some(('w', 's', 1e-9)));
    assert_eq!(tapped, untouched, "no bonus from an unlikely key");
}

#[test]
fn a_touch_fixes_keys_no_syllable_starts_with_more_readily() {
    let dir = TempDir::new("tap-no-onset");
    let store = open(&dir.learned());
    let tapped = type_tapping(&store, "cho toi rheem mot cai. ", Some(('r', 't', 0.3)));
    assert!(tapped.contains(" thêm "), "{tapped}");
    let untouched = type_tapping(&store, "cho toi rheem mot cai. ", None);
    assert!(untouched.contains(" rheem "), "{untouched}");
    // English words and names start with such keys too, and no touch makes them a word.
    for (word, (key, meant)) in [
        ("three", ('t', 'r')),
        ("Rhode", ('R', 't')),
        ("fresh", ('f', 't')),
        ("Christmas", ('C', 'x')),
        ("wrong", ('w', 'e')),
    ] {
        let line = format!("anh {word} nhes. ");
        let tapped = type_tapping(&store, &line, Some((key, meant, 0.3)));
        assert!(tapped.starts_with(&format!("anh {word} ")), "{tapped}");
    }
    // Here a touch near d would make đen; the word list says fend was meant.
    let fend = type_tapping(&store, "cho toi fend mot cai. ", Some(('f', 'd', 0.3)));
    assert!(fend.contains(" fend "), "{fend}");
}

#[test]
fn a_leading_w_that_types_no_vowel_counts_as_no_onset() {
    let dir = TempDir::new("tap-no-onset-w");
    let store = open(&dir.learned());
    let tapped = type_tapping(&store, "cho toi hai wuyen sach. ", Some(('w', 'q', 0.3)));
    assert!(tapped.contains(" quyển "), "{tapped}");
}

#[test]
fn keys_shown_as_a_kept_word_get_no_onset_bonus() {
    let dir = TempDir::new("tap-no-onset-kept");
    let store = open(&dir.learned());
    // `ddtu` shows đtu, a kept word, though the keys themselves are in no list.
    let tapped = type_tapping(&store, "nhows ddtu ", Some(('t', 'a', 0.3)));
    assert!(tapped.contains(" đtu "), "{tapped}");
}

#[test]
fn a_swap_to_the_same_word_keeps_the_touch_bonus() {
    let dir = TempDir::new("tap-no-onset-swap");
    let store = open(&dir.learned());
    // `coowf` touched and `coswf` swapped both type cờ; the swap is the cheaper slip. `mau` is no
    // English word, whose as-typed reading would weaken the context.
    let mut t = guessing(&store);
    let mut text = field(&mut t, "mau c");
    t.key_tapped(key_of('s'), &[('o', 0.85)]);
    for c in "owf do ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "mau cờ đỏ ");
}

#[test]
fn a_swap_does_not_lend_its_cost_to_a_weak_touch() {
    let dir = TempDir::new("tap-no-onset-weak-swap");
    let store = open(&dir.learned());
    // Neither the swap nor a touch this unlikely fixes `csowf` on its own.
    let mut t = guessing(&store);
    let mut text = field(&mut t, "sac c");
    t.key_tapped(key_of('s'), &[('o', 0.02)]);
    for c in "owf do ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "sac csowf do ");
}

#[test]
fn a_touch_to_a_word_a_swap_types_leaves_the_swap_cost_against_rivals() {
    let dir = TempDir::new("tap-no-onset-swap-rival");
    let store = open(&dir.learned());
    // The touch near h gives chờ, a rival the cheaper swap to cờ still beats.
    let mut t = guessing(&store);
    let mut text = field(&mut t, "nhuwngx ngonj c");
    t.key_tapped(key_of('s'), &[('o', 0.14), ('h', 0.8)]);
    for c in "owf ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, "những ngọn cờ ");
}

#[test]
fn trying_keys_writes_nothing_to_the_store() {
    // Words left alone, put back and typed over count in memory until they are learned, so a
    // copy that counted them would bring the learning on early: compare after every round.
    let (dir_tried, dir_typed) = (TempDir::new("tried"), TempDir::new("typed"));
    let (tried, typed) = (open(&dir_tried.learned()), open(&dir_typed.learned()));
    for store in [&tried, &typed] {
        store.set_learning(true);
        store.set_kept_after(2);
    }
    let tries = ['a', 's', 'f', 'o', ' ', '.', '⌫'].map(key_of);
    for round in 0..6 {
        let (mut t, mut u) = (guessing(&tried), guessing(&typed));
        let (mut t_text, mut u_text) = (String::new(), String::new());
        for c in "toi bafn banhs mif. xoong xoong. toi di hoc. vaf ddi. ".chars() {
            for &k in &tries {
                t.peek(k);
            }
            t.rank_keys(&tries, true);
            type_key(&mut t, &mut t_text, key_of(c));
            type_key(&mut u, &mut u_text, key_of(c));
        }
        // A fix undone and the word ended again as typed counts toward keeping it so.
        for (one, text) in [(&mut t, &mut t_text), (&mut u, &mut u_text)] {
            for c in "toi di ".chars() {
                type_key(one, text, key_of(c));
            }
            if one.undo_fix().is_some() {
                one.peek(Key::Char(' '));
                type_key(one, text, Key::Char(' '));
            }
        }
        assert_eq!(t_text, u_text, "round {round}");
        tried.save_and_wait().unwrap();
        typed.save_and_wait().unwrap();
        assert_eq!(
            store_files(&dir_tried),
            store_files(&dir_typed),
            "round {round}"
        );
    }
}

/// Types `toi chat ` and puts Đoán dấu's change back; false when there was none to put back.
pub(super) fn put_back_chat(t: &mut Typing, text: &mut String) -> bool {
    for c in "toi chat ".chars() {
        type_key(t, text, key_of(c));
    }
    let Some(shown) = t.undo_fix() else {
        return false;
    };
    text.truncate(text.len() - shown.len());
    type_key(t, text, key_of(' '));
    true
}

#[test]
fn a_word_put_back_often_enough_is_never_changed_again() {
    let dir = TempDir::new("put-back");
    let store = open(&dir.learned());
    store.set_learning(true);
    store.set_kept_after(2);
    let mut t = guessing(&store);
    let mut text = String::new();
    assert!(put_back_chat(&mut t, &mut text));
    assert!(put_back_chat(&mut t, &mut text), "once is not enough");
    for c in "toi chat ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert!(text.ends_with(" chat "), "{text:?}");
    assert_eq!(field(&mut guessing(&store), "toi chat "), "toi chat ");
    store.save_and_wait().unwrap();
    drop(store);
    let reopened = open(&dir.learned());
    reopened.set_learning(true);
    assert_eq!(field(&mut guessing(&reopened), "toi chat "), "toi chat ");
    // Like the rest of what was learned, it is used only while learning is on.
    reopened.set_learning(false);
    assert_eq!(field(&mut guessing(&reopened), "toi chat "), "toi chất ");
    reopened.set_learning(true);
    reopened.forget().unwrap();
    assert_eq!(field(&mut guessing(&reopened), "toi chat "), "toi chất ");
    drop(reopened);
    let forgotten = open(&dir.learned());
    forgotten.set_learning(true);
    assert_eq!(field(&mut guessing(&forgotten), "toi chat "), "toi chất ");
}

#[test]
fn rank_keys_weighs_space_after_a_word_kept_as_typed() {
    let dir = TempDir::new("rank-kept");
    let store = open(&dir.learned());
    store.set_learning(true);
    store.set_kept_after(1);
    let mut t = guessing(&store);
    let mut text = field(&mut t, "toi co ");
    assert_ne!(text, "toi co ", "nothing to put back");
    let shown = t.undo_fix().unwrap();
    text.truncate(text.len() - shown.len());
    for c in " toi co".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    let [space, n] = t.rank_keys(&keys(" n"), true)[..] else {
        panic!()
    };
    assert!(space > 0.0 && n > 0.0, "{space} {n}");
    // The table alone does not know the word stays as typed.
    assert_eq!(t.rank_keys(&keys(" n"), false), [0.0, 0.0]);
}

/// Types `keys` into `text`, adding the keys the engine leaves to the field as the field would.
fn type_into_field(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        let took = t.key(key_of(c));
        *text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            *text += &new;
        }
        if !took {
            text.push(c);
        }
    }
}

#[test]
fn a_fix_ended_by_digits_or_a_key_the_field_takes_can_be_undone() {
    // `cham` is no English word, which a marked reading must beat.
    let dir = TempDir::new("undo-ends");
    let store = open(&dir.learned());
    for (keys, changed, shown, preedit, again) in [
        ("anh cham1 ", "anh chậm1 ", "chậm1 ", "cham1", " "),
        ("anh cham…", "anh chậm…", "chậm…", "cham", "…"),
        ("anh cham1…", "anh chậm1…", "chậm1…", "cham1", "…"),
        ("anh cham！", "anh chậm！", "chậm！", "cham", "！"),
        ("anh cham😀", "anh chậm😀", "chậm😀", "cham", "😀"),
    ] {
        let mut t = guessing(&store);
        let mut text = String::new();
        type_into_field(&mut t, &mut text, keys);
        assert_eq!(text, changed);
        assert_eq!(t.undo_fix().as_deref(), Some(shown), "{keys:?}");
        text.truncate(text.len() - shown.len());
        assert_eq!(t.preedit(), preedit, "{keys:?}");
        type_into_field(&mut t, &mut text, again);
        assert!(
            text.ends_with(&format!("cham{}", &keys[8..])),
            "{keys:?}: {text:?}"
        );
    }
    // X keysyms in this range are no characters; 0x0aa9 is the em dash key.
    let mut t = guessing(&store);
    let mut text = String::new();
    type_into_field(&mut t, &mut text, "anh cham\u{0aa9}");
    assert_eq!(text, "anh chậm\u{0aa9}");
    assert_eq!(t.undo_fix(), None);
}

#[test]
fn key_after_backspace_in_an_english_word_adds_to_what_shows() {
    for (keys, want) in [("mess⌫c", "mesc"), ("kiss⌫c", "kisc"), ("mess⌫c⌫c", "mesc")] {
        let dir = TempDir::new("mess");
        let store = open(&dir.learned());
        let mut t = Typing::new(&Settings::default(), &Lists::new(ENGLISH, KEEP));
        t.set_guessing(marking());
        t.set_store(Some(&store));
        assert_eq!(field(&mut t, keys), "", "{keys:?}");
        assert_eq!(t.preedit(), want, "{keys:?}");
    }
}

#[test]
fn forgetting_files_leaves_a_missing_directory_alone_when_told_to() {
    let dir = TempDir::new("forget-no-dir");
    let sub = dir.0.join("missing");
    assert!(Store::forget_files_in_existing_dir(sub.join("learned")).is_err());
    assert!(!sub.exists());
}

/// Types `keys` with fixing of known words by `margin`, the keys in `taps` touched near another
/// key at its odds.
fn type_slipping(
    store: &Store,
    keys: &str,
    taps: &[(usize, char, f64)],
    margin: Option<f64>,
) -> String {
    let mut t = guessing(store);
    t.set_slip_fixing(margin);
    type_touching(&mut t, keys, taps)
}

/// Types `keys`, the keys in `taps` touched near another key at its odds.
fn type_touching(t: &mut Typing, keys: &str, taps: &[(usize, char, f64)]) -> String {
    let mut text = String::new();
    for (i, c) in keys.chars().enumerate() {
        match taps.iter().find(|&&(at, _, _)| at == i) {
            Some(&(_, meant, odds)) => t.key_tapped(key_of(c), &[(meant, odds)]),
            None => t.key(key_of(c)),
        };
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            assert!(text.ends_with(&old), "{text:?} does not end with {old:?}");
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    text
}

#[test]
fn a_known_word_a_near_touch_typed_is_fixed_by_the_words_before() {
    let dir = TempDir::new("slip-fix");
    let store = open(&dir.learned());
    // The f of "ddanf" at its key's edge toward g.
    let tap = [(9, 'g', 0.95)];
    assert_eq!(
        type_slipping(&store, "tooi ddanf awn ", &tap, Some(4.0)),
        "tôi đang ăn "
    );
    assert_eq!(
        type_slipping(&store, "tooi ddanf awn ", &tap, None),
        "tôi đàn ăn ",
        "off"
    );
    assert_eq!(
        type_slipping(&store, "caay ddanf ", &[(9, 'g', 0.95)], Some(4.0)),
        "cây đàn "
    );
}

#[test]
fn a_known_word_is_fixed_only_for_a_touch_near_the_other_key() {
    let dir = TempDir::new("slip-odds");
    let store = open(&dir.learned());
    let typed = |odds| type_slipping(&store, "tooi ddanf awn ", &[(9, 'g', odds)], Some(4.0));
    assert_eq!(
        typed(0.75),
        "tôi đàn ăn ",
        "an ordinary touch near the edge"
    );
    assert_eq!(typed(1.0), "tôi đang ăn ");
}

#[test]
fn a_known_word_with_a_capital_is_not_fixed_for_a_near_touch() {
    let dir = TempDir::new("slip-capital");
    let store = open(&dir.learned());
    assert_eq!(
        type_slipping(&store, "tooi DDanf awn ", &[(9, 'g', 0.95)], Some(4.0)),
        "tôi Đàn ăn "
    );
}

// A margin no context reaches: only a guard keeps the word.
const ANY_MARGIN: f64 = -100.0;

#[test]
fn a_known_word_is_fixed_for_a_touch_well_toward_the_key_beside() {
    let dir = TempDir::new("slip-gate");
    let store = open(&dir.learned());
    // thù after vậy, its u touched well toward i: the words around it want thì.
    let typed = |odds| type_slipping(&store, "vaayj thuf cos ", &[(8, 'i', odds)], Some(4.0));
    assert_eq!(typed(0.85), "vậy thì có ");
    // A touch this far from i says too little.
    assert_eq!(typed(0.75), "vậy thù có ");
}

#[test]
fn a_known_word_spelling_an_english_word_is_not_fixed_for_a_near_touch() {
    let dir = TempDir::new("slip-english");
    let store = open(&dir.learned());
    // hang is an English word; a near touch on g would give gắng.
    let typed = type_slipping(&store, "anh hang ", &[(4, 'g', 1.0)], Some(ANY_MARGIN));
    assert_eq!(typed, "anh hàng ");
}

#[test]
fn a_plain_word_meant_as_typed_is_not_fixed_for_a_near_touch() {
    let dir = TempDir::new("slip-plain");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.set_guessing(Guessing {
        plain_words_meant: true,
        ..marking()
    });
    t.set_slip_fixing(Some(ANY_MARGIN));
    // Without plain words meant, the near n gives nửa.
    assert_eq!(type_touching(&mut t, "mua ", &[(0, 'n', 1.0)]), "mua ");
}

#[test]
fn backspace_right_after_a_near_touch_fix_takes_it_back() {
    let dir = TempDir::new("slip-undo");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.set_slip_fixing(Some(4.0));
    assert_eq!(
        type_touching(&mut t, "tooi ddanf ", &[(9, 'g', 0.95)]),
        "tôi đang "
    );
    assert_eq!(t.undo_fix().as_deref(), Some("đang "));
    assert_eq!(t.preedit(), "đàn");
}

#[test]
fn a_word_a_near_touch_nearly_fixed_is_not_learned() {
    // Off, đàn after tôi is learned; with a margin too high to fix it, the word a near touch
    // would have typed still scored above it, so it may be a slip left unnoticed.
    for (margin, learned) in [(None, true), (Some(1000.0), false)] {
        let dir = TempDir::new("slip-learn");
        let store = open(&dir.learned());
        store.set_learning(true);
        let mut t = guessing(&store);
        t.set_slip_fixing(margin);
        assert_eq!(
            type_touching(&mut t, "tooi ddanf awn. ", &[(9, 'g', 0.95)]),
            "tôi đàn ăn. "
        );
        let mut saved = Vec::new();
        store.0.dictionary.lock().unwrap().save(&mut saved).unwrap();
        let saved = String::from_utf8(saved).unwrap();
        assert_eq!(
            saved.lines().any(|l| l.ends_with("\tđàn")),
            learned,
            "{margin:?}"
        );
    }
}

#[test]
fn a_near_touch_fix_keeps_the_marks_its_keys_type_without_added_marks() {
    let dir = TempDir::new("slip-no-marks");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.set_guessing(Guessing {
        adds_marks: false,
        ..marking()
    });
    t.set_slip_fixing(Some(4.0));
    // The i touched at the very edge of o: oong types ông, marks and all.
    assert_eq!(
        type_touching(&mut t, "nghe iong ", &[(5, 'o', 1.0)]),
        "nghe ông "
    );
}

#[test]
fn a_typo_fixed_by_a_touch_keeps_the_mark_its_keys_type_without_added_marks() {
    let dir = TempDir::new("typo-touch-no-marks");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    t.set_guessing(Guessing {
        adds_marks: false,
        ..marking()
    });
    // The e touched near r: urng types ủng, its hỏi typed by r.
    assert_eq!(
        type_touching(&mut t, "ddooi ueng ", &[(7, 'r', 0.9)]),
        "đôi ủng "
    );
    // A fix whose marks no key typed still comes without them.
    assert_eq!(type_touching(&mut t, "xem phmi ", &[]), "xem phim ");
}

/// Types `keys` with slip fixing on at margin 4 and offers at `offering`, the key at `at` touched
/// near `near`; after each key, takes the offer when `take` says so for it. Returns the text and
/// the offers seen.
fn type_offering(
    t: &mut Typing,
    keys: &str,
    (at, near): (usize, char),
    offering: Option<f64>,
    take: impl Fn(&(String, String)) -> bool,
) -> (String, Vec<(String, String)>) {
    t.set_slip_fixing(Some(4.0));
    t.set_slip_offering(offering);
    let (mut text, mut offers) = (String::new(), Vec::new());
    for (i, c) in keys.chars().enumerate() {
        match i == at {
            true => t.key_tapped(key_of(c), &[(near, 0.95)]),
            false => t.key(key_of(c)),
        };
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            text += &new;
        }
        if let Some(offer) = t.slip_offer() {
            if take(&offer) {
                assert_eq!(t.take_slip_offer(), Some(offer.clone()));
                assert!(
                    text.ends_with(&offer.0),
                    "{text:?} does not end with {:?}",
                    offer.0
                );
                text.truncate(text.len() - offer.0.len());
                text += &offer.1;
            }
            offers.push(offer);
        }
    }
    (text, offers)
}

#[test]
fn the_word_after_a_slip_left_as_typed_offers_its_fix() {
    let dir = TempDir::new("slip-offer");
    let store = open(&dir.learned());
    // Nothing before "đàn" to fix it by; "nghe" after it makes "đang" likely.
    let tap = (4, 'g');
    let (text, offers) = type_offering(
        &mut guessing(&store),
        "ddanf nghe nhacj ",
        tap,
        Some(ANY_MARGIN),
        |_| false,
    );
    assert_eq!(text, "đàn nghe nhạc ", "offered, never made unasked");
    let offer = [("đàn nghe ".to_string(), "đang nghe ".to_string())];
    assert_eq!(
        offers, offer,
        "only right after the word, not after the next key"
    );
    let (text, _) = type_offering(
        &mut guessing(&store),
        "ddanf nghe nhacj ",
        tap,
        Some(ANY_MARGIN),
        |_| true,
    );
    assert_eq!(text, "đang nghe nhạc ", "taken, it stays");
}

#[test]
fn no_offer_without_offering_or_below_its_margin() {
    let dir = TempDir::new("slip-offer-margin");
    let store = open(&dir.learned());
    for offering in [None, Some(1000.0)] {
        let (text, offers) = type_offering(
            &mut guessing(&store),
            "ddanf nghe ",
            (4, 'g'),
            offering,
            |_| false,
        );
        assert_eq!(
            (text.as_str(), offers.len()),
            ("đàn nghe ", 0),
            "{offering:?}"
        );
    }
}

#[test]
fn an_offer_lasts_for_the_next_key_only() {
    let dir = TempDir::new("slip-offer-key");
    let store = open(&dir.learned());
    let mut t = guessing(&store);
    let (_, offers) = type_offering(&mut t, "ddanf nghe ", (4, 'g'), Some(ANY_MARGIN), |_| false);
    assert_eq!(offers.len(), 1);
    t.key(key_of('n'));
    assert_eq!(t.slip_offer(), None);
    assert_eq!(t.take_slip_offer(), None);
}

#[test]
fn a_settings_page_lists_forgets_and_takes_in_new_words() {
    let dir = TempDir::new("manage-new-words");
    let store = open(&dir.learned());
    store.set_learning(true);
    let backup = "timsen-personal 1\n1\t5\tzorvek\n1\t4\tquazzle\n2\t4\tzorvek\tquazzle\n";
    store.take_in(backup).unwrap();
    assert!(store.take_in("not a dictionary\n").is_err());
    let mut words = store.new_words();
    words.sort();
    assert_eq!(
        words,
        [("quazzle".to_string(), 4), ("zorvek".to_string(), 5)]
    );
    assert_eq!(store.forget_word("zorvek"), Ok(true));
    assert_eq!(store.forget_word("zorvek"), Ok(false), "forgotten already");
    assert_eq!(store.new_words(), [("quazzle".to_string(), 4)]);
    let reopened = open(&dir.learned());
    assert_eq!(
        reopened.new_words(),
        [("quazzle".to_string(), 4)],
        "written at once"
    );
}

#[test]
fn own_words_load_from_the_file_beside_and_outlast_a_forget() {
    let dir = TempDir::new("manage-own-words");
    let store = open(&dir.learned());
    store.set_learning(true);
    std::fs::write(dir.0.join("my-words"), "ngosen-my-words 1\nzorvek\n").unwrap();
    store.load_mine().unwrap();
    assert!(store.new_words().iter().any(|(w, _)| w == "zorvek"));
    store.forget().unwrap();
    assert!(store.new_words().iter().any(|(w, _)| w == "zorvek"));
}

#[test]
fn a_fix_is_spelled_in_the_tone_place_set() {
    let dir = TempDir::new("fix-tone-place");
    let store = open(&dir.learned());
    for (modern, keys, want) in [
        (false, "tooi kjoer ", "tôi khỏe "),
        (false, "Tooi KJOER ", "Tôi KHỎE "),
        (true, "tooi kjoer ", "tôi khoẻ "),
    ] {
        let mut t = typing(Settings {
            modern_tone_place: modern,
            ..Settings::default()
        });
        t.set_store(Some(&store));
        t.set_wide_fixing(true);
        t.set_guessing(Guessing {
            fixing: Fixing::Strong,
            ..Guessing::default()
        });
        assert_eq!(field(&mut t, keys), want);
    }
}

#[test]
fn a_word_taken_back_keeps_its_marks_as_typing_goes_on() {
    let dir = TempDir::new("taken-back-marks");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for (taken, keys, want) in [
        ("bá", "n", "bán"),
        ("cô", "ng", "công"),
        ("chì", "a", "chìa"),
        ("Bá", "n", "Bán"),
        // Its letters are its keys, so Đoán dấu weighs them as it does those typed.
        ("ba", "n", "ban"),
        ("ba", "ns", "bán"),
        // The letters of an English word typed again would take marks it does not have.
        ("boo", "st", "boost"),
        ("book", "⌫s⌫k", "book"),
    ] {
        for committed in [false, true] {
            let mut t = telex();
            t.set_store(Some(&store));
            t.set_guessing(marking());
            if committed {
                t.reopen_committed(taken);
            } else {
                t.rebuild(taken);
            }
            typed(&mut t, keys);
            if t.preedit() != want {
                wrong.push((taken, keys, committed, t.preedit().to_string()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_misspelt_word_left_as_written_is_still_fixed() {
    let dir = TempDir::new("misspelt-fixed");
    let store = open(&dir.learned());
    let mut t = telex();
    t.set_guessing(Guessing {
        adds_marks: false,
        ..Guessing::default()
    });
    t.set_store(Some(&store));
    t.engine.set_whole_run(true);
    assert_eq!(
        field(&mut t, "nhuwng caauj bieet khoong "),
        "nhưng cậu biết không "
    );
}
