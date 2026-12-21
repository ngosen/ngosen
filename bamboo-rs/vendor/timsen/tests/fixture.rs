//! Compares the crate with `research.model` on the table in `fixtures/`, built by `research.fixture`.

use std::path::Path;
use std::sync::Arc;

use timsen::{Completer, Dictionary, Fix, Nearby, Personal, Table, ToneStyle, Typing};

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn table() -> Table {
    Table::open(fixture("tiny.timsen")).unwrap()
}

#[test]
fn restores_exactly_like_the_python_model() {
    let t = table();
    let runs = std::fs::read_to_string(fixture("tiny.runs")).unwrap();
    let expected = std::fs::read_to_string(fixture("tiny.expected")).unwrap();
    assert_eq!(runs.lines().count(), expected.lines().count());
    for (run, want) in runs.lines().zip(expected.lines()) {
        let words: Vec<&str> = run.split(' ').collect();
        assert_eq!(
            t.restore(&words, ToneStyle::New).join(" "),
            want,
            "run: {run}"
        );
    }
}

#[test]
fn counts_words_case_and_tone_place_aside() {
    let t = table();
    // `research.fixture` repeats its corpus six times.
    for (word, count) in [
        ("tôi", 12.0),
        ("Tôi", 12.0),
        ("gõ", 30.0),
        ("gỗ", 18.0),
        ("hoà", 6.0),
        ("hòa", 6.0),
        ("toi", 0.0),
        ("xyz", 0.0),
        ("</s>", 0.0),
    ] {
        assert_eq!(t.count(word), count, "{word}");
    }
}

#[test]
fn restores_through_a_long_trigram_group_like_the_python_model() {
    let t = Table::open(fixture("long.timsen")).unwrap();
    let runs = std::fs::read_to_string(fixture("long.runs")).unwrap();
    let expected = std::fs::read_to_string(fixture("long.expected")).unwrap();
    assert_eq!(runs.lines().count(), expected.lines().count());
    for (run, want) in runs.lines().zip(expected.lines()) {
        let words: Vec<&str> = run.split(' ').collect();
        assert_eq!(
            t.restore(&words, ToneStyle::New).join(" "),
            want,
            "run: {run}"
        );
    }
    // Only the trigram after "ta có" picks the rarer tone.
    assert_eq!(
        t.restore(&["ta", "co", "ba"], ToneStyle::New),
        ["ta", "có", "bá"]
    );
    assert_eq!(t.restore(&["anh", "thay", "ba"], ToneStyle::New)[2], "bà");
}

fn shared(name: &str) -> Table {
    Table::from_shared(Arc::new(std::fs::read(fixture(name)).unwrap())).unwrap()
}

#[test]
fn a_table_on_shared_bytes_restores_like_the_python_model() {
    for name in ["tiny", "long"] {
        let t = shared(&format!("{name}.timsen"));
        let runs = std::fs::read_to_string(fixture(&format!("{name}.runs"))).unwrap();
        let expected = std::fs::read_to_string(fixture(&format!("{name}.expected"))).unwrap();
        assert_eq!(runs.lines().count(), expected.lines().count());
        for (run, want) in runs.lines().zip(expected.lines()) {
            let words: Vec<&str> = run.split(' ').collect();
            assert_eq!(
                t.restore(&words, ToneStyle::New).join(" "),
                want,
                "{name}: {run}"
            );
        }
    }
}

#[test]
fn a_table_on_shared_bytes_offers_what_one_of_its_own_offers() {
    let (own, shared) = (table(), shared("tiny.timsen"));
    let (own_c, shared_c) = (Completer::new(&own), Completer::new(&shared));
    for run in std::fs::read_to_string(fixture("tiny.runs"))
        .unwrap()
        .lines()
    {
        let words: Vec<&str> = run.split(' ').collect();
        let (mut a, mut b) = (Typing::new(&own), Typing::new(&shared));
        for (i, w) in words.iter().enumerate() {
            a.push(w);
            b.push(w);
            assert_eq!(
                a.choices(3, false, ToneStyle::New),
                b.choices(3, false, ToneStyle::New)
            );
            let typed = &w[..1];
            assert_eq!(
                own_c.complete(&own, &words[..i], typed, typed, 5, ToneStyle::New),
                shared_c.complete(&shared, &words[..i], typed, typed, 5, ToneStyle::New),
                "{run}"
            );
        }
    }
}

