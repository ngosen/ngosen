//! Word completion on the fixture table.

use std::sync::{Arc, Mutex};

use proptest::prelude::*;
use timsen::{
    Completer, MIN_LEARNED_COUNT, Personal, RAW_CONFIDENCE, SENSITIVE_CONFIDENCE, Table, ToneStyle,
    shows_keys_at,
};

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
fn the_follower_is_the_word_seen_most_after_the_two_before() {
    let t = table();
    let c = Completer::new(&t);
    assert_eq!(
        c.follower(&t, &["chúc"], "anh"),
        Some(("khoẻ".to_string(), 1.0))
    );
    assert_eq!(c.follower(&t, &[], "chúc"), Some(("anh".to_string(), 1.0)));
    // Other words follow too, so the share is a part of the times the pair was seen.
    let (word, share) = c.follower(&t, &["bạn"], "thích").unwrap();
    assert_eq!(word, "gõ");
    assert!(share > 0.5 && share < 1.0, "{share}");
    // Nothing was seen after a pair the table lacks.
    assert_eq!(c.follower(&t, &["qwerty"], "anh"), None);
    assert_eq!(c.follower(&t, &["chúc"], "qwerty"), None);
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
fn the_raw_share_counts_words_on_each_side() {
    let t = table();
    let c = Completer::new(&t);
    // No offered word starts with the keys "gox", and gõ itself grows from what was composed.
    assert_eq!(c.raw_share(&t, &["bàn", "phím"], "gõ", "gox"), Some(0.0));
    assert_eq!(c.raw_share(&t, &[], "", "gox"), None);
    assert_eq!(c.raw_share(&t, &[], "xyzq", "xyzq"), None);
}

#[test]
fn a_common_start_weighs_more_than_a_rare_one_after_the_same_words() {
    let t = table();
    let c = Completer::new(&t);
    let weight = |typed: &str, keys: &str| c.prefix_weight(&t, None, &["bàn"], typed, keys);
    // A touch between p and o after bàn: phím follows it, ở never does.
    assert!(weight("p", "p") > 10.0 * weight("o", "o"));
    assert!(weight("o", "o") > 0.0);
    // The composed start and the keys each bring their words, each counted once: every word that
    // grows from gõ also starts with g.
    assert!(weight("gõ", "gox") > 0.0);
    assert_eq!(weight("gõ", "g"), weight("g", "g"));
    // Where they share no word, the weight is the two sides added: êm grows from ê, xem from x.
    let (composed, raw) = (weight("ê", "ê"), weight("x", "x"));
    assert!(composed > 0.0 && raw > 0.0);
    assert!((weight("ê", "x") - (composed + raw)).abs() < 1e-12 * (composed + raw));
    assert_eq!(weight("xyzq", "xyzq"), 0.0);
    assert_eq!(weight("", "g"), 0.0);
    assert_eq!(weight("g", ""), 0.0);
}

#[test]
fn a_rare_start_weighs_little_where_the_raw_share_is_whole() {
    let t = table();
    let c = Completer::new(&t);
    let after = ["tôi"];
    // Nothing was composed of x, so all of the share goes to the keys, yet xem never follows tôi.
    assert_eq!(c.raw_share(&t, &after, "x", "x"), Some(1.0));
    let rare = c.prefix_weight(&t, None, &after, "x", "x");
    let common = c.prefix_weight(&t, None, &after, "g", "g");
    assert!(rare > 0.0 && rare < common / 10.0, "{rare} {common}");
}

#[test]
fn learned_words_add_to_the_weight_of_their_start() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    let weight = |p: Option<&Personal>, typed: &str| c.prefix_weight(&t, p, &["tôi"], typed, typed);
    let before = weight(Some(&p), "x");
    assert_eq!(before, weight(None, "x"));
    learn(&mut p, &["tôi", "xem"], 5);
    assert!(weight(Some(&p), "x") > 2.0 * before, "{before}");
    assert_eq!(weight(None, "x"), before);
    // A learned word the table lacks counts once the box would offer it.
    assert_eq!(weight(None, "pho"), 0.0);
    learn(&mut p, &["tôi", "phở"], MIN_LEARNED_COUNT - 1);
    assert_eq!(weight(Some(&p), "pho"), 0.0);
    learn(&mut p, &["tôi", "phở"], 1);
    assert!(weight(Some(&p), "pho") > 0.0);
    // Not where the rule would keep it out of the box.
    let ruled = Completer::with_rule(&t, |_, _| true, |_, _| false);
    assert_eq!(
        ruled.prefix_weight(&t, Some(&p), &["tôi"], "pho", "pho"),
        0.0
    );
    let kept = Completer::with_rule(&t, |_, _| true, |new, _| new == "phở");
    assert!(kept.prefix_weight(&t, Some(&p), &["tôi"], "pho", "pho") > 0.0);
}

#[test]
fn a_whole_word_weighs_only_itself() {
    let t = table();
    let c = Completer::new(&t);
    let after = ["code"];
    // rất grows from ra, so it weighs in the start but not in the word.
    let word = c.word_weight(&t, None, &after, "ra");
    let start = c.prefix_weight(&t, None, &after, "ra", "ra");
    assert!(word > 0.0 && word < start, "{word} {start}");
    // Where no longer word grows from it, the word and the start weigh the same.
    assert_eq!(
        c.word_weight(&t, None, &after, "xem"),
        c.prefix_weight(&t, None, &after, "xem", "xem")
    );
    assert_eq!(c.word_weight(&t, None, &after, ""), 0.0);
    assert_eq!(c.word_weight(&t, None, &after, "xyzq"), 0.0);
    // A tone typed must be the word's: hoà has no grave on its own.
    assert_eq!(c.word_weight(&t, None, &[], "hoá"), 0.0);
}

