// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::corrections::{learning, type_over};
use super::store::{TempDir, field, marking, open, type_key};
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

/// A field that offers choices and learns corrections from `store`.
fn learning_choices(store: &Store) -> Typing {
    let mut t = choosing(store);
    t.set_correcting(true);
    t
}

/// Types `keys` in `t` on a new line and picks `word` from the choices offered.
fn choose(t: &mut Typing, keys: &str, word: &str) {
    let offered = choices_on_new_line(t, keys);
    let i = offered.iter().position(|(_, new)| new.trim_end() == word);
    let taken = t.take_slip_choice(i.unwrap_or(usize::MAX));
    assert!(taken.is_some(), "{word} not in {offered:?}");
}

fn choices_on_new_line(t: &mut Typing, keys: &str) -> Vec<(String, String)> {
    t.reset();
    choices_after(t, keys).1
}

fn on_new_line(t: &mut Typing, keys: &str) -> String {
    t.reset();
    field(t, keys)
}

#[test]
fn a_word_chosen_twice_is_corrected_from_then_on() {
    let dir = TempDir::new("choices-learned");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    choose(&mut t, "nuwaz ", "nữa");
    assert_eq!(
        on_new_line(&mut t, "nuwaz "),
        "nuwaz ",
        "once is not enough"
    );
    choose(&mut t, "nuwaz ", "nữa");
    assert_eq!(on_new_line(&mut t, "nuwaz "), "nữa ");
    assert_eq!(
        store.corrections(),
        [("nuwaz".to_string(), "nữa".to_string())]
    );
    // Backspace right after gives the word back and forgets the correction.
    assert!(t.take_back_word().is_some());
    assert!(store.corrections().is_empty());
}

#[test]
fn a_choice_and_a_word_typed_over_count_together() {
    let dir = TempDir::new("choices-typed-over");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    type_over(&mut t, "nuwaz", "nuwax");
    assert!(store.corrections().is_empty());
    choose(&mut t, "nuwaz ", "nữa");
    assert_eq!(store.corrections().len(), 1);
}

#[test]
fn another_choice_starts_the_count_again() {
    let dir = TempDir::new("choices-other");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    choose(&mut t, "nuwaz ", "nữa");
    let offered = choices_on_new_line(&mut t, "nuwaz ");
    let other = offered[1].1.trim_end().to_string();
    assert!(t.take_slip_choice(1).is_some());
    assert!(store.corrections().is_empty());
    choose(&mut t, "nuwaz ", &other);
    assert_eq!(store.corrections(), [("nuwaz".to_string(), other)]);
}

#[test]
fn a_choice_is_learned_for_the_word_as_typed_not_as_fixed() {
    let dir = TempDir::new("choices-as-typed");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    t.set_guessing(Guessing {
        fixing: Fixing::Strong,
        ..marking()
    });
    t.set_slip_fixing(Some(4.0));
    let mut type_thuwe = || {
        t.reset();
        let mut text = field(&mut t, "thuwe");
        t.set_drop_kept_tail(true);
        type_key(&mut t, &mut text, key_of(' '));
        let offered = t.slip_choices();
        if let Some(i) = offered.iter().position(|(_, new)| new == "thử ") {
            t.take_slip_choice(i);
        }
        text
    };
    assert_eq!(type_thuwe(), "thư ");
    assert_eq!(type_thuwe(), "thư ");
    assert_eq!(
        store.corrections(),
        [("thưe".to_string(), "thử".to_string())]
    );
    assert_eq!(type_thuwe(), "thử ");
}

#[test]
fn a_choice_the_field_could_not_show_does_not_count() {
    let dir = TempDir::new("choices-dropped");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    choose(&mut t, "nuwaz ", "nữa");
    choose(&mut t, "nuwaz ", "nữa");
    t.edit_dropped();
    assert!(store.corrections().is_empty());
    // Only the dropped one is gone, and a change dropped later takes back no choice.
    choose(&mut t, "nuwaz ", "nữa");
    t.key(key_of('a'));
    t.edit_dropped();
    assert_eq!(store.corrections().len(), 1);
}