#[test]
fn keeps_capitalization_and_unknown_words() {
    let got = table().restore(&["Toi", "go", "PHIM", "Commit"], ToneStyle::New);
    assert_eq!(got, ["Tôi", "gõ", "PHÍM", "Commit"]);
}

#[test]
fn old_tone_placement_on_request() {
    let t = table();
    assert_eq!(t.restore(&["hoa", "binh"], ToneStyle::New), ["hoà", "bình"]);
    assert_eq!(t.restore(&["hoa", "binh"], ToneStyle::Old), ["hòa", "bình"]);
    assert_eq!(t.restore(&["Thuy", "loi"], ToneStyle::Old), ["Thủy", "lợi"]);
}

#[test]
fn empty_run_restores_to_nothing() {
    assert!(table().restore(&[], ToneStyle::New).is_empty());
}

#[test]
fn rejects_files_that_are_not_tables() {
    assert!(Table::from_bytes(b"not a table".to_vec()).is_err());
    let mut bytes = std::fs::read(fixture("tiny.timsen")).unwrap();
    bytes.truncate(bytes.len() - 100);
    assert!(Table::from_bytes(bytes.clone()).is_err());
    assert!(Table::from_shared(Arc::new(bytes)).is_err());
}

/// A table file of its own, removed when dropped.
struct TempTable(std::path::PathBuf);

