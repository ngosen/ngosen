// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The typing engine for programs that take the crate as Rust, such as a touch keyboard: the
//! rules the C interface applies, without handles or file descriptors.

use std::collections::HashSet;
use std::sync::Arc;

use bamboo_core::{Config, ToneStyle};

use crate::dry::Dry;
use crate::engine::{
    BambooEngine, Dictionary, INPUT_METHOD_NAMES, KEY_BACKSPACE, KEY_RETURN, LISTED_WORDS, Tried,
    TriedWord, WordList, input_method_by_name,
};
use crate::macro_table::MacroTable;
use crate::text::{only_adds_marks, only_adds_tone, without_tone_position};
use raw_word::{RawWord, Step};

mod expand;
mod raw_word;
mod store;
pub use crate::convert::LetterCase;
pub use crate::engine::LearningMode;
pub use crate::engine::bian::hints::{EndKey, KeyHints, NextKey, PhraseHint};
pub use crate::engine::bian::layout::BianLayout;
pub use crate::engine::bian::shortcuts::BianLevel;
pub use crate::engine::bian::typing::ShorterWay;
pub use bamboo_core::{BracketMode, W2uMode};
pub use expand::{ChatShorthand, Macros};
pub use store::Store;

/// The names `Settings::input_method` takes, in the order the Linux addon lists them.
pub const INPUT_METHODS: [&str; 7] = INPUT_METHOD_NAMES;

/// The name of the BiAn method for `Settings::input_method`: one key each for the onset, the vowels
/// and the final of a syllable, then Space or a tone key (`vvtj` is việt). It is not in
/// [`INPUT_METHODS`]: a program offers it once it handles the open Space below.
///
/// A tone key commits the word and leaves the Space after it open: `preedit` is then `" "`, or
/// `" "` and the next word, and a comma or the like takes its place. Guesses, suggestions, swipes
/// and `raw_after_slash` do nothing with this method; macros and abbreviations expand only in a
/// word typed in Telex. `rebuild` drops the word being typed, as no text tells its keys.
pub const BIAN: &str = "BiAn";

/// The charsets [`convert_text`] takes, as the C interface's `GetCharsetNames` lists them:
/// "Unicode" first, the rest by name.
pub fn charset_names() -> Vec<String> {
    let mut names: Vec<String> = bamboo_core::advanced::charset_names()
        .map(String::from)
        .collect();
    names[1..].sort();
    names
}

/// Whether `name` is one of [`charset_names`].
pub fn is_charset(name: &str) -> bool {
    // The engine also reads aliases such as `TCVN3`, then types Unicode with corrections off.
    bamboo_core::advanced::charset_names().any(|listed| listed == name)
}

/// Converts `text` between two charsets named as in [`charset_names`], changing the letter case
/// or dropping diacritics on the way, as the C interface's `ConvertText` does. `None` for an
/// unknown charset name.
pub fn convert_text(
    text: &str,
    from: &str,
    to: &str,
    case: LetterCase,
    strip_diacritics: bool,
) -> Option<String> {
    Some(crate::convert::convert(
        text,
        from.parse().ok()?,
        to.parse().ok()?,
        case,
        strip_diacritics,
    ))
}

/// The word lists engines share, built once and cheap to clone.
#[derive(Clone)]
pub struct Lists {
    dictionary: Arc<Dictionary>,
    english: Arc<WordList>,
    keep: Arc<WordList>,
    /// The words `with_kept_words` added to `keep`.
    own: Arc<WordList>,
}

impl Lists {
    /// `english` and `keep` hold one word per line, as `data/english-common.txt` and
    /// `data/keep-words.txt` do; empty text leaves that list out. The Vietnamese spelling list is
    /// built in.
    pub fn new(english: &str, keep: &str) -> Lists {
        Lists {
            dictionary: Arc::new(words_of(LISTED_WORDS).collect()),
            english: Arc::new(words_of(english).collect()),
            keep: Arc::new(words_of(keep).collect()),
            own: Arc::default(),
        }
    }

    /// The same lists with the built-in Vietnamese spelling list plus the words of `add` and less
    /// those of `remove`, one per line. Each call starts again from the built-in list, so a newer
    /// one still arrives with a release; the other lists are shared, not built again.
    pub fn with_dictionary_edits(&self, add: &str, remove: &str) -> Lists {
        let removed: HashSet<String> = words_of(remove)
            .map(|word| without_tone_position(&word))
            .collect();
        let dictionary: Dictionary = (words_of(LISTED_WORDS).chain(words_of(add)))
            .filter(|word| !removed.contains(&without_tone_position(word)))
            .collect();
        Lists {
            dictionary: Arc::new(dictionary.with_removed(removed)),
            english: Arc::clone(&self.english),
            keep: Arc::clone(&self.keep),
            own: Arc::clone(&self.own),
        }
    }

    /// The same lists with the words of `add`, one per line, also kept as typed, as those of
    /// `keep` are: a word of the user's own that looks like a slip (`tbong`) is then never fixed,
    /// unless the user typed over it often enough to teach a correction.
    /// Keys that spell a listed Vietnamese word still type it (`conf` for còn). Words add up over
    /// calls, so start from the lists without them when they change; the other lists are shared.
    pub fn with_kept_words(&self, add: &str) -> Lists {
        let more = |list: &WordList| {
            let words = list.iter().map(str::to_string);
            Arc::new(words.chain(words_of(add)).collect())
        };
        Lists {
            dictionary: Arc::clone(&self.dictionary),
            english: Arc::clone(&self.english),
            keep: more(&self.keep),
            own: more(&self.own),
        }
    }
}

/// Lines as the C interface reads a word file, so both build the same lists.
fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .filter(|line| !line.is_empty())
        .map(str::to_lowercase)
}

