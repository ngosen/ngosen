// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A word reopened by Backspace right after its Space goes on as if the Space was never typed.

use super::store::{TempDir, open};
use super::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

const VOWELS: [(&str, &str); 6] = [
    ("aăâeêioôơuưy", ""),
    ("áắấéếíóốớúứý", "s1"),
    ("àằầèềìòồờùừỳ", "f2"),
    ("ảẳẩẻểỉỏổởủửỷ", "r3"),
    ("ãẵẫẽễĩõỗỡũữỹ", "x4"),
    ("ạặậẹệịọộợụựỵ", "j5"),
];

/// Ways to type `word`: the mark after its letter or at the end, `ươ` as two marks or one.
pub(super) fn ways(word: &str, vni: bool) -> Vec<String> {
    let mut tone = String::new();
    let mut letters = Vec::new();
    for c in word.chars() {
        let mut base = c;
        for (row, keys) in VOWELS {
            if let Some(at) = row.chars().position(|v| v == c) {
                base = VOWELS[0].0.chars().nth(at).unwrap();
                tone.extend(keys.chars().nth(usize::from(vni)));
            }
        }
        let (letter, telex, number) = match base {
            'ă' => ('a', 'w', '8'),
            'â' => ('a', 'a', '6'),
            'ê' => ('e', 'e', '6'),
            'ô' => ('o', 'o', '6'),
            'ơ' => ('o', 'w', '7'),
            'ư' => ('u', 'w', '7'),
            'đ' => ('d', 'd', '9'),
            plain => (plain, ' ', ' '),
        };
        letters.push((letter, if vni { number } else { telex }));
    }
    let type_with = |late: bool, one_horn: bool| {
        let (mut keys, mut marks) = (String::new(), String::new());
        for (i, &(letter, mark)) in letters.iter().enumerate() {
            keys.push(letter);
            let shared = one_horn
                && letter == 'u'
                && letters
                    .get(i + 1)
                    .is_some_and(|n| n.0 == 'o' && n.1 == mark);
            if mark != ' ' && !shared {
                if late { &mut marks } else { &mut keys }.push(mark);
            }
        }
        keys + &marks + &tone
    };
    let all: BTreeSet<String> = [(false, false), (false, true), (true, false), (true, true)]
        .into_iter()
        .map(|(late, one_horn)| type_with(late, one_horn))
        .collect();
    all.into_iter().collect()
}

/// `keys` and each way to leave one mark key out.
fn unfinished(keys: &str, vni: bool) -> Vec<String> {
    let marks = if vni { "123456789" } else { "wasfrxjeod" };
    let mut all = vec![keys.to_string()];
    for (at, key) in keys.char_indices().skip(1) {
        if marks.contains(key) {
            all.push(keys[..at].to_string() + &keys[at + 1..]);
        }
    }
    all
}

struct Difference {
    shown: String,
    keys: String,
    next: char,
    at_once: String,
    reopened: String,
}

/// Types each way to type a listed word with and without a Space and a Backspace before one more
/// key, and gives how many were tried and those that end up apart. Takes one word in `parts`.
fn sweep(
    t: &mut Typing,
    before: &str,
    vni: bool,
    (part, parts): (usize, usize),
) -> (usize, Vec<Difference>) {
    let listed: HashSet<&str> = LISTED_WORDS.lines().map(str::trim).collect();
    let mut sources = BTreeSet::new();
    for word in LISTED_WORDS
        .lines()
        .map(str::trim)
        .filter(|w| !w.is_empty() && !w.contains(' '))
    {
        for keys in ways(word, vni) {
            sources.extend(unfinished(&keys, vni));
        }
    }
    let (mut tried, mut apart) = (0, Vec::new());
    for keys in sources.iter().skip(part).step_by(parts) {
        t.reset();
        typed(t, before);
        typed(t, keys);
        let shown = t.preedit().to_string();
        for next in if vni { "123456789" } else { "waeodsfrxjz" }.chars() {
            t.reset();
            typed(t, before);
            let ended = typed(t, &format!("{keys}{next}"));
            let at_once = t.preedit().to_string();
            if !ended.is_empty() || !listed.contains(at_once.as_str()) {
                continue;
            }
            t.reset();
            typed(t, before);
            let ended = typed(t, &format!("{keys} "));
            // Space gives back the keys of a word it finds unfinished; one it fixes goes another way.
            let word = ended.trim_end();
            if word != shown && word != keys || t.take_change().is_some() {
                continue;
            }
            t.reopen_committed(word);
            typed(t, &next.to_string());
            tried += 1;
            let reopened = t.preedit().to_string();
            if reopened != at_once {
                let (shown, keys) = (word.to_string(), keys.clone());
                apart.push(Difference {
                    shown,
                    keys,
                    next,
                    at_once,
                    reopened,
                });
            }
        }
    }
    (tried, apart)
}

