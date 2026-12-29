// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The words BiAn offers after a word, and picking one.

use super::store::{TempDir, open, table};
use super::*;

pub(super) fn typing(store: &Store, change: impl Fn(&mut Settings)) -> Typing {
    let mut settings = Settings {
        input_method: BIAN.to_string(),
        bian_offers_words: true,
        ..Settings::default()
    };
    change(&mut settings);
    let mut t = Typing::new(&settings, &Lists::new("test", ""));
    t.set_store(Some(store));
    t.set_suggesting(true);
    t
}

/// Picks `word`, which the box must offer.
pub(super) fn pick(t: &mut Typing, text: &mut String, word: &str) {
    let offered = t.suggestions();
    let at = offered.iter().position(|w| w == word);
    let at = at.unwrap_or_else(|| panic!("no {word} in {offered:?} after {text:?}"));
    assert!(t.pick(at));
    *text += &t.take_commit();
}

/// One key of a front end that knows the field's text, `<` being Backspace.
fn press(t: &mut Typing, text: &mut String, c: char) {
    if c != '<' {
        let used = t.key(key_of(c));
        *text += &t.take_commit();
        if let Some((old, new)) = t.take_change() {
            assert!(text.ends_with(&old), "{text:?} should end with {old:?}");
            text.truncate(text.len() - old.len());
            *text += &new;
        }
        if !used {
            text.push(c);
        }
        return;
    }
    if t.preedit().is_empty()
        && let Some(last) = t.last_ended()
    {
        assert!(text.ends_with(&last), "{text:?} should end with {last:?}");
        t.reopen_committed(&last);
        text.truncate(text.len() - last.len());
    }
    if !t.key(Key::Backspace) {
        text.pop();
    }
    *text += &t.take_commit();
}

pub(super) fn type_into(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        press(t, text, c);
    }
}

pub(super) fn shown(t: &Typing, text: &str) -> String {
    format!("{text}{}", t.preedit())
}

#[test]
fn offers_the_words_that_come_next() {
    let dir = TempDir::new("bian-next");
    let store = open(&dir.learned());
    let after = |keys: &str| {
        let mut t = typing(&store, |_| {});
        type_into(&mut t, &mut String::new(), keys);
        t.suggestions()
    };
    assert!(after("vvtj").contains(&"nam".to_owned()));
    assert!(after("ka ").len() > 3, "{:?}", after("ka "));
    // Nothing before, in a word, after a mark, and after an English word shown early.
    for keys in ["", "vvtj.", "vvtj, ", "vvtj<", "vvtj nam"] {
        assert!(after(keys).is_empty(), "{keys:?}: {:?}", after(keys));
    }
}

#[test]
fn a_listed_name_gets_its_capital() {
    let dir = TempDir::new("bian-next-name");
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\nviệt nam\n";
    let store = Store::open(table(), names.as_bytes(), dir.learned()).unwrap();
    for (keys, want) in [("Vvtj", "Nam"), ("vvtj", "nam")] {
        let mut t = typing(&store, |_| {});
        let mut text = String::new();
        type_into(&mut t, &mut text, keys);
        pick(&mut t, &mut text, want);
        type_into(&mut t, &mut text, "<<");
        assert!(shown(&t, &text).ends_with(&want[..2]), "{text:?}");
    }
}

#[test]
fn offers_nothing_unless_asked() {
    let dir = TempDir::new("bian-next-off");
    let store = open(&dir.learned());
    let offered = |t: &mut Typing| {
        type_into(t, &mut String::new(), "vvtj");
        !t.suggestions().is_empty()
    };
    assert!(offered(&mut typing(&store, |_| {})));
    assert!(!offered(
        &mut typing(&store, |s| s.bian_offers_words = false)
    ));
    assert!(!offered(&mut typing(&store, |s| {
        s.output_charset = "TCVN3 (ABC)".to_string();
    })));
    let mut t = typing(&store, |_| {});
    t.set_suggesting(false);
    assert!(!offered(&mut t));
    let mut t = typing(&store, |_| {});
    t.set_private();
    assert!(!offered(&mut t));
    let mut t = typing(&store, |_| {});
    t.set_store(None);
    assert!(!offered(&mut t));
}

