// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::store::{TempDir, field, marking, open, type_key};
use super::*;
use std::time::Duration;

fn at(fixing: Fixing) -> Guessing {
    Guessing {
        fixing,
        ..Guessing::default()
    }
}

fn with(store: &Store, guessing: Guessing) -> Typing {
    let mut t = telex();
    t.set_guessing(guessing);
    t.set_store(Some(store));
    t
}

/// What a new field shows after `keys`.
fn typed_with(store: &Store, guessing: Guessing, keys: &str) -> String {
    field(&mut with(store, guessing), keys)
}

#[test]
fn fixing_off_leaves_a_slip_as_typed() {
    let dir = TempDir::new("fixing-off");
    let store = open(&dir.learned());
    assert_eq!(
        typed_with(&store, at(Fixing::Off), "xem phmi "),
        "xem phmi "
    );
}

#[test]
fn cautious_fixes_a_clear_slip_and_is_the_default() {
    let dir = TempDir::new("fixing-cautious");
    let store = open(&dir.learned());
    assert_eq!(Guessing::default().fixing, Fixing::Cautious);
    let fixed = typed_with(&store, at(Fixing::Cautious), "xem phmi ");
    assert_eq!(fixed, "xem phim ");
}

#[test]
fn bolder_levels_fix_what_cautious_leaves() {
    let dir = TempDir::new("fixing-bolder");
    let store = open(&dir.learned());
    for (keys, cautious, medium, strong) in [
        ("xem lma ", "xem lma ", "xem lam ", "xem lam "),
        ("xem nhahn ", "xem nhahn ", "xem nhahn ", "xem nhanh "),
    ] {
        for (fixing, want) in [
            (Fixing::Cautious, cautious),
            (Fixing::Medium, medium),
            (Fixing::Strong, strong),
        ] {
            assert_eq!(typed_with(&store, at(fixing), keys), want, "{fixing:?}");
        }
    }
}

#[test]
fn fixing_off_still_adds_marks_when_asked() {
    let dir = TempDir::new("fixing-off-marks");
    let store = open(&dir.learned());
    let guessing = Guessing {
        fixing: Fixing::Off,
        ..marking()
    };
    assert_eq!(typed_with(&store, guessing, "toi di hoc "), "toi đi học ");
    assert_eq!(typed_with(&store, guessing, "xem phmi "), "xem phmi ");
}

#[test]
fn a_new_level_applies_after_a_full_stop() {
    let dir = TempDir::new("fixing-switch");
    let store = open(&dir.learned());
    for (from, to, first, second) in [
        (Fixing::Cautious, Fixing::Off, "xem phim", "xem phmi "),
        (Fixing::Off, Fixing::Cautious, "xem phmi", "xem phim "),
    ] {
        let mut t = with(&store, at(from));
        let mut text = field(&mut t, "xem ");
        t.set_guessing(at(to));
        type_on(&mut t, &mut text, "phmi. xem phmi ");
        assert_eq!(text, format!("{first}. {second}"), "{from:?} to {to:?}");
    }
}

#[test]
fn added_marks_switch_at_once_in_a_sentence() {
    let dir = TempDir::new("fixing-marks-switch");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "toi ");
    t.set_guessing(marking());
    type_on(&mut t, &mut text, "di hoc ");
    assert_eq!(text, "toi đi học ");
    // The last word may still change after its Space, and does so with the new setting.
    for (guessing, want) in [(Guessing::default(), "ta ban "), (marking(), "ta bản ")] {
        let mut t = with(&store, Guessing::default());
        let mut text = field(&mut t, "ta ban ");
        t.set_guessing(guessing);
        type_on(&mut t, &mut text, "⏎");
        assert_eq!(text, want);
    }
}

fn type_on(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        type_key(t, text, key_of(c));
    }
}

#[test]
fn a_letter_key_works_out_the_shown_word_twice() {
    use crate::engine::SHOWN_BY_RULES_RUNS;
    let dir = TempDir::new("fixing-shown-twice");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "em ");
    // Once before the key and once after it; the slip search types each slip the same way.
    for c in "localhost".chars() {
        SHOWN_BY_RULES_RUNS.with(|n| n.set(0));
        type_key(&mut t, &mut text, key_of(c));
        assert_eq!(SHOWN_BY_RULES_RUNS.with(|n| n.get()), 2, "key {c}");
    }
}

#[test]
fn space_searches_slips_once() {
    use crate::engine::WORDS_NEAR_RUNS;
    let dir = TempDir::new("fixing-search-once");
    let store = open(&dir.learned());
    let mut t = with(&store, Guessing::default());
    let mut text = field(&mut t, "em vscode");
    WORDS_NEAR_RUNS.with(|n| n.set(0));
    type_key(&mut t, &mut text, key_of(' '));
    assert_eq!(WORDS_NEAR_RUNS.with(|n| n.get()), 1);
}

