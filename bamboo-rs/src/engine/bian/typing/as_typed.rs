// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A tap that keeps one word as typed: the one just typed, or the next one.

use super::{Rules, Space, Step, Typing, text_of, unlisted};

/// What the last tap did, which the next one takes back before it tries the other.
#[derive(Clone)]
pub(super) enum Tap {
    /// The word before is as typed again. With it, the state before and the text the field had.
    GaveBack(Box<Typing>, String),
    /// The word before was given back, and is as it was.
    TookBack,
    /// The next word was to stay as typed.
    NextWord,
}

impl Typing {
    pub(crate) fn as_typed(&self) -> bool {
        self.as_typed
    }

    /// Gives the last word back as typed where a Space typed does not part it from the cursor, else
    /// keeps the next word as typed. More taps undo that, then do the other.
    pub(crate) fn tap_as_typed(&mut self, rules: Rules) -> Step {
        self.kept_english = None;
        self.other = None;
        let done = Step::commit(String::new());
        let tapped = match self.tapped.take() {
            Some(Tap::GaveBack(before, text)) => {
                *self = *before;
                self.tapped = Some(Tap::TookBack);
                return Step::commit(text);
            }
            tapped => tapped,
        };
        if self.as_typed {
            // Keys of a word under way have no other reading to go back to.
            if self.keys.is_empty() {
                self.as_typed = false;
                self.tapped = Some(Tap::NextWord);
            }
            return done;
        }
        let open = !self.keys.is_empty() || self.early.is_some();
        let gives_back = open
            || self.space == Space::Shown
                && !self.codes().is_empty()
                && match tapped {
                    Some(Tap::NextWord) => true,
                    Some(_) => false,
                    None => self.last_looks_foreign(rules),
                };
        if gives_back {
            return self.give_back(rules);
        }
        self.as_typed = true;
        done
    }

    fn last_looks_foreign(&self, rules: Rules) -> bool {
        self.known_starts(rules).next().is_some()
            || unlisted::looks_foreign(&self.codes(), self.layout)
    }

    /// Opens the last word again with its keys as typed.
    fn give_back(&mut self, rules: Rules) -> Step {
        let before = self.clone();
        let codes = self.codes();
        let first = if self.early.is_some() {
            codes.len().saturating_sub(1)
        } else if self.english {
            self.typed_run().len()
        } else {
            self.likely_starts(rules).first().copied().unwrap_or(0)
        };
        let keys = codes[first..].concat();
        let ended = self.typed_run().get(first..).unwrap_or_default();
        let (text, length) = (text_of(ended), ended.len());
        if length > 0 {
            self.space = if text.starts_with(' ') {
                Space::Shown
            } else {
                Space::None
            };
            self.ended.truncate(self.ended.len() - length);
        }
        self.keys = keys;
        self.reopened = None;
        self.early = None;
        self.english = true;
        self.as_typed = true;
        self.tapped = Some(Tap::GaveBack(Box::new(before), text.clone()));
        Step {
            change: (!text.is_empty()).then_some((text, String::new())),
            ..Step::commit(String::new())
        }
    }

    pub(super) fn letter_as_typed(&mut self, c: char) -> Step {
        let settled = self.keys.is_empty() && self.space == Space::Typed;
        if settled {
            self.settle(" ");
        }
        self.english = true;
        self.keys.push(c);
        Step::commit(if settled { " " } else { "" }.to_owned())
    }
}
