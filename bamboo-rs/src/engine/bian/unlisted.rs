// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Tells an English word or a name in no list from Vietnamese typed without a Space, by the letters
//! next to each other and the codes they would be.

use super::layout::BianLayout;
use super::{BianLevel, Spelling};

/// Written by misc/train-bian-english.py: a weight for every three letters, then one for every hash
/// of a code, then the bias.
const WEIGHTS: &[u8; TRIGRAMS + CODES + 1] = include_bytes!("unlisted-english.weights");
const SHORT_REACH_WEIGHTS: &[u8; TRIGRAMS + CODES + 1] =
    include_bytes!("short-reach/unlisted-english.weights");
const LETTERS: usize = 28;
const TRIGRAMS: usize = LETTERS * LETTERS * LETTERS;
const CODES: usize = 8192;
const START: usize = 26;
const END: usize = 27;

/// Fewer letters are too little to tell.
const MIN_LETTERS: usize = 3;
/// More are several Vietnamese words.
const MAX_LETTERS: usize = 14;

/// FNV-1a, folded.
fn code_index(code: &str) -> usize {
    let hash = code.bytes().fold(2_166_136_261_u32, |hash, b| {
        (hash ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16_777_619)
    });
    TRIGRAMS + (hash ^ hash >> 15) as usize % CODES
}

/// How much more the keys of `codes`, one after another, look like a word that is not Vietnamese.
/// None where they are too few, too many or not all letters.
fn score(codes: &[&str], layout: BianLayout) -> Option<i32> {
    let weights = match layout {
        BianLayout::Standard => WEIGHTS,
        BianLayout::ShortReach => SHORT_REACH_WEIGHTS,
    };
    let weight = |index: usize| i32::from(weights[index].cast_signed());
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
        BianLevel::Full => 44,
        BianLevel::Shortcuts => 60,
        BianLevel::CombinedKeys | BianLevel::Phrases => 78,
    }
}

/// Which of `codes`, typed without a Space, an unlisted word starts at. `last_is_word`: the last
/// one alone types a Vietnamese word, which only the lists may change.
pub(super) fn start(codes: &[&str], last_is_word: bool, spelling: Spelling) -> Option<usize> {
    let starts = codes.len() - usize::from(last_is_word && !codes.is_empty());
    let scores =
        (0..starts).filter_map(|first| Some((score(&codes[first..], spelling.layout)?, first)));
    // The longest of equals, as the lists do.
    let (best, first) = scores.min_by_key(|(score, first)| (-score, *first))?;
    (best > least(spelling.level)).then_some(first)
}

/// Points for each letter, up to `LONG`, as three letters say less than six; and for the first code.
const LETTER_POINTS: i32 = 12;
const LONG: usize = 6;
const FIRST_POINTS: i32 = 10;
/// One start in ten has another this near, and then it is often the right one.
const CLOSE_POINTS: i32 = 20;

/// Few Vietnamese words have more, and nearly every other word does.
const FOREIGN_POINTS: i32 = 70;

fn points(codes: &[&str], first: usize, layout: BianLayout) -> Option<i32> {
    let codes = &codes[first..];
    let letters = codes.iter().map(|code| code.len()).sum::<usize>();
    let letters = i32::try_from(letters.min(LONG)).unwrap_or(0);
    let bonus = if first == 0 { FIRST_POINTS } else { 0 };
    Some(score(codes, layout)? + LETTER_POINTS * letters + bonus)
}

/// Whether the end of `codes`, from one of the first `starts` on, is more likely a word that is not
/// Vietnamese.
pub(super) fn looks_foreign(codes: &[&str], starts: usize, layout: BianLayout) -> bool {
    (0..starts).any(|first| points(codes, first, layout) > Some(FOREIGN_POINTS))
}

/// Where in `codes` a word that is not Vietnamese may start, with its points, the likeliest first.
/// `short`: the points of a last code with too few letters to tell.
fn ranked_starts(codes: &[&str], layout: BianLayout, short: i32) -> Vec<(i32, usize)> {
    let points = |first: usize| points(codes, first, layout);
    // Where all of them look Vietnamese, the last word is the one meant.
    let last = codes.len().saturating_sub(1);
    let mut starts: Vec<(i32, usize)> = (0..last)
        .filter_map(|first| Some((points(first)?, first)))
        .chain((last < codes.len()).then(|| (points(last).unwrap_or(short).max(0), last)))
        .collect();
    starts.sort_by_key(|(points, first)| (-points, *first));
    starts
}

pub(super) fn likely_starts(codes: &[&str], layout: BianLayout) -> Vec<usize> {
    let starts = ranked_starts(codes, layout, 0).into_iter();
    starts.map(|(_, first)| first).collect()
}

/// The first of `likely_starts` and those nearly as likely.
pub(super) fn close_starts(codes: &[&str], layout: BianLayout) -> Vec<usize> {
    // The words before a short one like `ck` stay, unless they look foreign with it.
    let starts = ranked_starts(codes, layout, FOREIGN_POINTS);
    let least = starts.first().map_or(0, |(best, _)| best - CLOSE_POINTS);
    let close = starts.into_iter().take_while(|(points, _)| *points > least);
    close.map(|(_, first)| first).collect()
}