#[test]
fn a_whole_word_ignores_case_and_tone_placement() {
    let t = table();
    let c = Completer::new(&t);
    let weight = |typed: &str| c.word_weight(&t, None, &[], typed);
    assert!(weight("hoà") > 0.0);
    assert_eq!(weight("hoà"), weight("hòa"));
    assert_eq!(weight("hoà"), weight("Hoà"));
    assert_eq!(weight("hoà"), weight("HÒA"));
}

#[test]
fn a_whole_word_backs_off_as_its_start_does() {
    let t = table();
    let c = Completer::new(&t);
    let word = |context: &[&str]| c.word_weight(&t, None, context, "xem");
    let start = |context: &[&str]| c.prefix_weight(&t, None, context, "xem", "xem");
    // xem follows ra, never tôi; only xem grows from xem, so both weigh it alone.
    assert!(word(&["code", "ra"]) > 10.0 * word(&["tôi"]));
    for context in [&["code", "ra"][..], &["ra"], &["tôi"], &[]] {
        assert_eq!(word(context), start(context), "{context:?}");
    }
}

#[test]
fn a_learned_whole_word_counts_with_the_personal_dictionary() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    learn(&mut p, &["tôi", "phở"], MIN_LEARNED_COUNT);
    let after = ["tôi"];
    assert_eq!(c.word_weight(&t, None, &after, "phở"), 0.0);
    let learned = c.word_weight(&t, Some(&p), &after, "phở");
    assert!(learned > 0.0);
    assert_eq!(
        learned,
        c.prefix_weight(&t, Some(&p), &after, "phở", "phor")
    );
    // Not where the rule would keep it out of the box.
    let ruled = Completer::with_rule(&t, |_, _| true, |_, _| false);
    assert_eq!(ruled.word_weight(&t, Some(&p), &after, "phở"), 0.0);
    // Several learned spellings of one start weigh exactly as their start does, as nothing longer
    // grows from it: the sums add the same words in the same order.
    learn(&mut p, &["tôi", "phò"], MIN_LEARNED_COUNT);
    learn(&mut p, &["tôi", "phọ"], MIN_LEARNED_COUNT + 2);
    assert_eq!(
        c.word_weight(&t, Some(&p), &after, "pho"),
        c.prefix_weight(&t, Some(&p), &after, "pho", "pho")
    );
}

/// Every lowercase form a bare word covers, one per letter shape and tone sequence: each letter as
/// typed or with a hat, breve, horn or stroke, and each vowel with no tone or one of five.
fn forms(bare: &str) -> Vec<String> {
    const GROUPS: [&str; 6] = [
        "aàáảãạăằắẳẵặâầấẩẫậ",
        "eèéẻẽẹêềếểễệ",
        "iìíỉĩị",
        "oòóỏõọôồốổỗộơờớởỡợ",
        "uùúủũụưừứửữự",
        "yỳýỷỹỵ",
    ];
    type Form = (String, Vec<usize>, Vec<usize>);
    let mut words: Vec<Form> = vec![(String::new(), Vec::new(), Vec::new())];
    for c in bare.chars() {
        // Each choice: the letter, its shape, its tone.
        let choices: Vec<(char, usize, usize)> = match GROUPS.iter().find(|g| g.starts_with(c)) {
            Some(g) => (g.chars().enumerate())
                .map(|(i, l)| (l, i / 6, i % 6))
                .collect(),
            None if c == 'd' => vec![('d', 0, 0), ('đ', 1, 0)],
            None => vec![(c, 0, 0)],
        };
        words = (words.iter())
            .flat_map(|(w, shapes, tones)| {
                choices.iter().map(move |&(l, shape, tone)| {
                    let mut tones = tones.clone();
                    if tone > 0 {
                        tones.push(tone);
                    }
                    (
                        format!("{w}{l}"),
                        [shapes.clone(), vec![shape]].concat(),
                        tones,
                    )
                })
            })
            .collect();
    }
    // Forms with the same shapes and tones in the same order are one word, wherever the tones sit.
    let mut seen = std::collections::HashSet::new();
    (words.into_iter())
        .filter(|(_, shapes, tones)| seen.insert((shapes.clone(), tones.clone())))
        .map(|(w, _, _)| w)
        .collect()
}

#[test]
fn an_exact_word_weighs_only_its_own_marks() {
    let t = table();
    let c = Completer::new(&t);
    let exact = |context: &[&str], typed: &str| c.exact_word_weight(&t, None, context, typed);
    let whole = |context: &[&str], typed: &str| c.word_weight(&t, None, context, typed);
    // dinh covers đình, but is not it.
    assert!(whole(&["gia"], "dinh") > 0.0);
    assert_eq!(exact(&["gia"], "dinh"), 0.0);
    assert!(exact(&["gia"], "đình") > 0.0);
    assert_eq!(exact(&["gia"], "đình"), whole(&["gia"], "đình"));
    // go covers gõ and gỗ; gõ is a word on its own and go is not.
    let after = ["bạn", "thích"];
    assert!(exact(&after, "go") < whole(&after, "go"));
    assert!(exact(&after, "gõ") > exact(&after, "go"));
    assert!(exact(&after, "gõ") < whole(&after, "go"));
    // A tone must be the word's: gò is not gõ.
    assert_eq!(exact(&after, "gò"), 0.0);
    assert_eq!(exact(&after, ""), 0.0);
    assert_eq!(exact(&after, "xyzq"), 0.0);
}

