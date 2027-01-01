// SPDX-FileCopyrightText: 2022 CSSlayer <wengxt@gmail.com>
// SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The functions declared in `include/bamboo-core.h`. Strings and arrays returned to C++ are
//! allocated with `malloc`, because the caller releases them with `free`.

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::os::fd::FromRawFd;
use std::sync::Arc;

use bamboo_core::{BracketMode, Config, InputMethod, ToneStyle, W2uMode};

use crate::convert::LetterCase;
use crate::engine::bian::hints::KeyHints;
use crate::engine::bian::shortcuts::BianLevel;
use crate::engine::{
    BambooEngine, Dictionary, INPUT_METHOD_NAMES, RevertScope, WordList, input_method_by_name,
};
use crate::handles::{self, Object};
use crate::learned::DiacriticsStore;
use crate::macro_table::MacroTable;
use crate::shorthand::Shorthand;
use crate::syllable::is_syllable;
use crate::typing::BIAN;

/// `FcitxBambooEngineOption` in the header.
#[repr(C)]
pub struct EngineOption {
    pub auto_non_vn_restore: bool,
    pub dd_free_style: bool,
    pub macro_enabled: bool,
    pub auto_capitalize_macro: bool,
    pub spell_check_with_dicts: bool,
    pub output_charset: *const c_char,
    pub modern_style: bool,
    pub free_marking: bool,
    pub w2u: c_int,
    pub bracket_transform: c_int,
    pub time_format: *const c_char,
    pub date_format: *const c_char,
    pub teencode: bool,
    pub short_finals: bool,
    pub short_onsets: bool,
    pub field_holds_keys: bool,
}

/// # Safety
/// `p` is null or a NUL-terminated string.
unsafe fn string_from_c(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the caller passes a valid C string.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn c_string(s: &str) -> *mut c_char {
    // SAFETY: the buffer is allocated with room for the bytes and the terminating NUL.
    unsafe {
        let p = libc::malloc(s.len() + 1).cast::<u8>();
        if p.is_null() {
            return std::ptr::null_mut();
        }
        std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len());
        *p.add(s.len()) = 0;
        p.cast()
    }
}

fn c_string_array<S: AsRef<str>>(strs: &[S]) -> *mut *mut c_char {
    let size = (strs.len() + 1) * size_of::<*mut c_char>();
    // SAFETY: the array has room for every string plus the terminating null pointer.
    unsafe {
        let array = libc::malloc(size).cast::<*mut c_char>();
        if array.is_null() {
            return array;
        }
        for (i, s) in strs.iter().enumerate() {
            let p = c_string(s.as_ref());
            if p.is_null() {
                // A hole would end the array early and leave the rest unfreed.
                for k in 0..i {
                    libc::free((*array.add(k)).cast());
                }
                libc::free(array.cast());
                return std::ptr::null_mut();
            }
            *array.add(i) = p;
        }
        *array.add(strs.len()) = std::ptr::null_mut();
        array
    }
}

/// Reads a null-terminated array of key, value strings, in their order.
///
/// # Safety
/// `definition` is null or points to such an array.
unsafe fn read_pairs(definition: *const *const c_char) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    if definition.is_null() {
        return pairs;
    }
    let mut i = 0;
    // SAFETY: the array holds pairs up to a null key.
    unsafe {
        while !(*definition.add(i)).is_null() {
            let key = string_from_c(*definition.add(i));
            let value = string_from_c(*definition.add(i + 1));
            pairs.push((key, value));
            i += 2;
        }
    }
    pairs
}

fn w2u_mode(value: c_int) -> W2uMode {
    match value {
        1 => W2uMode::NonStart,
        2 => W2uMode::Everywhere,
        _ => W2uMode::Disabled,
    }
}

fn bracket_mode(value: c_int) -> BracketMode {
    match value {
        1 => BracketMode::NonStart,
        2 => BracketMode::Everywhere,
        _ => BracketMode::Disabled,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn Init() {
    // A write to a closed pipe must not end the whole fcitx5 process.
    // SAFETY: setting a signal to SIG_IGN has no other effect.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn EngineProcessKeyEvent(engine: usize, key_val: u32, state: u32) -> u8 {
    handles::with_engine(engine, |e| e.process_key_event(key_val, state)).unwrap_or(false) as u8
}

#[unsafe(no_mangle)]
pub extern "C" fn EnginePullPreedit(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.preedit_text)).unwrap_or(std::ptr::null_mut())
}

/// The keys typed for the word in progress, before any marks are applied.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullRawText(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.raw_text())).unwrap_or(std::ptr::null_mut())
}

/// The word the keys compose, with its marks even while the preedit shows the keys.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullComposed(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.composed_text())).unwrap_or(std::ptr::null_mut())
}

/// The settings of BiAn: the level from 1 to 4, whether a code that is no word gets the tone key it
/// most likely lacks, and whether lí is written lý.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetBian(engine: usize, level: u8, adds_missing_tone: u8, writes_y: u8) {
    handles::with_engine(engine, |e| {
        e.bian_level = match level {
            0 | 1 => BianLevel::Full,
            2 => BianLevel::Shortcuts,
            3 => BianLevel::CombinedKeys,
            _ => BianLevel::Phrases,
        };
        e.bian_adds_missing_tone = adds_missing_tone != 0;
        e.bian_writes_y = writes_y != 0;
    });
}

/// Whether BiAn learns the words typed in this field; those given back as typed are remembered anyway.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetBianLearnsWords(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.bian_learns_words = on != 0);
}

/// Whether an English word may show before the key that ends it: not where the field cannot take out
/// what it had of the word.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetBianShowsEarly(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.bian_shows_early = on != 0);
}