#[test]
fn a_picked_word_goes_on_as_a_typed_one() {
    let dir = TempDir::new("bian-pick");
    let store = open(&dir.learned());
    for (then, want) in [
        ("", "việt nam "),
        (",", "việt nam,"),
        (" ", "việt nam "),
        ("klg", "việt nam không"),
        ("<", "việt nam"),
        ("<<", "việt na"),
        ("<<gs", "việt náng "),
        ("< klg", "việt nam không"),
        // The letters after it start a word of their own.
        ("t ", "việt nam t "),
        ("test ", "việt nam test "),
    ] {
        for keys in ["vvtj", "vvt<tj", "vvtj "] {
            let mut t = typing(&store, |_| {});
            let mut text = String::new();
            type_into(&mut t, &mut text, keys);
            pick(&mut t, &mut text, "nam");
            type_into(&mut t, &mut text, then);
            assert_eq!(shown(&t, &text), want, "{keys:?} then {then:?}");
        }
    }
}

#[test]
fn backspace_opens_a_picked_word_in_each_layout() {
    let dir = TempDir::new("bian-pick-layout");
    let store = open(&dir.learned());
    for layout in [BianLayout::Standard, BianLayout::ShortReach] {
        let mut t = typing(&store, |s| s.bian_layout = layout);
        let mut text = String::new();
        type_into(&mut t, &mut text, "cos");
        pick(&mut t, &mut text, "một");
        type_into(&mut t, &mut text, "<");
        assert_eq!(shown(&t, &text), "có một");
        type_into(&mut t, &mut text, "<");
        assert_eq!(shown(&t, &text), "có môt");
        type_into(&mut t, &mut text, "j");
        assert_eq!(shown(&t, &text), "có một ");
    }
}

#[test]
fn an_old_list_is_not_picked_from() {
    let dir = TempDir::new("bian-pick-old");
    let store = open(&dir.learned());
    let changes: [fn(&mut Typing, &Store); 5] = [
        |t, _| assert!(t.key(Key::Char('n'))),
        |t, _| assert!(t.key(Key::Char('.'))),
        |t, _| t.reset(),
        |t, _| t.set_private(),
        |_, store| store.forget().unwrap(),
    ];
    for (at, change) in changes.iter().enumerate() {
        let mut t = typing(&store, |_| {});
        type_into(&mut t, &mut String::new(), "vvtj");
        assert!(!t.suggestions().is_empty());
        change(&mut t, &store);
        t.take_commit();
        assert!(!t.pick(0), "change {at}");
        assert_eq!(t.take_commit(), "", "change {at}");
    }
}

/// A phrase and a word a second Space changes tell the next word by their last words.
#[test]
fn reads_what_the_field_shows() {
    let dir = TempDir::new("bian-next-level");
    let store = open(&dir.learned());
    let next = |keys: &str, level| {
        let mut t = typing(&store, |s| s.bian_level = level);
        type_into(&mut t, &mut String::new(), keys);
        t.suggestions()
    };
    let (full, short) = (BianLevel::Full, BianLevel::Shortcuts);
    assert_eq!(next("y  ", short), next("yah ", full));
    assert_eq!(next("cry ", short), next("cbr yem ", full));
}

#[test]
fn picks_and_keys_leave_the_field_and_the_engine_in_step() {
    const KEYS: &[u8] = b"vtklgaeionmtdwsfrxjsfrxj   ,.;<<<5TES!!!!!!!!!!!!";
    let dir = TempDir::new("bian-pick-any");
    let store = open(&dir.learned());
    let levels = [
        BianLevel::Full,
        BianLevel::Shortcuts,
        BianLevel::CombinedKeys,
        BianLevel::Phrases,
    ];
    let (mut seed, mut picks) = (7_u32, 0);
    let mut random = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) as usize
    };
    let mut each = levels.map(|level| typing(&store, |s| s.bian_level = level));
    for round in 0..400 {
        let t = &mut each[round % 4];
        t.reset();
        let (mut text, mut keys) = (String::new(), String::new());
        for _ in 0..24 {
            let c = KEYS[random() % KEYS.len()] as char;
            keys.push(c);
            if c == '!' {
                let offered = t.suggestions();
                if !offered.is_empty() {
                    let word = &offered[random() % offered.len()];
                    let lead = if t.preedit().starts_with(' ') {
                        " "
                    } else {
                        ""
                    };
                    let before = format!("{text}{lead}");
                    pick(t, &mut text, word);
                    assert_eq!(shown(t, &text), format!("{before}{word} "), "{keys:?}");
                    picks += 1;
                }
                continue;
            }
            press(t, &mut text, c);
        }
    }
    assert!(picks > 500, "{picks}");
}

