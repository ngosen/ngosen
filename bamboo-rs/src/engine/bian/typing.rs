// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The word being typed with BiAn. A tone key ends a word and shows the Space after it, which stays
//! open until the next key: a letter goes after it and a comma takes its place.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::shortcuts::{BianLevel, PHRASE_KEY, combined, phrase, second_space, shorter};
use super::{Spelling, shown, with_case_of, word};
use crate::engine::{BambooEngine, KEY_BACKSPACE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};

pub(super) const TONE_KEYS: &str = "sfrxj";

const CLOSING: &str = ",.;:!?)]}/…";

/// English words whose keys spell something else, with the lowest level where they do.
static ENGLISH: LazyLock<HashMap<&str, BianLevel>> = LazyLock::new(|| {
    [
        (include_str!("english.txt"), BianLevel::Full),
        (include_str!("english-shortcuts.txt"), BianLevel::Shortcuts),
        (
            include_str!("english-combined-keys.txt"),
            BianLevel::CombinedKeys,
        ),
    ]
    .into_iter()
    .flat_map(|(words, level)| words.lines().map(move |word| (word, level)))
    .collect()
});

/// English words whose keys Vietnamese text types more often, from the level given on.
static VIETNAMESE_FIRST: LazyLock<HashMap<&str, BianLevel>> = LazyLock::new(|| {
    (include_str!("vietnamese-first.tsv").lines())
        .filter_map(|line| {
            let (word, level) = line.split_once('\t')?;
            let level = match level {
                "1" => BianLevel::Full,
                "2" => BianLevel::Shortcuts,
                _ => BianLevel::CombinedKeys,
            };
            Some((word, level))
        })
        .collect()
});

/// Words in capitals, with the levels where they stay as typed: alone, and after another one, where
/// the text is more likely a heading.
static CAPITALS: LazyLock<HashMap<&str, (&str, &str)>> = LazyLock::new(|| {
    (include_str!("capitals.tsv").lines())
        .filter_map(|line| {
            let (word, levels) = line.split_once('\t')?;
            Some((word, levels.split_once('\t')?))
        })
        .collect()
});

/// English words Vietnamese text types more often, except right after another English word, with the
/// levels where that is so.
static AFTER_ENGLISH: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    (include_str!("after-english.tsv").lines())
        .filter_map(|line| line.split_once('\t'))
        .collect()
});

/// Words that go the other way with a first capital (`fan`, but Phan), with the levels where that
/// spelling is English.
static FIRST_CAPITAL: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    (include_str!("first-capital.tsv").lines())
        .filter_map(|line| line.split_once('\t'))
        .collect()
});

/// The word before, on the other side of a Space.
#[derive(Clone, Copy, Default)]
struct Before {
    capitals: bool,
    english: bool,
}

fn in_capitals(keys: &str) -> bool {
    keys.len() > 1 && keys.bytes().all(|b| b.is_ascii_uppercase())
}

/// As in `iOS`. More small letters before it are a word whose last keys got the Shift of the next.
fn has_inner_capital(keys: &str) -> bool {
    matches!(keys.as_bytes(), [first, second, _, ..]
        if first.is_ascii_lowercase() && second.is_ascii_uppercase())
}

/// Shorter words of the shared list are mostly abbreviations, which the lists here tell apart.
const SHARED_WORD_LETTERS: usize = 4;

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
    /// The keys pressed for it, less a Space.
    typed: String,
    /// The code of the word, in full where a missing tone or a combined key stood for part of it.
    keys: String,
    /// `keys` end with a tone key.
    toned: bool,
    /// As the field got it, with the Space before it.
    text: String,
    /// Kept as typed.
    english: bool,
}

/// A word the open keys end as.
struct Ending {
    word: String,
    keys: String,
    toned: bool,
}

/// A shorter way to type the word just ended.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ShorterWay {
    pub word: String,
    /// The keys to press, Space included.
    pub keys: String,
}