/// The keys of the last BiAn words a tap may give back, a tab, and the text the field shows for
/// them; a line for each choice, the likeliest first, and empty with none.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianWords(engine: usize) -> *mut c_char {
    let line = |(keys, text): &(String, String)| format!("{keys}\t{text}");
    let words = |e: &mut BambooEngine| {
        let lines: Vec<String> = e.bian_words().iter().map(line).collect();
        lines.join("\n")
    };
    handles::with_engine(engine, |e| c_string(&words(e))).unwrap_or(std::ptr::null_mut())
}

/// Letters typed next go on with `keys`, which the front end put in the field as typed.
///
/// # Safety
/// `keys` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineBianGoOnAsTyped(engine: usize, keys: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let keys = unsafe { string_from_c(keys) };
    handles::with_engine(engine, |e| e.go_on_as_typed(&keys));
}

/// The front end changed the word of `keys`, which BiAn kept as typed, to Vietnamese: it is no longer
/// kept so once the next key comes, unless a reset comes first.
///
/// # Safety
/// `keys` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineBianWentBack(engine: usize, keys: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let keys = unsafe { string_from_c(keys) };
    handles::with_engine(engine, |e| e.bian_went_back(&keys));
}

/// The word the last BiAn key kept as English, a tab, and the Vietnamese its keys type, each with the
/// Space or mark after it; empty when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianKeptEnglish(engine: usize) -> *mut c_char {
    let words = |e: &mut BambooEngine| {
        (e.bian_kept_english()).map(|(english, vietnamese)| format!("{english}\t{vietnamese}"))
    };
    c_string(
        &handles::with_engine(engine, words)
            .flatten()
            .unwrap_or_default(),
    )
}

/// For Backspace once the Space after a BiAn word is gone: the text that word or phrase left in the
/// field, for `EngineReopenCommitted`; empty when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianLastEnded(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| {
        c_string(&e.bian_last_ended().unwrap_or_default())
    })
    .unwrap_or(std::ptr::null_mut())
}

/// The same where the front end opens that word before the next letter, which may go on with it.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianCutWord(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.bian_cut_word().unwrap_or_default()))
        .unwrap_or(std::ptr::null_mut())
}

/// The end of the text a field got from BiAn before the open word; empty when none is known.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianTail(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.bian_tail())).unwrap_or(std::ptr::null_mut())
}

/// A shorter way to type the BiAn word just ended: the word, a tab and the keys, or empty.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianShorterWay(engine: usize) -> *mut c_char {
    let way = |e: &mut BambooEngine| {
        e.bian_shorter_way()
            .map(|way| format!("{}\t{}", way.word, way.keys))
    };
    handles::with_engine(engine, |e| c_string(&way(e).unwrap_or_default()))
        .unwrap_or(std::ptr::null_mut())
}

/// What can follow the BiAn keys typed so far, a line each: `shown` and the keys as shown; `next`,
/// a key, its sound and an example; `end`, a key and the word; `twice` and the word two Spaces type;
/// `phrase`, its keys and the phrase. Tabs part the fields. Empty while Telex has the word.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianHints(engine: usize) -> *mut c_char {
    let lines = |hints: KeyHints| {
        let mut lines = vec![format!("shown\t{}", hints.shown)];
        let next = hints.next.iter();
        lines.extend(next.map(|n| format!("next\t{}\t{}\t{}", n.key, n.sound, n.example)));
        lines.extend(
            hints
                .ends
                .iter()
                .map(|e| format!("end\t{}\t{}", e.key, e.word)),
        );
        lines.extend(hints.second_space.map(|word| format!("twice\t{word}")));
        let phrases = hints.phrases.iter();
        lines.extend(phrases.map(|p| format!("phrase\t{}\t{}", p.keys, p.phrase)));
        lines.join("\n")
    };
    handles::with_engine(engine, |e| {
        c_string(&e.bian_hints().map(lines).unwrap_or_default())
    })
    .unwrap_or(std::ptr::null_mut())
}

/// Whether the word just ended is most likely Vietnamese, so that a tap of Ctrl is for the next one.
#[unsafe(no_mangle)]
pub extern "C" fn EngineBianKeepsLastWord(engine: usize) -> u8 {
    handles::with_engine(engine, |e| u8::from(e.bian_keeps_last_word())).unwrap_or(0)
}

/// What a tap of Ctrl keeps from being BiAn now: the word given back as typed while it is open, an empty
/// string for one word in Telex, null for neither. The caller frees the string.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullBianTap(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| e.bian_tap().map(|word| c_string(&word)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// Types the next word in Telex, for names and loans BiAn has no code for.
#[unsafe(no_mangle)]
pub extern "C" fn EngineBianTelexWord(engine: usize) {
    handles::with_engine(engine, BambooEngine::type_telex_word);
}

#[unsafe(no_mangle)]
pub extern "C" fn EngineCommitPreedit(engine: usize) {
    handles::with_engine(engine, BambooEngine::commit_preedit);
}

#[unsafe(no_mangle)]
pub extern "C" fn EnginePullCommit(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.pull_commit())).unwrap_or(std::ptr::null_mut())
}

/// Starts the word over as `keys`, as `EnginePullRawText` gives them, committing nothing.
///
/// # Safety
/// `keys` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineTypeKeysAgain(engine: usize, keys: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let keys = unsafe { string_from_c(keys) };
    handles::with_engine(engine, |e| e.type_keys_again(&keys));
}

/// 1 when the text last committed replaces the word typed, as a macro does.
#[unsafe(no_mangle)]
pub extern "C" fn EngineCommittedMacro(engine: usize) -> u8 {
    handles::with_engine(engine, |e| u8::from(e.committed_macro)).unwrap_or(0)
}