/// What the user can choose. Everything else is as the Linux addon sets it by default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// One of the names the Linux addon lists, such as "Telex" or "VNI". Any other name gives an
    /// input method without rules.
    pub input_method: String,
    /// Tone marks on the newer place, as in "hoà", rather than "hòa"; the Linux "Use oà, uý".
    pub modern_tone_place: bool,
    pub teencode: bool,
    /// One key for a two-letter final in Telex: `g` for ng, `h` for nh, `k` for ch; the Linux
    /// "ShortFinals".
    pub short_finals: bool,
    /// One key for a two-letter onset in Telex: `z` for đ, `f` for ph, `j` for gi, `q` for qu; the
    /// Linux "ShortOnsets".
    pub short_onsets: bool,
    /// Where `w` alone types `ư`; the Linux "Type w to Produce ư".
    pub w2u: W2uMode,
    /// Where `[` and `]` type `ơ` and `ư`; the Linux bracket setting.
    pub brackets: BracketMode,
    /// A word that starts with `/`, such as `/dd` or a path, goes to the app as typed.
    pub raw_after_slash: bool,
    /// A word no Vietnamese spelling allows goes back to the keys typed (`windows`, not
    /// `wịndows`); the Linux "Restore keys for non-Vietnamese words".
    pub restore_non_vietnamese: bool,
    /// Keys that spell both an English word and a syllable, such as `is` and í, stay English where
    /// nothing before them tells; needs `restore_non_vietnamese`. The Linux "PreferEnglish".
    pub prefers_english: bool,
    /// Whether `set_drop_kept_tail` may split a word or drop the keys after it (`đượcd`). The
    /// Linux "DropExtraKeys".
    pub drops_extra_keys: bool,
    /// The charset of the text given to the field, one of [`charset_names`]. Another name types
    /// Unicode. Other than Unicode, what reads the field's text back is off, as on Linux: the
    /// take-backs give None, and `rebuild` and `reopen_committed` take only plain letters.
    pub output_charset: String,
    /// With [`BIAN`], ends a code that is no word as the word it most likely lacks the tone key of
    /// (`mkt` as một).
    pub bian_adds_missing_tone: bool,
    /// With [`BIAN`], types lý, mỹ and the like with the keys of lí and mĩ, and the reverse.
    pub bian_writes_y: bool,
    /// With [`BIAN`], which shorter ways to type are on.
    pub bian_level: BianLevel,
    /// With [`BIAN`], which keys type the vowels.
    pub bian_layout: BianLayout,
    /// With [`BIAN`], offers words while `set_suggesting` is on: those likely to come next, and
    /// after one or two keys those they may go on to, less the ones a single key ends. Backspace
    /// after a pick is then as after a typed word: `reopen_committed` opens the picked one.
    pub bian_offers_words: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            input_method: "Telex".to_string(),
            modern_tone_place: true,
            teencode: false,
            short_finals: false,
            short_onsets: false,
            w2u: W2uMode::NonStart,
            brackets: BracketMode::Disabled,
            raw_after_slash: false,
            restore_non_vietnamese: true,
            prefers_english: false,
            drops_extra_keys: true,
            output_charset: "Unicode".to_string(),
            bian_adds_missing_tone: true,
            bian_writes_y: false,
            bian_level: BianLevel::default(),
            bian_layout: BianLayout::default(),
            bian_offers_words: false,
        }
    }
}

/// How boldly Đoán dấu fixes a syllable nothing knows (`phmi` to `phim`): the Linux addon's
/// "Fix mistyped words" and its "How boldly to fix" levels. A bolder level fixes more typos and
/// changes more words typed as meant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fixing {
    Off,
    #[default]
    Cautious,
    Medium,
    Strong,
}

impl Fixing {
    /// How far a fix must outscore the word as typed, as the Linux addon sets it.
    pub(crate) fn margin(self) -> Option<f64> {
        match self {
            Fixing::Off => None,
            Fixing::Cautious => Some(4.0),
            Fixing::Medium => Some(3.0),
            Fixing::Strong => Some(2.0),
        }
    }
}

/// How Đoán dấu guesses where a store is set. By default mistyped syllables are fixed at
/// `Fixing::Cautious` and no marks are added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guessing {
    /// A word typed without marks that is a word as it is ("nha", "chua") keeps no added marks
    /// and is learned as typed: its marks were left out on purpose.
    pub plain_words_meant: bool,
    /// The first word of a run gets marks like the words after it, though no word comes before
    /// it to go on. Off, it is left as typed: the guess is wrong about one time in four there.
    pub first_word_marked: bool,
    /// After a word and a Space, `suggestions` offers the words likely to come next however
    /// unsure the first is.
    pub next_words_always: bool,
    /// Only the key right after a word may change it: punctuation or Enter typed after its Space
    /// leaves it as the Space did.
    pub space_settles: bool,
    /// No word changes, so `take_change` gives nothing: Đoán dấu only learns from the words
    /// typed, for `suggestions` to offer.
    pub changes_nothing: bool,
    /// Marks are added to words typed without them (`toi di hoc` to `toi đi học`), as the Linux
    /// addon's "Add marks to words typed without them" does. Off, `take_change` gives no change
    /// that only adds or moves marks: mistyped syllables are still fixed as `fixing` allows, with
    /// no marks when their keys typed none (`xem phmi` to `xem phim`) and the fixed word's marks
    /// when they did (`tooi gox phmis` to `tôi gõ phím`), and a word may still go back to its keys
    /// (`tét` to `test`). Fixing syllables needs a store, which still learns the words typed with marks
    /// when its learning is on. With `changes_nothing`, nothing changes either way.
    /// `set_suggesting` and `set_correcting` stay separate switches; the Linux addon offers
    /// suggestions with this off only while typo fixing is on.
    pub adds_marks: bool,
    /// How boldly mistyped syllables are fixed. `Fixing::Off` fixes none and leaves `adds_marks`
    /// as it is, as the Linux addon's two switches do. It also decides, with or without a store,
    /// whether Space may read a key as the tone key beside it (`huowang` to `hướng`).
    pub fixing: Fixing,
}

/// A key the engine may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A typed character, Space and punctuation included.
    Char(char),
    Backspace,
    Enter,
}

impl Key {
    fn key_value(self) -> u32 {
        match self {
            // U+FF00..U+FFFF would read as function keys such as BackSpace; X11 sends them so.
            Key::Char(c @ '\u{ff00}'..='\u{ffff}') => 0x0100_0000 | c as u32,
            Key::Char(c) => c as u32,
            Key::Backspace => KEY_BACKSPACE,
            Key::Enter => KEY_RETURN,
        }
    }
}

/// The engine of one text field. Make a new one for each field: a field that turns private keeps
/// its engine private.
pub struct Typing {
    engine: BambooEngine,
    store: Option<Store>,
    guessing: Guessing,
    macros: Option<Macros>,
    shorthand: Option<ChatShorthand>,
    /// The keys the last key dropped or expanded, and what it committed, until anything else.
    dropped: Option<(String, String)>,
    counting_plain: bool,
    /// None unless a word that starts with `/` is typed as it is.
    raw_word: Option<RawWord>,
    /// Where `raw_word` stood before the last swipe, for a swipe taken back.
    raw_before_swipe: Option<RawWord>,
}

