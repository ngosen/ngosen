// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Types sentences that mix Vietnamese and English as someone who never leaves Vietnamese mode
//! and never corrects a word, and lists the words that come out wrong.
//!
//! `tests/corpus/wrong-words.tsv` holds the list for the sentences in `tests/corpus`. After a
//! change to the typing rules, run with `NGOSEN_UPDATE_WRONG_WORDS=1` and review the diff.
//! `NGOSEN_TYPING_CORPUS=<dir>` types the `.txt` files of another folder and only prints the
//! counts (`cargo test --test lazy_typist -- --nocapture`).

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use ngosen_bamboo::typing::{Key, Lists, Settings, Typing};

/// Telex keys of each vowel, then the vowel without a tone and with huyền, sắc, hỏi, ngã, nặng.
const VOWELS: [(&str, &str); 12] = [
    ("a", "aàáảãạ"),
    ("aw", "ăằắẳẵặ"),
    ("aa", "âầấẩẫậ"),
    ("e", "eèéẻẽẹ"),
    ("ee", "êềếểễệ"),
    ("i", "iìíỉĩị"),
    ("o", "oòóỏõọ"),
    ("oo", "ôồốổỗộ"),
    ("ow", "ơờớởỡợ"),
    ("u", "uùúủũụ"),
    ("uw", "ưừứửữự"),
    ("y", "yỳýỷỹỵ"),
];
const TONE_KEYS: [&str; 6] = ["", "f", "s", "r", "x", "j"];

/// Where a typist puts the tone key.
#[derive(Clone, Copy)]
enum TonePlace {
    WordEnd,
    AfterItsVowel,
    AfterVowels,
}

/// The Telex keys and tone key of a lowercase letter; None for a letter typed as it is.
fn telex_letter(letter: char) -> Option<(&'static str, &'static str)> {
    if letter == 'đ' {
        return Some(("dd", ""));
    }
    VOWELS.iter().find_map(|(keys, forms)| {
        let tone = forms.chars().position(|form| form == letter)?;
        Some((*keys, TONE_KEYS[tone]))
    })
}

fn is_horned_o(letter: char) -> bool {
    VOWELS[8].1.contains(letter)
}

/// The keys a Telex typist presses for `word`, a run of letters.
fn telex_keys(word: &str, place: TonePlace) -> String {
    let letters: Vec<char> = word.chars().collect();
    let mut keys = String::new();
    let mut tone = "";
    let mut tone_waits_for_consonant = false;
    for (i, &letter) in letters.iter().enumerate() {
        let lower = letter.to_lowercase().next().unwrap();
        let Some((letter_keys, letter_tone)) = telex_letter(lower) else {
            assert!(
                letter.is_ascii(),
                "no Telex keys for {letter:?} in {word:?}"
            );
            if tone_waits_for_consonant {
                keys += tone;
                tone = "";
                tone_waits_for_consonant = false;
            }
            keys.push(letter);
            continue;
        };
        let next_is_horned_o = letters
            .get(i + 1)
            .and_then(|next| next.to_lowercase().next())
            .is_some_and(is_horned_o);
        // `uow` is the usual way to type ươ.
        let letter_keys = if letter_keys == "uw" && next_is_horned_o {
            "u"
        } else {
            letter_keys
        };
        let mut letter_keys = letter_keys.chars();
        let first = letter_keys.next().unwrap();
        keys.push(if letter.is_uppercase() {
            first.to_ascii_uppercase()
        } else {
            first
        });
        keys.extend(letter_keys);
        if !letter_tone.is_empty() {
            tone = letter_tone;
        }
        match place {
            TonePlace::WordEnd => {}
            TonePlace::AfterItsVowel => {
                keys += tone;
                tone = "";
            }
            TonePlace::AfterVowels => tone_waits_for_consonant = !tone.is_empty(),
        }
    }
    keys + tone
}