/// # Safety
/// `option` is null or points to a valid option struct.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineSetOption(engine: usize, option: *const EngineOption) {
    // SAFETY: the caller passes a valid pointer or null.
    let Some(o) = (unsafe { option.as_ref() }) else {
        return;
    };
    let config = Config::builder()
        .free_tone_marking(o.free_marking)
        // The settings' "modern" style (hoà) is what bamboo-core calls Traditional.
        .tone_style(if o.modern_style {
            ToneStyle::Traditional
        } else {
            ToneStyle::Modern
        })
        .auto_correct(false)
        .w2u_mode(w2u_mode(o.w2u))
        .bracket_mode(bracket_mode(o.bracket_transform))
        .build();
    // SAFETY: the strings in the option are valid or null.
    let (charset, time_format, date_format) = unsafe {
        (
            string_from_c(o.output_charset),
            string_from_c(o.time_format),
            string_from_c(o.date_format),
        )
    };
    handles::with_engine(engine, |e| {
        e.auto_non_vn_restore = o.auto_non_vn_restore;
        e.dd_free_style = o.dd_free_style;
        e.macro_enabled = o.macro_enabled;
        e.auto_capitalize_macro = o.auto_capitalize_macro;
        e.spell_check_with_dicts = o.spell_check_with_dicts;
        e.teencode = o.teencode;
        e.short_finals = o.short_finals;
        e.short_onsets = o.short_onsets;
        e.field_holds_keys = o.field_holds_keys;
        e.set_output_charset(charset);
        e.preeditor.set_config(config);
        e.time_format = time_format;
        e.date_format = date_format;
    });
}

fn new_engine_handle(
    engine: impl FnOnce(Arc<Dictionary>, Arc<MacroTable>) -> BambooEngine,
    dict_handle: usize,
    table_handle: usize,
) -> usize {
    let dictionary = handles::dictionary(dict_handle).unwrap_or_default();
    let Some(table) = handles::macro_table(table_handle) else {
        return 0;
    };
    handles::new_handle(Object::Engine(Box::new(engine(dictionary, table))))
}

/// # Safety
/// `name` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn NewEngine(
    name: *const c_char,
    dict_handle: usize,
    table_handle: usize,
) -> usize {
    // SAFETY: the caller passes a valid C string or null.
    let name = unsafe { string_from_c(name) };
    let make = |dict, table| {
        if name == BIAN {
            BambooEngine::new_bian(dict, table)
        } else {
            BambooEngine::new(input_method_by_name(&name), dict, table)
        }
    };
    new_engine_handle(make, dict_handle, table_handle)
}

/// # Safety
/// `definition` is null or a null-terminated array of key, rule strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn NewCustomEngine(
    definition: *const *const c_char,
    dict_handle: usize,
    table_handle: usize,
) -> usize {
    // SAFETY: the caller passes a valid array or null.
    let pairs: HashMap<_, _> = unsafe { read_pairs(definition) }.into_iter().collect();
    let make = |dict, table| {
        let im = InputMethod::from_definition("Custom", &pairs);
        let mut engine = BambooEngine::new(im, dict, table);
        engine.spell_check_with_dicts = false;
        engine
    };
    new_engine_handle(make, dict_handle, table_handle)
}

/// # Safety
/// `definition` is null or a null-terminated array of key, value strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn NewMacroTable(definition: *const *const c_char) -> usize {
    // SAFETY: the caller passes a valid array or null.
    let pairs = unsafe { read_pairs(definition) };
    handles::new_handle(Object::MacroTable(Arc::new(MacroTable::new(pairs))))
}

/// The table of the entries of `definition` that `keep` marks, one byte for each entry: nonzero
/// keeps it. Keys that differ only in case are one entry, chosen before any is left out.
///
/// # Safety
/// `definition` is null or a null-terminated array of key, value strings, and `keep` holds a
/// byte for each pair.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn NewMacroTableOf(
    definition: *const *const c_char,
    keep: *const u8,
) -> usize {
    // SAFETY: the caller passes a valid array or null.
    let pairs = unsafe { read_pairs(definition) };
    let entries = pairs.into_iter().enumerate().map(|(i, (key, text))| {
        // SAFETY: `keep` holds a byte for each pair.
        (key, text, keep.is_null() || unsafe { *keep.add(i) } != 0)
    });
    handles::new_handle(Object::MacroTable(Arc::new(MacroTable::kept(entries))))
}

/// Expands the macros of `table`, from `NewMacroTable`, in this engine from the next word on.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetMacroTable(engine: usize, table: usize) {
    if let Some(table) = handles::macro_table(table) {
        handles::with_engine(engine, |e| e.macro_table = table);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn DeleteObject(handle: usize) {
    handles::delete_handle(handle);
}

#[unsafe(no_mangle)]
pub extern "C" fn ResetEngine(engine: usize) {
    handles::with_engine(engine, BambooEngine::reset);
}

/// # Safety
/// `text` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineRebuildFromText(engine: usize, text: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let text = unsafe { string_from_c(text) };
    handles::with_engine(engine, |e| e.rebuild_from_text(&text));
}

/// What the macro key `key`, made only of symbols, expands to, or null.
///
/// # Safety
/// `key` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineSymbolMacro(engine: usize, key: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let key = unsafe { string_from_c(key) };
    handles::with_engine(engine, |e| e.symbol_macro_text(&key))
        .flatten()
        .map_or(std::ptr::null_mut(), |text| c_string(&text))
}

/// The Unicode symbol the LaTeX command `command` stands for, as `\alpha` for α, or null.
///
/// # Safety
/// `command` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn LatexSymbol(command: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let command = unsafe { string_from_c(command) };
    crate::latex::latex_symbol(&command).map_or(std::ptr::null_mut(), |text| c_string(&text))
}

