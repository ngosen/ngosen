// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::*;

fn with_macros(capitalize: bool) -> Typing {
    let mut t = telex();
    t.set_macros(Some(&Macros::new(
        [("vn", "Việt Nam"), ("hn", "$DATE")],
        capitalize,
    )));
    t
}

#[test]
fn an_abbreviation_inside_an_address_or_a_name_stays_as_typed() {
    let shorthand = ChatShorthand::open(None);
    let typed_with = |input: &str| {
        let mut t = telex();
        t.set_shorthand(Some(&shorthand));
        typed(&mut t, input)
    };
    for input in ["ae@x ", "ko_x ", "ko/x ", "ko#x ", "ko=x ", "ko-x "] {
        assert_eq!(typed_with(input), input);
    }
    for input in [
        "ko ", "ko, ", "ko. ", "ko! ", "ko? ", "ko) ", "ko\" ", "ko* ", "ko(co) ", "ko~ ", "ko| ",
    ] {
        assert_eq!(typed_with(input), format!("không{}", &input[2..]));
    }
    // The user's own macros expand at any mark.
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    t.set_macros(Some(&Macros::new([("ae", "abc")], true)));
    assert_eq!(typed(&mut t, "ae@x "), "abc@x ");
}

#[test]
fn macros_expand_when_a_word_ends() {
    assert_eq!(typed(&mut telex(), "vn "), "vn ");
    let mut t = with_macros(true);
    assert_eq!(typed(&mut t, "vn "), "việt nam ");
    assert_eq!(typed(&mut t, "Vn "), "Việt Nam ");
    assert_eq!(typed(&mut t, "VN."), "VIỆT NAM.");
    assert_eq!(typed(&mut with_macros(false), "VN "), "Việt Nam ");
    let date = typed(&mut t, "hn ");
    assert!(!date.contains('$') && date.contains('/'), "{date:?}");
    t.set_macros(None);
    assert_eq!(typed(&mut t, "vn "), "vn ");
}

#[test]
fn tab_expands_a_macro_for_the_marks_backspace_kept() {
    // Backspace keeps the marks of `drăng` on `drăn`, which Tab must look the macro up by.
    let mut t = telex();
    t.set_macros(Some(&Macros::new([("drăn", "X")], false)));
    typed(&mut t, "drawng⌫");
    assert_eq!(t.preedit(), "drăn");
    assert!(t.engine.process_key_event(crate::engine::KEY_TAB, 0));
    assert_eq!(t.take_commit(), "X");
}

/// Types `ko` and Space, then takes the abbreviation back as Backspace right after it would.
fn take_back_ko(shorthand: &ChatShorthand) -> String {
    let mut t = telex();
    t.set_shorthand(Some(shorthand));
    let expanded = typed(&mut t, "ko ");
    let dropped = t.take_dropped_word();
    t.reopen_committed(&dropped);
    t.key(Key::Char(' '));
    assert_eq!(t.take_commit(), "ko ");
    expanded
}

