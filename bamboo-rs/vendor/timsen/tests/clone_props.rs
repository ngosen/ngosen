//! A cloned run guesses on its own exactly as the original would from there, with the table alone
//! and with a personal dictionary.

use proptest::prelude::*;
use timsen::{Change, FIX_MARGIN, Personal, Reach, Run, Table, ToneStyle, Typing};

fn table() -> Table {
    Table::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tiny.timsen"
    ))
    .unwrap()
}

#[derive(Clone, Debug)]
enum Op {
    Push(String),
    Either(String, String),
    End(Reach, bool),
}

fn op() -> impl Strategy<Value = Op> {
    // Words of the fixture, typos it can fix, and words it lacks.
    let words = prop::sample::select(vec![
        "toi", "go", "phim", "rat", "nhanh", "ban", "nha", "ta", "co", "quy", "nguoi", "cua",
        "hoa", "binh", "chuc", "anh", "khoe", "phmi", "rta", "quyy", "xyzzy", "commit", "Toi",
        "PHIM",
    ]);
    prop_oneof![
        4 => words.clone().prop_map(|w| Op::Push(w.to_string())),
        1 => (words.clone(), words).prop_map(|(a, b)| Op::Either(a.to_string(), b.to_string())),
        2 => (any::<bool>(), any::<bool>()).prop_map(|(all, ended)| {
            Op::End(if all { Reach::Run } else { Reach::LastWord }, ended)
        }),
    ]
}

/// What one op gave: the change at a word end and whether it applied, and what the run shows
/// after it.
type Step = (Option<(Change, bool)>, Vec<String>);

fn drive(run: &mut Run, ops: &[Op]) -> Vec<Step> {
    ops.iter()
        .map(|op| {
            let change = match op {
                Op::Push(w) => {
                    run.push(w);
                    None
                }
                Op::Either(a, b) => {
                    run.push_either(a, b);
                    None
                }
                Op::End(reach, ended) => (run.change(*ended, *reach, ToneStyle::New)).map(|c| {
                    let applied = run.apply(&c);
                    (c, applied)
                }),
            };
            (change, run.shown().to_vec())
        })
        .collect()
}

/// Runs `before`, clones, runs `after` on the clone and then on the original, and compares both
/// with a run that was never cloned.
fn check<'t>(
    fresh: impl Fn() -> Run<'t>,
    before: &[Op],
    after: &[Op],
) -> Result<(), TestCaseError> {
    let mut original = fresh();
    drive(&mut original, before);
    let mut copy = original.clone();
    let from_copy = drive(&mut copy, after);
    let from_original = drive(&mut original, after);
    let mut never = fresh();
    drive(&mut never, before);
    let from_never = drive(&mut never, after);
    prop_assert_eq!(&from_copy, &from_never);
    prop_assert_eq!(&from_original, &from_never);
    Ok(())
}

proptest! {
    #[test]
    fn a_clone_goes_on_as_the_original_would(
        before in prop::collection::vec(op(), 0..12),
        after in prop::collection::vec(op(), 1..12),
    ) {
        let t = table();
        check(
            || Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN)),
            &before,
            &after,
        )?;
    }

    #[test]
    fn a_clone_with_learned_words_goes_on_as_the_original_would(
        before in prop::collection::vec(op(), 0..12),
        after in prop::collection::vec(op(), 1..12),
    ) {
        let t = table();
        let mut p = Personal::new(&t);
        for run in [["nha", "ta"], ["co", "gõ"], ["tôi", "thích"]] {
            for _ in 0..3 {
                p.learn(&run.map(Some));
            }
        }
        check(
            || Run::new(Typing::with_personal(&p), 0.99).fixing(Some(FIX_MARGIN)),
            &before,
            &after,
        )?;
    }
}