impl TempTable {
    fn new(name: &str, bytes: &[u8]) -> TempTable {
        let path = std::env::temp_dir().join(format!("timsen-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        TempTable(path)
    }
}

impl Drop for TempTable {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn an_open_table_ignores_its_file_being_rewritten_in_place() {
    use std::io::Write;
    let bytes = std::fs::read(fixture("tiny.timsen")).unwrap();
    let file = TempTable::new("rewritten", &bytes);
    let t = Table::open(&file.0).unwrap();
    let before = t.restore(&["toi", "go", "phim"], ToneStyle::New);
    // An update that writes over the file instead of replacing it, as `cp` onto an existing file does.
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(&file.0)
        .unwrap();
    f.write_all(&vec![0xff; bytes.len()]).unwrap();
    f.sync_all().unwrap();
    assert_eq!(t.restore(&["toi", "go", "phim"], ToneStyle::New), before);
}

#[test]
fn opening_a_broken_file_is_an_error() {
    let mut bytes = std::fs::read(fixture("tiny.timsen")).unwrap();
    bytes.truncate(bytes.len() - 100);
    let file = TempTable::new("truncated", &bytes);
    assert!(Table::open(&file.0).is_err());
    assert!(Table::open(std::env::temp_dir().join("timsen-no-such-table")).is_err());
}

#[test]
fn restores_with_learned_counts_exactly_like_the_python_model() {
    let t = table();
    let mut personal = Personal::new(&t);
    for run in std::fs::read_to_string(fixture("tiny.learned"))
        .unwrap()
        .lines()
    {
        let words: Vec<Option<&str>> = run.split(' ').map(Some).collect();
        personal.learn(&words);
    }
    let runs = std::fs::read_to_string(fixture("tiny.runs")).unwrap();
    let expected = std::fs::read_to_string(fixture("tiny.personal.expected")).unwrap();
    let before = std::fs::read_to_string(fixture("tiny.expected")).unwrap();
    assert_ne!(expected, before, "the learned text should change some runs");
    assert_eq!(runs.lines().count(), expected.lines().count());
    for (run, want) in runs.lines().zip(expected.lines()) {
        let words: Vec<&str> = run.split(' ').collect();
        let got = personal.restore(&words, ToneStyle::New).join(" ");
        assert_eq!(got, want, "run: {run}");
    }
}

#[test]
fn a_run_on_the_dictionary_restores_like_the_python_model_learned_up_to_its_start() {
    let mut d = Dictionary::new(Arc::new(table()));
    let runs = std::fs::read_to_string(fixture("tiny.runs")).unwrap();
    let start =
        |d: &Dictionary| -> Vec<Typing<'static>> { runs.lines().map(|_| d.typing()).collect() };
    let before = start(&d);
    for run in std::fs::read_to_string(fixture("tiny.learned"))
        .unwrap()
        .lines()
    {
        let words: Vec<Option<&str>> = run.split(' ').map(Some).collect();
        d.learn(&words);
    }
    let after = start(&d);
    for (typings, file) in [(before, "tiny.expected"), (after, "tiny.personal.expected")] {
        let expected = std::fs::read_to_string(fixture(file)).unwrap();
        for ((mut typing, run), want) in typings.into_iter().zip(runs.lines()).zip(expected.lines())
        {
            for syllable in run.split(' ') {
                typing.push(syllable);
            }
            assert_eq!(
                typing.finish(ToneStyle::New).join(" "),
                want,
                "{file}, run: {run}"
            );
        }
    }
}

#[test]
fn fixes_unknown_syllables_exactly_like_research_typo() {
    let t = table();
    let fixes = std::fs::read_to_string(fixture("tiny.fixes")).unwrap();
    assert!(
        fixes.lines().count() >= 20,
        "the fixture lists both ways for each syllable"
    );
    for line in fixes.lines() {
        let [run, i, mode, want, margin] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("bad line: {line}");
        };
        let (i, ended): (usize, bool) = (i.parse().unwrap(), mode == "ended");
        let words: Vec<&str> = run.split(' ').collect();
        // While typing, a syllable is decided when its word ends: nothing after it is known yet.
        let upto = if ended { words.len() } else { i + 1 };
        let mut typing = Typing::new(&t);
        for w in &words[..upto] {
            typing.push(w);
        }
        match (want, typing.fix(i, ended)) {
            ("-", None) => {}
            (want, Some(fix)) => {
                assert_eq!(fix.word, want, "{line}");
                let margin: f64 = margin.parse().unwrap();
                assert!(
                    (fix.margin - margin).abs() < 1e-9,
                    "{line}: margin {}",
                    fix.margin
                );
            }
            (want, None) => panic!("{line}: no fix, want {want}"),
        }
    }
}

#[test]
fn a_known_or_marked_syllable_is_never_a_fix_target() {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phmi"] {
        typing.push(w);
    }
    assert_eq!(typing.fix(0, true), None, "known");
    assert_eq!(typing.fix(1, true), None, "typed with marks");
    assert_eq!(typing.fix(3, true), None, "past the run");
    assert_eq!(typing.fix(2, true).unwrap().word, "phim");
}

/// Checks each line of a fixture of `research.telex_typo --write-fixes`: BEFORE, SHOWN, NEARBY, FIX
/// and MARGIN, with the word after SHOWN before FIX when `after` is set.
fn check_nearby(name: &str, least: usize, after: bool) {
    let t = table();
    let fixes = std::fs::read_to_string(fixture(name)).unwrap();
    assert!(fixes.lines().count() >= least);
    for line in fixes.lines() {
        let mut cols: Vec<&str> = line.split('\t').collect();
        let then = after.then(|| cols.remove(3));
        let [before, shown, nearby, want, margin] = cols[..] else {
            panic!("bad line: {line}");
        };
        let mut typing = Typing::new(&t);
        let at = before.split(' ').filter(|w| !w.is_empty()).count();
        for w in before.split(' ').filter(|w| !w.is_empty()) {
            // Both readings the same: the word is context as typed, as the research takes it.
            typing.push_either(w, w);
        }
        typing.push(shown);
        if let Some(then) = then {
            typing.push_either(then, then);
        }
        let nearby: Vec<Nearby> = (nearby.split(' '))
            .map(|n| {
                let (word, cost) = n.rsplit_once(':').unwrap();
                let cost = cost.parse().unwrap();
                Nearby {
                    word,
                    cost,
                    keep_bonus: 0.0,
                    later_bonus: 0.0,
                }
            })
            .collect();
        match (want, typing.fix_nearby(at, false, &nearby)) {
            ("-", None) => {}
            (want, Some(fix)) => {
                assert_eq!(fix.word, want, "{line}");
                let margin: f64 = margin.parse().unwrap();
                assert!(
                    (fix.margin - margin).abs() < 1e-9,
                    "{line}: margin {}",
                    fix.margin
                );
            }
            (want, None) => panic!("{line}: no fix, want {want}"),
        }
    }
}

#[test]
fn fixes_to_nearby_words_exactly_like_research_telex_typo() {
    check_nearby("tiny.nearby", 8, false);
}

#[test]
fn fixes_with_the_word_after_exactly_like_research_telex_typo() {
    check_nearby("tiny.nearby-after", 6, true);
}

#[test]
fn a_known_syllable_or_one_past_the_run_takes_no_nearby_word() {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phsifm"] {
        typing.push(w);
    }
    let nearby = [Nearby {
        word: "phím",
        cost: 1.0,
        keep_bonus: 0.0,
        later_bonus: 0.0,
    }];
    assert_eq!(typing.fix_nearby(0, false, &nearby), None, "known");
    assert_eq!(typing.fix_nearby(1, false, &nearby), None, "known, marked");
    assert_eq!(typing.fix_nearby(3, false, &nearby), None, "past the run");
    assert_eq!(typing.fix_nearby(2, false, &[]), None, "nothing nearby");
    assert_eq!(typing.fix_nearby(2, false, &nearby).unwrap().word, "phím");
}

