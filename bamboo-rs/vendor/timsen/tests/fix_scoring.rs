//! Tuning how a run fixes syllables nothing knows: a handicap on keeping them, a margin over
//! keeping and one over the next word, and the floor a nearby word must reach. Each is off by
//! default, and the defaults fix as before.

use timsen::{
    FIX_MARGIN, Fix, FixScoring, MAX_KEEP_PENALTY, NEARBY_SHARE, Nearby, Reach, Run, Table,
    ToneStyle, Typing,
};

fn table() -> Table {
    Table::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/tiny.timsen"
    ))
    .unwrap()
}

fn near(word: &str, cost: f64) -> Nearby<'_> {
    Nearby {
        word,
        cost,
        keep_bonus: 0.0,
        later_bonus: 0.0,
    }
}

/// The fix of `phmi` after `ban`, which beats keeping it by 3.87 and has no runner.
fn phmi(scoring: &FixScoring) -> Fix {
    let t = table();
    let mut typing = Typing::new(&t);
    typing.push("ban");
    typing.push("phmi");
    typing.fix_with(1, false, scoring).unwrap()
}

/// What a run shows after each word, ended as an input method ends them: a word given no nearby
/// words is fixed to a known form one edit away.
fn shown(run: &mut Run, words: &[(&str, &[Nearby])]) -> Vec<String> {
    for &(word, nearby) in words {
        match nearby {
            [] => run.push(word),
            nearby => run.push_nearby(word, nearby),
        }
        if let Some(c) = run.change(false, Reach::Run, ToneStyle::New) {
            assert!(run.apply(&c));
        }
    }
    run.shown().to_vec()
}

#[test]
fn the_default_scoring_is_the_old_one() {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phsifm"] {
        typing.push(w);
    }
    let nearby = [near("phím", 1.0), near("nhanh", 2.5)];
    assert_eq!(
        typing.fix_nearby(2, false, &nearby),
        typing.fix_nearby_with(2, false, &nearby, &FixScoring::default())
    );
    assert_eq!(
        typing.fix(2, false),
        typing.fix_with(2, false, &FixScoring::default())
    );
    assert_eq!(FixScoring::default().nearby_share, NEARBY_SHARE);
}

#[test]
fn the_margin_is_the_smaller_of_the_two() {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phsifm"] {
        typing.push(w);
    }
    for nearby in [
        vec![near("phím", 1.0)],
        vec![near("phím", 1.0), near("nhanh", 2.5)],
        vec![near("phím", 9.0), near("nhanh", 2.5)],
    ] {
        let fix = typing.fix_nearby(2, false, &nearby).unwrap();
        assert_eq!(fix.margin, fix.over_keep.min(fix.over_runner), "{nearby:?}");
    }
    let alone = typing.fix_nearby(2, false, &[near("phím", 1.0)]).unwrap();
    assert_eq!(alone.over_runner, f64::INFINITY);
}

#[test]
fn a_keep_penalty_raises_only_the_margin_over_keeping() {
    let plain = phmi(&FixScoring::default());
    for penalty in [0.5, 3.0] {
        let fix = phmi(&FixScoring {
            keep_penalty: penalty,
            ..FixScoring::default()
        });
        assert_eq!(fix.word, plain.word);
        assert!((fix.over_keep - plain.over_keep - penalty).abs() < 1e-9);
        assert_eq!(fix.over_runner, plain.over_runner);
    }
}

#[test]
fn a_keep_penalty_out_of_range_is_held_in_it() {
    let plain = phmi(&FixScoring::default()).over_keep;
    let with = |keep_penalty| {
        phmi(&FixScoring {
            keep_penalty,
            ..FixScoring::default()
        })
        .over_keep
            - plain
    };
    assert_eq!(with(-5.0), 0.0);
    assert_eq!(with(f64::NAN), 0.0);
    assert!((with(f64::INFINITY) - MAX_KEEP_PENALTY).abs() < 1e-9);
}