#[test]
fn an_exact_word_ignores_case_and_tone_placement() {
    let t = table();
    let c = Completer::new(&t);
    let weight = |typed: &str| c.exact_word_weight(&t, None, &[], typed);
    assert!(weight("hoà") > 0.0);
    assert_eq!(weight("hoà"), weight("hòa"));
    assert_eq!(weight("hoà"), weight("Hoà"));
    assert_eq!(weight("hoà"), weight("HÒA"));
    assert_eq!(weight("hoa"), 0.0);
}

#[test]
fn a_learned_exact_word_counts_with_the_personal_dictionary() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    learn(&mut p, &["tôi", "phở"], MIN_LEARNED_COUNT);
    let after = ["tôi"];
    assert_eq!(c.exact_word_weight(&t, None, &after, "phở"), 0.0);
    let learned = c.exact_word_weight(&t, Some(&p), &after, "phở");
    assert!(learned > 0.0);
    assert_eq!(learned, c.word_weight(&t, Some(&p), &after, "phở"));
    assert_eq!(c.exact_word_weight(&t, Some(&p), &after, "pho"), 0.0);
    learn(&mut p, &["tôi", "hòá"], MIN_LEARNED_COUNT);
    assert!(c.exact_word_weight(&t, Some(&p), &after, "hòá") > 0.0);
}

proptest! {
    /// A bare word's weight is the sum of the exact weights of every form it covers, so the two
    /// compare after one context.
    #[test]
    fn exact_words_add_up_to_the_bare_word(
        bare in prop::sample::select(vec![
            "go", "toi", "phim", "co", "ban", "nha", "hoa", "dinh", "khoe", "quy", "ta", "a",
            "ca", "da", "lim", "cua", "pho",
        ]),
        context in prop::collection::vec(prop::sample::select(vec![
            "tôi", "bạn", "thích", "gia", "bàn", "có", "ta", "người", "qwerty",
        ]), 0..3),
        learned in any::<bool>(),
    ) {
        let t = table();
        let c = Completer::new(&t);
        let mut p = Personal::new(&t);
        if learned {
            learn(&mut p, &["tôi", "phở"], MIN_LEARNED_COUNT);
            learn(&mut p, &["bạn", "phò"], MIN_LEARNED_COUNT);
            // A learned word may carry two tones, which no table word does.
            learn(&mut p, &["tôi", "hòá"], MIN_LEARNED_COUNT);
        }
        let context: Vec<&str> = context.into_iter().collect();
        let whole = c.word_weight(&t, Some(&p), &context, bare);
        let parts: f64 = (forms(bare).iter())
            .map(|f| c.exact_word_weight(&t, Some(&p), &context, f))
            .sum();
        prop_assert!((whole - parts).abs() <= 1e-12 * whole.max(1e-300), "{bare}: {whole} {parts}");
    }
}

#[test]
fn the_floor_hides_words_far_rarer_than_the_word_typed() {
    let t = Table::open(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/long.timsen"
    ))
    .unwrap();
    // có is counted 1,580 times; cóm, cón and cóng 5 times each.
    let offers = |c: &Completer, typed: &str, keys: &str| {
        c.complete(&t, &[], typed, keys, 6, ToneStyle::New)
    };
    let all = offers(&Completer::new(&t), "có", "cos");
    assert!(all.contains(&"cóng".to_string()), "{all:?}");
    assert!(offers(&Completer::new(&t).with_floor(100.0), "có", "cos").is_empty());
    assert_eq!(
        offers(&Completer::new(&t).with_floor(1000.0), "có", "cos"),
        all
    );
    assert_eq!(
        offers(&Completer::new(&t).with_floor(0.0), "có", "cos"),
        all
    );
    // A word seen after the context stays; learning one counts it up past the floor.
    let floor = Completer::new(&t).with_floor(100.0);
    let after = floor.complete(&t, &["có"], "có", "cos", 6, ToneStyle::New);
    assert!(after.contains(&"cóng".to_string()), "{after:?}");
    let mut p = Personal::new(&t);
    p.learn(&[Some("tôi"), Some("cóm")]);
    let learned = floor.complete_learned(&p, &[], "có", "cos", 6, ToneStyle::New);
    assert_eq!(learned, ["cóm"]);
    // A rare word typed is weighed against itself.
    let rare = offers(&Completer::new(&t).with_floor(100.0), "cón", "cons");
    assert!(rare.contains(&"cóng".to_string()), "{rare:?}");
}

#[test]
fn the_next_words_are_those_seen_after_the_context() {
    let t = table();
    let p = Personal::new(&t);
    let c = Completer::new(&t);
    let next = c.next_words(&p, &["bàn"], 3, ToneStyle::New);
    assert_eq!(next.first().map(|w| w.0.as_str()), Some("phím"), "{next:?}");
    assert!(next.windows(2).all(|w| w[0].1 >= w[1].1), "{next:?}");
    assert!(next.iter().all(|w| 0.0 < w.1 && w.1 <= 1.0), "{next:?}");
    assert!(c.next_words(&p, &[], 3, ToneStyle::New).is_empty());
    assert!(c.next_words(&p, &["bàn"], 0, ToneStyle::New).is_empty());
    // A word learned after the context is offered there.
    let mut p = Personal::new(&t);
    for _ in 0..3 {
        p.learn(&[Some("bàn"), Some("gỗ")]);
    }
    let learned = c.next_words(&p, &["bàn"], 3, ToneStyle::New);
    assert!(learned.iter().any(|w| w.0 == "gỗ"), "{learned:?}");
    // A word neither the table nor the user knows says nothing of what follows.
    for _ in 0..3 {
        p.learn(&[Some("zùa"), Some("mẽ")]);
    }
    assert!(c.next_words(&p, &["xừa"], 3, ToneStyle::New).is_empty());
}