/// What Space gives after `keys`, and how many slips it typed, with `prepare` run between them.
fn space_after(keys: &str, guessing: Guessing, prepare: impl Fn(&mut Typing)) -> (String, usize) {
    use crate::engine::SLIPS_TYPED;
    let dir = TempDir::new("fixing-ahead");
    let store = open(&dir.learned());
    let mut t = with(&store, guessing);
    let mut text = field(&mut t, keys);
    prepare(&mut t);
    SLIPS_TYPED.with(|n| n.set(0));
    type_key(&mut t, &mut text, key_of(' '));
    (text, SLIPS_TYPED.with(|n| n.get()))
}

#[test]
fn space_after_a_search_ahead_types_no_slips() {
    let (plain, typed) = space_after("em localhost", Guessing::default(), |_| {});
    assert!(typed > 0);
    let (text, typed) = space_after("em localhost", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
    });
    assert_eq!((text, typed), (plain, 0));
}

#[test]
fn space_types_the_slips_a_search_ahead_left() {
    let (plain, all) = space_after("em localhost", Guessing::default(), |_| {});
    let (text, typed) = space_after("em localhost", Guessing::default(), |t| {
        assert!(!t.prepare_slips(Duration::ZERO));
    });
    assert_eq!((text, typed), (plain, all - 1));
}

#[test]
fn a_search_ahead_is_for_the_keys_it_saw() {
    let (plain, all) = space_after("em localhost", Guessing::default(), |_| {});
    let (text, typed) = space_after("em localhos", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
        t.key(key_of('t'));
    });
    assert_eq!((text, typed), (plain, all));
}

#[test]
fn a_search_ahead_is_for_the_settings_it_saw() {
    let marks = |t: &mut Typing| t.engine.set_fix_marks(true);
    let (plain, all) = space_after("em localhost", Guessing::default(), marks);
    let (text, typed) = space_after("em localhost", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
        marks(t);
    });
    assert_eq!((text, typed), (plain, all));
}

#[test]
fn no_search_ahead_where_nothing_is_fixed() {
    use crate::engine::SLIPS_TYPED;
    let dir = TempDir::new("fixing-ahead-off");
    let store = open(&dir.learned());
    let mut t = with(&store, at(Fixing::Off));
    field(&mut t, "em localhost");
    SLIPS_TYPED.with(|n| n.set(0));
    assert!(t.prepare_slips(Duration::from_secs(10)));
    assert_eq!(SLIPS_TYPED.with(|n| n.get()), 0);
}

#[test]
fn space_types_no_slips_where_nothing_is_fixed() {
    let guessing = Guessing {
        adds_marks: true,
        ..at(Fixing::Off)
    };
    for keys in ["em vscode", "em localhost"] {
        assert_eq!(space_after(keys, guessing, |_| {}).1, 0, "{keys}");
    }
}

#[test]
fn a_search_ahead_gives_the_fix_space_would() {
    let (plain, _) = space_after("xem phmi", Guessing::default(), |_| {});
    assert_ne!(plain, "xem phmi ");
    let (text, typed) = space_after("xem phmi", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
    });
    assert_eq!((text, typed), (plain, 0));
}

#[test]
fn a_search_ahead_is_for_the_touches_it_saw() {
    let retyped = |prepare: bool| {
        space_after("xem phm", Guessing::default(), |t| {
            t.key_tapped(key_of('i'), &[('o', 0.5)]);
            if prepare {
                assert!(t.prepare_slips(Duration::from_secs(10)));
            }
            t.key(Key::Backspace);
            t.key(key_of('i'));
        })
    };
    assert_eq!(retyped(true), retyped(false));
}

#[test]
fn a_search_ahead_covers_keys_that_start_no_word() {
    let (plain, typed) = space_after("em hmoong", Guessing::default(), |_| {});
    assert!(typed > 0);
    let (text, typed) = space_after("em hmoong", Guessing::default(), |t| {
        assert!(t.prepare_slips(Duration::from_secs(10)));
    });
    assert_eq!((text, typed), (plain, 0));
}

/// What `keys` give after `before` with wide fixing at `fixing`, and slip fixing when `slips`.
fn chat_typed(store: &Store, fixing: Fixing, slips: bool, before: &str, keys: &str) -> String {
    let mut t = with(store, at(fixing));
    t.set_wide_fixing(true);
    if slips {
        t.set_slip_fixing(Some(2.0));
    }
    let text = field(&mut t, &format!("{before}{keys}"));
    text[before.len()..].to_string()
}

#[test]
fn chat_words_typed_right_stay_at_every_level() {
    let dir = TempDir::new("chat-words");
    let store = open(&dir.learned());
    for fixing in [Fixing::Cautious, Fixing::Strong] {
        for before in ["", "roi "] {
            for slips in [false, true] {
                for (keys, want) in [
                    ("ddm ", "đm "),
                    ("Ddm ", "Đm "),
                    ("cmn ", "cmn "),
                    ("vcl ", "vcl "),
                    ("onl ", "onl "),
                    ("miaj ", "mịa "),
                    ("meenhf ", "mềnh "),
                    ("uwi ", "ưi "),
                ] {
                    let got = chat_typed(&store, fixing, slips, before, keys);
                    assert_eq!(got, want, "{fixing:?} after {before:?}, slips {slips}");
                }
            }
        }
    }
}