/// `EngineRebuildFromText` with text of the last commit, taken back to type on: Đoán dấu never
/// learns a macro's text, even typed on.
///
/// # Safety
/// `text` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineReopenCommitted(engine: usize, text: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let text = unsafe { string_from_c(text) };
    handles::with_engine(engine, |e| e.reopen_committed(&text));
}

/// Converts `text` between two charsets named as in GetCharsetNames. `letter_case` is 0 to keep,
/// 1 upper, 2 lower, 3 sentence or 4 title case. Returns null for an unknown charset or case.
///
/// # Safety
/// Each pointer is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ConvertText(
    text: *const c_char,
    from: *const c_char,
    to: *const c_char,
    letter_case: c_int,
    strip_diacritics: bool,
) -> *mut c_char {
    // SAFETY: the caller passes valid C strings or null.
    let (text, from, to) = unsafe { (string_from_c(text), string_from_c(from), string_from_c(to)) };
    let Some(case) = LetterCase::from_index(letter_case) else {
        return std::ptr::null_mut();
    };
    match crate::typing::convert_text(&text, &from, &to, case, strip_diacritics) {
        Some(out) => c_string(&out),
        None => std::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn GetCharsetNames() -> *mut *mut c_char {
    c_string_array(&crate::typing::charset_names())
}

/// Whether the input method takes every symbol of `keys` as a key of its own, as VIQR takes `^`,
/// so the engine holds `keys` as one word.
///
/// # Safety
/// `name` and `keys` are null or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn InputMethodTakesSymbols(name: *const c_char, keys: *const c_char) -> bool {
    // SAFETY: the caller passes valid C strings or null.
    let (name, keys) = unsafe { (string_from_c(name), string_from_c(keys)) };
    let engine = BambooEngine::new(input_method_by_name(&name), Arc::default(), Arc::default());
    keys.chars()
        .filter(char::is_ascii_punctuation)
        .all(|key| engine.preeditor.can_process_key(key))
}

#[unsafe(no_mangle)]
pub extern "C" fn GetInputMethodNames() -> *mut *mut c_char {
    c_string_array(&INPUT_METHOD_NAMES)
}

/// Takes ownership of `fd` and closes it; `None` for a value that is not a descriptor.
fn read_lines(fd: usize) -> Option<Vec<String>> {
    let fd = i32::try_from(fd).ok()?;
    // SAFETY: the caller hands over an open file descriptor it no longer uses.
    let file = unsafe { File::from_raw_fd(fd) };
    let lines = BufReader::new(file)
        .split(b'\n')
        .map_while(Result::ok)
        .map(|mut line| {
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            line
        })
        .filter(|line| !line.is_empty())
        .map(|line| String::from_utf8_lossy(&line).into_owned())
        .collect();
    Some(lines)
}

fn read_words(fd: usize) -> Option<Vec<String>> {
    let words = read_lines(fd)?;
    Some(words.iter().map(|word| word.to_lowercase()).collect())
}

/// Takes ownership of `fd` and closes it. One word per line; words are matched lowercased.
#[unsafe(no_mangle)]
pub extern "C" fn NewDictionary(fd: usize) -> usize {
    let Some(words) = read_words(fd) else {
        return 0;
    };
    let words: Dictionary = words.into_iter().collect();
    handles::new_handle(Object::Dictionary(Arc::new(words)))
}

/// Takes ownership of `fd` and closes it. One English word per line.
#[unsafe(no_mangle)]
pub extern "C" fn NewWordList(fd: usize) -> usize {
    let Some(words) = read_words(fd) else {
        return 0;
    };
    let words: WordList = words.into_iter().collect();
    handles::new_handle(Object::WordList(Arc::new(words)))
}

/// Takes ownership of `fd` and closes it. One abbreviation per line, a tab, then what it stands
/// for; a line without a tab is skipped.
#[unsafe(no_mangle)]
pub extern "C" fn NewShorthand(fd: usize) -> usize {
    let Some(lines) = read_lines(fd) else {
        return 0;
    };
    let pairs = lines.iter().filter_map(|line| {
        let (key, text) = line.split_once('\t')?;
        Some((key.to_string(), text.to_string()))
    });
    let shorthand = Shorthand::new(MacroTable::new(pairs));
    handles::new_handle(Object::Shorthand(Arc::new(shorthand)))
}

/// Expands the abbreviations of `table`, from `NewShorthand`, in this engine; 0 turns that off.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetShorthand(engine: usize, table: usize) {
    let table = handles::shorthand(table).unwrap_or_default();
    handles::with_engine(engine, |e| e.shorthand = table);
}

/// Keeps in the file `path` the abbreviations the user keeps as typed, starting from what it
/// holds.
///
/// # Safety
/// `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ShorthandKeepIn(table: usize, path: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let path = unsafe { string_from_c(path) };
    if let Some(shorthand) = handles::shorthand(table) {
        shorthand.keep_in(std::path::Path::new(&path));
    }
}

/// The abbreviations of `table`, one per line: the key, a tab, its text, a tab, and "kept" when
/// the user keeps it as typed. Null without a table.
#[unsafe(no_mangle)]
pub extern "C" fn ShorthandList(table: usize) -> *mut c_char {
    let Some(shorthand) = handles::shorthand(table) else {
        return std::ptr::null_mut();
    };
    let lines: Vec<_> = shorthand
        .list()
        .iter()
        .map(|(key, text, kept)| format!("{key}\t{text}\t{}", if *kept { "kept" } else { "" }))
        .collect();
    c_string(&lines.join("\n"))
}

