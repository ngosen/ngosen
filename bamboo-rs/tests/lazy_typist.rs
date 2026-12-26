// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Types sentences that mix Vietnamese and English as someone who never leaves Vietnamese mode
//! and never corrects a word, and lists the words that come out wrong: at the default settings,
//! and with the shipped table adding marks, which also reads some keys as the English word.
//!
//! `tests/corpus/wrong-words.tsv` holds the list for the sentences in `tests/corpus`. After a
//! change to the typing rules, run with `NGOSEN_UPDATE_WRONG_WORDS=1` and review the diff.
//! `NGOSEN_TYPING_CORPUS=<dir>` types the `.txt` files of another folder and only prints the
//! counts (`cargo test --test lazy_typist -- --nocapture`).

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use ngosen_bamboo::typing::{Guessing, Key, Lists, Settings, Store, Typing};
use timsen::ToneStyle;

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

/// What a group is typed with: the table adding marks, or teencode mode.
#[derive(Clone, Copy, Default)]
struct Setting {
    adds_marks: bool,
    teencode: bool,
    prefers_english: bool,
}

fn type_keys(lists: &Lists, table: &Store, setting: Setting, keys: &str) -> String {
    let settings = Settings {
        teencode: setting.teencode,
        prefers_english: setting.prefers_english,
        ..Settings::default()
    };
    let adds_marks = setting.adds_marks;
    let mut typing = Typing::new(&settings, lists);
    // By default the table is only learned from, as the Linux addon sets it.
    typing.set_guessing(Guessing {
        adds_marks,
        changes_nothing: !adds_marks,
        ..Guessing::default()
    });
    typing.set_store(Some(table));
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

/// `text` with each tone where the old style puts it: hoá and hóa are one word, and people write
/// both.
fn in_old_style(text: &str) -> String {
    text.split_inclusive(|c: char| !c.is_alphabetic())
        .map(|part| {
            let word = part.trim_end_matches(|c: char| !c.is_alphabetic());
            let lower = word.to_lowercase();
            let old = timsen::with_style(&lower, ToneStyle::Old);
            if old == lower {
                return part.to_string();
            }
            let cased = word.chars().zip(old.chars()).map(|(was, c)| {
                if was.is_uppercase() {
                    c.to_uppercase().next().unwrap()
                } else {
                    c
                }
            });
            cased.collect::<String>() + &part[word.len()..]
        })
        .collect()
}

#[test]
fn a_tone_on_either_vowel_is_the_same_word() {
    for (new, old) in [
        ("hoá", "hóa"),
        ("Khoẻ,", "Khỏe,"),
        ("HOÁ", "HÓA"),
        ("hoà-bình", "hòa-bình"),
    ] {
        assert_eq!(in_old_style(new), old);
        assert_eq!(in_old_style(old), old);
    }
    for word in ["quý", "hoán", "Hoa", "didn't", "ALİ", ""] {
        assert_eq!(in_old_style(word), word);
    }
}

fn type_group(lists: &Lists, table: &Store, setting: Setting, text: &str) -> Group {
    let mut group = Group::default();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let keys = line_keys(line);
        let typed = type_keys(lists, table, setting, &keys);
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
            if in_old_style(meant[i]) != in_old_style(got[i]) {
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

fn type_folder(
    lists: &Lists,
    table: &Store,
    setting: Setting,
    folder: &Path,
) -> BTreeMap<String, Group> {
    let mut groups = BTreeMap::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "txt") {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            groups.insert(name, type_group(lists, table, setting, &text));
        }
    }
    groups
}

fn percent(count: &Count) -> f64 {
    100.0 * count.wrong as f64 / count.words.max(1) as f64
}

fn print_counts(setting: &str, groups: &BTreeMap<String, Group>) {
    println!("{setting}:\ngroup        words  wrong  tuning half  reporting half");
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

fn wrong_words(setting: &str, groups: &BTreeMap<String, Group>) -> String {
    let mut list = String::new();
    for (name, group) in groups {
        for wrong in &group.wrong {
            writeln!(
                list,
                "{setting}\t{name}\t{}\t{}\t{}",
                wrong.meant, wrong.got, wrong.keys
            )
            .unwrap();
        }
    }
    list
}

fn data_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../data")
        .join(name)
}

fn shipped_lists() -> Lists {
    let read = |name: &str| std::fs::read_to_string(data_file(name)).unwrap();
    Lists::new(&read("english-common.txt"), &read("keep-words.txt"))
}

/// The shipped table, learning nothing, so each line is typed as on a new install.
fn shipped_table() -> Store {
    let read = |name: &str| std::fs::read(data_file(name)).unwrap();
    let learned = std::env::temp_dir().join(format!("lazy-typist-{}", std::process::id()));
    Store::open(
        read("diacritics.timsen"),
        &read("diacritics.names"),
        learned,
    )
    .unwrap()
}

/// Types the folder at each setting; the counts are printed, the wrong words returned.
fn type_at_each_setting(folder: &Path) -> String {
    let lists = shipped_lists();
    let table = shipped_table();
    let mut list = String::from("setting\tgroup\tmeant\tgot\tkeys\n");
    let adding_marks = Setting {
        adds_marks: true,
        ..Setting::default()
    };
    let teencode = Setting {
        teencode: true,
        ..Setting::default()
    };
    let prefers_english = Setting {
        prefers_english: true,
        ..Setting::default()
    };
    let settings = [
        ("default", Setting::default()),
        ("prefers English", prefers_english),
        ("adding marks", adding_marks),
        ("teencode", teencode),
    ];
    for (name, setting) in settings {
        let groups = type_folder(&lists, &table, setting, folder);
        print_counts(name, &groups);
        list += &wrong_words(name, &groups);
    }
    list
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
    if let Some(folder) = std::env::var_os("NGOSEN_TYPING_CORPUS") {
        print!("{}", type_at_each_setting(&PathBuf::from(folder)));
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let list = type_at_each_setting(&folder);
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