enum SpaceCommits {
    Nothing,
    Word(String),
    /// More than one word, as a macro may give, which no word score stands for.
    Other,
}

/// What a key would do, as `Typing::key`, `preedit` and `take_commit` would then tell.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Peek {
    pub took: bool,
    pub preedit: String,
    pub commit: String,
    /// What `take_change` would then give. A key that fills a long sentence learns from it first,
    /// which a peek does not, so apply what `take_change` gives after `key`.
    pub change: Option<(String, String)>,
}

fn new_engine(settings: &Settings, lists: &Lists) -> BambooEngine {
    let dictionary = Arc::clone(&lists.dictionary);
    let macros = Arc::new(MacroTable::new(std::iter::empty()));
    let mut engine = if settings.input_method == BIAN {
        BambooEngine::new_bian(dictionary, macros)
    } else {
        let method = input_method_by_name(&settings.input_method);
        BambooEngine::new(method, dictionary, macros)
    };
    engine.bian_adds_missing_tone = settings.bian_adds_missing_tone;
    engine.bian_writes_y = settings.bian_writes_y;
    engine.bian_level = settings.bian_level;
    engine.bian_layout = settings.bian_layout;
    engine.bian_offers_words = settings.bian_offers_words;
    engine.english_words = Arc::clone(&lists.english);
    engine.keep_guard = Arc::clone(&lists.keep);
    engine.own_words = Arc::clone(&lists.own);
    engine.teencode = settings.teencode;
    engine.short_finals = settings.short_finals;
    engine.short_onsets = settings.short_onsets;
    engine.auto_non_vn_restore = settings.restore_non_vietnamese;
    engine.prefers_english = settings.prefers_english;
    engine.drops_extra_keys = settings.drops_extra_keys;
    let charset = match is_charset(&settings.output_charset) {
        true => settings.output_charset.clone(),
        false => "Unicode".to_string(),
    };
    engine.set_output_charset(charset);
    // Macros are on by default on Linux; with no table that only keeps digits in the word.
    engine.macro_enabled = true;
    engine.auto_capitalize_macro = true;
    engine.preeditor.set_config(config(settings));
    engine.space_slip.off = true;
    engine
}

impl Typing {
    pub fn new(settings: &Settings, lists: &Lists) -> Typing {
        Typing {
            engine: new_engine(settings, lists),
            store: None,
            guessing: Guessing::default(),
            macros: None,
            shorthand: None,
            dropped: None,
            counting_plain: true,
            raw_word: (settings.raw_after_slash && settings.input_method != BIAN)
                .then(RawWord::new),
            raw_before_swipe: None,
        }
    }

    /// Types `key`. False means the engine left the key to the caller, which then sends it to the
    /// field itself; either way, read `preedit` and `take_commit` afterwards.
    pub fn key(&mut self, key: Key) -> bool {
        match self.raw_word.as_mut().map(|raw| raw.step(key)) {
            Some(Step::Type) | None => {}
            Some(step) => {
                if matches!(step, Step::Start) {
                    // The words before no longer lead to the next one.
                    self.engine.reset_in_line();
                }
                self.engine.note_key_passed_on(key.key_value(), 0);
                self.engine.next_tap = None;
                self.engine.dropped_word.clear();
                self.dropped = None;
                return false;
            }
        }
        let took = self.engine.process_key_event(key.key_value(), 0);
        match key {
            // The next command does not go on from this one.
            Key::Enter => self.engine.shell_context.clear(),
            // The field may have lost the space before, so the next letters may go on a word.
            Key::Backspace if !took => self.engine.shell_context.clear(),
            _ => {}
        }
        let dropped = &self.engine.dropped_word;
        self.dropped =
            (!dropped.is_empty()).then(|| (dropped.clone(), self.engine.commit_text.clone()));
        took
    }

    /// `key` for a tap on a touch screen: `near` are the other letters the finger may have meant,
    /// each with how likely it is against `key`, at most 1. Once the word ends, a slip to one of
    /// them is fixed more readily the likelier it is; 0 rules it out. Letters not in `near` keep
    /// the keyboard-row guess.
    pub fn key_tapped(&mut self, key: Key, near: &[(char, f64)]) -> bool {
        let near = (near.iter())
            .filter(|&&(c, odds)| c.is_ascii_alphabetic() && odds >= 0.0)
            .map(|&(c, odds)| (c.to_ascii_lowercase() as u8, odds.min(1.0)))
            .collect();
        self.engine.next_tap = Some(near);
        self.key(key)
    }

    /// What `key` would do, leaving this engine and the store as they are: a copy of the engine
    /// types it, with what Đoán dấu would change. Backspace right after a commit is tried as the
    /// engine takes it, without the take-backs `take_back_pick` and `undo_fix` make.
    pub fn peek(&self, key: Key) -> Peek {
        if self.leaves_to_app(key) {
            return Peek {
                took: false,
                preedit: self.engine.preedit_text.clone(),
                commit: String::new(),
                change: None,
            };
        }
        let _dry = Dry::enter();
        let mut scratch = self.engine.clone();
        let took = scratch.process_key_event(key.key_value(), 0);
        Peek {
            took,
            preedit: scratch.preedit_text.clone(),
            commit: scratch.pull_commit(),
            // Pulling copies the sentence, which a key that changes nothing need not pay for.
            change: (scratch.has_field_change())
                .then(|| scratch.pull_field_change())
                .flatten(),
        }
    }

    /// Whether `key` would go to the app as typed, inside a word that starts with `/`.
    fn leaves_to_app(&self, key: Key) -> bool {
        self.raw_word
            .is_some_and(|mut raw| !matches!(raw.step(key), Step::Type))
    }

