// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! The calls the Windows input method makes on the re-exported engine, so a bamboo-core update
//! that changes them fails here rather than there.

use ngosen_bamboo::bamboo_core::{Engine, InputMethod, Mode};

fn type_keys(engine: &mut Engine, keys: &str) {
    for key in keys.chars() {
        engine.process_key(key, Mode::Vietnamese);
    }
}

#[test]
fn telex_keys_compose_a_word() {
    let mut engine = Engine::new(InputMethod::telex());
    type_keys(&mut engine, "Vieejt");
    // Borrowed, as the caller passes it on to functions taking &str.
    let word: &str = engine.output_str();
    assert_eq!(word, "Việt");
    engine.reset();
    assert_eq!(engine.output_str(), "");
}

#[test]
fn a_key_tried_and_undone_leaves_the_engine_as_it_was() {
    let mut engine = Engine::new(InputMethod::telex());
    type_keys(&mut engine, "vie");
    engine.process_key('e', Mode::Vietnamese);
    assert_eq!(engine.output_str(), "viê");
    engine.undo_last_key();
    assert_eq!(engine.output_str(), "vie");
    type_keys(&mut engine, "ejt");
    assert_eq!(engine.output_str(), "việt");
}

#[test]
fn a_word_rebuilt_from_its_text_takes_further_keys() {
    let mut engine = Engine::new(InputMethod::telex());
    engine.rebuild_from_text("Người");
    assert_eq!(engine.output_str(), "Người");
    engine.process_key('z', Mode::Vietnamese);
    assert_eq!(engine.output_str(), "Ngươi");
}