#[test]
fn offers_the_words_the_keys_go_on_to() {
    let dir = TempDir::new("bian-typing");
    let store = open(&dir.learned());
    let after = |keys: &str| {
        let mut t = typing(&store, |_| {});
        type_into(&mut t, &mut String::new(), keys);
        t.suggestions()
    };
    assert!(
        after("vvtj n").contains(&"nam".to_owned()),
        "{:?}",
        after("vvtj n")
    );
    assert!(
        after("vvtj N").contains(&"Nam".to_owned()),
        "{:?}",
        after("vvtj N")
    );
    for word in after("cos th") {
        assert!(word.starts_with(['t', 'T']), "{word}");
    }
    // Words of this onset only, at the first word too.
    assert!(!after("k").is_empty());
    // A third key leaves one more to press, and digits or marks start no word.
    for keys in ["ngn", "5", "vvtj5", ";"] {
        assert!(after(keys).is_empty(), "{keys:?}: {:?}", after(keys));
    }
}

/// Every word offered can be typed on from the keys, and a tap saves at least one press.
#[test]
fn offers_only_what_saves_a_key() {
    let dir = TempDir::new("bian-saves");
    let store = open(&dir.learned());
    for layout in [BianLayout::Standard, BianLayout::ShortReach] {
        for level in [BianLevel::Full, BianLevel::CombinedKeys] {
            let change = |s: &mut Settings| {
                s.bian_layout = layout;
                s.bian_level = level;
            };
            let mut box_keys = typing(&store, change);
            let mut other = typing(&store, change);
            for keys in ["k", "t", "ng", "ch", "vv", "tl", "tk", "dg", "dp"] {
                box_keys.reset();
                type_into(&mut box_keys, &mut String::new(), keys);
                for word in box_keys.suggestions() {
                    let one_more = ('a'..='z').chain([' ']).any(|end| {
                        other.reset();
                        let mut text = String::new();
                        type_into(&mut other, &mut text, &format!("{keys}{end}"));
                        text + other.preedit() == format!("{word} ")
                    });
                    assert!(!one_more, "{keys} offers {word}, one key away");
                }
            }
        }
    }
}

#[test]
fn a_pick_takes_the_place_of_the_open_keys() {
    let dir = TempDir::new("bian-pick-open");
    let store = open(&dir.learned());
    for (then, want) in [
        ("", "việt nam "),
        (",", "việt nam,"),
        ("<", "việt nam"),
        ("<<", "việt na"),
        ("test ", "việt nam test "),
    ] {
        let mut t = typing(&store, |_| {});
        let mut text = String::new();
        type_into(&mut t, &mut text, "vvtjn");
        pick(&mut t, &mut text, "nam");
        type_into(&mut t, &mut text, then);
        assert_eq!(shown(&t, &text), want, "then {then:?}");
    }
    // A list for other keys is refused, and the keys stay.
    let mut t = typing(&store, |_| {});
    let mut text = String::new();
    type_into(&mut t, &mut text, "vvtjn");
    assert!(!t.suggestions().is_empty());
    type_into(&mut t, &mut text, "o");
    let before = shown(&t, &text);
    assert!(!t.pick(0));
    assert_eq!(shown(&t, &text), before);
}

#[test]
fn a_pick_keeps_the_case_the_front_end_shows() {
    let dir = TempDir::new("bian-pick-case");
    let store = open(&dir.learned());
    for (as_shown, reopened) in [("Nam", "Na"), ("NAM", "NA"), ("nam", "na")] {
        for keys in ["vvtj", "vvtjn"] {
            let mut t = typing(&store, |_| {});
            let mut text = String::new();
            type_into(&mut t, &mut text, keys);
            let at = t.suggestions().iter().position(|w| w == "nam").unwrap();
            assert!(!t.pick_as(at, "nang"));
            assert!(t.pick_as(at, as_shown));
            text += &t.take_commit();
            assert_eq!(shown(&t, &text), format!("việt {as_shown} "));
            type_into(&mut t, &mut text, "<<");
            assert_eq!(shown(&t, &text), format!("việt {reopened}"));
        }
    }
}