    /// For a touch keyboard weighing the keys near a touch: how likely each of `keys` is next, by
    /// the words that grow from the word it would make, after the words before; Space by the word
    /// it ends, as the field would get it. Only the scores of one call compare. Another key that
    /// ends the word, or that the engine leaves to the field, scores 0. With `learned` false, as in
    /// a field that asks for no personalized learning, and always in a private field, only the
    /// table counts. All 0 without a store, and when Space is tried but would put a macro or an
    /// abbreviation in place of the word: no key is likelier then. In BiAn also all 0 before a
    /// word's first key.
    pub fn rank_keys(&self, keys: &[Key], learned: bool) -> Vec<f64> {
        let chars = keys.iter().map(|key| match key {
            Key::Char(c) => *c,
            _ => '\0',
        });
        if let Some(weights) = (self.engine).rank_bian_keys(&chars.collect::<Vec<_>>(), learned) {
            return weights;
        }
        let Some(d) = &self.engine.diacritics else {
            return vec![0.0; keys.len()];
        };
        let space = keys.contains(&Key::Char(' ')).then(|| self.space_commits());
        if matches!(space, Some(SpaceCommits::Other)) {
            return vec![0.0; keys.len()];
        }
        let learned = learned && !self.engine.private_field;
        let tried: Vec<_> = (keys.iter())
            .map(|&key| match (key, &space) {
                (Key::Char(' '), Some(SpaceCommits::Word(word))) => Some(Tried::Ends {
                    word: word.clone(),
                    guessed: !self.engine.private_field && !self.engine.swiped_open(),
                }),
                (Key::Char(' '), _) => None,
                _ if self.leaves_to_app(key) => None,
                _ => self.word_after(key).map(Tried::Grows),
            })
            .collect();
        d.key_weights(&tried, learned)
    }

    /// What Space commits in place of the word shown: `tienf` shows tièn and commits tiền.
    fn space_commits(&self) -> SpaceCommits {
        if self.engine.preedit_text.is_empty() {
            return SpaceCommits::Nothing;
        }
        let _dry = Dry::enter();
        let mut scratch = self.engine.clone();
        scratch.commit_text.clear();
        // Đoán dấu's guess at a word end takes milliseconds.
        scratch.diacritics = None;
        scratch.process_key_event(Key::Char(' ').key_value(), 0);
        let commit = scratch.pull_commit();
        match crate::engine::words_of(&commit)[..] {
            [] => SpaceCommits::Nothing,
            [word] => SpaceCommits::Word(word.into()),
            _ => SpaceCommits::Other,
        }
    }

    /// The word `key` would make, as composed and as its keys; None for a key that types no letter
    /// of it.
    fn word_after(&self, key: Key) -> Option<TriedWord> {
        if !matches!(key, Key::Char(_)) {
            return None;
        }
        let _dry = Dry::enter();
        let mut scratch = self.engine.clone();
        scratch.commit_text.clear();
        let (before, _) = scratch.word_and_keys();
        let took = scratch.process_key_event(key.key_value(), 0);
        let (typed, keys) = scratch.word_and_keys();
        let tone_only = only_adds_tone(&before, &typed);
        // A key that reshapes a mark is hardly meant for that: only the words its keys spell count
        // then (`phơ` + `o` spells nothing; `mạo` + `r` is `major`).
        let typed = if only_adds_marks(&before, &typed) {
            typed
        } else {
            keys.clone()
        };
        (took && scratch.pull_commit().is_empty()).then_some(TriedWord {
            typed,
            keys,
            tone_only,
        })
    }

    /// Whether the input method composes words with `key`, as VNI does with digits and VIQR with
    /// marks, so a caller that sends some keys to the field itself knows to pass this one on.
    pub fn composes_with(&self, key: Key) -> bool {
        matches!(key, Key::Char(_)) && self.engine.composes_with(key.key_value())
    }

    /// The word being typed, as the field shows it before the cursor.
    pub fn preedit(&self) -> &str {
        &self.engine.preedit_text
    }

    /// The keys typed for the word being typed (`tieengs`). With `composed_text`, a lock-word key
    /// can keep either form: the Linux addon commits the word shown, then calls `reset`.
    pub fn raw_text(&self) -> String {
        self.engine.raw_text()
    }

    /// The word the keys compose (`tiếng`), with its marks even while the preedit shows the keys;
    /// empty when the spelling rules reject it. With [`BIAN`], the word as shown.
    pub fn composed_text(&self) -> String {
        self.engine.composed_text()
    }

    /// With [`BIAN`], the keys that can follow, for a box that helps someone learning it; None in
    /// another method, in a word typed in Telex and in an English word opened again.
    pub fn key_hints(&self) -> Option<KeyHints> {
        self.engine.bian_hints()
    }

    /// With [`BIAN`], for Backspace once the Space after a word is gone: the text the word or phrase
    /// left in the field. If the field ends with it, give it to `reopen_committed`; replace it with
    /// `preedit`, then type the Backspace.
    pub fn last_ended(&self) -> Option<String> {
        self.engine.bian_last_ended()
    }

    /// With [`BIAN`], a shorter way the level set has for the word the last key ended, to show the
    /// user; None once the next word starts.
    pub fn shorter_way(&self) -> Option<ShorterWay> {
        self.engine.bian_shorter_way()
    }

    /// With [`BIAN`], the keys of the last words that are most likely one word of another language,
    /// and what the field shows for them: replace the text with the keys to give that word back.
    /// Call `reset` after doing so. A word opened again counts as typed by its full code.
    pub fn joined_words(&self) -> Option<(String, String)> {
        self.engine.bian_words().into_iter().next()
    }

    /// With [`BIAN`], what the last key kept as English and the Vietnamese its keys type, as
    /// `(shown, vietnamese)`: if the field ends with the first, a button can put the second there
    /// instead. Call `reset` after doing so.
    pub fn kept_english(&self) -> Option<(String, String)> {
        self.engine.bian_kept_english()
    }

    /// With [`BIAN`], what the word just ended is in the other language, for a button: `kho` for
    /// `ko`, or `ver` for `vẻ`. None once the next key comes.
    pub fn other_reading(&self) -> Option<String> {
        self.engine.bian_other_reading()
    }

    /// Changes that word to `other_reading`: apply `take_change` and show `preedit`, as after a
    /// key, and go on typing. A second call changes it back. False when there is nothing to change.
    pub fn swap_reading(&mut self) -> bool {
        self.engine.swap_bian_reading()
    }

    /// With [`BIAN`], one tap of a key that keeps a word as typed. The word being typed, or one just
    /// ended with no Space typed after it, goes back to its keys and is the open word again (`tré
    /// trơi` to `uesugi`). Where the last word looks Vietnamese and is ended, or there is none, the
    /// next word stays as typed instead. A tap right after undoes that, and one more does the other.
    /// Where the last word starts is sometimes in doubt: the next taps then try the other places
    /// before they undo it. In the middle of a word kept as typed, a tap ends that word there, and
    /// what follows is BiAn again; a tap right after goes on with it.
    ///
    /// Read `take_commit` and `take_change` and show `preedit`, as after a key. If the change cannot
    /// be applied, a second call undoes it.
    pub fn tap_as_typed(&mut self) {
        self.engine.tap_as_typed();
    }

