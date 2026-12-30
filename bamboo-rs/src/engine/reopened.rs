// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The keys of the word committed last, so that Backspace right after it types on from them: the
//! word alone does not say which keys gave it, and `đây` rebuilt from its letters takes an s as
//! `days`.

use bamboo_core::advanced::EffectType;

use super::{BambooEngine, KEY_BACKSPACE, KEY_SPACE, WordBefore, key_char};
use crate::dry::Dry;
use crate::text::{has_any_vietnamese_rune, without_tones};

/// The word committed last as it was typed, with what came before it.
#[derive(Clone)]
pub(crate) struct TypedWord {
    /// The word as the field shows it.
    shown: String,
    /// They may end with the key that ended the word.
    keys: String,
    word_before: Option<WordBefore>,
    inside_sentence: bool,
    erased_words: bool,
    may_start_sentence: bool,
    syllable_meant: bool,
}

/// Text the word was rebuilt from whose keys lack its tone: `việt` gets the keys `viêt`.
#[derive(Clone)]
pub(crate) struct RebuiltWord {
    shown: String,
    keys: String,
    pub(super) changed: bool, // by a tone key typed since
    /// Rebuilt again after such a change, so no key left gives that tone.
    pub(super) tone_without_key: bool,
}

/// A reopened word followed by a tone key it did not take, as f after `được`. It shows as typed, and
/// the next key tells whether it was a wrong tone. A digit is often text of its own, as in
/// `Việt25`, so it counts only alone and once the word is reopened again. Punctuation never does.
#[derive(Clone)]
pub(crate) struct LateTone {
    word: TypedWord,
    /// The word's keys without its own tone.
    keys: String,
    /// What the field shows after that key and each tone key since that the word did not take.
    shown: Vec<String>,
    /// The text committed, unless Space dropped the last key from it, as the f of `việcf`.
    committed: Option<String>,
    /// Nothing else followed when the key being handled came, which may end the word.
    whole: bool,
    digit: bool,
    /// The word was reopened again with that key, and no key has come since.
    reopened: bool,
}

impl LateTone {
    fn shows(&self, text: &str) -> bool {
        self.shown.last().is_some_and(|shown| shown == text)
    }
}

impl BambooEngine {
    pub(super) fn note_rebuilt_word(&mut self, text: &str) {
        let keys = self.raw_text();
        self.rebuilt = (text != keys).then(|| RebuiltWord {
            shown: text.to_string(),
            keys,
            changed: false,
            tone_without_key: false,
        });
    }

    /// The keys that changed the word are no text to keep after it. Digits wait for another key,
    /// since two of them make a number.
    pub(super) fn note_change_to_rebuilt_word(&mut self, key: char) {
        let Some(word) = self.rebuilt.as_ref().filter(|_| !key.is_ascii_digit()) else {
            return;
        };
        let keys = self.raw_text();
        let more = keys.strip_prefix(&word.keys).unwrap_or_default();
        let is_digit = |c: char| c.is_ascii_digit();
        let shown = self.get_preedit_string();
        // Two may take the tone off and give another, as 02 does to `tháng`.
        let gave_tone = more.len() == 2 && !shown.contains(is_digit) && shown != word.shown;
        let is_number = more.len() > 1 && more.chars().all(is_digit) && !gave_tone;
        let digit_is_text = more.starts_with(is_digit)
            && shown.starts_with(&format!("{}{}", word.shown, &more[..1]))
            || word.shown.contains(is_digit) && shown.starts_with(&word.shown);
        if !is_number && !digit_is_text && !self.is_rebuilt_word_with_digits() {
            self.note_rebuilt_word(&shown);
            if let Some(word) = &mut self.rebuilt {
                word.changed = true;
            }
        }
    }

