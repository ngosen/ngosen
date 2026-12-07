//! Restore with an extras file (capital evidence, sayings, names) against `research.crosscheck`, on
//! the files `research.fixture` writes.

use std::path::Path;

use timsen::{MAX_SAYING_RESTS, Reach, Run, Table, ToneStyle, Typing};

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn table_with_extras() -> Table {
    let mut t = Table::open(fixture("tiny.timsen")).unwrap();
    let extras = std::fs::read(fixture("tiny.extras")).unwrap();
    t.load_extras(extras.as_slice()).unwrap();
    t
}

/// Each run of `tiny.extras.runs`: whether it starts a sentence, and its words as typed.
fn runs() -> Vec<(bool, Vec<String>)> {
    std::fs::read_to_string(fixture("tiny.extras.runs"))
        .unwrap()
        .lines()
        .map(|line| {
            let (start, run) = line.split_once('\t').unwrap();
            (start == "S", run.split(' ').map(str::to_string).collect())
        })
        .collect()
}

fn words(run: &str) -> Vec<String> {
    run.split(' ').map(str::to_string).collect()
}

fn typing<'t>(t: &'t Table, starts: bool, words: &[String]) -> Typing<'t> {
    let mut typing = Typing::new(t);
    if !starts {
        typing = typing.mid_sentence();
    }
    for w in words {
        typing.push(w);
    }
    typing
}

#[test]
fn restores_with_extras_exactly_like_the_python_model() {
    let t = table_with_extras();
    let expected = std::fs::read_to_string(fixture("tiny.extras.expected")).unwrap();
    let runs = runs();
    assert_eq!(runs.len(), expected.lines().count());
    for ((starts, words), want) in runs.iter().zip(expected.lines()) {
        let got = typing(&t, *starts, words).finish(ToneStyle::New);
        assert_eq!(got.join(" ").to_lowercase(), want, "run: {words:?}");
    }
}

#[test]
fn every_part_of_the_extras_changes_some_run() {
    let plain = Table::open(fixture("tiny.timsen")).unwrap();
    let with = table_with_extras();
    let changed: Vec<String> = runs()
        .iter()
        .filter(|(starts, words)| {
            typing(&plain, *starts, words).finish(ToneStyle::New)
                != typing(&with, *starts, words).finish(ToneStyle::New)
        })
        .map(|(_, words)| words.join(" "))
        .collect();
    // The saying, the name typed with capitals, and the capital alone.
    for run in [
        "nguoi ta co go cua",
        "toi thich Go Phim rat nhanh",
        "toi o Go",
    ] {
        assert!(
            changed.iter().any(|c| c == run),
            "{run} unchanged: {changed:?}"
        );
    }
}

#[test]
fn restored_words_keep_their_case_and_tone_style() {
    let t = table_with_extras();
    assert_eq!(
        typing(&t, true, &words("toi thich Go Phim")).finish(ToneStyle::Old),
        ["tôi", "thích", "Gỗ", "Phím"]
    );
}

#[test]
fn a_word_typed_with_marks_is_not_respelled() {
    let t = table_with_extras();
    assert_eq!(
        typing(&t, true, &words("ta co gõ cua")).finish(ToneStyle::New),
        ["ta", "có", "gõ", "cửa"]
    );
}

#[test]
fn a_shared_table_takes_new_extras_for_the_typing_that_follows() {
    let t = std::sync::Arc::new(Table::open(fixture("tiny.timsen")).unwrap());
    let restore = |t: &Table| typing(t, true, &words("nguoi ta co go cua")).finish(ToneStyle::New);
    let plain = restore(&t);
    let before = typing(&t, true, &words("nguoi ta co go cua"));
    let extras = std::fs::read(fixture("tiny.extras")).unwrap();
    t.set_extras(extras.as_slice()).unwrap();
    assert_ne!(plain[3], "gỗ");
    assert_eq!(restore(&t)[3], "gỗ");
    // A run begun before keeps the extras it began with.
    assert_eq!(before.finish(ToneStyle::New), plain);
    assert!(t.set_extras("timsen-extras 1\n".as_bytes()).is_err());
    assert_eq!(
        restore(&t)[3],
        "gỗ",
        "a bad file leaves the extras as they were"
    );
}