    /// Whether the next word, or the open one, stays as typed. It ends with that word or `reset`.
    pub fn as_typed(&self) -> bool {
        self.engine.bian_as_typed()
    }

    /// With [`BIAN`], types the next word in Telex, for a name or loan BiAn has no keys for. An
    /// open word or Space is committed: read `take_commit` before the next key.
    pub fn type_telex_word(&mut self) {
        self.engine.type_telex_word();
    }

    /// The text the last key finished, which takes the place of the word shown; empty when none.
    pub fn take_commit(&mut self) -> String {
        self.engine.pull_commit()
    }

    /// The word as shown before the last key split it or dropped its tail; empty otherwise.
    pub fn take_dropped_word(&mut self) -> String {
        std::mem::take(&mut self.engine.dropped_word)
    }

    /// What Đoán dấu changed since the last call, as `(old, new)`: once the commit is in, the
    /// field ends with `old` and should end with `new`. Apply it before sending the key on.
    pub fn take_change(&mut self) -> Option<(String, String)> {
        let change = self.engine.pull_field_change();
        if let (Some((old, new)), Some((_, shown))) = (&change, self.dropped.as_mut()) {
            if old == shown {
                *shown = new.clone();
            } else {
                // Taking the last word back alone would leave the changed words before it.
                self.dropped = None;
            }
        }
        change
    }

    /// The last change from `take_change` could not be applied: the next change starts from the
    /// words it would have replaced, no guess of the sentence is learned, and Backspace takes
    /// nothing back by `undo_fix`, `take_back_pick` or `take_back_word`.
    pub fn edit_dropped(&mut self) {
        self.engine.edit_dropped();
        self.engine.change_not_shown();
        self.dropped = None;
    }

    /// Lets this field learn a word typed over the same way twice in a row, or replaced by the same
    /// suggestion, and correct it from then on. It needs a store that learns; a private field
    /// never does.
    pub fn set_correcting(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.corrects = on;
    }

    /// Turns the suggestion box on or off for this field. It needs a store.
    pub fn set_suggesting(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.set_suggesting(on);
    }

    /// Lets the box offer phrases of up to `words` words that begin with the word being typed;
    /// under 2 offers none.
    pub fn set_phrase_words(&mut self, words: usize) {
        self.engine.forget_slip_undo();
        self.engine.set_phrase_words(words);
    }

    /// Lets the box offer English words where it would be empty; off by default. They come for keys
    /// that compose no Vietnamese word, which the field shows as typed (`goog`). With [`BIAN`], whose
    /// keys nearly always compose something, they come where no Vietnamese word is offered and
    /// [`Typing::key_hints`] has no key that ends one.
    pub fn set_offering_english(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.set_offering_english(on);
    }

    /// Lets the box offer every word typed without marks its spellings with them (`biet` to `biết`),
    /// while `Guessing::adds_marks` is off or `changes_nothing` on; off by default, only a run's
    /// first word is offered them. They may come first in the box, so leave it off where a key such
    /// as Tab, which a command line uses too, picks the first word.
    pub fn set_offering_marks(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.set_offering_marks(on);
    }

    /// Up to six words or phrases the word being typed may grow into, best first; with nothing
    /// typed after a word and a Space, the words likely to come next. Empty with the box off, with
    /// no store, or in a private field.
    pub fn suggestions(&mut self) -> Vec<String> {
        self.engine.suggestions()
    }

    /// Commits suggestion `i` of the last `suggestions` and a Space in place of the word being
    /// typed: replace the preedit with `take_commit`. False when there is no such suggestion.
    pub fn pick(&mut self, i: usize) -> bool {
        let picked = self.engine.pick(i);
        if picked {
            self.dropped = None;
            // The Space the pick added starts a word.
            self.set_at_word_start(true);
        }
        picked
    }

    /// With [`BIAN`], `pick` with the word in the case the front end shows it, as with Shift on, so
    /// that Backspace opens what the field has. False when `text` differs in more than case.
    pub fn pick_as(&mut self, i: usize, text: &str) -> bool {
        let picked = self.engine.pick_as(i, text);
        if picked {
            self.dropped = None;
            self.set_at_word_start(true);
        }
        picked
    }

    /// For a closing mark typed right after a pick, which takes the place of the Space the pick
    /// added: replace that Space with `take_commit`, or with the mark when it gives nothing, then
    /// apply `take_change`. False, doing nothing, on any later key; send the key on as usual then.
    pub fn close_pick(&mut self, key: Key) -> bool {
        // VIQR types marks with `.` and `?`, which then close nothing.
        if self.composes_with(key) || !self.engine.close_pick(key.key_value()) {
            return false;
        }
        self.dropped = None;
        true
    }

    /// For Backspace right after a pick: takes the picked word back and makes what was typed
    /// before it the word being typed again. Returns what the field shows from the picked word to
    /// the cursor (`việt `): replace it with `preedit`, or call `reset` if the field no longer ends
    /// with it. None on any later key, or while `take_change` still holds a change.
    pub fn take_back_pick(&mut self) -> Option<String> {
        self.reads_field()?;
        let shown = self.engine.take_back_pick()?;
        self.dropped = None;
        Some(shown)
    }

    /// For a touch keyboard weighing the words a swipe may mean: how likely each of `words` is
    /// right after the words before, as the field would get it. Only the scores of one call
    /// compare. With `learned` false, and always in a private field, only the table counts. All 0
    /// without a store. Call it with nothing being typed, after the Space before the word.
    pub fn rank_words(&self, words: &[&str], learned: bool) -> Vec<f64> {
        let Some(d) = &self.engine.diacritics else {
            return vec![0.0; words.len()];
        };
        let learned = learned && !self.engine.private_field;
        let tried: Vec<_> = (words.iter())
            .map(|&word| {
                Some(Tried::Ends {
                    word: word.to_string(),
                    guessed: false,
                })
            })
            .collect();
        d.key_weights(&tried, learned)
    }

    /// How often each of `words` occurs in the table, case and tone place aside: a swipe
    /// decoder's prior for its whole vocabulary. 0 for a word the table lacks, and all 0 without
    /// a store.
    pub fn word_counts(&self, words: &[&str]) -> Vec<f64> {
        match &self.engine.diacritics {
            Some(d) => d.word_counts(words),
            None => vec![0.0; words.len()],
        }
    }

