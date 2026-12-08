// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The typing API as a touch keyboard uses it, from outside the crate.

use ngosen_bamboo::typing::{INPUT_METHODS, Key, Lists, Settings, Typing};

fn type_text(typing: &mut Typing, text: &str) -> String {
    let mut committed = String::new();
    for c in text.chars() {
        typing.key(Key::Char(c));
        committed += &typing.take_commit();
    }
    committed
}

#[test]
fn a_keyboard_types_a_sentence() {
    let lists = Lists::new("", "");
    let mut typing = Typing::new(&Settings::default(), &lists);
    assert_eq!(type_text(&mut typing, "Tieengs Vieejt"), "Tiếng ");
    assert_eq!(typing.preedit(), "Việt");
    assert!(!typing.key(Key::Enter));
    assert_eq!(typing.take_commit(), "Việt");
}

#[test]
fn settings_are_plain_values() {
    let settings = Settings {
        input_method: "VNI".to_string(),
        old_tone_place: false,
        ..Settings::default()
    };
    let mut typing = Typing::new(&settings, &Lists::new("", ""));
    assert_eq!(type_text(&mut typing, "hoa2 "), "hòa ");
}

#[test]
fn a_keyboard_lists_input_methods_and_their_keys() {
    let lists = Lists::new("", "");
    let typing = |name: &str| {
        let settings = Settings {
            input_method: name.to_string(),
            ..Settings::default()
        };
        Typing::new(&settings, &lists)
    };
    let digit_composes = |name: &str| typing(name).composes_with(Key::Char('6'));
    assert!(INPUT_METHODS.contains(&"Telex") && INPUT_METHODS.contains(&"VNI"));
    assert!(!digit_composes("Telex"));
    assert!(digit_composes("VNI"));
}

#[test]
fn a_key_is_asked_about_before_it_is_typed() {
    let lists = Lists::new("", "");
    let mut typing = Typing::new(&Settings::default(), &lists);
    type_text(&mut typing, "vieej");
    let peek = typing.peek(Key::Char('t'));
    assert_eq!(peek, typing.peek(Key::Char('t')));
    assert_eq!(typing.preedit(), "việ");
    assert!(typing.key(Key::Char('t')));
    assert_eq!((peek.took, peek.preedit.as_str()), (true, typing.preedit()));
    assert_eq!(typing.peek(Key::Char(' ')).commit, "việt ");
}

#[test]
fn engines_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Typing>();
    is_send::<Lists>();
    let lists = Lists::new("", "");
    let mut typing = Typing::new(&Settings::default(), &lists);
    let typed = std::thread::spawn(move || type_text(&mut typing, "chaof "));
    assert_eq!(typed.join().unwrap(), "chào ");
}