#[test]
fn an_abbreviation_taken_back_twice_stays_as_typed() {
    let path = std::env::temp_dir().join(format!("ngosen-kept-shorthand-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let shorthand = ChatShorthand::open(Some(&path));
    assert_eq!(take_back_ko(&shorthand), "không ");
    assert_eq!(take_back_ko(&shorthand), "không ");
    let ko = |shorthand: &ChatShorthand| {
        let mut t = telex();
        t.set_shorthand(Some(shorthand));
        typed(&mut t, "ko ")
    };
    assert_eq!(ko(&shorthand), "ko ");
    // The file keeps it for the next start.
    let reopened = ChatShorthand::open(Some(&path));
    assert_eq!(ko(&reopened), "ko ");
    reopened.forget().unwrap();
    assert_eq!(ko(&reopened), "không ");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn programs_sharing_the_file_count_together() {
    // On Windows each app types through its own copy of the core, over the same file.
    let path = std::env::temp_dir().join(format!("ngosen-kept-shared-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let (one, other) = (
        ChatShorthand::open(Some(&path)),
        ChatShorthand::open(Some(&path)),
    );
    take_back_ko(&one);
    take_back_ko(&other);
    let ko = |shorthand: &ChatShorthand| {
        let mut t = telex();
        t.set_shorthand(Some(shorthand));
        typed(&mut t, "ko ")
    };
    assert_eq!(
        ko(&one),
        "ko ",
        "the next word reads what the other program kept"
    );
    let kept = |shorthand: &ChatShorthand| {
        (shorthand.list().into_iter()).any(|(key, _, kept)| key == "ko" && kept)
    };
    assert!(kept(&other));
    assert!(kept(&one), "the other program's count is read back");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "ko\t2\n");
    // The settings window lets it expand again through one; the other sees it at the next word.
    one.expand_again("ko").unwrap();
    assert_eq!(ko(&other), "không ");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_private_field_expands_nothing() {
    let shorthand = ChatShorthand::open(None);
    let mut t = with_macros(true);
    t.set_shorthand(Some(&shorthand));
    t.set_private();
    assert_eq!(typed(&mut t, "vn ko "), "vn ko ");
    // Set after it turned private, they still do nothing.
    t.set_macros(Some(&Macros::new([("dc", "được")], true)));
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "dc ko "), "dc ko ");
}

#[test]
fn turning_abbreviations_off_counts_the_last_as_kept() {
    let shorthand = ChatShorthand::open(None);
    assert_eq!(take_back_ko(&shorthand), "không ");
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "ko "), "không ");
    t.set_shorthand(None);
    typed(&mut t, "a ");
    // Not two take-backs in a row: the expansion in between was kept.
    assert_eq!(take_back_ko(&shorthand), "không ");
    assert_eq!(take_back_ko(&shorthand), "không ");
}

#[test]
fn an_abbreviation_left_by_closing_the_field_counts_as_kept() {
    let shorthand = ChatShorthand::open(None);
    assert_eq!(take_back_ko(&shorthand), "không ");
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "ko "), "không ");
    t.reset();
    assert_eq!(take_back_ko(&shorthand), "không ");
    {
        let mut t = telex();
        t.set_shorthand(Some(&shorthand));
        assert_eq!(typed(&mut t, "ko "), "không ");
    }
    assert_eq!(take_back_ko(&shorthand), "không ");
    assert_eq!(take_back_ko(&shorthand), "không ");
}

#[test]
fn setting_the_same_tables_again_keeps_the_take_back() {
    let shorthand = ChatShorthand::open(None);
    assert_eq!(take_back_ko(&shorthand), "không ");
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "ko "), "không ");
    t.set_shorthand(Some(&shorthand));
    t.set_macros(Some(&Macros::new([("vn", "Việt Nam")], true)));
    let dropped = t.take_dropped_word();
    t.reopen_committed(&dropped);
    assert_eq!(typed(&mut t, " ko "), "ko ko ");
}

#[test]
fn backspace_takes_back_the_keys_a_space_dropped() {
    let mut t = telex();
    typed(&mut t, "dduowcjd");
    t.set_drop_kept_tail(true);
    assert_eq!(typed(&mut t, " "), "được ");
    assert_eq!(t.take_back_word().as_deref(), Some("được "));
    assert_eq!(t.preedit(), "đượcd");
    assert_eq!(t.take_back_word(), None);
}

#[test]
fn a_word_taken_back_from_a_dropped_tail_keeps_its_keys_on_the_next_space() {
    // The front end allows dropping again before every key, as it cannot tell a taken-back word.
    for (keys, first, kept) in [
        ("gieefgs", "giếng ", "giềgs "),
        ("dduowcjd", "được ", "đượcd "),
    ] {
        let mut t = telex();
        typed(&mut t, keys);
        t.set_drop_kept_tail(true);
        assert_eq!(typed(&mut t, " "), first);
        assert!(t.take_back_word().is_some());
        t.set_drop_kept_tail(true);
        assert_eq!(typed(&mut t, " "), kept, "{keys}");

        // The Linux addon takes the dropped word and reopens it itself.
        let mut t = telex();
        typed(&mut t, keys);
        t.set_drop_kept_tail(true);
        typed(&mut t, " ");
        let dropped = t.take_dropped_word();
        t.reopen_committed(&dropped);
        t.set_drop_kept_tail(true);
        assert_eq!(typed(&mut t, " "), kept, "{keys} reopened");
    }
}