#[test]
fn chat_words_are_offered_nothing_in_their_place() {
    let dir = TempDir::new("chat-words-offers");
    let store = open(&dir.learned());
    let mut t = with(&store, at(Fixing::Strong));
    t.set_wide_fixing(true);
    t.set_slip_fixing(Some(2.0));
    t.set_slip_offering(Some(2.0));
    t.set_slip_choosing(true);
    assert_eq!(field(&mut t, "roi onl "), "roi onl ");
    assert_eq!((t.slip_offer(), t.slip_choices()), (None, vec![]));
}

#[test]
fn words_outside_the_chat_list_are_still_fixed() {
    let dir = TempDir::new("chat-words-others");
    let store = open(&dir.learned());
    for fixing in [Fixing::Cautious, Fixing::Strong] {
        assert_eq!(chat_typed(&store, fixing, false, "xem ", "phmi "), "phim ");
        assert_eq!(chat_typed(&store, fixing, false, "", "hieeuk "), "hiệu ");
    }
}

#[test]
fn chat_abbreviations_stay_where_they_do_not_expand() {
    let dir = TempDir::new("chat-abbreviations");
    let store = open(&dir.learned());
    let shorthand = ChatShorthand::open(None);
    for fixing in [Fixing::Cautious, Fixing::Strong] {
        for (keys, want) in [
            ("nta ", "nta "),
            ("ngta ", "ngta "),
            ("hnay ", "hnay "),
            ("khg ", "khg "),
            ("onl ", "onl "),
            ("ddh ", "đh "),
            ("ktx ", "ktx "),
            ("stk ", "stk "),
        ] {
            assert_eq!(
                chat_typed(&store, fixing, false, "roi ", keys),
                want,
                "{fixing:?}"
            );
        }
        let mut t = with(&store, at(fixing));
        t.set_wide_fixing(true);
        t.set_shorthand(Some(&shorthand));
        assert_eq!(field(&mut t, "roi nta "), "roi người ta ");
    }
}

/// Telex keys for `word`: letters with their marks, then the tone key.
pub(super) fn telex_keys(word: &str) -> String {
    let (mut keys, mut tone) = (String::new(), None);
    for c in word.chars() {
        let base = crate::text::without_diacritics(&c.to_string());
        let toneless = crate::text::without_tones(&c.to_string()).0;
        if base != c.to_string() || toneless != c.to_string() {
            tone = tone.or(match c {
                'á' | 'ấ' | 'ắ' | 'é' | 'ế' | 'í' | 'ó' | 'ố' | 'ớ' | 'ú' | 'ứ' | 'ý' => {
                    Some('s')
                }
                'à' | 'ầ' | 'ằ' | 'è' | 'ề' | 'ì' | 'ò' | 'ồ' | 'ờ' | 'ù' | 'ừ' | 'ỳ' => {
                    Some('f')
                }
                'ả' | 'ẩ' | 'ẳ' | 'ẻ' | 'ể' | 'ỉ' | 'ỏ' | 'ổ' | 'ở' | 'ủ' | 'ử' | 'ỷ' => {
                    Some('r')
                }
                'ã' | 'ẫ' | 'ẵ' | 'ẽ' | 'ễ' | 'ĩ' | 'õ' | 'ỗ' | 'ỡ' | 'ũ' | 'ữ' | 'ỹ' => {
                    Some('x')
                }
                'ạ' | 'ậ' | 'ặ' | 'ẹ' | 'ệ' | 'ị' | 'ọ' | 'ộ' | 'ợ' | 'ụ' | 'ự' | 'ỵ' => {
                    Some('j')
                }
                _ => None,
            });
        }
        keys += &base;
        let mark = match toneless.chars().next() {
            Some('đ') => "d",
            Some('â') => "a",
            Some('ê') => "e",
            Some('ô') => "o",
            Some('ă' | 'ơ' | 'ư') => "w",
            _ => "",
        };
        keys += mark;
    }
    keys.extend(tone);
    keys
}

#[test]
fn every_chat_word_shows_and_stays_at_its_space() {
    let dir = TempDir::new("chat-words-all");
    let store = open(&dir.learned());
    let (mut unshown, mut changed) = (Vec::new(), Vec::new());
    for word in include_str!("../../../../data/chat-words.txt").lines() {
        let keys = telex_keys(word);
        // The list holds alike at every level.
        let mut t = with(&store, at(Fixing::Strong));
        t.set_wide_fixing(true);
        t.set_slip_fixing(Some(2.0));
        let mut text = field(&mut t, &format!("roi {keys}"));
        // Keys that start no Vietnamese word show as typed until Space (`proo`).
        if t.preedit() != word && word != "prô" {
            unshown.push(format!("{keys} shows {:?}", t.preedit()));
            continue;
        }
        text += &field(&mut t, " ");
        if text != format!("roi {word} ") {
            changed.push(format!("{keys} -> {text:?}"));
        }
    }
    // A word Telex never shows would be listed for nothing.
    assert!(unshown.is_empty(), "{unshown:#?}");
    assert!(changed.is_empty(), "{changed:#?}");
}