#[test]
fn a_choice_counts_nothing_with_learning_or_correcting_off() {
    let dir = TempDir::new("choices-off");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    choose(&mut t, "nuwaz ", "nữa");
    t.set_correcting(false);
    choose(&mut t, "nuwaz ", "nữa");
    assert!(store.corrections().is_empty(), "correcting off");
    t.set_correcting(true);
    choices_on_new_line(&mut t, "nuwaz ");
    store.set_learning(false);
    store.set_learning(true);
    assert!(t.take_slip_choice(0).is_some());
    choose(&mut t, "nuwaz ", "nữa");
    assert!(store.corrections().is_empty(), "turned off since the word");
    choose(&mut t, "nuwaz ", "nữa");
    assert_eq!(store.corrections().len(), 1);
}

#[test]
fn a_choice_for_a_word_in_capitals_is_not_learned() {
    let dir = TempDir::new("choices-capitals");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    choose(&mut t, "NUWAZ ", "NỮA");
    choose(&mut t, "NUWAZ ", "NỮA");
    assert!(store.corrections().is_empty());
}

#[test]
fn a_choice_for_a_word_in_capitals_starts_the_count_again() {
    let dir = TempDir::new("choices-capitals-between");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    choose(&mut t, "nuwaz ", "nữa");
    choose(&mut t, "NUWAZ ", "HỨA");
    choose(&mut t, "nuwaz ", "nữa");
    assert!(store.corrections().is_empty());
}

#[test]
fn a_suggestion_the_field_could_not_show_takes_back_no_choice() {
    let dir = TempDir::new("choices-then-pick");
    let store = learning(&dir);
    let mut t = learning_choices(&store);
    t.set_suggesting(true);
    t.set_guessing(Guessing {
        next_words_always: true,
        ..marking()
    });
    choose(&mut t, "nuwaz ", "nữa");
    choose(&mut t, "nuwaz ", "nữa");
    assert!(!t.suggestions().is_empty());
    assert!(t.pick(0));
    t.edit_dropped();
    assert_eq!(store.corrections().len(), 1);
}

#[test]
fn a_choice_dropped_after_the_store_changed_takes_nothing_from_the_new_one() {
    let dirs = [
        TempDir::new("choices-store-a"),
        TempDir::new("choices-store-b"),
    ];
    let [a, b] = dirs.each_ref().map(learning);
    let mut t = learning_choices(&b);
    choose(&mut t, "nuwaz ", "nữa");
    choose(&mut t, "nuwaz ", "nữa");
    let mut t = learning_choices(&a);
    choose(&mut t, "nuwaz ", "nữa");
    choose(&mut t, "nuwaz ", "nữa");
    t.set_store(Some(&b));
    t.edit_dropped();
    assert_eq!(b.corrections().len(), 1);
}