#[test]
fn a_word_typed_again_after_a_take_back_is_emptied_drops_its_tail() {
    let mut t = telex();
    typed(&mut t, "gieefgs");
    t.set_drop_kept_tail(true);
    typed(&mut t, " ");
    assert!(t.take_back_word().is_some());
    t.rebuild("");
    typed(&mut t, "gieefgs");
    t.set_drop_kept_tail(true);
    let asked = t.peek(Key::Char(' '));
    assert_eq!(typed(&mut t, " "), "giếng ");
    assert_eq!(asked.commit, "giếng ");
}

#[test]
fn an_abbreviation_taken_back_stays_held_when_the_same_word_is_rebuilt() {
    let shorthand = ChatShorthand::open(None);
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "ko "), "không ");
    assert!(t.take_back_word().is_some());
    t.rebuild("ko");
    assert_eq!(typed(&mut t, " "), "ko ");
}

#[test]
fn backspace_takes_back_an_abbreviation_until_it_is_kept() {
    let shorthand = ChatShorthand::open(None);
    let take_back = || {
        let mut t = telex();
        t.set_shorthand(Some(&shorthand));
        let expanded = typed(&mut t, "ko ");
        let shown = t.take_back_word();
        (expanded, shown, t.preedit().to_string(), typed(&mut t, " "))
    };
    for _ in 0..2 {
        let back = (
            "không ".into(),
            Some("không ".into()),
            "ko".into(),
            "ko ".into(),
        );
        assert_eq!(take_back(), back);
    }
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "ko "), "ko ");
}

#[test]
fn only_the_next_backspace_takes_a_word_back() {
    let shorthand = ChatShorthand::open(None);
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    typed(&mut t, "ko a");
    assert_eq!(t.take_back_word(), None);
    typed(&mut t, " toi ");
    assert_eq!(t.take_back_word(), None, "nothing was dropped");
    typed(&mut t, "ko ");
    t.reset();
    assert_eq!(t.take_back_word(), None, "the cursor moved");
    typed(&mut t, "ko ");
    t.rebuild("nam");
    assert_eq!(t.take_back_word(), None, "another word was rebuilt");
    t.reset();
    typed(&mut t, "ko ");
    t.set_private();
    assert_eq!(t.take_back_word(), None, "the field turned private");
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    // The caller taking the dropped word first does not stop it.
    typed(&mut t, "ko ");
    t.take_dropped_word();
    assert_eq!(t.take_back_word().as_deref(), Some("không "));
}

#[test]
fn another_abbreviations_table_ends_the_take_back() {
    let mut t = telex();
    t.set_shorthand(Some(&ChatShorthand::open(None)));
    assert_eq!(typed(&mut t, "ko "), "không ");
    t.set_shorthand(Some(&ChatShorthand::open(None)));
    assert_eq!(t.take_back_word(), None);
    // What the key gave stays to read.
    assert_eq!(t.take_dropped_word(), "ko");
}

#[test]
fn settings_set_again_leave_dropped_keys_to_take_back() {
    let mut t = telex();
    typed(&mut t, "dduowcjd");
    t.set_drop_kept_tail(true);
    assert_eq!(typed(&mut t, " "), "được ");
    t.set_shorthand(None);
    t.set_macros(Some(&Macros::new([("vn", "Việt Nam")], true)));
    t.set_shorthand(Some(&ChatShorthand::open(None)));
    assert_eq!(t.take_back_word().as_deref(), Some("được "));
}

#[test]
fn the_word_to_take_back_can_be_checked_first() {
    let shorthand = ChatShorthand::open(None);
    let mut t = telex();
    t.set_shorthand(Some(&shorthand));
    assert_eq!(typed(&mut t, "ko "), "không ");
    assert_eq!(t.take_back_shown(), Some("không "));
    // The field no longer ends with it: the caller resets instead, and counts nothing.
    t.reset();
    assert_eq!(t.take_back_shown(), None);
    assert_eq!(take_back_ko(&shorthand), "không ");
    assert_eq!(take_back_ko(&shorthand), "không ");
}

fn ko(shorthand: &ChatShorthand) -> String {
    let mut t = telex();
    t.set_shorthand(Some(shorthand));
    typed(&mut t, "ko ")
}

