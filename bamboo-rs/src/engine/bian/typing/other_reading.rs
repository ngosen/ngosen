// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The other language the last keys could be, kept ready so a tap can change to it and back.

use super::{Rules, Space, Step, Typing, text_of};

/// The state the same keys give in the other language.
#[derive(Clone)]
pub(super) struct Other {
    pub(super) typing: Typing,
    /// The words that differ, as shown now and in `typing`, with the open Space.
    shown: String,
    instead: String,
}

impl Typing {
    /// Finds the other reading of the word the last key ended. `before` is the state before `c`.
    pub(super) fn find_other(&mut self, before: &Self, key_val: u32, c: char, rules: Rules) {
        let ended = self.keys.is_empty() && self.early.is_none() && !self.telex;
        if !ended || before.reopened.is_some() || before.english {
            return;
        }
        let other = if self.kept_english.is_some() {
            let mut other = (before.early.as_ref())
                .map_or_else(|| before.clone(), |early| early.vietnamese.clone());
            let rules = Rules {
                reads_english: false,
                ..rules
            };
            other.key_after(key_val, Some(c), false, rules);
            other
        } else if c.is_ascii_alphabetic() {
            // A tone key showed the Space, which ends the English word too.
            if self.space != Space::Shown {
                return;
            }
            let Some(mut other) = self.in_other_english(' ', rules) else {
                return;
            };
            // Nobody typed that Space, so a mark takes its place, but the next letters are apart.
            other.space = Space::Shown;
            if let Some(word) = other.ended.last_mut() {
                word.joined = false;
            }
            other
        } else if let Some(other) = before.in_other_english(c, rules) {
            other
        } else {
            return;
        };
        self.keep_other(other);
    }

    /// The state with the longest listed English word ending the run kept as typed.
    fn in_other_english(&self, c: char, rules: Rules) -> Option<Self> {
        let run = self.run();
        let (first, keys) = (0..=run.len()).find_map(|first| {
            let typed = run[first..].iter().map(|word| word.typed.as_str());
            let keys: String = typed.chain([self.keys.as_str()]).collect();
            let given = run[first..].iter().any(|word| word.given);
            let offers = rules.may_be_english(&keys) && !rules.is_rarely_english(&keys);
            (keys.len() > 1 && !given && offers).then_some((first, keys))
        })?;
        let mut other = self.clone();
        other.end_english(Some(c), first, &keys, None);
        Some(other)
    }

    fn keep_other(&mut self, mut other: Self) {
        let whole = |typing: &Self| text_of(&typing.ended) + &typing.preedit();
        let (shown, instead) = (whole(self), whole(&other));
        if shown == instead {
            return;
        }
        // From the start of the first word that differs.
        let same = (shown.char_indices().zip(instead.chars())).take_while(|((_, a), b)| a == b);
        let start = (same.filter(|((_, a), _)| *a == ' ').last()).map_or(0, |((at, _), _)| at + 1);
        other.kept_english = None;
        other.space_in_field = false;
        self.other = Some(Box::new(Other {
            typing: other,
            shown: shown[start..].to_owned(),
            instead: instead[start..].to_owned(),
        }));
    }

    /// The words the last keys give in the other language, without what follows them.
    pub(crate) fn other_reading(&self) -> Option<&str> {
        let words = &self.other.as_ref()?.instead;
        Some(words.trim_end_matches(|c: char| !c.is_alphanumeric()))
    }

    /// Changes to the other reading, and keeps this one as the other.
    pub(crate) fn swap_reading(&mut self) -> Option<Step> {
        let Other {
            mut typing,
            shown,
            instead,
        } = *self.other.take()?;
        let in_field = |text: &str, typing: &Self| {
            let open = typing.preedit();
            text.strip_suffix(open.as_str()).unwrap_or(text).to_owned()
        };
        let change = (in_field(&shown, self), in_field(&instead, &typing));
        let english = self.ended.last().filter(|word| word.english);
        typing.went_back = english.map(|word| word.typed.to_lowercase());
        self.kept_english = None;
        self.space_in_field = false;
        typing.other = Some(Box::new(Other {
            typing: std::mem::take(self),
            shown: instead,
            instead: shown,
        }));
        typing.forget_old_words();
        *self = typing;
        Some(Step {
            used: true,
            commit: String::new(),
            change: Some(change),
        })
    }
}
