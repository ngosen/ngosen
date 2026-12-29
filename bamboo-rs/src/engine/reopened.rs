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

/// A reopened word that lost its tone to a key for one it cannot have.
#[derive(Clone)]
pub(crate) struct ReplacedTone {
    word: TypedWord,
    /// The keys that gave the word its old tone.
    keys: String,
    /// The keys since then, up to the one that took the tone off.
    typed: String,
}

impl BambooEngine {
    /// Notes the word being typed, about to be committed as `text`, for Backspace to reopen. Call
    /// before the commit counts as text before the next word. `as_keys` is false for text the
    /// keys do not compose, such as a macro's.
    pub(super) fn note_typed_word(&mut self, text: &str, as_keys: bool) {
        let reopened = self.type_again.take();
        if text.is_empty() {
            return;
        }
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
        if let Some(word) = self.last_typed.as_mut() {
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
                if !has_any_vietnamese_rune(&word.shown) {
                    return;
                }
                let key = key_char(key_val);
                let after = self.shown_after(key_val, state);
                // Plain letters, as n makes `keen` of `kê`: the field showed the marks, so they are meant.
                let unmarked = !has_any_vietnamese_rune(&after);
                let unused = after.strip_suffix(key) == Some(word.shown.as_str());
                if (unmarked || unused)
                    && let Some(rest) = self.keys_for_another_tone(&word, keys, key)
                {
                    self.type_from_start(&word, &rest);
                    self.replaced_tone = Some(ReplacedTone {
                        keys: keys.to_string(),
                        typed: rest + key.encode_utf8(&mut [0; 4]),
                        word,
                    });
                    self.diacritics = rebuilt.diacritics;
                    self.next_tap = rebuilt.next_tap;
                } else if unmarked {
                    *self = rebuilt;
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

    /// The tone to give back once `key_val` is handled: Backspace erases the key that took it off.
    pub(super) fn tone_put_back_by(&mut self, key_val: u32) -> Option<ReplacedTone> {
        self.replaced_tone.as_ref()?;
        if self.get_preedit_string().is_empty() {
            self.replaced_tone = None;
        }
        if key_val != KEY_BACKSPACE {
            return None;
        }
        let typed = self.raw_text();
        self.replaced_tone.take_if(|old| old.typed == typed)
    }

    pub(super) fn put_tone_back(&mut self, old: &ReplacedTone) {
        let (diacritics, next_tap) = (self.diacritics.clone(), self.next_tap.clone());
        let _dry = Dry::enter();
        self.type_from_start(&old.word, &old.keys);
        self.diacritics = diacritics;
        self.next_tap = next_tap;
    }

    /// The tone the key gives, 0 when it takes one off.
    fn tone_of_key(&self, key: char) -> Option<u8> {
        let key = key.to_ascii_lowercase();
        let rules = self.preeditor.input_method().rules();
        (rules.iter())
            .find(|rule| rule.key == key && rule.effect_type == EffectType::ToneTransformation)
            .map(|rule| rule.effect)
    }

    /// What the key makes of the word.
    fn shown_after(&self, key_val: u32, state: u32) -> String {
        let mut tried = self.clone();
        tried.process_key_event(key_val, state);
        tried.get_preedit_string()
    }

    /// The keys without the one that gave the word its tone, when `key` types another: a tone the
    /// word cannot have, as f for `được`, then leaves keys that j still makes `được` of.
    fn keys_for_another_tone(&self, word: &TypedWord, keys: &str, key: char) -> Option<String> {
        let tone = self.tone_of_key(key).filter(|&tone| tone != 0)?;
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