/// Holds the next expansion from `table` for `ShorthandTakeFirstUse`.
#[unsafe(no_mangle)]
pub extern "C" fn ShorthandAwaitUse(table: usize) {
    if let Some(shorthand) = handles::shorthand(table) {
        shorthand.await_use();
    }
}

/// The expansion `ShorthandAwaitUse` asked for, once: what was typed, a tab, what it became. Null
/// until there is one.
#[unsafe(no_mangle)]
pub extern "C" fn ShorthandTakeFirstUse(table: usize) -> *mut c_char {
    match handles::shorthand(table).and_then(|shorthand| shorthand.take_first_use()) {
        Some((word, text)) => c_string(&format!("{word}\t{text}")),
        None => std::ptr::null_mut(),
    }
}

/// Keeps the abbreviation `key` as typed from now on, as the user picked in the settings window.
/// Returns null, or why it failed; when the file failed, it is kept here until a later change goes
/// in.
///
/// # Safety
/// `key` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ShorthandKeepAsTyped(table: usize, key: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let key = unsafe { string_from_c(key) };
    match handles::shorthand(table).map(|shorthand| shorthand.keep_as_typed(&key)) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e.to_string()),
        None => c_string("the chat abbreviations are not loaded"),
    }
}

/// Expands the abbreviation `key` again after the user kept it as typed. Returns null, or why it
/// failed.
///
/// # Safety
/// `key` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ShorthandExpandAgain(table: usize, key: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let key = unsafe { string_from_c(key) };
    match handles::shorthand(table).map(|shorthand| shorthand.expand_again(&key)) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e.to_string()),
        None => c_string("the chat abbreviations are not loaded"),
    }
}

/// Lets every abbreviation the user keeps as typed expand again. Returns null, or why it failed.
#[unsafe(no_mangle)]
pub extern "C" fn ShorthandForget(table: usize) -> *mut c_char {
    match handles::shorthand(table).map(|shorthand| shorthand.forget()) {
        Some(Err(e)) => c_string(&e.to_string()),
        _ => std::ptr::null_mut(),
    }
}

/// The same while no table is open, for the file alone.
///
/// # Safety
/// `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ShorthandRemoveFile(path: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let path = unsafe { string_from_c(path) };
    match crate::shorthand::remove_file(std::path::Path::new(&path)) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => c_string(&e.to_string()),
    }
}

/// A Backspace keeps English keys as typed; 0 for `list` means no English words.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetEnglishWords(engine: usize, list: usize) {
    let words = handles::word_list(list).unwrap_or_default();
    handles::with_engine(engine, |e| e.set_english_words(words));
}

/// Keys that start a word in `list` are never cut back to the Vietnamese word they broke;
/// 0 for `list` turns that rule off.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetKeepGuard(engine: usize, list: usize) {
    let words = handles::word_list(list).unwrap_or_default();
    handles::with_engine(engine, |e| e.keep_guard = words);
}

/// Lets the next key, if it is Space, split a kept word or drop the keys typed after it.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetDropKeptTail(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.drop_kept_tail = on != 0);
}

/// Whether `EngineSetDropKeptTail` may split a word or drop keys; the typo fixes it allows go on
/// without. On until turned off.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetDropsExtraKeys(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.drops_extra_keys = on != 0);
}

/// Whether keys that spell both an English word and a syllable, such as `is` and í, stay English
/// where nothing before them tells. Off until asked for.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetPrefersEnglish(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.prefers_english = on != 0);
}

/// Whether a common misspelling of hỏi and ngã (`chổ`) becomes the word meant (`chỗ`) when
/// `EngineSetDropKeptTail` lets the key ending it do so. Off until asked for. The user's own words
/// of the Đoán dấu handle, 0 for none, stay.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetFixMisspellings(engine: usize, on: u8, handle: usize) {
    let store = handles::diacritics(handle);
    handles::with_engine(engine, |e| {
        e.fix_misspellings = on != 0;
        e.my_words = store.map(|store| Arc::clone(&store.learning));
    });
}

/// The front end put `text` in the field itself, so whether a sentence goes on follows from it.
///
/// # Safety
/// `text` is null or a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineNoteTextPut(engine: usize, text: *const c_char) {
    // SAFETY: the caller passes a valid string or null.
    let text = unsafe { string_from_c(text) };
    handles::with_engine(engine, |e| e.note_sentence(&text));
}

/// What the field shows before the word about to be typed, or the end of it: a capital inside a
/// sentence there begins a name.
///
/// # Safety
/// `text` is null or a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineNoteTextBefore(engine: usize, text: *const c_char) {
    // SAFETY: the caller passes a valid string or null.
    let text = unsafe { string_from_c(text) };
    handles::with_engine(engine, |e| e.note_text_before(&text));
}

/// The changes Đoán dấu made since the last call, as one replacement: the byte length of the old
/// text, a tab, the old text and the new one. Once the last commit is in the field, the field ends
/// with the old text and should end with the new one. Empty when nothing changed. The front end
/// applies it before it forwards the key.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullChanges(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&e.pull_changes_text()))
        .unwrap_or(std::ptr::null_mut())
}

/// The shipped table at `table`, with the names list at `names` when one loads: listed names typed
/// with capitals take their marks.
pub(crate) fn open_table(table: &str, names: &str) -> Option<timsen::Table> {
    let mut table = timsen::Table::open(table).ok()?;
    // A list that does not load leaves the table as it was: names keep the table's reading.
    if let Ok(file) = File::open(names) {
        let _ = table.load_extras(BufReader::new(file));
    }
    Some(table)
}