const PARTS: usize = 10;

/// Prints the count and each difference; one test for each case, as they take long.
fn count_apart(name: &str, method: &str, before: &str, guessing: bool) {
    let settings = Settings {
        input_method: method.to_string(),
        ..Settings::default()
    };
    let lists = Lists::new(ENGLISH, KEEP);
    let dir = TempDir::new(&format!("reopened-{method}-{}-{guessing}", before.trim()));
    let store = open(&dir.learned());
    store.set_learning(false);
    let part = |part| {
        let mut t = Typing::new(&settings, &lists);
        if guessing {
            t.set_store(Some(&store));
            t.set_guessing(Guessing {
                adds_marks: true,
                ..Guessing::default()
            });
        }
        sweep(&mut t, before, method == "VNI", (part, PARTS))
    };
    let (mut tried, mut apart) = (0, Vec::new());
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..PARTS).map(|at| s.spawn(move || part(at))).collect();
        for done in parts {
            let (more, found) = done.join().unwrap();
            tried += more;
            apart.extend(found);
        }
    });
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out = String::new();
    for d in &apart {
        let kind = if lists.english.contains(&d.shown) {
            "english"
        } else if d.shown.is_ascii() {
            "plain"
        } else {
            "marked"
        };
        *kinds.entry(kind).or_default() += 1;
        out += &format!(
            "  {name}: {kind} {} ({}) + {}: at once {}, reopened {}\n",
            d.shown, d.keys, d.next, d.at_once, d.reopened
        );
    }
    println!(
        "{name}: tried {tried}, apart {} {kinds:?}\n{out}",
        apart.len()
    );
}

#[test]
#[ignore = "measurement, not a check"]
fn count_telex_apart() {
    count_apart("Telex", "Telex", "", false);
}

#[test]
#[ignore = "measurement, not a check"]
fn count_telex_apart_after_a_word() {
    count_apart("Telex after nha", "Telex", "nha ", false);
}

#[test]
#[ignore = "measurement, not a check"]
fn count_telex_apart_after_an_english_word() {
    count_apart("Telex after the", "Telex", "the ", false);
}

#[test]
#[ignore = "measurement, not a check"]
fn count_telex_apart_while_guessing() {
    count_apart("Telex guessing after nha", "Telex", "nha ", true);
}

