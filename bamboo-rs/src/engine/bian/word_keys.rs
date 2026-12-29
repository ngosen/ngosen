// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The words an onset key can go on to, for the suggestion box.

use std::collections::HashMap;

use super::shortcuts::{BianLevel, combined, combined_keys, second_space};
use super::typing::TONE_KEYS;
use super::{Spelling, word};

/// By word, the keys that type it at one level, each with the key that ends it.
pub(crate) struct WordKeys(HashMap<String, Vec<String>>);

impl WordKeys {
    pub(crate) fn of(onset: char, spelling: Spelling) -> Self {
        let mut words: HashMap<String, Vec<String>> = HashMap::new();
        let mut add = |word: String, keys: String| words.entry(word).or_default().push(keys);
        let letters = || 'a'..='z';
        let two: Vec<String> = letters().map(|key| format!("{onset}{key}")).collect();
        let three = (two.iter()).flat_map(|keys| letters().map(move |key| format!("{keys}{key}")));
        // Only oong and ooc take a fourth key.
        let four = letters().map(|key| format!("{onset}oo{key}"));
        let codes = std::iter::once(onset.to_string())
            .chain(two.iter().cloned())
            .chain(three)
            .chain(four);
        for code in codes {
            if let Some(word) = word(&code, None, spelling) {
                add(word, format!("{code} "));
            }
            for tone in TONE_KEYS.chars() {
                if let Some(word) = word(&code, Some(tone), spelling) {
                    add(word, format!("{code}{tone}"));
                }
            }
        }
        if spelling.level >= BianLevel::Shortcuts
            && let Some(word) = second_space(onset)
        {
            add(word.to_owned(), format!("{onset}  "));
        }
        if spelling.level >= BianLevel::CombinedKeys {
            for (keys, key) in (two.iter()).flat_map(|keys| combined_keys().map(move |k| (keys, k)))
            {
                let typed = combined(key)
                    .and_then(|(last, tone)| word(&format!("{keys}{last}"), tone, spelling));
                if let Some(word) = typed {
                    add(word, format!("{keys}{key}"));
                }
            }
        }
        Self(words)
    }

    pub(crate) fn words(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }

    /// The next key of each way `keys`, all lowercase, can go on to `word`.
    pub(crate) fn next_keys(&self, keys: &str, word: &str) -> impl Iterator<Item = char> {
        (self.0.get(word).into_iter().flatten())
            .filter_map(move |code| code.strip_prefix(keys)?.chars().next())
    }

    /// Whether `keys`, all lowercase, can go on to `word` and need more than one key for it: a tap
    /// on it would save nothing then.
    pub(crate) fn saves(&self, keys: &str, word: &str) -> bool {
        let left = (self.0.get(word).into_iter().flatten())
            .filter(|code| code.starts_with(keys))
            .map(|code| code.len() - keys.len());
        left.min().is_some_and(|left| left > 1)
    }
}