#[test]
fn phrases_go_on_from_the_word_typed_with_the_words_that_follow_it() {
    let t = table();
    let p = Personal::new(&t);
    let c = Completer::new(&t);
    let phrases = |typed: &str, words: usize, least: [f64; 2]| {
        c.phrases(&p, &[], typed, typed, words, 3, least, ToneStyle::New)
    };
    // The word typed itself starts a run, not only the words that grow from it.
    assert_eq!(phrases("chuc", 2, [0.1, 0.3])[0], "chúc anh");
    assert_eq!(phrases("Chuc", 2, [0.1, 0.3])[0], "Chúc anh");
    assert_eq!(phrases("chuc", 3, [0.1, 0.3])[0], "chúc anh khoẻ");
    // A third word not sure enough leaves the run at two; a second not sure enough, no run.
    assert_eq!(phrases("chuc", 3, [0.1, 1.1])[0], "chúc anh");
    assert!(phrases("chuc", 2, [1.1, 0.3]).is_empty());
    assert!(phrases("chuc", 1, [0.1, 0.3]).is_empty());
    assert!(phrases("", 2, [0.1, 0.3]).is_empty());
    // What was learned goes on from a word too.
    let mut p = Personal::new(&t);
    for _ in 0..3 {
        p.learn(&[Some("bàn"), Some("gỗ")]);
    }
    let learned = c.phrases(&p, &[], "ban", "ban", 2, 3, [0.0, 1.1], ToneStyle::New);
    assert!(learned.contains(&"bàn gỗ".to_string()), "{learned:?}");
}

#[test]
fn the_whole_words_weigh_the_word_typed_against_longer_ones() {
    let t = table();
    let p = Personal::new(&t);
    let c = Completer::new(&t);
    let whole = |typed: &str| c.whole_words(&p, &[], typed, ToneStyle::New);
    // nhà against nhanh; nothing grows from nhanh; no word is just "nh".
    let (words, nha) = whole("nha").unwrap();
    assert!(0.0 < nha && nha < 1.0, "{nha}");
    assert!(words.contains(&"nhà".to_string()), "{words:?}");
    assert!(!words.contains(&"nhanh".to_string()), "{words:?}");
    assert_eq!(whole("nhanh").map(|w| w.1), Some(1.0));
    assert_eq!(whole("nh"), Some((Vec::new(), 0.0)));
    // Marks typed do not narrow it: the box offers by letters.
    assert_eq!(whole("nhà").map(|w| w.1), Some(nha));
    assert_eq!(whole("xyzq"), None);
    assert_eq!(whole(""), None);
}

#[test]
fn the_whole_words_leave_out_what_the_rule_hides() {
    let t = table();
    let p = Personal::new(&t);
    let longer = Completer::with_rule(&t, |new, _| new != "nhanh", |_, _| false);
    assert_eq!(
        longer
            .whole_words(&p, &[], "nha", ToneStyle::New)
            .map(|w| w.1),
        Some(1.0)
    );
    let whole = Completer::with_rule(&t, |new, _| new != "nhà", |_, _| false);
    let (words, share) = whole.whole_words(&p, &[], "nha", ToneStyle::New).unwrap();
    assert!(!words.contains(&"nhà".to_string()), "{words:?}");
    assert!(share < 1.0, "{share}");
}

#[test]
fn the_keys_show_at_the_raw_confidence_and_stay_until_the_composed_side_wins() {
    assert!(!shows_keys_at(Some(0.98), "tes", false));
    assert!(shows_keys_at(Some(RAW_CONFIDENCE), "tes", false));
    assert!(!shows_keys_at(None, "tes", false));
    // Once shown, the keys stay until the composed side has the same confidence.
    assert!(shows_keys_at(Some(0.5), "tes", true));
    assert!(shows_keys_at(Some(0.02), "tes", true));
    assert!(!shows_keys_at(Some(0.005), "tes", true));
    assert!(shows_keys_at(None, "tes", true));
}

#[test]
fn crude_keys_need_the_sensitive_confidence_to_show() {
    assert!(!shows_keys_at(Some(0.999), "sex", false));
    assert!(!shows_keys_at(Some(0.999), "Sex", false));
    assert!(shows_keys_at(Some(SENSITIVE_CONFIDENCE), "sex", false));
    assert!(shows_keys_at(Some(0.5), "sex", true));
}