#[test]
fn chat_counts_nothing_with_learning_off() {
    let shorthand = ChatShorthand::open(None);
    shorthand.set_learning(false);
    take_back_ko(&shorthand);
    take_back_ko(&shorthand);
    assert_eq!(ko(&shorthand), "không ");
}

#[test]
fn forgetting_the_chat_file_empties_it_in_place() {
    let path = std::env::temp_dir().join(format!("ngosen-forget-chat-{}", std::process::id()));
    std::fs::write(&path, "ko\t2\n").unwrap();
    let open = ChatShorthand::open(Some(&path));
    assert_eq!(ko(&open), "ko ");
    #[cfg(unix)]
    let inode = || std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap());
    #[cfg(unix)]
    let before = inode();
    ChatShorthand::forget_file(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    // A packaged Windows app may change a file others see, but not make a new one.
    #[cfg(unix)]
    assert_eq!(inode(), before, "the same file");
    assert_eq!(ko(&open), "không ");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn forgetting_a_chat_file_without_its_directory_fails_and_makes_nothing() {
    let dir = std::env::temp_dir().join(format!("ngosen-forget-chat-none-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // A program waiting for the file there could not be told.
    assert!(ChatShorthand::forget_file(&dir.join("kept")).is_err());
    assert!(!dir.exists());
}

/// A directory of its own, with a directory where the counts file goes: every save fails there,
/// even as root, until the test removes it.
fn failing_chat_file(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("ngosen-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("kept");
    std::fs::create_dir_all(&path).unwrap();
    (dir, path)
}

#[test]
fn a_chat_forget_elsewhere_drops_counts_not_yet_written() {
    let (dir, path) = failing_chat_file("chat-forget-unsaved");
    let open = ChatShorthand::open(Some(&path));
    take_back_ko(&open);
    take_back_ko(&open);
    std::fs::remove_dir(&path).unwrap();
    ChatShorthand::forget_file(&path).unwrap();
    // The next count must not write back what was forgotten.
    open.0.taken_back("dc");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "dc\t1\n");
    assert_eq!(ko(&open), "không ");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chat_forget_elsewhere_shows_at_the_next_word() {
    let (dir, path) = failing_chat_file("chat-forget-next-word");
    let open = ChatShorthand::open(Some(&path));
    take_back_ko(&open);
    take_back_ko(&open);
    assert_eq!(ko(&open), "ko ");
    std::fs::remove_dir(&path).unwrap();
    ChatShorthand::forget_file(&path).unwrap();
    assert_eq!(ko(&open), "không ");
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chat_instance_without_its_file_forgets_with_it() {
    let (dir, path) = failing_chat_file("chat-forget-no-file");
    std::fs::remove_dir(&path).unwrap();
    let open = ChatShorthand::open(Some(&path));
    open.set_creating_file(false);
    take_back_ko(&open);
    take_back_ko(&open);
    assert_eq!(ko(&open), "ko ");
    assert!(!path.exists());
    ChatShorthand::forget_file(&path).unwrap();
    assert_eq!(ko(&open), "không ");
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chat_forget_in_one_program_reaches_another() {
    let (dir, path) = failing_chat_file("chat-forget-other");
    let (one, other) = (
        ChatShorthand::open(Some(&path)),
        ChatShorthand::open(Some(&path)),
    );
    take_back_ko(&one);
    take_back_ko(&one);
    std::fs::remove_dir(&path).unwrap();
    other.forget().unwrap();
    one.0.taken_back("dc");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "dc\t1\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_chat_count_waits_while_the_forgets_file_cannot_be_read() {
    let (dir, path) = failing_chat_file("chat-forgets-unreadable");
    let open = ChatShorthand::open(Some(&path));
    take_back_ko(&open);
    take_back_ko(&open);
    std::fs::remove_dir(&path).unwrap();
    ChatShorthand::forget_file(&path).unwrap();
    let forgets = dir.join("kept.forgets");
    std::fs::remove_file(&forgets).unwrap();
    std::fs::create_dir(&forgets).unwrap();
    // Whether `ko` was forgotten cannot be told, so it is not written.
    open.0.taken_back("dc");
    assert!(!path.exists());
    std::fs::remove_dir(&forgets).unwrap();
    std::fs::write(&forgets, "1\n").unwrap();
    open.0.taken_back("dc");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "dc\t1\n");
    let _ = std::fs::remove_dir_all(&dir);
}
