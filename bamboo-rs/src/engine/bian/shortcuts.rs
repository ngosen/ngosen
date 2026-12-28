// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The shorter ways to type common words, which a level lets in.

use std::collections::HashMap;
use std::sync::LazyLock;

/// How much of BiAn is on; each level includes the ones before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum BianLevel {
    /// Every word has one code, spelled in full.
    #[default]
    Full,
    /// One onset key and the key that ends it type a common word (`k` and Space for không), and a
    /// second Space changes it to another (`y`, Space, Space for anh).
    Shortcuts,
    /// The third key may type the final and the tone at once (`klw` for khống).
    CombinedKeys,
    /// The onset keys of a fixed phrase and `;` type it (`on;` for thế nào).
    Phrases,
}

pub(crate) const PHRASE_KEY: char = ';';

/// Codes and phrases, most used first.
static PHRASES: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    let lines = include_str!("phrases.tsv").lines();
    lines.filter_map(|line| line.split_once('\t')).collect()
});

pub(crate) fn phrase(code: &str) -> Option<&'static str> {
    let code = code.to_lowercase();
    let found = PHRASES.iter().find(|(keys, _)| *keys == code);
    found.map(|(_, phrase)| *phrase)
}

/// The phrases whose code starts with `keys`.
pub(crate) fn phrases_from(keys: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let keys = keys.to_lowercase();
    PHRASES
        .iter()
        .filter(move |(code, _)| !keys.is_empty() && code.starts_with(&keys))
        .copied()
}

/// By the onset key and the key that ends it.
static SHORTCUTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let lines = include_str!("shortcuts.tsv").lines();
    lines.filter_map(|line| line.split_once('\t')).collect()
});

/// What a second Space changes the word of one onset key and Space to.
const SECOND_SPACE: [(char, &str); 24] = [
    ('a', "chuyện"),
    ('b', "bao"),
    ('c', "cái"),
    ('d', "đây"),
    ('e', "ngày"),
    ('f', "pháp"),
    ('g', "gặp"),
    ('h', "hình"),
    ('i', "nhau"),
    ('j', "giúp"),
    ('k', "khỏi"),
    ('l', "làm"),
    ('m', "mình"),
    ('n', "nói"),
    ('o', "thành"),
    ('r', "rượu"),
    ('s', "sau"),
    ('t', "tay"),
    ('u', "trình"),
    ('v', "vào"),
    ('w', "quyết"),
    ('x', "xuất"),
    ('y', "anh"),
    ('z', "dụng"),
];

/// The final key and the tone key, `_` for Space, each key stands for.
const COMBINED_KEYS: [(char, char, char); 9] = [
    ('q', 'n', 's'),
    ('w', 'g', 's'),
    ('e', 'c', 's'),
    ('a', 'n', '_'),
    ('d', 'g', '_'),
    ('l', 'i', '_'),
    ('z', 'n', 'f'),
    ('v', 'g', 'f'),
    ('b', 'c', 'j'),
];

pub(crate) fn shortcut(keys: &str, tone: Option<char>) -> Option<&'static str> {
    let code = format!("{keys}{}", tone.unwrap_or('_'));
    SHORTCUTS.get(code.as_str()).copied()
}

pub(crate) fn second_space(onset: char) -> Option<&'static str> {
    let key = onset.to_ascii_lowercase();
    SECOND_SPACE
        .iter()
        .find(|(onset, _)| *onset == key)
        .map(|(_, word)| *word)
}

/// The final key and the tone key a combined key stands for.
pub(crate) fn combined(key: char) -> Option<(char, Option<char>)> {
    let key = key.to_ascii_lowercase();
    COMBINED_KEYS
        .iter()
        .find(|(combined, ..)| *combined == key)
        .map(|&(_, last, tone)| (last, Some(tone).filter(|tone| *tone != '_')))
}

pub(crate) fn combined_keys() -> impl Iterator<Item = char> {
    COMBINED_KEYS.iter().map(|(key, ..)| *key)
}

/// The keys, Space included, that type `word` with fewer than `code`, its full code without the
/// key that ends it.
pub(crate) fn shorter(
    word: &str,
    code: &str,
    tone: Option<char>,
    level: BianLevel,
) -> Option<String> {
    let presses = code.len() + 1;
    let shortcut = || {
        let (keys, _) = SHORTCUTS.iter().find(|(_, short)| **short == word)?;
        Some(keys.replace('_', " "))
    };
    let second = || {
        let (onset, _) = SECOND_SPACE.iter().find(|(_, second)| *second == word)?;
        Some(format!("{onset}  "))
    };
    let combined = || {
        let last = code.chars().nth(2)?;
        let (key, ..) = COMBINED_KEYS
            .iter()
            .find(|(_, final_key, end)| (*final_key, *end) == (last, tone.unwrap_or('_')))?;
        Some(format!("{}{key}", &code[..2]))
    };
    let mut ways = Vec::new();
    if level >= BianLevel::Shortcuts {
        ways.extend(shortcut().or_else(second));
    }
    if level >= BianLevel::CombinedKeys {
        ways.extend(combined());
    }
    ways.into_iter()
        .filter(|keys| keys.len() < presses)
        .min_by_key(String::len)
}
