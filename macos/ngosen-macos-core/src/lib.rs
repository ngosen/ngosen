// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Thin, memory-safe C-ABI wrapper around `ngosen-bamboo` for macOS Intel (`x86_64-apple-darwin`).
//!
//! Data files (`diacritics.timsen`, `diacritics.names`, dictionaries) are from `ngosen/ngosen`
//! and licensed under CC BY-SA 4.0 / GPL-3.0-or-later.

use std::ffi::{CStr, CString};
use std::fs::File;
use std::os::raw::c_char;
use std::os::unix::io::IntoRawFd;
use std::ptr;

use ngosen_bamboo::{
    DeleteObject, DiacriticsOpen, EngineProcessKeyEvent, EnginePullCommit, EnginePullPreedit,
    EngineSetDiacritics, EngineSetEnglishWords, EngineSetKeepGuard, EngineSetOption,
    EngineOption, Init, NewDictionary, NewEngine, NewMacroTable, NewWordList, ResetEngine,
};

#[repr(C)]
pub struct NgoSenKeyResult {
    pub handled: bool,
    pub backspace_count: u32,
    pub commit_text: *mut c_char,
    pub preedit_text: *mut c_char,
}

pub struct NgoSenEngine {
    engine: usize,
    dict: usize,
    macro_table: usize,
    diacritics: usize,
    english: usize,
    keep: usize,
    last_preedit: String,
    _charset: CString,
    _time_fmt: CString,
    _date_fmt: CString,
}

fn cstr_opt(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .ok()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_owned())
}

fn open_fd(path: &str) -> Option<usize> {
    File::open(path).ok().map(|f| f.into_raw_fd() as usize)
}

fn take_c_string(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    unsafe { libc::free(ptr.cast()) };
    Some(s)
}

fn to_c_string(s: &str) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ngosen_macos_init(
    dict_path: *const c_char,
    table_path: *const c_char,
    names_path: *const c_char,
    english_path: *const c_char,
    keep_path: *const c_char,
) -> *mut NgoSenEngine {
    Init();

    let dict = cstr_opt(dict_path)
        .and_then(|p| open_fd(&p))
        .map(|fd| NewDictionary(fd))
        .unwrap_or(0);

    // NewEngine requires a valid macro table handle even when macros are disabled.
    let macro_table = unsafe { NewMacroTable(ptr::null_mut()) };
    let telex = CString::new("Telex").expect("static string");
    let engine = unsafe { NewEngine(telex.as_ptr(), dict, macro_table) };
    if engine == 0 {
        if macro_table != 0 {
            DeleteObject(macro_table);
        }
        if dict != 0 {
            DeleteObject(dict);
        }
        return ptr::null_mut();
    }

    let english = cstr_opt(english_path)
        .and_then(|p| open_fd(&p))
        .map(|fd| NewWordList(fd))
        .unwrap_or(0);
    if english != 0 {
        EngineSetEnglishWords(engine, english);
    }

    let keep = cstr_opt(keep_path)
        .and_then(|p| open_fd(&p))
        .map(|fd| NewWordList(fd))
        .unwrap_or(0);
    if keep != 0 {
        EngineSetKeepGuard(engine, keep);
    }

    let diacritics = match (cstr_opt(table_path), cstr_opt(names_path), cstr_opt(dict_path)) {
        (Some(t), Some(n), Some(d)) => {
            let ct = CString::new(t).ok();
            let cn = CString::new(n).ok();
            let cd = CString::new(d).ok();
            match (ct, cn, cd) {
                (Some(ct), Some(cn), Some(cd)) => {
                    unsafe { DiacriticsOpen(ct.as_ptr(), cn.as_ptr(), cd.as_ptr()) }
                }
                _ => 0,
            }
        }
        _ => 0,
    };
    if diacritics != 0 {
        EngineSetDiacritics(engine, diacritics);
    }

    let charset = CString::new("Unicode").expect("static string");
    let time_fmt = CString::new("%H:%M").expect("static string");
    let date_fmt = CString::new("%d/%m/%Y").expect("static string");
    let mut opt = EngineOption {
        auto_non_vn_restore: true,
        dd_free_style: true,
        macro_enabled: false,
        auto_capitalize_macro: false,
        spell_check_with_dicts: dict != 0,
        output_charset: charset.as_ptr(),
        modern_style: true,
        free_marking: true,
        // W2uMode::Everywhere so standalone "w" maps to "ư".
        w2u: 2,
        bracket_transform: 0,
        time_format: time_fmt.as_ptr(),
        date_format: date_fmt.as_ptr(),
        teencode: false,
    };
    unsafe { EngineSetOption(engine, &mut opt) };

    Box::into_raw(Box::new(NgoSenEngine {
        engine,
        dict,
        macro_table,
        diacritics,
        english,
        keep,
        last_preedit: String::new(),
        _charset: charset,
        _time_fmt: time_fmt,
        _date_fmt: date_fmt,
    }))
}