    /// The word rebuilt from its letters and what follows its first digit: showing the keys
    /// instead would lose its tone.
    pub(super) fn rebuilt_word_with_digits(&self) -> Option<String> {
        let word = self
            .rebuilt
            .as_ref()
            .filter(|_| self.keys_guessed && self.auto_non_vn_restore)?;
        let keys = self.raw_text();
        let more = keys.strip_prefix(&word.keys)?;
        let is_digit = |c: char| c.is_ascii_digit();
        let digit_was_tone_key = !more.is_empty() && word.keys.contains(is_digit);
        (word.tone_without_key
            || word.shown.contains(is_digit)
            || more.starts_with(is_digit)
            || digit_was_tone_key)
            .then(|| format!("{}{more}", word.shown))
    }

    pub(super) fn is_rebuilt_word_with_digits(&self) -> bool {
        self.rebuilt_word_with_digits()
            .is_some_and(|word| word == self.get_preedit_string())
    }

    /// Notes the word being typed, about to be committed as `text`, for Backspace to reopen. Call
    /// before the commit counts as text before the next word. `from_keys` is false for text the
    /// keys do not compose, such as a macro's. `corrected` is for a learned correction, which
    /// Backspace right after it turns back into the word the keys show.
    pub(super) fn note_typed_word(&mut self, text: &str, from_keys: bool, corrected: bool) {
        let as_keys = from_keys && !corrected;
        let reopened = self.type_again.take();
        if text.is_empty() {
            return;
        }
        let late = self.late_tone.take();
        let shown = self.get_preedit_string();
        self.last_late_tone = late
            .filter(|late| (late.whole || late.shows(&shown)) && from_keys && !self.private_field)
            .map(|mut late| {
                let text = text.trim_end();
                let typed = late.shown.last().map_or(0, |shown| shown.chars().count());
                late.committed =
                    (as_keys && text.chars().count() >= typed).then(|| text.to_string());
                late
            });
        let guessed = std::mem::take(&mut self.keys_guessed);
        self.last_typed = None;
        if !as_keys || self.private_field {
            return;
        }
        // Ended again with no key typed on, the word still has the keys it was first typed by.
        self.last_typed = reopened.filter(|word| word.shown == word_of(text));
        if self.last_typed.is_none() && !guessed {
            self.last_typed = Some(TypedWord {
                shown: word_of(text).to_string(),
                keys: self.raw_text(),
                word_before: self.word_before.clone(),
                inside_sentence: self.inside_sentence,
                erased_words: self.erased_words,
                may_start_sentence: self.may_start_sentence,
                syllable_meant: self.syllable_meant,
            });
        }
    }

    /// The last commit, when it shows `text` and its keys are what the next one goes on from. An
    /// English word or one kept as typed takes letters instead, as `down` does to give `downs`.
    pub(super) fn typed_word_shown_as(&self, text: &str) -> Option<TypedWord> {
        let lower = text.to_lowercase();
        let takes_letters = self.english_words.contains(&lower)
            || self.keep_guard.contains(&lower)
            || self.is_own_word(&lower);
        (self.last_typed.clone()).filter(|word| word.shown == text && !takes_letters)
    }

    /// The word may be reopened in another field that ends with it, after other text.
    pub(super) fn forget_text_before_typed(&mut self) {
        let late = (self.last_late_tone.as_mut()).map(|late| &mut late.word);
        for word in self.last_typed.as_mut().into_iter().chain(late) {
            word.word_before = None;
            word.inside_sentence = false;
            word.erased_words = false;
            word.may_start_sentence = false;
        }
    }

