// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, open, type_key};
use super::*;

fn choosing(store: &Store) -> Typing {
    let mut t = telex();
    t.set_store(Some(store));
    t.set_wide_fixing(true);
    t.set_slip_choosing(true);
    t
}

/// The words offered right after `keys`, as the text that becomes each.
fn choices_after(t: &mut Typing, keys: &str) -> (String, Vec<(String, String)>) {
    let text = field(t, keys);
    (text, t.slip_choices())
}

#[test]
fn a_slip_too_close_to_call_offers_the_words_it_may_be() {
    let dir = TempDir::new("choices-close");
    let store = open(&dir.learned());
    // nữa, z typed for x, is far likelier than any other, but not by enough to be made.
    let (text, choices) = choices_after(&mut choosing(&store), "nuwaz ");
    assert_eq!(text, "nuwaz ", "offered, never made unasked");
    let words: Vec<&str> = choices.iter().map(|(_, new)| new.as_str()).collect();
    assert_eq!(words.first(), Some(&"nữa "), "{words:?}");
    assert!(words.len() > 1, "{words:?}");
    // Without the w, nuaz shows nua: z asks for no marks, so it is no reading of nửa.
    assert!(!words.contains(&"nửa "), "{words:?}");
    assert!(words.len() <= 3, "{words:?}");
    assert!(
        choices.iter().all(|(old, _)| old == "nuwaz "),
        "{choices:?}"
    );
}

#[test]
fn a_choice_taken_replaces_the_word_and_stays() {
    let dir = TempDir::new("choices-take");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let (mut text, choices) = choices_after(&mut t, "nuwaz ");
    let second = choices.get(1).expect("a second word").clone();
    assert_eq!(t.take_slip_choice(1), Some(second.clone()));
    let (old, new) = second;
    text.truncate(text.len() - old.len());
    text += &new;
    for c in "ddi ".chars() {
        type_key(&mut t, &mut text, key_of(c));
    }
    assert_eq!(text, format!("{new}đi "));
}

#[test]
fn no_choices_for_a_slip_fixed_or_with_choosing_off() {
    let dir = TempDir::new("choices-none");
    let store = open(&dir.learned());
    let (text, choices) = choices_after(&mut choosing(&store), "ddi nuwaz ");
    assert_eq!((text.as_str(), choices.len()), ("đi nữa ", 0));
    let mut off = choosing(&store);
    off.set_slip_choosing(false);
    let (text, choices) = choices_after(&mut off, "nuwaz ");
    assert_eq!((text.as_str(), choices.len()), ("nuwaz ", 0));
}

#[test]
fn choices_last_for_the_next_key_only() {
    let dir = TempDir::new("choices-key");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let (_, choices) = choices_after(&mut t, "nuwaz ");
    assert!(!choices.is_empty());
    t.key(key_of('n'));
    assert!(t.slip_choices().is_empty());
    assert_eq!(t.take_slip_choice(0), None);
}

#[test]
fn choices_take_in_a_character_the_engine_forwards() {
    let dir = TempDir::new("choices-tail");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let mut text = field(&mut t, "nuwaz");
    // The engine commits the word and leaves `…` to the field.
    let took = t.key(key_of('…'));
    text += &t.take_commit();
    if !took {
        text.push('…');
    }
    assert_eq!(text, "nuwaz…");
    let choices = t.slip_choices();
    assert!(!choices.is_empty(), "{text:?}");
    assert!(
        choices
            .iter()
            .all(|(old, new)| text.ends_with(old.as_str()) && new.ends_with('…')),
        "{text:?} {choices:?}"
    );
}

#[test]
fn choices_are_weighed_within_the_sentence() {
    let dir = TempDir::new("choices-run");
    let store = open(&dir.learned());
    let words = |keys: &str| {
        let (_, choices) = choices_after(&mut choosing(&store), keys);
        choices.into_iter().map(|(_, new)| new).collect::<Vec<_>>()
    };
    assert_eq!(words("ddi. nuwaz "), words("nuwaz "));
}

#[test]
fn choices_go_when_the_store_forgets() {
    let dir = TempDir::new("choices-forget");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let (_, choices) = choices_after(&mut t, "nuwaz ");
    assert!(!choices.is_empty());
    store.forget().unwrap();
    assert!(t.slip_choices().is_empty());
    assert_eq!(t.take_slip_choice(0), None);
}