    /// Makes `word`, swiped, the word being typed, open as if typed: a tapped tone key changes its
    /// tone and a letter goes on with it. Show `preedit`. Committed, it is never guessed and never
    /// learned, unless `chosen` says the user picked it in place of the word swiped, which counts
    /// as a pick. False, doing nothing, while a word is being typed or a commit is still to be
    /// taken, in a private field, in a legacy charset, and when the word composes to other text.
    /// Before a swipe that does not start the field or follow a space, send Space first.
    pub fn put_swiped(&mut self, word: &str, chosen: bool) -> bool {
        let raw_before = self.raw_word;
        if self.reads_field().is_none() || !self.engine.put_swiped(word, chosen) {
            return false;
        }
        self.dropped = None;
        self.set_at_word_start(false);
        self.raw_before_swipe = raw_before;
        true
    }

    /// For Backspace right after a swipe, or right after `put_swiped` again in its place: drops
    /// the swiped word, which nothing has been typed into, and returns the preedit it showed:
    /// clear it. None on any later key.
    pub fn take_back_swipe(&mut self) -> Option<String> {
        let shown = self.engine.take_back_swipe()?;
        self.dropped = None;
        if self.raw_word.is_some() {
            self.raw_word = self.raw_before_swipe;
        }
        Some(shown)
    }

    /// For Backspace right after the key that committed a word Đoán dấu changed: makes the word as
    /// typed the word being typed again, and returns what the field shows from it to the cursor
    /// (`đi `): replace it with `preedit`. Committed again unchanged, the word stays as typed. None
    /// on any later key, or while `take_change` still holds a change.
    pub fn undo_fix(&mut self) -> Option<String> {
        self.reads_field()?;
        let shown = self.engine.undo_fix()?;
        self.dropped = None;
        Some(shown)
    }

    /// Lets a key typed on the wrong side of a Space move back to its word once the next word
    /// ends (`nguoif wddi ` gives `người đi `), with `undo_space_slip` for Backspace. The change
    /// `take_change` gives then replaces the word before the Space too, so turn it on only where
    /// the front end can apply that. Off by default.
    pub fn set_moving_slipped_keys(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.space_slip.off = !on;
    }

    /// With `set_moving_slipped_keys`, lets a tone key, `w` or a final consonant typed right after
    /// a Space go back at once (`truowc s` gives `trước `), for a front end that applies
    /// `take_change` after any key. Off by default.
    pub fn set_moving_keys_at_once(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.space_slip.at_once = on;
    }

    /// For Backspace right after a key that moved a key typed on the wrong side of a Space back
    /// to its word (`truowc s` gave `trước `, `nguoif wddi ` gave `người đi `): puts the words back
    /// as typed. Returns what the field shows and what to show instead: replace the first with the
    /// second, then show `preedit`. Put back once, the words stay as typed. None on any later key.
    pub fn undo_space_slip(&mut self) -> Option<(String, String)> {
        self.reads_field()?;
        let change = self.engine.undo_space_slip()?;
        self.dropped = None;
        Some(change)
    }

    /// For Backspace right after the Space that dropped the keys typed after a word (`dduowcjd`
    /// gave `được `) or expanded a chat abbreviation (`ko` gave `không `): makes the keys as typed
    /// the word being typed again, and returns what that Space committed: if the field ends with
    /// it, replace it with `preedit`. An abbreviation taken back twice in a row stays as typed.
    /// None on any later key, while `take_change` still holds a change, or once it changed the
    /// words before. The Linux addon tries `take_back_pick` and `undo_fix` first.
    pub fn take_back_word(&mut self) -> Option<String> {
        self.take_back_shown()?;
        let (dropped, shown) = self.dropped.take()?;
        self.reopen_committed(&dropped);
        Some(shown)
    }

    /// What `take_back_word` would return, changing nothing: check that the field still ends
    /// with it first, as taking an abbreviation back counts toward keeping it as typed.
    pub fn take_back_shown(&self) -> Option<&str> {
        self.reads_field()?;
        // The keys of a Telex word cannot open again among BiAn ones.
        if self.engine.types_bian() {
            return None;
        }
        // The change was made for the field as the commit left it.
        if self.engine.has_field_change() {
            return None;
        }
        self.dropped.as_ref().map(|(_, shown)| shown.as_str())
    }

    /// Finishes the word being typed; `take_commit` then gives its text.
    pub fn commit_word(&mut self) {
        self.engine.commit_preedit();
        self.dropped = None;
    }

    /// Ends the word the last key committed, keeping the sentence Đoán dấu guesses, which `reset`
    /// ends. Every key goes through `key` first, even one the field then takes itself, such as
    /// Enter, and its commit and `take_change` must be in the field; Backspace tries the take-backs
    /// such as `undo_fix` before `key`. When the cursor, selection or text changes any other way,
    /// call `reset`, as this does with a word still being typed.
    pub fn end_word(&mut self) {
        if self.engine.preedit_text.is_empty() || self.engine.types_bian() {
            self.engine.end_word();
        } else {
            self.reset();
        }
    }

    /// Call when the field sends its text, as a chat's send button does, in place of `reset` and
    /// after `commit_word` put the last word in the field: that word then counts as left alone
    /// toward being learned, which a reset cannot tell.
    pub fn message_sent(&mut self) {
        if let Some(raw) = &mut self.raw_word {
            raw.moved(false);
        }
        self.engine.message_sent();
        self.engine.dropped_word.clear();
        self.engine.accept_expansion();
        self.dropped = None;
    }

    /// Forgets the word being typed, as when the cursor moves away.
    pub fn reset(&mut self) {
        if let Some(raw) = &mut self.raw_word {
            raw.moved(false);
        }
        self.engine.reset();
        // Backspace can no longer bring it back once the cursor has left.
        self.engine.dropped_word.clear();
        self.engine.accept_expansion();
        self.dropped = None;
    }

    /// After `reset`, tells whether the cursor now starts a word, as after a space or at the start
    /// of the field, where a `/` starts a word typed as it is. A field that cannot tell leaves it
    /// false, so `/` there is typed as Vietnamese; `rebuild` and `reopen_committed` set it false.
    pub fn set_at_word_start(&mut self, on: bool) {
        if let Some(raw) = &mut self.raw_word {
            raw.moved(on);
        }
    }

