// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The typing API as a touch keyboard uses it, from outside the crate.

use ngosen_bamboo::typing::{Guessing, INPUT_METHODS, Key, Lists, Settings, Store, Typing};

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
        modern_tone_place: false,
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
    fn is_shared<T: Send + Sync + Clone>() {}
    is_shared::<Store>();
    let lists = Lists::new("", "");
    let mut typing = Typing::new(&Settings::default(), &lists);
    let typed = std::thread::spawn(move || type_text(&mut typing, "chaof "));
    assert_eq!(typed.join().unwrap(), "chào ");
}

#[test]
fn a_keyboard_guesses_marks_with_a_store() {
    let dir = std::env::temp_dir().join(format!("ngosen-typing-store-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let table = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../data/diacritics.timsen"
    ));
    let store = Store::open(table.unwrap(), &[], dir.join("learned")).unwrap();
    let mut typing = Typing::new(&Settings::default(), &Lists::new("", ""));
    typing.set_guessing(Guessing {
        adds_marks: true,
        ..Guessing::default()
    });
    typing.set_store(Some(&store));
    let mut field = type_text(&mut typing, "toi di hoc");
    assert!(typing.key(Key::Char(' ')));
    field += &typing.take_commit();
    let (old, new) = typing.take_change().unwrap();
    assert_eq!(field, "toi di hoc ");
    assert_eq!((old.as_str(), new.as_str()), ("di hoc ", "đi học "));
    // The box offers words for the next one typed, and Backspace takes a pick back.
    typing.set_suggesting(true);
    assert_eq!(type_text(&mut typing, "tieng vie"), "tieng ");
    let change = typing.take_change();
    assert_eq!(change, Some(("tieng ".to_string(), "tiếng ".to_string())));
    let offered = typing.suggestions();
    let i = offered.iter().position(|w| w == "việt").unwrap();
    assert!(typing.pick(i));
    assert_eq!(typing.take_commit(), "việt ");
    assert_eq!(typing.take_back_pick().as_deref(), Some("việt "));
    assert_eq!(typing.preedit(), "vie");
    std::fs::remove_dir_all(&dir).unwrap();
}