/// Any letter after a word with marks: those that leave plain letters where typing on from the
/// letters shown keeps the marks.
#[test]
#[ignore = "measurement, not a check"]
fn count_marks_lost() {
    let lists = Lists::new(ENGLISH, KEEP);
    let words: Vec<&str> = (LISTED_WORDS.lines().map(str::trim))
        .filter(|w| !w.is_ascii() && !w.contains(' '))
        .collect();
    let part = |part| {
        let mut t = Typing::new(&Settings::default(), &lists);
        let (mut tried, mut lost) = (0, Vec::new());
        for word in words.iter().skip(part).step_by(PARTS) {
            for (keys, next) in
                (ways(word, false).iter()).flat_map(|w| ('a'..='z').map(move |n| (w, n)))
            {
                t.reset();
                if typed(&mut t, &format!("{keys} ")).trim_end() != *word {
                    continue;
                }
                t.reopen_committed(word);
                typed(&mut t, &next.to_string());
                let reopened = t.preedit().to_string();
                t.reset();
                t.rebuild(word);
                typed(&mut t, &next.to_string());
                tried += 1;
                if reopened.is_ascii() && !t.preedit().is_ascii() {
                    lost.push(format!(
                        "{word} ({keys}) + {next}: {reopened}, not {}",
                        t.preedit()
                    ));
                }
            }
        }
        (tried, lost)
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..PARTS).map(|at| s.spawn(move || part(at))).collect();
        let (mut tried, mut lost) = (0, Vec::new());
        for done in parts {
            let (more, found) = done.join().unwrap();
            tried += more;
            lost.extend(found);
        }
        println!(
            "marks: tried {tried}, lost {}\n{}",
            lost.len(),
            lost.join("\n")
        );
    });
}

/// A word reopened twice, a letter typed on each time: the results that neither typing the keys at
/// once nor typing on from the letters shown gives.
#[test]
#[ignore = "measurement, not a check"]
fn count_twice_apart() {
    let lists = Lists::new(ENGLISH, KEEP);
    let words: Vec<&str> = (LISTED_WORDS.lines().map(str::trim))
        .filter(|w| !w.is_ascii() && !w.contains(' '))
        .step_by(5)
        .collect();
    let part = |part| {
        let mut t = Typing::new(&Settings::default(), &lists);
        let (mut tried, mut apart) = (0, Vec::new());
        for word in words.iter().skip(part).step_by(PARTS) {
            for keys in ways(word, false) {
                for (first, second) in ("sfrxjzawoedtn".chars())
                    .flat_map(|a| "sfrxjzawoedtn".chars().map(move |b| (a, b)))
                {
                    t.reset();
                    let once = typed(&mut t, &format!("{keys} ")).trim_end().to_string();
                    t.reopen_committed(&once);
                    let twice = typed(&mut t, &format!("{first} ")).trim_end().to_string();
                    t.reopen_committed(&twice);
                    let reopened = typed(&mut t, &format!("{second} "));
                    t.reset();
                    t.rebuild(&twice);
                    let from_letters = typed(&mut t, &format!("{second} "));
                    t.reset();
                    let at_once = typed(&mut t, &format!("{keys}{first}{second} "));
                    tried += 1;
                    if reopened != from_letters && reopened != at_once {
                        apart.push(format!(
                            "{keys}␣{first}␣{second} ({once}, {twice}): {reopened}, letters {from_letters}, at once {at_once}"
                        ));
                    }
                }
            }
        }
        (tried, apart)
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..PARTS).map(|at| s.spawn(move || part(at))).collect();
        let (mut tried, mut apart) = (0, Vec::new());
        for done in parts {
            let (more, found) = done.join().unwrap();
            tried += more;
            apart.extend(found);
        }
        println!(
            "twice: tried {tried}, apart from both {}\n{}",
            apart.len(),
            apart.join("\n")
        );
    });
}

