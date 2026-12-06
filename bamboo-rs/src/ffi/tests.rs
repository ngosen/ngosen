// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::*;
use std::ffi::CString;
use std::io::Write;

/// Takes a string returned by the C interface.
fn take_string(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: `p` came from c_string, which allocates with malloc.
    unsafe {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        libc::free(p.cast());
        Some(s)
    }
}

fn take_string_array(array: *mut *mut c_char) -> Vec<String> {
    let mut out = Vec::new();
    // SAFETY: `array` came from c_string_array: malloc'd and null-terminated.
    unsafe {
        let mut i = 0;
        while !(*array.add(i)).is_null() {
            out.extend(take_string(*array.add(i)));
            i += 1;
        }
        libc::free(array.cast());
    }
    out
}

fn new_macro_table(pairs: &[(&str, &str)]) -> usize {
    let strings: Vec<CString> = pairs
        .iter()
        .flat_map(|&(k, v)| [k, v])
        .map(|s| CString::new(s).unwrap())
        .collect();
    let mut ptrs: Vec<*const c_char> = strings.iter().map(|s| s.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    // SAFETY: a null-terminated array of valid strings.
    unsafe { NewMacroTable(ptrs.as_ptr()) }
}

/// Hands the content over through a pipe, the way C++ hands over an opened file.
fn new_dictionary(content: &str) -> usize {
    let mut fds = [0; 2];
    // SAFETY: `fds` has room for both ends of the pipe.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // SAFETY: the write end was just opened and is owned here.
    let mut writer = unsafe { std::fs::File::from_raw_fd(fds[1]) };
    writer.write_all(content.as_bytes()).unwrap();
    drop(writer);
    NewDictionary(fds[0] as usize)
}

fn new_engine(name: &str, dict: usize, table: usize) -> usize {
    let name = CString::new(name).unwrap();
    // SAFETY: a valid C string.
    unsafe { NewEngine(name.as_ptr(), dict, table) }
}

fn type_keys(engine: usize, keys: &str) {
    for c in keys.chars() {
        EngineProcessKeyEvent(engine, c as u32, 0);
    }
}

#[test]
fn input_method_names_match_go_order() {
    let names = take_string_array(GetInputMethodNames());
    assert_eq!(names, INPUT_METHOD_NAMES);
}

#[test]
fn charset_names_match_go_order() {
    let names = take_string_array(GetCharsetNames());
    let want = [
        "Unicode",
        "BKHCM 1",
        "BKHCM 2",
        "NCR Decimal",
        "NCR Hex",
        "TCVN3 (ABC)",
        "UTF-8",
        "Unicode C string Decimal",
        "Unicode C string Hex",
        "Unicode tổ hợp",
        "VIQR",
        "VISCII",
        "VNI Windows",
        "VPS",
        "Vietware Full",
        "Vietware X",
        "Windows 1258 codepage",
    ];
    assert_eq!(names, want);
}

#[test]
fn new_engine_needs_a_macro_table() {
    assert_eq!(new_engine("Telex", 0, 0), 0);
    let dict = new_dictionary("chào\n");
    assert_eq!(
        new_engine("Telex", dict, dict),
        0,
        "a dictionary is not a macro table"
    );
    DeleteObject(dict);
}

#[test]
fn invalid_handles_are_ignored() {
    assert_eq!(EngineProcessKeyEvent(0, 'a' as u32, 0), 0);
    assert!(take_string(EnginePullPreedit(0)).is_none());
    assert!(take_string(EnginePullRawText(0)).is_none());
    assert!(take_string(EnginePullCommit(0)).is_none());
    EngineCommitPreedit(0);
    ResetEngine(0);
    DeleteObject(0);
    DeleteObject(usize::MAX);
}

#[test]
fn dictionary_words_are_lowercased_and_trimmed() {
    let dict = new_dictionary("Chào\r\n\nkhỏe\nTÔI");
    let words = handles::dictionary(dict).unwrap();
    for w in ["chào", "khỏe", "tôi"] {
        assert!(words.contains(w), "{w}");
    }
    assert!(!words.contains(""), "blank lines are skipped");
    DeleteObject(dict);
    assert_eq!(NewDictionary(usize::MAX), 0);
}

#[test]
fn raw_text_returns_the_keys_typed() {
    let table = new_macro_table(&[]);
    let engine = new_engine("Telex", 0, table);
    DeleteObject(table);
    type_keys(engine, "tieengs");
    assert_eq!(
        take_string(EnginePullPreedit(engine)).as_deref(),
        Some("tiếng")
    );
    assert_eq!(
        take_string(EnginePullRawText(engine)).as_deref(),
        Some("tieengs")
    );
    ResetEngine(engine);
    assert_eq!(take_string(EnginePullRawText(engine)).as_deref(), Some(""));
    DeleteObject(engine);
}

#[test]
fn typing_through_the_c_interface() {
    let table = new_macro_table(&[("vn", "Việt Nam")]);
    let dict = new_dictionary("chào\n");
    let engine = new_engine("Telex", dict, table);
    assert_ne!(engine, 0);
    // The engine keeps its own references.
    DeleteObject(dict);
    DeleteObject(table);

    type_keys(engine, "chaof");
    assert_eq!(
        take_string(EnginePullPreedit(engine)).as_deref(),
        Some("chào")
    );
    type_keys(engine, " ");
    assert_eq!(
        take_string(EnginePullCommit(engine)).as_deref(),
        Some("chào ")
    );
    assert_eq!(
        take_string(EnginePullCommit(engine)).as_deref(),
        Some(""),
        "commit is taken once"
    );

    let option = EngineOption {
        auto_non_vn_restore: true,
        dd_free_style: true,
        macro_enabled: true,
        auto_capitalize_macro: false,
        spell_check_with_dicts: true,
        output_charset: c"Unicode".as_ptr(),
        modern_style: false,
        free_marking: true,
        w2u: 2,
        bracket_transform: 0,
        time_format: c"%H:%M".as_ptr(),
        date_format: c"%d/%m/%Y".as_ptr(),
        teencode: false,
    };
    // SAFETY: a valid option struct.
    unsafe { EngineSetOption(engine, &option) };
    type_keys(engine, "vn ");
    assert_eq!(
        take_string(EnginePullCommit(engine)).as_deref(),
        Some("Việt Nam ")
    );

    // SAFETY: a valid C string.
    unsafe { EngineRebuildFromText(engine, c"tôi".as_ptr()) };
    type_keys(engine, "s");
    assert_eq!(
        take_string(EnginePullPreedit(engine)).as_deref(),
        Some("tối")
    );
    DeleteObject(engine);
}

#[test]
fn set_option_applies_settings_and_charset() {
    let table = new_macro_table(&[]);
    let engine = new_engine("Telex", 0, table);
    let option = EngineOption {
        auto_non_vn_restore: true,
        dd_free_style: true,
        macro_enabled: false,
        auto_capitalize_macro: false,
        spell_check_with_dicts: false,
        output_charset: c"VIQR".as_ptr(),
        modern_style: true,
        free_marking: true,
        w2u: 0,
        bracket_transform: 2,
        time_format: c"%H:%M".as_ptr(),
        date_format: c"%d/%m/%Y".as_ptr(),
        teencode: false,
    };
    // SAFETY: a valid option struct.
    unsafe { EngineSetOption(engine, &option) };
    type_keys(engine, "hoaf");
    EngineCommitPreedit(engine);
    assert_eq!(
        take_string(EnginePullCommit(engine)).as_deref(),
        Some("hoa`")
    );
    type_keys(engine, "t[");
    assert_eq!(
        take_string(EnginePullPreedit(engine)).as_deref(),
        Some("to+")
    );
    DeleteObject(engine);
    DeleteObject(table);
}

#[test]
fn unknown_input_method_types_keys_as_is() {
    let table = new_macro_table(&[]);
    let engine = new_engine("Telex 2", 0, table);
    assert_ne!(engine, 0);
    type_keys(engine, "aa");
    EngineCommitPreedit(engine);
    assert_eq!(take_string(EnginePullCommit(engine)).as_deref(), Some("aa"));
    DeleteObject(engine);
    DeleteObject(table);
}

#[test]
fn custom_engine_uses_its_definition() {
    let table = new_macro_table(&[]);
    let keys: Vec<CString> = ["q", "DauSac", "a", "A_Â"]
        .iter()
        .map(|s| CString::new(*s).unwrap())
        .collect();
    let mut ptrs: Vec<*const c_char> = keys.iter().map(|s| s.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    // SAFETY: a null-terminated array of valid strings.
    let engine = unsafe { NewCustomEngine(ptrs.as_ptr(), 0, table) };
    type_keys(engine, "aaq");
    assert_eq!(take_string(EnginePullPreedit(engine)).as_deref(), Some("ấ"));
    DeleteObject(engine);
    DeleteObject(table);
}

#[test]
fn convert_text_reports_unknown_names() {
    let convert = |text: &str, from: &str, to: &str, case: c_int| {
        let (text, from, to) = (
            CString::new(text).unwrap(),
            CString::new(from).unwrap(),
            CString::new(to).unwrap(),
        );
        // SAFETY: the arguments are NUL-terminated strings.
        take_string(unsafe { ConvertText(text.as_ptr(), from.as_ptr(), to.as_ptr(), case, false) })
    };
    assert_eq!(
        convert("TiÕng ViÖt", "TCVN3 (ABC)", "Unicode", 0).as_deref(),
        Some("Tiếng Việt")
    );
    assert_eq!(
        convert("Tiếng Việt", "Unicode", "VNI Windows", 1).as_deref(),
        Some("TIEÁNG VIEÄT")
    );
    assert_eq!(convert("a", "Latin-1", "Unicode", 0), None);
    assert_eq!(convert("a", "Unicode", "Unicode", 5), None);
}

fn is_syllable(text: &str) -> bool {
    let text = CString::new(text).unwrap();
    // SAFETY: `text` is a NUL-terminated string.
    unsafe { IsVietnameseSyllable(text.as_ptr()) == 1 }
}

#[test]
fn plain_words_that_are_already_vietnamese() {
    for word in ["cho", "trong", "khi", "meo", "xe", "cười", "khóc", "đạp"] {
        assert!(is_syllable(word), "{word}");
    }
    for word in [
        "cuoi", "khoc", "dap", "car", "haha", "ok", "", "xe dap", "b", "đ", "ngh", "kk",
    ] {
        assert!(!is_syllable(word), "{word}");
    }
}

// Prints the phrases in NGOSEN_WORDS whose every word is a Vietnamese syllable, for
// misc/gen-emoji-keywords.py: the engine does not offer those as English keywords.
#[test]
#[ignore = "generator input, not a check"]
fn print_vietnamese_phrases() {
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    for phrase in std::fs::read_to_string(path).unwrap().lines() {
        if !phrase.is_empty() && phrase.split(' ').all(is_syllable) {
            println!("VIETNAMESE\t{phrase}");
        }
    }
}

#[test]
fn a_waiting_save_waits_for_the_one_running() {
    let dir = std::env::temp_dir().join(format!("ngosen-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let table = include_bytes!("../engine/tiny.timsen").to_vec();
    let table = Arc::new(timsen::Table::from_bytes(table).unwrap());
    let store = DiacriticsStore {
        dictionary: Arc::new(Mutex::new(timsen::Dictionary::open(
            table,
            dir.join("learned"),
        ))),
        path: dir.join("learned"),
        saving: Mutex::default(),
        learning: Arc::new(crate::engine::Learning::new(true)),
        extras: Mutex::default(),
    };
    lock_dictionary(&store.dictionary).learn(&[Some("ngó"), Some("sen")]);
    assert!(save_diacritics(&store, false));
    lock_dictionary(&store.dictionary).learn(&[Some("gõ"), Some("phím")]);
    save_diacritics(&store, true);
    let dirty = lock_dictionary(&store.dictionary).is_dirty();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!dirty, "everything learned is in the file");
}

#[test]
fn the_names_list_beside_the_table_gives_listed_names_their_marks() {
    let dir = std::env::temp_dir().join(format!("ngosen-names-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let table = dir.join("table");
    std::fs::write(&table, include_bytes!("../engine/tiny.timsen")).unwrap();
    let names = dir.join("names");
    std::fs::write(
        &names,
        "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\ngỗ bán\n",
    )
    .unwrap();
    let restore = |names: &str| {
        let (table, _) = open_table(table.to_str().unwrap(), names).unwrap();
        table.restore(&["toi", "Go", "Ban"], timsen::ToneStyle::New)[1..].to_vec()
    };
    let listed = restore(names.to_str().unwrap());
    let missing = restore(dir.join("none").to_str().unwrap());
    let unlisted = restore("");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(listed, ["Gỗ", "Bán"]);
    assert_ne!(unlisted, ["Gỗ", "Bán"]);
    assert_eq!(
        missing, unlisted,
        "a missing list leaves the table as it is"
    );
}

#[test]
fn the_extras_file_changes_while_open_and_what_was_learned_stays() {
    let dir = std::env::temp_dir().join(format!("ngosen-extras-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("table"), include_bytes!("../engine/tiny.timsen")).unwrap();
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 0\n";
    std::fs::write(dir.join("names"), names).unwrap();
    let sayings = "timsen-extras 1\ncapitals 0 0\nsayings 4 1\ntôi gỗ bán phím\nnames 0\n";
    std::fs::write(dir.join("sayings"), sayings).unwrap();
    std::fs::write(dir.join("broken"), "timsen-extras 1\n").unwrap();
    let path = |name: &str| CString::new(dir.join(name).to_str().unwrap()).unwrap();
    let (table, learned) = (path("table"), path("learned"));
    // SAFETY: valid C strings.
    let handle =
        unsafe { DiacriticsOpen(table.as_ptr(), path("names").as_ptr(), learned.as_ptr()) };
    let store = handles::diacritics(handle).unwrap();
    lock_dictionary(&store.dictionary).learn(&[Some("tôi"), Some("gỗ")]);
    let saved = || {
        let mut out = Vec::new();
        lock_dictionary(&store.dictionary).save(&mut out).unwrap();
        out
    };
    let restore = || {
        let dictionary = lock_dictionary(&store.dictionary);
        let words = ["toi", "go", "ban", "phim"];
        dictionary
            .table()
            .restore(&words, timsen::ToneStyle::New)
            .join(" ")
    };
    let (before, plain) = (saved(), restore());
    // SAFETY: valid C strings.
    let set = |name: &str| unsafe { DiacriticsSetExtras(handle, path(name).as_ptr()) };
    assert_eq!(set("sayings"), 1);
    let with_sayings = restore();
    let kept = saved();
    assert_eq!(set("broken"), 0, "a bad file is not loaded");
    let after_broken = restore();
    assert_eq!(set("names"), 1);
    let back = restore();
    std::fs::remove_dir_all(&dir).unwrap();
    DeleteObject(handle);
    assert_ne!(plain, "tôi gỗ bán phím");
    assert_eq!(with_sayings, "tôi gỗ bán phím");
    assert_eq!(kept, before, "what was learned moves to the new table");
    assert_eq!(after_broken, with_sayings, "the loaded file stays");
    assert_eq!(back, plain);
}

#[test]
fn a_missing_extras_file_is_never_taken_as_loaded() {
    let dir = std::env::temp_dir().join(format!("ngosen-missing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("table"), include_bytes!("../engine/tiny.timsen")).unwrap();
    let sayings = "timsen-extras 1\ncapitals 0 0\nsayings 4 1\ntôi gỗ bán phím\nnames 0\n";
    std::fs::write(dir.join("sayings"), sayings).unwrap();
    let path = |name: &str| CString::new(dir.join(name).to_str().unwrap()).unwrap();
    let (table, learned) = (path("table"), path("learned"));
    // SAFETY: valid C strings.
    let handle = unsafe { DiacriticsOpen(table.as_ptr(), path("none").as_ptr(), learned.as_ptr()) };
    let store = handles::diacritics(handle).unwrap();
    let restore = || {
        let dictionary = lock_dictionary(&store.dictionary);
        let words = ["toi", "go", "ban", "phim"];
        dictionary
            .table()
            .restore(&words, timsen::ToneStyle::New)
            .join(" ")
    };
    // SAFETY: valid C strings.
    let set = |name: &str| unsafe { DiacriticsSetExtras(handle, path(name).as_ptr()) };
    let missing_at_open = set("none");
    assert_eq!(set("sayings"), 1);
    let missing_later = set("none");
    let after_missing = restore();
    std::fs::remove_dir_all(&dir).unwrap();
    DeleteObject(handle);
    assert_eq!(
        missing_at_open, 0,
        "a file missing when opened did not load"
    );
    assert_eq!(missing_later, 0);
    assert_ne!(
        after_missing, "tôi gỗ bán phím",
        "a missing file takes the old one away"
    );
}

#[test]
fn a_suggestion_is_picked_and_taken_back_through_the_c_interface() {
    let dir = std::env::temp_dir().join(format!("ngosen-suggest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("table"), include_bytes!("../engine/tiny.timsen")).unwrap();
    let (table, learned) = (
        CString::new(dir.join("table").to_str().unwrap()).unwrap(),
        CString::new(dir.join("learned").to_str().unwrap()).unwrap(),
    );
    // SAFETY: valid C strings.
    let diacritics = unsafe { DiacriticsOpen(table.as_ptr(), c"".as_ptr(), learned.as_ptr()) };
    std::fs::remove_dir_all(&dir).unwrap();
    let (dict, macros) = (new_dictionary(""), new_macro_table(&[]));
    let engine = new_engine("Telex", dict, macros);
    EngineSetDiacritics(engine, diacritics);
    EngineSetSuggesting(engine, 1);
    type_keys(engine, "toi ");
    take_string(EnginePullCommit(engine));
    // The front end applies Đoán dấu's changes after each key.
    take_string(EnginePullChanges(engine));
    type_keys(engine, "g");
    let words = take_string_array(EngineSuggestions(engine));
    let at = words.iter().position(|w| w == "gõ").expect("gõ is offered");
    assert_eq!(EnginePick(engine, at as u32), 1);
    assert_eq!(
        take_string(EnginePullCommit(engine)).as_deref(),
        Some("gõ ")
    );
    assert_eq!(
        take_string(EngineTakeBackPick(engine)).as_deref(),
        Some("gõ ")
    );
    assert_eq!(take_string(EnginePullPreedit(engine)).as_deref(), Some("g"));
    assert_eq!(EnginePick(engine, 0), 0, "nothing left to pick");
    for handle in [engine, dict, macros, diacritics] {
        DeleteObject(handle);
    }
}

#[test]
fn a_selection_gets_its_marks_through_the_c_interface() {
    let dir = std::env::temp_dir().join(format!("ngosen-selection-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("table"), include_bytes!("../engine/tiny.timsen")).unwrap();
    let (table, learned) = (
        CString::new(dir.join("table").to_str().unwrap()).unwrap(),
        CString::new(dir.join("learned").to_str().unwrap()).unwrap(),
    );
    // SAFETY: valid C strings.
    let diacritics = unsafe { DiacriticsOpen(table.as_ptr(), c"".as_ptr(), learned.as_ptr()) };
    std::fs::remove_dir_all(&dir).unwrap();
    let (dict, macros) = (new_dictionary(""), new_macro_table(&[]));
    let engine = new_engine("Telex", dict, macros);
    let text = CString::new("toi go phim.").unwrap();
    // SAFETY: a valid C string.
    let none = unsafe { EngineRestoreSelection(engine, text.as_ptr()) };
    assert!(none.is_null(), "no table, no marks");
    EngineSetDiacritics(engine, diacritics);
    // SAFETY: a valid C string.
    let pieces = take_string_array(unsafe { EngineRestoreSelection(engine, text.as_ptr()) });
    assert_eq!(pieces.len() % 6, 0, "{pieces:?}");
    let typed: String = pieces.chunks(6).map(|p| p[1].as_str()).collect();
    assert_eq!(typed, "toi go phim.");
    let written: String = pieces.chunks(6).map(|p| p[2].as_str()).collect();
    assert_eq!(written, "tôi gõ phím.");
    let kinds: Vec<&str> = pieces.chunks(6).map(|p| p[0].as_str()).collect();
    assert_eq!(kinds, ["s", "k", "s", "k", "s", "k"]);
    assert_eq!(pieces[1..6], ["toi", "tôi", "tôi", "toi", ""]);
    for handle in [engine, dict, macros, diacritics] {
        DeleteObject(handle);
    }
}

#[test]
fn the_dictionary_every_field_shares_fades_new_words_past_the_cap() {
    let dir = std::env::temp_dir().join(format!("ngosen-fade-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("table"), include_bytes!("../engine/tiny.timsen")).unwrap();
    let (table, learned) = (
        CString::new(dir.join("table").to_str().unwrap()).unwrap(),
        CString::new(dir.join("learned").to_str().unwrap()).unwrap(),
    );
    // SAFETY: valid C strings.
    let diacritics = unsafe { DiacriticsOpen(table.as_ptr(), c"".as_ptr(), learned.as_ptr()) };
    std::fs::remove_dir_all(&dir).unwrap();
    let store = handles::diacritics(diacritics).unwrap();
    let weight = {
        let mut d = lock_dictionary(&store.dictionary);
        for i in 0..=crate::engine::NEW_WORDS_CAP {
            let word = format!("zq{i}x");
            d.learn(&[Some(word.as_str())]);
        }
        d.snapshot().new_weight()
    };
    DeleteObject(diacritics);
    assert!(weight <= crate::engine::NEW_WORDS_CAP, "{weight}");
}
