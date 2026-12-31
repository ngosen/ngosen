// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The English words BiAn tells from Vietnamese by, which depend on the layout.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::layout::BianLayout;
use super::shortcuts::BianLevel;

/// Words Vietnamese text mixes in, the most used first.
const OFFERS: &str = include_str!("english-offers.txt");

type Words<T> = HashMap<&'static str, T>;

pub(super) struct EnglishLists {
    /// English words whose keys spell something else, with the lowest level where they do.
    pub(super) english: Words<BianLevel>,
    /// English words whose keys Vietnamese text types more often, from the level given on.
    pub(super) vietnamese_first: Words<BianLevel>,
    /// Words in capitals, with the levels where they stay as typed: alone, and after another one,
    /// where the text is more likely a heading.
    pub(super) capitals: Words<(&'static str, &'static str)>,
    /// English words Vietnamese text types more often, except right after another English word, with
    /// the levels where that is so.
    pub(super) after_english: Words<&'static str>,
    /// English words whose keys are nearly always Vietnamese, with the levels where that is so.
    pub(super) rarely_english: Words<&'static str>,
    /// Words that go the other way with a first capital (`fan`, but Phan), with the levels where
    /// that spelling is English.
    pub(super) first_capital: Words<&'static str>,
    /// English words that turn up in the middle of Vietnamese ones typed without a Space.
    pub(super) not_early: HashSet<&'static str>,
}

macro_rules! lists_in {
    ($directory:literal) => {
        LazyLock::new(|| EnglishLists {
            english: [
                (
                    include_str!(concat!($directory, "english.txt")),
                    BianLevel::Full,
                ),
                (
                    include_str!(concat!($directory, "english-shortcuts.txt")),
                    BianLevel::Shortcuts,
                ),
                (
                    include_str!(concat!($directory, "english-combined-keys.txt")),
                    BianLevel::CombinedKeys,
                ),
            ]
            .into_iter()
            .flat_map(|(words, level)| words.lines().map(move |word| (word, level)))
            .collect(),
            vietnamese_first: pairs(include_str!(concat!($directory, "vietnamese-first.tsv")))
                .map(|(word, level)| (word, level_of(level)))
                .collect(),
            capitals: pairs(include_str!(concat!($directory, "capitals.tsv")))
                .filter_map(|(word, levels)| Some((word, levels.split_once('\t')?)))
                .collect(),
            after_english: pairs(include_str!(concat!($directory, "after-english.tsv"))).collect(),
            rarely_english: pairs(include_str!(concat!($directory, "rarely-english.tsv")))
                .collect(),
            first_capital: pairs(include_str!(concat!($directory, "first-capital.tsv"))).collect(),
            not_early: include_str!(concat!($directory, "not-early.txt"))
                .lines()
                .collect(),
        })
    };
}

static STANDARD: LazyLock<EnglishLists> = lists_in!("");
static SHORT_REACH: LazyLock<EnglishLists> = lists_in!("short-reach/");

impl EnglishLists {
    pub(super) fn of(layout: BianLayout) -> &'static Self {
        match layout {
            BianLayout::Standard => &STANDARD,
            BianLayout::ShortReach => &SHORT_REACH,
        }
    }
}

fn pairs(lines: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    lines.lines().filter_map(|line| line.split_once('\t'))
}

fn level_of(level: &str) -> BianLevel {
    match level {
        "1" => BianLevel::Full,
        "2" => BianLevel::Shortcuts,
        _ => BianLevel::CombinedKeys,
    }
}

/// The words that begin with `keys`, lowercase, and go on, the most used first.
pub(crate) fn offers(keys: &str) -> impl Iterator<Item = &'static str> {
    (OFFERS.lines()).filter(move |word| word.len() > keys.len() && word.starts_with(keys))
}