/// Types `keys` as the Android keyboard does: each key a tap, the one on `key` also near
/// `near`, and a key that ends the word dropping stray keys.
fn tapped(t: &mut Typing, keys: &str, near: Option<(char, char)>) -> String {
    let mut text = String::new();
    for c in keys.chars() {
        // The engine clears this after every key.
        t.set_drop_kept_tail(" .,".contains(c));
        let near: Vec<(char, f64)> = (near.filter(|&(key, _)| key == c))
            .map(|(_, meant)| vec![(meant, 0.95)])
            .unwrap_or_default();
        if !t.key_tapped(key_of(c), &near) {
            text.push(c);
        }
        text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            text.truncate(text.len() - old.len());
            text += &new;
        }
    }
    text
}

#[test]
fn a_chat_word_keeps_the_tail_a_word_end_would_drop() {
    let dir = TempDir::new("chat-words-tail");
    let store = open(&dir.learned());
    // As the Android keyboard sets it.
    let guessing = Guessing {
        plain_words_meant: true,
        first_word_marked: true,
        next_words_always: true,
        space_settles: true,
        adds_marks: false,
        ..at(Fixing::Strong)
    };
    for near in [None, Some(('g', 'n'))] {
        let mut t = with(&store, guessing);
        t.set_wide_fixing(true);
        t.set_slip_fixing(Some(2.0));
        assert_eq!(tapped(&mut t, "ddag ", near), "đag ", "{near:?}");
    }
}

#[test]
fn keys_move_neither_into_nor_out_of_a_chat_word() {
    let dir = TempDir::new("chat-words-moves");
    let store = open(&dir.learned());
    for (keys, at_once, want) in [
        ("ddeeus roi ", true, "đếu roi "),
        ("muwf nafy ", true, "mừ này "),
        ("ddi truowc sddt ", true, "đi trước sđt "),
        ("ddi truowc sddt ", false, "đi trước sđt "),
    ] {
        let mut t = with(&store, at(Fixing::Strong));
        t.set_wide_fixing(true);
        t.set_moving_slipped_keys(true);
        t.set_moving_keys_at_once(at_once);
        assert_eq!(field(&mut t, keys), want, "at once: {at_once}");
    }
}

#[test]
fn a_learned_correction_leaves_a_chat_word() {
    use super::corrections::{correcting, learning, type_over};
    let dir = TempDir::new("chat-words-corrected");
    let store = learning(&dir);
    let mut t = correcting(&store);
    type_over(&mut t, "ddm", "ddem");
    type_over(&mut t, "ddm", "ddem");
    assert_eq!(typed(&mut t, "ddm "), "đm ");
    // The control: a word off the list learns the same way.
    type_over(&mut t, "ohim", "phims");
    type_over(&mut t, "ohim", "phims");
    assert_eq!(typed(&mut t, "ohim "), "phím ");
}

/// The Android keyboard's settings at `fixing`.
fn android(fixing: Fixing) -> Guessing {
    Guessing {
        plain_words_meant: true,
        first_word_marked: true,
        next_words_always: true,
        space_settles: true,
        adds_marks: false,
        ..at(fixing)
    }
}