/// Opens the shipped table at `table`, with the names list at `names`, and the personal dictionary
/// kept in `dictionary`, for every field to share. Returns 0 when the table does not load. A
/// dictionary file that does not load leaves it empty and never written over; `DiacriticsProblem`
/// says why.
///
/// # Safety
/// Each pointer is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn DiacriticsOpen(
    table: *const c_char,
    names: *const c_char,
    dictionary: *const c_char,
) -> usize {
    // SAFETY: the caller passes valid C strings or null.
    let (table, names, dictionary) = unsafe {
        (
            string_from_c(table),
            string_from_c(names),
            string_from_c(dictionary),
        )
    };
    let Some(table) = open_table(&table, &names) else {
        return 0;
    };
    let store = DiacriticsStore::open(table, std::path::PathBuf::from(dictionary));
    handles::new_handle(Object::Diacritics(Arc::new(store)))
}

/// Turns learning on or off in every field; a run open while it changes learns nothing.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsSetLearning(handle: usize, on: u8) {
    if let Some(store) = handles::diacritics(handle) {
        store.learning.set(on != 0);
    }
}

/// How many times a word Đoán dấu changed must be put back as typed before it is learned so, in
/// every field; 0 never learns it.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsSetKeptAfter(handle: usize, times: u8) {
    if let Some(store) = handles::diacritics(handle) {
        store.learning.set_kept_after(times);
    }
}

/// Why the personal dictionary file did not load; null when it did.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsProblem(handle: usize) -> *mut c_char {
    match handles::diacritics(handle).and_then(|store| store.problem()) {
        Some(problem) => c_string(&problem),
        None => std::ptr::null_mut(),
    }
}

/// Saves what the personal dictionary learned since the last save, writing on another thread so
/// typing never waits for the disk; with `wait`, as at exit, returns once everything learned is
/// written, a save already running included. Returns whether there was anything to save.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsSave(handle: usize, wait: u8) -> u8 {
    handles::diacritics(handle).is_some_and(|store| store.save(wait != 0)) as u8
}

/// Saves what was learned and returns once it is on the disk, for the settings window to read the
/// file. Returns null and sets `written` to whether anything was new, or returns why it failed.
///
/// # Safety
/// `written` points to a writable byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn DiacriticsSaveNow(handle: usize, written: *mut u8) -> *mut c_char {
    let saved = match handles::diacritics(handle) {
        Some(store) => store.save_now(timsen::SyncJob::sync),
        None => Ok(crate::learned::Saved::Unchanged),
    };
    match saved {
        Ok(saved) => {
            // SAFETY: the caller passes a writable byte.
            unsafe { *written = u8::from(saved == crate::learned::Saved::Written) };
            std::ptr::null_mut()
        }
        Err(e) => c_string(&e),
    }
}

/// The corrections learned from words typed over, one per line: the word typed, a tab, the word
/// it becomes. Null when no Đoán dấu is open.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsCorrections(handle: usize) -> *mut c_char {
    let Some(store) = handles::diacritics(handle) else {
        return std::ptr::null_mut();
    };
    let lines: Vec<_> = (store.learning.corrections_list().iter())
        .map(|(typed, meant)| format!("{typed}\t{meant}"))
        .collect();
    c_string(&lines.join("\n"))
}

/// Stops correcting `typed`, in every field and in the file. Returns null, or why it failed.
///
/// # Safety
/// `typed` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn DiacriticsDropCorrection(
    handle: usize,
    typed: *const c_char,
) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let typed = unsafe { string_from_c(typed) };
    match handles::diacritics(handle).map(|store| store.drop_correction(&typed)) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e),
        None => c_string("no Đoán dấu is open"),
    }
}

/// The learned words the table lacks or barely holds, one per line: the word, a tab, how many times
/// it was learned.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsNewWords(handle: usize) -> *mut c_char {
    let Some(store) = handles::diacritics(handle) else {
        return std::ptr::null_mut();
    };
    let lines: Vec<_> = (store.new_words().into_iter())
        .map(|(word, count)| format!("{word}\t{count}"))
        .collect();
    c_string(&lines.join("\n"))
}

/// Forgets a learned word the table lacks or barely holds and every n-gram holding it, in every
/// field and in the file, and stops keeping it as typed. Returns null, or why it failed.
///
/// # Safety
/// `word` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn DiacriticsForgetWord(handle: usize, word: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let word = unsafe { string_from_c(word) };
    match handles::diacritics(handle).map(|store| store.forget_word(&word)) {
        Some(Ok(_)) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e),
        None => c_string("no Đoán dấu is open"),
    }
}

/// Takes in `text`, a saved dictionary, each n-gram at the larger of its two counts. Returns null,
/// or why it failed.
///
/// # Safety
/// `text` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn DiacriticsTakeIn(handle: usize, text: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let text = unsafe { string_from_c(text) };
    match handles::diacritics(handle).map(|store| store.take_in(&text)) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e),
        None => c_string("no Đoán dấu is open"),
    }
}

/// Reads the user's own words again from the file beside the dictionary. Returns null, or why it
/// failed.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsLoadMine(handle: usize) -> *mut c_char {
    match handles::diacritics(handle).map(|store| store.load_mine()) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e),
        None => c_string("no Đoán dấu is open"),
    }
}

/// Forgets everything learned, in every field and in the file. Returns null, or why it failed.
#[unsafe(no_mangle)]
pub extern "C" fn DiacriticsForget(handle: usize) -> *mut c_char {
    match handles::diacritics(handle).map(|store| store.forget(timsen::SyncJob::sync)) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(e)) => c_string(&e),
        None => c_string("no Đoán dấu is open"),
    }
}

/// Forgets the dictionary kept in `path` while no Đoán dấu has it open. Returns null, or why it
/// failed.
///
/// # Safety
/// `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn DiacriticsRemoveFiles(path: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let path = unsafe { string_from_c(path) };
    match crate::learned::remove_files(std::path::Path::new(&path)) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => c_string(&e.to_string()),
    }
}

