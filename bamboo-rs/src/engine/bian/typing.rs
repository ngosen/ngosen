// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The word being typed with BiAn. A tone key ends a word and shows the Space after it, which stays
//! open until the next key: a letter goes after it and a comma takes its place.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::english_lists::EnglishLists;
use super::hints::goes_on;
use super::layout::BianLayout;
use super::shortcuts::{BianLevel, PHRASE_KEY, combined, phrase, second_space, shorter};
use super::{Spelling, abbreviation, code_of, shown, unlisted, with_case_of, word};
use crate::engine::letter_case::capitalize_first;
use crate::engine::{BambooEngine, KEY_BACKSPACE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};
use crate::syllable::is_syllable;
use crate::text::without_tones;

mod as_typed;
mod other_reading;
mod to_learn;

pub(super) const TONE_KEYS: &str = "sfrxj";

const CLOSING: &str = ",.;:!?)]}/…";

/// A letter on its own right next to these is a letter, as in `C++`, `R&D` and `km/h`.
const JOINING: &str = "+#&=_@\\*^-/";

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

/// How many words Backspace can go back to.
const WORDS_REMEMBERED: usize = 32;

/// How many words tell the next one.
const CONTEXT_WORDS: usize = 2;

/// With more keys, one more ends the word.
const KEYS_WORTH_A_TAP: usize = 2;

/// Shorter words of the shared list are mostly abbreviations, which the lists here tell apart.
const SHARED_WORD_LETTERS: usize = 4;

/// Shorter words wait for the key that ends them.
const EARLY_WORD_LETTERS: usize = 5;

/// Fewer turn up inside Vietnamese typed without a Space, and more are no word.
const LETTERS_REMEMBERED: std::ops::RangeInclusive<usize> = 3..=24;

/// The tone key people mean by a code that is no word without one.
static MISSING_TONES: LazyLock<HashMap<&str, char>> = LazyLock::new(|| {
    let codes = include_str!("missing-tones.txt").lines();
    codes
        .filter_map(|code| Some((&code[..code.len() - 1], code.chars().last()?)))
        .collect()
});

/// Words with a tone that people type often.
static EVERYDAY: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("everyday.txt").lines().collect());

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
    /// No Vietnamese word, but not known as English either.
    foreign: bool,
    /// What the field has between it and the next word, less a Space in the text of that one.
    after: String,
    /// No Space or mark typed parts it from what follows.
    joined: bool,
    /// Backspace took letters off its end.
    cut: bool,
    /// Read from the field, which may be late to tell of a new place: no change may take it out.
    given: bool,
    /// Letters came right after it, without a Space typed.
    went_on: bool,
    /// Handed over to be learned, or not to be.
    learned: bool,
    /// The user had it as typed again, which is still to be remembered.
    given_back: bool,
}

impl Ended {
    fn is_everyday(&self) -> bool {
        !self.english && EVERYDAY.contains(self.text.trim().to_lowercase().as_str())
    }

    fn new(typed: String, keys: String, toned: bool, text: String) -> Self {
        Self {
            typed,
            keys,
            toned,
            text,
            english: false,
            foreign: false,
            after: String::new(),
            joined: true,
            cut: false,
            given: false,
            went_on: false,
            learned: false,
            given_back: false,
        }
    }

    /// Text that is no word of the run, such as a number.
    fn mark(after: String) -> Self {
        Self {
            after,
            joined: false,
            ..Self::new(String::new(), String::new(), false, String::new())
        }
    }

    /// Whether `text` is the word up to its vowels, with the consonants after them gone.
    fn loses_only_its_final(&self, text: &str, layout: BianLayout) -> bool {
        let is_consonant = |c: char| c.is_ascii_alphabetic() && !"aeiouy".contains(c);
        let code = &self.keys[..self.keys.len() - usize::from(self.toned)];
        shown(&code.to_lowercase(), layout)
            .strip_prefix(text)
            .is_some_and(|rest| !rest.is_empty() && rest.chars().all(is_consonant))
            && !text.ends_with(is_consonant)
    }

    /// The keys that show its text, None where no key ends there.
    fn open_keys(&self, layout: BianLayout) -> Option<&str> {
        if self.keys.is_empty() || self.text.is_empty() {
            return None;
        }
        if !self.cut || self.english || self.foreign {
            return Some(&self.keys);
        }
        let text = self.text.trim_start().to_lowercase();
        let text = without_tones(&text).0;
        (1..=self.keys.len())
            .rev()
            .map(|end| &self.keys[..end])
            .find(|keys| {
                let shown = shown(&keys.to_lowercase(), layout);
                // Without its final `viê` would be shown as `via`.
                shown == text || keys.len() == 2 && self.loses_only_its_final(&text, layout)
            })
    }
}

/// The words typed, as the field shows them.
fn text_of(words: &[Ended]) -> String {
    words
        .iter()
        .filter(|word| !word.given)
        .flat_map(|word| [word.text.as_str(), word.after.as_str()])
        .collect()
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
    /// Off to see what the keys give in Vietnamese alone.
    pub(crate) reads_english: bool,
    /// Holds the lists every method shares and the words the user added.
    pub(crate) engine: &'a BambooEngine,
}