#[test]
fn the_shown_keys_follow_the_share_where_the_two_differ() {
    let t = table();
    let c = Completer::new(&t);
    // Where the core shows the keys themselves, nothing is decided.
    assert!(c.shows_keys(&t, &[], "ta", "ta", true));
    assert!(!c.shows_keys(&t, &[], "ta", "ta", false));
    // gõ wins the whole share after "bàn phím", so the keys go.
    assert!(!c.shows_keys(&t, &["bàn", "phím"], "gõ", "gox", true));
    // Neither side has a word: what shows stays.
    assert!(c.shows_keys(&t, &[], "tét", "test", true));
    assert!(!c.shows_keys(&t, &[], "tét", "test", false));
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

/// Every word of the table the box can offer after `context`, best first.
fn every_offer(t: &Table, context: &[&str], typed: &str) -> Vec<String> {
    Completer::new(t).complete(t, context, typed, typed, 1000, ToneStyle::New)
}

#[test]
fn two_spellings_of_one_word_take_one_row() {
    let t = table();
    let all = every_offer(&t, &["bàn"], "t");
    assert!(all.len() > 3, "{all:?}");
    let pairs = [(all[2].as_str(), all[0].as_str())];
    let c = Completer::new(&t).with_twins(&t, &pairs);
    let offered = c.complete(&t, &["bàn"], "t", "t", 3, ToneStyle::New);
    // The better of the two stays, and the next word fills the box.
    assert_eq!(offered, [0, 1, 3].map(|i| all[i].clone()));
}

#[test]
fn a_word_keeps_the_first_pair_it_is_given() {
    let t = table();
    let all = every_offer(&t, &["bàn"], "t");
    let [a, b, c] = [0, 1, 2].map(|i| all[i].as_str());
    let completer = Completer::new(&t)
        .with_twins(&t, &[(a, b), (a, c)])
        .with_twins(&t, &[(b, c)]);
    let offered = completer.complete(&t, &["bàn"], "t", "t", 3, ToneStyle::New);
    assert_eq!(offered, [0, 2, 3].map(|i| all[i].clone()));
}

#[test]
fn asking_for_every_word_with_pairs_gives_every_word_but_one() {
    let t = table();
    let all = every_offer(&t, &["bàn"], "t");
    let c = Completer::new(&t).with_twins(&t, &[(&all[0], &all[1])]);
    for n in [usize::MAX, usize::MAX / 2 + 1] {
        let offered = c.complete(&t, &["bàn"], "t", "t", n, ToneStyle::New);
        assert_eq!(offered.len(), all.len() - 1);
    }
}

#[test]
fn without_spelling_pairs_nothing_changes() {
    let t = table();
    let c = Completer::new(&t).with_twins(&t, &[]);
    for typed in ["t", "p", "g", "kh"] {
        let offered = c.complete(&t, &["bàn"], typed, typed, 3, ToneStyle::New);
        let all = every_offer(&t, &["bàn"], typed);
        assert_eq!(offered, all[..all.len().min(3)]);
    }
}

/// First letters with enough words on offer after `bàn` to fill the box and have some left.
fn crowded_letters() -> Vec<String> {
    let t = table();
    let letters: Vec<String> = ('a'..='z')
        .map(String::from)
        .filter(|l| every_offer(&t, &["bàn"], l).len() > 4)
        .collect();
    assert!(letters.len() > 1, "{letters:?}");
    letters
}

proptest! {
    #[test]
    fn spelling_pairs_leave_the_first_of_each_pair_and_a_full_box(
        order in any::<u64>(),
        letter in prop::sample::select(crowded_letters()),
        n in 2usize..5,
        paired in 0usize..12,
    ) {
        let t = table();
        let all = every_offer(&t, &["bàn"], &letter);
        // The first two words make a pair, so one always goes; any pairing of the rest will do.
        let mut words: Vec<&str> = all[2..].iter().map(String::as_str).collect();
        words.sort_by_key(|w| w.bytes().fold(order, |h, b| h.rotate_left(5) ^ u64::from(b)));
        let rest = words.iter().copied().zip(words.iter().copied().skip(1)).step_by(2).take(paired);
        let pairs: Vec<(&str, &str)> = std::iter::once((all[0].as_str(), all[1].as_str()))
            .chain(rest)
            .collect();
        let mut left: Vec<&String> = Vec::new();
        for word in &all {
            let twin = pairs.iter().find_map(|&(a, b)| match word.as_str() {
                w if w == a => Some(b),
                w if w == b => Some(a),
                _ => None,
            });
            if !left.iter().any(|w| Some(w.as_str()) == twin) {
                left.push(word);
            }
        }
        left.truncate(n);
        let c = Completer::new(&t).with_twins(&t, &pairs);
        let offered = c.complete(&t, &["bàn"], &letter, &letter, n, ToneStyle::New);
        prop_assert_eq!(offered.iter().collect::<Vec<_>>(), left);
    }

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
        let weight = c.prefix_weight(&t, None, &context, &typed, &keys);
        let word = c.word_weight(&t, None, &context, &typed);
        if !keys.is_empty() {
            prop_assert!((0.0..=weight).contains(&word), "{word} {weight}");
        }
        if let Some(share) = c.raw_share(&t, &context, &typed, &keys) {
            prop_assert!((0.0..=1.0).contains(&share), "{share}");
            prop_assert!(weight > 0.0, "{weight}");
        } else {
            prop_assert_eq!(weight, 0.0);
        }
        for w in &got {
            let long = w.chars().count() > typed.chars().count() || w.len() > keys.len();
            prop_assert!(long, "{w} after {typed}/{keys}");
        }
    }
}

/// Words of the fixture, words it lacks and a word nothing learns.
const WORDS: [&str; 11] = [
    "bàn", "phím", "nhà", "bạn", "zalo", "zara", "zama", "chatgpt", "codex", "coda", "qwerty",
];

fn learn(p: &mut Personal, run: &[&str], times: u64) {
    let run: Vec<Option<&str>> = run.iter().map(|w| Some(*w)).collect();
    for _ in 0..times {
        p.learn(&run);
    }
}

