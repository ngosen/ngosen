//! Word completion on the fixture table.

use proptest::prelude::*;
use timsen::{Completer, Table, ToneStyle};

fn table() -> Table {
    Table::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tiny.timsen"
    ))
    .unwrap()
}

#[test]
fn offers_the_likeliest_longer_word_after_the_context() {
    let t = table();
    let c = Completer::new(&t);
    assert_eq!(
        c.complete(&t, &["bàn"], "p", "p", 3, ToneStyle::New)[0],
        "phím"
    );
    assert_eq!(
        c.complete(&t, &["bạn", "thích"], "g", "g", 1, ToneStyle::New),
        ["gõ"]
    );
    assert_eq!(
        c.complete(&t, &["chúc", "anh"], "kho", "kho", 3, ToneStyle::New)[0],
        "khoẻ"
    );
    // Only words longer than what was typed are offered.
    assert!(
        !c.complete(&t, &["bàn"], "phim", "phim", 3, ToneStyle::New)
            .contains(&"phím".to_string())
    );
}

#[test]
fn a_typed_mark_filters_the_whole_word() {
    let t = table();
    let c = Completer::new(&t);
    assert!(
        c.complete(&t, &["chúc", "anh"], "khò", "khof", 3, ToneStyle::New)
            .is_empty()
    );
    assert_eq!(
        c.complete(&t, &["chúc", "anh"], "khỏ", "khor", 3, ToneStyle::New)[0],
        "khoẻ"
    );
    assert_eq!(c.complete(&t, &[], "đ", "dd", 3, ToneStyle::New), ["đình"]);
}

#[test]
fn words_follow_the_chosen_tone_placement() {
    let t = table();
    let c = Completer::new(&t);
    let after = ["chúc", "anh"];
    assert_eq!(
        c.complete(&t, &after, "kho", "kho", 1, ToneStyle::New),
        ["khoẻ"]
    );
    assert_eq!(
        c.complete(&t, &after, "kho", "kho", 1, ToneStyle::Old),
        ["khỏe"]
    );
    // A tone typed in the old place still matches the word.
    assert_eq!(
        c.complete(&t, &after, "khỏ", "khor", 1, ToneStyle::Old),
        ["khỏe"]
    );
    assert_eq!(
        c.complete(&t, &["Chúc"], "A", "A", 1, ToneStyle::Old),
        ["Anh"]
    );
}

#[test]
fn words_take_the_case_of_the_typed_letters() {
    let t = table();
    let c = Completer::new(&t);
    assert_eq!(
        c.complete(&t, &["Bàn"], "Ph", "Ph", 1, ToneStyle::New),
        ["Phím"]
    );
    assert_eq!(
        c.complete(&t, &["BÀN"], "PH", "PH", 1, ToneStyle::New),
        ["PHÍM"]
    );
}

#[test]
fn rare_words_that_are_not_syllables_are_not_offered() {
    let t = table();
    let c = Completer::new(&t);
    // "file" and "code" are in the table, but seen far less than MIN_FOREIGN_COUNT times.
    assert!(
        c.complete(&t, &["mở"], "fi", "fi", 3, ToneStyle::New)
            .is_empty()
    );
    assert!(
        c.complete(&t, &["file"], "co", "co", 3, ToneStyle::New)
            .iter()
            .all(|w| w != "code")
    );
}

proptest! {
    #[test]
    fn offers_at_most_n_words_that_grow_from_the_typed_text(
        context in prop::collection::vec("[a-zà-ỹđ]{0,6}", 0..4),
        typed in "[a-zA-Zà-ỹđĐ]{0,4}",
        keys in "[a-zA-Z]{0,5}",
        n in 0usize..5,
    ) {
        let t = table();
        let c = Completer::new(&t);
        let context: Vec<&str> = context.iter().map(String::as_str).collect();
        let got = c.complete(&t, &context, &typed, &keys, n, ToneStyle::New);
        prop_assert!(got.len() <= n);
        for w in &got {
            let long = w.chars().count() > typed.chars().count() || w.len() > keys.len();
            prop_assert!(long, "{w} after {typed}/{keys}");
        }
    }
}
