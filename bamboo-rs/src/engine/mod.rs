// SPDX-FileCopyrightText: 2018 Luong Thanh Lam <ltlam93@gmail.com>
// SPDX-FileCopyrightText: 2022 CSSlayer <wengxt@gmail.com>
// SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! What one key press does to the word being typed: Vietnamese composition, falling back to
//! the typed keys for English words, macros and the output charset.

use std::cell::OnceCell;
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex};

use bamboo_core::advanced::encode;
use bamboo_core::{
    Config, Engine, InputMethod, InputMethodPreset, LastWordForm, Mode, OutputOptions, ToneStyle,
    W2uMode,
};

use crate::macro_table::MacroTable;
use crate::shorthand::Shorthand;
use crate::spelling::VietnameseSpelling;
use crate::syllable::{misspells_syllable, spells_unmarked_syllable};
use crate::text::{
    Typed, has_any_vietnamese_rune, has_any_vietnamese_vowel, is_word_break_symbol, vowel_count,
    with_tone, without_diacritics, without_marks, without_tone_position, without_tones,
};
use crate::time_format::format_time;
use letter_case::{LetterCase, capitalize_first};
use line_end::LineEnd;
use nearby::{AheadSlot, NearOnce};
use packed::Packed;

pub(crate) mod bian;
mod bian_keys;
mod diacritics;
mod elongated;
mod horn_swap;
mod learned_lists;
mod letter_case;
mod line_end;
mod misspellings;
mod nearby;
mod offered;
mod packed;
mod recency;
mod reopened;
mod short_typing;
mod space_slip;
mod suggest;
mod swipe;
mod teencode;
mod word_before;

use word_before::{asks_for_english, asks_for_syllable, syllable_in_use};

#[cfg(test)]
pub use diacritics::FieldChange;
#[cfg(test)]
pub use diacritics::NEW_WORDS_CAP;
pub(crate) use diacritics::words_of;
pub use diacritics::{Diacritics, Learning, LearningMode, RevertScope, Tried, TriedWord, fading};
pub(crate) use diacritics::{no_syllable, rare_in};
pub use learned_lists::{LearnedLists, Part};
/// The Vietnamese spelling list the Linux addon installs as `vietnamese.cm.dict`.
pub(crate) use offered::LISTED as LISTED_WORDS;

#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod tests;