#[test]
fn a_run_being_typed_shows_the_saying() {
    let t = table_with_extras();
    let mut run = Run::new(Typing::new(&t), 0.0);
    for w in ["nguoi", "ta", "co", "go", "cua"] {
        run.push(w);
    }
    let change = run.change(true, Reach::Run, ToneStyle::New).unwrap();
    assert!(run.apply(&change));
    assert_eq!(run.shown(), ["người", "ta", "có", "gỗ", "cửa"]);
}

#[test]
fn a_heading_in_capitals_is_not_read_as_a_name() {
    let mut t = Table::open(fixture("tiny.timsen")).unwrap();
    let names = "timsen-extras 1\ncapitals 0 0\nsayings 4 0\nnames 1\ná bán\n";
    t.load_extras(names.as_bytes()).unwrap();
    let plain = Table::open(fixture("tiny.timsen")).unwrap();
    // `A` alone after a word in capitals is part of the heading, not a capital mid-sentence.
    let restore = |t: &Table, run: &str| typing(t, false, &words(run)).finish(ToneStyle::New);
    assert_eq!(restore(&t, "toi GO A BAN"), restore(&plain, "toi GO A BAN"));
    assert_eq!(restore(&t, "toi go A Ban")[2..], ["Á", "Bán"]);
}

#[test]
fn listed_tells_which_syllables_the_lists_respell() {
    let t = table_with_extras();
    let listed = |starts, run: &str| typing(&t, starts, &words(run)).listed(true);
    // A name at a sentence start counts: its other words carry the capitals.
    assert_eq!(listed(true, "Ha Noi rat dep"), [true, true, false, false]);
    assert_eq!(
        listed(false, "toi thich Go Phim"),
        [false, false, true, true]
    );
    assert_eq!(listed(false, "toi thich go phim"), [false; 4]);
    assert_eq!(
        listed(true, "nguoi ta co go cua"),
        [false, true, true, true, true]
    );
    assert_eq!(listed(true, "toi thich"), [false; 2]);
}

#[test]
fn a_run_lists_only_the_syllables_it_shows() {
    let t = table_with_extras();
    let mut run = Run::new(Typing::new(&t), 0.0);
    for w in ["Ha", "Noi", "va"] {
        run.push(w);
    }
    assert_eq!(run.listed(false), [true, true, false]);
    let mut next = run.next(Typing::new(&t));
    next.push("Go");
    next.push("Phim");
    assert_eq!(next.listed(false), [true, true]);
}

#[test]
fn listed_leaves_out_what_the_lists_do_not_spell() {
    let t = table_with_extras();
    // Typed with marks: the marks stay, whatever the list says.
    let typed = typing(&t, false, &words("toi Gõ Phim"));
    assert_eq!(typed.finish(ToneStyle::New)[1], "Gõ");
    assert_eq!(typed.listed(true), [false, false, true]);
    // A syllable with two readings shows one of them, not the list's.
    let mut run = Run::new(Typing::new(&t).mid_sentence(), 0.0).keeping_shown(true);
    run.push("toi");
    run.push_either("Gõ", "Gox");
    run.push("Phim");
    assert_eq!(run.listed(true), [false, false, true]);
}

#[test]
fn listed_name_gives_the_marks_of_the_name_with_those_letters() {
    let t = table_with_extras();
    let name = |words: &[&str], style| t.listed_name(words, style);
    assert_eq!(name(&["Ha", "Noi"], ToneStyle::New), Some(words("hà nội")));
    assert_eq!(name(&["hả", "nói"], ToneStyle::New), Some(words("hà nội")));
    assert_eq!(name(&["ha"], ToneStyle::New), None);
    assert_eq!(name(&["toi", "go"], ToneStyle::New), None);
    let plain = Table::open(fixture("tiny.timsen")).unwrap();
    assert_eq!(plain.listed_name(&["ha", "noi"], ToneStyle::New), None);
}