#[derive(Clone, Copy)]
pub(crate) struct Rules<'a> {
    pub(crate) spelling: Spelling,
    /// Gives a code that is no word the tone key it most likely lacks.
    pub(crate) adds_missing_tone: bool,
    /// Holds the lists every method shares and the words the user added.
    pub(crate) engine: &'a BambooEngine,
}

impl Rules<'_> {
    fn is_english(&self, keys: &str, before: Before) -> bool {
        let typed = keys;
        let keys = typed.to_lowercase();
        let level = match self.spelling.level {
            BianLevel::Full => '1',
            BianLevel::Shortcuts => '2',
            BianLevel::CombinedKeys | BianLevel::Phrases => '3',
        };
        if self.engine.bian_keeps_own_word(&keys) {
            return true;
        }
        if in_capitals(typed) {
            if let Some((alone, after)) = CAPITALS.get(typed) {
                return if before.capitals { after } else { alone }.contains(level);
            }
            if before.capitals && keys.len() < SHARED_WORD_LETTERS {
                return false;
            }
        }
        if before.english
            && AFTER_ENGLISH
                .get(typed)
                .is_some_and(|at| at.contains(level))
        {
            return true;
        }
        if typed.starts_with(|c: char| c.is_ascii_uppercase())
            && let Some(levels) = FIRST_CAPITAL.get(keys.as_str())
        {
            return levels.contains(level);
        }
        let from = |words: &HashMap<&str, BianLevel>| {
            (words.get(keys.as_str())).is_some_and(|from| *from <= self.spelling.level)
        };
        !from(&VIETNAMESE_FIRST)
            && (from(&ENGLISH)
                || keys.len() >= SHARED_WORD_LETTERS
                    && (self.engine.english_words.contains(&keys)
                        || self.engine.keep_guard.contains(&keys)))
    }
}

#[derive(Clone, Default)]
pub(crate) struct Typing {
    keys: String,
    /// The word `keys` ended as, open again after the Space behind it went.
    reopened: Option<Ended>,
    /// The words since the last Space typed, and after that Space the ones before it.
    ended: Vec<Ended>,
    space: Space,
    /// `keys` stay as typed: those of an English word opened again, or of the unit after a number.
    english: bool,
    /// Digits typed right before the next key.
    digits: usize,
    /// What the last key kept as English and the Vietnamese it stands for, as the field would show
    /// them, with the Space or mark typed after.
    kept_english: Option<(String, String)>,
    /// The Space shown before the last key is in the field, and only the change takes it out.
    space_in_field: bool,
    before: Before,
    /// The last key ended a word that is no Vietnamese.
    ended_english: bool,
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

    pub(crate) fn in_english(&self) -> bool {
        self.english
    }

    pub(crate) fn keys(&self) -> &str {
        &self.keys
    }