#[unsafe(no_mangle)]
pub extern "C" fn ngosen_macos_free(engine: *mut NgoSenEngine) {
    if engine.is_null() {
        return;
    }
    let state = unsafe { Box::from_raw(engine) };
    if state.engine != 0 {
        DeleteObject(state.engine);
    }
    if state.diacritics != 0 {
        DeleteObject(state.diacritics);
    }
    if state.english != 0 {
        DeleteObject(state.english);
    }
    if state.keep != 0 {
        DeleteObject(state.keep);
    }
    if state.macro_table != 0 {
        DeleteObject(state.macro_table);
    }
    if state.dict != 0 {
        DeleteObject(state.dict);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ngosen_macos_reset(engine: *mut NgoSenEngine) {
    if engine.is_null() {
        return;
    }
    let state = unsafe { &mut *engine };
    ResetEngine(state.engine);
    state.last_preedit.clear();
}

#[unsafe(no_mangle)]
pub extern "C" fn ngosen_macos_process_key(
    engine: *mut NgoSenEngine,
    key_val: u32,
    modifiers: u32,
) -> NgoSenKeyResult {
    if engine.is_null() {
        return NgoSenKeyResult {
            handled: false,
            backspace_count: 0,
            commit_text: ptr::null_mut(),
            preedit_text: ptr::null_mut(),
        };
    }
    let state = unsafe { &mut *engine };
    let handled = EngineProcessKeyEvent(state.engine, key_val, modifiers) != 0;
    let commit = take_c_string(EnginePullCommit(state.engine)).unwrap_or_default();
    let preedit = take_c_string(EnginePullPreedit(state.engine)).unwrap_or_default();

    let prev_chars = state.last_preedit.chars().count() as u32;
    state.last_preedit = preedit.clone();

    NgoSenKeyResult {
        handled,
        backspace_count: if handled { prev_chars } else { 0 },
        commit_text: if commit.is_empty() {
            ptr::null_mut()
        } else {
            to_c_string(&commit)
        },
        preedit_text: if preedit.is_empty() {
            ptr::null_mut()
        } else {
            to_c_string(&preedit)
        },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ngosen_macos_free_result(result: NgoSenKeyResult) {
    ngosen_macos_free_string(result.commit_text);
    ngosen_macos_free_string(result.preedit_text);
}

#[unsafe(no_mangle)]
pub extern "C" fn ngosen_macos_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            drop(CString::from_raw(s));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_keys(engine: *mut NgoSenEngine, keys: &str) -> String {
        let mut last = String::new();
        for b in keys.bytes() {
            let res = ngosen_macos_process_key(engine, b as u32, 0);
            if !res.preedit_text.is_null() {
                last = unsafe { CStr::from_ptr(res.preedit_text) }
                    .to_string_lossy()
                    .into_owned();
            } else if !res.commit_text.is_null() {
                last = unsafe { CStr::from_ptr(res.commit_text) }
                    .to_string_lossy()
                    .into_owned();
            }
            ngosen_macos_free_result(res);
        }
        last
    }

    #[test]
    fn telex_typing_and_reset() {
        let engine = ngosen_macos_init(
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
        );
        assert!(!engine.is_null());
        assert_eq!(type_keys(engine, "tooi"), "tôi");
        ngosen_macos_reset(engine);
        assert_eq!(type_keys(engine, "vieetj"), "việt");
        ngosen_macos_reset(engine);
        assert_eq!(type_keys(engine, "w"), "ư");
        ngosen_macos_free(engine);
    }
}
