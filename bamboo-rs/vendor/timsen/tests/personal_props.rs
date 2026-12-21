//! Invariants of `Personal` that must hold for any input, on the fixture table.

use proptest::prelude::*;
use timsen::{Personal, RAW_CONFIDENCE, Run, Table, ToneStyle, Typing};

fn table() -> Table {
    Table::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tiny.timsen"
    ))
    .unwrap()
}

fn word() -> impl Strategy<Value = String> {
    let known = prop::sample::select(vec!["gõ", "gỗ", "nhà", "quý", "hòa", "phím", "go", "ngó"]);
    prop_oneof![known.prop_map(str::to_string), "[a-zđ]{1,5}"]
}

fn runs() -> impl Strategy<Value = Vec<Vec<Option<String>>>> {
    prop::collection::vec(
        prop::collection::vec(prop::option::weighted(0.8, word()), 1..6),
        0..6,
    )
}

/// A personal file's text with every line that holds one of `new` divided by `2^by`, as the
/// measuring tool halves it, and those that reach 0 dropped.
fn halve_text(text: &str, new: &dyn Fn(&str) -> bool, by: u32) -> String {
    let mut lines = text.lines();
    let mut out = format!("{}\n", lines.next().unwrap());
    for line in lines {
        let fields: Vec<&str> = line.split('\t').collect();
        let c: u64 = fields[1].parse().unwrap();
        let fades = fields[2..].iter().any(|w| new(w));
        let c = if fades { c >> by } else { c };
        if !fades || c > 0 {
            out.push_str(&format!("{}\t{c}\t{}\n", fields[0], fields[2..].join("\t")));
        }
    }
    out
}

fn saved(p: &Personal) -> String {
    let mut file = Vec::new();
    p.save(&mut file).unwrap();
    String::from_utf8(file).unwrap()
}

proptest! {
    #[test]
    fn loading_any_text_never_panics(text in ".{0,200}", head in any::<bool>()) {
        let t = table();
        let text = if head { format!("timsen-personal 1\n{text}") } else { text };
        let _ = Personal::load(&t, text.as_bytes());
    }

    #[test]
    fn a_saved_dictionary_restores_like_the_original(learned in runs(), typed in prop::collection::vec("[a-z]{1,4}", 1..6)) {
        let t = table();
        let mut p = Personal::new(&t);
        for run in &learned {
            let run: Vec<Option<&str>> = run.iter().map(Option::as_deref).collect();
            p.learn(&run);
        }
        let mut file = Vec::new();
        p.save(&mut file).unwrap();
        let q = Personal::load(&t, file.as_slice()).unwrap();
        let typed: Vec<&str> = typed.iter().map(String::as_str).collect();
        let got = p.restore(&typed, ToneStyle::New);
        prop_assert_eq!(got.len(), typed.len());
        prop_assert_eq!(q.restore(&typed, ToneStyle::New), got);
    }

    #[test]
    fn a_fade_is_halving_the_saved_text_and_loading_it(learned in runs(), cap in 0u64..12, typed in prop::collection::vec("[a-z]{1,4}", 1..6)) {
        let t = table();
        let mut p = Personal::new(&t);
        for run in &learned {
            let run: Vec<Option<&str>> = run.iter().map(Option::as_deref).collect();
            p.learn(&run);
        }
        let Some(f) = p.faded(cap) else {
            prop_assert!(p.new_weight() <= cap);
            return Ok(());
        };
        prop_assert!(f.new_weight() <= cap);
        let known = Run::new(Typing::with_personal(&p), RAW_CONFIDENCE);
        let new = |w: &str| known.learned_only(w);
        let before = saved(&p);
        // The fewest halvings that bring the words the table lacks to the cap.
        let by = (1..64)
            .find(|&by| {
                let q = Personal::load(&t, halve_text(&before, &new, by).as_bytes()).unwrap();
                q.new_weight() <= cap
            })
            .unwrap();
        let want = Personal::load(&t, halve_text(&before, &new, by).as_bytes()).unwrap();
        prop_assert_eq!(saved(&f), saved(&want));
        let typed: Vec<&str> = typed.iter().map(String::as_str).collect();
        prop_assert_eq!(f.restore(&typed, ToneStyle::New), want.restore(&typed, ToneStyle::New));
        // Lines without a new word keep their counts; none rises.
        let after = saved(&f);
        for line in before.lines().skip(1) {
            let words = line.split('\t').skip(2);
            if !words.clone().any(new) {
                prop_assert!(after.lines().any(|l| l == line), "{} changed", line);
            }
        }
    }

    #[test]
    fn forgetting_a_word_is_dropping_its_lines_and_loading(learned in runs(), pick in any::<prop::sample::Index>(), typed in prop::collection::vec("[a-z]{1,4}", 1..6)) {
        let t = table();
        let mut p = Personal::new(&t);
        for run in &learned {
            let run: Vec<Option<&str>> = run.iter().map(Option::as_deref).collect();
            p.learn(&run);
        }
        let words: Vec<&String> = learned.iter().flatten().flatten().collect();
        if words.is_empty() {
            return Ok(());
        }
        let word = words[pick.index(words.len())].as_str();
        let without = |word: &str| -> String {
            let word = timsen::stored_spelling(word);
            (saved(&p).lines().filter(|l| !l.split('\t').skip(2).any(|w| w == word)))
                .flat_map(|l| [l, "\n"])
                .collect()
        };
        let want = Personal::load(&t, without(word).as_bytes()).unwrap();
        let learned = p.forgot_learned(word).map(|f| saved(&f));
        prop_assert_eq!(learned, (p.learned_count(word) > 0).then(|| saved(&want)));
        let known = Run::new(Typing::with_personal(&p), RAW_CONFIDENCE);
        let Some(f) = p.forgot(word) else {
            prop_assert!(!known.learned_only(word));
            return Ok(());
        };
        prop_assert!(known.learned_only(word));
        prop_assert_eq!(saved(&f), saved(&want));
        let typed: Vec<&str> = typed.iter().map(String::as_str).collect();
        prop_assert_eq!(f.restore(&typed, ToneStyle::New), want.restore(&typed, ToneStyle::New));
        let after = Run::new(Typing::with_personal(&f), RAW_CONFIDENCE);
        prop_assert!(!after.learned_only(word));
    }
}