#[test]
fn saying_rest_gives_the_words_left_of_the_one_saying_the_last_words_begin() {
    let t = table_with_extras();
    let rest = |words: &[&str]| t.saying_rest(words, ToneStyle::New);
    assert_eq!(rest(&["ta", "có", "gỗ"]), Some(words("cửa")));
    assert_eq!(rest(&["người", "Ta", "Có", "Gỗ"]), Some(words("cửa")));
    // Nothing left, too few words, or other marks than the saying's.
    assert_eq!(rest(&["có", "gỗ", "cửa"]), None);
    assert_eq!(rest(&["có", "gỗ"]), None);
    assert_eq!(rest(&["ta", "co", "go"]), None);
    // Two sayings that go on differently from the same words.
    let mut two = Table::open(fixture("tiny.timsen")).unwrap();
    let text = std::fs::read_to_string(fixture("tiny.extras")).unwrap();
    let text = text.replace(
        "sayings 3 1\nta có gỗ cửa\n",
        "sayings 3 2\nta có gỗ cửa\nta có gỗ phím\n",
    );
    two.load_extras(text.as_bytes()).unwrap();
    assert_eq!(two.saying_rest(&["ta", "có", "gỗ"], ToneStyle::New), None);
    // The same saying listed twice goes on the same way.
    let mut again = Table::open(fixture("tiny.timsen")).unwrap();
    let text = std::fs::read_to_string(fixture("tiny.extras")).unwrap();
    let text = text.replace(
        "sayings 3 1\nta có gỗ cửa\n",
        "sayings 3 2\nta có gỗ cửa\nta có gỗ cửa\n",
    );
    again.load_extras(text.as_bytes()).unwrap();
    assert_eq!(
        again.saying_rest(&["ta", "có", "gỗ"], ToneStyle::New),
        Some(words("cửa"))
    );
    let plain = Table::open(fixture("tiny.timsen")).unwrap();
    assert_eq!(plain.saying_rest(&["ta", "có", "gỗ"], ToneStyle::New), None);
}

fn with_sayings(lines: &[&str]) -> Table {
    let mut t = Table::open(fixture("tiny.timsen")).unwrap();
    let text = std::fs::read_to_string(fixture("tiny.extras")).unwrap();
    let listed = format!("sayings 3 {}\n{}\n", lines.len(), lines.join("\n"));
    t.load_extras(
        text.replace("sayings 3 1\nta có gỗ cửa\n", &listed)
            .as_bytes(),
    )
    .unwrap();
    t
}

#[test]
fn saying_rests_gives_every_way_a_saying_goes_on_up_to_a_few() {
    let rests = |t: &Table| t.saying_rests(&["ta", "có", "gỗ"], ToneStyle::New);
    let two = with_sayings(&["ta có gỗ cửa", "ta có gỗ phím đàn"]);
    assert_eq!(rests(&two), [words("cửa"), words("phím đàn")]);
    // A line ending where another goes on leaves the one way.
    let ends = with_sayings(&["người ta có gỗ", "ta có gỗ cửa"]);
    assert_eq!(rests(&ends), [words("cửa")]);
    assert_eq!(
        ends.saying_rest(&["ta", "có", "gỗ"], ToneStyle::New),
        Some(words("cửa"))
    );
    let three = with_sayings(&[
        "ta có gỗ cửa",
        "ta có gỗ phím",
        "ta có gỗ cửa",
        "ta có gỗ lim",
    ]);
    assert_eq!(rests(&three).len(), 3);
    // Words that go on many ways are common to many lines, not a saying's start.
    let many = with_sayings(&[
        "ta có gỗ cửa",
        "ta có gỗ phím",
        "ta có gỗ lim",
        "ta có gỗ mun",
    ]);
    assert!(rests(&many).is_empty());
    const { assert!(MAX_SAYING_RESTS == 3) };
}

#[test]
fn a_broken_extras_file_is_an_error_and_changes_nothing() {
    let mut t = Table::open(fixture("tiny.timsen")).unwrap();
    let good = std::fs::read_to_string(fixture("tiny.extras")).unwrap();
    let broken = [
        String::new(),
        "not extras\n".to_string(),
        // Without its last name.
        format!("{}\n", good.trim_end().rsplit_once('\n').unwrap().0),
        good.replace("-0.01", "nan"),
        good.replace("-0.01", "0.5"),
        good.replace("capitals 3", "capitals 99999999999"),
        good.replace("sayings 3", "sayings 0"),
        format!("{good}one more\n"),
    ];
    for text in &broken {
        assert!(t.load_extras(text.as_bytes()).is_err(), "{text:?}");
    }
    assert_eq!(
        typing(&t, false, &words("toi o Go")).finish(ToneStyle::New),
        ["tôi", "ở", "Gỗ"]
    );
}