fn hash(text: &str, salt: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325 ^ salt;
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Most typists put the tone last; the rest type it as soon as they can.
fn tone_place(line: &str, word_index: usize) -> TonePlace {
    match hash(line, word_index as u64) % 20 {
        0..12 => TonePlace::WordEnd,
        12..17 => TonePlace::AfterItsVowel,
        _ => TonePlace::AfterVowels,
    }
}

/// The keys for a whole line: letters as Telex, everything else as it is.
fn line_keys(line: &str) -> String {
    let mut keys = String::new();
    let mut word = String::new();
    let mut words = 0;
    for c in line.chars().chain(std::iter::once(' ')) {
        if c.is_alphabetic() {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            keys += &telex_keys(&word, tone_place(line, words));
            words += 1;
            word.clear();
        }
        keys.push(c);
    }
    keys.pop();
    keys
}

fn type_keys(lists: &Lists, keys: &str) -> String {
    let mut typing = Typing::new(&Settings::default(), lists);
    let mut field = String::new();
    for c in keys.chars() {
        let took = typing.key(Key::Char(c));
        field += &typing.take_commit();
        if !took {
            field.push(c);
        }
    }
    typing.key(Key::Enter);
    field + &typing.take_commit()
}

struct Wrong {
    meant: String,
    got: String,
    keys: String,
}

#[derive(Default)]
struct Count {
    words: usize,
    wrong: usize,
}

#[derive(Default)]
struct Group {
    /// Lines are split in two halves by their text: rules are tuned on one and reported on the
    /// other.
    halves: [Count; 2],
    wrong: Vec<Wrong>,
}

fn type_group(lists: &Lists, text: &str) -> Group {
    let mut group = Group::default();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let keys = line_keys(line);
        let typed = type_keys(lists, &keys);
        let meant: Vec<&str> = line.split_whitespace().collect();
        let got: Vec<&str> = typed.split_whitespace().collect();
        let word_keys: Vec<&str> = keys.split_whitespace().collect();
        let half = &mut group.halves[(hash(line, 0) % 2) as usize];
        half.words += meant.len();
        if got.len() != meant.len() {
            // Words no longer line up, so the whole line counts.
            half.wrong += meant.len();
            group.wrong.push(Wrong {
                meant: line.to_string(),
                got: typed.clone(),
                keys: keys.clone(),
            });
            continue;
        }
        for i in 0..meant.len() {
            if meant[i] != got[i] {
                half.wrong += 1;
                group.wrong.push(Wrong {
                    meant: meant[i].to_string(),
                    got: got[i].to_string(),
                    keys: word_keys[i].to_string(),
                });
            }
        }
    }
    group
}

fn type_folder(lists: &Lists, folder: &Path) -> BTreeMap<String, Group> {
    let mut groups = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "txt") {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            groups.insert(name, type_group(lists, &text));
        }
    }
    groups
}

fn percent(count: &Count) -> f64 {
    100.0 * count.wrong as f64 / count.words.max(1) as f64
}

fn print_counts(groups: &BTreeMap<String, Group>) {
    println!("group        words  wrong  tuning half  reporting half");
    for (name, group) in groups {
        let [tuning, reporting] = &group.halves;
        println!(
            "{name:<12} {:>5}  {:>5}  {:>10.2}%  {:>13.2}%",
            tuning.words + reporting.words,
            tuning.wrong + reporting.wrong,
            percent(tuning),
            percent(reporting),
        );
    }
}

fn wrong_words(groups: &BTreeMap<String, Group>) -> String {
    let mut list = String::from("group\tmeant\tgot\tkeys\n");
    for (name, group) in groups {
        for wrong in &group.wrong {
            writeln!(
                list,
                "{name}\t{}\t{}\t{}",
                wrong.meant, wrong.got, wrong.keys
            )
            .unwrap();
        }
    }
    list
}

fn shipped_lists() -> Lists {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
    let read = |name: &str| std::fs::read_to_string(data.join(name)).unwrap();
    Lists::new(&read("english-common.txt"), &read("keep-words.txt"))
}

#[test]
fn telex_keys_follow_the_tone_place() {
    assert_eq!(telex_keys("Đường", TonePlace::WordEnd), "Dduowngf");
    assert_eq!(telex_keys("đường", TonePlace::AfterItsVowel), "dduowfng");
    assert_eq!(telex_keys("muốn", TonePlace::AfterVowels), "muoosn");
    assert_eq!(telex_keys("hoà", TonePlace::AfterVowels), "hoaf");
    assert_eq!(telex_keys("test", TonePlace::WordEnd), "test");
    assert_eq!(line_keys("ừ, để em"), "uwf, ddeer em");
}

#[test]
fn a_lazy_typist_gets_the_listed_words_wrong() {
    let lists = shipped_lists();
    if let Some(folder) = std::env::var_os("NGOSEN_TYPING_CORPUS") {
        let groups = type_folder(&lists, &PathBuf::from(folder));
        print_counts(&groups);
        print!("{}", wrong_words(&groups));
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let groups = type_folder(&lists, &folder);
    print_counts(&groups);
    let list = wrong_words(&groups);
    let listed = folder.join("wrong-words.tsv");
    if std::env::var_os("NGOSEN_UPDATE_WRONG_WORDS").is_some() {
        std::fs::write(&listed, &list).unwrap();
    }
    let expected = std::fs::read_to_string(&listed).unwrap_or_default();
    assert_eq!(
        list, expected,
        "the words a lazy typist gets wrong changed: review, then run with \
         NGOSEN_UPDATE_WRONG_WORDS=1"
    );
}
