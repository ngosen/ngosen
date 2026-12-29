// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! What someone learning BiAn can type next.

use super::layout::BianLayout;
use super::shortcuts::{
    BianLevel, PHRASE_KEY, combined, combined_keys, phrases_from, second_space,
};
use super::typing::TONE_KEYS;
use super::{Spelling, shown, with_case_of, word};

const NEXT_KEYS: &str = include_str!("next-keys.tsv");

/// The keys that can follow those of the word being typed. Both lists are empty when the keys lead
/// to no word.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyHints {
    /// The word as shown so far; empty before its first key.
    pub shown: String,
    /// The keys that go on with the word, most used first. Before the first key these are only the
    /// onsets whose key is another letter.
    pub next: Vec<NextKey>,
    /// The keys that end it.
    pub ends: Vec<EndKey>,
    /// The word two Spaces end it as.
    pub second_space: Option<String>,
    /// The phrases the keys may still type, most used first.
    pub phrases: Vec<PhraseHint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NextKey {
    pub key: char,
    /// What the key stands for here (`iê`); `∅` for no onset, `i/y` for a glide written either way.
    pub sound: &'static str,
    /// A common word it leads to.
    pub example: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EndKey {
    /// Space, a tone key or a key that types the final too.
    pub key: char,
    pub word: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PhraseHint {
    /// All its keys, `;` included.
    pub keys: String,
    pub phrase: String,
}

fn end_key(keys: &str, key: char, spelling: Spelling) -> Option<String> {
    word(keys, Some(key).filter(|key| *key != ' '), spelling)
}

fn combined_ends(keys: &str, spelling: Spelling) -> impl Iterator<Item = EndKey> + '_ {
    let on = spelling.level >= BianLevel::CombinedKeys && keys.len() == 2;
    combined_keys().filter(move |_| on).filter_map(move |key| {
        let (last, tone) = combined(key)?;
        let word = word(&format!("{}{last}", keys.to_lowercase()), tone, spelling)?;
        let word = with_case_of(&word, keys);
        Some(EndKey { key, word })
    })
}

/// The keys that can follow `standard`, the keys so far in the standard layout, as listed.
fn listed_next(standard: &str) -> impl Iterator<Item = &'static str> {
    (NEXT_KEYS.lines())
        .filter_map(|line| line.split_once('\t'))
        .find(|(prefix, _)| *prefix == standard)
        .into_iter()
        .flat_map(|(_, items)| items.split(' '))
}

/// Whether a word has `c` after `keys`, both lowercase.
pub(super) fn goes_on(keys: &str, c: char, spelling: Spelling) -> bool {
    let layout = spelling.layout;
    let c = if keys.len() == 1 {
        layout.vowel_key(c)
    } else {
        c
    };
    listed_next(&layout.standard(keys)).any(|item| item.starts_with(c))
        || combined_ends(keys, spelling).any(|end| end.key == c)
}

/// `hints` for `word`, open again after `keys` and the key that ended it.
pub(crate) fn hints_again(keys: &str, word: &str, spelling: Spelling) -> KeyHints {
    let mut hints = hints(keys, spelling);
    hints.shown = word.to_owned();
    // Space now ends the word as it stands.
    hints.ends.retain(|end| end.key != ' ');
    let word = word.to_owned();
    hints.ends.insert(0, EndKey { key: ' ', word });
    hints.second_space = None;
    hints.phrases.clear();
    hints
}

pub(crate) fn hints(keys: &str, spelling: Spelling) -> KeyHints {
    let lower = keys.to_lowercase();
    let standard = spelling.layout.standard(&lower);
    // The codes of the list are those of the standard layout.
    let listed = Spelling {
        layout: BianLayout::Standard,
        ..spelling
    };
    let next = listed_next(&standard)
        .filter_map(|item| {
            let mut parts = item.split(':');
            let key = parts.next()?.chars().next()?;
            let sound = parts.next()?;
            let code = parts.next()?;
            let (code, end) = code.split_at(code.len() - 1);
            let end = end.chars().next().filter(|end| *end != '_');
            let example = word(code, end, listed)?;
            let key = if lower.len() == 1 {
                spelling.layout.vowel_key(key)
            } else {
                key
            };
            Some(NextKey {
                key,
                sound,
                example,
            })
        })
        .collect();
    let ends = " ".chars().chain(TONE_KEYS.chars());
    let ends = ends
        .filter_map(|key| {
            let word = with_case_of(&end_key(&lower, key, spelling)?, keys);
            Some(EndKey { key, word })
        })
        .chain(combined_ends(keys, spelling))
        .collect();
    let mut letters = keys.chars();
    let second_space = match (letters.next(), letters.next()) {
        (Some(onset), None) if spelling.level >= BianLevel::Shortcuts => {
            second_space(onset).map(|word| with_case_of(word, keys))
        }
        _ => None,
    };
    let phrases = phrases_from(keys)
        .filter(|_| spelling.level >= BianLevel::Phrases)
        .map(|(code, phrase)| PhraseHint {
            keys: format!("{code}{PHRASE_KEY}"),
            phrase: with_case_of(phrase, keys),
        })
        .collect();
    let shown = if keys.is_empty() {
        String::new()
    } else {
        with_case_of(&shown(&lower, spelling.layout), keys)
    };
    KeyHints {
        shown,
        next,
        ends,
        second_space,
        phrases,
    }
}
