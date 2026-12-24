// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! w typed on a word in ông or ôc, as `công` for `cưng`: no word ends in ơng or ơc but a few
//! loanwords, so the key that horns the ô makes it ư, the vowel such a word has.

use super::*;

const CIRCUMFLEX: [char; 6] = ['ô', 'ồ', 'ố', 'ổ', 'ỗ', 'ộ'];
const HORN: [char; 6] = ['ư', 'ừ', 'ứ', 'ử', 'ữ', 'ự'];

/// A word whose ô a key made ư.
#[derive(Clone)]
pub(super) struct HornSwap {
    keys: String,
    /// The keys it was typed by, with the one that swapped the mark.
    keys_before: String,
}

impl BambooEngine {
    /// Makes the ô of `shown` ư when `key` asks for it and a word has it with some tone, or takes
    /// that back when `key` is typed again. Returns whether it did.
    pub(super) fn swap_horn(&mut self, key: char, mode: Mode, shown: &str) -> bool {
        if self.preedit_text.is_empty() {
            self.horn_swap = None;
        }
        if self.is_tone_key(key) {
            // The swapped word may still be waiting for the tone that makes it a word.
            let keys = self.raw_text();
            self.keep_marks_until_next_key = (self.horn_swap.as_ref())
                .is_some_and(|swap| !swap.keys.is_empty() && keys.starts_with(&swap.keys));
            return false;
        }
        let Some(telex) = self.horns_with(key) else {
            return false;
        };
        if self.kept.is_some() {
            return false;
        }
        if let Some(swap) = self.horn_swap.take()
            && swap.keys == self.raw_text()
        {
            self.preeditor.reset();
            for key in swap.keys_before.chars() {
                self.preeditor.process_key(key, Mode::English);
            }
            self.horn_swap = Some(HornSwap {
                keys: String::new(),
                keys_before: swap.keys_before,
            });
            return true;
        }
        if mode != Mode::Vietnamese {
            return false;
        }
        let Some(swapped) = self.with_horn(shown) else {
            return false;
        };
        let keys = keys_of(&swapped, telex);
        let word = self.typed_alone(keys.chars());
        if word.get_processed_str(OutputOptions::NONE) != swapped {
            return false;
        }
        let keys_before = format!("{}{key}", self.raw_text());
        self.preeditor = word;
        self.settled_keys = 0;
        self.settled_word.clear();
        // cựng is no word, but a tone may still make it cứng.
        self.keep_marks_until_next_key = true;
        self.horn_swap = Some(HornSwap { keys, keys_before });
        true
    }

    /// Whether the word shows the keys it had before its horn was taken back.
    pub(super) fn took_horn_back(&self) -> bool {
        (self.horn_swap.as_ref()).is_some_and(|swap| swap.keys_before == self.raw_text())
    }

    /// Whether `key` types a horn, and then whether as Telex does.
    fn horns_with(&self, key: char) -> Option<bool> {
        let (telex, vni) = match self.preeditor.input_method().name {
            "Telex" => (true, false),
            "VNI" => (false, true),
            "Telex + VNI" => (true, true),
            _ => return None,
        };
        match key {
            'w' | 'W' if telex => Some(true),
            '7' if vni => Some(false),
            _ => None,
        }
    }

    /// `word` with its ô as ư, when it ends in ông or ôc and the dictionary has such a word.
    fn with_horn(&self, word: &str) -> Option<String> {
        let lower = word.to_lowercase();
        let (at, tone) = (lower.char_indices())
            .find_map(|(at, c)| Some((at, CIRCUMFLEX.iter().position(|&o| o == c)?)))?;
        let (onset, rest) = lower.split_at(at);
        let last = &rest[CIRCUMFLEX[tone].len_utf8()..];
        if !matches!(last, "ng" | "c") || onset.ends_with('u') {
            return None;
        }
        let known = !self.spell_check_with_dicts
            || HORN
                .iter()
                .any(|horn| self.knows_syllable(&format!("{onset}{horn}{last}")));
        let swap = |c: char| match c.to_lowercase().next() {
            Some(low) if low == CIRCUMFLEX[tone] && c != low => {
                HORN[tone].to_uppercase().next().unwrap_or(c)
            }
            Some(low) if low == CIRCUMFLEX[tone] => HORN[tone],
            _ => c,
        };
        known.then(|| word.chars().map(swap).collect())
    }
}

/// The keys that type `word`, a word in ưng or ưc.
fn keys_of(word: &str, telex: bool) -> String {
    let (tones, horn, stroke) = if telex {
        ("fsrxj", 'w', 'd')
    } else {
        ("21345", '7', '9')
    };
    let mut keys = String::new();
    let mut tone_key = None;
    for c in word.chars() {
        let low = c.to_lowercase().next().unwrap_or(c);
        let cased = |key: char| {
            if low == c {
                key
            } else {
                key.to_ascii_uppercase()
            }
        };
        if let Some(tone) = HORN.iter().position(|&u| u == low) {
            tone_key = tone.checked_sub(1).and_then(|at| tones.chars().nth(at));
            keys.extend([cased('u'), horn]);
        } else if low == 'đ' {
            keys.extend([cased('d'), stroke]);
        } else {
            keys.push(c);
        }
    }
    keys.extend(tone_key);
    let capital = word.chars().filter(|c| c.is_uppercase()).count() > 1;
    if capital {
        keys.to_ascii_uppercase()
    } else {
        keys
    }
}