#[test]
fn a_learned_word_the_table_lacks_is_offered_once_learned_often_enough() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    let new = "phở".to_string();
    learn(&mut p, &["bàn", "phở"], MIN_LEARNED_COUNT - 1);
    let after = |p: &Personal| c.complete_learned(p, &["bàn"], "p", "p", 3, ToneStyle::New);
    assert!(!after(&p).contains(&new));
    learn(&mut p, &["bàn", "phở"], 1);
    assert_eq!(after(&p)[0], new);
    // It is offered without the context too, by its own count.
    assert!(
        c.complete_learned(&p, &[], "ph", "ph", 3, ToneStyle::New)
            .contains(&new)
    );
    // The table alone still does not offer it.
    assert!(
        !c.complete(&t, &["bàn"], "p", "p", 3, ToneStyle::New)
            .contains(&new)
    );
}

#[test]
fn a_learned_word_follows_a_learned_word() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    learn(&mut p, &["chatgpt", "codex"], MIN_LEARNED_COUNT);
    assert_eq!(
        c.complete_learned(&p, &["chatgpt"], "co", "co", 1, ToneStyle::New),
        ["codex"]
    );
    assert_eq!(
        c.complete_learned(&p, &["Chatgpt"], "Co", "Co", 1, ToneStyle::New),
        ["Codex"]
    );
}

#[test]
fn a_saved_dictionary_offers_the_same_after_loading() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    learn(&mut p, &["bàn", "phở", "chatgpt"], MIN_LEARNED_COUNT);
    let mut file = Vec::new();
    p.save(&mut file).unwrap();
    let loaded = Personal::load(&t, file.as_slice()).unwrap();
    for (context, typed) in [
        (vec!["bàn"], "p"),
        (vec!["bàn", "phở"], "ch"),
        (vec![], "c"),
    ] {
        let offered = c.complete_learned(&p, &context, typed, typed, 3, ToneStyle::New);
        assert!(!offered.is_empty(), "{context:?} {typed}");
        assert_eq!(
            c.complete_learned(&loaded, &context, typed, typed, 3, ToneStyle::New),
            offered
        );
    }
}

#[test]
fn learned_words_the_table_lacks_rank_by_their_own_counts() {
    let t = table();
    let c = Completer::new(&t);
    let after = |p: &Personal| c.complete_learned(p, &["bàn"], "z", "z", 3, ToneStyle::New);

    let mut p = Personal::new(&t);
    learn(&mut p, &["bàn", "zalo"], MIN_LEARNED_COUNT);
    learn(&mut p, &["bàn", "zara"], 100);
    assert_eq!(after(&p), ["zara", "zalo"]);

    // A word learned somewhere else does not pass for one learned after this context.
    let mut p = Personal::new(&t);
    learn(&mut p, &["phím", "zalo"], MIN_LEARNED_COUNT);
    learn(&mut p, &["bàn", "zara"], MIN_LEARNED_COUNT);
    assert_eq!(after(&p), ["zara", "zalo"]);
}

#[test]
fn learned_words_with_equal_counts_keep_their_order_after_loading() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    learn(&mut p, &["bàn", "zara"], MIN_LEARNED_COUNT);
    learn(&mut p, &["bàn", "zalo"], MIN_LEARNED_COUNT);
    let mut file = Vec::new();
    p.save(&mut file).unwrap();
    let loaded = Personal::load(&t, file.as_slice()).unwrap();
    for context in [vec!["bàn"], vec![]] {
        let offered = c.complete_learned(&p, &context, "z", "z", 3, ToneStyle::New);
        assert_eq!(offered.len(), 2, "{context:?}");
        assert_eq!(
            c.complete_learned(&loaded, &context, "z", "z", 3, ToneStyle::New),
            offered,
            "{context:?}"
        );
    }
}

#[test]
fn asking_for_fewer_words_gives_the_first_of_more() {
    let t = table();
    let c = Completer::new(&t);
    let first = |p: &Personal, context: &[&str], n| {
        c.complete_learned(p, context, "z", "z", n, ToneStyle::New)[0].clone()
    };

    // A word learned after one unknown word scores after any unknown word.
    let mut p = Personal::new(&t);
    learn(&mut p, &["chatgpt", "zara"], MIN_LEARNED_COUNT);
    learn(&mut p, &["zalo"], MIN_LEARNED_COUNT + 1);
    assert_eq!(first(&p, &["qwerty"], 1), first(&p, &["qwerty"], 2));

    // Counts too small to tell two words apart when scored.
    let mut p = Personal::new(&t);
    learn(&mut p, &["nhà"], 10_000);
    learn(&mut p, &["zalo"], MIN_LEARNED_COUNT);
    learn(&mut p, &["zara"], MIN_LEARNED_COUNT + 1);
    assert_eq!(first(&p, &["phím"], 1), first(&p, &["phím"], 2));

    // Counts that differ and still give one score.
    let first = |p: &Personal, n| {
        c.complete_learned(p, &["qwerty"], "g", "g", n, ToneStyle::New)[0].clone()
    };
    let mut p = Personal::new(&t);
    learn(&mut p, &["gõ"], 24);
    learn(&mut p, &["gaza"], 47);
    learn(&mut p, &["nhà"], 125);
    assert_eq!(first(&p, 1), first(&p, 2));
}

#[test]
fn learned_words_shaped_unlike_a_word_are_not_offered() {
    let t = table();
    let c = Completer::new(&t);
    let mut p = Personal::new(&t);
    learn(&mut p, &["bàn", "pkjd"], 10);
    learn(&mut p, &["bàn", "p2p"], 10);
    let offered = c.complete_learned(&p, &["bàn"], "p", "p", 5, ToneStyle::New);
    assert!(
        offered.iter().all(|w| w != "pkjd" && w != "p2p"),
        "{offered:?}"
    );
}

