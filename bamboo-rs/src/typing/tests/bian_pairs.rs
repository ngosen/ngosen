// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! Vietnamese words typed one after the other whose joined keys are an English word.

use super::bian_as_typed::after;
use super::*;

#[test]
fn the_more_used_of_a_pair_and_an_english_word_wins() {
    let lists = Lists::new(
        include_str!("../../../../data/english-common.txt"),
        include_str!("../../../../data/keep-words.txt"),
    );
    let type_at = |level, keys: &str| {
        let settings = Settings {
            input_method: BIAN.to_string(),
            bian_level: level,
            ..Settings::default()
        };
        after(&mut Typing::new(&settings, &lists), keys)
    };
    for level in [BianLevel::Shortcuts, BianLevel::CombinedKeys] {
        for (keys, want) in [
            ("draws", "để chứ "),
            ("Draws.", "Để chứ."),
            ("nam draws nam ", "nam để chứ nam "),
            ("costs", "có tới "),
            ("banjos", "bạn thấy "),
            ("draw ", "draw "),
            ("cost ", "cost "),
            ("server ", "server "),
            ("virus ", "virus "),
            ("test ", "test "),
            ("Siri ", "Siri "),
            // The word is still there for who asks for it.
            ("^draws nam ", "draws nam "),
        ] {
            assert_eq!(type_at(level, keys), want, "{level:?} {keys:?}");
        }
    }
    assert_eq!(type_at(BianLevel::Full, "verdi "), "vẻ đi ");
}
