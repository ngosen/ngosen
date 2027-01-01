// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The words typed and left alone, handed over once to be learned.

use super::as_typed::Tap;
use super::{Ended, Rules, Space, Typing, WORDS_REMEMBERED};

/// Words in a row, None for one not known to be right.
pub(crate) type Run = Vec<Option<String>>;

impl Ended {
    fn ends_sentence(&self) -> bool {
        self.after.chars().any(|c| c != ' ')
    }

    /// The words it shows that were not handed over yet.
    fn hand_over(&mut self) -> Run {
        let known =
            !(self.english || self.foreign || self.given || self.cut || self.text.is_empty());
        let right = !std::mem::replace(&mut self.learned, true) && known;
        if !right {
            return vec![None];
        }
        (self.text.split_whitespace())
            .map(|word| Some(word.to_owned()))
            .collect()
    }
}

/// The keys of the words given back in `words`, with the letters typed right after them. The last
/// is left for later unless `sure`: more letters may come, or a tap that takes it back.
fn given_back(words: &mut [Ended], sure: bool) -> Vec<String> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = words[from..].iter().position(|word| word.given_back) {
        let first = from + at;
        let goes_on = |pair: &[Ended]| {
            pair[0].after.is_empty() && pair[1].english && !pair[1].text.starts_with(' ')
        };
        let more = words[first..].windows(2).take_while(|pair| goes_on(pair));
        let end = first + more.count() + 1;
        if end == words.len() && !sure {
            break;
        }
        let parts = &mut words[first..end];
        if !parts.iter().any(|word| word.cut) {
            let keys: String = parts.iter().map(|word| word.typed.as_str()).collect();
            found.push(keys.to_lowercase());
        }
        for word in parts {
            word.given_back = false;
        }
        from = end;
    }
    found
}

/// The runs of `words`, less those with nothing to learn. The last word is left out unless `sure`:
/// Backspace may still change it.
fn runs(words: &mut [Ended], sure: bool) -> Vec<Run> {
    let last = words.len().saturating_sub(1);
    let mut runs = vec![Run::new()];
    for (at, word) in words.iter_mut().enumerate() {
        let run = if at == last && !sure {
            vec![None]
        } else {
            word.hand_over()
        };
        if let Some(open) = runs.last_mut() {
            open.extend(run);
        }
        if word.ends_sentence() {
            runs.push(Run::new());
        }
    }
    runs.retain(|run| run.iter().any(Option::is_some));
    runs
}

impl Typing {
    /// Forgets the words before, which the field may still hold; `sure` when they are done with.
    pub(super) fn part_with_words(&mut self, sure: bool) {
        // Sent, or typed on, right after the front end ended the last word.
        if self.ended.is_empty()
            && let Some((words, parted_sure)) = &mut self.parted
        {
            *parted_sure |= sure;
            self.parted_given_back.extend(given_back(words, sure));
            return;
        }
        let mut words = std::mem::take(&mut self.ended);
        // No tap can take the last one back now. One the front end put there may lack letters, though.
        let whole = self.space != Space::None
            || words
                .last()
                .is_some_and(|word| !word.given || !word.after.is_empty());
        self.parted_given_back
            .extend(given_back(&mut words, sure || whole));
        self.parted = Some((words, sure));
    }

    /// The keys of the words given back as typed and left so. Call it before `take_to_learn`.
    pub(crate) fn take_given_back(&mut self) -> Vec<String> {
        let mut found = std::mem::take(&mut self.parted_given_back);
        found.extend(given_back(&mut self.ended, false));
        found
    }

    /// The keys of a word kept as typed that is to be Vietnamese again.
    pub(crate) fn take_went_back(&mut self) -> Option<String> {
        self.went_back.take()
    }

    /// A front end changed the word of `keys`, kept as typed, to Vietnamese. Undone by `clear`.
    pub(crate) fn note_went_back(&mut self, keys: &str) {
        let keys = keys.trim_matches(|c: char| !c.is_ascii_alphabetic());
        self.went_back = Some(keys.to_lowercase());
    }

    /// The words to learn now: those of sentences before the open one, so there is time to put a
    /// word right, and those the run just parted with.
    pub(crate) fn take_to_learn(&mut self) -> Vec<Run> {
        let mut found = (self.parted.take())
            .map(|(mut words, sure)| runs(&mut words, sure))
            .unwrap_or_default();
        // The words of an early one are still counted from the start of the run.
        if self.early.is_some() {
            return found;
        }
        // A long sentence goes in parts, before its first words are forgotten.
        let long = self.ended.len() >= WORDS_REMEMBERED && !self.ended[0].learned;
        let open = self.ended.iter().rposition(Ended::ends_sentence);
        let open = open.filter(|at| at + 1 < self.ended.len());
        let until = if long {
            self.ended.len()
        } else {
            open.map_or(0, |at| at + 1)
        };
        if self.ended[..until].iter().all(|word| word.learned) {
            return found;
        }
        found.extend(runs(&mut self.ended[..until], !long));
        // The other reading has the same words before the last.
        let mut learned = self.ended.iter().map(|word| word.learned);
        if let Some(other) = &mut self.other {
            for word in &mut other.typing.ended {
                word.learned |= learned.next().unwrap_or_default();
            }
        }
        found
    }

    /// Ends the open word where it is and returns its text. It is learned only if the field shows it
    /// in full: `viêt` still lacks its tone.
    pub(crate) fn finish(&mut self, rules: Rules) -> String {
        let shown = self.preedit();
        let open = !self.keys.is_empty();
        let english = self.english(rules).filter(|_| open);
        if let Some((first, _)) = &english {
            // `té t` of `test`: the next key would have made these words English.
            let first = self.before_run() + first;
            for word in &mut self.ended[first..] {
                word.learned = true;
            }
        }
        let ending = (open && english.is_none())
            .then(|| self.ending(rules))
            .flatten();
        if let Some(ending) = ending
            && ending.word.to_lowercase() == shown.trim_start().to_lowercase()
        {
            let typed = self.keys.clone();
            self.keep_ended(Ended::new(typed, ending.keys, ending.toned, shown.clone()));
        } else if open && self.given_back {
            let keys = self.keys.clone();
            self.keep_ended(Ended {
                english: true,
                ..Ended::new(keys.clone(), keys, false, shown.clone())
            });
        }
        self.clear();
        shown
    }

    /// Nothing can change the words any more.
    pub(crate) fn sent(&mut self) {
        self.part_with_words(true);
    }

    /// Never learns the words typed so far.
    pub(crate) fn drop_to_learn(&mut self) {
        self.parted = None;
        self.parted_given_back.clear();
        self.given_back = false;
        self.went_back = None;
        for word in &mut self.ended {
            word.learned = true;
            word.given_back = false;
        }
        if let Some(other) = &mut self.other {
            other.typing.drop_to_learn();
        }
        match &mut self.tapped {
            Some(Tap::GaveBack(given)) => given.before.drop_to_learn(),
            Some(Tap::Ended(before)) => before.drop_to_learn(),
            _ => {}
        }
        if let Some(early) = &mut self.early {
            early.vietnamese.drop_to_learn();
        }
    }
}