#[test]
fn learned_counts_reorder_the_words_of_the_table() {
    let t = table();
    let c = Completer::new(&t);
    let after = ["chúc", "anh"];
    assert_eq!(
        c.complete(&t, &after, "k", "k", 1, ToneStyle::New),
        ["khoẻ"]
    );
    let other = c
        .complete(&t, &[], "k", "k", 5, ToneStyle::New)
        .into_iter()
        .find(|w| w != "khoẻ")
        .expect("the fixture has another word starting with k");
    let mut p = Personal::new(&t);
    learn(&mut p, &["chúc", "anh", &other], 5);
    assert_eq!(
        c.complete_learned(&p, &after, "k", "k", 1, ToneStyle::New),
        [other]
    );
}

#[test]
fn a_rule_hides_words_of_the_table_until_they_are_learned() {
    let t = table();
    let c = Completer::with_rule(&t, |new, _| new != "phím", |_, _| true);
    let mut p = Personal::new(&t);
    let after = |p: &Personal| c.complete_learned(p, &["bàn"], "p", "p", 3, ToneStyle::New);
    let word = "phím".to_string();
    assert!(
        !c.complete(&t, &["bàn"], "p", "p", 3, ToneStyle::New)
            .contains(&word)
    );
    learn(&mut p, &["bàn", "phím"], MIN_LEARNED_COUNT - 1);
    assert!(!after(&p).contains(&word));
    learn(&mut p, &["bàn", "phím"], 1);
    assert_eq!(after(&p)[0], word);
    let mut file = Vec::new();
    p.save(&mut file).unwrap();
    assert_eq!(
        after(&Personal::load(&t, file.as_slice()).unwrap())[0],
        word
    );
}

#[test]
fn a_rule_can_hide_words_however_often_they_are_learned() {
    let t = table();
    // `phớ` is a word the table lacks, `phím` one it has.
    let c = Completer::with_rule(&t, |new, _| new != "phím", |new, _| new == "phở");
    let mut p = Personal::new(&t);
    learn(&mut p, &["bàn", "phím"], 2 * MIN_LEARNED_COUNT);
    learn(&mut p, &["bàn", "phớ"], 2 * MIN_LEARNED_COUNT);
    learn(&mut p, &["bàn", "phở"], MIN_LEARNED_COUNT);
    let got = c.complete_learned(&p, &["bàn"], "ph", "ph", 10, ToneStyle::New);
    assert!(got.contains(&"phở".to_string()), "{got:?}");
    assert!(!got.contains(&"phớ".to_string()), "{got:?}");
    assert!(!got.contains(&"phím".to_string()), "{got:?}");
}

#[test]
fn a_rule_is_asked_about_both_tone_placements() {
    let t = table();
    let after = ["chúc", "anh"];
    let c = Completer::with_rule(&t, |_, old| old == "khỏe", |_, _| false);
    assert_eq!(
        c.complete(&t, &after, "k", "k", 3, ToneStyle::New),
        ["khoẻ"]
    );
    let c = Completer::with_rule(&t, |new, _| new == "khoẻ", |_, _| false);
    assert_eq!(
        c.complete(&t, &after, "k", "k", 3, ToneStyle::Old),
        ["khỏe"]
    );
    // The table lacks `xoè`.
    let mut p = Personal::new(&t);
    learn(&mut p, &["bàn", "xoè"], MIN_LEARNED_COUNT);
    for (form, rule) in [("xoè", 0), ("xòe", 1)] {
        let c = Completer::with_rule(&t, |_, _| false, move |new, old| [new, old][rule] == form);
        assert_eq!(
            c.complete_learned(&p, &["bàn"], "x", "x", 3, ToneStyle::New),
            ["xoè"]
        );
    }
}

#[test]
fn a_rule_is_asked_once_about_a_learned_word() {
    let t = table();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    let c = Completer::with_rule(
        &t,
        |new, _| new != "phím",
        move |new, _| {
            log.lock().unwrap().push(new.to_string());
            false
        },
    );
    let mut p = Personal::new(&t);
    // `phím` follows `bàn` in the table and in what was learned, and starts with the letters typed.
    learn(&mut p, &["bàn", "phím"], MIN_LEARNED_COUNT);
    c.complete_learned(&p, &["bàn"], "ph", "ph", 10, ToneStyle::New);
    assert_eq!(*asked.lock().unwrap(), ["phím"]);
}

#[test]
fn a_rule_changes_only_what_is_offered() {
    let t = table();
    let all = Completer::new(&t);
    let none = Completer::with_rule(&t, |_, _| false, |_, _| false);
    // `phím` follows `bàn` in the table; no word starting with `k` does.
    for typed in ["p", "k"] {
        let offered = |c: &Completer| c.complete(&t, &["bàn"], typed, typed, 3, ToneStyle::New);
        assert!(!offered(&all).is_empty(), "{typed}");
        assert!(offered(&none).is_empty(), "{typed}");
    }
    for (typed, keys) in [("phí", "phis"), ("gõ", "gox"), ("kho", "kho")] {
        let share = all.raw_share(&t, &["bàn"], typed, keys);
        assert!(share.is_some(), "{typed}");
        assert_eq!(none.raw_share(&t, &["bàn"], typed, keys), share, "{typed}");
    }
    assert_eq!(none.follower(&t, &["chúc"], "anh"), None);
}