#[test]
fn choices_are_spelled_in_the_old_tone_place() {
    let dir = TempDir::new("choices-old-tone");
    let store = open(&dir.learned());
    let mut t = typing(Settings {
        modern_tone_place: false,
        ..Settings::default()
    });
    t.set_store(Some(&store));
    t.set_wide_fixing(true);
    t.set_slip_choosing(true);
    let (text, choices) = choices_after(&mut t, "thuiy ");
    let words: Vec<&str> = choices.iter().map(|(_, new)| new.as_str()).collect();
    assert!(!words.contains(&"thuỷ "), "{text:?} {words:?}");
}

#[test]
fn choices_keep_the_words_before_across_a_long_run() {
    let dir = TempDir::new("choices-rollover");
    let store = open(&dir.learned());
    let words = |keys: &str| {
        let (_, choices) = choices_after(&mut choosing(&store), keys);
        choices.into_iter().map(|(_, new)| new).collect::<Vec<_>>()
    };
    let long = "ta ".repeat(198) + "ta laf nuwaz ";
    assert_eq!(words(&long), words("ta laf nuwaz "));
}

#[test]
fn keys_that_start_no_word_are_fixed_though_the_table_knows_them() {
    let dir = TempDir::new("unspelled-known");
    let store = open(&dir.learned());
    // The table knows cso, yet no Vietnamese word starts cs: có, its tone key typed early, was meant.
    assert_eq!(field(&mut choosing(&store), "cso "), "có ");
    assert_eq!(field(&mut choosing(&store), "tooi cso "), "tôi có ");
    // A keyboard capitalizes the first word.
    assert_eq!(field(&mut choosing(&store), "Cso "), "Có ");
    // bro is an English word: kept as typed, first or not, as are names such as Chris.
    assert_eq!(field(&mut choosing(&store), "ok bro "), "ok bro ");
    assert_eq!(field(&mut choosing(&store), "Bro "), "Bro ");
    // A word in capitals may be an acronym.
    assert_eq!(field(&mut choosing(&store), "CSO "), "CSO ");
}

#[test]
fn a_key_beside_one_the_touch_did_not_reach_is_offered_not_made() {
    let dir = TempDir::new("choices-unreached");
    let store = open(&dir.learned());
    let mut t = choosing(&store);
    let mut text = field(&mut t, "thaays ");
    // n touched at its edge toward m and b: j is out of the touch's reach, yet được was meant.
    for c in "dudownc ".chars() {
        match c {
            'n' => t.key_tapped(key_of(c), &[('m', 0.4), ('b', 0.2)]),
            _ => t.key(key_of(c)),
        };
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    assert_eq!(
        text, "thấy dudownc ",
        "the touch says n: never made unasked"
    );
    let words: Vec<String> = t.slip_choices().into_iter().map(|(_, new)| new).collect();
    assert!(words.contains(&"được ".to_string()), "{words:?}");
}

#[test]
fn a_slip_only_one_word_may_be_is_made() {
    let dir = TempDir::new("choices-only-one");
    let store = open(&dir.learned());
    // chuwie spells no word, and chửi, e typed for the r beside it, is the only word it may be.
    let (text, choices) = choices_after(&mut choosing(&store), "chuwie ");
    assert_eq!((text.as_str(), choices.len()), ("chửi ", 0));
    assert_eq!(field(&mut choosing(&store), "j chuwie "), "j chửi ");
    // gòi, which people write in chats, is in the spelling list: it is meant, not a slip of giò.
    assert_eq!(field(&mut choosing(&store), "goif "), "gòi ");
    // Without choosing, nothing offers words either, so it stays as typed.
    let mut off = choosing(&store);
    off.set_slip_choosing(false);
    assert_eq!(field(&mut off, "chuwie "), "chuwie ");
    // Backspace takes the word back as typed.
    let mut t = choosing(&store);
    let mut text = field(&mut t, "chuwie ");
    let shown = t.undo_fix().expect("a fix to put back");
    text.truncate(text.len() - shown.len());
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(text, "chuwie ", "committed again unchanged, it stays");
}
