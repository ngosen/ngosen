// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Tells an English word or a name in no list from Vietnamese typed without a Space, by the letters
//! next to each other and the codes they would be.

use super::BianLevel;

/// Written by misc/train-bian-english.py: a weight for every three letters, then one for every hash
/// of a code, then the bias.
const WEIGHTS: &[u8] = include_bytes!("unlisted-english.weights");
const LETTERS: usize = 28;
const TRIGRAMS: usize = LETTERS * LETTERS * LETTERS;
const CODES: usize = 8192;
const START: usize = 26;
const END: usize = 27;

/// Fewer letters are too little to tell.
const MIN_LETTERS: usize = 3;
/// More are several Vietnamese words.
const MAX_LETTERS: usize = 14;

const _: () = assert!(WEIGHTS.len() == TRIGRAMS + CODES + 1);

fn weight(index: usize) -> i32 {
    i32::from(WEIGHTS[index].cast_signed())
}

/// FNV-1a, folded.
fn code_index(code: &str) -> usize {
    let hash = code.bytes().fold(2_166_136_261_u32, |hash, b| {
        (hash ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16_777_619)
    });
    TRIGRAMS + (hash ^ hash >> 15) as usize % CODES
}

/// How much more the keys of `codes`, one after another, look like a word that is not Vietnamese.
/// None where they are too few, too many or not all letters.
fn score(codes: &[&str]) -> Option<i32> {
    let letters = || codes.iter().flat_map(|code| code.bytes());
    if !(MIN_LETTERS..=MAX_LETTERS).contains(&letters().count())
        || !letters().all(|b| b.is_ascii_alphabetic())
    {
        return None;
    }
    let (mut before, mut last) = (START, START);
    let mut sum = weight(TRIGRAMS + CODES);
    let letters = letters().map(|b| usize::from(b.to_ascii_lowercase() - b'a'));
    for letter in letters.chain([END]) {
        sum += weight((before * LETTERS + last) * LETTERS + letter);
        (before, last) = (last, letter);
    }
    Some(
        sum + codes
            .iter()
            .map(|code| weight(code_index(code)))
            .sum::<i32>(),
    )
}

/// Shorter codes leave fewer letters to tell by, so it takes more to be sure.
fn least(level: BianLevel) -> i32 {
    match level {
        BianLevel::Full => 36,
        BianLevel::Shortcuts => 48,
        BianLevel::CombinedKeys | BianLevel::Phrases => 60,
    }
}

/// Which of `codes`, typed without a Space, an unlisted word starts at. `last_is_word`: the last
/// one alone types a Vietnamese word, which only the lists may change.
pub(super) fn start(codes: &[&str], last_is_word: bool, level: BianLevel) -> Option<usize> {
    let starts = codes.len() - usize::from(last_is_word && !codes.is_empty());
    let scores = (0..starts).filter_map(|first| Some((score(&codes[first..])?, first)));
    // The longest of equals, as the lists do.
    let (best, first) = scores.min_by_key(|(score, first)| (-score, *first))?;
    (best > least(level)).then_some(first)
}