#[test]
fn a_syllable_short_of_the_margin_over_keeping_is_fixed_with_a_keep_penalty() {
    let t = table();
    let typed = ["ban", "phmi"];
    let mut run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
    assert_eq!(
        shown(&mut run, &[(typed[0], &[]), (typed[1], &[])]),
        ["bạn", "phmi"]
    );
    let mut run =
        (Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN))).keep_penalty(Some(1.0));
    assert_eq!(
        shown(&mut run, &[(typed[0], &[]), (typed[1], &[])]),
        ["bàn", "phím"]
    );
}

#[test]
fn a_keep_penalty_needs_fixing_on() {
    let t = table();
    let mut run = Run::new(Typing::new(&t), 0.99).keep_penalty(Some(50.0));
    assert_eq!(
        shown(&mut run, &[("ban", &[]), ("phmi", &[])]),
        ["bạn", "phmi"]
    );
}

/// The cost that leaves người `margin` above keeping ngwoif, typed alone or before "ta".
fn cost_for(t: &Table, then: Option<&str>, margin: f64) -> f64 {
    let mut typing = Typing::new(t);
    typing.push("ngwoif");
    if let Some(then) = then {
        typing.push(then);
    }
    let free = typing.fix_nearby(0, false, &[near("người", 0.0)]);
    (free.unwrap().margin - margin) / 2.0
}

#[test]
fn a_keep_penalty_also_counts_when_the_next_word_ends() {
    let t = table();
    // Two short once "ta" follows; at its own end, further short than the penalty makes up.
    let cost = cost_for(&t, Some("ta"), FIX_MARGIN - 2.0);
    let alone = {
        let mut typing = Typing::new(&t);
        typing.push("ngwoif");
        typing
            .fix_nearby(0, false, &[near("người", cost)])
            .unwrap()
            .margin
    };
    assert!(alone + 3.0 < FIX_MARGIN, "{alone}");
    for (penalty, want) in [(None, "ngwoif"), (Some(3.0), "người")] {
        let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        let mut run = run.fixing_again(true).keep_penalty(penalty);
        let nearby = [near("người", cost)];
        assert_eq!(
            shown(&mut run, &[("ngwoif", &nearby)]),
            ["ngwoif"],
            "{penalty:?}"
        );
        assert_eq!(shown(&mut run, &[("ta", &[])])[0], want, "{penalty:?}");
    }
}

/// `phsifm` after `toi gõ` given phím, and nhanh at a cost that leaves it `gap` below phím.
fn phsifm_run(run: Run, gap: f64) -> Vec<String> {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phsifm"] {
        typing.push(w);
    }
    let fix = |nearby: &[Nearby]| typing.fix_nearby(2, false, nearby).unwrap();
    let phim = fix(&[near("phím", 1.0)]).over_keep;
    let nhanh = fix(&[near("nhanh", 0.0)]).over_keep;
    let cost = (nhanh - phim + gap) / 2.0;
    let mut run = run;
    let nearby = [near("phím", 1.0), near("nhanh", cost)];
    shown(&mut run, &[("toi", &[]), ("gõ", &[]), ("phsifm", &nearby)])
}

#[test]
fn a_runner_margin_keeps_two_close_words_from_fixing() {
    let t = table();
    let one = |m| Run::new(Typing::new(&t), 0.99).fixing(Some(m));
    let split = |keep, runner| Run::new(Typing::new(&t), 0.99).fixing_split(keep, runner);
    assert_eq!(phsifm_run(one(1.0), 2.0)[2], "phím");
    assert_eq!(phsifm_run(split(1.0, 3.0), 2.0)[2], "phsifm");
    assert_eq!(phsifm_run(split(1.0, 3.0), 4.0)[2], "phím");
}

#[test]
fn a_keep_margin_apart_lets_a_word_with_no_rival_fix_on_less() {
    let t = table();
    let fixes = |run: Run| {
        let mut run = run;
        shown(&mut run, &[("ban", &[]), ("phmi", &[])])[1].clone()
    };
    // phmi beats keeping by 3.87 and has no runner.
    assert_eq!(
        fixes(Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN))),
        "phmi"
    );
    let split = Run::new(Typing::new(&t), 0.99).fixing_split(3.0, FIX_MARGIN);
    assert_eq!(fixes(split), "phím");
}