/// What digits, punctuation and tone keys make of a reopened word, to compare two builds.
#[test]
#[ignore = "measurement, not a check"]
fn print_reopened_with_more() {
    let lists = Lists::new(ENGLISH, KEEP);
    let words: Vec<&str> = (LISTED_WORDS.lines().map(str::trim))
        .filter(|w| !w.contains(' ') && crate::text::tone_of(w) != 0)
        .collect();
    let (words, lists) = (&words, &lists);
    std::thread::scope(|s| {
        for method in ["Telex", "VNI", "VIQR", "Telex + VNI"] {
            for restore_non_vietnamese in [true, false] {
                s.spawn(move || {
                    let mut t = Typing::new(
                        &Settings {
                            input_method: method.to_string(),
                            restore_non_vietnamese,
                            ..Settings::default()
                        },
                        lists,
                    );
                    for word in words.iter().step_by(4) {
                        for more in [
                            "2",
                            "3",
                            "4",
                            "20",
                            "2026",
                            "35",
                            "?",
                            "'",
                            "`",
                            "~",
                            ".",
                            "?.",
                            "'s",
                            "f",
                            "r",
                            "x",
                            "fs",
                            "rj",
                            "f⌫",
                            "2⌫",
                            "?⌫",
                            "fx⌫⌫",
                            "n",
                            "a",
                            "nh",
                            "2225",
                            "1234",
                            "5321",
                            "?...",
                            "...",
                            "!?",
                            "''",
                            "?!.",
                            "ff",
                            "frxj",
                            "2s",
                            "25s",
                            "2025f",
                            "s2",
                            "f25j",
                            "2␣5",
                            "2␣3",
                            "2␣2026",
                            "2␣25",
                            "25␣1",
                            "20⌫␣5",
                            "2n⌫␣5",
                            "2.␣5",
                            "2␣s",
                            "f␣2",
                            "02n⌫",
                            "12n⌫",
                            "x2⌫",
                            "x20⌫⌫",
                            "x20⌫",
                            "f25⌫⌫",
                            "1s⌫",
                            "2f⌫",
                            "s1⌫",
                            "2n⌫⌫",
                            "25n⌫⌫⌫",
                            "x2⌫n",
                            "202⌫⌫⌫",
                            "1s⌫s",
                        ] {
                            t.reset();
                            let mut keys = ways(word, !method.starts_with("Telex")).remove(0);
                            if method == "VIQR" {
                                keys = (keys.chars())
                                    .map(|c| {
                                        c.to_digit(10)
                                            .map_or(c, |n| b" '`?~.^+(d"[n as usize].into())
                                    })
                                    .collect();
                            }
                            if reopening(&mut t, &format!("{keys} ")).trim_end() != *word {
                                continue;
                            }
                            t.reset();
                            let text = reopening(&mut t, &format!("{keys}␣{more} "));
                            println!(
                                "MORE {method} {restore_non_vietnamese} {word} {more} = {text}"
                            );
                        }
                    }
                });
            }
        }
    });
}

/// A listed word reopened for another tone, then again for its own: those that do not come back.
#[test]
#[ignore = "measurement, not a check"]
fn count_tones_not_put_back() {
    count_tones("Telex");
}

#[test]
#[ignore = "measurement, not a check"]
fn count_vni_tones_not_put_back() {
    count_tones("VNI");
}

fn count_tones(method: &str) {
    let vni = method == "VNI";
    let lists = Lists::new(ENGLISH, KEEP);
    let words: Vec<&str> = (LISTED_WORDS.lines().map(str::trim))
        .filter(|w| !w.contains(' ') && crate::text::tone_of(w) != 0)
        .collect();
    let part = |part| {
        let mut t = Typing::new(
            &Settings {
                input_method: method.to_string(),
                ..Settings::default()
            },
            &lists,
        );
        let (mut tried, mut lost) = (0, Vec::new());
        for word in words.iter().skip(part).step_by(PARTS) {
            for keys in ways(word, vni) {
                let own = keys.chars().next_back().unwrap();
                for other in if vni { "12345" } else { "sfrxj" }
                    .chars()
                    .filter(|&key| key != own)
                {
                    t.reset();
                    if reopening(&mut t, &format!("{keys} ")).trim_end() != *word {
                        continue;
                    }
                    t.reset();
                    tried += 1;
                    let back = reopening(&mut t, &format!("{keys}␣{other}␣{own} "));
                    if back.trim_end() != *word {
                        lost.push(format!("{word} ({keys}) {other} {own}: {back}"));
                    }
                    t.reset();
                    // Erased while it shows as a key; a tone the word can have is no key to erase.
                    let shown = reopening(&mut t, &format!("{keys}␣{other}"));
                    t.reset();
                    let back = reopening(&mut t, &format!("{keys}␣{other}⌫ "));
                    if shown.ends_with(other) && back.trim_end() != *word {
                        lost.push(format!("{word} ({keys}) {other} ⌫: {back}"));
                    }
                }
            }
        }
        (tried, lost)
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..PARTS).map(|at| s.spawn(move || part(at))).collect();
        let (mut tried, mut lost) = (0, Vec::new());
        for done in parts {
            let (more, found) = done.join().unwrap();
            tried += more;
            lost.extend(found);
        }
        println!(
            "tones: tried {tried}, not put back {}\n{}",
            lost.len(),
            lost.join("\n")
        );
    });
}