    fn lead(&self) -> &'static str {
        if self.space == Space::None { "" } else { " " }
    }

    pub(crate) fn preedit(&self) -> String {
        let text = if let Some(word) = &self.reopened {
            word.text.trim_start().to_owned()
        } else if self.keys.is_empty() {
            String::new()
        } else if self.english {
            self.keys.clone()
        } else {
            with_case_of(&shown(&self.keys.to_lowercase()), &self.keys)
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
    pub(crate) fn joined(&self) -> Option<(String, String)> {
        let (mut keys, mut text) = (String::new(), String::new());
        for word in self.run() {
            keys.push_str(&word.typed);
            text.push_str(&word.text);
        }
        if !self.keys.is_empty() || !keys.is_empty() {
            keys.push_str(&self.keys);
            text.push_str(&self.preedit());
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
        self.kept_english = None;
        self.space_in_field = false;
        self.ended_english = false;
        let before = self.before;
        let last = (Some(self.keys.as_str()).filter(|keys| !keys.is_empty()))
            .or_else(|| self.run().last().map(|word| word.typed.as_str()));
        let last_in_capitals = last.is_some_and(in_capitals);
        let digits = std::mem::take(&mut self.digits);
        let had_keys = !self.keys.is_empty();
        // `100ml` and `200k` are no Vietnamese words.
        self.english |= digits > 0 && c.is_some_and(|c| c.is_ascii_alphabetic()) && !shortcut;
        let step = self.key_after(key_val, c, shortcut, rules);
        self.before = match c {
            _ if shortcut => Before::default(),
            Some(' ') => Before {
                capitals: last_in_capitals,
                english: self.ended_english,
            },
            Some(c) if c.is_ascii_alphanumeric() => before,
            None if key_val == KEY_BACKSPACE && had_keys => before,
            _ => Before::default(),
        };
        // Those before a unit still count once it is erased.
        self.digits = match c {
            _ if shortcut => 0,
            _ if key_val == KEY_BACKSPACE => digits.saturating_sub(usize::from(!had_keys)),
            Some(c) if c.is_ascii_digit() => digits + usize::from(self.keys.is_empty()),
            Some(c) if c.is_ascii_alphabetic() && !self.keys.is_empty() => digits,
            _ => 0,
        };
        step
    }

    fn key_after(&mut self, key_val: u32, c: Option<char>, shortcut: bool, rules: Rules) -> Step {
        match (key_val, c) {
            _ if shortcut => self.leave(),
            (KEY_BACKSPACE, _) => self.backspace(),
            (KEY_RETURN | KEY_KP_ENTER | KEY_TAB, _) => self.end(None, rules),
            (_, Some(c)) if c.is_ascii_alphabetic() => self.letter(c, rules.spelling),
            (_, Some(c)) if c.is_ascii_digit() && self.takes_digit() => {
                self.keys.push(c);
                Step::commit(String::new())
            }
            (_, Some(PHRASE_KEY)) => (self.phrase(rules.spelling.level))
                .unwrap_or_else(|| self.end(Some(PHRASE_KEY), rules)),
            (_, Some(c)) => self.end(Some(c), rules),
            _ => self.leave(),
        }
    }

    pub(crate) fn composes_with(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || c.is_ascii_digit() && self.takes_digit()
    }

    fn takes_digit(&self) -> bool {
        self.english
            || self.reopened.is_none() && (!self.keys.is_empty() || self.space == Space::Shown)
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

    /// Takes the last key back, or the Space before the next word. The word before it then opens
    /// again with `reopen`, for a front end that can replace it.
    fn backspace(&mut self) -> Step {
        let used = !self.keys.is_empty() || self.space != Space::None;
        if let Some(word) = self.reopened.take() {
            // The key that ended the word goes: its tone key, or the Space of a shortcut.
            if word.toned
                || shown(&self.keys.to_lowercase()) == word.text.trim_start().to_lowercase()
            {
                self.keys.pop();
            }
        } else if self.keys.pop().is_some() {
            self.english &= !self.keys.is_empty();
        } else if self.space != Space::None {
            self.space = Space::None;
        } else {
            // A field that cannot open an English word again still edits it letter by letter.
            let mut last = self.ended.pop().filter(|word| word.english);
            self.ended.clear();
            if let Some(word) = &mut last {
                word.keys.pop();
                word.text.pop();
            }
            self.ended.extend(last.filter(|word| !word.keys.is_empty()));
        }
        Step {
            used,
            ..Step::default()
        }
    }

    /// The text `reopen` takes now, a whole phrase where one was typed.
    pub(crate) fn last_ended(&self) -> Option<&str> {
        let last = self.ended.last()?;
        (self.space == Space::None && self.keys.is_empty()).then(|| last.text.trim_start())
    }

    /// Makes the last word ended the open one again, once Backspace took the Space after it.
    pub(crate) fn reopen(&mut self, text: &str) -> bool {
        let last = (self.last_ended() == Some(text))
            .then(|| self.ended.pop())
            .flatten();
        let digits = self.digits;
        self.clear();
        let Some(last) = last else {
            self.digits = digits;
            return false;
        };
        self.keys = last.keys.clone();
        self.english = last.english;
        self.reopened = (!last.english).then_some(last);
        true
    }

    fn letter(&mut self, c: char, spelling: Spelling) -> Step {
        // With its Space taken back, an English word goes on.
        if self.keys.is_empty()
            && self.space == Space::None
            && self.ended.last().is_some_and(|word| word.english)
        {
            self.ended.clear();
            self.english = true;
        }
        if self.english {
            self.keys.push(c);
            return Step::commit(String::new());
        }
        let toned = self.reopened.as_ref().is_some_and(|word| word.toned);
        let base = self.keys[..self.keys.len() - usize::from(toned)].to_owned();
        let tone = c.to_ascii_lowercase();
        if !base.is_empty()
            && TONE_KEYS.contains(tone)
            && let Some(word) = word(&base.to_lowercase(), Some(tone), spelling)
        {
            let keys = format!("{base}{c}");
            return self.end_with_key(keys.clone(), keys, true, &word);
        }
        if let Some((word, keys, toned)) = self.combined(c, spelling) {
            return self.end_with_key(format!("{}{c}", self.keys), keys, toned, &word);
        }
        if self.reopened.is_some() {
            let word = self.preedit();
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

    /// The word, its full code and whether that has a tone key, when `c` types the final and what
    /// ends the word at once.
    fn combined(&self, c: char, spelling: Spelling) -> Option<(String, String, bool)> {
        if spelling.level < BianLevel::CombinedKeys
            || self.keys.len() != 2
            || self.reopened.is_some()
        {
            return None;
        }
        let (last, tone) = combined(c)?;
        let keys = format!("{}{last}", self.keys);
        let word = word(&keys.to_lowercase(), tone, spelling)?;
        let mut added = String::from(last);
        added.extend(tone);
        // The full code keeps the case the word opens again in.
        if self.keys.chars().chain([c]).all(char::is_uppercase) {
            added = added.to_uppercase();
        }
        Some((word, format!("{}{added}", self.keys), tone.is_some()))
    }

    /// Ends the open word with the last of `typed`, which also shows the Space after it.
    fn end_with_key(&mut self, typed: String, keys: String, toned: bool, word: &str) -> Step {
        let text = format!("{}{}", self.lead(), with_case_of(word, &typed));
        self.keep_ended(Ended {
            typed,
            keys,
            toned,
            text: text.clone(),
            english: false,
        });
        self.space = Space::Shown;
        Step::commit(text)
    }

    fn keep_ended(&mut self, word: Ended) {
        if self.space != Space::Shown {
            self.ended.clear();
        }
        self.ended.push(word);
        self.keys.clear();
        self.reopened = None;
        self.english = false;
    }

    /// What the open keys end as when no tone key ends them.
    fn ending(&self, rules: Rules) -> Option<Ending> {
        let lower = self.keys.to_lowercase();
        if let Some(word) = &self.reopened {
            return Some(Ending {
                word: word.text.trim_start().to_owned(),
                keys: word.keys.clone(),
                toned: word.toned,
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
    fn english(&self, rules: Rules) -> Option<(usize, String)> {
        if self.reopened.is_some() {
            return None;
        }
        if self.english {
            return Some((0, self.keys.clone()));
        }
        let run = self.run();
        (0..=run.len()).find_map(|first| {
            let words = run[first..].iter().map(|word| word.typed.as_str());
            let keys: String = words.clone().chain([self.keys.as_str()]).collect();
            let before = match first.checked_sub(1) {
                Some(last) => Before {
                    capitals: in_capitals(&run[last].typed),
                    english: false,
                },
                None => self.before,
            };
            let kept = words.take(1).any(has_inner_capital)
                || has_inner_capital(&self.keys) && first == run.len()
                || rules.is_english(&keys, before);
            kept.then_some((first, keys))
        })
    }

    fn end(&mut self, c: Option<char>, rules: Rules) -> Step {
        if self.keys.is_empty() && self.space != Space::Shown {
            return self.end_space(c, rules.spelling.level);
        }
        let ending = self.ending(rules);
        if let Some((first, keys)) = self.english(rules) {
            return self.end_english(c, first, &keys, ending);
        }
        if c == Some(' ') && (self.keys.is_empty() || ending.is_some()) {
            return self.end_with_space(ending);
        }
        let ended_english = ending.is_none() && self.keys.len() > 1;
        let last = if self.keys.is_empty() {
            self.lead_before(c).to_owned()
        } else {
            let typed = ending.map_or_else(
                || self.keys.clone(),
                |ending| with_case_of(&ending.word, &self.keys),
            );
            format!("{}{typed}", self.lead())
        };
        let after: String = c.into_iter().collect();
        self.clear();
        self.ended_english = ended_english;
        Step {
            used: c.is_some(),
            commit: last + &after,
            change: None,
        }
    }

    /// The Space already shown, less where `c` takes its place: a Space typed is that one, and
    /// closing marks sit right after the word.
    fn lead_before(&self, c: Option<char>) -> &'static str {
        if c.is_some_and(|c| c == ' ' || CLOSING.contains(c)) {
            ""
        } else {
            self.lead()
        }
    }

    /// Keeps the words from `first` on as `keys`, the English word they spell.
    fn end_english(
        &mut self,
        c: Option<char>,
        first: usize,
        keys: &str,
        ending: Option<Ending>,
    ) -> Step {
        let run: String = (self.run()[first..].iter().map(|word| word.text.as_str())).collect();
        let (mut open, mut vietnamese) = (String::new(), String::new());
        let mut after: String = c.into_iter().collect();
        if self.keys.is_empty() {
            // Only the Vietnamese comes with a Space nobody pressed. Enter needs some text to change by.
            let space = self.lead_before(c);
            if c.is_some() {
                &mut vietnamese
            } else {
                &mut after
            }
            .push_str(space);
        } else {
            open = format!("{}{}", self.lead(), self.keys);
            vietnamese = match ending.filter(|_| !self.english) {
                Some(ending) => {
                    format!("{}{}", self.lead(), with_case_of(&ending.word, &self.keys))
                }
                None => open.clone(),
            };
        }
        let lead = if format!("{run}{open}").starts_with(' ') {
            " "
        } else {
            ""
        };
        let vietnamese = format!("{run}{vietnamese}{after}").trim_start().to_owned();
        let kept = format!("{keys}{after}");
        let mut shown = format!("{lead}{keys}");
        self.clear();
        self.ended_english = true;
        self.kept_english = (kept != vietnamese).then_some((kept, vietnamese));
        let commit = if c == Some(' ') {
            // The Space stays open for Backspace, which then opens the word at its keys.
            self.space = Space::Typed;
            self.ended.push(Ended {
                typed: keys.to_owned(),
                keys: keys.to_owned(),
                toned: false,
                text: shown.clone(),
                english: true,
            });
            self.space_in_field = open.is_empty();
            if open.is_empty() { after } else { open }
        } else {
            shown.push_str(&after);
            open + &after
        };
        Step {
            used: c.is_some(),
            change: (!run.is_empty()).then(|| (run + &commit, shown)),
            commit,
        }
    }

    /// What `key` kept as English last and the Vietnamese its keys type, both as the field would
    /// show them.
    pub(crate) fn kept_english(&self) -> Option<&(String, String)> {
        self.kept_english.as_ref()
    }

    /// The field kept the words the last change would have replaced.
    pub(crate) fn change_not_shown(&mut self) {
        self.kept_english = None;
        self.ended.clear();
        if std::mem::take(&mut self.space_in_field) {
            self.space = Space::None;
        }
    }

    /// Ends the Space typed last, or nothing.
    fn end_space(&mut self, c: Option<char>, level: BianLevel) -> Step {
        if c == Some(' ')
            && let Some(step) = self.second_space(level)
        {
            return step;
        }
        let open = self.space == Space::Typed;
        // `cargo test ./a` keeps the Space it has.
        let english = self.ended.last().is_some_and(|word| word.english);
        self.clear();
        if !open {
            return Step::default();
        }
        let after: String = c.into_iter().collect();
        let lead = if !english && matches!(c, Some(',' | '.')) {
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

    /// Puts a phrase in place of the words whose keys are its code, the longest one that ends here.
    fn phrase(&mut self, level: BianLevel) -> Option<Step> {
        let open = !self.keys.is_empty() || self.space == Space::Shown;
        if level < BianLevel::Phrases || !open || self.reopened.is_some() || self.english {
            return None;
        }
        let run = self.run();
        let (first, typed, phrase) = (0..=run.len()).find_map(|first| {
            let words = run[first..].iter().map(|word| word.typed.as_str());
            let typed: String = words.chain([self.keys.as_str()]).collect();
            let phrase = phrase(&typed)?;
            Some((first, typed, phrase))
        })?;
        let phrase = with_case_of(phrase, &typed);
        let shown: String = run[first..].iter().map(|word| word.text.as_str()).collect();
        let lead = if first < run.len() {
            if shown.starts_with(' ') { " " } else { "" }
        } else {
            self.lead()
        };
        let text = format!("{lead}{phrase}");
        self.ended.truncate(first);
        // Words already in the field change there, with the Space or keys after them.
        let step = if shown.is_empty() {
            Step::commit(text.clone())
        } else {
            let rest = self.preedit();
            Step {
                used: true,
                change: Some((shown + &rest, text.clone())),
                commit: rest,
            }
        };
        self.keep_ended(Ended {
            typed: format!("{typed}{PHRASE_KEY}"),
            keys: typed,
            toned: false,
            text,
            english: false,
        });
        self.space = Space::Shown;
        Some(step)
    }

    /// Changes the word of one key and Space to the one a second Space gives.
    fn second_space(&mut self, level: BianLevel) -> Option<Step> {
        if level < BianLevel::Shortcuts || self.space != Space::Typed {
            return None;
        }
        let last = self.ended.last_mut().filter(|word| !word.english)?;
        let mut typed = last.typed.chars();
        let (Some(onset), None) = (typed.next(), typed.next()) else {
            return None;
        };
        let word = with_case_of(second_space(onset)?, &last.typed);
        let lead = if last.text.starts_with(' ') { " " } else { "" };
        let old = std::mem::replace(&mut last.text, format!("{lead}{word}"));
        last.keys.clone_from(&last.typed);
        last.toned = false;
        // A third Space is one more Space.
        last.typed.push(' ');
        Some(Step {
            used: true,
            commit: " ".to_owned(),
            change: Some((old + " ", last.text.clone())),
        })
    }

    /// A shorter way to type the word just ended, while the Space after it is open.
    pub(crate) fn shorter_way(&self, level: BianLevel) -> Option<ShorterWay> {
        let last = self.ended.last()?;
        let open = self.space == Space::None || !self.keys.is_empty();
        if open || last.english || last.typed != last.keys {
            return None;
        }
        let word = last.text.trim_start();
        let lower = last.keys.to_lowercase();
        let (code, tone) = lower.split_at(lower.len() - usize::from(last.toned));
        let keys = shorter(&word.to_lowercase(), code, tone.chars().next(), level)?;
        // One capital gives only a capital first letter.
        let all_capitals = word.chars().nth(1).is_some_and(char::is_uppercase);
        if all_capitals && keys.trim_end().len() == 1 {
            return None;
        }
        Some(ShorterWay {
            word: word.to_owned(),
            keys,
        })
    }

    /// Ends the open word, if any, and leaves the Space typed after it open.
    fn end_with_space(&mut self, ending: Option<Ending>) -> Step {
        let commit = ending.map_or_else(String::new, |ending| {
            let word = with_case_of(&ending.word, &self.keys);
            let text = format!("{}{word}", self.lead());
            self.keep_ended(Ended {
                typed: self.keys.clone(),
                keys: ending.keys,
                toned: ending.toned,
                text: text.clone(),
                english: false,
            });
            text
        });
        self.space = Space::Typed;
        Step::commit(commit)
    }
}