    /// Makes `word`, found before the cursor, the word being typed. The preedit may then differ
    /// from `word`, as `cafe` from `café`, so compare before replacing the field's text. In place
    /// of a word being typed, as after Backspace inside it, the sentence Đoán dấu guesses goes on;
    /// with none, `word` was taken back from the field and the sentence ends.
    pub fn rebuild(&mut self, word: &str) {
        if !self.reads(word) {
            return self.reset();
        }
        self.engine.rebuild_from_text(word);
        self.set_at_word_start(false);
        self.dropped = None;
    }

    /// Takes back the word the last commit ended with, without the Space or punctuation after it,
    /// to type on, as Backspace into a finished word does. The preedit may differ as in `rebuild`.
    /// With [`BIAN`] it is empty unless `word` ended last, with the Space after it taken back since.
    pub fn reopen_committed(&mut self, word: &str) {
        if !self.reads(word) {
            return self.reset();
        }
        self.engine.reopen_committed(word);
        self.set_at_word_start(false);
        self.dropped = None;
    }

    /// Some when the field's text reads as Unicode, which a legacy charset's does not.
    fn reads_field(&self) -> Option<()> {
        (self.engine.output_charset == "Unicode").then_some(())
    }

    /// Whether `text` from the field reads as Unicode: plain letters do in every charset but
    /// VIQR, which writes `đang` as `ddang`, and no text does in all.
    fn reads(&self, text: &str) -> bool {
        let plain = text.chars().all(|c| c.is_ascii_alphabetic());
        self.reads_field().is_some()
            || text.is_empty()
            || (plain && self.engine.output_charset != "VIQR")
    }

    /// A password or other private field: nothing typed here is remembered or guessed, and Space
    /// drops no keys. It cannot be undone.
    pub fn set_private(&mut self) {
        self.engine.set_private(true);
        self.engine.drop_kept_tail = false;
        self.dropped = None;
        // A password is typed as it is.
        set_expansions(&mut self.engine, None, None);
    }

    /// Expands the user's `macros` here; None stops it. Set this and the abbreviations between
    /// words: a peek types the word again with those set now.
    pub fn set_macros(&mut self, macros: Option<&Macros>) {
        self.engine.forget_slip_undo();
        self.macros = macros.cloned();
        self.apply_expansions();
    }

    /// The text of a macro key with symbols in it, as `>=` or `g.h`, for the frontend to put in
    /// place of the keys once it has checked they are still there as typed. `key` is the keys as
    /// typed; the text comes in the output charset with `$TIME` and `$DATE` filled in, and with
    /// capitalizing on, in the case typed: `G.H` gives GITHUB, `g.h` GitHub.
    pub fn symbol_macro_text(&self, key: &str) -> Option<String> {
        self.engine.symbol_macro_text(key)
    }

    /// Expands the chat abbreviations of `shorthand` here; None stops it, as the Linux addon does
    /// in a terminal.
    pub fn set_shorthand(&mut self, shorthand: Option<&ChatShorthand>) {
        self.engine.forget_slip_undo();
        self.shorthand = shorthand.cloned();
        self.apply_expansions();
    }

    fn apply_expansions(&mut self) {
        let private = self.engine.private_field;
        if !private
            && set_expansions(
                &mut self.engine,
                self.macros.as_ref(),
                self.shorthand.as_ref(),
            )
        {
            self.dropped = None;
        }
    }