impl Rules<'_> {
    fn english_lists(&self) -> &'static EnglishLists {
        EnglishLists::of(self.spelling.layout)
    }

    /// Whether a list or the user has `keys`, whatever else makes them English.
    fn lists(&self, keys: &str) -> bool {
        let keys = keys.to_lowercase();
        (self.english_lists().english).contains_key(keys.as_str())
            || self.engine.english_words.contains(&keys)
            || self.engine.keep_guard.contains(&keys)
            || self.engine.bian_keeps_own_word(&keys)
            || self.remembers(&keys)
    }

    /// Whether the user gave the word of `keys`, in lower case, back as typed.
    fn remembers(&self, keys: &str) -> bool {
        self.engine.bian_gave_back(keys) && !self.types_one_word(keys)
    }

    /// Whether `keys` are worth remembering as typed: those of one Vietnamese word would lose it.
    pub(crate) fn can_remember(&self, keys: &str) -> bool {
        LETTERS_REMEMBERED.contains(&keys.len())
            && keys.bytes().all(|b| b.is_ascii_lowercase())
            && !self.is_english(keys, Before::default())
            && !self.types_one_word(keys)
    }

    fn types_one_word(&self, keys: &str) -> bool {
        let Some((start, last)) = keys.char_indices().last().map(|(at, c)| (&keys[..at], c)) else {
            return false;
        };
        let open = |keys: &str| Typing {
            keys: keys.to_owned(),
            layout: self.spelling.layout,
            ..Typing::default()
        };
        open(keys).ending(*self).is_some()
            || TONE_KEYS.contains(last) && word(start, Some(last), self.spelling).is_some()
            || open(start).combined(last, self.spelling).is_some()
    }

    /// Whether `keys` are an English word, be it one the Vietnamese they type mostly wins over.
    fn may_be_english(&self, keys: &str) -> bool {
        let lists = self.english_lists();
        let lower = keys.to_lowercase();
        self.lists(&lower)
            || lists.vietnamese_first.contains_key(lower.as_str())
            || lists.first_capital.contains_key(lower.as_str())
            || lists.after_english.contains_key(keys)
    }

    /// Whether `keys` are so seldom English that offering the word would be in the way.
    fn is_rarely_english(&self, keys: &str) -> bool {
        (self.english_lists().rarely_english)
            .get(keys.to_lowercase().as_str())
            .is_some_and(|at| at.contains(self.level()))
    }

    fn level(&self) -> char {
        match self.spelling.level {
            BianLevel::Full => '1',
            BianLevel::Shortcuts => '2',
            BianLevel::CombinedKeys | BianLevel::Phrases => '3',
        }
    }

    /// Whether more letters can make `keys` a longer English word, or they are one.
    fn starts_english(&self, keys: &str) -> bool {
        let lower = keys.to_lowercase();
        self.engine.english_words.starts_word(&lower)
            || self.engine.keep_guard.starts_word(&lower)
            || self.lists(&lower)
    }

    fn is_english(&self, keys: &str, before: Before) -> bool {
        let typed = keys;
        let lists = self.english_lists();
        let keys = typed.to_lowercase();
        let level = self.level();
        if self.engine.bian_keeps_own_word(&keys) || self.remembers(&keys) {
            return true;
        }
        if in_capitals(typed) {
            if let Some((alone, after)) = lists.capitals.get(typed) {
                return if before.capitals { after } else { alone }.contains(level);
            }
            if before.capitals && keys.len() < SHARED_WORD_LETTERS {
                return false;
            }
        }
        if before.english
            && (lists.after_english)
                .get(typed)
                .is_some_and(|at| at.contains(level))
        {
            return true;
        }
        if typed.starts_with(|c: char| c.is_ascii_uppercase())
            && let Some(levels) = lists.first_capital.get(keys.as_str())
        {
            return levels.contains(level);
        }
        let from = |words: &HashMap<&str, BianLevel>| {
            (words.get(keys.as_str())).is_some_and(|from| *from <= self.spelling.level)
        };
        !from(&lists.vietnamese_first)
            && (from(&lists.english)
                || keys.len() >= SHARED_WORD_LETTERS
                    && (self.engine.english_words.contains(&keys)
                        || self.engine.keep_guard.contains(&keys)))
    }
}

/// An English word shown before the key that ends it.
#[derive(Clone)]
struct Early {
    /// What the same keys give without it, to go back to when they turn out to be Vietnamese.
    vietnamese: Typing,
    /// Where in the run of `vietnamese` the word starts.
    first: usize,
}

