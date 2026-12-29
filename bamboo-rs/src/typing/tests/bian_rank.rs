// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

//! How likely each key is next in BiAn, for a touch between two keys.

use super::bian_words::{type_into, typing};
use super::store::{TempDir, open};
use super::*;

fn scores(t: &mut Typing, typed: &str, tried: &str) -> Vec<f64> {
    type_into(t, &mut String::new(), typed);
    let before = t.preedit().to_owned();
    let tried: Vec<Key> = tried.chars().map(key_of).collect();
    let scores = t.rank_keys(&tried, true);
    assert_eq!(t.preedit(), before, "trying keys types nothing");
    scores
}

#[test]
fn weighs_the_words_each_key_goes_on_to() {
    let dir = TempDir::new("bian-rank");
    let store = open(&dir.learned());
    let rank = |typed: &str, tried: &str| scores(&mut typing(&store, |_| {}), typed, tried);
    // `vv` is viê, on the way to việt, and `vc` begins no word.
    let [viet, none] = rank("v", "vc")[..] else {
        panic!()
    };
    assert!(viet > 0.0 && none == 0.0, "{viet} {none}");
    // After việt, nam is likelier than nan.
    let [nam, nan] = rank("vvtjna", "mn")[..] else {
        panic!()
    };
    assert!(nam > 10.0 * nan, "{nam} {nan}");
    // The key that ends the word is weighed by the word it makes: nam, not nám or nảm.
    let [space, sac, hoi] = rank("vvtjnam", " sr")[..] else {
        panic!()
    };
    assert!(space > 10.0 * sac && sac >= hoi, "{space} {sac} {hoi}");
}

#[test]
fn case_changes_no_score() {
    let dir = TempDir::new("bian-rank-case");
    let store = open(&dir.learned());
    let rank = |typed: &str, tried: &str| scores(&mut typing(&store, |_| {}), typed, tried);
    assert_eq!(rank("vvtjNA", "MN"), rank("vvtjna", "mn"));
}

#[test]
fn follows_the_level_and_the_layout() {
    let dir = TempDir::new("bian-rank-rules");
    let store = open(&dir.learned());
    // Một is `ml` in one layout and `mk` in the other.
    for (layout, o, other) in [(BianLayout::Standard, 0, 1), (BianLayout::ShortReach, 1, 0)] {
        let mut t = typing(&store, |s| s.bian_layout = layout);
        let scores = scores(&mut t, "m", "lk");
        assert!(scores[o] > scores[other], "{layout:?} {scores:?}");
    }
}

#[test]
fn says_nothing_without_bian_keys_to_weigh() {
    let dir = TempDir::new("bian-rank-none");
    let store = open(&dir.learned());
    for typed in ["", "vvtj", "vvtj."] {
        let scores = scores(&mut typing(&store, |_| {}), typed, "nk ");
        assert_eq!(scores, [0.0; 3], "{typed:?}");
    }
    let mut t = typing(&store, |_| {});
    t.set_store(None);
    assert_eq!(scores(&mut t, "v", "vc"), [0.0; 2], "no store");
}

#[test]
fn counts_learned_words_only_where_allowed() {
    let dir = TempDir::new("bian-rank-learned");
    let store = open(&dir.learned());
    store.set_learning(true);
    let mut t = typing(&store, |_| {});
    let tried = [key_of('n'), key_of('m')];
    type_into(&mut t, &mut String::new(), "vvtjna");
    let table_only = t.rank_keys(&tried, false);
    for _ in 0..8 {
        let mut t = typing(&store, |_| {});
        type_into(&mut t, &mut String::new(), "vvtjnan.klg ");
    }
    let mut t = typing(&store, |_| {});
    type_into(&mut t, &mut String::new(), "vvtjna");
    assert_eq!(t.rank_keys(&tried, false), table_only);
    assert!(t.rank_keys(&tried, true)[0] > 2.0 * table_only[0]);
    let mut t = typing(&store, |_| {});
    t.set_private();
    type_into(&mut t, &mut String::new(), "vvtjna");
    assert_eq!(t.rank_keys(&tried, true), table_only);
}

#[test]
fn weighs_keys_with_the_box_off() {
    let dir = TempDir::new("bian-rank-box");
    let store = open(&dir.learned());
    let shown = scores(&mut typing(&store, |_| {}), "vvtjna", "mn");
    let mut t = typing(&store, |s| s.bian_offers_words = false);
    t.set_suggesting(false);
    assert_eq!(scores(&mut t, "vvtjna", "mn"), shown);
}