    /// Lets Đoán dấu fix mistyped words here as `Guessing::fixing` allows and, with
    /// `Guessing::adds_marks`, give marks to the words typed without them, with `store`'s table
    /// and what it learned; None stops both, though not the tone key reading `Guessing::fixing`
    /// allows without a store. Only the last word typed changes, when Space,
    /// punctuation or Enter follows it, even after its Space; words before it never do, so a typo
    /// only the next word would show stays. One change reaches further: a word `set_slip_fixing`
    /// made a chat word goes back when the next word goes with it as typed (`ok sòm ` to
    /// `om sòm `). Read `take_change` after each key.
    pub fn set_store(&mut self, store: Option<&Store>) {
        // Setting it again, as a settings refresh may, must keep the sentence being guessed.
        let same = match (store, &self.store) {
            (Some(new), Some(old)) => Arc::ptr_eq(&new.0, &old.0),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.engine.forget_slip_undo();
        match store {
            Some(store) => {
                let (dictionary, learning) = (&store.0.dictionary, &store.0.learning);
                (self.engine).set_diacritics(Arc::clone(dictionary), Arc::clone(learning));
                self.engine.set_whole_run(false);
                self.engine.set_counting_plain_words(self.counting_plain);
                self.apply_guessing();
            }
            None => self.engine.remove_diacritics(),
        }
        self.engine.my_words = store.map(|store| Arc::clone(&store.0.learning));
        self.store = store.cloned();
    }

    /// For a shell's command line: with `store`, Space fixes a word typed with two keys swapped or
    /// one too many when its marks were typed (`xin hcaof ` gives `xin chào `), and one typed over
    /// the same way twice in a row, once the store learns. Chat abbreviations expand only at Space
    /// and never when they are also commands. A fix comes in `take_commit`, and `take_back_word`
    /// gives the keys back. None, the default, ends all of it. Pair it with `set_store(None)` and
    /// `set_correcting(false)`, whose guesses are for text people read.
    pub fn set_command_line_fixing(&mut self, store: Option<&Store>) {
        let same = match (store, &self.engine.shell_fixing) {
            (Some(new), Some(old)) => Arc::ptr_eq(&new.0.dictionary, old),
            (None, None) => true,
            _ => false,
        };
        // Setting it again must keep the words a slip is weighed after.
        if same {
            return;
        }
        self.engine.forget_slip_undo();
        // What the old store fixed or saw reopened is not the new one's to forget or learn.
        self.engine.reopened_word = None;
        self.dropped = None;
        self.engine.expanded_correction = false;
        self.engine.set_in_shell(store.is_some());
        self.engine.set_shell_fixing(store.map(|store| {
            let (dictionary, learning) = (&store.0.dictionary, &store.0.learning);
            (Arc::clone(dictionary), Arc::clone(learning))
        }));
    }

    /// Whether a dot or a colon goes on an address or a file name, as in an address bar or on a
    /// command line: `barre.com` then keeps the doubled key that `barre. ` drops. Off by default.
    pub fn set_dot_joins_words(&mut self, on: bool) {
        self.engine.dot_joins_words = on;
    }

    /// Whether words typed without marks that nothing knows count toward being learned as typed,
    /// now and with any store set later; on by default. Turn it off where they are commands and
    /// file names, as in a terminal.
    pub fn set_counting_plain_words(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.counting_plain = on;
        self.engine.set_counting_plain_words(on);
    }

    /// How Đoán dấu guesses here, now and with any store set later. It ends no sentence: the next
    /// keys use the new settings, though a word committed before may keep what was decided for it
    /// then, and the sentence being guessed keeps the `fixing` level it began with until it ends
    /// (`.`, Enter, `reset`) or outgrows the words guessed together, as on Linux.
    pub fn set_guessing(&mut self, guessing: Guessing) {
        self.engine.forget_slip_undo();
        self.guessing = guessing;
        self.apply_guessing();
    }

    fn apply_guessing(&mut self) {
        self.engine.set_guessing(self.guessing);
    }

    /// Whether Đoán dấu, with Telex, fixes a syllable nothing knows up to three keys off, as phone
    /// keyboards do. Off until asked for; a change applies from the next word committed, the one
    /// being typed included.
    pub fn set_wide_fixing(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.set_wide_fixing(on);
    }

    /// The margin by which Đoán dấu fixes a word it knows that a near touch typed in place of
    /// another (`đàn` for `đang`), or `None`, the default, for none; see
    /// `BambooEngine::set_slip_fixing`. A change applies from the next word committed.
    pub fn set_slip_fixing(&mut self, margin: Option<f64>) {
        self.engine.forget_slip_undo();
        self.engine.set_slip_fixing(margin);
    }

    /// The margin by which the next word offers to fix a word slip fixing left as typed, or
    /// `None`, the default, for no offer; see `BambooEngine::set_slip_offering`.
    pub fn set_slip_offering(&mut self, margin: Option<f64>) {
        self.engine.forget_slip_undo();
        self.engine.set_slip_offering(margin);
    }

    /// Right after the key that committed a word, the fix it offers for the word before it, to
    /// show the user (`gõ` → `gỗ`): what the field shows from that word to the cursor, and what
    /// it would show instead. None on any later key. Showing it changes nothing.
    pub fn slip_offer(&self) -> Option<(String, String)> {
        self.engine.slip_offer()
    }

    /// Searches, for about `budget`, the slips that the key ending the word being typed would
    /// search, so that key need not wait for them: call it while no key comes. True once nothing
    /// is left to search; the next key may make more. Changes nothing typing gives.
    pub fn prepare_slips(&mut self, budget: std::time::Duration) -> bool {
        self.engine.prepare_slips(budget)
    }

    /// Whether a word that fixing leaves as typed, too close to call between the words it may be,
    /// offers them, and makes the only word one may be; off by default. See
    /// `BambooEngine::set_slip_choosing`.
    pub fn set_slip_choosing(&mut self, on: bool) {
        self.engine.set_slip_choosing(on);
    }

    /// Right after the key that committed such a word, the words offered for it, best first: what
    /// the field shows from that word to the cursor, and what it would show instead. Empty on any
    /// later key. Showing them changes nothing.
    pub fn slip_choices(&self) -> Vec<(String, String)> {
        self.engine.slip_choices()
    }

    /// For a tap on choice `i`: makes it, and returns the same pair as `slip_choices` gave. If the
    /// field ends with the old text, replace it with the new one; otherwise call `edit_dropped`.
    pub fn take_slip_choice(&mut self, i: usize) -> Option<(String, String)> {
        let taken = self.engine.take_slip_choice(i)?;
        self.dropped = None;
        Some(taken)
    }

    /// For a tap on the offer: makes the fix, and returns the same pair as `slip_offer`. If the
    /// field ends with the old text, replace it with the new one; otherwise call `edit_dropped`.
    pub fn take_slip_offer(&mut self) -> Option<(String, String)> {
        let taken = self.engine.take_slip_offer()?;
        self.dropped = None;
        Some(taken)
    }

    /// Lets the next key, if it ends the word (Space, Enter or punctuation such as `,` `.` `?`),
    /// split a kept word or drop the keys typed after it. Allow it only where the word in the field
    /// can be replaced; a private field never allows it.
    pub fn set_drop_kept_tail(&mut self, on: bool) {
        self.engine.drop_kept_tail = on && !self.engine.private_field;
    }

    /// Turns a common misspelling of hỏi and ngã (`chổ`) into the word meant (`chỗ`) on the keys
    /// `set_drop_kept_tail` allows; `take_back_word` gives it back after Space. A capital inside
    /// a sentence, the user's own words and a private field keep theirs. Off by default.
    pub fn set_fixing_misspellings(&mut self, on: bool) {
        self.engine.forget_slip_undo();
        self.engine.fix_misspellings = on;
    }

    /// Before the first key of a word, tells what the field shows before the cursor, or the end
    /// of it, which this may not have typed: `set_fixing_misspellings` then knows a capital
    /// inside a sentence from one that begins it.
    pub fn note_text_before(&mut self, text: &str) {
        if !self.engine.private_field {
            self.engine.note_text_before(text);
        }
    }
}

/// Returns whether that ended the take-back of an abbreviation.
fn set_expansions(
    engine: &mut BambooEngine,
    macros: Option<&Macros>,
    shorthand: Option<&ChatShorthand>,
) -> bool {
    engine.macro_table =
        macros.map_or_else(|| Arc::new(MacroTable::default()), |m| Arc::clone(&m.table));
    engine.auto_capitalize_macro = macros.is_none_or(|m| m.capitalize);
    let shorthand = shorthand.map(|s| Arc::clone(&s.0)).unwrap_or_default();
    if !Arc::ptr_eq(&engine.shorthand, &shorthand) {
        // Backspace can no longer take the last abbreviation back from the table being replaced.
        let ended = engine.accept_expansion();
        engine.shorthand = shorthand;
        return ended;
    }
    false
}

/// The input method's rules as the Linux addon sets them by default.
fn config(settings: &Settings) -> Config {
    Config::builder()
        .free_tone_marking(true)
        // bamboo-core calls the newer place Traditional.
        .tone_style(if settings.modern_tone_place {
            ToneStyle::Traditional
        } else {
            ToneStyle::Modern
        })
        .auto_correct(false)
        .w2u_mode(settings.w2u)
        .bracket_mode(settings.brackets)
        .build()
}

#[cfg(test)]
mod tests;