/// Gives the engine Đoán dấu with the dictionary of `DiacriticsOpen`, or with 0 takes it away,
/// as when the user switches to English.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetDiacritics(engine: usize, handle: usize) {
    let store = handles::diacritics(handle);
    handles::with_engine(engine, |e| match store {
        Some(store) => e.set_diacritics(Arc::clone(&store.dictionary), Arc::clone(&store.learning)),
        None => e.remove_diacritics(),
    });
}

/// Whether words typed over are learned and corrected in this engine's field.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetCorrecting(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.corrects = on != 0);
}

/// Whether the field is a shell's command line, where chat abbreviations expand only at Space.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetInShell(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.in_shell = on != 0);
}

/// Whether a dot or a colon goes on an address or a file name instead of ending a sentence.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetDotJoinsWords(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.dot_joins_words = on != 0);
}

/// The Đoán dấu handle whose table fixes swapped or extra keys on a command line; 0 for none.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetShellFixing(engine: usize, handle: usize) {
    let store = handles::diacritics(handle);
    handles::with_engine(engine, |e| {
        e.shell_learning = store.as_ref().map(|store| Arc::clone(&store.learning));
        e.shell_fixing = store.map(|store| Arc::clone(&store.dictionary));
        e.shell_context.clear();
    });
}

/// A password or other private field: nothing typed there is guessed or learned.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetPrivate(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.set_private(on != 0));
}

/// Whether Đoán dấu may change words before the one that just ended: only where the front end
/// can check them in the field before replacing them.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetWholeRun(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.set_whole_run(on != 0));
}

/// Ends the word just committed but not the run Đoán dấu is guessing, for a front end that types
/// each word into the field itself and resets the engine after it.
#[unsafe(no_mangle)]
pub extern "C" fn EngineEndWord(engine: usize) {
    handles::with_engine(engine, BambooEngine::end_word);
}

/// `ResetEngine` for a word just committed, which the next word still follows.
#[unsafe(no_mangle)]
pub extern "C" fn EngineResetAfterWord(engine: usize) {
    handles::with_engine(engine, BambooEngine::reset_after_word);
}

/// `ResetEngine` where the cursor has not moved, as at a second space.
#[unsafe(no_mangle)]
pub extern "C" fn EngineResetBetweenWords(engine: usize) {
    handles::with_engine(engine, BambooEngine::reset_between_words);
}

/// The margin Đoán dấu fixes syllables nothing knows by in runs started from now: 4, 3 or 2 from
/// cautious to strong, or 0 for no fixing.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetFixing(engine: usize, margin: u8) {
    let margin = (margin != 0).then(|| f64::from(margin));
    handles::with_engine(engine, |e| e.set_fixing(margin));
}

/// Whether Đoán dấu, with Telex, takes a syllable nothing knows as mistyped and fixes it up to
/// three keys off. Off until asked for.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetWideFixing(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.set_wide_fixing(on != 0));
}

/// Whether Đoán dấu adds marks to words typed without them; 0 leaves it only fixing mistyped
/// syllables.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetAddingMarks(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.set_adding_marks(on != 0));
}

/// Whether Đoán dấu leaves every word as typed and only learns from them. `EngineSetDiacritics`
/// turns it off, so it is set again after each.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetChangesNothing(engine: usize, on: u8) {
    handles::with_engine(engine, |e| {
        if let Some(d) = e.diacritics_mut() {
            d.set_changes_nothing(on != 0);
        }
    });
}

/// Whether Đoán dấu also fixes a word it knows to one that differs from it only in marks, once
/// the word after it ends. Off until asked for.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetFixMarks(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.set_fix_marks(on != 0));
}

/// Which words Đoán dấu changed the revert key puts back as typed: 1 all of the run, 2 those
/// among its last three words, 3 those it fixed or was unsure of; anything else makes the key do
/// nothing.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetRevertScope(engine: usize, scope: c_int) {
    let scope = match scope {
        1 => Some(RevertScope::Run),
        2 => Some(RevertScope::LastWords(3)),
        3 => Some(RevertScope::Unsure),
        _ => None,
    };
    handles::with_engine(engine, |e| e.set_revert_scope(scope));
}

