// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! When each learned word was last learned, counted in words learned rather than in time, so the
//! suggestion box can offer the words used lately first and a week away costs nothing.

use std::collections::HashMap;
use std::fmt::Write;

/// How many words learned since a word was last used make its lift `e` times smaller.
const SPAN: f64 = 500.0;
/// The lift of a word used just now, before the logarithm.
const LIFT: f64 = 4.0;
/// How many words are kept; the ones least lately used go first.
const MAX_WORDS: usize = 10_000;
const HEADER: &str = "ngosen-recency 1";

#[derive(Default)]
pub struct Recency {
    clock: u64,
    last: HashMap<String, u64>,
    changed: bool,
}

impl Recency {
    /// Notes `words`, learned in this order, as used now.
    pub fn note<'a>(&mut self, words: impl IntoIterator<Item = &'a str>) {
        for word in words {
            // A clock read from a damaged file may be at its largest.
            self.clock = self.clock.saturating_add(1);
            self.last.insert(timsen::stored_spelling(word), self.clock);
            self.changed = true;
        }
        // Trimmed in batches, so a full list is not sorted on every word.
        if self.last.len() > MAX_WORDS + MAX_WORDS / 10 {
            self.trim();
        }
    }

    /// Keeps the `MAX_WORDS` words used last.
    fn trim(&mut self) {
        let Some(cut) = self
            .last
            .len()
            .checked_sub(MAX_WORDS)
            .filter(|&cut| cut > 0)
        else {
            return;
        };
        let mut ages: Vec<u64> = self.last.values().copied().collect();
        let (_, &mut oldest_kept, _) = ages.select_nth_unstable(cut);
        self.last.retain(|_, at| *at >= oldest_kept);
    }

    /// What to add to the score of `word`, spelled as the suggestion box gives it.
    pub fn lift(&self, word: &str) -> f64 {
        self.last.get(word).map_or(0.0, |&at| {
            let since = self.clock.saturating_sub(at) as f64;
            (LIFT * (-since / SPAN).exp()).ln_1p()
        })
    }

    pub fn clear(&mut self) {
        self.changed = self.changed || !self.last.is_empty();
        self.clock = 0;
        self.last.clear();
    }

    pub fn is_changed(&self) -> bool {
        self.changed
    }

    /// What [`Recency::take_text`] gave could not be written: it is still to save.
    pub fn unsaved(&mut self) {
        self.changed = true;
    }

    /// Whether `text` was written by a newer version, to be left alone.
    pub fn is_newer(text: &str) -> bool {
        super::learned_lists::newer_format(text, HEADER)
    }

    /// Reads what [`Recency::take_text`] wrote; anything else reads as nothing used yet.
    pub fn read(text: &str) -> Recency {
        let mut lines = text.lines();
        let clock = (lines.next() == Some(HEADER))
            .then(|| lines.next()?.strip_prefix("clock\t")?.parse().ok())
            .flatten();
        let Some(clock) = clock else {
            return Recency::default();
        };
        let last = lines
            .filter_map(|line| {
                let (word, at) = line.split_once('\t')?;
                let at: u64 = at.parse().ok()?;
                (!word.is_empty() && at <= clock).then(|| (word.to_string(), at))
            })
            .collect();
        Recency {
            clock,
            last,
            changed: false,
        }
    }

    /// The text to keep in the file, if anything changed since the last call, with only the words
    /// `knows` accepts; empty when none is left.
    pub fn take_text(&mut self, knows: impl Fn(&str) -> bool) -> Option<String> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        // A word the dictionary faded to nothing is not kept here either.
        self.last.retain(|word, _| knows(word));
        if self.last.is_empty() {
            return Some(String::new());
        }
        self.trim();
        let mut text = format!("{HEADER}\nclock\t{}\n", self.clock);
        let mut words: Vec<(&String, &u64)> = self.last.iter().collect();
        words.sort_unstable_by_key(|&(_, at)| std::cmp::Reverse(*at));
        for (word, at) in words {
            let _ = writeln!(text, "{word}\t{at}");
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_used_lately_is_lifted_more() {
        let mut r = Recency::default();
        r.note(["xa"]);
        r.note(std::iter::repeat_n("khác", 499));
        r.note(["gần"]);
        assert!(r.lift("gần") > r.lift("xa"));
        assert!(r.lift("xa") > 0.0);
        assert_eq!(r.lift("chưa"), 0.0);
        // After SPAN words the lift is ln(1 + LIFT / e).
        assert!((r.lift("xa") - (LIFT / 1f64.exp()).ln_1p()).abs() < 1e-9);
    }

    #[test]
    fn words_are_kept_by_their_stored_spelling() {
        let mut r = Recency::default();
        r.note(["Hòa"]);
        assert!(r.lift("hoà") > 0.0);
    }

    #[test]
    fn the_file_reads_back_what_was_written() {
        let mut r = Recency::default();
        r.note(["một", "hai", "một"]);
        let text = r.take_text(|_| true).unwrap();
        assert!(r.take_text(|_| true).is_none(), "nothing new");
        let back = Recency::read(&text);
        for word in ["một", "hai", "ba"] {
            assert_eq!(back.lift(word), r.lift(word), "{word}");
        }
    }

    #[test]
    fn a_file_of_another_kind_reads_as_nothing_used() {
        let r = Recency::read("timsen-personal 1\n1\t3\tmột\n");
        assert_eq!(r.lift("một"), 0.0);
        assert_eq!(r.clock, 0);
    }

    #[test]
    fn the_least_lately_used_words_go_first() {
        let mut r = Recency::default();
        let words: Vec<String> = (0..MAX_WORDS + MAX_WORDS / 10 + 1)
            .map(|i| format!("w{i}"))
            .collect();
        r.note(words.iter().map(String::as_str));
        assert_eq!(r.last.len(), MAX_WORDS);
        assert_eq!(r.lift("w0"), 0.0);
        assert!(r.lift(words.last().unwrap()) > 0.0);
    }

    #[test]
    fn the_file_holds_no_more_than_the_words_kept() {
        let mut r = Recency::default();
        let words: Vec<String> = (0..=MAX_WORDS).map(|i| format!("w{i}")).collect();
        r.note(words.iter().map(String::as_str));
        let text = r.take_text(|_| true).unwrap();
        assert_eq!(Recency::read(&text).last.len(), MAX_WORDS);
        assert_eq!(r.lift("w0"), 0.0);
    }

    #[test]
    fn a_clock_read_at_its_largest_does_not_overflow() {
        let mut r = Recency::read(&format!("{HEADER}\nclock\t{}\n", u64::MAX));
        r.note(["một"]);
        assert!(r.lift("một") > 0.0);
    }

    #[test]
    fn forgetting_empties_the_file() {
        let mut r = Recency::default();
        r.note(["một"]);
        r.take_text(|_| true);
        r.clear();
        assert_eq!(r.take_text(|_| true).as_deref(), Some(""));
        assert_eq!(r.lift("một"), 0.0);
    }
}