#[test]
#[ignore = "measurement, not a check"]
fn count_vni_apart() {
    count_apart("VNI", "VNI", "", false);
}

/// Types `before`, then `keys` with a Space and a Backspace at each `␣`, reopening the word typed
/// last as the front end does. Gives the text in the field and the word left open.
pub(super) fn reopening(t: &mut Typing, keys: &str) -> String {
    let mut field = String::new();
    for c in keys.chars() {
        if c != '␣' {
            t.key(key_of(c));
            field += &t.take_commit();
            continue;
        }
        t.key(Key::Char(' '));
        field += &t.take_commit();
        field.pop();
        let word = field.split(' ').next_back().unwrap_or_default().to_string();
        field.truncate(field.len() - word.len());
        t.reopen_committed(&word);
    }
    field + t.preedit()
}

#[test]
fn a_reopened_word_goes_on_from_its_keys() {
    for (keys, text) in [
        ("ddaay␣s", "đấy"),
        ("toon␣s", "tốn"),
        ("nguoif␣w", "người"),
        ("duongf␣w", "dường"),
        ("mungj␣wf", "mừng"),
        ("tiees␣f", "tiề"),
        // Ended and reopened twice, and with a key too many.
        ("ddaay␣␣s", "đấy"),
        ("ddaay␣sf", "đầy"),
        // A key taken back before the word ended.
        ("ddaayf⌫y␣s", "đấy"),
        // Erasing goes by the letters shown.
        ("nuwaz␣⌫", "nuwa"),
        ("ddaay␣⌫s", "đấ"),
        // English words take the letter.
        ("down␣s", "downs"),
        ("her␣s", "hers"),
        ("Mirza␣s ", "Mirzas "),
        // A word shown with marks keeps them.
        ("kee␣n", "kên"),
        ("kee␣n⌫ ", "kê "),
        ("bois␣t⌫.", "bói."),
        // Reopened once more, a letter that took its mark back stays a letter.
        ("baos␣s␣r.", "baosr."),
    ] {
        assert_eq!(reopening(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn a_reopened_word_takes_the_right_tone_after_one_it_cannot_have() {
    for (keys, text) in [
        ("nguowif␣s␣f ", "người "),
        ("nguowif␣sf ", "người "),
        ("dduowcj␣f␣j ", "được "),
        ("nuocws␣f␣s ", "nước "),
        ("mootj␣f␣j ", "một "),
        ("bieets␣r␣s ", "biết "),
        ("hocj␣f␣j ", "học "),
        ("vieecj␣f␣j ", "việc "),
        ("vieecj␣f␣r␣j ", "việc "),
        ("vieecj␣frj ", "việc "),
        ("vieecj␣fj", "việc"),
        ("Nguowif␣s␣f ", "Người "),
        ("cacs␣z", "cac"),
    ] {
        assert_eq!(reopening(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn backspace_after_a_tone_a_reopened_word_cannot_have_gives_the_word_back() {
    for (keys, text) in [
        ("dduowcj␣f⌫ ", "được "),
        ("dduowcj␣f⌫s ", "đước "),
        ("dduowcj␣fx⌫⌫ ", "được "),
        ("nguowif␣s⌫ ", "người "),
        ("vieecj␣f⌫ ", "việc "),
        // The next key finds the word as it was before the wrong one.
        ("mootj␣j ", "một "),
        ("mootj␣f⌫j ", "một "),
        ("dduowcj␣f⌫f⌫ ", "được "),
        ("Nguowif␣s⌫ ", "Người "),
    ] {
        assert_eq!(reopening(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn a_vni_word_reopened_twice_takes_the_right_tone_after_a_wrong_digit() {
    for restore_non_vietnamese in [true, false] {
        for (keys, text) in [
            ("d9uoc75␣2␣5 ", "được "),
            ("nguoi72␣1␣2 ", "người "),
            ("Viet65␣2␣5 ", "Việt "),
            ("Viet65␣2␣1 ", "Viết "),
            ("Viet65␣2⌫ ", "Việt "),
            ("d9uoc75␣2⌫ ", "được "),
            ("d9uoc75␣2␣⌫ ", "được "),
        ] {
            let settings = Settings {
                input_method: "VNI".to_string(),
                restore_non_vietnamese,
                ..Settings::default()
            };
            assert_eq!(reopening(&mut typing(settings), keys), text, "{keys}");
        }
    }
}

#[test]
fn a_reopened_word_keeps_its_tone_before_digits_and_punctuation() {
    for (method, keys, text) in [
        ("VNI", "Viet65␣2026 ", "Việt2026 "),
        ("VNI", "Viet65␣2225 ", "Việt2225 "),
        ("VNI", "Viet65␣25 ", "Việt25 "),
        ("VNI", "Viet65␣2n⌫␣5 ", "Việt25 "),
        ("VNI", "Viet65␣2␣3␣5 ", "Việt235 "),
        ("VNI", "Viet65␣2␣05 ", "Việt205 "),
        ("VNI", "Viet65␣20⌫␣5 ", "Việt25 "),
        ("VIQR", "ho.c␣? ", "học? "),
        ("VIQR", "ca'c␣? ", "các? "),
        ("VIQR", "ho.c␣?... ", "học?... "),
        ("Telex + VNI", "Viet65␣25s ", "Việt25s "),
        ("Telex + VNI", "Viet65␣2s ", "Việt2s "),
        ("Telex + VNI", "Viet65␣25␣s ", "Việt25s "),
    ] {
        let settings = Settings {
            input_method: method.to_string(),
            restore_non_vietnamese: false,
            ..Settings::default()
        };
        assert_eq!(reopening(&mut typing(settings), keys), text, "{keys}");
    }
}

#[test]
fn digits_after_a_reopened_word_keep_its_tone_with_the_restore_on() {
    for (keys, text) in [
        ("viet65␣2026", "việt2026"),
        ("viet65␣2026 ", "việt2026 "),
        ("viet65␣25 ", "việt25 "),
        ("viet65␣25.", "việt25."),
        ("viet65␣25⌫", "việt2"),
        ("viet65␣2⌫", "việt"),
        ("Mot65␣2 ", "Một2 "),
        ("d9uoc75␣24 ", "được24 "),
        ("nguoi72␣2026 ", "người2026 "),
        // The digit gives a tone the word can have.
        ("ban1␣2 ", "bàn "),
        ("viet65␣1 ", "viết "),
        ("viet65␣2␣5 ", "việt "),
    ] {
        let vni = Settings {
            input_method: "VNI".to_string(),
            ..Settings::default()
        };
        assert_eq!(reopening(&mut typing(vni), keys), text, "{keys}");
    }
    for (keys, text) in [
        ("thocs␣2 ", "thóc2 "),
        ("vieetj␣2026 ", "việt2026 "),
        ("vieetj␣25⌫", "việt2"),
        ("vieetj␣25⌫ ", "việt2 "),
        ("thocs␣2␣a ", "thóc2a "),
    ] {
        assert_eq!(reopening(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn a_macro_key_ending_in_a_digit_works_on_a_reopened_word() {
    for keys in ["thocs␣2 ", "thoc2 "] {
        let mut t = telex();
        t.set_macros(Some(&Macros::new([("thoc2", "example")], true)));
        assert_eq!(reopening(&mut t, keys), "example ", "{keys}");
    }
}

#[test]
fn the_macro_shown_on_a_reopened_word_wins_over_its_keys() {
    let mut t = telex();
    let macros = [("thoc2", "keys"), ("thóc2", "shown")];
    t.set_macros(Some(&Macros::new(macros, true)));
    assert_eq!(reopening(&mut t, "thocs␣2 "), "shown ");
}

#[test]
fn tab_expands_a_macro_key_typed_on_a_reopened_word() {
    let mut t = telex();
    t.set_macros(Some(&Macros::new([("thoc2", "example")], true)));
    t.reopen_committed("thóc");
    t.key(Key::Char('2'));
    assert!(t.engine.process_key_event(crate::engine::KEY_TAB, 0));
    assert_eq!(t.take_commit(), "example");
}

#[test]
fn enter_expands_the_macro_shown_on_a_reopened_word() {
    let mut t = telex();
    let macros = [("thoc2", "keys"), ("thóc2", "shown")];
    t.set_macros(Some(&Macros::new(macros, true)));
    t.reopen_committed("thóc");
    assert_eq!(typed(&mut t, "2⏎").trim_end(), "shown");
}

#[test]
fn an_english_word_after_a_digit_still_shows_its_keys() {
    let mut t = telex();
    t.reopen_committed("việt");
    assert_eq!(typed(&mut t, "2book "), "việt2book ");
    t.reopen_committed("việt");
    assert_eq!(typed(&mut t, "25⌫book "), "việt2book ");
}

#[test]
fn backspace_commits_what_it_leaves_shown() {
    let mut t = typing(Settings {
        input_method: "Telex + VNI".to_string(),
        restore_non_vietnamese: false,
        ..Settings::default()
    });
    t.reopen_committed("quận");
    typed(&mut t, "2as⌫");
    let shown = t.preedit().to_string();
    assert_eq!(typed(&mut t, " "), format!("{shown} "));
    let mut t = telex();
    t.reopen_committed("quá");
    assert_eq!(typed(&mut t, "x2⌫ "), "quã ");
    let mut t = typing(Settings {
        input_method: "Telex + VNI".to_string(),
        ..Settings::default()
    });
    t.reopen_committed("bồ");
    assert_eq!(typed(&mut t, "2⌫ "), "bồ ");
}

#[test]
fn digits_used_as_tone_keys_do_not_come_back() {
    let mut t = typing(Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    });
    assert_eq!(reopening(&mut t, "thang1␣02n⌫ "), "thàng ");
    t.set_macros(Some(&Macros::new([("chan", "example")], true)));
    t.reopen_committed("chán");
    assert_eq!(typed(&mut t, "02n⌫ "), "chàn ");
}

#[test]
fn a_tone_typed_on_a_reopened_word_outlives_the_digits_after_it() {
    let mut t = telex();
    t.reopen_committed("quá");
    assert_eq!(typed(&mut t, "x20⌫⌫ "), "quã ");
    t.reopen_committed("quá");
    assert_eq!(typed(&mut t, "r2⌫tj "), "quạt ");
    t.set_macros(Some(&Macros::new([("qua", "example")], true)));
    t.reopen_committed("quá");
    assert_eq!(typed(&mut t, "f25⌫⌫ "), "quà ");
}

#[test]
fn erasing_a_letter_after_a_digit_used_as_a_tone_key_keeps_that_tone() {
    let mut t = typing(Settings {
        input_method: "Telex + VNI".to_string(),
        ..Settings::default()
    });
    t.reopen_committed("việt");
    assert_eq!(typed(&mut t, "1s⌫ "), "viết ");
}

#[test]
fn a_word_reopened_with_a_digit_shows_its_own_tone() {
    let mut t = telex();
    t.reopen_committed("thóc");
    t.reset();
    t.reopen_committed("thọc2");
    assert_eq!(t.preedit(), "thọc2");
}

#[test]
fn a_tone_key_used_on_a_reopened_word_is_no_digit_later() {
    let mut t = typing(Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    });
    t.reopen_committed("việt");
    typed(&mut t, "1");
    assert_eq!(t.preedit(), "viết");
    typed(&mut t, "x");
    assert_eq!(t.preedit(), "viếtx");
    let mut t = telex();
    t.reopen_committed("việt");
    typed(&mut t, "s2025");
    assert_eq!(t.preedit(), "viết2025");
}

#[test]
fn backspace_after_space_dropped_a_late_tone_erases_a_letter() {
    let mut t = telex();
    assert_eq!(reopening(&mut t, "vieecj␣f"), "việcf");
    t.set_drop_kept_tail(true);
    t.key(Key::Char(' '));
    assert_eq!(t.take_commit(), "việc ");
    t.reopen_committed("việc");
    t.key(key_of('⌫'));
    assert_eq!(t.preedit(), "việ");
}

#[test]
fn a_digit_after_a_late_tone_goes_alone_when_committed_without_a_key() {
    for (more, text) in [("⌫", "Việtf"), ("j", "Việtf2j")] {
        let mut t = typing(Settings {
            restore_non_vietnamese: false,
            ..Settings::default()
        });
        assert_eq!(reopening(&mut t, "Vieetj␣f2"), "Việtf2");
        t.commit_word();
        assert_eq!(t.take_commit(), "Việtf2");
        t.reopen_committed("Việtf2");
        assert_eq!(reopening(&mut t, more), text, "{more}");
    }
}

#[test]
fn backspace_after_a_macro_gives_no_reopened_word_back() {
    let mut t = telex();
    t.set_macros(Some(&Macros::new([("hocf", "example")], true)));
    assert_eq!(reopening(&mut t, "hocj␣f␣⌫"), "exampl");
}

#[test]
fn a_key_for_the_same_tone_takes_it_off_a_reopened_word() {
    let both = Settings {
        input_method: "Telex + VNI".to_string(),
        ..Settings::default()
    };
    for (keys, text) in [
        ("bas␣1 ", "ba1 "),
        ("bas1 ", "ba1 "),
        ("bas␣s ", "bas "),
        ("bas␣1⌫ ", "ba "),
    ] {
        assert_eq!(reopening(&mut typing(both.clone()), keys), text, "{keys}");
    }
}

#[test]
fn a_mark_key_that_is_no_letter_goes_with_the_reopened_word() {
    let brackets = Settings {
        brackets: BracketMode::NonStart,
        ..Settings::default()
    };
    for (settings, keys) in [
        (brackets, "b[␣x"),
        (
            Settings {
                input_method: "VIQR".to_string(),
                ..Settings::default()
            },
            "dda^y␣'",
        ),
    ] {
        let without = keys.replace('␣', "");
        let at_once = reopening(&mut typing(settings.clone()), &without);
        assert!(!at_once.is_ascii(), "{at_once}");
        assert_eq!(reopening(&mut typing(settings), keys), at_once, "{keys}");
    }
}

#[test]
fn a_reopened_word_still_follows_the_word_before_it() {
    let after_english = reopening(&mut telex(), "the thi␣s");
    assert_eq!(after_english, reopening(&mut telex(), "the this"));
    assert_eq!(reopening(&mut telex(), "nha thi␣s"), "nha thí");
}

#[test]
fn a_word_reopened_after_a_reset_forgets_the_text_before_it() {
    let mut t = telex();
    typed(&mut t, "the thi ");
    t.reset();
    t.reopen_committed("thi");
    typed(&mut t, "s");
    assert_eq!(t.preedit(), "thí");
}

#[test]
fn a_word_typed_short_reopens_as_shown() {
    let short = Settings {
        short_finals: true,
        ..Settings::default()
    };
    assert_eq!(reopening(&mut typing(short), "cuwowg␣w"), "cươngw");
}

#[test]
fn a_private_field_keeps_no_keys_to_reopen_a_word_by() {
    let mut t = typing(preferring_english());
    typed(&mut t, "ddaay ");
    t.set_private();
    t.reopen_committed("đây");
    typed(&mut t, "s");
    assert_eq!(t.preedit(), "days");
    let mut t = typing(preferring_english());
    t.set_private();
    assert_eq!(reopening(&mut t, "ddaay␣s"), "days");
}
