// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The typing API as a touch keyboard uses it, from outside the crate.

use ngosen_bamboo::typing::{
    BIAN, BianLayout, Guessing, INPUT_METHODS, Key, Lists, Settings, Store, Typing,
};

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

fn bian() -> Typing {
    let settings = Settings {
        input_method: BIAN.to_string(),
        ..Settings::default()
    };
    Typing::new(&settings, &Lists::new("", "ok"))
}

#[test]
fn bian_leaves_the_space_after_a_tone_open() {
    let mut typing = bian();
    assert_eq!(type_text(&mut typing, "vvtj"), "việt");
    typing.end_word();
    assert_eq!(typing.preedit(), " ");
    assert_eq!(type_text(&mut typing, "nam"), "");
    assert_eq!(typing.preedit(), " nam");
    assert_eq!(typing.composed_text(), "nam");
    assert_eq!(type_text(&mut typing, ","), " nam,");
    let peek = typing.peek(Key::Char('k'));
    assert!(peek.took && peek.preedit == "kh");
    assert_eq!(typing.preedit(), "");
}

#[test]
fn bian_gives_english_back_as_a_change() {
    let mut typing = bian();
    assert_eq!(type_text(&mut typing, "test "), "té t");
    let change = typing.take_change();
    assert_eq!(change, Some(("té t".into(), "test".into())));
    assert_eq!(typing.preedit(), " ");
    let kept = typing.kept_english();
    assert_eq!(kept, Some(("test ".into(), "té t ".into())));
}

#[test]
fn bian_opens_the_last_word_again() {
    let mut typing = bian();
    type_text(&mut typing, "vvtj");
    assert!(typing.key(Key::Backspace));
    typing.reopen_committed("việt");
    assert_eq!(typing.preedit(), "việt");
    assert!(typing.key(Key::Backspace));
    assert_eq!(typing.preedit(), "viêt");
}

#[test]
fn bian_settings_and_hints() {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_writes_y: true,
        ..Settings::default()
    };
    let mut typing = Typing::new(&settings, &Lists::new("", ""));
    assert_eq!(type_text(&mut typing, "lis"), "lý");
    typing.reset();
    type_text(&mut typing, "vv");
    let hints = typing.key_hints().expect("BiAn gives hints");
    assert!(hints.next.iter().any(|next| next.key == 't'));
    let telex = Typing::new(&Settings::default(), &Lists::new("", ""));
    assert_eq!(telex.key_hints(), None);
}

#[test]
fn bian_types_with_the_layout_set() {
    let settings = Settings {
        input_method: BIAN.to_string(),
        bian_layout: BianLayout::ShortReach,
        ..Settings::default()
    };
    let mut typing = Typing::new(&settings, &Lists::new("", ""));
    type_text(&mut typing, "kkg");
    assert_eq!(typing.preedit(), "không");
    typing.reset();
    type_text(&mut typing, "lgns");
    typing.end_word();
    assert!(typing.key(Key::Backspace));
    typing.reopen_committed("lớn");
    assert_eq!(typing.preedit(), "lớn");
    assert!(typing.key(Key::Backspace));
    assert_eq!(typing.preedit(), "lơn");
}

#[test]
fn bian_takes_no_swipe_and_offers_no_word() {
    let mut typing = bian();
    typing.set_suggesting(true);
    assert!(!typing.put_swiped("việt", true));
    type_text(&mut typing, "vv");
    assert!(typing.suggestions().is_empty());
    assert_eq!(typing.rank_keys(&[Key::Char('t')], true), [0.0]);
}

#[test]
fn bian_takes_back_nothing_with_backspace_of_its_own() {
    let mut typing = bian();
    typing.type_telex_word();
    type_text(&mut typing, "dduowcjd");
    typing.set_drop_kept_tail(true);
    type_text(&mut typing, " ");
    assert_eq!(typing.take_back_word(), None);
    type_text(&mut typing, "vvtj");
    assert_eq!(typing.take_back_word(), None);
}

#[test]
fn bian_goes_on_after_a_telex_word_is_committed_or_rebuilt() {
    let mut typing = bian();
    typing.type_telex_word();
    type_text(&mut typing, "nam");
    typing.rebuild("na");
    assert_eq!(type_text(&mut typing, "f "), "nà ");
    assert_eq!(type_text(&mut typing, "vvtj"), "việt");

    let mut typing = bian();
    typing.type_telex_word();
    type_text(&mut typing, "nam");
    typing.commit_word();
    assert_eq!(typing.take_commit(), "nam");
    assert_eq!(type_text(&mut typing, "vvtj"), "việt");
}

#[test]
fn bian_composes_with_a_digit_only_inside_a_word() {
    let mut typing = bian();
    assert!(typing.composes_with(Key::Char('v')));
    assert!(!typing.composes_with(Key::Char('5')));
    type_text(&mut typing, "vv");
    assert!(typing.composes_with(Key::Char('5')));
    assert!(!typing.composes_with(Key::Char(',')));
}

#[test]
fn bian_keeps_one_space_when_the_change_is_refused() {
    let mut typing = bian();
    assert_eq!(type_text(&mut typing, "ios "), "nhó ");
    assert!(typing.take_change().is_some());
    typing.edit_dropped();
    typing.end_word();
    assert_eq!(typing.kept_english(), None);
    assert_eq!(typing.preedit(), "");
    // Only `t` came with the Space here, so the Space is still to come.
    let mut typing = bian();
    type_text(&mut typing, "test ");
    assert!(typing.take_change().is_some());
    typing.edit_dropped();
    assert_eq!(typing.preedit(), " ");
}
