// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The word being typed with BiAn. A tone key ends a word and shows the Space after it, which stays
//! open until the next key: a letter goes after it and a comma takes its place.

use super::{Spelling, shown, with_case_of, word};
use crate::engine::{KEY_BACKSPACE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};

const TONE_KEYS: &str = "sfrxj";

const CLOSING: &str = ",.;:!?)]}/…";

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
    /// The Space just typed after a Vietnamese word, which a comma or a full stop takes the place of.
    space: bool,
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
        if self.before.is_some() || self.space {
            " "
        } else {
            ""
        }
    }

    pub(crate) fn preedit(&self) -> String {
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
        let used = !self.preedit().is_empty();
        if self.keys.pop().is_none() {
            self.clear();
        }
        Step {
            used,
            ..Step::default()
        }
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
            return Step {
                used: true,
                commit,
                change: None,
            };
        }
        // The Space typed is settled once a word starts after it.
        let commit = if std::mem::take(&mut self.space) {
            " "
        } else {
            ""
        };
        self.keys.push(c);
        Step {
            used: true,
            commit: commit.to_owned(),
            change: None,
        }
    }

    fn end(&mut self, c: Option<char>, spelling: Spelling) -> Step {
        let after: String = c.into_iter().collect();
        let Some((keys, _)) = self.joined() else {
            if !std::mem::take(&mut self.space) {
                return Step::default();
            }
            let lead = if matches!(c, Some(',' | '.')) {
                ""
            } else {
                " "
            };
            return Step {
                used: c.is_some(),
                commit: format!("{lead}{after}"),
                change: None,
            };
        };
        let english = ENGLISH
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case(&keys));
        let ends = word(&self.keys.to_lowercase(), None, spelling);
        if c == Some(' ') && !english && (self.keys.is_empty() || ends.is_some()) {
            let commit = ends.map_or_else(String::new, |w| {
                format!("{}{}", self.lead(), with_case_of(&w, &self.keys))
            });
            self.clear();
            self.space = true;
            return Step {
                used: true,
                commit,
                change: None,
            };
        }
        let last = if self.keys.is_empty() {
            // The Space already shown is the one typed now, and closing marks sit right after the word.
            let takes_space = c.is_some_and(|c| c == ' ' || CLOSING.contains(c));
            if takes_space { "" } else { self.lead() }.to_owned()
        } else {
            let typed = ends
                .filter(|_| !english || self.before.is_some())
                .map_or_else(|| self.keys.clone(), |w| with_case_of(&w, &self.keys));
            format!("{}{typed}", self.lead())
        };
        let commit = last + &after;
        let change = (self.before.take())
            .filter(|_| english)
            .map(|(_, text)| (text + &commit, keys + &after));
        self.clear();
        Step {
            used: c.is_some(),
            commit,
            change,
        }
    }
}