/// Types `keys`, the one at `at` touched near `meant`.
fn tapped_near(t: &mut Typing, keys: &str, at: usize, meant: char) -> String {
    let mut text = String::new();
    for (i, c) in keys.chars().enumerate() {
        let near: &[(char, f64)] = if i == at { &[(meant, 0.6)] } else { &[] };
        t.key_tapped(key_of(c), near);
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            assert!(text.ends_with(&old), "{text:?} {old:?}");
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    text
}

fn strong(store: &Store) -> Typing {
    let mut t = choosing(store);
    t.set_guessing(Guessing {
        fixing: Fixing::Strong,
        ..Guessing::default()
    });
    t
}

#[test]
fn a_typo_the_table_holds_is_fixed_as_an_unknown_word() {
    let dir = TempDir::new("table-typo");
    let store = open(&dir.learned());
    for (keys, text) in [
        ("frong ", "trong "),
        ("Frong ", "Trong "),
        ("tloi ", "tôi "),
        ("cso ", "có "),
        ("fb ", "fb "),
        ("kpop ", "kpop "),
        ("vl ", "vl "),
        ("FRONG ", "FRONG "),
    ] {
        assert_eq!(field(&mut strong(&store), keys), text);
    }
    // Backspace gives the word back, and it then stays.
    let mut t = strong(&store);
    field(&mut t, "frong ");
    assert_eq!(t.undo_fix().as_deref(), Some("trong "));
    assert_eq!(field(&mut t, " "), "frong ");
}

#[test]
fn a_typo_the_table_holds_offers_the_words_it_may_be() {
    let dir = TempDir::new("table-typo-choices");
    let store = open(&dir.learned());
    let (text, choices) = choices_after(&mut strong(&store), "fhay ");
    assert_eq!(text, "fhay ");
    assert!(choices.iter().any(|(_, new)| new == "thay "), "{choices:?}");
}

#[test]
fn a_touch_near_the_key_meant_fixes_a_typo_the_table_holds() {
    let dir = TempDir::new("table-typo-touch");
    let store = open(&dir.learned());
    let typed = tapped_near(&mut strong(&store), "fhay ddooir ", 0, 't');
    assert_eq!(typed, "thay đổi ");
}

#[test]
fn a_word_the_user_added_stays_though_it_reads_as_a_typo() {
    let dir = TempDir::new("table-typo-own");
    std::fs::write(
        dir.0.join("my-words"),
        "ngosen-my-words 1\nfrong\nzzqx\n\u{fffd}\n\u{1}\n",
    )
    .unwrap();
    let store = open(&dir.learned());
    store.load_mine().unwrap();
    assert_eq!(field(&mut strong(&store), "frong "), "frong ");
    assert_eq!(field(&mut strong(&store), "tloi "), "tôi ");
}

#[test]
fn a_typo_the_table_holds_is_fixed_by_the_margins_of_an_unknown_word() {
    let dir = TempDir::new("table-typo-margins");
    let store = open(&dir.learned());
    // Two keys off, which only wide fixing looks at.
    let mut t = strong(&store);
    t.set_guessing(Guessing {
        fixing: Fixing::Strong,
        ..marking()
    });
    assert_eq!(field(&mut t, "dbang "), "chẳng ");
    let mut t = strong(&store);
    t.set_wide_fixing(false);
    t.set_guessing(Guessing {
        fixing: Fixing::Cautious,
        ..Guessing::default()
    });
    assert_eq!(field(&mut t, "cno "), "cno ");
}

#[test]
fn a_sentence_begun_with_fixing_off_offers_nothing() {
    let dir = TempDir::new("table-typo-fixing-off");
    let store = open(&dir.learned());
    let mut t = strong(&store);
    let fixing = |fixing| Guessing {
        fixing,
        ..Guessing::default()
    };
    t.set_guessing(fixing(Fixing::Off));
    field(&mut t, "a ");
    t.set_guessing(fixing(Fixing::Strong));
    assert_eq!(choices_after(&mut t, "fhay "), ("fhay ".into(), vec![]));
}

#[test]
fn a_word_learned_once_stays_though_it_reads_as_a_typo() {
    let dir = TempDir::new("table-typo-learned");
    let store = learning(&dir);
    let mut t = telex();
    t.set_store(Some(&store));
    field(&mut t, "froong. froong. froong. ");
    assert!(store.new_words().iter().any(|(w, _)| w == "froong"));
    assert_eq!(field(&mut strong(&store), "froong "), "froong ");
}

#[test]
fn a_word_with_no_vowel_is_only_offered_for() {
    let dir = TempDir::new("table-typo-no-vowel");
    let store = open(&dir.learned());
    for word in ["gg ", "hn ", "cn ", "kts ", "vr ", "xr "] {
        assert_eq!(field(&mut strong(&store), word), word);
    }
    let (shown, offered) = choices_after(&mut strong(&store), "xr ");
    assert_eq!(shown, "xr ");
    assert!(offered.iter().any(|(_, new)| new == "xe "), "{offered:?}");
}

#[test]
fn chat_words_that_start_no_word_stay() {
    let dir = TempDir::new("table-typo-chat-words");
    let store = open(&dir.learned());
    for (keys, text) in [
        ("cbi ", "cbi "),
        ("csi ", "csi "),
        ("Gru ", "Gru "),
        ("shi ", "shi "),
        ("shu ", "shu "),
        ("proo ", "prô "),
        ("anh csi ", "anh csi "),
        ("anh gru ", "anh gru "),
    ] {
        assert_eq!(field(&mut strong(&store), keys), text);
    }
}