// Counts of costly steps, so tests can catch work repeated for each key or Space.
#[cfg(test)]
thread_local! {
    pub(crate) static SHOWN_BY_RULES_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static WORDS_NEAR_RUNS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static SLIPS_TYPED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub const LOCK_MASK: u32 = 1 << 1;
pub const CONTROL_MASK: u32 = 1 << 2;
pub const MOD1_MASK: u32 = 1 << 3;
// Where fcitx5 and X11 report Super; IBus sets it alongside SUPER_MASK.
pub const MOD4_MASK: u32 = 1 << 6;
pub const IGNORED_MASK: u32 = 1 << 25;
pub const SUPER_MASK: u32 = 1 << 26;
pub const HYPER_MASK: u32 = 1 << 27;
pub const META_MASK: u32 = 1 << 28;

pub const KEY_BACKSPACE: u32 = 0xff08;
pub const KEY_SPACE: u32 = 0x020;
pub const KEY_TAB: u32 = 0xff09;
pub const KEY_RETURN: u32 = 0xff0d;

/// The keys after a word that fix a word kept as typed, as Space does.
const WORD_ENDS: &str = " .,;:!?)]}\"";
pub const KEY_KP_ENTER: u32 = 0xff8d;
const KEY_CONTROL_L: u32 = 0xffe3;
const KEY_CONTROL_R: u32 = 0xffe4;

/// The input methods the addon offers, in the order it lists them.
pub const INPUT_METHOD_NAMES: [&str; 7] = [
    "Telex",
    "VNI",
    "Telex + VNI",
    "Telex + VNI + VIQR",
    "VIQR",
    "Microsoft layout",
    "VNI Bàn phím tiếng Pháp",
];

/// Words for spell checking, matched whatever tone style the user picked.
#[derive(Debug, Default)]
pub struct Dictionary {
    // Sorted, with the tone placed one way so either tone style finds the word.
    words: Packed,
    // Each word without marks or tones, sorted, and beside it the word in lower case.
    bare: Packed,
    lower: Packed,
    // Words the user took out, with the tone placed one way.
    removed: HashSet<String>,
}

impl Dictionary {
    /// The same words, noting those the user took out, placed by `without_tone_position`.
    pub(crate) fn with_removed(self, removed: HashSet<String>) -> Self {
        Self { removed, ..self }
    }

    pub fn contains(&self, word: &str) -> bool {
        self.words.contains(&without_tone_position(word))
    }

    /// Whether more keys can make `typed` the start of a word, since `plô` shows as `plo` until its
    /// second o and grát as `grat` until its tone key. A typed tone must match, or `cró` would
    /// start crông and the second s of cross would undo its tone.
    pub fn starts_word(&self, typed: &str) -> bool {
        let key = without_marks(&without_tones(typed).0);
        let first = self.bare.partition_point(|w| w < key.as_str());
        let mut candidates = (first..self.bare.len())
            .take_while(|&i| self.bare.get(i).starts_with(&*key))
            .peekable();
        // Most keys match no word, so the typed keys are read only when one does.
        if candidates.peek().is_none() {
            return false;
        }
        let typed = Typed::new(typed);
        candidates.any(|i| typed.grows_into(self.lower.get(i)))
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

impl FromIterator<String> for Dictionary {
    fn from_iter<I: IntoIterator<Item = String>>(words: I) -> Self {
        let (mut placed, mut pairs): (Vec<String>, Vec<(String, String)>) = words
            .into_iter()
            .map(|word| {
                let bare = without_marks(&without_tones(&word).0);
                (without_tone_position(&word), (bare, word.to_lowercase()))
            })
            .unzip();
        placed.sort_unstable();
        placed.dedup();
        pairs.sort_unstable();
        pairs.dedup();
        Self {
            words: placed.iter().map(String::as_str).collect(),
            bare: pairs.iter().map(|(bare, _)| bare.as_str()).collect(),
            lower: pairs.iter().map(|(_, lower)| lower.as_str()).collect(),
            removed: HashSet::new(),
        }
    }
}

/// English words, sorted, to tell whether keys shown as typed start one.
#[derive(Debug, Default)]
pub struct WordList(Packed);

impl WordList {
    pub fn starts_word(&self, keys: &str) -> bool {
        let i = self.0.partition_point(|w| w < keys);
        i < self.0.len() && self.0.get(i).starts_with(keys)
    }

    pub fn contains(&self, keys: &str) -> bool {
        self.0.contains(keys)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &str> {
        (0..self.0.len()).map(|i| self.0.get(i))
    }
}

impl FromIterator<String> for WordList {
    fn from_iter<I: IntoIterator<Item = String>>(words: I) -> Self {
        let mut words: Vec<String> = words.into_iter().map(|w| w.to_lowercase()).collect();
        words.sort();
        words.dedup();
        Self(words.iter().map(String::as_str).collect())
    }
}

/// What made the text a word expanded to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Expansion {
    /// The user's own macro.
    Macro,
    /// A chat abbreviation.
    Abbreviation,
    /// A word the user typed over the same way often enough.
    Correction,
    /// A word with two keys typed in the wrong order or one too many, on a command line.
    Slip,
    /// A common misspelling (`chổ` for chỗ).
    Spelling,
}

/// `raw` with the key that marks the rime typed after its vowel; Telex marks the last vowel that
/// changes, so `uow` gives ươ and `ee` gives ê.
fn keys_with_mark(raw: &str, onset_len: usize, bare: &str, marked: &str) -> Option<Vec<char>> {
    let (at, mark) = bare
        .chars()
        .zip(marked.chars())
        .enumerate()
        .filter(|(_, (b, m))| b != m)
        .last()
        .map(|(i, (b, m))| (i, if "ơư".contains(m) { 'w' } else { b }))?;
    let mut keys: Vec<char> = raw.chars().collect();
    let after = onset_len + at;
    let mark = if keys.get(after)?.is_uppercase() {
        mark.to_ascii_uppercase()
    } else {
        mark
    };
    keys.insert(after + 1, mark);
    Some(keys)
}

/// More than one character and none of them lower case, like `AWG` or `ĐT`.
fn is_all_caps(chars: impl Iterator<Item = char>) -> bool {
    let mut count = 0;
    for c in chars {
        if c.is_lowercase() {
            return false;
        }
        count += 1;
    }
    count > 1
}

/// The character of a key value. Values outside Unicode, as some fcitx keysyms are, give U+FFFD,
/// which no rule matches.
fn key_char(key_val: u32) -> char {
    char::from_u32(key_val).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The character a forwarded key puts in the field, when its value surely is one. X keysyms
/// equal Latin-1 and U+2000 up to the dead keys, and none lie past U+FFFF; other X keysyms
/// below are no characters, and 0x0100_0000 marks a character in X and in `Key::Char`.
fn typed_char(key_val: u32) -> Option<char> {
    match key_val {
        0x21..=0x7e | 0xa0..=0xff | 0x2000..=0xfdff | 0x1_0000..=0x10_ffff => {
            char::from_u32(key_val)
        }
        0x0100_0000..=0x0110_ffff => char::from_u32(key_val & 0x00ff_ffff),
        _ => None,
    }
}

/// The input method of a name in `INPUT_METHOD_NAMES`; any other name gives one without rules, so
/// that keys go through as typed.
pub fn input_method_by_name(name: &str) -> InputMethod {
    // The crate also reads other spellings of the names, which are none of ours.
    if !INPUT_METHOD_NAMES.contains(&name) {
        return InputMethod::default();
    }
    name.parse()
        .map(InputMethodPreset::to_input_method)
        .unwrap_or_default()
}

/// The settings of the crate's engine until the user's own are set.
pub fn default_config() -> Config {
    Config::builder()
        .free_tone_marking(true)
        .tone_style(ToneStyle::Modern)
        // This engine goes back to the keys itself.
        .auto_correct(false)
        .w2u_mode(W2uMode::Everywhere)
        .build()
}

// English words Telex keys would show without a letter (`issue` as `isue`). A doubled key can't be
// told from one typed on purpose to undo a tone (`tesst` for "test") without knowing the word.
const ENGLISH_WORDS: &str = include_str!("english-words.txt");
// Those whose shorter form is a word too, but one far rarer than they are (`russia`, not rusia).
const ENGLISH_WORDS_DOUBLED: &str = include_str!("english-words-doubled.txt");
// Rare kept words whose shorter form is an everyday one: `casse` is how people type "case".
const KEPT_WORDS_UNDOUBLED: &str = include_str!("kept-words-undoubled.txt");
// Those whose shorter form is a name: `Marry` is how people type "Mary", `marry` means marry.
const WORDS_SHORTER_WHEN_CAPITALIZED: &str = include_str!("english-words-shorter-capitalized.txt");
// English words typed like a Vietnamese one whose tone was typed or changed after the final
// consonant (`parts` and pát, `ehr` and ẻh); they stay English.
const ENGLISH_RETONE_LOOKALIKES: &str = include_str!("english-retone-lookalikes.txt");
// Common commands that are also chat abbreviations; a command line keeps them as typed.
const SHELL_COMMANDS: [&str; 8] = ["dc", "sx", "vd", "cx", "ns", "tq", "ae", "vk"];
const FINAL_CONSONANTS: [&str; 4] = ["c", "ch", "p", "t"];
// English words typed like a Vietnamese one with its ê, â, ơ or ư left out (`hues` and huế); they
// stay English.
const ENGLISH_MARK_LOOKALIKES: &str = include_str!("english-mark-lookalikes.txt");
// English words far more common than the Vietnamese syllable their keys compose (`is` and í);
// they stay English.
const ENGLISH_OVER_SYLLABLES: &str = include_str!("english-over-syllables.txt");
// Names and brands Vietnamese text writes with a capital far more often than the syllable their keys
// compose (`Mary` and Mảy): with one, inside a sentence, they stay as typed.
const NAMES_OVER_SYLLABLES: &str = include_str!("names-over-syllables.txt");
// English words about as common as the syllable their keys compose (`this` and thí, `now` and nơ):
// they stay English after one of ENGLISH_SURE, the words Vietnamese text hardly spells.
const ENGLISH_AFTER_ENGLISH: &str = include_str!("english-after-english.txt");
static ENGLISH_SURE: LazyLock<Packed> =
    LazyLock::new(|| include_str!("english-sure.txt").lines().collect());
// Keys of á and há, which end Vietnamese sentences, also after an everyday borrowed word: `bếp gas
// á`, but `chạy command as root`.
const PARTICLES: [&str; 2] = ["as", "has"];
const EVERYDAY_LOANWORDS: [&str; 12] = [
    "baby", "bank", "crypto", "game", "gas", "live", "movie", "phone", "sale", "show", "stock",
    "store",
];
/// What may stand between two words without parting them, as in `Windows 11 is`; see WordBefore::then.
const NUMBER_OR_QUOTE: &str = "0123456789\"“”";
// English words with an apostrophe after them (`didn't`, `there's`) that compose a syllable.
const BEFORE_APOSTROPHE: [&str; 6] = ["didn", "hasn", "isn", "must", "there", "this"];
// Onsets in the order they are tried, longest first; the empty one takes a rime on its own.
const ONSETS: [&str; 28] = [
    "ngh", "ng", "nh", "gh", "kh", "ph", "th", "tr", "ch", "qu", "gi", "b", "c", "d", "đ", "g",
    "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x", "",
];
// Rimes only ever written with their marks, so the marks can be added when they are left out.
const MARKED_RIMES: [(&str, &str); 25] = [
    ("ien", "iên"),
    ("ieu", "iêu"),
    ("iem", "iêm"),
    ("ieng", "iêng"),
    ("iet", "iêt"),
    ("iep", "iêp"),
    ("iec", "iêc"),
    ("yen", "yên"),
    ("yeu", "yêu"),
    ("yem", "yêm"),
    ("yet", "yêt"),
    ("uyen", "uyên"),
    ("uyet", "uyêt"),
    ("enh", "ênh"),
    ("eu", "êu"),
    ("ech", "êch"),
    ("ue", "uê"),
    ("uech", "uêch"),
    ("uenh", "uênh"),
    ("uan", "uân"),
    ("uat", "uât"),
    ("uay", "uây"),
    ("uu", "ưu"),
    ("uou", "ươu"),
    ("uop", "ươp"),
];

/// The fewest letters of an English word typed right after another word: shorter ones are in the
/// list too, and are as often what is left of a slip.
const LEAST_GLUED_ENGLISH: usize = 4;

/// Whether `syllable`, in lower case, may be an abbreviation with đ, such as đt, or the d that a
/// second one makes đ.
fn may_be_dd_abbreviation(syllable: &str) -> bool {
    !has_any_vietnamese_vowel(syllable) && (syllable.contains('đ') || syllable.ends_with('d'))
}

/// How well two words must go together to be split where the typo fix would make one word, and
/// where it would not but some word is near.
const SPLIT_MARGIN_OVER_FIX: f64 = 4.0;
const SPLIT_MARGIN_OVER_NEAR: f64 = 2.0;

/// Whether `keys` are one key, pressed once or more.
fn has_one_key(keys: &[char]) -> bool {
    keys.iter().all(|c| *c == keys[0])
}

/// A kept word shown without its mark, with all the keys typed for it.
#[derive(Clone)]
struct UnmarkedWord {
    kept: KeptWord,
    keys: String,
}

#[derive(Clone)]
struct KeptWord {
    shown: String,
    // How many keys typed it; the keys after these show as typed.
    keys: usize,
}

/// The text after a key, whether the key ends the word, and the word as the rules show it when
/// that was worked out on the way, so it need not be worked out again.
struct KeyText {
    text: String,
    ends_word: bool,
    composed: Option<String>,
}

impl From<(String, bool)> for KeyText {
    fn from((text, ends_word): (String, bool)) -> Self {
        KeyText {
            text,
            ends_word,
            composed: None,
        }
    }
}

/// What the rules read about the word being composed, worked out once for one look at it. Keys
/// change the word, so it lives only until the next key is processed.
struct WordFacts<'a> {
    engine: &'a Engine,
    lower: OnceCell<String>,
    vietnamese_prefix: OnceCell<bool>,
}

impl WordFacts<'_> {
    fn lower(&self) -> &str {
        self.lower
            .get_or_init(|| self.engine.get_processed_str(OutputOptions::LOWER_CASE))
    }

    fn is_vietnamese_prefix(&self) -> bool {
        *self
            .vietnamese_prefix
            .get_or_init(|| self.engine.is_vietnamese_prefix())
    }
}

/// Cloned to try keys: the clone shares the learned store and the abbreviation counts, which
/// only [`crate::dry::Dry`] keeps it from writing.
#[derive(Clone)]
pub struct BambooEngine {
    /// The word typed with BiAn, or none in any other method.
    bian: Option<bian::typing::Typing>,
    bian_change: Option<(String, String)>,
    /// Gives a BiAn code that is no word the tone key it most likely lacks.
    pub bian_adds_missing_tone: bool,
    /// Shows an English word of BiAn before the key that ends it.
    pub(crate) bian_shows_early: bool,
    /// Off where only the words given back as typed are remembered.
    pub(crate) bian_learns_words: bool,
    /// Types lý with the BiAn keys of lí, and the reverse.
    pub bian_writes_y: bool,
    pub bian_level: bian::shortcuts::BianLevel,
    pub bian_layout: bian::layout::BianLayout,
    /// Offers words in BiAn while the box is on: those to come next, and those the keys may go on to.
    pub(crate) bian_offers_words: bool,
    /// Where BiAn reads which words follow which.
    bian_words: Option<bian_keys::BianWords>,
    pub(crate) preeditor: Engine,
    pub(crate) macro_table: Arc<MacroTable>,
    /// Chat abbreviations expanded for everyone; empty turns them off.
    pub(crate) shorthand: Arc<Shorthand>,
    pub(crate) dictionary: Arc<Dictionary>,
    pub(crate) english_words: Arc<WordList>,
    /// Words whose keys may break a Vietnamese word on purpose; empty turns keeping words off.
    pub(crate) keep_guard: Arc<WordList>,
    /// Those of `keep_guard` the user added.
    pub(crate) own_words: Arc<WordList>,
    /// The Vietnamese word a key broke, kept as shown with the later keys after it.
    kept: Option<KeptWord>,
    /// The word whose mark the last key took off, as its keys may go on to an English one.
    unmarked: Option<UnmarkedWord>,
    /// Retyping a word that was kept when typed, whose keys now read differently (`lenn`).
    retyping_kept: bool,
    /// Set for the next key only, where Backspace can bring the dropped keys back.
    pub(crate) drop_kept_tail: bool,
    /// Whether the user wants that at all; `đượcd` then becomes được.
    pub(crate) drops_extra_keys: bool,
    /// Whether a word with hỏi written for ngã, or ngã for hỏi, becomes the one meant.
    pub(crate) fix_misspellings: bool,
    /// Knows the words of the user's own file, which are never fixed.
    pub(crate) my_words: Option<Arc<Learning>>,
    /// Whether the field shows text of the same sentence before the word being typed.
    inside_sentence: bool,
    /// A `'` was typed before a word on this line. A later one may close the quote or stand in a
    /// word such as `it's`, so nothing ends this earlier.
    quote_open: bool,
    /// Backspace went back past the word being typed since the last word ended.
    erased_words: bool,
    /// The next word may start a sentence: one was ended, or Backspace took away text already in
    /// the field and the field has not shown yet what is left.
    may_start_sentence: bool,
    /// Whether typos are fixed, as set, for when no Đoán dấu store is attached yet.
    fixing_typos: bool,
    pub(crate) space_slip: space_slip::SpaceSlip,
    /// The last commit, when it was a word typed as keys. It outlives a reset, as the front end
    /// may still reopen the word after one.
    last_typed: Option<reopened::TypedWord>,
    /// The word just reopened, to type again by its keys once a key goes on with it.
    type_again: Option<reopened::TypedWord>,
    /// A tone key the reopened word did not take, and the same once committed.
    late_tone: Option<reopened::LateTone>,
    last_late_tone: Option<reopened::LateTone>,
    /// The keys of the word being committed are no longer the short ones typed.
    short_word_spelled_out: bool,
    /// The word was rebuilt from its letters, so its keys are a guess.
    keys_guessed: bool,
    rebuilt: Option<reopened::RebuiltWord>,
    /// For each key of the word, the other keys its touch may have meant, each with how likely it
    /// is against the key taken; None for a key typed without a touch.
    pub(crate) taps: Vec<Option<Vec<(u8, f64)>>>,
    /// The slip search `prepare_slips` has begun for the word being typed.
    slips_ahead: AheadSlot,
    /// The touch of the key being typed, kept in `taps` once it is in the word.
    pub(crate) next_tap: Option<Vec<(u8, f64)>>,
    /// The keys `taps` follow, one each.
    pub(crate) tap_keys: String,
    /// The word as shown before Space split it, dropped the keys after it, or expanded it as a
    /// chat abbreviation.
    pub(crate) dropped_word: String,
    /// The kept word the last Space dropped keys after, until the next key.
    tail_dropped_from: String,
    /// The word being committed without its stray key, for when no typo fix of all its keys is sure.
    without_stray_key: Option<String>,
    /// How many keys at the end of the word being committed are dropped as stray, where the field
    /// shows the word without them.
    stray_keys: usize,
    pub(crate) auto_non_vn_restore: bool,
    /// Keys such as `is` stay English wherever nothing before them asks for í.
    pub(crate) prefers_english: bool,
    pub(crate) dd_free_style: bool,
    pub(crate) macro_enabled: bool,
    pub(crate) auto_capitalize_macro: bool,
    pub(crate) spell_check_with_dicts: bool,
    /// Keeps words written the way people type online (`zậy`, `fải`) instead of showing the keys.
    pub(crate) teencode: bool,
    /// One key for a final that takes two, in Telex only.
    pub(crate) short_finals: bool,
    /// One key for an onset that takes two, in Telex only.
    pub(crate) short_onsets: bool,
    /// The field shows the keys as typed, so a macro key made of those keys comes first.
    pub(crate) field_holds_keys: bool,
    /// How many keys of the word were there before typing went on from Backspace or the field.
    settled_keys: usize,
    /// The word as it was then.
    settled_word: String,
    broken_short_word: Option<short_typing::BrokenWord>,
    /// The word kept until the keys after it made them the user's own.
    kept_before_own: Option<KeptWord>,
    pub(crate) preedit_text: String,
    pub(crate) commit_text: String,
    pub(crate) output_charset: String,
    pub(crate) time_format: String,
    pub(crate) date_format: String,
    /// Set by Backspace on a word shown with its marks, which the app still shows.
    pub(crate) keep_marks_until_next_key: bool,
    /// Set by Backspace on English keys shown as typed, so the shorter keys stay as typed too.
    pub(crate) keep_keys_until_next_key: bool,
    /// Set by Backspace inside a word: the keys typed after it are meant as they compose, so `is`,
    /// Backspace, `s` gives the í that `is` alone leaves as the English word.
    pub(crate) syllable_meant: bool,
    /// The word a space ended right before the one being typed, as the field shows it.
    word_before: Option<WordBefore>,
    /// The words before make Đoán dấu sure enough of the keys of the word themselves to show
    /// them as typed.
    keys_by_context: bool,
    /// They show for spelling a word on the English list rather than for the words before.
    keys_by_english: bool,
    /// Đoán dấu for this field, shared with copies that try keys; none leaves typing as it was.
    pub(crate) diacritics: Option<Arc<Diacritics>>,
    /// Set for the next key only, after a commit whose last word Đoán dấu fixed: Backspace then
    /// takes the fix back.
    fix_undoable: bool,
    /// Whether Backspace now would take back a fix made to the word before the last.
    earlier_fix_undoable: bool,
    /// Set for the next key only, after a commit whose word offers a fix for the word before.
    slip_offerable: bool,
    /// The last key committed a word, so the revert key may still change the run.
    revertable: bool,
    /// Which changed words the revert key puts back, or None for a key that does nothing.
    revert_scope: Option<RevertScope>,
    /// Whether the key being handled committed text.
    committed_now: bool,
    /// The text about to be committed is a macro's, which Đoán dấu never learns.
    commits_macro: bool,
    /// Whether the last word committed was a macro or another text put in its place.
    pub(crate) committed_macro: bool,
    /// That text is a chat abbreviation's, which Đoán dấu leaves as written.
    commits_abbreviation: bool,
    /// That text is a word picked from the suggestion box: left as written, but learned.
    commits_pick: bool,
    /// The word being typed was swiped: Some(true) when the user chose it, which counts as a pick;
    /// Some(false) leaves it as written and unlearned. Kept through the keys tapped into it.
    commits_swipe: Option<bool>,
    /// The word just swiped, which Backspace drops whole until the next key.
    swipe_shown: Option<String>,
    /// The last commit was a swiped word, chosen or not, which stays one when reopened.
    last_commit_swipe: Option<bool>,
    /// That text is a correction of a word typed over: guessed like the word the user typed in
    /// its place, but not by the keys of the word it replaced.
    commits_correction: bool,
    /// The chat abbreviation the last key expanded with a space, as typed.
    expanded_from: String,
    /// Whether that expansion was a correction learned from words typed over.
    pub(crate) expanded_correction: bool,
    /// A word Backspace reopened, until the next word is committed in its place.
    pub(crate) reopened_word: Option<String>,
    /// Đoán dấu's learning epoch when `reopened_word` was set: a forget since then counts nothing.
    reopened_since: u64,
    /// The word as its keys showed it when Backspace first went into it, until it is erased.
    erasing: Option<String>,
    /// Whether Backspace went into the word being typed, or text rebuilt it: either way its keys
    /// are no longer all typed ones.
    erase_seen: bool,
    /// The slip last erased whole before Space: reopened as it, a word is typed over by keys alone.
    erased_word: Option<String>,
    /// The single word the last commit held, which Backspace may reopen to type over.
    last_word: Option<String>,
    /// Whether words typed over are learned and corrected here: only where Backspace gives a
    /// correction back and a word is text for people, as for chat abbreviations.
    pub(crate) corrects: bool,
    /// Whether the field is a shell's command line: chat abbreviations expand only at Space there,
    /// and never those that are also commands.
    pub(crate) in_shell: bool,
    /// In an address bar or on a command line, a dot or a colon goes on (`barre.com`).
    pub(crate) dot_joins_words: bool,
    /// The dictionary that fixes slips of the keys on a command line; `None` leaves them.
    pub(crate) shell_fixing: Option<Arc<Mutex<timsen::Dictionary>>>,
    /// What the user taught, for learning and using words typed over on a command line.
    pub(crate) shell_learning: Option<Arc<Learning>>,
    /// The last words of the command line, so that a slip is weighed in its sentence.
    pub(crate) shell_context: Vec<String>,
    /// What the command line holds before the word being typed.
    line_end: LineEnd,
    /// The abbreviation the last commit expanded, until a key or a change of table ends the time
    /// Backspace can take it back.
    unjudged: String,
    /// A chat abbreviation taken back by Backspace: the open word stays as typed while it is this.
    taken_back: Option<String>,
    /// The one the last commit left as typed: taken back again, it stays so.
    left_as_typed: Option<String>,
    /// Whether a macro put the last text committed there: text taken back from it is still the
    /// macro's.
    last_commit_macro: bool,
    /// The same for a chat abbreviation.
    last_commit_abbreviation: bool,
    /// A field that has been a password or sensitive field, which never reaches Đoán dấu again.
    pub(crate) private_field: bool,
    /// Whether Đoán dấu also fixes a word it knows that differs from the one meant only in marks.
    pub(crate) fix_marks: bool,
    wide_fixing: bool,
    /// The margin a word the table knows is fixed by to a word a near touch would have typed.
    slip_margin: Option<f64>,
    /// The margin the word after one left as typed offers that fix by.
    slip_offer_margin: Option<f64>,
    /// Whether a slip that fixing leaves as typed offers the words it may be.
    slip_choosing: bool,
    /// Whether the suggestion box is on, kept for a Đoán dấu set after it.
    suggesting: bool,
    adds_marks: bool,
    /// The most words a phrase in the box may have; under 2 offers none.
    phrase_words: usize,
    offers_english: bool,
    offers_marks: bool,
    /// The words the suggestion box last showed, for a pick to take.
    suggested: Vec<String>,
    /// The word typed and the forget count when the box showed them, for a pick to check.
    suggested_for: (String, u64),
    bian_suggested_for: bian_keys::SuggestedFor,
    /// Learning as it was when the words BiAn has not learned yet were typed.
    bian_epoch: u64,
    /// What was typed before the last pick, for the next key only: Backspace brings it back.
    picked_from: Option<PickedFrom>,
    /// The word the last pick ended, with its learning epoch and where it stood toward a
    /// correction before and after the pick, put back with the pick.
    pick_replaced: Option<PickReplaced>,
    /// The choice just taken, until the next key.
    choice_counted: Option<CountedOver>,
}

/// Whether `end`, the key after a word or None for Enter or Tab, ends a chat word. A mark that
/// goes on into an address or a name (`ae@x`, `ko_x`, `ko/x`) leaves a chat abbreviation as
/// typed; the user's own macros expand at any mark.
fn ends_chat_word(end: Option<char>) -> bool {
    end.is_none_or(|key| " ,.!?;:()]}\"'*~|".contains(key))
}

#[derive(Clone)]
pub(crate) struct WordBefore {
    word: String,
    /// The word before it has Vietnamese marks, so a loanword here is in a Vietnamese sentence.
    after_vietnamese: bool,
    /// A Space was typed last, so a quote now opens.
    spaced: bool,
}

impl WordBefore {
    /// The word once `text` of Spaces, digits and quotes follows it; an opening quote parts it from
    /// the next word.
    fn then(mut self, text: &str) -> Option<WordBefore> {
        for c in text.chars() {
            if c == '“' || c == '"' && self.spaced {
                return None;
            }
            self.spaced = c == ' ';
        }
        Some(self)
    }
}

/// What was typed when a word was picked in its place.
#[derive(Clone)]
struct PickedFrom {
    typed: String,
    /// The keys, where the field showed them instead of the word.
    keys_shown: Option<String>,
    word_before: Option<WordBefore>,
    inside_sentence: bool,
    erased_words: bool,
    may_start_sentence: bool,
}

/// A reopened word a pick replaced: what Backspace right after the pick puts back.
#[derive(Clone)]
struct PickReplaced {
    since: u64,
    counted: CountedOver,
}

/// A word counted toward a correction, to put back when what counted it is undone.
#[derive(Clone)]
struct CountedOver {
    word: String,
    /// The learning epoch right after it counted: a forget or toggle since leaves the word alone.
    epoch: u64,
    before: diacritics::TypedOver,
    after: diacritics::TypedOver,
}

impl BambooEngine {
    pub fn new(
        input_method: InputMethod,
        dictionary: Arc<Dictionary>,
        macro_table: Arc<MacroTable>,
    ) -> Self {
        Self {
            bian: None,
            bian_change: None,
            bian_adds_missing_tone: true,
            bian_shows_early: true,
            bian_learns_words: true,
            bian_writes_y: false,
            bian_level: bian::shortcuts::BianLevel::default(),
            bian_layout: bian::layout::BianLayout::default(),
            bian_offers_words: false,
            bian_words: None,
            preeditor: Engine::with_config(input_method, default_config()),
            macro_table,
            shorthand: Arc::default(),
            dictionary,
            english_words: Arc::default(),
            keep_guard: Arc::default(),
            own_words: Arc::default(),
            retyping_kept: false,
            kept: None,
            unmarked: None,
            drop_kept_tail: false,
            drops_extra_keys: true,
            fix_misspellings: false,
            my_words: None,
            inside_sentence: false,
            quote_open: false,
            erased_words: false,
            may_start_sentence: false,
            fixing_typos: true,
            space_slip: space_slip::SpaceSlip::default(),
            last_typed: None,
            type_again: None,
            late_tone: None,
            last_late_tone: None,
            short_word_spelled_out: false,
            keys_guessed: false,
            rebuilt: None,
            taps: Vec::new(),
            slips_ahead: AheadSlot::default(),
            next_tap: None,
            tap_keys: String::new(),
            dropped_word: String::new(),
            tail_dropped_from: String::new(),
            without_stray_key: None,
            stray_keys: 0,
            auto_non_vn_restore: true,
            prefers_english: false,
            dd_free_style: true,
            macro_enabled: false,
            auto_capitalize_macro: false,
            spell_check_with_dicts: true,
            teencode: false,
            short_finals: false,
            short_onsets: false,
            field_holds_keys: false,
            settled_keys: 0,
            settled_word: String::new(),
            broken_short_word: None,
            kept_before_own: None,
            preedit_text: String::new(),
            commit_text: String::new(),
            output_charset: "Unicode".to_string(),
            time_format: "%H:%M".to_string(),
            date_format: "%d/%m/%Y".to_string(),
            keep_marks_until_next_key: false,
            keep_keys_until_next_key: false,
            syllable_meant: false,
            keys_by_context: false,
            keys_by_english: false,
            diacritics: None,
            fix_undoable: false,
            earlier_fix_undoable: false,
            slip_offerable: false,
            revertable: false,
            revert_scope: None,
            committed_now: false,
            commits_macro: false,
            committed_macro: false,
            commits_abbreviation: false,
            commits_pick: false,
            commits_swipe: None,
            swipe_shown: None,
            last_commit_swipe: None,
            commits_correction: false,
            expanded_from: String::new(),
            expanded_correction: false,
            reopened_word: None,
            reopened_since: 0,
            erasing: None,
            erase_seen: false,
            erased_word: None,
            last_word: None,
            word_before: None,
            corrects: false,
            in_shell: false,
            dot_joins_words: false,
            shell_fixing: None,
            shell_context: Vec::new(),
            line_end: LineEnd::default(),
            shell_learning: None,
            unjudged: String::new(),
            taken_back: None,
            left_as_typed: None,
            last_commit_macro: false,
            last_commit_abbreviation: false,
            private_field: false,
            fix_marks: false,
            wide_fixing: false,
            slip_margin: None,
            slip_offer_margin: None,
            slip_choosing: false,
            suggesting: false,
            adds_marks: true,
            phrase_words: 0,
            offers_english: false,
            offers_marks: false,
            suggested: Vec::new(),
            suggested_for: (String::new(), 0),
            bian_suggested_for: bian_keys::SuggestedFor::default(),
            bian_epoch: 0,
            picked_from: None,
            pick_replaced: None,
            choice_counted: None,
        }
    }

    /// The text the macro key `s` stands for, with the time and date filled in and in the case the
    /// key was typed in.
    pub(crate) fn expand_macro(&self, s: &str, macro_text: &str) -> String {
        let mut text = macro_text.to_string();
        for (placeholder, format) in [("$TIME", &self.time_format), ("$DATE", &self.date_format)] {
            if !format.is_empty() && text.contains(placeholder) {
                text = text.replace(placeholder, &format_time(format));
            }
        }
        if !self.auto_capitalize_macro {
            return text;
        }
        match LetterCase::of(s) {
            LetterCase::Capitals => text.to_uppercase(),
            LetterCase::Capitalized => capitalize_first(&text),
            LetterCase::Small | LetterCase::Mixed => text,
        }
    }

    /// What a macro key with symbols in it, as `>=` for ≥ or `g.h` for GitHub, expands to. The
    /// frontend replaces such a key once typed, since symbols end the word before the engine can
    /// look it up. Letters in it are ASCII, the keys as typed.
    pub fn symbol_macro_text(&self, key: &str) -> Option<String> {
        if self.bian_open().is_some() {
            return None;
        }
        let symbols = key.chars().any(|c| c.is_ascii_punctuation())
            && key
                .chars()
                .all(|c| c.is_ascii_punctuation() || c.is_ascii_alphanumeric());
        let text = self
            .macro_table
            .get(key)
            .filter(|_| self.expands_macros() && symbols)?;
        Some(self.encode_text(&self.expand_macro(key, text)))
    }

    /// A password is typed as it is, whatever it spells.
    pub(crate) fn expands_macros(&self) -> bool {
        self.macro_enabled && !self.private_field
    }

    fn is_own_macro(&self, word: &str) -> bool {
        self.expands_macros() && self.macro_table.get(word).is_some()
    }

    /// What the chat abbreviation `word` stands for. One in capitals is a name of its own, as KO is.
    fn abbreviation_text(&self, word: &str) -> Option<String> {
        if self.in_shell && SHELL_COMMANDS.contains(&word.to_lowercase().as_str()) {
            return None;
        }
        let text = self.shorthand.get(word)?;
        self.with_case_of(word, text.to_string())
    }

    /// Whether the user added `word`, in lowercase. A dictionary saved before a misspelt word was
    /// dropped from the built-in one still has it (`viêc`), so there only words without marks count.
    fn is_own_word(&self, word: &str) -> bool {
        self.own_words.contains(word)
            || !has_any_vietnamese_rune(word)
                && self.dictionary.contains(word)
                && !offered::is_built_in(word)
    }

    /// Whether `word` is a chat abbreviation the user keeps as typed, which shows as the table
    /// writes it (đky). A macro of the user's own on the keys typed comes first.
    fn kept_abbreviation(&self, word: &str) -> bool {
        !self.is_own_macro(&self.raw_text()) && self.kept_spelling(word)
    }

    /// Whether `word`, as shown, is a chat abbreviation the user keeps as typed. One in capitals
    /// may be a name of its own, as for expansion.
    fn kept_spelling(&self, word: &str) -> bool {
        LetterCase::of(word).is_ordinary() && self.shorthand.keeps(word)
    }

    /// What the user typed over `word` with often enough. One in capitals is left alone.
    fn correction_text(&self, word: &str) -> Option<String> {
        // Backspace gives a correction back by rebuilding the word, which only Unicode allows.
        if self.private_field
            || !self.corrects
            || self.output_charset != "Unicode"
            || self.taken_back.as_deref() == Some(word)
        {
            return None;
        }
        let text = self.diacritics.as_ref()?.correction(word)?;
        self.with_case_of(word, text)
    }

    /// The correction learned for `word` on a command line: only one with marks, as no command has
    /// them.
    fn shell_correction_text(&self, word: &str) -> Option<String> {
        if !self.in_shell || self.private_field || self.output_charset != "Unicode" {
            return None;
        }
        if self.taken_back.as_deref() == Some(word)
            || self.line_end.may_join()
            || SHELL_COMMANDS.contains(&word.to_lowercase().as_str())
        {
            return None;
        }
        let text = self
            .shell_learning
            .as_ref()?
            .correction(&word.to_lowercase())?;
        (without_diacritics(&text) != text)
            .then(|| self.with_case_of(word, text))
            .flatten()
    }

    fn with_case_of(&self, word: &str, text: String) -> Option<String> {
        match LetterCase::of(word) {
            LetterCase::Small => Some(text),
            LetterCase::Capitalized => Some(capitalize_first(&text)),
            LetterCase::Capitals | LetterCase::Mixed => None,
        }
    }

    /// Whether `word`, reopened and typed over, may have been a typo: not an English word, one
    /// kept as typed or a chat abbreviation, and not in capitals, which may be a name of its own.
    fn may_be_corrected(&self, word: &str) -> bool {
        let lower = word.to_lowercase();
        LetterCase::of(word).is_ordinary()
            && !self.english_words.contains(&lower)
            && !self.keep_guard.contains(&lower)
            && self.shorthand.get(word).is_none()
            && !self.shorthand.keeps(word)
    }

    /// What `word` expands to, and what made it. The user's own entry comes first.
    /// What `word` expands to when `end` ends it: the key typed after it, or None for Enter or
    /// Tab.
    fn expansion_of(&self, word: &str, end: Option<char>) -> Option<(String, Expansion)> {
        if self.expands_macros()
            && let Some(text) = self.macro_table.get(word)
        {
            return Some((self.expand_macro(word, text), Expansion::Macro));
        }
        // On a command line, punctuation, Tab and Enter belong to the command.
        if self.taken_back.as_deref() == Some(word)
            || self.in_shell && (self.line_end.joins() || end != Some(' '))
            || !ends_chat_word(end)
        {
            return None;
        }
        Some((self.abbreviation_text(word)?, Expansion::Abbreviation))
    }

    /// What `word` expands to when Enter or Tab ends it.
    fn macro_for(&self, word: &str) -> Option<String> {
        self.expansion_of(word, None).map(|(text, _)| text)
    }

    /// What the word being typed expands to when Enter or Tab ends it.
    fn get_macro_text(&self) -> Option<String> {
        self.macro_for(&self.macro_word())
    }

    /// The text of the user's own macro that the word being typed is a key of.
    fn typed_macro_text(&self) -> Option<String> {
        let shown = self.macro_word();
        let word = (self.typed_macro_key(&shown))
            .filter(|_| self.is_rebuilt_word_with_digits())
            .unwrap_or(shown);
        match self.expansion_of(&word, None)? {
            (text, Expansion::Macro) => Some(text),
            _ => None,
        }
    }

    fn word_facts(&self) -> WordFacts<'_> {
        WordFacts {
            engine: &self.preeditor,
            lower: OnceCell::new(),
            vietnamese_prefix: OnceCell::new(),
        }
    }

    /// Whether the word being typed can no longer become Vietnamese, so that its keys show instead.
    /// `check_vn_rune` asks only for a word that shows otherwise than its keys.
    fn should_fallback_to_english(&self, check_vn_rune: bool, word: &WordFacts) -> bool {
        if !self.auto_non_vn_restore {
            return false;
        }
        let syllable = word.lower();
        if syllable.is_empty()
            || self.dd_free_style && may_be_dd_abbreviation(syllable)
            || check_vn_rune && !has_any_vietnamese_rune(syllable)
        {
            return false;
        }
        // Reading the last word and the dictionary costs most, so they come last.
        !word.is_vietnamese_prefix()
            && !self.is_own_macro(&self.last_spaced_word())
            && !self.starts_dictionary_name(syllable)
    }

    fn keys_spell_english_over_syllable(&self) -> bool {
        self.english_over_syllable(&self.raw_text(), &self.shown_as_composed())
    }

    /// Whether the keys `typed`, which compose `composed`, are kept as English.
    fn english_over_syllable(&self, typed: &str, composed: &str) -> bool {
        let keys = typed.to_lowercase();
        let listed = |list: &str| list.lines().any(|english| english == keys);
        let over = listed(ENGLISH_OVER_SYLLABLES) && !self.follows_word(&keys, asks_for_syllable);
        let syllable_first = over && !self.prefers_english && syllable_in_use(&keys);
        // Keyboards capitalize the first word of a sentence themselves.
        let capital_marks_name = self.inside_sentence
            && !self.may_start_sentence
            && LetterCase::of(typed) == LetterCase::Capitalized;
        self.auto_non_vn_restore
            && !self.syllable_meant
            && (over && !syllable_first
                || capital_marks_name && listed(NAMES_OVER_SYLLABLES)
                || (syllable_first || listed(ENGLISH_AFTER_ENGLISH))
                    && (self.is_own_macro(&keys)
                        || self.follows_english_word(&keys)
                        || self.follows_word(&keys, asks_for_english)))
            && !self.is_own_macro(composed)
            && !self.words_before_ask_for_syllable(composed, &keys)
    }

    fn follows_english_word(&self, keys: &str) -> bool {
        (self.word_before.as_ref()).is_some_and(|before| {
            let word = before.word.to_lowercase();
            let particle = before.after_vietnamese
                && PARTICLES.contains(&keys)
                && EVERYDAY_LOANWORDS.contains(&word.as_str());
            // A word that spells no syllable, as the name Windows, is foreign too.
            // So is an acronym, unless all is typed in capitals. A capital also tells a name from
            // Vietnamese typed without marks.
            let capitals = before.word.chars().filter(|c| c.is_uppercase()).count();
            let acronym = capitals > 1 && !self.raw_text().chars().any(char::is_uppercase);
            let foreign = ENGLISH_SURE.contains(&word)
                || syllable_in_use(keys)
                    && !has_any_vietnamese_rune(&word)
                    && (acronym
                        || misspells_syllable(&word)
                            && (capitals > 0
                                || self.english_words.contains(&word)
                                || !spells_unmarked_syllable(&word)));
            !particle && foreign
        })
    }

    /// Whether `asks`, one of the tables of word_before.rs, lists the word before `keys`.
    fn follows_word(&self, keys: &str, asks: fn(&str, &str) -> bool) -> bool {
        (self.word_before.as_ref()).is_some_and(|before| asks(keys, &before.word.to_lowercase()))
    }

    /// Whether the keys spell an English word as well as a syllable, whichever the field shows.
    fn keys_spell_either(&self) -> bool {
        let keys = self.raw_text().to_lowercase();
        [ENGLISH_OVER_SYLLABLES, ENGLISH_AFTER_ENGLISH]
            .iter()
            .any(|list| list.lines().any(|english| english == keys))
    }

    fn words_before_ask_for_syllable(&self, composed: &str, keys: &str) -> bool {
        // The table counts Vietnamese text, so it knows nothing of what follows an English word.
        !self.private_field
            && !self.follows_english_word(keys)
            && (self.diacritics.as_ref()).is_some_and(|d| d.syllable_follows(composed, keys))
    }

    /// Names such as plông and xtiêng start with letters no Vietnamese rule allows, so only the
    /// dictionary, which checks them when the word ends, can keep them Vietnamese. Without an
    /// English list to keep draw and broom English, the rules decide alone.
    fn starts_dictionary_name(&self, vn_seq: &str) -> bool {
        self.spell_check_with_dicts
            && !self.english_words.is_empty()
            && self.dictionary.starts_word(vn_seq)
    }

    /// Keys that start both an English word and such a name show as typed, so draw stays draw
    /// until drawng makes drăng; the keys are still composed to get there.
    /// Abbreviations such as đs have no vowel and keep their đ, as dd_free_style does.
    fn keys_start_english_over_name(&self, word: &WordFacts) -> bool {
        let vn_seq = word.lower();
        // After a Backspace the app still shows the name, so the keys show as typed again only
        // from the next key.
        self.auto_non_vn_restore
            && !self.keep_marks_until_next_key
            && !word.is_vietnamese_prefix()
            && has_any_vietnamese_vowel(vn_seq)
            && self.starts_dictionary_name(vn_seq)
            && self
                .english_words
                .starts_word(&self.raw_text().to_lowercase())
    }

    /// A syllable valid by the spelling rules alone, such as `roé` from `rose`, still shows as
    /// typed once no dictionary word can start with it (#613).
    fn starts_no_dictionary_word(&self, word: &WordFacts) -> bool {
        let vn_seq = word.lower();
        self.auto_non_vn_restore
            && !self.keep_marks_until_next_key
            && self.spell_check_with_dicts
            && !self.dictionary.is_empty()
            && word.is_vietnamese_prefix()
            && !self.is_own_macro(&self.last_spaced_word())
            && !(self.dd_free_style && vn_seq.contains('đ'))
            && has_any_vietnamese_rune(vn_seq)
            && !self.dictionary.starts_word(vn_seq)
            && !self.starts_kept_misspelling(vn_seq)
            && !self.learned().is_some_and(|d| d.learned_new_starts(vn_seq))
            && self.keys_compose_word()
    }

    /// Whether the dictionary holds `syllable`, or typing taught it: slang picked from the box
    /// (`nhịnh`) is spelled with its marks from then on.
    fn knows_syllable(&self, syllable: &str) -> bool {
        self.dictionary.contains(syllable)
            || self.learned().is_some_and(|d| d.learned_new(syllable))
    }

    /// What typing taught, where it counts.
    fn learned(&self) -> Option<&Diacritics> {
        (self.diacritics.as_deref()).filter(|_| !self.keys_win())
    }

    /// Whether only a dictionary word may change the keys: in a private field, so a password is
    /// typed as its keys, and for keys that spell a listed English word or the user's own macro.
    fn keys_win(&self) -> bool {
        let raw = self.raw_text();
        // Digits the input method types no mark with sit outside the word, as in `2pins2`.
        let method = self.preeditor.input_method();
        let mark_keys = method.keys();
        let keys = raw.trim_matches(|c: char| c.is_ascii_digit() && !mark_keys.contains(&c));
        self.private_field
            || self.english_words.contains(&keys.to_lowercase())
            || self.is_own_macro(&raw)
    }

    fn get_processed_string(&self, options: OutputOptions) -> String {
        self.preeditor.get_processed_str(options)
    }

    /// The text typed since the last space. The crate's punctuation mode reads only the active
    /// syllable, which a digit or symbol has already committed: macro keys like `123` need this.
    /// The text a macro is looked up by: a kept word, or keys shown as typed, as shown, since the
    /// keys no longer compose what the user sees.
    fn macro_word(&self) -> String {
        let shown = self.get_preedit_string();
        if self.kept.is_some()
            || self.keys_by_context
            || shown == self.raw_text()
            || self.is_rebuilt_word_with_digits()
        {
            return shown;
        }
        if let Some(word) = self.short_word() {
            return word.text;
        }
        self.last_spaced_word()
    }

    /// The keys of the word that ends, shown as `word`, when they are a macro key of the user's and
    /// count for it: the field shows them, or would with the restore on (`tysm` shown as `tým`).
    fn typed_macro_key(&self, word: &str) -> Option<String> {
        let keys = self.raw_text();
        let typed = keys.rsplit(' ').next().unwrap_or_default();
        let counts = || {
            self.field_holds_keys
                || typed.contains(|c: char| c.is_ascii_digit())
                    && self.is_rebuilt_word_with_digits()
                    && !self.is_own_macro(word)
                || !self.auto_non_vn_restore
                    && !self.is_own_macro(word)
                    && self.spells_no_vietnamese()
        };
        (self.is_own_macro(typed) && counts()).then(|| typed.to_string())
    }

    /// Whether the word is no syllable, or one that no word begins with (`brìe`).
    fn spells_no_vietnamese(&self) -> bool {
        let word = self.word_facts();
        !word.is_vietnamese_prefix()
            || self.spell_check_with_dicts
                && !self.dictionary.is_empty()
                && !self.dictionary.starts_word(word.lower())
                && !(self.learned()).is_some_and(|d| d.learned_new_starts(word.lower()))
    }

    fn last_spaced_word(&self) -> String {
        let full = self.get_processed_string(OutputOptions::FULL_TEXT);
        full.rsplit(' ').next().unwrap_or_default().to_string()
    }

    /// The syllable being typed as composed and as its keys: a number before it is no part of it.
    pub(crate) fn word_and_keys(&self) -> (String, String) {
        // VNI keeps such digits in the syllable; a digit before any letter types no mark.
        let digits = |text: String| {
            text.trim_start_matches(|c: char| c.is_ascii_digit())
                .to_owned()
        };
        if self.short_word().is_some() {
            let (typed, keys) = self.word_in_full();
            return (typed, keys.to_lowercase());
        }
        let typed = digits(self.get_processed_string(OutputOptions::NONE));
        let keys = digits(self.get_processed_string(OutputOptions::RAW));
        (typed, keys.to_lowercase())
    }

    /// Keeps the touch of the key just typed in line with the keys of the word. Touches are
    /// dropped when the keys change other than at their end, as Backspace keeping a tone key does.
    fn note_tap(&mut self) {
        let tap = self.next_tap.take();
        if tap.is_none() && self.taps.is_empty() {
            return;
        }
        let keys = self.raw_text();
        let len = keys.chars().count();
        if self.taps.is_empty()
            || keys
                .strip_prefix(self.tap_keys.as_str())
                .is_some_and(|k| k.chars().count() == 1)
        {
            self.taps.resize(len.saturating_sub(1), None);
            self.taps.push(tap);
        } else if self.tap_keys.starts_with(&keys) {
            self.taps.truncate(len);
        } else {
            self.taps.clear();
        }
        self.tap_keys = keys;
    }

    /// The word is done or replaced; the key being typed keeps its touch for the next word.
    fn forget_taps(&mut self) {
        self.taps.clear();
        self.tap_keys.clear();
    }

    pub(crate) fn raw_text(&self) -> String {
        if let Some(bian) = self.bian_open() {
            return bian.keys().to_owned();
        }
        self.get_processed_string(OutputOptions::RAW | OutputOptions::FULL_TEXT)
    }

    /// The word the keys compose, even while it shows as typed; empty when the spelling rules
    /// reject it.
    pub(crate) fn composed_text(&self) -> String {
        if self.bian_open().is_some() {
            return self.preedit_text.trim_start().to_owned();
        }
        if let Some(word) = self.short_word() {
            return self.encode_text(&word.text);
        }
        // The spelling rules reject much of what teencode writes (`wá`, `áh`).
        if let Some(word) = self.teencode_word_over_english() {
            return self.encode_text(&word);
        }
        if !self.preeditor.is_vietnamese_prefix() {
            return String::new();
        }
        self.encode_text(&self.get_processed_string(OutputOptions::FULL_TEXT))
    }

    /// A digit shows the word before it is not Vietnamese as well as a space does.
    fn word_before_digits_is_english(&self) -> bool {
        !self.keep_marks_until_next_key
            && self
                .get_processed_string(OutputOptions::LOWER_CASE)
                .is_empty()
            && !self.is_own_macro(&self.last_spaced_word())
            && has_any_vietnamese_rune(&self.shown_as_composed())
            && self.must_fallback_to_english()
    }

    fn shown_as_composed(&self) -> String {
        self.get_processed_string(OutputOptions::PUNCTUATION_MODE | OutputOptions::FULL_TEXT)
    }

    pub(crate) fn get_preedit_string(&self) -> String {
        if self.keys_by_context {
            return self.raw_text();
        }
        self.shown_by_rules()
    }

    /// The word as the rules show it, whatever the words before it.
    fn shown_by_rules(&self) -> String {
        #[cfg(test)]
        SHOWN_BY_RULES_RUNS.with(|n| n.set(n.get() + 1));
        if let Some(kept) = &self.kept {
            let tail: String = self.raw_text().chars().skip(kept.keys).collect();
            return format!("{}{tail}", kept.shown);
        }
        if let Some(word) = self.short_word() {
            return word.text;
        }
        if let Some(word) = self.teencode_word() {
            return word;
        }
        let word = self.word_facts();
        // A chat abbreviation shows as its letters, while the keys after it compose as without it.
        let spaced = self.last_spaced_word();
        let abbreviation =
            self.abbreviation_text(&spaced).is_some() || self.kept_abbreviation(&spaced);
        let as_typed = self.keep_keys_until_next_key
            || self.keys_spell_english_over_syllable()
            || self.keys_start_english_over_name(&word)
            || !abbreviation
                && (self.should_fallback_to_english(true, &word)
                    || self.starts_no_dictionary_word(&word)
                    || self.word_before_digits_is_english());
        // Keys such as `aaaf` compose no mark to restore, yet still stretch à.
        if (as_typed || (self.auto_non_vn_restore && !word.is_vietnamese_prefix()))
            && let Some(word) = self.elongated_word()
        {
            return word;
        }
        if as_typed {
            return (self.rebuilt_word_with_digits()).unwrap_or_else(|| self.raw_text());
        }
        self.shown_as_composed()
    }

    /// How many characters the word shows.
    fn rune_count(&self) -> usize {
        self.get_preedit_string().chars().count()
    }

    /// How the crate is to read the next key: plainly once the word can not be Vietnamese.
    fn get_bamboo_input_mode(&self) -> Mode {
        if self.should_fallback_to_english(false, &self.word_facts()) {
            Mode::English
        } else {
            Mode::Vietnamese
        }
    }

    /// The key that Caps Lock makes of a bracket typing ơ or ư, which the system leaves as it is;
    /// any other key stays.
    pub(crate) fn to_upper(&self, key: char) -> char {
        let shifted = match key {
            '[' => '{',
            '{' => '[',
            ']' => '}',
            '}' => ']',
            _ => return key,
        };
        if self.preeditor.can_process_key(key) {
            shifted
        } else {
            key
        }
    }

    /// Whether the word, ended here, is no Vietnamese one, so that its keys come back.
    pub(crate) fn must_fallback_to_english(&self) -> bool {
        if !self.auto_non_vn_restore {
            return false;
        }
        if self.syllable_is_empty() {
            return (self.syllable_before_digits())
                .is_some_and(|syllable| self.syllable_must_fallback(&syllable));
        }
        self.syllable_must_fallback(&self.preeditor)
    }

    /// The syllable the keys compose by the spelling rules when only the dictionary keeps it as
    /// keys (`nhinhj` for nhịnh, which the dictionary lacks): the box offers it for the user to
    /// choose. None for keys that spell a listed English or kept word.
    pub(crate) fn rule_spelling(&self) -> Option<String> {
        if !self.spell_check_with_dicts || self.kept.is_some() || !self.must_fallback_to_english() {
            return None;
        }
        let keys = self.raw_text().to_lowercase();
        if self.english_words.contains(&keys) || self.keep_guard.contains(&keys) {
            return None;
        }
        let composed = self.preeditor.get_processed_str(OutputOptions::FULL_TEXT);
        (self.preeditor.is_vietnamese_word() && has_any_vietnamese_rune(&composed))
            .then(|| self.encode_text(&composed))
    }

    /// Whether `syllable`, ended here, goes back to its keys.
    fn syllable_must_fallback(&self, syllable: &Engine) -> bool {
        let text = syllable.get_processed_str(OutputOptions::LOWER_CASE);
        if text.is_empty() || self.dd_free_style && text.contains('đ') {
            return false;
        }
        let kept = || self.spell_check_with_dicts && self.is_kept_misspelling(&text);
        !self.is_known_word(syllable) && !kept()
    }

    /// Whether no syllable is being typed: nothing yet, or a digit or symbol closed the last one.
    fn syllable_is_empty(&self) -> bool {
        (self.preeditor.get_processed_str_cow(OutputOptions::NONE)).is_empty()
    }

    /// With macros on, digits stay in the word, but the crate has already committed the syllable
    /// before them, so it is typed again on its own to be checked.
    fn syllable_before_digits(&self) -> Option<Engine> {
        let raw = self.raw_text();
        let letters = raw.trim_end_matches(|c: char| c.is_ascii_digit());
        if letters.is_empty() || letters.len() == raw.len() {
            return None;
        }
        Some(self.typed_alone(letters.chars()))
    }

    /// `keys` typed in Vietnamese on a new engine with the same input method and settings.
    fn typed_alone(&self, keys: impl IntoIterator<Item = char>) -> Engine {
        let mut engine = Engine::with_config(
            self.preeditor.input_method().clone(),
            self.preeditor.config(),
        );
        for key in keys {
            engine.process_key(key, Mode::Vietnamese);
        }
        engine
    }

    /// The word asked for by a second tone typed after the final consonant (`dduoxwcj` for
    /// "được"). The crate can't move a tone onto a word that has its final, so the keys are
    /// typed again without the first tone.
    fn retoned_word(&self) -> Option<String> {
        let raw = self.raw_text();
        let word = self.retoned_word_of(&raw)?;
        let listed = ENGLISH_RETONE_LOOKALIKES
            .lines()
            .any(|english| english.eq_ignore_ascii_case(&raw));
        (!listed).then_some(word)
    }

    fn retoned_word_of(&self, raw: &str) -> Option<String> {
        if !self.auto_non_vn_restore || !self.preeditor.config().free_tone_marking {
            return None;
        }
        let keys: Vec<char> = raw.chars().collect();
        let tone_keys = self.preeditor.input_method().tone_keys();
        let is_tone = |key: &char| tone_keys.contains(&key.to_ascii_lowercase());
        let (new_tone, rest) = keys.split_last()?;
        let old = rest.iter().rposition(is_tone)?;
        // The same tone key twice removes the tone, as in `hists` for "hits".
        if !is_tone(new_tone) || keys[old].eq_ignore_ascii_case(new_tone) {
            return None;
        }
        // A committed part, such as the syllable before a digit, can't be typed again.
        if self.get_processed_string(OutputOptions::RAW) != raw
            || self.is_known_word(&self.preeditor)
        {
            return None;
        }
        let shown = |keys: &[char]| {
            without_tones(
                &self
                    .typed_alone(keys.iter().copied())
                    .get_processed_str(OutputOptions::LOWER_CASE),
            )
        };
        let (before, tones) = shown(&keys[..old]);
        let with_old = shown(&keys[..=old]);
        // The old tone either went on the vowel or, typed right after the final, stayed a letter.
        let placed = with_old == (before.clone(), 1);
        let after_final = old + 2 == keys.len()
            && with_old == (format!("{before}{}", keys[old].to_lowercase()), 0);
        if tones != 0 || !has_any_vietnamese_vowel(&before) || !(placed || after_final) {
            return None;
        }
        let mut word_keys = keys.clone();
        word_keys.remove(old);
        // Only the final and keys that mark a vowel (`w`, the second `a` of `aa`, `7`) may come
        // after the vowel, so they add no vowel.
        let (stem, _) = shown(&word_keys[..word_keys.len() - 1]);
        if vowel_count(&stem) != vowel_count(&before)
            || !FINAL_CONSONANTS.iter().any(|f| stem.ends_with(f))
        {
            return None;
        }
        // The dictionary decides even with spell checking off, where any valid syllable would do
        // and English words like `ports` would turn into one.
        let word = self.typed_alone(word_keys);
        let text = word.get_processed_str(OutputOptions::NONE);
        (word.is_vietnamese_word() && self.dictionary.contains(&text)).then_some(text)
    }

    /// Whether `word` is a Vietnamese one: by the dictionary, or by the spelling rules alone while
    /// checking with dictionaries is off.
    fn is_known_word(&self, word: &Engine) -> bool {
        if self.spell_check_with_dicts {
            self.knows_syllable(&word.get_processed_str(OutputOptions::LOWER_CASE))
        } else {
            word.is_vietnamese_word()
        }
    }

    /// The word asked for by a syllable typed without the ê, â, ơ or ư its rime always has
    /// (`tienf` for "tiền").
    fn auto_marked_word(&self) -> Option<String> {
        let raw = self.raw_text();
        let lower = raw.to_lowercase();
        if ENGLISH_MARK_LOOKALIKES
            .lines()
            .any(|english| english == lower)
        {
            return None;
        }
        self.auto_marked_word_of(&raw)
    }

    fn auto_marked_word_of(&self, raw: &str) -> Option<String> {
        if !self.auto_non_vn_restore || !self.preeditor.config().free_tone_marking {
            return None;
        }
        // Digits and symbols are tone keys in VNI and VIQR, where they also end sentences.
        let tone_keys = self.preeditor.input_method().tone_keys();
        let is_tone = |k: &char| tone_keys.contains(&k.to_ascii_lowercase());
        let tone_key = raw.chars().rev().find(is_tone)?;
        let composed = self.get_processed_string(OutputOptions::LOWER_CASE);
        // The dictionary decides even with spell checking off, where luạn is a valid syllable.
        if !"sfrxj".contains(tone_key.to_ascii_lowercase())
            || !raw.is_ascii()
            || self.get_processed_string(OutputOptions::RAW) != raw
            || self.dictionary.contains(&composed)
        {
            return None;
        }
        let (plain, tones) = without_tones(&composed);
        if tones != 1 {
            return None;
        }
        let (onset, bare, marked) = ONSETS.iter().find_map(|onset| {
            let rime = plain.strip_prefix(onset)?;
            let (bare, marked) = MARKED_RIMES.iter().find(|(bare, _)| *bare == rime)?;
            Some((*onset, *bare, *marked))
        })?;
        // The rime's vowels typed in one run keep `use` and `user` from turning into uế and uể.
        let onset_keys = onset.replace('đ', "dd");
        let nucleus: String = bare.chars().take_while(|c| "aeiouy".contains(*c)).collect();
        let lower = raw.to_lowercase();
        let rest = lower.strip_prefix(&onset_keys)?;
        // A second tone key after the onset, as in `Hersch`, is more likely English.
        if !rest.starts_with(&nucleus) || rest.chars().filter(is_tone).count() != 1 {
            return None;
        }
        let word = self.typed_alone(keys_with_mark(raw, onset_keys.len(), bare, marked)?);
        let text = word.get_processed_str(OutputOptions::NONE);
        let lower = text.to_lowercase();
        (without_tones(&lower).0 == format!("{onset}{marked}") && self.dictionary.contains(&lower))
            .then_some(text)
    }

    /// The word asked for by a tone typed after a final the rules reject (`peks` for "pék"): the
    /// crate puts a late tone only on rimes it knows, so the tone key stays a letter.
    fn late_tone_word(&self) -> Option<String> {
        let raw = self.raw_text();
        let word = self.late_tone_word_of(&raw)?;
        let lower = raw.to_lowercase();
        let listed = ENGLISH_RETONE_LOOKALIKES
            .lines()
            .any(|english| english == lower);
        (!listed).then_some(word)
    }

    fn late_tone_word_of(&self, raw: &str) -> Option<String> {
        if !self.auto_non_vn_restore || !self.preeditor.config().free_tone_marking {
            return None;
        }
        let keys: Vec<char> = raw.chars().collect();
        let (tone, rest) = keys.split_last()?;
        let tone_keys = self.preeditor.input_method().tone_keys();
        if !tone_keys.contains(&tone.to_ascii_lowercase())
            || self.tone_count() != 0
            || self.get_processed_string(OutputOptions::RAW) != raw
        {
            return None;
        }
        let composed = self.get_processed_string(OutputOptions::LOWER_CASE);
        let stem = composed.strip_suffix(tone.to_ascii_lowercase())?;
        if !has_any_vietnamese_vowel(stem) || self.english_words.contains(&raw.to_lowercase()) {
            return None;
        }
        // A tone already on the keys before means the last key undid it, as in `hursts`.
        let before = self.typed_alone(rest.iter().copied());
        if without_tones(&before.get_processed_str(OutputOptions::LOWER_CASE)).1 != 0 {
            return None;
        }
        // Only the final can follow the vowel, so the tone moves back over consonants alone.
        (1..rest.len())
            .rev()
            .take_while(|&at| !"aeiouy".contains(rest[at].to_ascii_lowercase()))
            .find_map(|at| {
                let mut moved = rest.to_vec();
                moved.insert(at, *tone);
                let word = self.typed_alone(moved);
                let text = word.get_processed_str(OutputOptions::NONE);
                let lower = text.to_lowercase();
                (without_tones(&lower) == (stem.to_string(), 1) && self.dictionary.contains(&lower))
                    .then_some(text)
            })
    }

    fn lost_a_letter_of_listed_word(&self, shown: &str, end: Option<char>) -> bool {
        if !self.auto_non_vn_restore || !shown.is_ascii() {
            return false;
        }
        let raw = self.raw_text();
        if raw == shown {
            return false;
        }
        // A digit VNI took as a mark is no letter Telex dropped.
        let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
        if digits(&raw) != digits(shown) {
            return false;
        }
        // With macros on, a digit stays in the word instead of ending it.
        let letters = raw.trim_end_matches(|c: char| c.is_ascii_digit());
        let lower = letters.to_ascii_lowercase();
        let listed = |words: &str| words.lines().any(|word| word == lower);
        // A kept word was meant as typed, though Telex reads its doubled key as an undone tone.
        // Yet doubling the tone key is how to type `is` while `is` gives í.
        let shown = shown.to_lowercase();
        let undoes_syllable = !self.prefers_english
            && lower.len() == shown.len() + 1
            && lower.starts_with(&shown)
            && syllable_in_use(&shown)
            && !self.own_words.contains(&lower);
        let goes_on_in_address = matches!(end, Some('.' | ':')) && self.dot_joins_words;
        // A password keeps every key, as does an address or a name (`barre@x`, `barre123`).
        let undoes_common_word = !self.private_field
            && ends_chat_word(end)
            && !goes_on_in_address
            && !raw.ends_with(|c: char| c.is_ascii_digit())
            && listed(KEPT_WORDS_UNDOUBLED)
            && !self.is_own_word(&lower)
            && !(self.my_words.as_ref()).is_some_and(|mine| mine.has_own_word(&lower));
        let kept = self.keep_guard.contains(&lower) && !undoes_syllable && !undoes_common_word;
        (listed(ENGLISH_WORDS) || listed(ENGLISH_WORDS_DOUBLED) || kept)
            && !(letters.starts_with(|c: char| c.is_ascii_uppercase())
                && listed(WORDS_SHORTER_WHEN_CAPITALIZED))
    }

    fn tone_count(&self) -> usize {
        without_tones(&self.get_processed_string(OutputOptions::LOWER_CASE)).1
    }

    /// Keys shown as typed only because they start an English word end as the name they spell.
    fn finished_name(&self) -> Option<String> {
        if !self.keys_start_english_over_name(&self.word_facts())
            || self.english_words.contains(&self.raw_text().to_lowercase())
        {
            return None;
        }
        let composed = self.shown_as_composed();
        self.dictionary.contains(&composed).then_some(composed)
    }

    fn text_of_finished_word(&self) -> String {
        let shown = self.get_preedit_string();
        if self.kept.is_some() {
            return shown;
        }
        if self.lost_a_letter_of_listed_word(&shown, None) {
            self.raw_text()
        } else {
            shown
        }
    }

    /// Ends the word in the crate's engine, which took the last key as a letter.
    fn break_after_appended_key(&mut self) {
        self.preeditor.remove_last_output_char();
        self.preeditor.process_key(' ', Mode::English);
    }

    /// What the word shows after `key`, which types a letter of its own (`[` for ơ), and whether
    /// the key ended it as a plain bracket does. `old_text` is what showed before.
    fn appending_key_text(&mut self, key: char, old_text: &str) -> (String, bool) {
        let composed = self.get_processed_string(OutputOptions::NONE);
        let (text, ends_word) = if composed.ends_with(key) {
            // Typed twice, or where it types no letter.
            let text = self.get_preedit_string();
            let ends_word = text.ends_with(is_word_break_symbol);
            (text, ends_word)
        } else if self.raw_text().ends_with(key) && self.letter_shows_as_key() {
            (format!("{old_text}{key}"), is_word_break_symbol(key))
        } else {
            (self.get_preedit_string(), false)
        };
        if ends_word {
            self.break_after_appended_key();
        }
        (text, ends_word)
    }

    /// Whether the letter a bracket typed makes the word one that shows its keys.
    fn letter_shows_as_key(&self) -> bool {
        let word = self.word_facts();
        self.should_fallback_to_english(true, &word)
            || self.keys_start_english_over_name(&word)
            || self.starts_no_dictionary_word(&word)
    }

    /// A key that ends the syllable, such as a digit, keeps a non-Vietnamese syllable as typed.
    /// Returns whether it did.
    fn restore_syllable_before(&mut self, key: char) -> bool {
        let restores = !self.preeditor.can_process_key(key)
            && self.should_fallback_to_english(true, &self.word_facts());
        if restores {
            self.preeditor
                .restore_last_word_as(LastWordForm::RawKeystrokes);
        }
        restores
    }

    /// `shown` is the word as it shows before `key`, when the caller already has it.
    fn composing_key_text(
        &mut self,
        mut key: char,
        state: u32,
        old_text: &str,
        shown: Option<&str>,
    ) -> KeyText {
        if !self.preeditor.can_process_key(key) {
            self.finish_short_word();
        }
        self.note_change_to_rebuilt_word(key);
        let restored = self.restore_syllable_before(key);
        if state & LOCK_MASK != 0 {
            key = self.to_upper(key);
        }
        let mode = self.get_bamboo_input_mode();
        // A second s after grá or roé would undo its tone and drop a letter of grass or roses,
        // while z typed to remove the tone has not been typed before.
        let word = self.word_facts();
        let repeated = (self.keys_start_english_over_name(&word)
            || self.starts_no_dictionary_word(&word))
            && self
                .raw_text()
                .chars()
                .any(|c| c.eq_ignore_ascii_case(&key));
        let tones = if repeated { self.tone_count() } else { 0 };
        let shown_before = match shown {
            Some(shown) if !restored => shown.to_owned(),
            _ => self.get_preedit_string(),
        };
        // A doubled key that undid a mark, as the third o of booo does, left fewer letters than
        // keys; showing all the keys again would bring the dropped letter back.
        let undid_mark = shown_before != self.raw_text() && !has_any_vietnamese_rune(&shown_before);
        self.preeditor.process_key(key, mode);
        // Undoing the tone can reach a macro, as it does for a Vietnamese word.
        let undid_tone = repeated && self.tone_count() < tones && self.get_macro_text().is_none();
        let shows_dropped_letter =
            undid_mark && self.kept.is_none() && self.get_preedit_string() == self.raw_text();
        if undid_tone || shows_dropped_letter {
            self.drop_last_key(false);
            self.preeditor.process_key(key, Mode::English);
        }
        if self
            .preeditor
            .input_method()
            .appending_keys()
            .contains(&key)
        {
            return self.appending_key_text(key, old_text).into();
        }
        let composed = self.shown_by_rules();
        self.note_change_to_rebuilt_word(key);
        let text = if self.keys_by_context {
            self.raw_text()
        } else {
            composed.clone()
        };
        KeyText {
            text,
            ends_word: false,
            composed: Some(composed),
        }
    }

    /// Whether an apostrophe makes the keys the start of a word such as `didn't`. One that may
    /// close a quote leaves the syllable.
    fn keys_start_contraction(&self) -> bool {
        self.auto_non_vn_restore
            && !self.syllable_meant
            && !self.quote_open
            && BEFORE_APOSTROPHE.contains(&self.raw_text().to_lowercase().as_str())
    }

    fn word_break_text(&mut self, key: char, old_text: &str) -> (String, bool) {
        // A swiped word is the decoder's pick from the dictionary: no rule replaces it.
        if self.commits_swipe.is_some() {
            self.preeditor.process_key(key, Mode::English);
            return (format!("{old_text}{key}"), true);
        }
        self.finish_short_word();
        // Only Space: Backspace right after it gives the word back, and a digit may go on a name.
        // A word begun by a key put back stays as typed, as does a word of chat.
        let fixes =
            key == ' ' && !self.starts_with_key_put_back() && !crate::chat_words::holds(old_text);
        let correction = fixes
            .then(|| {
                (self.correction_text(old_text)).or_else(|| self.shell_correction_text(old_text))
            })
            .flatten()
            .map(|text| (text, Expansion::Correction));
        let slip = || {
            fixes
                .then(|| self.shell_fix(old_text))
                .flatten()
                .map(|text| (text, Expansion::Slip))
        };
        let typed_key = self.typed_macro_key(old_text);
        let looked_up = typed_key.as_deref().unwrap_or(old_text);
        let expansion = self.expansion_of(looked_up, Some(key)).or(correction);
        if expansion.is_none() && key == '\'' && self.keys_start_contraction() {
            let keys = self.raw_text();
            self.preeditor.process_key(key, Mode::English);
            return (format!("{keys}{key}"), true);
        }
        let misspelt = match expansion {
            None => self.fixed_misspelling(Some(key)),
            Some(_) => None,
        };
        let (old_text, spelling) = match &misspelt {
            Some((word, meant)) => (word.as_str(), Some((meant.clone(), Expansion::Spelling))),
            None => (old_text, None),
        };
        if let Some((expanded, kind)) = expansion.or(spelling).or_else(slip) {
            let written = kind != Expansion::Macro;
            self.preeditor.reset();
            self.commits_macro = true;
            self.commits_abbreviation = kind == Expansion::Abbreviation;
            self.commits_correction = matches!(kind, Expansion::Correction | Expansion::Spelling);
            if kind == Expansion::Abbreviation {
                self.unjudged = old_text.to_string();
                self.shorthand.expanded(old_text, &expanded);
            }
            // After a comma or a full stop Backspace takes that key, as it does after any word.
            if written && key == ' ' {
                self.dropped_word = old_text.to_string();
                self.expanded_from = old_text.to_string();
                self.expanded_correction = kind == Expansion::Correction;
            }
            return (format!("{expanded}{key}"), true);
        }
        if let Some(kept) = &self.kept {
            let mut shown = old_text.to_string();
            let after_kept = self.raw_text().chars().count().saturating_sub(kept.keys);
            if let Some(fixed) = WORD_ENDS
                .contains(key)
                .then(|| self.fixed_kept_word(kept, old_text))
                .flatten()
            {
                if fixed == kept.shown {
                    self.stray_keys = after_kept;
                }
                shown = fixed;
                // After punctuation Backspace takes that key, as it does after any word.
                if key == ' ' {
                    self.dropped_word = old_text.to_string();
                    self.tail_dropped_from = old_text.to_string();
                }
            } else if self.drops_extra_keys
                && WORD_ENDS.contains(key)
                && !self.keeps_tail(kept, old_text)
            {
                self.without_stray_key = self.word_without_stray_key(kept);
                if self.without_stray_key.is_some() {
                    self.stray_keys = after_kept;
                }
            }
            self.preeditor.process_key(key, Mode::English);
            return (format!("{shown}{key}"), true);
        }
        // No rule reads its digits as the tone keys they are not.
        if self.is_rebuilt_word_with_digits() {
            self.preeditor.process_key(key, Mode::English);
            return (format!("{old_text}{key}"), true);
        }
        // A digit or a symbol like @ or _ may continue a name or a handle (`tuans@`).
        let ends_sentence = " .,;:!?)]}\"'".contains(key);
        let name = ends_sentence.then(|| self.finished_name()).flatten();
        let old_text = name.as_deref().unwrap_or(old_text);
        let marked = || ends_sentence.then(|| self.auto_marked_word()).flatten();
        let late = || ends_sentence.then(|| self.late_tone_word()).flatten();
        let ruled = self.retoned_word().or_else(marked).or_else(late);
        let short = (ends_sentence && ruled.is_none())
            .then(|| self.end_short_word_by_rule())
            .flatten();
        let teencode = || self.teencode_word();
        let elongated = || self.elongated_word().filter(|word| word == old_text);
        if let Some(word) = ruled.or(short).or_else(teencode).or_else(elongated) {
            self.preeditor.reset();
            return (format!("{word}{key}"), true);
        }
        // A word Backspace opened again has lost its keys: an abbreviation kept, or given back
        // this once, stays as shown.
        let kept = || {
            let word = self.last_spaced_word();
            ends_chat_word(Some(key))
                && (self.kept_abbreviation(&word)
                    || self.taken_back.as_deref() == Some(word.as_str())
                        && self.abbreviation_text(&word).is_some())
        };
        let chat_word = || crate::chat_words::holds(old_text);
        if (has_any_vietnamese_rune(old_text)
            && self.must_fallback_to_english()
            && !kept()
            && !self.keeps_misspelling(old_text)
            && !chat_word())
            || self.lost_a_letter_of_listed_word(old_text, Some(key))
        {
            self.preeditor
                .restore_last_word_as(LastWordForm::RawKeystrokes);
            let new_text = format!("{}{key}", self.raw_text());
            self.preeditor.process_key(key, Mode::English);
            return (new_text, true);
        }
        self.preeditor.process_key(key, Mode::English);
        (format!("{old_text}{key}"), true)
    }

    /// Whether a bracket typed again undoes the one before, shown as ơ or ư or, where no word has
    /// that vowel, as typed. It then ends the word as a plain bracket does: `t[[` for t[.
    fn gives_bracket_back(&self, key: char) -> bool {
        let keys = self.raw_text();
        let is_bracket = |c: char| "[]{}".contains(c);
        if !is_bracket(key) || !keys.ends_with(is_bracket) {
            return false;
        }
        // Microsoft layout has bracket rules of its own.
        if self.preeditor.input_method().keys().contains(&key) {
            return false;
        }
        // The key that undoes a vowel takes the place of the one that typed it.
        let mut typed = self.preeditor.clone();
        typed.process_key(key, Mode::Vietnamese);
        typed.get_processed_str(OutputOptions::RAW).chars().count()
            == (self.preeditor.get_processed_str(OutputOptions::RAW))
                .chars()
                .count()
    }

    /// The text after `key_val`, and whether it ends the word.
    fn get_commit_text(
        &mut self,
        key_val: u32,
        state: u32,
        old_text: &str,
        shown: Option<&str>,
    ) -> KeyText {
        let key = key_char(key_val);
        if self.gives_bracket_back(key) {
            self.preeditor.remove_last_output_char();
            let word = self.get_preedit_string();
            return self.word_break_text(key, &word).into();
        }
        let can_process = self.preeditor.can_process_key(key);
        if can_process || (self.macro_enabled && key.is_ascii_digit()) {
            return self.composing_key_text(key, state, old_text, shown);
        }
        if is_word_break_symbol(key) {
            return self.word_break_text(key, old_text).into();
        }
        (String::new(), true).into()
    }

    pub(crate) fn encode_text(&self, text: &str) -> String {
        encode(&self.output_charset, text)
    }

    fn guess_style(&self) -> timsen::ToneStyle {
        // The settings' "modern" style (hoà) is what bamboo-core calls Traditional.
        match self.preeditor.config().tone_style() {
            ToneStyle::Traditional => timsen::ToneStyle::New,
            ToneStyle::Modern => timsen::ToneStyle::Old,
        }
    }

    /// Text typed without marks with the marks Đoán dấu's table gives it, in the output charset, for
    /// Cứu chữ to offer. `None` without the table, in a private field, or when no word changes.
    pub fn restore_text(&self, text: &str) -> Option<String> {
        if self.private_field {
            return None;
        }
        let restored = self.diacritics.as_ref()?.restore(text, self.guess_style());
        (restored != text).then(|| self.encode_text(&restored))
    }

    /// Whether a rule gave `word` its spelling, so that its keys are no second reading of it: a
    /// teencode word, or tẹt for `textj`.
    fn made_by_rule(&self, word: &str) -> bool {
        let keys = self.raw_text();
        if word == keys || !has_any_vietnamese_rune(word) {
            return false;
        }
        self.teencode_word().is_some_and(|shown| shown == word)
            || self.retoned_word().is_some_and(|shown| shown == word)
            || self.auto_marked_word().is_some_and(|shown| shown == word)
            || self.late_tone_word().is_some_and(|shown| shown == word)
    }

    /// The Vietnamese word the keys of a word shown as typed compose, for Đoán dấu to weigh
    /// against them. Keys that compose no dictionary word, like the `pasword` of `password` or
    /// the `kêp` of `keep`, give none: a spelling the table knows must not win over the English
    /// word.
    fn composed_from_keys(&self) -> Option<String> {
        if let Some(word) = self.short_word() {
            return Some(word.text);
        }
        let keys = self.raw_text();
        let letters = keys.trim_end_matches(|c: char| !c.is_alphanumeric());
        let typed = self.typed_alone(letters.chars());
        let composed = typed.get_processed_str(OutputOptions::NONE);
        // After a digit the engine reads only the last syllable; the whole word must be one.
        let whole = typed.get_processed_str(OutputOptions::FULL_TEXT) == composed;
        (whole
            && crate::syllable::is_syllable(&composed)
            && self.dictionary.contains(&composed.to_lowercase()))
        .then_some(composed)
    }

    /// What the keys typed compose, in small letters, when that is a syllable with no tone.
    fn composed_toneless(&self) -> Option<String> {
        let keys = self.raw_text();
        let letters = keys.trim_end_matches(|c: char| !c.is_alphanumeric());
        let typed = self.typed_alone(letters.chars());
        let composed = typed.get_processed_str(OutputOptions::LOWER_CASE);
        // After a digit the engine reads only the last syllable; the whole word must be one.
        let whole = typed
            .get_processed_str(OutputOptions::FULL_TEXT)
            .to_lowercase()
            == composed;
        (whole
            && crate::syllable::is_syllable(&composed)
            && crate::text::split_tones(&composed).1.is_empty())
        .then_some(composed)
    }

    /// The field got `text`. Only a command line needs it, and a password is never kept.
    fn note_line_end(&mut self, text: &str) {
        if self.in_shell && !self.private_field {
            self.line_end.push(text);
        }
    }

    /// The field got the key itself.
    pub(crate) fn note_key_passed_on(&mut self, key_val: u32, state: u32) {
        match key_val {
            _ if !Self::is_valid_state(state) => self.line_end.clear(),
            KEY_SPACE => self.note_line_end(" "),
            KEY_BACKSPACE => self.line_end.erase(),
            // Shift and the like type nothing by themselves.
            0xfe00..=0xfeff | 0xffe1..=0xffee => {}
            _ => match typed_char(key_val) {
                Some(c) => self.note_line_end(c.encode_utf8(&mut [0; 4])),
                // Another alphabet's key: any letter joins alike.
                None if key_val < 0xff00 => self.note_line_end("x"),
                None => self.line_end.clear(),
            },
        }
    }

    pub(crate) fn set_in_shell(&mut self, on: bool) {
        if self.in_shell != on {
            // What is typed while off is not noted.
            self.line_end.clear();
        }
        self.in_shell = on;
    }

    pub(crate) fn commit_preedit_and_reset(&mut self, s: String) {
        self.committed_macro = std::mem::take(&mut self.commits_macro);
        let typed = !self.committed_macro;
        let written = std::mem::take(&mut self.commits_abbreviation);
        let swiped = self.commits_swipe.take();
        let swipe = swiped;
        let picked = std::mem::take(&mut self.commits_pick) || swiped == Some(true);
        let swiped = swiped == Some(false);
        self.swipe_shown = None;
        let correction = std::mem::take(&mut self.commits_correction);
        let kept = self.taken_back.take();
        let slip_keys = self.raw_text();
        let put_back = self.starts_with_key_put_back();
        let keys_typed = typed
            && !written
            && !picked
            && !swiped
            && !correction
            && !self.erase_seen
            && self.reopened_word.is_none();
        // Backspace emptying the reopened word commits nothing; the word typed next replaces it.
        let reopened = if s.is_empty() {
            None
        } else {
            self.reopened_word.take()
        };
        let by_erase = reopened.is_some() && reopened == self.erased_word;
        if self.shell_fixing.is_some() {
            self.note_shell_context(&s);
        }
        self.note_line_end(&s);
        self.erase_seen = false;
        if !self.corrects
            && self.in_shell
            && !self.private_field
            && !by_erase
            && let (Some(learning), Some(reopened)) = (&self.shell_learning, reopened.as_deref())
            && learning.allows(self.reopened_since)
        {
            // A command typed over is no slip to learn, and only a Vietnamese word has marks.
            let word = s.trim_end_matches(|c: char| !c.is_alphanumeric());
            if typed
                && !written
                && !swiped
                && diacritics::words_of(&s).len() == 1
                && without_diacritics(word) != word
                && self.may_be_corrected(reopened)
            {
                diacritics::typed_over(learning, &self.dictionary, reopened, word, false);
            } else {
                learning.uncount_typed_over(&reopened.to_lowercase());
            }
        }
        let spelled_out = std::mem::take(&mut self.short_word_spelled_out);
        // A correction is committed as a macro is.
        let from_keys = (typed || correction)
            && !written
            && !picked
            && !swiped
            && !spelled_out
            && kept.is_none();
        self.note_typed_word(&s, from_keys, correction);
        self.note_sentence(&s);
        if !s.is_empty() {
            let words = diacritics::words_of(&s);
            self.last_word = (words.len() == 1).then(|| words[0].to_string());
            let after_vietnamese = (self.word_before.as_ref())
                .is_some_and(|before| has_any_vietnamese_rune(&before.word));
            self.word_before = match words.as_slice() {
                [word] if s.trim_end_matches([' ', '"', '”']) == *word => Some(WordBefore {
                    word: word.to_string(),
                    after_vietnamese,
                    spaced: s.ends_with(' '),
                }),
                [] if s.chars().all(|c| NUMBER_OR_QUOTE.contains(c) || c == ' ') => {
                    self.word_before.take().and_then(|before| before.then(&s))
                }
                _ => None,
            };
            self.left_as_typed = kept;
            self.last_commit_macro = !typed;
            self.last_commit_abbreviation = written;
            self.last_commit_swipe = swipe;
        }
        // Taken out while it asks this engine for the words near the keys.
        if !self.private_field
            && let Some(mut shared) = self.diacritics.take()
        {
            let d = Arc::make_mut(&mut shared);
            d.set_style(self.guess_style());
            let method = self.preeditor.input_method();
            d.set_mark_keys(method.keys(), method.tone_keys(), method.rules());
            // The keys searched for wide fixing are Telex's.
            d.set_wide(self.wide_fixing && method.name == "Telex");
            d.set_slip_margin(self.slip_margin);
            d.set_slip_offer_margin(self.slip_offer_margin);
            d.set_slip_choosing(self.slip_choosing);
            let table = d.wide_table();
            let once = NearOnce::with_ahead(self.slips_ahead.take());
            let near = |keys: &str| self.words_near_wide(keys, table.as_deref(), &once);
            // An abbreviation kept as typed is the user's spelling, as one just taken back is.
            let word = s.trim_end_matches(|c: char| !c.is_alphanumeric());
            if let Some(reopened) =
                reopened.filter(|_| self.corrects && d.learns_since(self.reopened_since))
            {
                // A word picked from the box in place of the one reopened replaces it as typing does.
                if (picked || typed && !written)
                    && diacritics::words_of(&s).len() == 1
                    && self.may_be_corrected(&reopened)
                {
                    let keys = self.raw_text();
                    let keys = keys.trim_end_matches(|c: char| !c.is_ascii_alphabetic());
                    let near = self.slips_to(&reopened, word, keys);
                    if by_erase && !near {
                        d.not_typed_over(&reopened);
                    } else {
                        d.typed_over(&reopened, word, near);
                    }
                } else {
                    d.not_typed_over(&reopened);
                }
            }
            // The keys compose only the last syllable of a commit of several words.
            let one_word = diacritics::words_of(&s).len() == 1;
            d.set_typed_toneless(
                (typed && one_word && !swiped)
                    .then(|| self.composed_toneless())
                    .flatten(),
            );
            let own = self.is_own_word(&word.to_lowercase());
            let by_keys = typed && !written && !picked && !swiped;
            d.set_leaving_next_typed(by_keys && (put_back || own));
            d.set_next_not_as_keys(by_keys && self.syllable_comes_first(word));
            // One commit may hold several words, as when keys typed without a Space are split.
            let own_words = (diacritics::words_of(&s).into_iter())
                .map(str::to_lowercase)
                .filter(|word| by_keys && self.is_own_word(word))
                .collect();
            d.set_leaving_words(own_words);
            if picked {
                d.committed_as_picked(&s);
            } else if written
                || swiped
                || self.shorthand.keeps(word)
                || spelled_out && self.horn_was_taken_back(word)
            {
                d.committed_as_written(&s);
            } else if self.keys_by_context
                && typed
                && !self.raw_text().is_empty()
                && !self.made_by_rule(word)
            {
                // No keys are left once a full stop has ended a word a rule made.
                // Đoán dấu reads the word up to its last letter, so a digit after it stays outside.
                let letters = s.trim_end_matches(|c: char| !c.is_alphabetic());
                let composed = self
                    .composed_from_keys()
                    .unwrap_or_else(|| letters.to_string());
                d.committed_on_keys(&s, &self.raw_text(), &composed, &near);
            } else {
                let marks = |keys: &str, shown: &str| self.marks_near(keys, shown);
                let marks = self.fix_marks.then_some(&marks as diacritics::MarksNear);
                let keys = if correction || self.made_by_rule(word) {
                    String::new()
                } else {
                    self.raw_text()
                };
                let letters = keys.trim_end_matches(|c: char| !c.is_alphanumeric());
                if self.slip_margin.is_some() && typed {
                    d.set_slip_near(self.touched_words_near(letters));
                }
                if typed {
                    d.set_chat_slip(self.chat_slip(letters));
                    d.set_without_stray_key(self.without_stray_key.clone());
                    d.set_unreached_near(self.unreached_words_near(letters));
                }
                d.set_unspelled(typed && d.fixes() && self.starts_no_word(letters));
                // Đoán dấu takes in the words between digits apart.
                let words = diacritics::words_of(word);
                let misspelt: Vec<String> = (words.iter())
                    .filter(|word| typed && self.shown_only_as_misspelling(word, letters))
                    .filter(|word| !d.means(&word.to_lowercase()))
                    .map(|word| word.to_string())
                    .collect();
                // Mark keys that are no letters, as in VNI and VIQR, make no word to weigh.
                let mark_keys = self.preeditor.input_method().keys();
                let letters_only = letters.chars().all(|c| c.is_ascii_alphabetic())
                    && !keys[letters.len()..].contains(mark_keys);
                let weighable = words.len() == 1 && letters_only;
                let weighed = weighable && !misspelt.is_empty() && d.fixes_next_word();
                d.set_misspelt_keys(weighed.then(|| letters.to_string()));
                // Without its mark key, `chat.` would be weighed as chat.
                let keys = if misspelt.is_empty() || weighable {
                    &keys
                } else {
                    ""
                };
                d.set_unweighed_misspelt(if weighed { Vec::new() } else { misspelt });
                d.set_split_word(typed && self.kept.is_some());
                d.committed(&s, keys, typed, &near, marks);
            }
            self.diacritics = Some(shared);
        }
        let keys_typed = keys_typed && !self.made_by_rule(s.trim_end());
        self.note_committed(&s, &slip_keys, keys_typed);
        self.commit_text = s;
        self.committed_now = true;
        self.forget_taps();
        self.preedit_text.clear();
        self.preeditor.reset();
        self.settled_keys = 0;
        self.settled_word.clear();
        self.broken_short_word = None;
        self.kept_before_own = None;
        self.keep_marks_until_next_key = false;
        self.keep_keys_until_next_key = false;
        self.syllable_meant = false;
        self.keys_by_context = false;
        self.kept = None;
        self.unmarked = None;
        self.without_stray_key = None;
        self.stray_keys = 0;
    }

    /// Shows `processed` as the word being typed, in the output charset.
    pub(crate) fn update_preedit(&mut self, processed: &str) {
        self.preedit_text = self.encode_text(processed);
        if self.preedit_text.is_empty() {
            self.commit_text.clear();
        }
    }

    /// Whether the engine wants the key rather than leaving it to the app. Tab goes to the app here:
    /// the one that expands a macro is taken before this is asked.
    pub(crate) fn can_process_key(&self, key_val: u32) -> bool {
        if key_val == KEY_BACKSPACE {
            return true;
        }
        // Its value is also that of `）`, which a custom input method may use as a key.
        if key_val == KEY_TAB {
            return false;
        }
        let key = key_char(key_val);
        is_word_break_symbol(key) || self.preeditor.can_process_key(key)
    }

    /// Whether no modifier makes the key a shortcut, and fcitx does not mark it as ignored.
    pub(crate) fn is_valid_state(state: u32) -> bool {
        const SHORTCUTS: u32 = CONTROL_MASK
            | MOD1_MASK
            | MOD4_MASK
            | SUPER_MASK
            | HYPER_MASK
            | META_MASK
            | IGNORED_MASK;
        state & SHORTCUTS == 0
    }

    /// Takes the last letter off the word.
    fn remove_last_char(&mut self) {
        if !self.syllable_is_empty() {
            self.preeditor.remove_last_output_char();
            return;
        }
        // The crate can not delete from a syllable that a digit or symbol closed.
        let mut shorter = self.get_preedit_string();
        let as_typed = shorter == self.raw_text();
        shorter.pop();
        self.drop_last_key(as_typed);
        // A word rebuilt from text has no keys for its marks.
        if self.get_preedit_string() != shorter {
            self.preeditor.rebuild_from_text(&shorter);
        }
    }

    /// The second s of `iss` takes the tone off and shows as the s, so that s stands for two keys:
    /// erasing it must drop both, or the next key brings the first back (`ish`).
    fn last_letter_has_two_keys(&self) -> bool {
        let shown = self.get_preedit_string();
        let keys: Vec<char> = self.raw_text().chars().collect();
        let [.., first, last] = keys[..] else {
            return false;
        };
        if !first.eq_ignore_ascii_case(&last) || !shown.ends_with(last) {
            return false;
        }
        let mut left = shown;
        left.pop();
        let fewer = &keys[..keys.len() - 2];
        self.typed_alone(fewer.iter().copied())
            .get_processed_str(OutputOptions::NONE)
            == left
    }

    /// Whether the word without its last key is English: one kept as typed before that key
    /// (`doort`), or one whose mark key was doubled to undo the mark (`honorr`, where honor alone
    /// may give hổn). The t of `listt` marks nothing, so lít comes back.
    fn last_key_follows_english_word(&self) -> bool {
        let typed = self.raw_text();
        let keys: Vec<char> = typed.chars().collect();
        let [before @ .., mark, last] = &keys[..] else {
            return false;
        };
        let composed = |keys: &[char]| {
            self.typed_alone(keys.iter().copied())
                .get_processed_str(OutputOptions::NONE)
        };
        let word = &typed[..typed.len() - last.len_utf8()];
        let shown = composed(&keys[..keys.len() - 1]);
        self.english_over_syllable(word, &shown)
            || mark.eq_ignore_ascii_case(last)
                && self.english_words.contains(&word.to_lowercase())
                && shown != composed(before) + &mark.to_string()
    }

    /// Types the word's keys again without the last one, as English keys if `as_typed`.
    fn drop_last_key(&mut self, as_typed: bool) {
        let mut keys = self.raw_text();
        keys.pop();
        self.retype_keys(&keys, as_typed);
    }

    pub(crate) fn type_keys_again(&mut self, keys: &str) {
        self.reset();
        for key in keys.chars() {
            let before = self.preedit_text.clone();
            let typed = self.composing_key_text(key, 0, &before, None);
            self.update_preedit(&typed.text);
        }
    }

    fn retype_keys(&mut self, keys: &str, as_typed: bool) {
        self.preeditor.reset();
        for key in keys.chars() {
            if as_typed {
                self.preeditor.process_key(key, Mode::English);
                continue;
            }
            self.restore_syllable_before(key);
            let mode = self.get_bamboo_input_mode();
            self.preeditor.process_key(key, mode);
        }
    }

    /// Reopened text has its plain letters for keys, so replaying them drops the marks of `tôi`
    /// and composes the `tooi` of `tooi2`.
    fn keys_compose_word(&self) -> bool {
        let keys = self.raw_text();
        let active = self.get_processed_string(OutputOptions::NONE);
        self.get_processed_string(OutputOptions::RAW) == keys
            && self
                .typed_alone(keys.chars())
                .get_processed_str(OutputOptions::NONE)
                == active
    }

    fn backspace(&mut self) -> bool {
        let taken = self.backspace_key();
        self.syllable_meant = !self.raw_text().is_empty();
        taken
    }

    fn backspace_key(&mut self) -> bool {
        if self.preedit_text.is_empty() {
            self.reopened_word = None;
            self.line_end.erase();
            // The app deletes the end of the run, which then no longer matches the field.
            if !self.private_field
                && let Some(d) = self.diacritics_mut()
            {
                d.erased_back();
                d.reset();
            }
            return false;
        }
        if !std::mem::replace(&mut self.erase_seen, true) {
            // Only keys shown as typed are sure to be the keys of the word erased.
            let shown = self.get_preedit_string();
            let replaces = self.reopened_word.is_none() || self.reopened_word == self.erased_word;
            self.erasing = (replaces && shown == self.raw_text()).then_some(shown);
        }
        if self.rune_count() == 1 {
            let erased = self.erasing.take();
            self.commit_preedit_and_reset(String::new());
            // A slip erased whole is typed over as a word reopened is.
            if let Some(word) = erased {
                self.reopen_word(word.clone());
                self.erased_word = Some(word);
            }
            return true;
        }
        if self.bring_back_short_word() {
            return true;
        }
        self.keep_word_before_own_keys();
        self.spell_short_word_out();
        self.settle_keys();
        let unmarked = self.unmarked.take().and_then(|mut word| {
            word.keys.pop();
            (word.keys.chars().count() > word.kept.keys).then_some(word)
        });
        let used = self.take_last_letter();
        self.unmarked = unmarked;
        self.settle_keys();
        used
    }

    fn take_last_letter(&mut self) -> bool {
        if let Some(kept) = self.kept.take() {
            let mut keys = self.raw_text();
            keys.pop();
            let typed = self
                .typed_alone(keys.chars())
                .get_processed_str(OutputOptions::NONE);
            if keys.chars().count() > kept.keys {
                self.kept = Some(kept);
                self.retype_keys(&keys, false);
            } else if typed == kept.shown {
                self.retype_keys(&keys, false);
            } else {
                // A word taken back from the app has marks no key typed.
                self.rebuild_preedit(&kept.shown);
            }
            let preedit = self.get_preedit_string();
            self.update_preedit(&preedit);
            return true;
        }
        // Without digits a word given another tone since goes the usual way, which knows that key,
        // unless a digit gave the tone: its key would come back as text.
        let mut left = self.get_preedit_string();
        left.pop();
        let changed = self.rebuilt.as_ref().is_some_and(|word| word.changed);
        let by_digit = changed
            && self
                .rebuilt
                .as_ref()
                .is_some_and(|word| word.keys_have_digit());
        if self.is_rebuilt_word_with_digits()
            && (left.contains(|c: char| c.is_ascii_digit()) || !changed || by_digit)
        {
            let retyped = changed && !by_digit && {
                self.drop_last_key(false);
                self.get_processed_string(OutputOptions::FULL_TEXT) == left
            };
            if !retyped {
                self.rebuild_preedit(&left);
                if let Some(word) = self.rebuilt.as_mut().filter(|_| changed) {
                    (word.changed, word.tone_without_key) = (true, true);
                }
            }
            self.syllable_meant = true;
            self.update_preedit(&left);
            return true;
        }
        // A stretched or teencode word shows a tone its last key may not have typed (`chaiiif`
        // shows chàiii), so dropping that key would take the tone along.
        let shown = self.get_preedit_string();
        let shown_by_rule = (self.teencode_word().or_else(|| self.elongated_word())
            == Some(shown.clone()))
        .then(|| {
            let mut left = shown;
            left.pop();
            left
        });
        let shown_as_typed = self.shown_as_typed();
        let leaves_english = shown_as_typed && self.last_key_follows_english_word();
        // A prefix no dictionary word starts with goes the same way, and so does the rest of a name
        // an earlier Backspace shortened (`Meus` of Meuse).
        let english = shown_as_typed
            && (leaves_english
                || self.keep_keys_until_next_key
                || self.keys_spell_english_over_syllable()
                || self.starts_no_dictionary_word(&self.word_facts())
                || self
                    .english_words
                    .starts_word(&self.raw_text().to_lowercase()));
        // What is left shows as it will be committed.
        self.syllable_meant = true;
        // Removing the last letter shown would take a tone key with it (`Per` shows as typed but
        // composes Pẻ), while the app deletes only the last key.
        if english {
            // The last key undid a mark (`mess` composes mes), or an earlier Backspace already
            // kept the keys as typed, so the next key must not put the mark back: c after
            // `mess` ⌫ gives mesc, not méc.
            let mut keys = self.raw_text();
            let composed = self
                .typed_alone(keys.chars())
                .get_processed_str(OutputOptions::NONE);
            let kept_as_typed =
                composed != keys && self.get_processed_string(OutputOptions::NONE) == keys;
            keys.pop();
            self.drop_last_key(composed == keys || kept_as_typed || leaves_english);
        } else {
            let mut keys = self.raw_text();
            keys.pop();
            let two_keys = self.last_letter_has_two_keys();
            let composed = (shown_as_typed && self.keys_compose_word()).then(|| {
                self.typed_alone(keys.chars())
                    .get_processed_str(OutputOptions::NONE)
            });
            self.remove_last_char();
            // Keys shown as typed may have undone a mark the app never showed: the last d of
            // `dduowjcd` takes the stroke off đ, which removing the d alone leaves undone.
            let active = self.get_processed_string(OutputOptions::NONE);
            if composed.is_some_and(|c| c != active) && self.get_preedit_string() != keys {
                self.retype_keys(&keys, false);
            } else if two_keys {
                keys.pop();
                self.retype_keys(&keys, false);
            }
        }
        self.keep_marks_until_next_key = !shown_as_typed;
        self.keep_keys_until_next_key = english;
        // The keys left may no longer stretch the word (`chaiif` shows as typed), so it is kept as shown.
        if let Some(left) = shown_by_rule
            && self.get_preedit_string() != left
        {
            self.kept = Some(KeptWord {
                shown: left,
                keys: self.raw_text().chars().count(),
            });
        }
        let preedit = self.get_preedit_string();
        self.update_preedit(&preedit);
        true
    }

    /// Returns whether the key was used; the caller forwards it to the app otherwise.
    pub fn process_key_event(&mut self, key_val: u32, state: u32) -> bool {
        if self.bian_open().is_some() {
            return self.bian_key(key_val, state);
        }
        if let Some(used) = self.telex_word_key(key_val, state) {
            return used;
        }
        let word_put_back = self.settle_late_tone(key_val, state);
        self.type_reopened_before(key_val, state);
        self.drop_key_put_back_unless_first(key_val, state);
        if key_val != KEY_BACKSPACE {
            self.erasing = None;
        }
        self.dropped_word.clear();
        self.tail_dropped_from.clear();
        self.expanded_from.clear();
        self.expanded_correction = false;
        self.picked_from = None;
        self.choice_counted = None;
        self.suggested.clear();
        self.swipe_shown = None;
        self.accept_expansion();
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        self.committed_now = false;
        self.settle_slip();
        if key_val == KEY_BACKSPACE {
            self.forget_committed();
        }
        // Backspace only shows again the start of the word it erases into.
        let opens = self.opens_word();
        let between_words = self.preedit_text.is_empty();
        let moved = self.move_slipped_key(key_val, state);
        let used = moved.unwrap_or_else(|| self.handle_key_event(key_val, state));
        if let Some(word) = word_put_back {
            self.reopen_again(word);
        }
        self.end_key_of_late_tone();
        self.note_tap();
        // A key between words separates them; the space that ended the word is not one.
        if between_words
            && self.preedit_text.is_empty()
            && !self.committed_now
            && (key_val == KEY_BACKSPACE || Self::types_on(key_val, state))
        {
            let c = key_char(key_val);
            self.word_before = (self.word_before.take())
                .filter(|_| c == ' ' || NUMBER_OR_QUOTE.contains(c))
                .and_then(|before| before.then(c.encode_utf8(&mut [0; 4])));
        }
        if key_char(key_val) == '\'' {
            self.quote_open |= between_words;
        }
        if key_val == KEY_BACKSPACE {
            self.erased_words |= self.preedit_text.is_empty();
            // With Ctrl it takes the whole word, which has just been committed.
            self.may_start_sentence |= between_words || !Self::is_valid_state(state);
            self.word_shown_again(opens);
        } else {
            self.word_may_start(opens);
        }
        self.drop_kept_tail = false;
        let fixing = self.committed_now && !self.private_field;
        self.fix_undoable = fixing && self.diacritics.as_ref().is_some_and(|d| d.can_undo());
        self.earlier_fix_undoable =
            fixing && (self.diacritics.as_ref()).is_some_and(|d| d.can_undo_earlier());
        self.slip_offerable = fixing;
        self.revertable = fixing;
        if moved.is_some() {
            // Backspace puts the moved key back first.
            self.fix_undoable = false;
            self.earlier_fix_undoable = false;
            self.slip_offerable = false;
            self.revertable = false;
        }
        used
    }

    /// Whether a key the engine forwards goes on from the last word, as Enter, Tab or a character
    /// does. Backspace, Delete, an arrow or Ctrl+Z may be about to remove or change that word.
    fn types_on(key_val: u32, state: u32) -> bool {
        const FUNCTION_KEYS: u32 = 0xff00;
        let ends_line = matches!(key_val, KEY_RETURN | KEY_KP_ENTER | KEY_TAB);
        Self::is_valid_state(state) && (key_val < FUNCTION_KEYS || ends_line)
    }

    fn handle_key_event(&mut self, key_val: u32, state: u32) -> bool {
        let has_preedit = !self.preedit_text.is_empty();
        if key_val == KEY_TAB
            && has_preedit
            && Self::is_valid_state(state)
            && let Some(macro_text) = self.typed_macro_text()
        {
            self.commits_macro = true;
            self.commit_preedit_and_reset(macro_text);
            return true;
        }
        // Commit and pass the key on, which Chrome's address bar and Google Sheets need.
        if !Self::is_valid_state(state)
            || !self.can_process_key(key_val)
            || (!self.macro_enabled
                && !has_preedit
                && !self.preeditor.can_process_key(key_char(key_val)))
        {
            if has_preedit {
                let enter = (key_val == KEY_RETURN || key_val == KEY_KP_ENTER)
                    && Self::is_valid_state(state);
                if enter {
                    self.settle_unmarked_word(None);
                }
                self.finish_short_word();
                let shown_word = self.get_preedit_string();
                let shown = self.macro_word();
                let word = self.typed_macro_key(&shown).unwrap_or(shown);
                // As at a word break, no rule replaces a swiped word.
                let enter = enter && self.commits_swipe.is_none();
                let misspelt = enter
                    .then(|| self.fixed_misspelling(None))
                    .flatten()
                    .map(|(_, meant)| meant);
                let text = match self.expansion_of(&word, None) {
                    Some((macro_text, kind)) if enter => {
                        self.commits_macro = true;
                        self.commits_abbreviation = kind != Expansion::Macro;
                        if kind == Expansion::Abbreviation {
                            self.shorthand.expanded(&word, &macro_text);
                            self.unjudged = word;
                        }
                        macro_text
                    }
                    _ if misspelt.is_some() => {
                        self.commits_macro = true;
                        self.commits_correction = true;
                        misspelt.unwrap_or_default()
                    }
                    _ if enter && self.kept.is_some() => {
                        let shown = self.text_of_finished_word();
                        (self.kept.as_ref())
                            .and_then(|kept| self.fixed_kept_word(kept, &shown))
                            .unwrap_or(shown)
                    }
                    _ if self.is_rebuilt_word_with_digits() => shown_word,
                    // Gõ Sen keeps the word as shown on other keys, so Preedit fixes it on Enter only.
                    _ if enter && self.kept.is_none() => self
                        .retoned_word()
                        .or_else(|| self.auto_marked_word())
                        .or_else(|| self.late_tone_word())
                        .or_else(|| self.end_short_word_by_rule())
                        .or_else(|| self.finished_name())
                        .unwrap_or_else(|| self.text_of_finished_word()),
                    _ => self.text_of_finished_word(),
                };
                // Ctrl+Backspace takes the word away, so it typed over nothing.
                if matches!(key_val, KEY_BACKSPACE | KEY_CONTROL_L | KEY_CONTROL_R) {
                    self.reopened_word = None;
                }
                self.commit_preedit_and_reset(text);
            }
            // Backspace past the word, an arrow or Enter: nothing typed next replaces it.
            self.reopened_word = None;
            self.note_key_passed_on(key_val, state);
            let after_word_or_alone = (Self::is_valid_state(state))
                .then(|| typed_char(key_val))
                .flatten();
            let after_word = after_word_or_alone.filter(|_| has_preedit);
            if !self.private_field
                && let Some(d) = self.diacritics_mut()
            {
                if key_val == KEY_BACKSPACE && !has_preedit {
                    d.erased_back();
                }
                if let Some(key) = after_word {
                    d.ended_at_char(key);
                } else {
                    d.ended_at_key(Self::types_on(key_val, state));
                }
            }
            match after_word_or_alone {
                Some(key) => self.note_sentence(&key.to_string()),
                None if matches!(key_val, KEY_RETURN | KEY_KP_ENTER) => {
                    self.inside_sentence = false;
                    self.quote_open = false;
                    self.may_start_sentence = true;
                }
                None => {}
            }
            self.forget_committed();
            return false;
        }
        if key_val == KEY_BACKSPACE {
            return self.backspace();
        }
        let seen = self.settle_unmarked_word(Some(key_char(key_val)));
        let old_text = self.get_preedit_string();
        let old_keys = self.raw_text();
        // Clearing a set flag can change how the word shows.
        let shows_as_before = !self.keep_marks_until_next_key && !self.keep_keys_until_next_key;
        self.keep_marks_until_next_key = false;
        self.keep_keys_until_next_key = false;
        let shown = shows_as_before.then_some(old_text.as_str());
        let KeyText {
            text: mut new_text,
            ends_word,
            mut composed,
        } = self.get_commit_text(key_val, state, &old_text, shown);
        if ends_word {
            // Backspace brings back what the field showed, not the reading taken up at the end.
            if let Some(seen) = seen.filter(|_| !self.tail_dropped_from.is_empty()) {
                self.dropped_word.clone_from(&seen);
                self.tail_dropped_from = seen;
            }
            self.commit_preedit_and_reset(new_text);
            return true;
        }
        if self.are_own_past_kept_short_final() {
            self.kept_before_own = self.kept.take();
            new_text = self.get_preedit_string();
            composed = None;
        }
        self.note_broken_short_word(&old_text, &old_keys);
        let breaks = self.breaks_kept_word(&old_text, &old_keys);
        if breaks {
            let kept = KeptWord {
                shown: old_text,
                keys: old_keys.chars().count(),
            };
            self.kept = Some(kept);
        }
        if self.unmark_kept_word() || breaks {
            new_text = self.get_preedit_string();
            composed = None;
        }
        let composed = composed.unwrap_or_else(|| self.shown_by_rules());
        // The text above was read while the keys still showed as typed.
        let showed_keys = self.keys_by_context;
        if self.shows_keys_by_context(&composed) {
            new_text = self.raw_text();
        } else if showed_keys {
            new_text = composed;
        }
        self.update_preedit(&new_text);
        true
    }

    /// Whether the keys typed show as the syllable `composed` though they spell an English word that
    /// Đoán dấu finds likelier: the user did not ask for English first.
    fn syllable_comes_first(&self, composed: &str) -> bool {
        let keys = self.raw_text();
        // At its end the word's keys hold the one that ended it.
        let keys = keys.trim_end_matches(|c: char| !c.is_alphanumeric());
        self.auto_non_vn_restore
            && !self.prefers_english
            && composed != keys
            && syllable_in_use(&keys.to_lowercase())
    }

    /// Asks Đoán dấu whether the words before make the keys typed so far sure enough to show as
    /// typed; once they show, they stay until the composed word is as sure.
    /// `composed` is the word as the rules show it now.
    fn shows_keys_by_context(&mut self, composed: &str) -> bool {
        let keys = self.raw_text();
        let english = self.english_words.contains(&keys.to_lowercase());
        // Keys held as typed for an English word they no longer spell are judged afresh when they
        // compose a word with marks, so `is` does not keep `ist` from becoming ít.
        let recheck = self.keys_by_context
            && self.keys_by_english
            && !english
            && has_any_vietnamese_rune(composed);
        let showing = self.keys_by_context && !recheck;
        // Telex undoes a doubled tone or mark key, here one the keys shown never had, so the
        // composed word would lose a letter the user sees typed: `kiss` would become kis.
        let lower: Vec<char> = keys.to_lowercase().chars().collect();
        let doubled = lower.windows(2).any(|pair| pair[0] == pair[1]);
        let undone = showing && doubled && !has_any_vietnamese_rune(composed);
        self.keys_by_context = !self.private_field
            && !self.syllable_comes_first(composed)
            && (undone
                || (self.diacritics.as_ref())
                    .is_some_and(|d| d.shows_keys(composed, &keys, showing, english))
                    && !self.keys_miss_settled_marks(&keys))
            && self.teencode_word().is_none()
            && self.elongated_word().is_none_or(|word| word != composed);
        if !showing {
            self.keys_by_english = english;
        }
        self.keys_by_context
    }

    /// Whether the key just typed turned a dictionary word shown with its marks into keys shown
    /// as typed, without starting a word the guard list knows: `dduowcjd` keeps được.
    /// All-caps words are left alone, since abbreviations such as AWG would be cut.
    fn breaks_kept_word(&self, old_text: &str, old_keys: &str) -> bool {
        self.kept.is_none()
            && self.auto_non_vn_restore
            && self.spell_check_with_dicts
            && !self.keep_guard.is_empty()
            && !self.preeditor.is_vietnamese_prefix()
            && old_text != old_keys
            // A short final alone, as in `panh` for `pah`, is no reason to keep the word.
            && (!self.short_finals || has_any_vietnamese_rune(old_text))
            // Nor is one a short onset made: `jas` is giá, but also starts `Jasper`.
            && !self.is_short_onset(old_keys)
            && !is_all_caps(old_text.chars())
            && !is_all_caps(old_keys.chars().filter(|c| c.is_alphabetic()))
            && !is_all_caps(self.raw_text().chars().filter(|c| c.is_alphabetic()))
            && self.shown_as_typed()
            && self.dictionary.contains(&old_text.to_lowercase())
            && self.teencode_word().is_none()
            && !self.retones_into_word(old_text)
            && (self.retyping_kept || {
                let keys = self.raw_text().to_lowercase();
                !self.keep_guard.starts_word(&keys) && !self.english_words.starts_word(&keys)
            })
            && !self.goes_on_past_short_final(old_text, old_keys)
            // Letters after the horn mean it was none, as in `loongwriter`.
            && self.horned_word(old_keys).is_none()
    }

    /// Shows a kept word without its mark when the key after it was the last one typed again, which
    /// took the mark off, and the keys without it start an English word: `keee` shows kee.
    fn unmark_kept_word(&mut self) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        let keys = self.raw_text();
        let typed: Vec<char> = keys.chars().collect();
        let (Some(last), Some(again)) = (
            kept.keys.checked_sub(1).and_then(|at| typed.get(at)),
            typed.get(kept.keys),
        ) else {
            return false;
        };
        let before: String = typed[..kept.keys].iter().collect();
        let word: String = before
            .chars()
            .chain(typed[kept.keys + 1..].iter().copied())
            .collect();
        // Where the field holds the keys, macros are looked up by every one of them.
        if self.field_holds_keys
            || !last.eq_ignore_ascii_case(again)
            || !self.english_words.starts_word(&word.to_lowercase())
            || (self.typed_alone(typed[..=kept.keys].iter().copied()))
                .get_processed_str(OutputOptions::FULL_TEXT)
                != before
        {
            return false;
        }
        self.retype_keys(&word, true);
        self.unmarked = self.kept.take().map(|kept| UnmarkedWord { kept, keys });
        true
    }

    /// Keeps the word after all once `key` rules out an English one, so that `queeem` is still
    /// read as quê em. `None` is Enter. Returns the word as the field shows it, when it ends here
    /// and is kept.
    fn settle_unmarked_word(&mut self, key: Option<char>) -> Option<String> {
        let mut unmarked = self.unmarked.take()?;
        let shown = self.raw_text();
        let word = shown.to_lowercase();
        let ends = key.is_none_or(|key| WORD_ENDS.contains(key));
        let english = match key {
            // Where stray keys are not dropped, the word stays as the user saw it.
            _ if ends => {
                !(self.drop_kept_tail && self.drops_extra_keys)
                    || self.english_words.contains(&word)
            }
            Some(key) if key.is_ascii_alphabetic() => {
                unmarked.keys.push(key);
                let word = format!("{word}{}", key.to_ascii_lowercase());
                if self.english_words.starts_word(&word) {
                    self.unmarked = Some(unmarked);
                    return None;
                }
                unmarked.keys.pop();
                false
            }
            _ => self.english_words.contains(&word),
        };
        if english {
            return None;
        }
        self.retype_keys(&unmarked.keys, false);
        self.kept = Some(unmarked.kept);
        ends.then_some(shown)
    }

    /// Whether the keys look like a tone being retyped rather than a stray key: after mỗ, `t`
    /// gives mỗt, which the tone key typed next makes một; after đac, a rejected `x` is followed
    /// by the tone the user meant.
    fn retones_into_word(&self, old_text: &str) -> bool {
        let text = self.preeditor.get_processed_str(OutputOptions::NONE);
        let last_is_tone = self.raw_text().chars().last().is_some_and(|key| {
            self.preeditor
                .input_method()
                .tone_keys()
                .contains(&key.to_ascii_lowercase())
        });
        self.another_tone_starts_word(&text)
            || (last_is_tone && self.another_tone_starts_word(old_text))
    }

    /// Whether `text` with a tone other than its own starts a dictionary word.
    fn another_tone_starts_word(&self, text: &str) -> bool {
        let (letters, _) = without_tones(text);
        let own = without_tone_position(text)
            .chars()
            .last()
            .and_then(|c| c.to_digit(10));
        let chars: Vec<char> = letters.chars().collect();
        (0..chars.len()).any(|at| {
            (1..=5).filter(|&tone| Some(tone) != own).any(|tone| {
                with_tone(chars[at], tone).is_some_and(|toned| {
                    let mut word = chars.clone();
                    word[at] = toned;
                    self.dictionary
                        .starts_word(&word.iter().collect::<String>())
                })
            })
        })
    }

    pub fn set_diacritics(
        &mut self,
        dictionary: Arc<std::sync::Mutex<timsen::Dictionary>>,
        learning: Arc<Learning>,
    ) {
        if self.types_bian() {
            self.bian_words = Some(bian_keys::BianWords::new(
                dictionary,
                learning,
                self.suggesting && self.bian_offers_words,
            ));
            return;
        }
        let mut diacritics = Diacritics::new(dictionary, learning);
        diacritics.set_suggesting(self.suggesting);
        diacritics.set_adding_marks(self.adds_marks);
        diacritics.set_spelling(Arc::clone(&self.dictionary));
        diacritics.set_english(Arc::clone(&self.english_words));
        self.diacritics = Some(Arc::new(diacritics));
        self.choice_counted = None;
    }

    pub fn set_english_words(&mut self, words: Arc<WordList>) {
        if let Some(d) = self.diacritics_mut() {
            d.set_english(Arc::clone(&words));
        }
        self.english_words = words;
    }

    /// A copy that tries a key shares Đoán dấu and gets its own only when it writes to it.
    pub(crate) fn diacritics_mut(&mut self) -> Option<&mut Diacritics> {
        self.diacritics.as_mut().map(Arc::make_mut)
    }

    /// The field's text changes charset from here, so the run, kept in the old one, ends.
    pub fn set_output_charset(&mut self, charset: String) {
        if charset != self.output_charset {
            self.fix_undoable = false;
            self.earlier_fix_undoable = false;
            self.slip_offerable = false;
            self.revertable = false;
            if let Some(d) = self.diacritics_mut() {
                d.reset();
            }
        }
        self.output_charset = charset;
    }

    /// Ends the run, learning it as the end of a sentence would, and guesses nothing from now.
    pub fn remove_diacritics(&mut self) {
        self.bian_words = None;
        self.forget_slips();
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        if let Some(d) = self.diacritics_mut() {
            d.reset();
        }
        self.diacritics = None;
    }

    /// Whether Đoán dấu also fixes a word it knows to one that differs from it only in marks
    /// (`nhưng` to `những` after a mark key left out), once the word after it shows which is meant.
    /// It needs fixing on and a field whose earlier words can change. Off until asked for.
    pub fn set_fix_marks(&mut self, on: bool) {
        self.fix_marks = on;
    }

    /// Whether Đoán dấu, with Telex, takes a syllable nothing knows as mistyped and fixes it up to
    /// three keys off, as phone keyboards do. Off until asked for.
    pub fn set_wide_fixing(&mut self, on: bool) {
        self.wide_fixing = on;
    }

    /// The margin, in timsen's units, by which Đoán dấu fixes a word it knows to the word that a
    /// touch nearly on another key would have typed (`đàn` to `đang` after `tôi`), from the words
    /// before it; `None`, the default, for no such fix. It needs fixing on and touches from the
    /// front end, and leaves alone words with a capital, English and kept words, and words only
    /// the personal dictionary knows. A chat word may be the one meant too (`om` to `ok`), also
    /// with a capital first; the word after it may put it back (`om sòm`).
    pub fn set_slip_fixing(&mut self, margin: Option<f64>) {
        self.slip_margin = margin;
    }

    /// The margin by which a word committed after one that a near touch may have typed in place
    /// of another, and that `set_slip_fixing` left as typed, offers to fix it now with words on
    /// both sides (`bàn gõ lim` offers `gỗ`); `None`, the default, for no offer. The fix is never
    /// made unasked: `slip_offer` holds it for the front end to show, `take_slip_offer` makes it.
    /// It needs slip fixing on.
    pub fn set_slip_offering(&mut self, margin: Option<f64>) {
        self.slip_offer_margin = margin;
    }

    /// Right after a key that committed a word, the fix it offers for the word before
    /// (`set_slip_offering`): what the field shows from that word to the cursor (`gõ lim `), and
    /// what it should show instead (`gỗ lim `). None on any later key, or in a private field.
    pub fn slip_offer(&self) -> Option<(String, String)> {
        if !self.slip_offerable || self.private_field {
            return None;
        }
        let (old, new) = self.diacritics.as_ref()?.slip_offer()?;
        Some((self.encode_text(&old), self.encode_text(&new)))
    }

    /// Whether a word that fixing leaves as typed because the words it may be score too close
    /// (`nuwaz`: z is beside x for `nữa` and s for `nứa`) offers them; off by default. Such a
    /// word is not changed unasked: `slip_choices` holds them for the front end to show,
    /// `take_slip_choice` makes one. A slip only one word may be (`chuwie`, e for the r beside
    /// it, is only `chửi`) leaves nothing to choose, so that word is made, as a fix Backspace
    /// takes back. A chat word that slip fixing left as another word (`om` for `ok`) is offered
    /// too. A change applies from the next word committed.
    pub fn set_slip_choosing(&mut self, on: bool) {
        self.slip_choosing = on;
    }

    /// Right after a key that committed a word `set_slip_choosing` offers words for: for each,
    /// best first, what the field shows from that word to the cursor (`nuwaz `) and what it
    /// should show instead (`nữa `). Empty on any later key, or in a private field.
    pub fn slip_choices(&self) -> Vec<(String, String)> {
        if !self.slip_offerable || self.private_field {
            return Vec::new();
        }
        let Some(d) = self.diacritics.as_ref() else {
            return Vec::new();
        };
        (d.slip_choices().into_iter())
            .map(|(old, new)| (self.encode_text(&old), self.encode_text(&new)))
            .collect()
    }

    /// Makes choice `i` of `slip_choices`, for a tap on it: replace its old text with the new.
    /// None, changing nothing, where `slip_choices` has no choice `i`.
    pub fn take_slip_choice(&mut self, i: usize) -> Option<(String, String)> {
        if !self.slip_offerable || self.private_field {
            return None;
        }
        let chosen = self.diacritics.as_ref()?.choice_typed(i);
        let (old, new) = self.diacritics_mut()?.take_slip_choice(i)?;
        if let Some((word, typed, since)) = chosen {
            self.count_choice(&typed, &word, since);
        }
        self.slip_offerable = false;
        // Backspace would take back the fix the choice replaced.
        self.fix_undoable = false;
        Some((self.encode_text(&old), self.encode_text(&new)))
    }

    /// Counts a choice as `typed`, begun at epoch `since`, typed over as `word`.
    fn count_choice(&mut self, typed: &str, word: &str, since: u64) {
        self.choice_counted = None;
        let Some(d) = self.diacritics.as_ref() else {
            return;
        };
        if !self.corrects || !d.learns_since(since) {
            return;
        }
        let before = d.typed_over_state(typed);
        if self.may_be_corrected(typed) {
            // Only words near the keys typed are offered.
            d.typed_over(typed, word, true);
        } else {
            d.not_typed_over(typed);
        }
        self.choice_counted = Some(CountedOver {
            word: typed.to_string(),
            epoch: d.learning_epoch(),
            before,
            after: d.typed_over_state(typed),
        });
    }

    /// Makes the fix `slip_offer` returns, for a tap on it: replace its old text with the new.
    /// None, changing nothing, where `slip_offer` gives none.
    pub fn take_slip_offer(&mut self) -> Option<(String, String)> {
        if !std::mem::take(&mut self.slip_offerable) || self.private_field {
            return None;
        }
        let (old, new) = self.diacritics_mut()?.take_slip_offer()?;
        Some((self.encode_text(&old), self.encode_text(&new)))
    }

    /// Whether Đoán dấu adds marks to words typed without them. Off, it only fixes mistyped
    /// syllables, and a fix keeps the marks its keys typed: `phmi` becomes `phim`.
    pub fn set_adding_marks(&mut self, on: bool) {
        self.adds_marks = on;
        if let Some(d) = self.diacritics_mut() {
            d.set_adding_marks(on);
        }
    }

    /// The margin Đoán dấu fixes syllables nothing knows (`phmi` to `phím`) by in runs started
    /// from now, or None for no fixing. A smaller margin fixes more typos and changes more right
    /// words.
    pub fn set_fixing(&mut self, margin: Option<f64>) {
        self.fixing_typos = margin.is_some();
        if let Some(d) = self.diacritics_mut() {
            d.set_fixing(margin);
        }
    }

    /// A key the front end keeps to itself typed on from the last word committed, as Enter or Tab
    /// after a space does.
    pub fn typed_on(&mut self) {
        self.picked_from = None;
        self.choice_counted = None;
        self.hold_rebuilt_word(None);
        self.inside_sentence = false;
        self.quote_open = false;
        if !self.private_field
            && let Some(d) = self.diacritics_mut()
        {
            d.typed_on();
        }
    }

    /// Backspace with a modifier, which the front end keeps to itself, erases back from the cursor.
    pub fn erased_back(&mut self) {
        self.picked_from = None;
        self.choice_counted = None;
        if let Some(d) = self.diacritics_mut() {
            d.erased_back();
        }
    }

    /// Cứu dấu changed `word` in the field, or a key went over it, so a guess shown there was not
    /// left alone.
    pub fn guess_changed(&mut self, word: &str) {
        if let Some(d) = self.diacritics_mut() {
            d.guess_changed(word);
        }
    }

    /// The front end dropped a change before the field showed it.
    pub fn edit_dropped(&mut self) {
        if self.slip_not_shown() {
            return;
        }
        if let Some(d) = self.diacritics_mut() {
            d.edit_dropped();
        }
    }

    /// Puts a word back to where it stood before it was counted.
    fn uncount(&self, counted: CountedOver) {
        if let Some(d) = self.diacritics.as_ref()
            && d.learns_since(counted.epoch)
        {
            d.restore_typed_over(&counted.word, &counted.after, counted.before);
        }
    }

    /// The field kept the words the change last pulled would have replaced, so the next change
    /// starts from them and nothing is taken back from text it never showed.
    pub(crate) fn change_not_shown(&mut self) {
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        self.picked_from = None;
        self.bian_change_not_shown();
        if let Some(counted) = self.choice_counted.take() {
            self.uncount(counted);
        }
        if let Some(d) = self.diacritics_mut() {
            d.unshow_pulled();
        }
    }

    /// How Đoán dấu guesses; see [`crate::typing::Guessing`].
    pub fn set_guessing(&mut self, guessing: crate::typing::Guessing) {
        self.set_adding_marks(guessing.adds_marks);
        self.fixing_typos = guessing.fixing.margin().is_some() && !guessing.changes_nothing;
        if let Some(d) = self.diacritics_mut() {
            d.set_plain_meant(guessing.plain_words_meant);
            d.set_first_marked(guessing.first_word_marked);
            d.set_next_always(guessing.next_words_always);
            d.set_space_settles(guessing.space_settles);
            d.set_changes_nothing(guessing.changes_nothing);
            d.set_fixing(guessing.fixing.margin());
        }
    }

    /// Whether words without marks that nothing knows count here toward being learned as meant.
    /// A command line's are commands and file names.
    pub fn set_counting_plain_words(&mut self, on: bool) {
        if let Some(d) = self.diacritics_mut() {
            d.set_counting_plain(on);
        }
    }

    /// For Backspace right after the key that committed a word Đoán dấu fixed, as for one Space
    /// shortened: reopens the word as typed and returns what the field shows from it to the
    /// cursor (`phím ` or `phím.`), for the front end to check and delete. Committed again
    /// unchanged, the word stays as typed. None on any later key, after a reset, before the
    /// changes are applied, or in a private field.
    pub fn undo_fix(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.fix_undoable) || self.private_field {
            return None;
        }
        let (shown, typed, digits) = self.diacritics_mut()?.undo_fix()?;
        self.rebuild_preedit(&format!("{typed}{digits}"));
        self.reopen_word(typed);
        Some(self.encode_text(&shown))
    }

    /// For Backspace right after the key that committed a word which made Đoán dấu fix the word
    /// before it: what the field shows from the fixed word to the cursor (`tiếng việt `), for the
    /// front end to check before `undo_earlier_fix`. None as for `undo_fix`.
    pub fn earlier_fix_shown(&self) -> Option<String> {
        if !self.earlier_fix_undoable || self.private_field {
            return None;
        }
        let shown = self.diacritics.as_ref()?.earlier_fix_shown()?;
        Some(self.encode_text(&shown))
    }

    /// Takes that fix back for good and returns what the field should show in place of
    /// `earlier_fix_shown` (`tieegns việt `).
    pub fn undo_earlier_fix(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.earlier_fix_undoable) || self.private_field {
            return None;
        }
        let (_, typed) = self.diacritics_mut()?.undo_earlier_fix()?;
        Some(self.encode_text(&typed))
    }

    /// Which changed words the revert key puts back as typed, or None for a key that does nothing.
    pub fn set_revert_scope(&mut self, scope: Option<RevertScope>) {
        self.revert_scope = scope;
    }

    /// For the revert key right after a word was committed: what the field shows from the first
    /// word `revert` changes to the cursor, for the front end to check first. None on any later
    /// key, when nothing would change, or in a private field.
    pub fn revert_shown(&self) -> Option<String> {
        if !self.revertable || self.private_field {
            return None;
        }
        let shown = (self.diacritics.as_ref()?).revert_shown(self.revert_scope?)?;
        Some(self.encode_text(&shown))
    }

    /// Puts the words Đoán dấu changed in the run back as typed, or, pressed again right after,
    /// back as it changed them. Returns what the field should show in place of `revert_shown`.
    pub fn revert(&mut self) -> Option<String> {
        if !self.revertable || self.private_field {
            return None;
        }
        let scope = self.revert_scope?;
        let (_, new) = self.diacritics_mut()?.revert(scope)?;
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        Some(self.encode_text(&new))
    }

    /// A field that turns private ends the run and drops what waited to be learned. It stays off
    /// after it turns back, since Backspace and the front end can bring its private words back.
    pub fn set_private(&mut self, private: bool) {
        self.fix_undoable &= !private;
        self.earlier_fix_undoable &= !private;
        self.slip_offerable &= !private;
        self.revertable &= !private;
        if private {
            // Putting a move back would bring back the field as it was before it turned private.
            self.forget_slips();
            self.last_typed = None;
            self.type_again = None;
            self.late_tone = None;
            self.last_late_tone = None;
        }
        if private && !self.private_field {
            if let Some(d) = self.diacritics_mut() {
                d.drop_run();
            }
            if let Some(bian) = &mut self.bian {
                bian.drop_to_learn();
            }
            self.private_field = true;
        }
    }

    /// The changes Đoán dấu made to committed words since the last call, oldest first.
    #[cfg(test)]
    pub fn pull_changes(&mut self) -> Vec<FieldChange> {
        self.diacritics_mut()
            .map(Diacritics::pull_changes)
            .unwrap_or_default()
    }

    /// Whether `pull_field_change` holds a change the field does not show yet.
    pub(crate) fn has_field_change(&self) -> bool {
        self.bian_change.is_some()
            || self.has_slip_change()
            || self.diacritics.as_ref().is_some_and(|d| d.has_changes())
    }

    /// The changes for the front end, in the field's charset: once the last commit is in the
    /// field, it ends with the first text, from the first word changed on, and should end with the
    /// second instead.
    pub fn pull_field_change(&mut self) -> Option<(String, String)> {
        if let Some((old, new)) = self.bian_change.take() {
            return Some((self.encode_text(&old), self.encode_text(&new)));
        }
        let guessed = self.diacritics_mut().and_then(|d| d.pull_field_change());
        let (old, new) = self.take_slip_change(guessed)?;
        Some((self.encode_text(&old), self.encode_text(&new)))
    }

    /// `pull_field_change` for the C API: the old text's byte length, a tab, then both texts, as
    /// either can hold a tab a macro committed.
    pub fn pull_changes_text(&mut self) -> String {
        self.pull_field_change()
            .map_or_else(String::new, |(old, new)| {
                format!("{}\t{old}{new}", old.len())
            })
    }

    /// Whether Đoán dấu may change any word of the run, or only the word that just ended: a
    /// field that does not report its text cannot have earlier words checked before they go.
    pub fn set_whole_run(&mut self, on: bool) {
        if let Some(d) = self.diacritics_mut() {
            d.set_reach(if on {
                timsen::Reach::Run
            } else {
                timsen::Reach::LastWord
            });
        }
    }

    /// Ends the word just committed without ending the run, for a front end that resets the
    /// engine after each word it types into the field itself.
    pub fn end_word(&mut self) {
        if self.bian_open().is_some() {
            return;
        }
        if !self.preedit_text.is_empty() {
            return self.reset();
        }
        self.commit_text.clear();
        self.committed_now = true;
        self.preeditor.reset();
        self.keep_marks_until_next_key = false;
        self.keep_keys_until_next_key = false;
        self.syllable_meant = false;
        self.kept = None;
        self.unmarked = None;
    }

    /// `reset` where the cursor has not moved but the words before no longer lead to the next.
    pub(crate) fn reset_in_line(&mut self) {
        let line_end = std::mem::take(&mut self.line_end);
        self.reset();
        self.line_end = line_end;
    }

    /// `reset` for a front end that cannot show a change to the word just committed. The word still
    /// comes before the next one.
    pub fn reset_after_word(&mut self) {
        let before = self.word_before.take();
        let typed = self.last_typed.clone();
        self.reset_between_words();
        self.word_before = before;
        self.last_typed = typed;
    }

    /// `reset` where the cursor has not moved, as at a second space: the sentence goes on.
    pub fn reset_between_words(&mut self) {
        if self.bian_open().is_some() {
            return;
        }
        let sentence = (
            self.inside_sentence,
            self.erased_words,
            self.may_start_sentence,
            self.quote_open,
        );
        self.reset_in_line();
        (
            self.inside_sentence,
            self.erased_words,
            self.may_start_sentence,
            self.quote_open,
        ) = sentence;
    }

    /// Hands over the text waiting to be committed, in the output charset.
    pub fn pull_commit(&mut self) -> String {
        let text = std::mem::take(&mut self.commit_text);
        self.encode_text(&text)
    }

    /// Ends the word where it is, as when the field loses focus.
    pub fn commit_preedit(&mut self) {
        if self.bian_open().is_some() {
            return self.finish_bian();
        }
        if self.bian.is_some() {
            self.bian = Some(bian::typing::Typing::default());
        }
        self.finish_short_word();
        self.commit_preedit_and_reset(self.text_of_finished_word());
    }

    /// The field sent what it holds, as a chat's send button does: the last word was left alone,
    /// as a word typed on is.
    pub fn message_sent(&mut self) {
        if self.bian_open().is_some() {
            self.bian_sent();
            return self.reset();
        }
        self.commit_preedit_and_reset(String::new());
        if let Some(d) = self.diacritics_mut() {
            d.sent();
        }
        self.reset();
    }

    pub fn reset(&mut self) {
        if self.forget_bian() {
            return;
        }
        self.inside_sentence = false;
        self.quote_open = false;
        self.erased_words = false;
        self.may_start_sentence = false;
        self.next_tap = None;
        self.reopened_word = None;
        self.erased_word = None;
        self.erasing = None;
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        self.picked_from = None;
        self.choice_counted = None;
        self.suggested.clear();
        self.commit_preedit_and_reset(String::new());
        self.line_end.clear();
        self.word_before = None;
        self.forget_text_before_typed();
        self.forget_slips();
        if let Some(d) = self.diacritics_mut() {
            d.reset();
        }
    }

    /// The keys typed after a kept word.
    fn keys_after(&self, kept: &KeptWord) -> Vec<char> {
        self.raw_text().chars().skip(kept.keys).collect()
    }

    /// The keys after a kept word typed as a word of their own, when that is a dictionary word.
    fn tail_word(&self, kept: &KeptWord) -> Option<String> {
        let tail = self.keys_after(kept);
        self.word_of_keys(&tail)
    }

    /// The word a `g` after a kept word stands for, written for `ng` as in `nhưg` or `đúg`
    /// (`ddugs`): no Vietnamese syllable ends in `g` alone.
    fn shorthand_word(&self, kept: &KeptWord) -> Option<String> {
        let keys: Vec<char> = self.raw_text().chars().collect();
        let g = *keys.get(kept.keys)?;
        if !g.eq_ignore_ascii_case(&'g') {
            return None;
        }
        let n = if g.is_ascii_uppercase() { 'N' } else { 'n' };
        let (head, tail) = keys.split_at(kept.keys);
        let from_keys = self.typed_alone(head.iter().chain([&n]).chain(tail).copied());
        // A word Backspace brought back has keys without its marks, so the text shown comes first;
        // the keys alone can move a tone typed after the g (`gieefgs` is giếng).
        let mut from_shown = self.typed_alone([]);
        from_shown.rebuild_from_text(&format!("{}{n}", kept.shown));
        for &key in tail {
            from_shown.process_key(key, Mode::Vietnamese);
        }
        [from_shown, from_keys].into_iter().find_map(|typed| {
            let text = typed.get_processed_str(OutputOptions::NONE);
            let whole = typed.get_processed_str(OutputOptions::FULL_TEXT) == text;
            (whole && typed.is_vietnamese_word() && self.dictionary.contains(&text.to_lowercase()))
                .then_some(text)
        })
    }

    /// Whether the keys after the kept word only repeat the key that ended it, a key pressed
    /// twice rather than a word of its own: `ngườii` is not `người i`, but `thấyy` typed
    /// `thaaysy` is `thấy y`.
    fn repeats_last_key(&self, kept: &KeptWord) -> bool {
        let keys: Vec<char> = self.raw_text().chars().collect();
        let Some(&last) = kept.keys.checked_sub(1).and_then(|i| keys.get(i)) else {
            return false;
        };
        let tail = &keys[kept.keys..];
        !tail.is_empty() && tail.iter().all(|&c| c == last)
    }

    /// Whether typos are fixed here: as the Đoán dấu store says, or as set until one is attached.
    fn fixes_typos(&self) -> bool {
        (self.diacritics.as_ref()).map_or(self.fixing_typos, |d| d.fixes())
    }

    /// What a key that ends the word turns a kept word into: the one word a near touch makes of
    /// all its keys (`ngojy` with `y` beside `t`), two words when the keys split into two
    /// that go together (`côngty`, `duwjans`), else the word without the one key after
    /// it (`đượcd`), pressed once or more. A digit stays unless the input method uses it (VNI): in
    /// Telex it is rarely typed by mistake.
    fn fixed_kept_word(&self, kept: &KeptWord, shown: &str) -> Option<String> {
        if self.keeps_tail(kept, shown) {
            return None;
        }
        if let Some(word) = self.touched_whole_word() {
            return Some(word);
        }
        if self.drops_extra_keys
            && let Some(word) = self.shorthand_word(kept)
        {
            return Some(word);
        }
        let tail = (!self.repeats_last_key(kept))
            .then(|| self.tail_word(kept))
            .flatten();
        // A word with a capital after a small letter starts a name (`cooAn`), whatever case the
        // keys that shaped that letter were.
        let name_follows = kept.shown.chars().last().is_some_and(char::is_lowercase)
            && (tail.as_deref()).is_some_and(|word| word.starts_with(char::is_uppercase));
        // Reading a key as the one beside it is a typo fix: none while fixing is off.
        if self.fixes_typos()
            && let Some(word) = self.tone_key_whole_word(
                kept.keys,
                crate::text::without_tones(shown).1 > 0,
                name_follows,
            )
        {
            return Some(word);
        }
        if !self.drops_extra_keys {
            return None;
        }
        if let Some(name) = tail.as_ref().filter(|_| name_follows) {
            return Some(format!("{} {name}", kept.shown));
        }
        if let Some(words) = self.split_words(kept, shown, tail) {
            return Some(words);
        }
        if self.slip_fixes_whole_word() {
            return None;
        }
        self.word_without_stray_key(kept)
    }

    /// The two words the keys type one after the other, the second on `tail` or begun elsewhere:
    /// the j of `duwjans` goes to dự before án, though the first word the keys make is dựa. Of
    /// several ways the one whose words go together best is taken. `shown` is the word as the
    /// field shows it.
    fn split_words(&self, kept: &KeptWord, shown: &str, tail: Option<String>) -> Option<String> {
        let tail = tail.map(|word| (kept.shown.clone(), word));
        let Some(d) = &self.diacritics else {
            return tail.map(|(first, second)| format!("{first} {second}"));
        };
        let mut best: Option<(f64, String, String)> = None;
        for (first, second) in tail.into_iter().chain(self.splits_elsewhere(kept)) {
            let margin = d.pair_margin(&first.to_lowercase(), &second.to_lowercase());
            if best.as_ref().is_none_or(|(most, ..)| margin > *most) {
                best = Some((margin, first, second));
            }
        }
        let (margin, first, second) = best?;
        let least = self.least_split_margin(d, shown);
        // One plain letter is rather a key of the near word: `ddeeo` is no đê o.
        let one_letter = second.len() == 1 && least.is_finite();
        (margin >= least && !one_letter).then(|| format!("{first} {second}"))
    }

    /// The ways the keys type two dictionary words, the second perhaps an English one.
    fn splits_elsewhere(&self, kept: &KeptWord) -> Vec<(String, String)> {
        let keys: Vec<char> = self.raw_text().chars().collect();
        if !keys.iter().all(char::is_ascii_alphabetic) || has_one_key(&keys[kept.keys..]) {
            return Vec::new();
        }
        let split = |at: usize| {
            let (first, second) = keys.split_at(at);
            let first = self.word_of_keys(first)?;
            let second = (self.word_of_keys(second)).or_else(|| self.english_of_keys(second))?;
            // Two plain words may as well be a name or a word of another language.
            let plain = |word: &String| without_diacritics(word) == *word;
            (!plain(&first) || !plain(&second)).then_some((first, second))
        };
        (1..keys.len()).filter_map(split).collect()
    }

    /// How well two words must go together for the keys shown as `shown` to be split into them
    /// rather than be one word with a slip: `thuwe` is thử or thứ, not thư e.
    fn least_split_margin(&self, d: &Diacritics, shown: &str) -> f64 {
        // A copy, so that asking changes nothing; the commit sets these on the one it uses.
        let mut d = d.clone();
        d.set_wide(self.wide_fixing && self.preeditor.input_method().name == "Telex");
        d.set_slip_choosing(self.slip_choosing);
        let table = d.wide_table();
        let words = self.words_near_wide_ahead(table.as_deref());
        if d.would_fix(shown, &words) {
            SPLIT_MARGIN_OVER_FIX
        } else if (words.iter()).any(|near| self.dictionary.contains(&near.word.to_lowercase())) {
            SPLIT_MARGIN_OVER_NEAR
        } else {
            f64::NEG_INFINITY
        }
    }

    /// The dictionary word `keys` type as a word of their own.
    fn word_of_keys(&self, keys: &[char]) -> Option<String> {
        let typed = self.typed_alone(keys.iter().copied());
        let text = typed.get_processed_str(OutputOptions::NONE);
        // After a digit the engine reads only the last syllable; the keys must be one word.
        let whole = typed.get_processed_str(OutputOptions::FULL_TEXT) == text;
        (whole && typed.is_vietnamese_word() && self.dictionary.contains(&text.to_lowercase()))
            .then_some(text)
    }

    fn english_of_keys(&self, keys: &[char]) -> Option<String> {
        let word: String = keys.iter().collect();
        (keys.len() >= LEAST_GLUED_ENGLISH && self.english_words.contains(&word.to_lowercase()))
            .then_some(word)
    }

    /// Whether the keys after the kept word stay, as the user or a word list has them.
    fn keeps_tail(&self, kept: &KeptWord, shown: &str) -> bool {
        !self.drop_kept_tail
            || self.taken_back.as_deref() == Some(shown)
            || self.keep_guard.contains(&shown.to_lowercase())
            || crate::chat_words::holds(shown)
            || self.kept_spelling(shown)
            || elongated::is_stretched(shown, &self.keys_after(kept))
    }

    /// The kept word, when only one key pressed once or more follows it.
    fn word_without_stray_key(&self, kept: &KeptWord) -> Option<String> {
        let tail = self.keys_after(kept);
        // Several keys hold more of the word than a stray one: the typo fix reads them all.
        if !has_one_key(&tail) {
            return None;
        }
        let keys = self.preeditor.input_method().keys();
        let tail_is_keys =
            (tail.iter()).all(|c| c.is_alphabetic() || keys.contains(&c.to_ascii_lowercase()));
        tail_is_keys.then(|| kept.shown.clone())
    }

    /// Whether one slip of all the keys types a dictionary word, which slip fixing weighs against
    /// the words around it: `khoomg` is không with n for m, not khôm and a stray g.
    fn slip_fixes_whole_word(&self) -> bool {
        if self.slip_margin.is_none() {
            return false;
        }
        let keys = self.raw_text();
        if !keys.chars().all(|c| c.is_ascii_alphabetic()) {
            return false;
        }
        (self.words_near(&keys).iter())
            .any(|near| self.dictionary.contains(&near.word.to_lowercase()))
    }

    /// Whether the last key started keeping a word, which sends the app nothing to rewrite.
    pub fn kept_at_last_key(&self) -> bool {
        self.kept
            .as_ref()
            .is_some_and(|kept| kept.keys + 1 == self.raw_text().chars().count())
    }

    /// Whether the key can compose a word, as a letter does, or a digit in VNI.
    pub fn composes_with(&self, key_val: u32) -> bool {
        if let Some(bian) = self.bian_open() {
            return bian.composes_with(key_char(key_val));
        }
        self.preeditor.can_process_key(key_char(key_val))
    }

    /// Whether the word shows the keys as typed rather than the Vietnamese they compose.
    pub fn shown_as_typed(&self) -> bool {
        if let Some(bian) = self.bian_open() {
            return self.preedit_text.trim_start() == bian.keys();
        }
        self.get_preedit_string() == self.raw_text()
    }

    /// The front end rebuilds the word being typed, or with nothing typed takes `text` back from
    /// the field to type on. The field then no longer holds the run where its changes would go,
    /// so the run ends without changing anything.
    /// Takes back text of the last commit to type on, as Backspace right after it does: a
    /// macro's text stays the macro's.
    pub fn reopen_committed(&mut self, text: &str) {
        if self.bian_open().is_some() {
            return self.reopen_bian(text);
        }
        let put_back = self.word_put_back(text);
        let typed = self.typed_word_shown_as(text);
        self.forget_slips();
        let (from_macro, from_abbreviation, from_swipe) = (
            self.last_commit_macro,
            self.last_commit_abbreviation,
            self.last_commit_swipe,
        );
        let expanded = !text.is_empty() && self.expanded_from == text;
        if expanded {
            if self.expanded_correction
                && let Some(d) = &self.diacritics
            {
                d.correction_taken_back(text);
            } else if self.expanded_correction
                && let Some(learning) = &self.shell_learning
            {
                learning.drop_correction(&text.to_lowercase());
            }
            self.expanded_from.clear();
            self.expanded_correction = false;
            self.unjudged.clear();
        }
        let dropped_tail = !text.is_empty() && std::mem::take(&mut self.tail_dropped_from) == text;
        let kept = expanded || dropped_tail || self.left_as_typed.as_deref() == Some(text);
        let taken_back = (!text.is_empty() && kept).then(|| text.to_string());
        if let Some(d) = self.diacritics_mut() {
            d.taken_back(text);
            if dropped_tail {
                d.taken_back_with_tail();
            }
        }
        self.rebuild_from_text(text);
        self.reopen_late_tone(text);
        self.type_again = typed.filter(|_| taken_back.is_none() && put_back.is_none());
        // A word begun by a key put back stays as typed when reopened.
        self.hold_rebuilt_word(put_back);
        if let Some(d) = self.diacritics_mut() {
            d.reopen_settled();
        }
        // The word is being typed again, so it no longer comes before the next one.
        self.shell_context.pop();
        self.word_before = None;
        self.commits_macro = from_macro;
        self.commits_abbreviation = from_abbreviation;
        if from_swipe.is_some() {
            self.commits_swipe = from_swipe;
        }
        self.taken_back = taken_back;
        // A word Space split or shortened is not the one the field showed, so it is no typo.
        let shown_whole = self.last_word.as_deref() == Some(text);
        self.reopened_word = None;
        if shown_whole && !expanded && !from_macro && !from_abbreviation && from_swipe.is_none() {
            self.reopen_word(text.to_string());
        }
    }

    /// Typing next replaces `word`, which then counts toward correcting it.
    fn reopen_word(&mut self, word: String) {
        self.reopened_since = match (&self.shell_learning, &self.diacritics) {
            (Some(learning), _) if !self.corrects => learning.epoch(),
            (_, Some(d)) => d.learning_epoch(),
            _ => 0,
        };
        self.reopened_word = Some(word);
        self.erased_word = None;
    }

    /// Ends the time Backspace can take the abbreviation last expanded back. Returns whether there
    /// was one.
    pub(crate) fn accept_expansion(&mut self) -> bool {
        !std::mem::take(&mut self.unjudged).is_empty()
    }

    pub fn rebuild_from_text(&mut self, text: &str) {
        // No text tells the BiAn keys that typed it.
        if self.bian_open().is_some() {
            return self.reset();
        }
        // Backspace may rebuild a word begun by a key put back.
        let put_back = self.key_put_back_kept_by(text);
        self.type_again = None;
        self.late_tone = None;
        self.keys_guessed = true;
        self.forget_slips();
        let opens = self.opens_word();
        // The held word stays held; any other word, or none, starts free.
        if self.taken_back.as_deref() != Some(text) {
            self.taken_back = None;
        }
        self.fix_undoable = false;
        self.earlier_fix_undoable = false;
        self.slip_offerable = false;
        self.revertable = false;
        // Text from the field is no swiped word.
        self.commits_swipe = None;
        self.swipe_shown = None;
        if self.preedit_text.is_empty()
            && !self.private_field
            && let Some(d) = self.diacritics_mut()
        {
            d.reset();
        }
        if self.preedit_text.is_empty() {
            self.line_end.reopen(text);
        }
        self.rebuild_preedit(text);
        self.erasing = None;
        self.erase_seen = true;
        // Text from the field was not typed over the word erased.
        if self.reopened_word.is_some() && self.reopened_word == self.erased_word {
            self.reopened_word = None;
        }
        self.word_may_start(opens);
        self.hold_rebuilt_word(put_back);
    }

    /// Whether a letter would begin a word: Đoán dấu splits words at digits as well.
    fn opens_word(&self) -> bool {
        // Another charset can end a word with a symbol, as VIQR does with a mark (`hoa``).
        if self.output_charset == "Unicode" {
            !self.preedit_text.ends_with(char::is_alphabetic)
        } else {
            !self.get_preedit_string().ends_with(char::is_alphabetic)
        }
    }

    fn word_may_start(&mut self, opens: bool) {
        if opens
            && !self.opens_word()
            && let Some(d) = self.diacritics_mut()
        {
            d.word_starts();
        }
    }

    /// Backspace shows again the start of the word it erases into, which began before.
    fn word_shown_again(&mut self, opens: bool) {
        if opens
            && !self.opens_word()
            && let Some(d) = self.diacritics_mut()
        {
            d.word_shown_again();
        }
    }

    fn rebuild_preedit(&mut self, text: &str) {
        self.forget_taps();
        self.broken_short_word = None;
        self.kept_before_own = None;
        self.kept = None;
        self.unmarked = None;
        self.rebuilt = None;
        self.preeditor.rebuild_from_text(text);
        if !self.keep_guard.is_empty() && self.get_preedit_string() != text {
            // The keys typed again here commit nothing to the field, so Đoán dấu must not see them.
            let diacritics = self.diacritics.take();
            let committed_now = self.committed_now;
            self.rebuild_kept_word(text);
            (self.diacritics, self.committed_now) = (diacritics, committed_now);
        }
        self.keep_marks_until_next_key = false;
        self.keep_keys_until_next_key = false;
        self.keys_by_context = false;
        self.settle_keys();
        self.note_rebuilt_word(text);
        self.preedit_text = self.get_preedit_string();
        self.commit_text.clear();
    }

    /// A word kept with keys after it, like `đượcd`, does not compose from its letters: the
    /// longest dictionary word it starts with is rebuilt and the rest typed again as keys.
    fn rebuild_kept_word(&mut self, text: &str) {
        let chars: Vec<char> = text.chars().collect();
        for end in (1..chars.len()).rev() {
            let head: String = chars[..end].iter().collect();
            let tail = &chars[end..];
            if !tail.iter().all(char::is_ascii_alphanumeric)
                || !self.dictionary.contains(&head.to_lowercase())
            {
                continue;
            }
            self.preeditor.rebuild_from_text(&head);
            if self.get_preedit_string() != head {
                continue;
            }
            // Typing the keys shows whether they break the word; `hòa` is `hò` and an `a` that composes.
            self.kept = None;
            self.commit_text.clear();
            self.preedit_text = head;
            self.retyping_kept = true;
            for &c in tail {
                self.process_key_event(c as u32, 0);
            }
            self.retyping_kept = false;
            if self.commit_text.is_empty() && self.get_preedit_string() == text {
                return;
            }
        }
        self.kept = None;
        self.preeditor.rebuild_from_text(text);
    }
}