    /// Types the word just reopened again by its keys when `key_val` goes on with it. Until then
    /// it stays as rebuilt from its letters, so Backspace erases the letters shown.
    pub(super) fn type_reopened_before(&mut self, key_val: u32, state: u32) {
        if self.keys_guessed && self.get_preedit_string().is_empty() {
            self.keys_guessed = false;
        }
        if self.type_again.is_none()
            || !Self::is_valid_state(state)
            || matches!(key_val, KEY_BACKSPACE | KEY_SPACE)
            || !self.preeditor.can_process_key(key_char(key_val))
        {
            return;
        }
        let Some(word) = self.type_again.take() else {
            return;
        };
        if self.get_preedit_string() != word.shown {
            return;
        }
        let rebuilt = self.clone();
        // A try may end the word, and nothing of it may be learned.
        let _dry = Dry::enter();
        let mut keys = word.keys.as_str();
        loop {
            self.type_from_start(&word, keys);
            // Space gives back the keys of a word it finds unfinished, as `nguoif` for `nguòi`.
            let same = self.get_preedit_string() == word.shown || keys == word.shown;
            if self.commit_text.is_empty() && same {
                // Đoán dấu knows when the word began.
                self.diacritics.clone_from(&rebuilt.diacritics);
                self.next_tap.clone_from(&rebuilt.next_tap);
                self.late_tone.clone_from(&rebuilt.late_tone);
                if !has_any_vietnamese_rune(&word.shown) {
                    return;
                }
                let key = key_char(key_val);
                let without_tone = self.keys_for_another_tone(&word, keys, key);
                if self.loses_marks_to(key_val, state) {
                    *self = rebuilt;
                }
                let shown = self.shown_after(key_val, state);
                if self.late_tone.is_none() && !same_letters(&shown, &word.shown) {
                    self.late_tone = without_tone.map(|keys| LateTone {
                        keys,
                        shown: vec![shown],
                        committed: None,
                        whole: false,
                        digit: key.is_ascii_digit(),
                        reopened: false,
                        word,
                    });
                }
                return;
            }
            *self = rebuilt.clone();
            // Only a try tells a mark key such as VIQR's ' from the key that ended the word.
            match keys.char_indices().next_back() {
                Some((at, last)) if at > 0 && !last.is_alphanumeric() => keys = &keys[..at],
                _ => return,
            }
        }
    }

    /// Whether the key turns the word shown with marks into plain letters, as n does `kê` to
    /// `keen`: the field showed the marks, so they are meant.
    fn loses_marks_to(&self, key_val: u32, state: u32) -> bool {
        !has_any_vietnamese_rune(&self.shown_after(key_val, state))
    }

    /// What the key makes of the word.
    fn shown_after(&self, key_val: u32, state: u32) -> String {
        let mut tried = self.clone();
        tried.process_key_event(key_val, state);
        tried.get_preedit_string()
    }

    /// The tone the key gives, 0 when it takes one off.
    fn tone_of_key(&self, key: char) -> Option<u8> {
        let key = key.to_ascii_lowercase();
        let rules = self.preeditor.input_method().rules();
        (rules.iter())
            .find(|rule| rule.key == key && rule.effect_type == EffectType::ToneTransformation)
            .map(|rule| rule.effect)
    }

    /// The tone a letter or digit key gives.
    fn new_tone(&self, key: char) -> Option<u8> {
        (self.tone_of_key(key)).filter(|&tone| tone != 0 && key.is_alphanumeric())
    }

    /// The keys without the one that gave the word its tone, when `key` gives another.
    fn keys_for_another_tone(&self, word: &TypedWord, keys: &str, key: char) -> Option<String> {
        let tone = self.new_tone(key)?;
        let (toneless, _) = without_tones(&word.shown);
        keys.char_indices().rev().find_map(|(at, old)| {
            if self.tone_of_key(old).is_none_or(|old| old == tone) {
                return None;
            }
            let rest = keys[..at].to_string() + &keys[at + old.len_utf8()..];
            let mut tried = self.clone();
            tried.type_from_start(word, &rest);
            let same = tried.get_preedit_string().to_lowercase() == toneless;
            (tried.commit_text.is_empty() && same).then_some(rest)
        })
    }

    /// Whether Backspace would erase the tone key a reopened word did not take.
    pub(crate) fn tone_comes_back(&self) -> bool {
        (self.late_tone.as_ref())
            .is_some_and(|late| late.shown.len() == 1 && late.shows(&self.get_preedit_string()))
    }

