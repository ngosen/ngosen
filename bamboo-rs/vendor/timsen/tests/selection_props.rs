//! Invariants of `Table::restore_selection` that must hold for any input, on the fixture table.

use proptest::prelude::*;
use timsen::{Table, ToneStyle};

fn table() -> Table {
    Table::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tiny.timsen"
    ))
    .unwrap()
}

/// Each base letter followed by its marked forms: hat or breve or horn, then the five tones.
const MARKED: [&str; 7] = [
    "aàáảãạăằắẳẵặâầấẩẫậ",
    "eèéẻẽẹêềếểễệ",
    "iìíỉĩị",
    "oòóỏõọôồốổỗộơờớởỡợ",
    "uùúủũụưừứửữự",
    "yỳýỷỹỵ",
    "dđ",
];

/// A lowercase letter as (letter without its tone, the letter without any mark, tone).
fn letter(c: char) -> (char, char, usize) {
    for group in MARKED {
        if let Some(pos) = group.chars().position(|x| x == c) {
            let chars: Vec<char> = group.chars().collect();
            if group == "dđ" {
                return (c, 'd', 0);
            }
            return (chars[pos - pos % 6], chars[0], pos % 6);
        }
    }
    (c, c, 0)
}

/// Whether `word` is `typed` with marks added and none changed or dropped.
fn only_adds(typed: &str, word: &str) -> bool {
    let (typed, word) = (typed.to_lowercase(), word.to_lowercase());
    let (a, b): (Vec<_>, Vec<_>) = (
        typed.chars().map(letter).collect(),
        word.chars().map(letter).collect(),
    );
    let tone = |w: &[(char, char, usize)]| w.iter().map(|l| l.2).find(|&t| t != 0).unwrap_or(0);
    a.len() == b.len()
        && (tone(&a) == 0 || tone(&a) == tone(&b))
        && a.iter().zip(&b).all(|(x, y)| x.0 == y.0 || x.0 == y.1)
}

/// A word as (tone, letters without it), so `hòa` and `hoà` are the same spelling.
fn shape(word: &str) -> (usize, String) {
    let letters: Vec<_> = word.to_lowercase().chars().map(letter).collect();
    let tone = letters.iter().map(|l| l.2).find(|&t| t != 0).unwrap_or(0);
    (tone, letters.iter().map(|l| l.0).collect())
}

fn word() -> impl Strategy<Value = String> {
    let known = prop::sample::select(vec![
        "toi", "da", "go", "phim", "Go", "Ban", "QUY", "hoa", "thuy", "co", "ta", "cua", "Ha",
        "Noi", "gỗ", "Gõ", "hòa", "THUỶ", "cửa", "đi", "đa", "tối", "gỏ", "dã",
    ]);
    let odd = prop::sample::select(vec!["", "a1", "đ.", "gơ", "gố", "hòá", "ươ"]);
    prop_oneof![
        known.prop_map(str::to_string),
        "[a-zA-Zđ]{1,6}",
        odd.prop_map(str::to_string),
    ]
}

proptest! {
    #[test]
    fn picks_keep_what_was_typed(words in prop::collection::vec(word(), 1..8)) {
        let t = table();
        let run: Vec<&str> = words.iter().map(String::as_str).collect();
        for style in [ToneStyle::New, ToneStyle::Old] {
            let picks = t.restore_selection(&run, style);
            prop_assert_eq!(picks.len(), run.len());
            for (p, typed) in picks.iter().zip(&run) {
                prop_assert!((1..=3).contains(&p.choices.len()), "{:?}", p);
                let offered = p.choices.iter().any(|c| shape(c) == shape(typed));
                prop_assert!(offered, "{typed}: {:?}", p);
                prop_assert!(p.shown == *typed || only_adds(typed, &p.shown), "{typed}: {:?}", p);
                let keeps = |c: &String| shape(c).1.chars().count() == shape(typed).1.chars().count()
                    && only_adds(&shape(typed).1, &shape(c).1);
                prop_assert!(p.choices.iter().all(keeps), "{typed}: {:?}", p);
                prop_assert_eq!(shape(&p.choices[0]), shape(&p.best));
                prop_assert!(!p.sure || p.shown == p.best, "{:?}", p);
                prop_assert!((0.0..=1.0 + 1e-12).contains(&p.confidence), "{:?}", p);
            }
        }
    }

    #[test]
    fn capitals_change_only_the_case(words in prop::collection::vec(word(), 1..8)) {
        let t = table();
        let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
        let run: Vec<&str> = words.iter().map(String::as_str).collect();
        let low: Vec<&str> = lower.iter().map(String::as_str).collect();
        let cased = t.restore_selection(&run, ToneStyle::New);
        for (c, l) in cased.iter().zip(t.restore_selection(&low, ToneStyle::New)) {
            prop_assert_eq!(c.shown.to_lowercase(), l.shown);
            prop_assert_eq!(c.best.to_lowercase(), l.best);
            prop_assert_eq!(c.sure, l.sure);
            let choices: Vec<String> = c.choices.iter().map(|w| w.to_lowercase()).collect();
            prop_assert_eq!(choices, l.choices);
        }
    }
}