proptest! {
    #[test]
    fn an_empty_dictionary_offers_what_the_table_offers(
        context in prop::collection::vec("[a-zà-ỹđ]{0,6}", 0..4),
        typed in "[a-zA-Zà-ỹđĐ]{0,4}",
        keys in "[a-zA-Z]{0,5}",
        n in 0usize..5,
    ) {
        let t = table();
        let c = Completer::new(&t);
        let p = Personal::new(&t);
        let context: Vec<&str> = context.iter().map(String::as_str).collect();
        prop_assert_eq!(
            c.complete_learned(&p, &context, &typed, &keys, n, ToneStyle::New),
            c.complete(&t, &context, &typed, &keys, n, ToneStyle::New)
        );
    }

    #[test]
    fn learned_offers_grow_from_the_typed_text(
        runs in prop::collection::vec(prop::collection::vec("[a-zà-ỹđ]{1,6}", 1..4), 0..6),
        context in prop::collection::vec("[a-zà-ỹđ]{0,6}", 0..3),
        typed in "[a-zà-ỹđ]{0,3}",
        n in 0usize..5,
    ) {
        let t = table();
        let c = Completer::new(&t);
        let mut p = Personal::new(&t);
        for run in &runs {
            let run: Vec<&str> = run.iter().map(String::as_str).collect();
            learn(&mut p, &run, MIN_LEARNED_COUNT);
        }
        let context: Vec<&str> = context.iter().map(String::as_str).collect();
        let got = c.complete_learned(&p, &context, &typed, &typed, n, ToneStyle::New);
        prop_assert!(got.len() <= n);
        for w in &got {
            prop_assert!(w.chars().count() > typed.chars().count(), "{w} after {typed}");
        }
    }

    #[test]
    fn a_rule_leaves_the_words_it_shows_in_order(
        hidden in prop::collection::hash_set(0usize..6, 0..5),
        runs in prop::collection::vec(prop::sample::select(WORDS.to_vec()), 0..6),
        context in prop::collection::vec(prop::sample::select(WORDS.to_vec()), 0..3),
        typed in prop::sample::select(vec!["b", "c", "k", "n", "p", "t", "z"]),
        n in 1usize..4,
    ) {
        let t = table();
        let mut p = Personal::new(&t);
        learn(&mut p, &runs, MIN_LEARNED_COUNT);
        let offered = |c: &Completer, n| {
            c.complete_learned(&p, &context, typed, typed, n, ToneStyle::New)
        };
        let all = offered(&Completer::new(&t), 1000);
        let hidden: Vec<String> = hidden.iter().filter_map(|&i| all.get(i).cloned()).collect();
        let turned_down = hidden.clone();
        let c = Completer::with_rule(
            &t,
            |new, _| !hidden.iter().any(|h| h == new),
            move |new, _| !turned_down.iter().any(|h| h == new),
        );
        let left: Vec<String> = all.into_iter().filter(|w| !hidden.contains(w)).take(n).collect();
        prop_assert_eq!(offered(&c, n), left);
    }

    #[test]
    fn fewer_learned_offers_are_the_first_of_more(
        runs in prop::collection::vec(
            (prop::collection::vec(prop::sample::select(WORDS.to_vec()), 1..4), 1u64..6),
            0..8,
        ),
        context in prop::collection::vec(prop::sample::select(WORDS.to_vec()), 0..3),
        typed in prop::sample::select(vec!["z", "za", "c", "co", "p", "n", "b"]),
    ) {
        let t = table();
        let c = Completer::new(&t);
        let mut p = Personal::new(&t);
        for (run, times) in &runs {
            learn(&mut p, run, *times);
        }
        let all = c.complete_learned(&p, &context, typed, typed, 4, ToneStyle::New);
        for n in 1..4 {
            let got = c.complete_learned(&p, &context, typed, typed, n, ToneStyle::New);
            prop_assert_eq!(&got[..], &all[..n.min(all.len())], "n = {}", n);
        }
    }
}

#[test]
fn a_boost_that_is_not_finite_counts_as_none() {
    let t = table();
    let c = Completer::new(&t);
    let p = Personal::new(&t);
    let plain = c.complete_learned(&p, &[], "c", "c", 3, ToneStyle::New);
    let second = plain[1].clone();
    for boost in [0.0, f64::NAN, f64::INFINITY] {
        let lift = |w: &str| if w == second { boost } else { 0.0 };
        assert_eq!(
            c.complete_boosted(&p, &[], "c", "c", 3, ToneStyle::New, &lift),
            plain,
            "{boost}"
        );
    }
}

#[test]
fn a_boost_lifts_a_word_its_count_leaves_out() {
    let t = table();
    let c = Completer::new(&t);
    let p = Personal::new(&t);
    // After bàn, chúc is fourth of the words that score by their count alone.
    let plain = c.complete_learned(&p, &["bàn"], "c", "c", 1, ToneStyle::New);
    assert_ne!(plain, ["chúc"]);
    let lift = |w: &str| if w == "chúc" { 50.0 } else { 0.0 };
    assert_eq!(
        c.complete_boosted(&p, &["bàn"], "c", "c", 1, ToneStyle::New, &lift),
        ["chúc"]
    );
}

#[test]
fn a_boost_keyed_by_stored_spelling_reaches_the_word_offered() {
    let t = table();
    let c = Completer::new(&t);
    let p = Personal::new(&t);
    let plain = c.complete_learned(&p, &[], "h", "h", 2, ToneStyle::Old);
    assert_eq!(plain, ["hòa", "hà"]);
    // Every word but Hòa is lifted, so Hòa drops only if its lift is looked up by its stored spelling.
    let kept = timsen::stored_spelling("Hòa");
    let lift = |w: &str| if w == kept { 0.0 } else { 50.0 };
    let boosted = c.complete_boosted(&p, &[], "h", "h", 2, ToneStyle::Old, &lift);
    assert_eq!(boosted, ["hà", "hòa"]);
}