#[derive(Clone, Default)]
pub(crate) struct Typing {
    keys: String,
    /// The word `keys` ended as, open again after the Space behind it went.
    reopened: Option<Ended>,
    /// The words before the open one, the last ones only.
    ended: Vec<Ended>,
    space: Space,
    /// `keys` stay as typed: those of an English word opened again, or of the unit after a number.
    english: bool,
    /// What the last key kept as English and the Vietnamese it stands for, as the field would show
    /// them, with the Space or mark typed after.
    kept_english: Option<(String, String)>,
    /// Until the next key.
    other: Option<Box<other_reading::Other>>,
    /// The next word, or the open one, stays as typed until it ends.
    as_typed: bool,
    /// The open word was given back as typed by a tap.
    given_back: bool,
    /// The keys of a word kept as typed that the user just changed to Vietnamese.
    went_back: Option<String>,
    /// What a tap did since the last key.
    tapped: Option<as_typed::Tap>,
    /// The Space shown before the last key is in the field, and only the change takes it out.
    space_in_field: bool,
    /// The word is the last of `ended`, all of it in the field.
    early: Option<Box<Early>>,
    /// The next word is typed in Telex.
    pub(crate) telex: bool,
    /// The words last forgotten, until they are learned, and whether nothing can change them.
    parted: Option<(Vec<Ended>, bool)>,
    /// The keys of the words given back in them, until they are remembered.
    parted_given_back: Vec<String>,
    pub(crate) layout: BianLayout,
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
        if !self.ended.is_empty() {
            self.part_with_words(false);
        }
        *self = Self {
            parted: self.parted.take(),
            parted_given_back: std::mem::take(&mut self.parted_given_back),
            layout: self.layout,
            ..Self::default()
        };
    }

    pub(crate) fn in_english(&self) -> bool {
        self.english || self.as_typed || self.early.is_some()
    }

    pub(crate) fn keys(&self) -> &str {
        &self.keys
    }

    /// The word open again, unless it is no Vietnamese one.
    pub(crate) fn word_again(&self) -> Option<&str> {
        let word = self.reopened.as_ref().filter(|word| !word.foreign)?;
        Some(word.text.trim_start())
    }

    /// The open keys, less the tone key that ended a word open again.
    pub(crate) fn keys_to_go_on(&self) -> &str {
        let toned = self.reopened.as_ref().is_some_and(|word| word.toned);
        &self.keys[..self.keys.len() - usize::from(toned)]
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
            with_case_of(&shown(&self.keys.to_lowercase(), self.layout), &self.keys)
        };
        format!("{}{text}", self.lead())
    }

    /// The words the open one runs together with.
    fn run(&self) -> &[Ended] {
        if self.space == Space::Typed {
            return &[];
        }
        let runs_on = |word: &&Ended| {
            word.joined && (!word.cut || word.english || word.foreign || word.given)
        };
        let run = self.ended.iter().rev().take_while(runs_on).count();
        &self.ended[self.ended.len() - run..]
    }

    /// How many words come before the run.
    fn before_run(&self) -> usize {
        self.ended.len() - self.run().len()
    }

    /// The word before the run, when only Spaces part them.
    fn before(&self) -> Before {
        let last = self.ended[..self.before_run()].last();
        let Some(last) = last.filter(|word| !word.typed.is_empty()) else {
            return Before::default();
        };
        let space = self.space == Space::Typed || !last.after.is_empty();
        if !space || !last.after.chars().all(|c| c == ' ') {
            return Before::default();
        }
        Before {
            capitals: in_capitals(&last.typed),
            english: (last.english || last.foreign) && !self.is_unit(self.before_run() - 1),
        }
    }

    /// The open keys belong to an English word already in the field.
    fn english_goes_on(&self) -> bool {
        let last = self.run().last();
        self.space == Space::None && last.is_some_and(|word| word.english && word.after.is_empty())
    }

    /// Whether the word at `index` comes right after a number, as `ml` in `100ml`.
    fn is_unit(&self, index: usize) -> bool {
        let before = index.checked_sub(1).map(|at| &self.ended[at]);
        before.is_some_and(|word| word.after.ends_with(|c: char| c.is_ascii_digit()))
    }

    /// `100ml` and `200k` are no Vietnamese words.
    fn after_digit(&self) -> bool {
        self.space == Space::None
            && (self.ended.last())
                .is_some_and(|word| word.after.ends_with(|c: char| c.is_ascii_digit()))
    }

    /// Ends the run with `after` behind it in the field.
    fn settle(&mut self, after: &str) {
        self.space = Space::None;
        self.keys.clear();
        self.reopened = None;
        self.english = false;
        match self.ended.last_mut() {
            Some(last) => {
                last.after.push_str(after);
                last.joined &= after.is_empty();
            }
            None if !after.is_empty() => self.ended.push(Ended::mark(after.to_owned())),
            None => {}
        }
    }

    /// The end of what the keys left in the field, less the open word; empty when none is known.
    pub(crate) fn tail(&self) -> String {
        (self.ended.last()).map_or_else(String::new, |word| format!("{}{}", word.text, word.after))
    }

    /// Takes the field's word for what stands before the cursor, where no key told.
    pub(crate) fn note_text_before(&mut self, text: &str, rules: Rules) {
        if !self.ended.is_empty() || !self.keys.is_empty() || self.space != Space::None {
            return;
        }
        let line = text.rsplit('\n').next().unwrap_or_default();
        let end = line.trim_end_matches(|c: char| !c.is_alphabetic()).len();
        let start = line[..end]
            .rfind(|c: char| !c.is_alphanumeric())
            .map_or(0, |at| {
                at + line[at..].chars().next().map_or(0, char::len_utf8)
            });
        let (word, after) = (&line[start..end], &line[end..]);
        if word.is_empty() || !word.is_ascii() {
            self.settle(after);
            return;
        }
        self.ended.push(Ended {
            foreign: !is_syllable(&word.to_lowercase())
                || rules.is_english(word, Before::default()),
            after: after.to_owned(),
            joined: after.is_empty(),
            given: true,
            // The keys that typed it are unknown.
            ..Ended::new(word.to_owned(), String::new(), false, word.to_owned())
        });
    }

    /// The keys and the text of the words at the end of the run that may be one word kept as typed,
    /// the open one included; the likeliest first.
    pub(crate) fn last_words(&self, rules: Rules) -> Vec<(String, String)> {
        if self.keys.is_empty() && self.space != Space::Shown {
            return Vec::new();
        }
        let run = self.typed_run();
        let codes = self.codes();
        let words = self.likely_starts(rules).into_iter().map(|first| {
            let text = text_of(&run[first.min(run.len())..]) + &self.preedit();
            let lead = if text.starts_with(' ') { " " } else { "" };
            (format!("{lead}{}", codes[first..].concat()), text)
        });
        words.collect()
    }

    /// The words of the run whose keys are known.
    fn typed_run(&self) -> &[Ended] {
        let run = self.run();
        &run[run.iter().filter(|word| word.given).count()..]
    }

    /// The keys of `typed_run` and the open ones, word by word.
    fn codes(&self) -> Vec<&str> {
        let ended = self.typed_run().iter().map(|word| word.typed.as_str());
        let open = Some(self.keys.as_str()).filter(|keys| !keys.is_empty());
        ended.chain(open).collect()
    }

    /// Where in `codes` a name or a listed English word starts, the likelier first.
    fn known_starts(&self, rules: Rules) -> impl Iterator<Item = usize> {
        let codes = self.codes();
        let from = |first: usize| codes[first..].concat();
        // A capital after small letters starts a name.
        let name = (1..codes.len()).find(|&first| {
            let small = |keys: &str| !keys.chars().skip(1).any(|c| c.is_ascii_uppercase());
            small(codes[first - 1])
                && codes[first].starts_with(|c: char| c.is_ascii_uppercase())
                && small(&from(first))
        });
        let listed = (0..codes.len()).find(|&first| {
            let keys = from(first);
            keys.len() >= SHARED_WORD_LETTERS && rules.may_be_english(&keys)
        });
        name.into_iter().chain(listed)
    }

    /// Where in `codes` a word kept as typed may start, the likeliest first.
    fn likely_starts(&self, rules: Rules) -> Vec<usize> {
        let likely = unlisted::likely_starts(&self.codes(), self.layout);
        let mut starts: Vec<usize> = Vec::new();
        for first in self.known_starts(rules).chain(likely) {
            if !starts.contains(&first) {
                starts.push(first);
            }
        }
        starts
    }

    /// Letters typed next go on with `keys`, a word the field now shows as typed.
    pub(crate) fn go_on_as_typed(&mut self, keys: &str) {
        self.clear();
        self.ended.push(Ended {
            english: true,
            given: true,
            learned: true,
            given_back: true,
            ..Ended::new(keys.to_owned(), String::new(), false, keys.to_owned())
        });
    }

    /// The word given back as typed while letters typed next still belong to it.
    pub(crate) fn given_back_open(&self) -> Option<String> {
        // Words read from the field are not known to be English.
        let word = (self.run().last())
            .filter(|word| word.given && word.english && word.after.is_empty())?;
        (self.space == Space::None).then(|| format!("{}{}", word.text, self.keys))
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
        self.other = None;
        self.tapped = None;
        let went_back = self.went_back.take();
        let before = self.clone();
        let step = self.key_after(key_val, c, shortcut, rules);
        self.went_back = went_back;
        if let Some(c) = c.filter(|_| !shortcut) {
            self.find_other(&before, key_val, c, rules);
        }
        self.forget_old_words();
        step
    }

    /// Only after a whole key, as `Early` counts words from the start.
    fn forget_old_words(&mut self) {
        let old = self.ended.len().saturating_sub(WORDS_REMEMBERED);
        self.ended.drain(..old);
    }

    fn key_after(&mut self, key_val: u32, c: Option<char>, shortcut: bool, rules: Rules) -> Step {
        if let Some(early) = self.early.take()
            && let Some(c) = c
            && !shortcut
        {
            return self.key_after_early(*early, key_val, c, rules);
        }
        match (key_val, c) {
            _ if shortcut => self.leave(),
            (KEY_BACKSPACE, _) => {
                // A letter is several characters in other charsets, so what is left is unknown.
                if rules.engine.output_charset != "Unicode"
                    && self.last_ended().is_some_and(|text| !text.is_ascii())
                {
                    self.ended.clear();
                }
                self.backspace()
            }
            (KEY_RETURN | KEY_KP_ENTER | KEY_TAB, _) => self.end(None, rules),
            (_, Some(c)) if c.is_ascii_alphabetic() => {
                let step = self.letter(c, rules);
                self.show_english_early(step, rules)
            }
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
            || self.as_typed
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
                || word.foreign
                || word.cut
                || shown(&self.keys.to_lowercase(), self.layout) == word.text.to_lowercase()
            {
                self.keys.pop();
            }
        } else if self.keys.pop().is_some() {
            self.english &= !self.keys.is_empty();
            self.given_back &= !self.keys.is_empty();
        } else if self.space != Space::None {
            self.space = Space::None;
            // A picked English word goes on once the Space it came with is gone.
            if let Some(last) = self.ended.last_mut() {
                last.joined |= last.english && last.after.is_empty();
            }
        } else {
            self.erase_ended();
        }
        Step {
            used,
            ..Step::default()
        }
    }

    /// The field lost its last character, which no open key stands for.
    fn erase_ended(&mut self) {
        let Some(last) = self.ended.last_mut() else {
            return;
        };
        if last.after.pop().is_some() {
            last.joined |= last.after.is_empty();
        } else {
            last.text.pop();
            last.cut = true;
            if last.english || last.foreign || last.given {
                last.typed.pop();
                last.keys.pop();
            }
        }
        // The Space in its text stays behind.
        let space = last.text == " ";
        if space {
            last.text.clear();
        }
        if last.text.is_empty() && last.after.is_empty() {
            self.ended.pop();
            if space && let Some(before) = self.ended.last_mut() {
                before.after.push(' ');
            }
        }
    }

    /// The text `reopen` takes now, a whole phrase where one was typed.
    pub(crate) fn last_ended(&self) -> Option<&str> {
        let last = self.ended.last()?;
        let at_its_end = self.space == Space::None && self.keys.is_empty() && last.after.is_empty();
        (at_its_end && last.open_keys(self.layout).is_some()).then_some(last.text.as_str())
    }

    /// As `last_ended` where the word must open for more letters: Backspace took letters off it, or
    /// only the Space after a Vietnamese one, which may have ended too early.
    pub(crate) fn cut_word(&self) -> Option<&str> {
        let opens = |word: &Ended| word.cut || !word.english && !word.foreign;
        self.last_ended()
            .filter(|_| self.ended.last().is_some_and(opens))
    }

    /// Makes the last word ended the open one again, once Backspace took the Space after it.
    pub(crate) fn reopen(&mut self, text: &str) -> bool {
        if self.last_ended() != Some(text) {
            if !text.is_empty() {
                self.clear();
            }
            return false;
        }
        let Some(mut last) = self.ended.pop() else {
            return false;
        };
        if last.text.starts_with(' ') {
            last.text.remove(0);
            self.space = Space::Shown;
        }
        self.keys = last.open_keys(self.layout).unwrap_or_default().to_owned();
        self.english = last.english;
        self.given_back = last.given_back;
        self.as_typed &= last.english;
        // Letters taken off leave a word its keys spell again.
        self.reopened = (!last.english && !last.cut).then_some(last);
        true
    }

    fn letter(&mut self, c: char, rules: Rules) -> Step {
        if self.as_typed {
            return self.letter_as_typed(c);
        }
        let spelling = rules.spelling;
        // One letter is too little to tell what the word becomes.
        if self.english && !self.english_goes_on() && self.keys.len() == 1 {
            self.english = self.after_digit();
        }
        if self.keys.is_empty() && self.space == Space::None {
            self.english |= self.after_digit();
            // With the Space taken back, the last word goes on.
            if let Some(last) = self.ended.last()
                && last.after.is_empty()
                && last.joined
            {
                self.english |= last.english;
            }
        }
        if self.english {
            self.keys.push(c);
            return Step::commit(String::new());
        }
        let base = self.keys_to_go_on().to_owned();
        let tone = c.to_ascii_lowercase();
        if !base.is_empty()
            && TONE_KEYS.contains(tone)
            && let Some(word) = word(&base.to_lowercase(), Some(tone), spelling)
        {
            let keys = format!("{base}{c}");
            return self.end_with_key(keys.clone(), keys, true, &word);
        }
        // The key that ended the word came too early, unless it is the start of an English one.
        let in_english = (self.reopened.as_ref()).is_some_and(|word| {
            word.went_on && rules.starts_english(&format!("{}{c}", word.typed))
        });
        if self.word_again().is_some()
            && !in_english
            && goes_on(&base.to_lowercase(), tone, spelling)
        {
            self.keys = base;
            self.reopened = None;
        }
        if let Some((word, keys, toned)) = self.combined(c, spelling) {
            return self.end_with_key(format!("{}{c}", self.keys), keys, toned, &word);
        }
        if let Some(mut word) = self.reopened.take() {
            word.went_on = true;
            let text = word.text.clone();
            self.ended.push(word);
            self.keys = c.to_string();
            return Step::commit(text);
        }
        // The Space typed is settled once a word starts after it.
        let settled = self.space == Space::Typed;
        if settled {
            self.settle(" ");
        } else if self.keys.is_empty()
            && let Some(last) = self.ended.last_mut()
        {
            last.went_on = true;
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
        self.keep_ended(Ended::new(typed, keys, toned, text.clone()));
        self.space = Space::Shown;
        Step::commit(text)
    }

    /// Where the box can offer words: the last words before, as shown, and the keys of the open one;
    /// None where a word from a list has no place.
    pub(crate) fn place(&self) -> Option<(Vec<&str>, &str)> {
        self.open_word()
            .filter(|(_, keys)| keys.len() <= KEYS_WORTH_A_TAP)
    }

    /// The last words before and the open keys, while those keys can only be Vietnamese.
    pub(crate) fn open_word(&self) -> Option<(Vec<&str>, &str)> {
        let typed = self.keys.bytes().all(|b| b.is_ascii_alphabetic());
        let own = self.telex || self.in_english();
        let foreign = self.reopened.is_some() && self.word_again().is_none();
        // Letters right after a word belong to it.
        let inside = self.space == Space::None
            && (self.ended.last()).is_some_and(|word| word.after.is_empty() || self.after_digit());
        if own || foreign || inside || !typed {
            return None;
        }
        let goes_on = |word: &&Ended| word.after.chars().all(|c| c == ' ') && !word.text.is_empty();
        let mut words: Vec<&str> = (self.ended.iter().rev())
            .take_while(goes_on)
            .flat_map(|word| word.text.split_whitespace().rev())
            .take(CONTEXT_WORDS)
            .collect();
        words.reverse();
        let next = self.space != Space::None && !words.is_empty();
        (next || !self.keys.is_empty()).then_some((words, self.keys_to_go_on()))
    }

    /// Puts `word`, picked from a list, in place of the open keys and shows the Space after it.
    pub(crate) fn pick(&mut self, word: &str, spelling: Spelling) -> Step {
        self.kept_english = None;
        self.other = None;
        self.tapped = None;
        self.space_in_field = false;
        let lower = word.to_lowercase();
        let (mut keys, toned) = code_of(&lower, spelling).unwrap_or_default();
        if word.chars().count() > 1 && word.to_uppercase() == word {
            keys = keys.to_uppercase();
        } else if word.starts_with(char::is_uppercase) {
            keys = capitalize_first(&keys);
        }
        let text = format!("{}{word}", self.lead());
        self.keep_ended(Ended {
            // The next letters are no part of an English word begun here: nobody typed this one.
            joined: false,
            ..Ended::new(String::new(), keys, toned, text.clone())
        });
        self.space = Space::Shown;
        self.forget_old_words();
        Step::commit(text)
    }

    /// The open keys, where a longer English word may take their place: they are to stay as typed,
    /// or are too many to go on as a Vietnamese word from the box.
    pub(crate) fn english_place(&self) -> Option<&str> {
        let kept = self.english || self.as_typed;
        let whole = self.reopened.is_none() && self.early.is_none() && !self.telex;
        let inside = self.space == Space::None
            && (self.ended.last()).is_some_and(|word| word.after.is_empty() || self.after_digit());
        let letters = self.keys.bytes().all(|b| b.is_ascii_alphabetic());
        let enough = !self.keys.is_empty() && (kept || self.keys.len() > KEYS_WORTH_A_TAP);
        (whole && !inside && letters && enough).then_some(self.keys.as_str())
    }

    /// Puts the English `word` in place of the open keys and shows the Space after it.
    pub(crate) fn pick_english(&mut self, word: &str) -> Step {
        self.kept_english = None;
        self.other = None;
        self.tapped = None;
        self.space_in_field = false;
        let text = format!("{}{word}", self.lead());
        self.keep_ended(Ended {
            english: true,
            joined: false,
            ..Ended::new(word.to_owned(), word.to_owned(), false, text.clone())
        });
        self.space = Space::Shown;
        self.forget_old_words();
        Step::commit(text)
    }

    fn keep_ended(&mut self, mut word: Ended) {
        word.given_back = std::mem::take(&mut self.given_back) && word.english;
        self.ended.push(word);
        self.keys.clear();
        self.reopened = None;
        self.english = false;
        self.as_typed = false;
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
        let tone = *MISSING_TONES.get(rules.spelling.layout.standard(&lower).as_str())?;
        let word = word(&lower, Some(tone), rules.spelling)?;
        Some(Ending {
            word,
            keys: format!("{}{tone}", self.keys),
            toned: true,
        })
    }

    /// Where in the run the longest English word ending with the open keys starts, and its keys.
    fn english(&self, rules: Rules) -> Option<(usize, String)> {
        if self.reopened.is_some() || !rules.reads_english {
            return None;
        }
        let goes_on = self.english_goes_on();
        // As in `letter`, unless nothing longer turns up.
        let one_letter = self.keys.len() == 1 && !goes_on && !self.as_typed && !self.after_digit();
        if self.english && !one_letter {
            let last = self.run().last().filter(|_| goes_on);
            let start = last.map_or("", |word| word.typed.as_str());
            let first = self.run().len() - usize::from(goes_on);
            return Some((first, format!("{start}{}", self.keys)));
        }
        let run = self.run();
        let found = (0..=run.len()).find_map(|first| {
            let words = run[first..].iter().map(|word| word.typed.as_str());
            let keys: String = words.clone().chain([self.keys.as_str()]).collect();
            let before = match first.checked_sub(1) {
                Some(last) => Before {
                    capitals: in_capitals(&run[last].typed),
                    english: false,
                },
                None => self.before(),
            };
            let kept = words.take(1).any(has_inner_capital)
                || has_inner_capital(&self.keys) && first == run.len()
                || rules.is_english(&keys, before);
            kept.then_some((first, keys))
        });
        found.or_else(|| self.english.then(|| (run.len(), self.keys.clone())))
    }

    /// As `english`, for a word in no list, where that joins some of the words before.
    fn unlisted_english(&self, rules: Rules) -> Option<(usize, String)> {
        if !rules.reads_english {
            return None;
        }
        let mut codes: Vec<&str> = self.run().iter().map(|word| word.typed.as_str()).collect();
        if !self.keys.is_empty() {
            codes.push(&self.keys);
        }
        let last_is_word = if self.keys.is_empty() {
            (self.run().last()).is_some_and(|word| !word.foreign && !word.english)
        } else {
            self.ending(rules).is_some()
        };
        let first = unlisted::start(&codes, last_is_word, rules.spelling)?;
        // A code that is no word stays as typed anyway.
        (first < self.run().len()).then(|| (first, codes[first..].concat()))
    }

    /// Shows an English word as soon as its last letter is typed.
    fn show_english_early(&mut self, step: Step, rules: Rules) -> Step {
        let opens = !self.keys.is_empty();
        let shows = rules.engine.bian_shows_early && opens == step.commit.is_empty();
        if !shows || self.english || self.reopened.is_some() {
            return step;
        }
        let run = self.run();
        let length = run.iter().map(|word| word.typed.len()).sum::<usize>() + self.keys.len();
        if length < EARLY_WORD_LETTERS {
            return step;
        }
        let Some((first, keys)) = self.english(rules) else {
            return step;
        };
        if self.run().get(first).is_some_and(|word| word.given) {
            return step;
        }
        let shown = self.text_from(first);
        let lead = if shown.starts_with(' ') { " " } else { "" };
        let text = format!("{lead}{keys}");
        if keys.len() < EARLY_WORD_LETTERS
            || text == shown
            || !rules.lists(&keys)
            || (rules.english_lists().not_early).contains(keys.to_lowercase().as_str())
        {
            return step;
        }
        let commit = if opens { self.preedit() } else { step.commit };
        let layout = self.layout;
        let vietnamese = std::mem::take(self);
        self.layout = layout;
        let before = vietnamese.before_run() + first;
        self.ended = vietnamese.ended[..before].to_vec();
        self.kept_english = Some((keys.clone(), shown.trim_start().to_owned()));
        self.ended.push(Ended {
            english: true,
            ..Ended::new(keys.clone(), keys, false, text.clone())
        });
        self.early = Some(Box::new(Early { vietnamese, first }));
        Step {
            used: true,
            commit,
            change: Some((shown, text)),
        }
    }

    /// The words of the run from `first` on as the field shows them, the open one included.
    fn text_from(&self, first: usize) -> String {
        let ended = text_of(&self.run()[first..]);
        if self.keys.is_empty() {
            ended
        } else {
            ended + &self.preedit()
        }
    }

    /// A key after a word shown early: it goes on, ends, or was Vietnamese after all.
    fn key_after_early(&mut self, early: Early, key_val: u32, c: char, rules: Rules) -> Step {
        let Early {
            mut vietnamese,
            first,
        } = early;
        let Some(mut word) = self.ended.pop() else {
            return Step::default();
        };
        if c.is_ascii_alphabetic() {
            word.keys.push(c);
            word.text.push(c);
            if rules.starts_english(&word.keys) {
                vietnamese.letter(c, rules);
                word.typed.clone_from(&word.keys);
                let shown = vietnamese.text_from(first).trim_start().to_owned();
                self.kept_english = Some((word.keys.clone(), shown));
                self.ended.push(word);
                self.early = Some(Box::new(Early { vietnamese, first }));
                return Step::commit(c.to_string());
            }
        } else if vietnamese.english(rules) == Some((first, word.keys.clone())) {
            let ending = vietnamese.ending(rules);
            vietnamese.end_english(Some(c), first, &word.keys, ending);
            vietnamese.space_in_field = false;
            *self = vietnamese;
            let commit = if c == ' ' {
                String::new()
            } else {
                c.to_string()
            };
            return Step::commit(commit);
        } else {
            word.text.push(c);
        }
        let shown = text_of(&vietnamese.run()[..first]) + &word.text;
        let mut text = text_of(vietnamese.run());
        let step = vietnamese.key_after(key_val, Some(c), false, rules);
        text.push_str(&step.commit);
        if !step.used {
            text.push(c);
        }
        if let Some((old, new)) = step.change
            && let Some(kept) = text.strip_suffix(&old)
        {
            text = format!("{kept}{new}");
        }
        *self = vietnamese;
        Step {
            used: true,
            commit: c.to_string(),
            change: Some((shown, text)),
        }
    }

    fn end(&mut self, c: Option<char>, rules: Rules) -> Step {
        if self.keys.is_empty() && self.space != Space::Shown {
            return self.end_space(c, rules.spelling.level);
        }
        let ending = self.ending(rules);
        if let Some((first, keys)) = self.english(rules) {
            return self.end_english(c, first, &keys, ending);
        }
        if let Some((first, keys)) = self.unlisted_english(rules) {
            let step = self.end_english(c, first, &keys, ending);
            // Not sure enough to go on as English once some of it is erased.
            if let Some(word) = self.ended.last_mut() {
                word.english = false;
                word.foreign = true;
            }
            return step;
        }
        if self.is_lone_letter(c) {
            let keys = self.keys.clone();
            return self.end_english(c, self.run().len(), &keys, ending);
        }
        if c == Some(' ') && (self.keys.is_empty() || ending.is_some()) {
            return self.end_with_space(ending);
        }
        let after: String = c.into_iter().collect();
        let mut commit = self.lead_before(c).to_owned();
        if self.keys.is_empty() {
            commit.push_str(&after);
            self.settle(&commit);
        } else {
            let foreign = ending.is_none();
            let (word, keys, toned) = ending.map_or_else(
                || {
                    let word = abbreviation(&self.keys.to_lowercase());
                    let word = word.map(|word| with_case_of(&word, &self.keys));
                    let word = word.unwrap_or_else(|| self.keys.clone());
                    (word, self.keys.clone(), false)
                },
                |ending| {
                    (
                        with_case_of(&ending.word, &self.keys),
                        ending.keys,
                        ending.toned,
                    )
                },
            );
            let text = format!("{}{word}", self.lead());
            commit = format!("{text}{after}");
            self.keep_ended(Ended {
                foreign,
                ..Ended::new(self.keys.clone(), keys, toned, text)
            });
            self.settle(&after);
        }
        if c.is_none() {
            self.part_with_words(true);
            self.clear();
        }
        Step {
            used: c.is_some(),
            commit,
            change: None,
        }
    }

    /// Whether the open word is one letter with a mark that joins it to what is next to it.
    fn is_lone_letter(&self, c: Option<char>) -> bool {
        if self.keys.len() != 1 || self.reopened.is_some() {
            return false;
        }
        // `O'Brien`, but a small letter there may end a quote.
        let capital = self.keys.starts_with(|c: char| c.is_ascii_uppercase());
        let goes_on = c.is_some_and(|c| JOINING.contains(c) || c == '\'' && capital);
        let after = (self.ended.last())
            .filter(|_| self.space == Space::None)
            .map_or("", |word| word.after.as_str());
        let joined = after.ends_with(|c| JOINING.contains(c) || c == '\'');
        goes_on || joined && !after.contains(char::is_whitespace)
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
        // The start read from the field stays as it is.
        let given = self.run().get(first).filter(|word| word.given);
        let (first, keys) =
            given.map_or((first, keys), |word| (first + 1, &keys[word.typed.len()..]));
        let run = text_of(&self.run()[first..]);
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
        self.ended.truncate(self.before_run() + first);
        self.keep_ended(Ended {
            english: true,
            ..Ended::new(keys.to_owned(), keys.to_owned(), false, shown.clone())
        });
        self.kept_english = (kept != vietnamese).then_some((kept, vietnamese));
        let commit = if c == Some(' ') {
            // The Space stays open for Backspace, which then opens the word at its keys.
            self.settle("");
            self.space = Space::Typed;
            self.space_in_field = open.is_empty();
            if open.is_empty() { after } else { open }
        } else {
            shown.push_str(&after);
            self.settle(&after);
            open + &after
        };
        if c.is_none() {
            self.part_with_words(true);
        }
        let old = run.clone() + &commit;
        Step {
            used: c.is_some(),
            change: (!run.is_empty() && old != shown).then_some((old, shown)),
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
        self.early = None;
        self.kept_english = None;
        self.other = None;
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
        let after: String = c.into_iter().collect();
        if self.space != Space::Typed {
            self.settle(&after);
            if c.is_none() {
                self.part_with_words(true);
                self.clear();
            }
            return Step::default();
        }
        // `cargo test ./a` keeps the Space it has.
        let english = self.ended.last().is_some_and(|word| word.english);
        let lead = if !english && matches!(c, Some(',' | '.')) {
            ""
        } else {
            " "
        };
        let commit = format!("{lead}{after}");
        self.settle(&commit);
        if c.is_none() {
            self.part_with_words(true);
            self.clear();
        }
        Step {
            used: c.is_some(),
            commit,
            change: None,
        }
    }

    /// Puts a phrase in place of the words whose keys are its code, the longest one that ends here.
    fn phrase(&mut self, level: BianLevel) -> Option<Step> {
        let open = !self.keys.is_empty() || self.space == Space::Shown;
        if level < BianLevel::Phrases || !open || self.reopened.is_some() || self.in_english() {
            return None;
        }
        let mut run = self.run();
        while let [Ended { given: true, .. }, rest @ ..] = run {
            run = rest;
        }
        let start = self.ended.len() - run.len();
        let (first, typed, phrase) = (0..=run.len()).find_map(|first| {
            let words = run[first..].iter().map(|word| word.typed.as_str());
            let typed: String = words.chain([self.keys.as_str()]).collect();
            let phrase = phrase(&typed)?;
            Some((first, typed, phrase))
        })?;
        let phrase = with_case_of(phrase, &typed);
        let shown = text_of(&run[first..]);
        let lead = if first < run.len() {
            if shown.starts_with(' ') { " " } else { "" }
        } else {
            self.lead()
        };
        let text = format!("{lead}{phrase}");
        self.ended.truncate(start + first);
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
        self.keep_ended(Ended::new(
            format!("{typed}{PHRASE_KEY}"),
            typed,
            false,
            text,
        ));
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
        if open || last.english || last.foreign || last.typed != last.keys {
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
            let typed = self.keys.clone();
            self.keep_ended(Ended::new(typed, ending.keys, ending.toned, text.clone()));
            text
        });
        self.settle("");
        self.space = Space::Typed;
        Step::commit(commit)
    }
}