/// For the revert key: the text the field shows from the first word `EngineRevert` changes to the
/// cursor, for the front end to check first; null when it changes nothing.
#[unsafe(no_mangle)]
pub extern "C" fn EngineRevertShown(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| e.revert_shown().map(|t| c_string(&t)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// Puts the words back as typed, or as Đoán dấu had them when pressed again right after, and
/// returns the text to put in place of what `EngineRevertShown` returned; null when nothing
/// changes.
#[unsafe(no_mangle)]
pub extern "C" fn EngineRevert(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| e.revert().map(|t| c_string(&t)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// Whether a word without marks that nothing knows, typed and left alone twice, is learned
/// as meant in this field. Off until asked for.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetCountingPlainWords(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.set_counting_plain_words(on != 0));
}

/// Enter or Tab that the front end handles without the engine typed on from the last word, so
/// the reset that follows does not take that word for one about to be removed.
#[unsafe(no_mangle)]
pub extern "C" fn EngineTypedOn(engine: usize) {
    handles::with_engine(engine, |e| e.typed_on());
}

/// Backspace with a modifier, which the front end handles without the engine, may erase the word
/// that was just counted as left alone.
#[unsafe(no_mangle)]
pub extern "C" fn EngineErasedBack(engine: usize) {
    handles::with_engine(engine, |e| e.erased_back());
}

/// The front end dropped a change before the field showed it: Đoán dấu learns no guess of
/// the run.
#[unsafe(no_mangle)]
pub extern "C" fn EngineEditDropped(engine: usize) {
    handles::with_engine(engine, |e| e.edit_dropped());
}

/// Cứu dấu changed `word` in the field, or a key went over it: Đoán dấu does not learn it as a
/// guess left alone.
///
/// # Safety
/// `word` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineGuessChanged(engine: usize, word: *const c_char) {
    // SAFETY: the caller passes a valid C string or null.
    let word = unsafe { string_from_c(word) };
    handles::with_engine(engine, |e| e.guess_changed(&word));
}

/// For Backspace right after the key that committed a fixed word: the text the field shows from
/// that word to the cursor, for the front end to check and delete, the word now reopened as
/// typed; null when there is no fix to take back.
#[unsafe(no_mangle)]
pub extern "C" fn EngineUndoFix(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| e.undo_fix().map(|w| c_string(&w)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// Whether keys typed across a Space may move back to their word: only where the front end can
/// check the words before the cursor in time to replace them.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetMovesSlippedKeys(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.space_slip.off = on == 0);
}

/// Whether a tone key, `w` or a final consonant typed right after a Space may go back to the word
/// before it at once; the change then comes with no commit, for the front end to apply at once.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSetSpaceSlipAtOnce(engine: usize, on: u8) {
    handles::with_engine(engine, |e| e.space_slip.at_once = on != 0);
}

/// `Typing::prepare_slips` for `budget_us` microseconds: 1 once nothing is left to search.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePrepareSlips(engine: usize, budget_us: u32) -> u8 {
    let budget = std::time::Duration::from_micros(budget_us.into());
    handles::with_engine(engine, |e| u8::from(e.prepare_slips(budget))).unwrap_or(1)
}

/// Whether the last key moved a key typed across a Space, with the change still to pull: with no
/// commit, a key moved at once.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSpaceSlipMoved(engine: usize) -> u8 {
    handles::with_engine(engine, |e| u8::from(e.space_slip_moved())).unwrap_or(0)
}

/// For Backspace right after a key that moved a key typed across a Space back to its word: what
/// the field shows from the first word moved to the cursor, for the front end to check before
/// `EngineUndoSpaceSlip`; null when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn EngineSpaceSlipShown(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| {
        e.space_slip_shown().map(|t| c_string(&e.encode_text(t)))
    })
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}

/// For Backspace right after a key that moved a key typed across a Space back to its word: puts
/// the words back as typed, in the format of `EnginePullChanges`: the field ends with the old
/// text and should end with the new one, then shows the preedit. Empty when there is none.
#[unsafe(no_mangle)]
pub extern "C" fn EngineUndoSpaceSlip(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| {
        let text = e.undo_space_slip().map_or_else(String::new, |(old, new)| {
            let (old, new) = (e.encode_text(&old), e.encode_text(&new));
            format!("{}\t{old}{new}", old.len())
        });
        c_string(&text)
    })
    .unwrap_or(std::ptr::null_mut())
}

/// For Backspace right after the key that committed a word which made Đoán dấu fix the word
/// before it: the text the field shows from the fixed word to the cursor, for the front end to
/// check before `EngineUndoEarlierFix`; null when there is no such fix.
#[unsafe(no_mangle)]
pub extern "C" fn EngineEarlierFixShown(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| e.earlier_fix_shown().map(|t| c_string(&t)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// Takes that fix back for good and returns the text to put in place of what
/// `EngineEarlierFixShown` returned; null when there is no such fix.
#[unsafe(no_mangle)]
pub extern "C" fn EngineUndoEarlierFix(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| e.undo_earlier_fix().map(|t| c_string(&t)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// For Cứu chữ: `text`, typed without marks, with the marks Đoán dấu gives it, in the output
/// charset; null without Đoán dấu, in a private field, or when no word changes.
///
/// # Safety
/// `text` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn EngineRestoreText(engine: usize, text: *const c_char) -> *mut c_char {
    // SAFETY: the caller passes a valid C string or null.
    let text = unsafe { string_from_c(text) };
    handles::with_engine(engine, |e| e.restore_text(&text).map(|t| c_string(&t)))
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

/// The word as shown before the last key split it, dropped its tail, or expanded it as a chat
/// abbreviation; empty otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn EnginePullDroppedWord(engine: usize) -> *mut c_char {
    handles::with_engine(engine, |e| c_string(&std::mem::take(&mut e.dropped_word)))
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn EngineKeptAtLastKey(engine: usize) -> u8 {
    handles::with_engine(engine, |e| e.kept_at_last_key()).unwrap_or(false) as u8
}

/// 1 when the input method can compose a word with the key, as VNI does with digits.
#[unsafe(no_mangle)]
pub extern "C" fn EngineComposesWith(engine: usize, key_val: u32) -> u8 {
    handles::with_engine(engine, |e| e.composes_with(key_val)).unwrap_or(false) as u8
}

/// 1 when Backspace may change more than the last character: the keys show as typed, or a reopened
/// word gets its tone back.
#[unsafe(no_mangle)]
pub extern "C" fn EngineShownAsTyped(engine: usize) -> u8 {
    handles::with_engine(engine, |e| e.shown_as_typed() || e.tone_comes_back()).unwrap_or(false)
        as u8
}

/// 1 when `text` is one correctly spelled Vietnamese syllable exactly as written, so `cho` is one
/// and `cuoi`, which needs a mark, is not.
///
/// # Safety
/// `text` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn IsVietnameseSyllable(text: *const c_char) -> u8 {
    // SAFETY: the caller passes a valid C string or null.
    let text = unsafe { string_from_c(text) };
    u8::from(is_syllable(&text))
}

#[cfg(test)]
mod tests;
