// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The words BiAn offers after a word, and picking one.

use super::store::{TempDir, open, table};
use super::*;

fn typing(store: &Store, change: impl Fn(&mut Settings)) -> Typing {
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
fn pick(t: &mut Typing, text: &mut String, word: &str) {
    let offered = t.suggestions();
    let at = offered.iter().position(|w| w == word);
    let at = at.unwrap_or_else(|| panic!("no {word} in {offered:?} after {text:?}"));
    assert!(t.pick(at));
    *text += &t.take_commit();
}

/// One key of a front end that knows the field's text, `<` being Backspace.
fn press(t: &mut Typing, text: &mut String, c: char) {
    if c != '<' {
        super::store::type_key(t, text, key_of(c));
        if t.preedit().is_empty() && !matches!(text.chars().last(), Some(last) if last == c) {
            // A letter always shows; anything else the engine left is typed by the field.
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

fn type_into(t: &mut Typing, text: &mut String, keys: &str) {
    for c in keys.chars() {
        press(t, text, c);
    }
}

fn shown(t: &Typing, text: &str) -> String {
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
    assert!(after("vvt j").is_empty());
    assert!(after("ka ").len() > 3, "{:?}", after("ka "));
    // Nothing before, in a word, after a mark, and after an English word shown early.
    for keys in ["", "vvtjn", "vvtj.", "vvtj, ", "vvtj<", "test"] {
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
    for round in 0..1200 {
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
                    let before = shown(t, &text);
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
