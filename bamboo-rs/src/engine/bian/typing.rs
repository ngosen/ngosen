// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The word being typed with BiAn. A tone key ends a word without a Space, so the next word shows
//! one before it: ` v`, ` viêt`, ` việt`.

use super::{Spelling, shown, with_case_of, word};
use crate::engine::{KEY_BACKSPACE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};

const TONE_KEYS: &str = "sfrxj";

/// English words whose keys spell Vietnamese ones, enough to try how putting them back feels.
const ENGLISH: &str = "abstract account address adjust android apps assets banks best browser \
    bus cards class classes cost course css dark desktop discord docs does error excel exist fast \
    files firefox first for forms fps google host hosts https insert install iphone just last \
    linux list lists master mobile more most mouse office order orders params password past post \
    posts process project reset rest result scripts search server service short start status \
    system test tests text this trust type used user users version was windows word words works \
    world";

#[derive(Clone, Default)]
pub(crate) struct Typing {
    keys: String,
    /// The keys and the text of the words a tone key ended since the last Space.
    before: Option<(String, String)>,
    /// Backspace took the word after the added Space, which stays in the field.
    bare_space: bool,
    /// The next word is typed in Telex.
    pub(crate) telex: bool,
}

/// What a key did.
#[derive(Default)]
pub(crate) struct Step {
    pub(crate) used: bool,
    pub(crate) commit: String,
    /// The text to change once `commit` is in the field, and what it becomes.
    pub(crate) change: Option<(String, String)>,
}

impl Step {
    fn used() -> Self {
        Self {
            used: true,
            ..Self::default()
        }
    }
}

impl Typing {
    pub(crate) fn in_telex(telex: bool) -> Self {
        Self {
            telex,
            ..Self::default()
        }
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn keys(&self) -> &str {
        &self.keys
    }

    fn lead(&self) -> &'static str {
        if self.before.is_some() || self.bare_space {
            " "
        } else {
            ""
        }
    }

    pub(crate) fn preedit(&self) -> String {
        if self.keys.is_empty() && !self.bare_space {
            return String::new();
        }
        let text = if self.keys.is_empty() {
            String::new()
        } else {
            with_case_of(&shown(&self.keys.to_lowercase()), &self.keys)
        };
        format!("{}{text}", self.lead())
    }

    /// The keys and the text of the words joined by tone keys, the open one included.
    pub(crate) fn joined(&self) -> Option<(String, String)> {
        let (mut keys, mut text) = self.before.clone().unwrap_or_default();
        keys.push_str(&self.keys);
        text.push_str(&self.preedit());
        (!keys.is_empty()).then_some((keys, text))
    }

    pub(crate) fn key(&mut self, key_val: u32, shortcut: bool, spelling: Spelling) -> Step {
        let c = char::from_u32(key_val).filter(|_| key_val < 0xff00);
        match (key_val, c) {
            _ if shortcut => self.leave(),
            (KEY_BACKSPACE, _) => self.backspace(),
            (KEY_RETURN | KEY_KP_ENTER | KEY_TAB, _) => self.end(None, spelling),
            (_, Some(c)) if c.is_ascii_alphabetic() => self.letter(c, spelling),
            (_, Some(c)) if c.is_ascii_digit() && self.joined().is_some() => {
                self.keys.push(c);
                Step::used()
            }
            (_, Some(c)) => self.end(Some(c), spelling),
            _ => self.leave(),
        }
    }

    /// Text goes on elsewhere: the word stays as the field shows it.
    fn leave(&mut self) -> Step {
        let commit = self.preedit();
        self.clear();
        Step {
            commit,
            ..Step::default()
        }
    }

    fn backspace(&mut self) -> Step {
        if self.keys.pop().is_none() {
            let used = self.bare_space;
            self.clear();
            return Step {
                used,
                ..Step::default()
            };
        }
        if self.keys.is_empty() {
            self.bare_space = self.before.take().is_some() || self.bare_space;
        }
        Step::used()
    }

    fn letter(&mut self, c: char, spelling: Spelling) -> Step {
        let tone = c.to_ascii_lowercase();
        if !self.keys.is_empty()
            && TONE_KEYS.contains(tone)
            && let Some(word) = word(&self.keys.to_lowercase(), Some(tone), spelling)
        {
            self.keys.push(c);
            let commit = format!("{}{}", self.lead(), with_case_of(&word, &self.keys));
            let (keys, text) = self.before.get_or_insert_default();
            keys.push_str(&std::mem::take(&mut self.keys));
            text.push_str(&commit);
            self.bare_space = false;
            return Step {
                used: true,
                commit,
                change: None,
            };
        }
        self.keys.push(c);
        Step::used()
    }

    fn end(&mut self, c: Option<char>, spelling: Spelling) -> Step {
        let after: String = c.into_iter().collect();
        let Some((keys, _)) = self.joined() else {
            let commit = self.preedit();
            self.clear();
            return Step {
                used: !commit.is_empty() && c.is_some(),
                commit: if commit.is_empty() {
                    commit
                } else {
                    commit + &after
                },
                change: None,
            };
        };
        let english = ENGLISH
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case(&keys));
        let last = if self.keys.is_empty() {
            String::new()
        } else {
            let typed = word(&self.keys.to_lowercase(), None, spelling)
                .filter(|_| !english || self.before.is_some())
                .map_or_else(|| self.keys.clone(), |w| with_case_of(&w, &self.keys));
            format!("{}{typed}", self.lead())
        };
        let commit = last + &after;
        let change = (self.before.take())
            .filter(|_| english)
            .map(|(_, text)| (text + &commit, keys + &after));
        self.clear();
        // A Space after an ended word is the app's own key, unless it brings a change.
        let used = c.is_some() && (change.is_some() || commit != after);
        Step {
            used,
            commit: if used || c.is_none() {
                commit
            } else {
                String::new()
            },
            change,
        }
    }
}
