// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! A tap that keeps one word as typed: the one just typed, or the next one.

use super::{Ended, Rules, Space, Step, Typing, text_of, unlisted};

/// What the last tap did, which the next one takes back before it tries the other.
#[derive(Clone)]
pub(super) enum Tap {
    GaveBack(Box<GivenBack>),
    /// The word before was given back, and is as it was.
    TookBack,
    /// The next word was to stay as typed.
    NextWord,
    /// The open word, kept as typed, ended where it was. Holds how things were before.
    Ended(Box<Typing>),
}

/// A word that is as typed again.
#[derive(Clone)]
pub(super) struct GivenBack {
    pub(super) before: Typing,
    /// What `before` had in the field for it.
    text: String,
    /// Other places it may start at, for the next taps.
    others: Vec<usize>,
}

impl Typing {
    pub(crate) fn as_typed(&self) -> bool {
        self.as_typed
    }

    /// Gives the last word back as typed where a Space typed does not part it from the cursor, else
    /// keeps the next word as typed. More taps undo that, then do the other. In a word kept as typed,
    /// ends it there.
    pub(crate) fn tap_as_typed(&mut self, rules: Rules) -> Step {
        self.kept_english = None;
        self.other = None;
        let done = Step::commit(String::new());
        let tapped = match self.tapped.take() {
            Some(Tap::GaveBack(given)) => {
                let GivenBack {
                    before,
                    text,
                    others,
                } = *given;
                *self = before;
                let step = if others.is_empty() {
                    self.tapped = Some(Tap::TookBack);
                    done
                } else {
                    self.give_back(others)
                };
                return Step {
                    commit: text,
                    ..step
                };
            }
            Some(Tap::Ended(before)) => {
                let text = before.preedit();
                *self = *before;
                return Step {
                    change: Some((text, String::new())),
                    ..done
                };
            }
            tapped => tapped,
        };
        if self.as_typed {
            if self.keys.is_empty() {
                self.as_typed = false;
                self.tapped = Some(Tap::NextWord);
                return done;
            }
            return self.end_as_typed();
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
            return self.give_back(self.starts(rules));
        }
        self.as_typed = true;
        done
    }

    /// Whether a tap is for the next word, the last one being ended and most likely Vietnamese.
    pub(crate) fn keeps_last_word(&self, rules: Rules) -> bool {
        self.keys.is_empty()
            && self.early.is_none()
            && self.space == Space::Shown
            && !self.codes().is_empty()
            && !self.last_looks_foreign(rules)
    }

    /// Whether the words a tone key ended are more likely one that is not Vietnamese. An everyday
    /// word is what it is, whatever its own keys look like: `max` is mostly mã.
    fn last_looks_foreign(&self, rules: Rules) -> bool {
        let codes = self.codes();
        let everyday = self.ended.last().is_some_and(Ended::is_everyday);
        let starts = codes.len() - usize::from(everyday && !codes.is_empty());
        let mut known = (self.known_starts(rules))
            .filter(|&first| first < starts)
            .peekable();
        // The counts of a known word say more than the look of its letters.
        if known.peek().is_some() {
            return known.any(|first| !rules.is_rarely_english(&codes[first..].concat()));
        }
        unlisted::looks_foreign(&codes, starts, self.layout)
    }

    /// Where in `codes` the last word may start, more than one where that is in doubt.
    fn starts(&self, rules: Rules) -> Vec<usize> {
        if self.early.is_some() {
            return vec![self.codes().len().saturating_sub(1)];
        }
        if self.english {
            return vec![self.typed_run().len()];
        }
        let known = self.known_starts(rules).next();
        known.map_or_else(
            || unlisted::close_starts(&self.codes(), self.layout),
            |first| vec![first],
        )
    }

    /// Ends the open word as it is. Letters typed next are no part of it.
    fn end_as_typed(&mut self) -> Step {
        let before = self.clone();
        let text = self.preedit();
        self.keep_ended(Ended {
            english: true,
            joined: false,
            ..Ended::new(self.keys.clone(), self.keys.clone(), false, text.clone())
        });
        self.space = Space::None;
        self.tapped = Some(Tap::Ended(Box::new(before)));
        Step::commit(text)
    }

    /// Opens the last word again with its keys as typed, from the first of `starts`.
    fn give_back(&mut self, mut starts: Vec<usize>) -> Step {
        if starts.is_empty() {
            return Step::commit(String::new());
        }
        let first = starts.remove(0);
        let before = self.clone();
        let codes = self.codes();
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
        self.given_back = true;
        self.tapped = Some(Tap::GaveBack(Box::new(GivenBack {
            before,
            text: text.clone(),
            others: starts,
        })));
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