/// The fix of `phsifm` after `toi gõ` among `nearby`, each a word, cost and keep bonus.
fn fix_with(nearby: &[(&str, f64, f64)]) -> Fix {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phsifm"] {
        typing.push(w);
    }
    let nearby: Vec<Nearby> = (nearby.iter())
        .map(|&(word, cost, keep_bonus)| Nearby {
            word,
            cost,
            keep_bonus,
            later_bonus: 0.0,
        })
        .collect();
    typing.fix_nearby(2, false, &nearby).unwrap()
}

/// Costs that put `phím` 1 below keeping the word and `nhanh` 3 below it; a cost may come out
/// negative, which only shifts the score.
fn costs_below_keep() -> (f64, f64) {
    let a = fix_with(&[("phím", 0.0, 0.0)]).margin;
    let b = fix_with(&[("nhanh", 0.0, 0.0)]).margin;
    ((a + 1.0) / 2.0, (b + 3.0) / 2.0)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_keep_bonus_raises_the_margin_over_keeping_the_word() {
    let (a, _) = costs_below_keep();
    let fix = fix_with(&[("phím", a, 0.0)]);
    assert!(close(fix.margin, -1.0), "{}", fix.margin);
    let fix = fix_with(&[("phím", a, 5.0)]);
    assert_eq!(fix.word, "phím");
    assert!(close(fix.margin, 4.0), "{}", fix.margin);
}

#[test]
fn a_keep_bonus_does_not_raise_the_margin_over_another_word() {
    let (a, b) = costs_below_keep();
    // Without a bonus keeping the word is the runner; with one, nhanh 2 below is.
    let fix = fix_with(&[("phím", a, 0.0), ("nhanh", b, 0.0)]);
    assert!(close(fix.margin, -1.0), "{}", fix.margin);
    let fix = fix_with(&[("phím", a, 8.0), ("nhanh", b, 0.0)]);
    assert_eq!(fix.word, "phím");
    assert!(close(fix.margin, 2.0), "{}", fix.margin);
}

#[test]
fn a_word_listed_twice_keeps_its_best_score_and_its_highest_bonus() {
    let (a, _) = costs_below_keep();
    for nearby in [
        [("phím", a, 0.0), ("phím", a + 1.0, 8.0)],
        [("phím", a + 1.0, 8.0), ("phím", a, 0.0)],
        [("phím", a + 1.0, 0.0), ("phím", a, 8.0)],
        // Without marks, phim comes to the same spelling: a slip read as the plain word.
        [("phím", a, 0.0), ("phim", a + 1.0, 8.0)],
    ] {
        let fix = fix_with(&nearby);
        assert_eq!(fix.word, "phím");
        assert!(close(fix.margin, 7.0), "{nearby:?}: {}", fix.margin);
    }
}

#[test]
fn a_table_can_cross_threads_and_unwinding() {
    fn check<T: Send + Sync + std::panic::UnwindSafe + std::panic::RefUnwindSafe>() {}
    check::<timsen::Table>();
}

#[test]
fn a_table_on_shared_bytes_reads_them_where_they_are() {
    let bytes = Arc::new(std::fs::read(fixture("tiny.timsen")).unwrap());
    let owner = Arc::downgrade(&bytes);
    let t = Table::from_shared(bytes).unwrap();
    assert!(owner.upgrade().is_some(), "the table copied the bytes");
    drop(t);
    assert!(owner.upgrade().is_none());
}
