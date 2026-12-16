// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Words of chat that fixing leaves as typed: no list of words knows them, so they read as typos.

use std::collections::HashSet;
use std::sync::OnceLock;

const CHAT_WORDS: &str = include_str!("../../data/chat-words.txt");
const CHAT_SHORTHAND: &str = include_str!("../../data/chat-shorthand.tsv");

/// Whether `word`, as shown, is a word of chat or a chat abbreviation left unexpanded.
pub(crate) fn holds(word: &str) -> bool {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    let words = WORDS.get_or_init(|| {
        let abbreviations = CHAT_SHORTHAND
            .lines()
            .filter_map(|line| line.split('\t').next());
        (CHAT_WORDS.lines().chain(abbreviations))
            .map(|w| w.trim().to_lowercase())
            .filter(|w| !w.is_empty())
            .collect()
    });
    words.contains(&word.to_lowercase())
}