    /// The word to give back once `key_val` is handled, when it is Backspace erasing the only tone
    /// key after the word. A tone key that gives the word a tone instead takes its own off first.
    pub(super) fn settle_late_tone(&mut self, key_val: u32, state: u32) -> Option<TypedWord> {
        self.late_tone.as_ref()?;
        let shown = self.get_preedit_string();
        if shown.is_empty() {
            self.late_tone = None;
        }
        if let Some(late) = self.late_tone.as_mut() {
            late.whole = late.shows(&shown);
        }
        let reopened =
            (self.late_tone.as_mut()).is_some_and(|late| std::mem::take(&mut late.reopened));
        let key = key_char(key_val);
        let digit = self.late_tone.as_ref().is_some_and(|late| late.digit);
        let gives_tone = self.new_tone(key).is_some() && key.is_ascii_digit() == digit;
        // Another key makes the digit part of the text.
        if digit && !(gives_tone && reopened) && !matches!(key_val, KEY_BACKSPACE | KEY_SPACE) {
            self.late_tone = None;
        }
        if !Self::is_valid_state(state) || !(gives_tone || key_val == KEY_BACKSPACE) {
            return None;
        }
        let mut late = self.late_tone.take_if(|late| late.shows(&shown))?;
        if key_val == KEY_BACKSPACE {
            late.shown.pop();
            if late.shown.is_empty() {
                return Some(late.word);
            }
            self.late_tone = Some(late);
            return None;
        }
        let _dry = Dry::enter();
        let mut tried = self.clone();
        tried.type_from_start(&late.word, &late.keys);
        tried.diacritics.clone_from(&self.diacritics);
        tried.next_tap.clone_from(&self.next_tap);
        if same_letters(&tried.shown_after(key_val, state), &late.word.shown) {
            *self = tried;
        } else if !digit {
            late.shown.push(self.shown_after(key_val, state));
            self.late_tone = Some(late);
        }
        None
    }

    /// The word may next be committed without a key, so it is compared again then.
    pub(super) fn end_key_of_late_tone(&mut self) {
        if let Some(late) = self.late_tone.as_mut() {
            late.whole = false;
        }
    }

    /// Goes on with the late tone of the word reopened as `text`.
    pub(super) fn reopen_late_tone(&mut self, text: &str) {
        self.late_tone = (self.last_late_tone.take())
            .filter(|late| late.shows(text) || late.committed.as_deref() == Some(text));
        // Rebuilt from its letters, `nguơis` composes to other text than the field shows.
        let shown = self.get_preedit_string();
        if let Some(late) = self.late_tone.as_mut() {
            late.shown.pop();
            late.shown.push(shown);
            late.reopened = true;
        }
    }

    /// Shows the word as when it was reopened, so the next key goes on with it the same way.
    pub(super) fn reopen_again(&mut self, word: TypedWord) {
        self.rebuild_from_text(&word.shown);
        self.type_again = Some(word);
    }

    fn type_from_start(&mut self, word: &TypedWord, keys: &str) {
        self.drop_word_being_typed();
        self.keys_guessed = false;
        self.forget_taps();
        self.next_tap = None;
        self.word_before.clone_from(&word.word_before);
        self.inside_sentence = word.inside_sentence;
        self.erased_words = word.erased_words;
        self.may_start_sentence = word.may_start_sentence;
        self.syllable_meant = word.syllable_meant;
        for key in keys.chars() {
            self.process_key_event(key as u32, 0);
        }
    }
}

/// The word `text` starts with, without the key that ended it.
fn word_of(text: &str) -> &str {
    text.trim_end_matches(|c: char| !c.is_alphanumeric())
}

/// Whether `text` is `word` with any tone or none.
fn same_letters(text: &str, word: &str) -> bool {
    without_tones(text).0 == without_tones(word).0
}
