// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The word being typed with BiAn. A tone key ends a word and shows the Space after it, which stays
//! open until the next key: a letter goes after it and a comma takes its place.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::{Spelling, shown, with_case_of, word};
use crate::engine::{KEY_BACKSPACE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};

pub(super) const TONE_KEYS: &str = "sfrxj";

const CLOSING: &str = ",.;:!?)]}/…";

/// English words whose keys spell something else.
static ENGLISH: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("english.txt").lines().collect());

/// The tone key people mean by a code that is no word without one.
static MISSING_TONES: LazyLock<HashMap<&str, char>> = LazyLock::new(|| {
    let codes = include_str!("missing-tones.txt").lines();
    codes
        .filter_map(|code| Some((&code[..code.len() - 1], code.chars().last()?)))
        .collect()
});

/// The Space after the last word, still open to a mark that takes its place.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Space {
    #[default]
    None,
    /// Shown by a tone key.
    Shown,
    Typed,
}

#[derive(Clone)]
struct Ended {
    keys: String,
    /// As the field got it, with the Space before it.
    text: String,
    toned: bool,
}

/// A word the open keys end as.
struct Ending {
    word: String,
    /// The keys that type it, with a tone key added where they lacked one.
    keys: String,
    toned: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Rules {
    pub(crate) spelling: Spelling,
    /// Gives a code that is no word the tone key it most likely lacks.
    pub(crate) adds_missing_tone: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Typing {
    keys: String,
    /// `keys` end with their tone key, and the Space after the word is gone.
    toned: bool,
    /// The words since the last Space typed, and after that Space the ones before it.
    ended: Vec<Ended>,
    space: Space,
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
    fn commit(commit: String) -> Self {
        Self {
            used: true,
            commit,
            change: None,
        }
    }
}

fn is_english(keys: &str) -> bool {
    ENGLISH.contains(keys.to_lowercase().as_str())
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
        if self.space == Space::None { "" } else { " " }
    }

    /// The word of `keys` when a tone key ended it.
    fn toned_word(&self, spelling: Spelling) -> Option<String> {
        let lower = self.keys.to_lowercase();
        let tone = lower.chars().last().filter(|_| self.toned)?;
        word(&lower[..lower.len() - 1], Some(tone), spelling)
    }

    pub(crate) fn preedit(&self, spelling: Spelling) -> String {
        let text = if self.keys.is_empty() {
            String::new()
        } else {
            let word = self.toned_word(spelling);
            let word = word.unwrap_or_else(|| shown(&self.keys.to_lowercase()));
            with_case_of(&word, &self.keys)
        };
        format!("{}{text}", self.lead())
    }

    /// The words the open one runs together with.
    fn run(&self) -> &[Ended] {
        if self.space == Space::Shown {
            &self.ended
        } else {
            &[]
        }
    }

    /// The keys and the text of the words joined by tone keys, the open one included.
    pub(crate) fn joined(&self, spelling: Spelling) -> Option<(String, String)> {
        let (mut keys, mut text) = (String::new(), String::new());
        for word in self.run() {
            keys.push_str(&word.keys);
            text.push_str(&word.text);
        }
        if !self.keys.is_empty() || !keys.is_empty() {
            keys.push_str(&self.keys);
            text.push_str(&self.preedit(spelling));
        }
        (!keys.is_empty()).then_some((keys, text))
    }

    /// `c` is the character `key_val` types, if any.
    pub(crate) fn key(
        &mut self,
        key_val: u32,
        c: Option<char>,
        shortcut: bool,
        rules: Rules,
    ) -> Step {
        match (key_val, c) {
            _ if shortcut => self.leave(rules.spelling),
            (KEY_BACKSPACE, _) => self.backspace(),
            (KEY_RETURN | KEY_KP_ENTER | KEY_TAB, _) => self.end(None, rules),
            (_, Some(c)) if c.is_ascii_alphabetic() => self.letter(c, rules.spelling),
            (_, Some(c)) if c.is_ascii_digit() && self.takes_digit() => {
                self.keys.push(c);
                Step::commit(String::new())
            }
            (_, Some(c)) => self.end(Some(c), rules),
            _ => self.leave(rules.spelling),
        }
    }

    pub(crate) fn composes_with(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || c.is_ascii_digit() && self.takes_digit()
    }

    fn takes_digit(&self) -> bool {
        !self.toned && (!self.keys.is_empty() || self.space == Space::Shown)
    }

    /// Text goes on elsewhere: the word stays as the field shows it.
    fn leave(&mut self, spelling: Spelling) -> Step {
        let commit = self.preedit(spelling);
        self.clear();
        Step {
            commit,
            ..Step::default()
        }
    }

    /// Takes the last key back, or the Space before the next word. The word before it then opens
    /// again with `reopen`, for a front end that can replace it.
    fn backspace(&mut self) -> Step {
        let used = !self.keys.is_empty() || self.space != Space::None;
        if self.keys.pop().is_some() {
            self.toned = false;
        } else if self.space != Space::None {
            self.space = Space::None;
        } else {
            self.ended.clear();
        }
        Step {
            used,
            ..Step::default()
        }
    }

    /// Makes the last word ended the open one again, once Backspace took the Space after it.
    pub(crate) fn reopen(&mut self, text: &str) -> bool {
        let last = self.ended.pop().filter(|last| {
            self.space == Space::None && self.keys.is_empty() && last.text.trim_start() == text
        });
        self.clear();
        let Some(last) = last else {
            return false;
        };
        self.toned = last.toned;
        self.keys = last.keys;
        true
    }

    fn letter(&mut self, c: char, spelling: Spelling) -> Step {
        let base = self.keys[..self.keys.len() - usize::from(self.toned)].to_owned();
        let tone = c.to_ascii_lowercase();
        if !base.is_empty()
            && TONE_KEYS.contains(tone)
            && let Some(word) = word(&base.to_lowercase(), Some(tone), spelling)
        {
            let keys = format!("{base}{c}");
            let text = format!("{}{}", self.lead(), with_case_of(&word, &keys));
            self.keep_ended(Ended {
                keys,
                text: text.clone(),
                toned: true,
            });
            self.space = Space::Shown;
            return Step::commit(text);
        }
        if self.toned {
            let word = self.preedit(spelling);
            self.clear();
            self.keys.push(c);
            return Step::commit(word);
        }
        // The Space typed is settled once a word starts after it.
        let settled = self.space == Space::Typed;
        if settled || self.space == Space::None && self.keys.is_empty() {
            self.clear();
        }
        self.keys.push(c);
        Step::commit(if settled { " " } else { "" }.to_owned())
    }

    fn keep_ended(&mut self, word: Ended) {
        if self.space != Space::Shown {
            self.ended.clear();
        }
        self.ended.push(word);
        self.keys.clear();
        self.toned = false;
    }

    /// What the open keys end as when no tone key ends them.
    fn ending(&self, rules: Rules) -> Option<Ending> {
        let lower = self.keys.to_lowercase();
        if let Some(word) = self.toned_word(rules.spelling) {
            return Some(Ending {
                word,
                keys: self.keys.clone(),
                toned: true,
            });
        }
        if let Some(plain) = word(&lower, None, rules.spelling) {
            // gì alone is written with a tone its keys leave out.
            let toned = lower == "j";
            return Some(Ending {
                word: plain,
                keys: format!("{}{}", self.keys, if toned { "f" } else { "" }),
                toned,
            });
        }
        let acronym = self.keys.chars().all(|c| c.is_ascii_uppercase());
        if !rules.adds_missing_tone || acronym {
            return None;
        }
        let tone = *MISSING_TONES.get(lower.as_str())?;
        let word = word(&lower, Some(tone), rules.spelling)?;
        Some(Ending {
            word,
            keys: format!("{}{tone}", self.keys),
            toned: true,
        })
    }

    /// Where in the run the longest English word ending with the open keys starts, and its keys.
    fn english(&self) -> Option<(usize, String)> {
        if self.toned {
            return None;
        }
        let run = self.run();
        (0..=run.len()).find_map(|first| {
            let words = run[first..].iter().map(|word| word.keys.as_str());
            let keys: String = words.chain([self.keys.as_str()]).collect();
            is_english(&keys).then_some((first, keys))
        })
    }

    fn end(&mut self, c: Option<char>, rules: Rules) -> Step {
        if self.keys.is_empty() && self.space != Space::Shown {
            return self.end_space(c);
        }
        let english = self.english();
        let ending = self.ending(rules);
        if c == Some(' ') && english.is_none() && (self.keys.is_empty() || ending.is_some()) {
            return self.end_with_space(ending);
        }
        let last = if self.keys.is_empty() {
            // The Space already shown is the one typed now, and closing marks sit right after the word.
            let takes_space = c.is_some_and(|c| c == ' ' || CLOSING.contains(c));
            if takes_space { "" } else { self.lead() }.to_owned()
        } else {
            let typed = ending.filter(|_| english.is_none()).map_or_else(
                || self.keys.clone(),
                |ending| with_case_of(&ending.word, &self.keys),
            );
            format!("{}{typed}", self.lead())
        };
        let after: String = c.into_iter().collect();
        let commit = last + &after;
        let change = english.and_then(|(first, keys)| {
            let end = if self.keys.is_empty() {
                &commit
            } else {
                &after
            };
            self.change_to_english(first, &commit, keys + end)
        });
        self.clear();
        Step {
            used: c.is_some(),
            commit,
            change,
        }
    }

    /// Ends the Space typed last, or nothing.
    fn end_space(&mut self, c: Option<char>) -> Step {
        let open = self.space == Space::Typed;
        self.clear();
        if !open {
            return Step::default();
        }
        let after: String = c.into_iter().collect();
        let lead = if matches!(c, Some(',' | '.')) {
            ""
        } else {
            " "
        };
        Step {
            used: c.is_some(),
            commit: format!("{lead}{after}"),
            change: None,
        }
    }

    /// Ends the open word, if any, and leaves the Space typed after it open.
    fn end_with_space(&mut self, ending: Option<Ending>) -> Step {
        let commit = ending.map_or_else(String::new, |ending| {
            let word = with_case_of(&ending.word, &self.keys);
            let text = format!("{}{word}", self.lead());
            self.keep_ended(Ended {
                keys: ending.keys,
                text: text.clone(),
                toned: ending.toned,
            });
            text
        });
        self.space = Space::Typed;
        Step::commit(commit)
    }

    /// The change that makes the words from `first` on, with `commit` after them, `english`; None
    /// when they are not in the field yet.
    fn change_to_english(
        &self,
        first: usize,
        commit: &str,
        english: String,
    ) -> Option<(String, String)> {
        let old: String = self.run()[first..]
            .iter()
            .map(|word| word.text.as_str())
            .collect();
        if old.is_empty() {
            return None;
        }
        let lead = if old.starts_with(' ') { " " } else { "" };
        Some((old + commit, format!("{lead}{english}")))
    }
}
