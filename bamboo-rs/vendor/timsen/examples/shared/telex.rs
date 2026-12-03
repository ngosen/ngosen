//! A typist of Telex: the keys of a word and the engine they go through.

use bamboo_core::{Config, Engine, InputMethod, W2uMode};

/// Each vowel with a shape, its six tones in Telex order, its plain letter and the key of its shape.
const VOWELS: [(&str, char, Option<char>); 12] = [
    ("aàáảãạ", 'a', None),
    ("ăằắẳẵặ", 'a', Some('w')),
    ("âầấẩẫậ", 'a', Some('a')),
    ("eèéẻẽẹ", 'e', None),
    ("êềếểễệ", 'e', Some('e')),
    ("iìíỉĩị", 'i', None),
    ("oòóỏõọ", 'o', None),
    ("ôồốổỗộ", 'o', Some('o')),
    ("ơờớởỡợ", 'o', Some('w')),
    ("uùúủũụ", 'u', None),
    ("ưừứửữự", 'u', Some('w')),
    ("yỳýỷỹỵ", 'y', None),
];
const TONES: [Option<char>; 6] = [None, Some('f'), Some('s'), Some('r'), Some('x'), Some('j')];

/// A letter without its tone, and the Telex keys of its plain letter, its shape and its tone.
pub fn letter(c: char) -> (char, char, Option<char>, Option<char>) {
    if c == 'đ' {
        return (c, 'd', Some('d'), None);
    }
    VOWELS
        .iter()
        .find_map(|&(group, base, shape)| {
            let tone = group.chars().position(|g| g == c)?;
            Some((group.chars().next()?, base, shape, TONES[tone]))
        })
        .unwrap_or((c, c, None, None))
}

/// The Telex keys of a word: shapes right after their letters, the tone last.
pub fn telex_keys(word: &str) -> String {
    let letters: Vec<char> = word.chars().collect();
    let mut keys = String::new();
    let mut i = 0;
    while i < letters.len() {
        let (toneless, base, shape, _) = letter(letters[i]);
        // `uow` gives both marks of `ươ`, as it is usually typed, once a letter follows.
        if toneless == 'ư' && letters.get(i + 1).is_some_and(|&c| letter(c).0 == 'ơ') {
            keys.push_str(if i + 2 == letters.len() {
                "uoww"
            } else {
                "uow"
            });
            i += 2;
            continue;
        }
        keys.push(base);
        keys.extend(shape);
        i += 1;
    }
    keys.extend(letters.iter().find_map(|&c| letter(c).3));
    keys
}

/// Set up as Ngó Sen does, but with the tone placement of the test sets (`hoà`).
pub fn telex_engine() -> Engine {
    let config = Config::builder()
        .free_tone_marking(true)
        .std_tone_style(false)
        .auto_correct(false)
        .w2u_mode(W2uMode::Everywhere)
        .build();
    Engine::with_config(InputMethod::telex(), config)
}