#[test]
fn one_margin_split_in_two_equal_ones_fixes_the_same() {
    let t = table();
    let runs: [&[&str]; 4] = [
        &["toi", "go", "phmi", "rat", "nhanh"],
        &["ban", "phmi", "nay", "go", "rta", "em"],
        &["ngwoif", "ta", "co", "nha"],
        &["khoer", "manh", "khong"],
    ];
    for words in runs {
        for m in [-2.0, 0.0, 3.87, FIX_MARGIN, 8.0] {
            let typed: Vec<(&str, &[Nearby])> = words.iter().map(|w| (*w, &[][..])).collect();
            let mut one = Run::new(Typing::new(&t), 0.99).fixing(Some(m));
            let mut two = Run::new(Typing::new(&t), 0.99).fixing_split(m, m);
            assert_eq!(
                shown(&mut one, &typed),
                shown(&mut two, &typed),
                "{words:?} {m}"
            );
        }
    }
}

#[test]
fn fixing_replaces_a_split_margin() {
    let t = table();
    let run = Run::new(Typing::new(&t), 0.99).fixing_split(3.0, FIX_MARGIN);
    let mut run = run.fixing(Some(FIX_MARGIN));
    assert_eq!(shown(&mut run, &[("ban", &[]), ("phmi", &[])])[1], "phmi");
}

#[test]
fn the_next_run_keeps_the_margins_and_the_penalty() {
    let t = table();
    let first = Run::new(Typing::new(&t), 0.99).fixing_split(3.0, FIX_MARGIN);
    let mut next = first.next(Typing::new(&t));
    assert_eq!(shown(&mut next, &[("ban", &[]), ("phmi", &[])])[1], "phím");
    let first = (Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN))).keep_penalty(Some(1.0));
    let mut next = first.next(Typing::new(&t));
    assert_eq!(shown(&mut next, &[("ban", &[]), ("phmi", &[])])[1], "phím");
}

#[test]
fn a_nearby_word_below_the_share_does_not_fix() {
    let t = table();
    let nearby = [near("phím", 1.0)];
    let words = |share| {
        let run = Run::new(Typing::new(&t), 0.99).fixing(Some(FIX_MARGIN));
        let mut run = run.nearby_share(share);
        shown(&mut run, &[("toi", &[]), ("gõ", &[]), ("phsifm", &nearby)])[2].clone()
    };
    assert_eq!(words(None), "phím");
    assert_eq!(words(Some(NEARBY_SHARE)), "phím");
    assert_eq!(words(Some(f64::NAN)), "phím", "NaN is the default");
    // No word is the whole table.
    assert_eq!(words(Some(1.0)), "phsifm");
    assert_eq!(words(Some(5.0)), "phsifm", "held at 1");
}

#[test]
fn a_swap_bonus_counts_against_a_runner_without_one() {
    let t = table();
    let mut typing = Typing::new(&t);
    for w in ["toi", "gõ", "phsifm"] {
        typing.push(w);
    }
    let fix = |phim_bonus: f64, nhanh_bonus: f64| {
        let nearby = [
            Nearby {
                keep_bonus: phim_bonus,
                ..near("phím", 1.0)
            },
            Nearby {
                keep_bonus: nhanh_bonus,
                ..near("nhanh", 1.0)
            },
        ];
        typing.fix_nearby(2, false, &nearby).unwrap()
    };
    let plain = fix(0.0, 0.0);
    assert_eq!(plain.word, "phím");
    // Keys swapped into phím explain every key; nhanh, no swap, gets no bonus to match.
    let swapped = fix(8.0, 0.0);
    assert_eq!(swapped.over_runner, plain.over_runner + 8.0);
    // Two swaps weigh the scores alone, and the margin of one setting is as it was.
    assert_eq!(fix(8.0, 8.0).over_runner, plain.over_runner);
    assert_eq!(fix(8.0, 9.0).over_runner, plain.over_runner);
    assert_eq!(swapped.margin, plain.over_runner.min(swapped.over_keep));
}
