// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! w typed on a word in ông or ôc, as `công` for `cưng`: no word ends in ơng or ơc but a few
//! loanwords, so the key that horns the ô makes it ư, the vowel such a word has. The keys stay as typed.

use super::short_typing::ShortWord;
use super::*;

const CIRCUMFLEX: [char; 6] = ['ô', 'ồ', 'ố', 'ổ', 'ỗ', 'ộ'];
const HORN: [char; 6] = ['ư', 'ừ', 'ứ', 'ử', 'ữ', 'ự'];

impl BambooEngine {
    /// The word `keys` type when the horn after ông or ôc makes the ô ư, or None when no word has
    /// it so. Tones may follow: cựng is no word, but cứng is. The horn key typed twice is a letter.
    pub(super) fn horned_word(&self, keys: &str) -> Option<ShortWord> {
        if self.kept.is_some() || self.retyping_kept || self.keep_keys_until_next_key {
            return None;
        }
        let typed: Vec<char> = keys.chars().collect();
        let at = (self.settled_keys.max(3)..typed.len())
            .find(|&at| self.horns_with(typed[at]).is_some())?;
        let (word, key, after) = (&typed[..at], typed[at], &typed[at + 1..]);
        let telex = self.horns_with(key)?;
        let undone = after.first() == Some(&key);
        if !undone && !after.iter().all(|&key| self.is_tone_key(key)) {
            return None;
        }
        // Keys composed in parts, as after a digit, can't be typed again.
        let in_parts =
            keys == self.raw_text() && self.get_processed_string(OutputOptions::RAW) != keys;
        let lower = keys.to_lowercase();
        if in_parts
            || self.keys_are_own(keys)
            || self.keep_guard.contains(&lower)
            || self.is_own_macro(&self.last_spaced_word())
            || self.starts_own_macro(&lower)
        {
            return None;
        }
        let mut composed = self.settled_part(&word[..self.settled_keys]);
        for &key in &word[self.settled_keys..] {
            composed.process_key(key, Mode::Vietnamese);
        }
        let swapped = self.with_horn(&composed.get_processed_str(OutputOptions::NONE))?;
        composed.reset();
        if undone {
            for &key in word.iter().chain(after) {
                composed.process_key(key, Mode::English);
            }
        } else {
            for key in keys_of(&swapped, telex)
                .chars()
                .chain(after.iter().copied())
            {
                composed.process_key(key, Mode::Vietnamese);
            }
        }
        let text = composed.get_processed_str(OutputOptions::NONE);
        // A second tone key alike is a letter, which leaves no word.
        if !undone
            && !text
                .chars()
                .any(|c| HORN.contains(&c.to_lowercase().next().unwrap_or(c)))
        {
            return None;
        }
        Some(ShortWord {
            whole: undone || self.is_known_word(&composed),
            text,
            short: Vec::new(),
            composed,
        })
    }

    /// Whether `word`, being committed, is one whose horn the same key took back.
    pub(super) fn horn_was_taken_back(&self, word: &str) -> bool {
        let Some((at, horn)) = word.char_indices().next_back() else {
            return false;
        };
        if self.settled_keys == 0 || self.settled_word != word || self.horns_with(horn).is_none() {
            return false;
        }
        let composed = self.typed_alone(word[..at].chars());
        self.with_horn(&composed.get_processed_str(OutputOptions::NONE))
            .is_some()
    }

    /// Whether the keys may go on to a macro's, as `coongw` to `coongw1`.
    fn starts_own_macro(&self, keys: &str) -> bool {
        self.macro_enabled && (self.macro_table.entries()).any(|(key, _)| key.starts_with(keys))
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
        let known =
            (HORN.iter()).any(|horn| self.dictionary.contains(&format!("{onset}{horn}{last}")));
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
