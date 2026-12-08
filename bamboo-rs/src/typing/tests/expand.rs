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