#[test]
fn software_names_typed_right_stay() {
    let dir = TempDir::new("software-names");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for fixing in [Fixing::Cautious, Fixing::Strong] {
        for before in ["", "roi "] {
            for (keys, want) in [
                ("ngosen ", "ngosen "),
                ("ibus ", "ibus "),
                ("kde ", "kde "),
                ("kk ", "kk "),
                ("lts ", "lts "),
                ("niri ", "niri "),
                ("noto ", "noto "),
                ("tsf ", "tsf "),
                ("vni ", "vni "),
                ("phmi ", "phim "),
                ("khoongg ", "không "),
            ] {
                let mut t = with(&store, android(fixing));
                t.set_wide_fixing(true);
                t.set_slip_fixing(Some(4.0));
                let got = tapped(&mut t, &format!("{before}{keys}"), None);
                if got != format!("{before}{want}") {
                    wrong.push(format!("Android {fixing:?} {before:?}{keys:?}: {got:?}"));
                }
                let got = chat_typed(&store, fixing, true, before, keys);
                if got != want {
                    wrong.push(format!("desktop {fixing:?} {before:?}{keys:?}: {got:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Keys the keep list would hold if it took these spellings, though they are slips in common
/// Vietnamese words and fixing left them alone when typed as names.
#[test]
fn slips_spelling_a_name_in_vietnamese_words_still_fix() {
    let dir = TempDir::new("software-names-slips");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for fixing in [Fixing::Cautious, Fixing::Strong] {
        for (keys, near, want) in [
            ("thowif bian ddos ", Some(('b', 'g')), "thời gian đó "),
            ("hocj voz thuaatj ", Some(('z', 'x')), "học võ thuật "),
            ("ddo wps suaats ", Some(('w', 'a')), "đo áp suất "),
            ("troongf xeon canh ", None, "trồng xen canh "),
            ("ddooij tmux baor hieemr ", None, "đội mũ bảo hiểm "),
        ] {
            let mut t = with(&store, android(fixing));
            t.set_wide_fixing(true);
            t.set_slip_fixing(Some(4.0));
            let got = tapped(&mut t, keys, near);
            if got != want {
                wrong.push(format!("{fixing:?} {keys:?}: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn typed_dropping_stray_keys(store: &Store, keys: &str) -> String {
    typing_dropping_stray_keys(store, keys).1
}

/// Types `keys` with the Android keyboard's settings: stray keys may be dropped at every Space.
fn typing_dropping_stray_keys(store: &Store, keys: &str) -> (Typing, String) {
    let mut t = Typing::new(
        &Settings::default(),
        &Lists::new(super::ENGLISH, super::KEEP),
    );
    t.set_guessing(Guessing {
        fixing: Fixing::Strong,
        ..marking()
    });
    t.set_store(Some(store));
    t.set_slip_fixing(Some(4.0));
    t.set_slip_offering(Some(3.0));
    t.set_slip_choosing(true);
    t.set_wide_fixing(true);
    let mut text = String::new();
    for c in keys.chars() {
        // The engine turns this off after every key.
        t.set_drop_kept_tail(c == ' ');
        type_key(&mut t, &mut text, Key::Char(c));
    }
    (t, text)
}

#[test]
fn a_slip_of_the_whole_word_beats_dropping_its_last_keys() {
    let dir = TempDir::new("kept-slip");
    let store = open(&dir.learned());
    store.set_learning(false);
    for (keys, fixed) in [
        ("tooi khoomg ", "tôi không "),
        ("tooi khoobg ", "tôi không "),
        ("tooi ddiowcj ", "tôi được "),
        ("tooi giwets ", "tôi giết "),
        ("tooi thwes ", "tôi thế "),
        ("anh ngojy ", "anh ngọt "),
        ("tooi thaaysy ", "tôi thấy "),
    ] {
        assert_eq!(typed_dropping_stray_keys(&store, keys), fixed, "{keys:?}");
    }
}

#[test]
fn a_stray_key_after_a_word_is_still_dropped() {
    let dir = TempDir::new("kept-stray");
    let store = open(&dir.learned());
    store.set_learning(false);
    for (keys, fixed) in [
        ("tooi dduowcjd ", "tôi được "),
        ("tooi ddangg ", "tôi đang "),
        ("tooi muoonss ", "tôi muốn "),
        // No word near all the keys is sure enough to be made instead.
        ("ngaayd ", "ngây "),
        ("Ngaayd ", "Ngây "),
        ("choongd ", "chông "),
        ("vowj choongd ", "vợ chồng "),
    ] {
        assert_eq!(typed_dropping_stray_keys(&store, keys), fixed, "{keys:?}");
    }
}

#[test]
fn a_word_without_its_stray_key_still_offers_the_others() {
    let dir = TempDir::new("kept-stray-offers");
    let store = open(&dir.learned());
    store.set_learning(false);
    let (mut t, text) = typing_dropping_stray_keys(&store, "mook ");
    assert_eq!(text, "mô ");
    let offered = t.slip_choices();
    let at = offered.iter().position(|(_, new)| new == "môi ");
    let at = at.unwrap_or_else(|| panic!("{offered:?}"));
    assert_eq!(t.take_slip_choice(at), Some(("mô ".into(), "môi ".into())));
    type_key(&mut t, &mut String::new(), Key::Char('a'));
    assert_eq!(t.take_change(), None);
}

#[test]
fn backspace_after_an_offer_taken_keeps_it() {
    let dir = TempDir::new("kept-stray-taken");
    let store = open(&dir.learned());
    store.set_learning(false);
    let (mut t, _) = typing_dropping_stray_keys(&store, "mook ");
    let offered = t.slip_choices();
    let at = offered.iter().position(|(_, new)| new == "môi ").unwrap();
    t.take_slip_choice(at).unwrap();
    assert_eq!(t.undo_fix(), None);
    // Without a choice taken, Backspace gives the keys back.
    let (mut t, _) = typing_dropping_stray_keys(&store, "mook ");
    assert_eq!(t.undo_fix().as_deref(), Some("mô "));
    assert_eq!(t.preedit(), "môk");
}

#[test]
fn a_stray_key_with_a_capital_hides_no_offer() {
    let dir = TempDir::new("kept-stray-capital");
    let store = open(&dir.learned());
    store.set_learning(false);
    let (t, text) = typing_dropping_stray_keys(&store, "mooK ");
    assert_eq!(text, "môK ");
    let offered = t.slip_choices();
    assert!(offered.iter().any(|(_, new)| new == "mô "), "{offered:?}");
}

#[test]
fn a_stray_key_dropped_keeps_the_offer_for_the_word_before() {
    let dir = TempDir::new("kept-stray-before");
    let store = open(&dir.learned());
    store.set_learning(false);
    let offer = |keys: &str| {
        let (mut t, mut text) = typing_dropping_stray_keys(&store, "");
        for (i, c) in keys.chars().enumerate() {
            t.set_drop_kept_tail(c == ' ');
            let near: &[(char, f64)] = if i == 4 { &[('g', 0.95)] } else { &[] };
            t.key_tapped(Key::Char(c), near);
            text += &t.take_commit();
            if let Some((old, new)) = t.take_change() {
                text.truncate(text.len() - old.len());
                text += &new;
            }
        }
        (text, t.slip_offer())
    };
    let plain = offer("ddanf ddi ");
    assert!(plain.1.is_some(), "{plain:?}");
    assert_eq!(offer("ddanf ddiw "), plain);
}

#[test]
fn technical_words_typed_right_stay() {
    let dir = TempDir::new("technical-words");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for fixing in [Fixing::Off, Fixing::Strong] {
        for before in ["", "roi "] {
            for word in [
                "const",
                "csrf",
                "docx",
                "downarrow",
                "env",
                "netstat",
                "passwd",
                "rustup",
                "supset",
                "varrho",
                "varsigma",
                "xwayland",
                "zfs",
            ] {
                let keys = format!("{word} ");
                let got = chat_typed(&store, fixing, true, before, &keys);
                if got != keys {
                    wrong.push(format!("{fixing:?} {before:?}{keys:?}: {got:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Technical words left off the keep list, since they are slips in common Vietnamese words.
#[test]
fn slips_spelling_a_technical_word_still_fix() {
    let dir = TempDir::new("technical-words-slips");
    let store = open(&dir.learned());
    for (keys, want) in [
        ("cuda tooi ", "của tôi "),
        ("troff choiw ", "trò chơi "),
        ("thees hbar ", "thế hả "),
        ("vaof phuts xhost ", "vào phút chót "),
        ("vuoots vte ", "vuốt ve "),
    ] {
        assert_eq!(chat_typed(&store, Fixing::Strong, true, "", keys), want);
    }
}

/// Words the user adds to the spelling list are meant, though their keys start no syllable.
#[test]
fn words_added_to_the_dictionary_are_not_fixed() {
    let dir = TempDir::new("added-words");
    let store = open(&dir.learned());
    let lists = Lists::new(super::ENGLISH, super::KEEP);
    let typed = |lists: &Lists, keys: &str| {
        let mut t = Typing::new(&Settings::default(), lists);
        t.set_guessing(at(Fixing::Strong));
        t.set_store(Some(&store));
        t.set_wide_fixing(true);
        field(&mut t, keys)
    };
    let added = lists.with_dictionary_edits("frong\nfhay", "");
    for keys in ["frong ", "Frong ", "fhay ", "mowr frong "] {
        let want = keys.replace("mowr", "mở");
        assert_eq!(typed(&added, keys), want);
    }
    assert_eq!(typed(&lists, "frong "), "trong ");
    // Listed from the start, so still read as a slip of cổ.
    assert_eq!(typed(&added, "ddoof croo "), "đồ cổ ");
}

#[test]
fn words_of_the_user_kept_as_typed_are_not_fixed() {
    let dir = TempDir::new("kept-words");
    let store = open(&dir.learned());
    let lists = Lists::new(super::ENGLISH, super::KEEP);
    let typed = |lists: &Lists, keys: &str| {
        let mut t = Typing::new(&Settings::default(), lists);
        t.set_guessing(at(Fixing::Strong));
        t.set_store(Some(&store));
        t.set_wide_fixing(true);
        field(&mut t, keys)
    };
    let own = "tbong\r\nMihn\nhcung\nnhugn\nconf\nroé\n";
    assert_eq!(typed(&lists, "tbong "), "thong ");
    for both in [
        lists.with_dictionary_edits(own, "").with_kept_words(own),
        lists.with_kept_words(own).with_dictionary_edits(own, ""),
    ] {
        for keys in [
            "tbong ",
            "Tbong ",
            "mihn, ",
            "hcung ",
            "owr nhugn ",
            "docx ",
        ] {
            assert_eq!(typed(&both, keys), keys.replace("owr", "ở"));
        }
        assert_eq!(typed(&both, "conf roes "), "còn roé ");
        assert!(Arc::ptr_eq(&lists.english, &both.english));
    }
    assert_eq!(typed(&lists, "tbong "), "thong ", "the lists it came from");
}

/// Types `keys` as Windows does, with `own` added to the spelling list and kept as typed.
fn with_own_words(store: &Store, own: &str, at_once: bool, keys: &str) -> String {
    with_own_words_in(Settings::default(), store, own, at_once, keys)
}

fn with_own_words_in(
    settings: Settings,
    store: &Store,
    own: &str,
    at_once: bool,
    keys: &str,
) -> String {
    let lists = Lists::new(super::ENGLISH, super::KEEP)
        .with_dictionary_edits(own, "")
        .with_kept_words(own);
    let mut t = Typing::new(&settings, &lists);
    t.set_guessing(at(Fixing::Strong));
    t.set_store(Some(store));
    t.set_moving_slipped_keys(true);
    t.set_moving_keys_at_once(at_once);
    field(&mut t, keys)
}

#[test]
fn a_key_moved_back_keeps_its_word_with_short_typing() {
    let dir = TempDir::new("slip-short-typing");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for (own, keys, want) in [
        ("phải", "hieeu fair ", "hiều phải "),
        ("phải", "hieeu fail⌫r ", "hiều phải "),
        ("", "laaj prog ", "lập prog "),
        ("", "truowc skeg ", "trước skeg "),
        ("", "truowc sba ", "trước ba "),
    ] {
        let short = Settings {
            short_finals: true,
            short_onsets: true,
            ..Settings::default()
        };
        let text = with_own_words_in(short, &store, own, true, keys);
        if text != want {
            wrong.push(format!("{keys}: {text}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_key_moved_back_still_starts_a_word_of_the_user() {
    let dir = TempDir::new("slip-own-words");
    let store = open(&dir.learned());
    for (own, keys, want) in [
        ("sao", "truowc sao ", "trước sao "),
        ("sau", "hieeu sau ", "hiếu sau "),
        ("sen", "truowc sen ", "trước sen "),
        ("sale", "truowc sale ", "trước sale "),
        ("ssd", "truowc ssd ", "trước ssd "),
        ("figma", "hieeu figma ", "hiều figma "),
        ("jira", "hieeu jira ", "hiệu jira "),
        ("rmi", "hieeu rmi ", "hiểu rmi "),
        ("roé", "hieeu roes ", "hiểu roé "),
    ] {
        for at_once in [true, false] {
            let text = with_own_words(&store, own, at_once, keys);
            assert_eq!(text, want, "{own} at once {at_once}");
        }
    }
    // Built-in entries such as sba and ssw spell no word, where the keys after the first one do.
    for (keys, want) in [
        ("truowc sba giowf ", "trước ba giờ "),
        ("quooc ssw ", "quốc sư "),
        ("ddaas tayras cos nhaf ", "đất ấy có nhà "),
        ("ddaas tgif ", "đất gì "),
        ("vieej cai naays lamf ", "việc ai nấy làm "),
        ("ddaas tanh cos roongj khoong ", "đất anh có rộng không "),
        (
            "ddaas tai thif nguwowif ddos giuwx ",
            "đất ai thì người đó giữ ",
        ),
        ("truowc sitka ", "trước sitka "),
    ] {
        assert_eq!(with_own_words(&store, "", true, keys), want);
    }
    // The list also holds single letters, and a tone key alone starts no word.
    assert_eq!(with_own_words(&store, "", false, "truowc s "), "truowc s ");
    // A word typed right takes no key, and a key that only fits the word before still moves.
    for at_once in [true, false] {
        let text = with_own_words(&store, "sao", at_once, "nhaf sao ");
        assert_eq!(text, "nhà sao ");
        let text = with_own_words(&store, "sao", at_once, "truowc sddi ");
        assert_eq!(text, "trước đi ", "at once {at_once}");
    }
}

/// As Linux does: the words are in the dictionary, with no list of those kept as typed.
#[test]
fn a_word_only_in_the_users_dictionary_keeps_its_first_key() {
    let dir = TempDir::new("slip-own-dictionary");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for (own, keys, want) in [
        ("sbo", "truowc sbo ", "trước sbo "),
        ("sbo\nfbo", "hieeu fbo ", "hiều fbo "),
        // Without the word, the first key is a slip of the one before.
        ("", "truowc sbo ", "trước bo "),
    ] {
        for at_once in [true, false] {
            let lists = Lists::new(super::ENGLISH, super::KEEP).with_dictionary_edits(own, "");
            let mut t = Typing::new(&Settings::default(), &lists);
            t.set_guessing(at(Fixing::Strong));
            t.set_store(Some(&store));
            t.set_moving_slipped_keys(true);
            t.set_moving_keys_at_once(at_once);
            let text = field(&mut t, keys);
            if text != want {
                wrong.push((own, keys, at_once, text));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_word_of_the_user_with_marks_stays_as_composed() {
    let dir = TempDir::new("own-accented-words");
    let store = open(&dir.learned());
    let own = "đrăng\nknông\nphmí\ntbông\nnhgiã\ntrờii\nhôngg\n";
    let mut wrong = Vec::new();
    for (method, words) in [
        (
            "Telex",
            [
                ("ddrawng", "đrăng"),
                ("knoong", "knông"),
                ("phmis", "phmí"),
                ("tboong", "tbông"),
                ("nhgiax", "nhgiã"),
                ("trowfii", "trờii"),
                ("hoongg", "hôngg"),
            ],
        ),
        (
            "VNI",
            [
                ("d9ra8ng", "đrăng"),
                ("kno6ng", "knông"),
                ("phmi1", "phmí"),
                ("tbo6ng", "tbông"),
                ("nhgia4", "nhgiã"),
                ("tro72ii", "trờii"),
                ("ho6ngg", "hôngg"),
            ],
        ),
    ] {
        let lists = Lists::new(super::ENGLISH, super::KEEP)
            .with_dictionary_edits(own, "")
            .with_kept_words(own);
        let settings = Settings {
            input_method: method.into(),
            ..Settings::default()
        };
        for (wide, adds_marks) in [(false, false), (true, false), (true, true)] {
            for (keys, word) in words {
                let capital = |s: &str| {
                    let mut c = s.chars();
                    let first = c.next().unwrap();
                    first.to_uppercase().chain(c).collect::<String>()
                };
                for (keys, want) in [
                    (format!("{keys} "), format!("{word} ")),
                    (format!("{} ", capital(keys)), format!("{} ", capital(word))),
                    (format!("anh {keys} "), format!("anh {word} ")),
                    (format!("{keys} anh "), format!("{word} anh ")),
                ] {
                    let mut t = Typing::new(&settings, &lists);
                    t.set_guessing(Guessing {
                        adds_marks,
                        ..at(Fixing::Strong)
                    });
                    t.set_store(Some(&store));
                    t.set_wide_fixing(wide);
                    let text = field(&mut t, &keys);
                    if text != want {
                        wrong.push(format!(
                            "{method} wide {wide} marks {adds_marks} {keys:?}: {text:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_typo_the_table_holds_gets_no_marks_its_keys_did_not_type() {
    let dir = TempDir::new("table-typo-marks");
    let store = open(&dir.learned());
    for (keys, left, marked) in [
        ("nhinf fhay ", "nhìn fhay ", "nhìn thấy "),
        ("mowr frong ", "mở frong ", "mở rộng "),
    ] {
        for fixing in [Fixing::Cautious, Fixing::Strong] {
            assert_eq!(typed_with(&store, at(fixing), keys), left, "{fixing:?}");
        }
        assert_eq!(typed_with(&store, marking(), keys), marked);
    }
    // Marks the slipped keys did type stay, and a fix without any gets none later.
    for (keys, text) in [
        ("ddax cso ", "đã có "),
        ("ddax frowr ", "đã trở "),
        ("nhaf fhang ", "nhà hàng "),
        ("nhinf hco.", "nhìn cho."),
    ] {
        assert_eq!(typed_with(&store, at(Fixing::Cautious), keys), text);
    }
}

/// The j hit for k or h is also the key of the nặng tone, which no one typed here.
#[test]
fn a_mark_key_hit_by_mistake_gives_a_fixed_word_no_marks() {
    let dir = TempDir::new("mark-key-slip");
    let store = open(&dir.learned());
    let mut wrong = Vec::new();
    for (keys, wide, left, marked) in [
        ("ddax jhong ", false, "đã khong ", "đã không "),
        ("Ddax Jhong ", false, "Đã Khong ", "Đã Không "),
        ("laf ngjoi ", true, "là nguoi ", "là người "),
        ("ddax lanf viex ", true, "đã làn viec ", "đã làn viex "),
        // With nothing before it.
        ("jhong bieets ", true, "khong biết ", "không biết "),
        // A key that makes the tone of the word meant was no slip: a letter was left out.
        ("ddoo thj ", false, "đô thị ", "đô thị "),
        ("thinhf thjch ", false, "thình thịch ", "thình thịch "),
        // Marks the keys beside the ones typed do type stay.
        ("ddax jhoong ", false, "đã không ", "đã không "),
    ] {
        for (guessing, want) in [(at(Fixing::Strong), left), (marking(), marked)] {
            let mut t = telex();
            t.set_guessing(guessing);
            t.set_store(Some(&store));
            t.set_wide_fixing(wide);
            let text = field(&mut t, keys);
            if text != want {
                wrong.push(format!("{keys:?}: {text:?}, want {want:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_word_of_the_user_without_marks_gets_none() {
    let dir = TempDir::new("own-plain-words");
    let store = open(&dir.learned());
    let built_in = Lists::new(super::ENGLISH, super::KEEP);
    let in_dictionary = |own: &str| built_in.with_dictionary_edits(own, "");
    let mut wrong = Vec::new();
    for (lists, keys, want) in [
        // The words around it still get theirs.
        (in_dictionary("mac"), "toi mac ao ", "toi mac áo "),
        (in_dictionary("mac"), "Mac ao ", "Mac áo "),
        (in_dictionary("mac"), "toi macs ao ", "toi mác ao "),
        // A built-in word is the user's own only where the front end says so.
        (
            built_in.with_kept_words("toan"),
            "anh toan oi ",
            "anh toan ơi ",
        ),
        (in_dictionary("toan"), "anh toan oi ", "anh toàn ơi "),
        // A dictionary edited before a misspelt word was dropped still has it.
        (in_dictionary("viêc"), "lamf vieec ", "làm việc "),
        (built_in.clone(), "toi mac ao ", "toi mặc áo "),
        (built_in.clone(), "anh toan oi ", "anh toàn ơi "),
    ] {
        for wide in [false, true] {
            let mut t = Typing::new(&Settings::default(), &lists);
            t.set_guessing(Guessing {
                adds_marks: true,
                ..at(Fixing::Strong)
            });
            t.set_store(Some(&store));
            t.set_wide_fixing(wide);
            let text = field(&mut t, keys);
            if text != want {
                wrong.push(format!("{keys:?} wide {wide}: {text:?}, want {want:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
