// SPDX-FileCopyrightText: 2026 Ngó Sen contributors
//
// SPDX-License-Identifier: LGPL-2.1-or-later

use super::*;

const ENGLISH: &str = include_str!("../../../data/english-common.txt");
const KEEP: &str = include_str!("../../../data/keep-words.txt");

/// `⌫` stands for Backspace and `⏎` for Enter.
fn key_of(c: char) -> Key {
    match c {
        '⌫' => Key::Backspace,
        '⏎' => Key::Enter,
        c => Key::Char(c),
    }
}

/// Types `keys` and returns the text they committed.
fn typed(t: &mut Typing, keys: &str) -> String {
    let mut out = String::new();
    for c in keys.chars() {
        t.key(key_of(c));
        out += &t.take_commit();
    }
    out
}

fn typing(settings: Settings) -> Typing {
    Typing::new(&settings, &Lists::new(ENGLISH, KEEP))
}

fn telex() -> Typing {
    typing(Settings::default())
}

fn preferring_english() -> Settings {
    Settings {
        prefers_english: true,
        ..Settings::default()
    }
}

/// Syllables of the older spelling list, which users who edited the dictionary keep a copy of.
const OLDER_SYLLABLES: &str = "pẻ\ntẻm\nỏe\nzô\nẻh";

/// What `word` and a Space commit when its keys are not read as a listed English word.
fn composed(lists: &Lists, word: &str) -> String {
    composed_before(lists, word, ' ')
}

/// Enter keeps the start of a listed syllable, such as the `dổ` of `door`, which Space gives back
/// as typed.
fn composed_before(lists: &Lists, word: &str, end: char) -> String {
    let mut t = Typing::new(&Settings::default(), lists);
    t.engine.syllable_meant = true;
    let committed = typed(&mut t, &format!("{word}{end}"));
    (committed + t.preedit()).trim_end().to_string()
}

/// What `word` and a Space commit with teencode mode on or off.
fn shown_in_teencode(lists: &Lists, word: &str, teencode: bool) -> String {
    let settings = Settings {
        teencode,
        ..preferring_english()
    };
    typed(&mut Typing::new(&settings, lists), &format!("{word} "))
}

#[test]
fn english_over_syllables_lists_words_that_would_get_marks() {
    let list = include_str!("../engine/english-over-syllables.txt");
    let words: Vec<&str> = list.lines().collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    let lists = Lists::new(ENGLISH, KEEP);
    let older = lists.with_dictionary_edits(OLDER_SYLLABLES, "");
    for word in words {
        let mut t = Typing::new(&preferring_english(), &lists);
        assert_eq!(typed(&mut t, &format!("{word} ")), format!("{word} "));
        assert!(
            !composed_before(&older, word, '⏎').is_ascii(),
            "{word} gets no marks anyway"
        );
    }
}

#[test]
fn english_after_english_lists_other_words_that_would_get_marks() {
    let over = include_str!("../engine/english-over-syllables.txt");
    let list = include_str!("../engine/english-after-english.txt");
    let words: Vec<&str> = list.lines().collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    let lists = Lists::new(ENGLISH, KEEP);
    for word in words {
        assert!(!over.lines().any(|listed| listed == word), "{word}");
        assert!(
            !composed_before(&lists, word, '⏎').is_ascii(),
            "{word} gets no marks anyway"
        );
    }
    let sure: Vec<&str> = include_str!("../engine/english-sure.txt").lines().collect();
    assert!(sure.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    let doubled = include_str!("../engine/english-words-doubled.txt");
    let doubled: Vec<&str> = doubled.lines().collect();
    assert!(doubled.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    for word in doubled {
        let mut t = Typing::new(&Settings::default(), &lists);
        assert_eq!(typed(&mut t, &format!("{word} ")), format!("{word} "));
    }
}

#[test]
fn names_over_syllables_stay_with_a_capital_inside_a_sentence() {
    let over = include_str!("../engine/english-over-syllables.txt");
    let names: Vec<&str> = include_str!("../engine/names-over-syllables.txt")
        .lines()
        .collect();
    assert!(names.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    let lists = Lists::new(ENGLISH, KEEP);
    for name in names {
        assert!(!over.lines().any(|listed| listed == name), "{name}");
        assert!(
            !composed_before(&lists, name, '⏎').is_ascii(),
            "{name} gets no marks anyway"
        );
        let capitalized = name[..1].to_uppercase() + &name[1..];
        let mut t = Typing::new(&Settings::default(), &lists);
        let keys = format!("anh {capitalized} ");
        assert_eq!(typed(&mut t, &keys), keys);
    }
}

#[test]
fn a_capital_marks_a_name_only_where_the_keyboard_adds_none() {
    for (keys, text) in [
        ("gawpj Mary ", "gặp Mary "),
        ("gawpj mary ", "gặp mảy "),
        ("Mary ", "Mảy "),
        ("xong. Bar ", "xong. Bả "),
        ("xong, Bar ", "xong, Bar "),
        ("sao Mars ", "sao Má "),
    ] {
        assert_eq!(typed(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn backspace_in_a_kept_name_deletes_only_its_last_letter() {
    let lists = Lists::new(ENGLISH, KEEP);
    for name in include_str!("../engine/names-over-syllables.txt").lines() {
        let capitalized = name[..1].to_uppercase() + &name[1..];
        let mut t = Typing::new(&Settings::default(), &lists);
        typed(&mut t, &format!("anh {capitalized}"));
        for left in (1..name.len()).rev() {
            t.key(Key::Backspace);
            assert_eq!(t.preedit(), &capitalized[..left], "{capitalized}");
        }
    }
}

#[test]
fn a_name_typed_after_erasing_needs_its_sentence_still_open() {
    for (keys, text) in [
        // Only the word being typed was erased.
        ("anh Mray⌫⌫⌫⌫Mary ", "anh Mary "),
        ("xong. a ⌫⌫Bar ", "xong. a Bả "),
    ] {
        assert_eq!(typed(&mut telex(), keys), text, "{keys}");
    }
    // The field may still show the text from before the full stop.
    let mut t = telex();
    typed(&mut t, "xong. ");
    t.note_text_before("xong");
    assert_eq!(typed(&mut t, "Bar "), "Bả ");
    let mut t = telex();
    typed(&mut t, "xong. anh a ⌫⌫");
    t.note_text_before("xong. anh ");
    assert_eq!(typed(&mut t, "Mary "), "Mary ");
}

#[test]
fn backspace_after_a_doubled_key_shows_what_is_committed() {
    for keys in [
        "viruss⌫",
        "honorr⌫",
        "resett⌫",
        "tipss⌫",
        "visaa⌫",
        "listt⌫",
        "iss⌫",
        "doort⌫",
    ] {
        let mut t = telex();
        typed(&mut t, keys);
        let shown = t.preedit().to_string();
        assert_eq!(typed(&mut t, " "), shown + " ", "{keys}");
    }
}

#[test]
fn words_vietnamese_text_borrows_stay_in_lower_case() {
    for keys in [
        "honor ",
        "Honor ",
        "con virus ",
        "reset ",
        "sense ",
        "visa ",
    ] {
        assert_eq!(typed(&mut telex(), keys), keys);
    }
    assert_eq!(typed(&mut telex(), "hoonr heenr "), "hổn hển ");
}

#[test]
fn backspace_after_a_doubled_last_key_leaves_the_english_word() {
    for (keys, text) in [
        ("honorr⌫ ", "honor "),
        ("honorr⌫s ", "honors "),
        ("Honorr⌫ ", "Honor "),
        // The t is no mark key, so it was one too many after hót.
        ("hostt⌫ ", "hót "),
        ("listt⌫ ", "lít "),
        // A word kept before the key too many is kept again.
        ("pestt⌫ ", "pest "),
        ("doort⌫ ", "door "),
        ("anh Maryt⌫ ", "anh Mary "),
        ("hosst ", "host "),
    ] {
        assert_eq!(typed(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn an_apostrophe_gives_back_the_english_word_before_it() {
    for (keys, text) in [
        ("didn't ", "didn't "),
        ("Isn't ", "Isn't "),
        ("hasn't ", "hasn't "),
        ("There's ", "There's "),
        ("anh there're ", "anh there're "),
        ("must've ", "must've "),
        // Without the apostrophe, and in a quote, the syllable stands.
        ("there ", "thể "),
        ("'khos there' ", "'khó thể' "),
        ("anh 'khos there', ", "anh 'khó thể', "),
        ("'it's khos there' ", "'it's khó thể' "),
    ] {
        assert_eq!(typed(&mut telex(), keys), text, "{keys}");
    }
}

#[test]
fn a_syllable_stays_in_a_quote_whose_end_was_erased() {
    // The app erases the quote, so the text committed here still has it.
    let committed = typed(&mut telex(), "'khos'⌫ there' ");
    assert_eq!(committed, "'khó' thể' ");
}

#[test]
fn a_macro_goes_before_the_english_word_at_an_apostrophe() {
    let mut t = telex();
    t.set_macros(Some(&Macros::new([("must", "macro-must")], false)));
    assert_eq!(typed(&mut t, "you must' "), "you macro-must' ");
}

// Prints the syllable each word in NGOSEN_WORDS composes and how often the shipped table counts
// it and the word as spelled, then the same for the syllable Enter keeps, for misc/gen-english-over-syllables.py.
#[test]
#[ignore = "generator input, not a check"]
fn print_syllable_counts() {
    let table = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/diacritics.timsen");
    let table = timsen::Table::open(table).unwrap();
    let lists = Lists::new(ENGLISH, KEEP);
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    for word in std::fs::read_to_string(path).unwrap().lines() {
        let syllable = composed(&lists, word);
        let at_enter = composed_before(&lists, word, '⏎');
        let count = |w: &str| table.count(w);
        println!(
            "SYLLABLE\t{word}\t{syllable}\t{}\t{}\t{at_enter}\t{}",
            count(&syllable),
            count(word),
            count(&at_enter)
        );
    }
}

// Prints the words in NGOSEN_WORDS that Space would shorten if they were not kept, for
// misc/gen-english-over-syllables.py.
#[test]
#[ignore = "generator input, not a check"]
fn print_shortened_kept_words() {
    let lists = Lists::new(ENGLISH, "");
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    for word in std::fs::read_to_string(path).unwrap().lines() {
        println!("SHORTENED\t{word}\t{}", composed(&lists, word));
    }
}

#[test]
fn a_doubled_tone_key_gives_the_common_word_over_a_rare_kept_one() {
    let list = include_str!("../engine/kept-words-undoubled.txt");
    let words: Vec<&str> = list.lines().collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    let lists = Lists::new(ENGLISH, KEEP);
    let spaced = |lists: &Lists, keys: &str| {
        typed(
            &mut Typing::new(&Settings::default(), lists),
            &format!("{keys} "),
        )
    };
    for word in words {
        let shown = spaced(&lists, word);
        assert_eq!(
            shown.trim_end().len() + 1,
            word.len(),
            "{word} gave {shown}"
        );
        let own = lists.with_kept_words(word);
        assert_eq!(spaced(&own, word), format!("{word} "), "added by the user");
    }
    for (keys, text) in [
        ("casse", "case "),
        ("Casse", "Case "),
        ("bussy", "busy "),
        ("causse", "cause "),
        ("losser", "loser "),
        ("ressort", "resort "),
        // The shorter word is rare too, or none.
        ("exxon", "exxon "),
        ("parrakeet", "parrakeet "),
        ("purr", "purr "),
        ("xxii", "xxii "),
        ("advisee", "advisee "),
        ("password", "password "),
        ("classes", "classes "),
    ] {
        assert_eq!(spaced(&lists, keys), text, "{keys}");
    }
}

#[test]
fn a_rare_word_the_user_added_or_a_private_field_keeps_a_doubled_tone_key() {
    let lists = Lists::new(ENGLISH, KEEP);
    let mut private = Typing::new(&Settings::default(), &lists);
    private.set_private();
    assert_eq!(typed(&mut private, "casse "), "casse ");

    let spelling = lists.with_dictionary_edits("barre", "");
    let mut t = Typing::new(&Settings::default(), &spelling);
    assert_eq!(typed(&mut t, "barre "), "barre ", "spelling list");

    let dir = store::TempDir::new("doubled-own-word");
    std::fs::write(dir.0.join("my-words"), "ngosen-my-words 1\nbarre\n").unwrap();
    let mine = store::open(&dir.learned());
    mine.load_mine().unwrap();
    let mut t = Typing::new(&Settings::default(), &lists);
    t.set_store(Some(&mine));
    assert_eq!(typed(&mut t, "barre "), "barre ", "Chữ của tôi");
    assert_eq!(typed(&mut t, "casse "), "case ", "not added");
}

#[test]
fn an_address_or_a_name_keeps_a_doubled_tone_key() {
    let lists = Lists::new(ENGLISH, KEEP);
    for keys in ["barre@example", "barre_x", "barre/x", "barre123"] {
        let mut t = Typing::new(&Settings::default(), &lists);
        assert_eq!(typed(&mut t, &format!("{keys} ")), format!("{keys} "));
    }
    let mut t = Typing::new(&Settings::default(), &lists);
    assert_eq!(typed(&mut t, "barre, "), "bare, ");

    for (mark, joins, text) in [
        ('.', true, "barre."),
        (':', true, "barre:"),
        ('.', false, "bare."),
        (':', false, "bare:"),
    ] {
        let mut t = Typing::new(&Settings::default(), &lists);
        let word = typed(&mut t, "barre");
        t.set_dot_joins_words(joins);
        let end = typed(&mut t, &mark.to_string());
        assert_eq!(word + &end, text, "joins: {joins}");
    }
}

// Prints the words in NGOSEN_WORDS that stay as typed until teencode mode is on, for
// misc/gen-english-over-syllables.py.
#[test]
#[ignore = "generator input, not a check"]
fn print_teencode_changes() {
    let lists = Lists::new(ENGLISH, KEEP);
    let path = std::env::var("NGOSEN_WORDS").unwrap();
    for word in std::fs::read_to_string(path).unwrap().lines() {
        let as_typed = format!("{word} ");
        if shown_in_teencode(&lists, word, false) == as_typed
            && shown_in_teencode(&lists, word, true) != as_typed
        {
            println!("TEENCODE\t{word}");
        }
    }
}

#[test]
fn teencode_also_english_lists_words_teencode_would_change() {
    let list = include_str!("../engine/teencode-also-english.txt");
    let words: Vec<&str> = list.lines().collect();
    assert!(words.is_sorted_by(|a, b| a < b), "sorted, no duplicates");
    let lists = Lists::new(ENGLISH, KEEP);
    for word in words {
        assert!(!ENGLISH.lines().any(|listed| listed == word), "{word}");
        let as_typed = format!("{word} ");
        assert_eq!(shown_in_teencode(&lists, word, false), as_typed);
        assert_eq!(shown_in_teencode(&lists, word, true), as_typed);
    }
}

#[test]
fn a_lock_key_gets_the_teencode_word_of_each_listed_name() {
    let lists = Lists::new(ENGLISH, KEEP);
    let settings = Settings {
        teencode: true,
        ..Settings::default()
    };
    for word in include_str!("../engine/teencode-also-english.txt").lines() {
        let mut t = Typing::new(&settings, &lists);
        typed(&mut t, word);
        let composed = t.composed_text();
        assert!(
            !composed.is_empty() && composed != word,
            "{word}: {composed}"
        );
    }
}

#[test]
fn teencode_leaves_plain_words_vietnamese_text_writes() {
    let lists = Lists::new(ENGLISH, KEEP);
    for word in ["axit", "osin", "maroc", "virut", "Axit"] {
        let as_typed = format!("{word} ");
        assert_eq!(shown_in_teencode(&lists, word, true), as_typed);
        assert_eq!(shown_in_teencode(&lists, word, false), as_typed);
    }
    for (keys, end) in [("axit", "."), ("osin", ","), ("virut", "\n")] {
        let settings = Settings {
            teencode: true,
            ..Settings::default()
        };
        let mut t = Typing::new(&settings, &lists);
        assert!(
            typed(&mut t, &format!("{keys}{end}")).starts_with(keys),
            "{keys}"
        );
    }
}

#[test]
fn teencode_leaves_a_word_the_user_added() {
    let shipped = Lists::new(ENGLISH, KEEP);
    let settings = Settings {
        teencode: true,
        ..Settings::default()
    };
    let shown = |lists: &Lists, keys: &str| typed(&mut Typing::new(&settings, lists), keys);
    assert_eq!(shown(&shipped, "vior "), "viỏ ");
    assert_eq!(shown(&shipped, "Vior "), "Viỏ ");
    for lists in [
        shipped.with_dictionary_edits("vior", ""),
        shipped.with_kept_words("vior"),
    ] {
        assert_eq!(shown(&lists, "vior "), "vior ");
        assert_eq!(shown(&lists, "Vior "), "Vior ");
        assert_eq!(shown(&lists, "zos "), "zó ");
    }
}

#[test]
fn telex_keys_compose_and_space_commits() {
    let mut t = telex();
    assert_eq!(typed(&mut t, "Vieejt"), "");
    assert_eq!(t.preedit(), "Việt");
    assert!(t.key(Key::Char(' ')));
    assert_eq!(t.take_commit(), "Việt ");
    assert_eq!(t.preedit(), "");
}

#[test]
fn vni_keys_compose() {
    let settings = Settings {
        input_method: "VNI".to_string(),
        ..Settings::default()
    };
    assert_eq!(typed(&mut typing(settings), "Vie65t Nam "), "Việt Nam ");
}

fn named(input_method: &str) -> Typing {
    typing(Settings {
        input_method: input_method.to_string(),
        ..Settings::default()
    })
}

#[test]
fn keys_that_compose_depend_on_the_input_method() {
    let t = telex();
    assert!(t.composes_with(Key::Char('s')));
    assert!(!t.composes_with(Key::Char('1')));
    assert!(!t.composes_with(Key::Char('\'')));
    assert!(!t.composes_with(Key::Backspace));
    assert!(!t.composes_with(Key::Enter));
    let vni = named("VNI");
    assert!(vni.composes_with(Key::Char('1')));
    assert!(vni.composes_with(Key::Char('5')));
    let viqr = named("VIQR");
    assert!(viqr.composes_with(Key::Char('\'')));
    assert!(!viqr.composes_with(Key::Char('1')));
}

#[test]
fn input_methods_start_with_the_default() {
    assert_eq!(INPUT_METHODS[0], Settings::default().input_method);
    assert!(INPUT_METHODS.contains(&"VNI"));
}

#[test]
fn tone_place_follows_the_setting() {
    assert_eq!(typed(&mut telex(), "hoaf "), "hoà ");
    let new_place = Settings {
        modern_tone_place: false,
        ..Settings::default()
    };
    assert_eq!(typed(&mut typing(new_place), "hoaf "), "hòa ");
}

#[test]
fn punctuation_commits_through_the_engine() {
    assert_eq!(typed(&mut telex(), "chaof, banj."), "chào, bạn.");
}

#[test]
fn english_list_keeps_english_words() {
    assert_eq!(typed(&mut telex(), "juts "), "juts ");
    let bare = Lists::new("", "");
    assert_eq!(
        typed(&mut Typing::new(&Settings::default(), &bare), "juts "),
        "jút "
    );
}

#[test]
fn keep_list_lets_space_drop_an_extra_key() {
    let mut t = telex();
    typed(&mut t, "dduowcjd");
    t.set_drop_kept_tail(true);
    t.key(Key::Char(' '));
    assert_eq!(t.take_commit(), "được ");
    assert_eq!(t.take_dropped_word(), "đượcd");
    assert_eq!(t.take_dropped_word(), "");

    let bare = Lists::new("", "");
    let mut t = Typing::new(&Settings::default(), &bare);
    typed(&mut t, "dduowcjd");
    t.set_drop_kept_tail(true);
    t.key(Key::Char(' '));
    assert_eq!(t.take_commit(), "dduowcjd ");
}

#[test]
fn extra_keys_stay_when_the_user_keeps_them() {
    let ended = |keys: &str, drops_extra_keys| {
        let settings = Settings {
            drops_extra_keys,
            ..Settings::default()
        };
        let mut t = Typing::new(&settings, &Lists::new(ENGLISH, KEEP));
        typed(&mut t, keys);
        t.set_drop_kept_tail(true);
        t.key(Key::Char(' '));
        t.take_commit()
    };
    for (keys, dropped, kept) in [
        ("cos", "có ", "có "),
        ("visd", "ví ", "víd "),
        ("dduowcjd", "được ", "đượcd "),
        ("coongty", "công ty ", "côngty "),
        ("nhuwg", "nhưng ", "nhưg "),
        ("google", "google ", "google "),
    ] {
        assert_eq!(ended(keys, true), dropped, "{keys}");
        assert_eq!(ended(keys, false), kept, "{keys}");
    }
}

#[test]
fn reset_forgets_the_dropped_word() {
    let mut t = telex();
    typed(&mut t, "dduowcjd");
    t.set_drop_kept_tail(true);
    t.key(Key::Char(' '));
    t.reset();
    assert_eq!(t.take_dropped_word(), "");
}

#[test]
fn teencode_follows_the_setting() {
    let on = Settings {
        teencode: true,
        ..Settings::default()
    };
    assert_eq!(typed(&mut typing(on), "zuwowngf "), "zường ");
    assert_eq!(typed(&mut telex(), "zuwowngf "), "zuwowngf ");
}

#[test]
fn w_follows_the_setting() {
    let w2u = |w2u| {
        typing(Settings {
            w2u,
            ..Settings::default()
        })
    };
    assert_eq!(typed(&mut telex(), "nhw w "), "như w ");
    assert_eq!(typed(&mut w2u(W2uMode::Disabled), "nhw "), "nhw ");
    assert_eq!(typed(&mut w2u(W2uMode::Everywhere), "w "), "ư ");
}

#[test]
fn brackets_follow_the_setting() {
    let brackets = |brackets| {
        typing(Settings {
            brackets,
            ..Settings::default()
        })
    };
    assert_eq!(typed(&mut telex(), "t[ "), "t[ ");
    assert_eq!(
        typed(&mut brackets(BracketMode::NonStart), "t[ [ "),
        "tơ [ "
    );
    assert_eq!(typed(&mut brackets(BracketMode::Everywhere), "[ "), "ơ ");
}

#[test]
fn a_bracket_typed_twice_gives_the_bracket_back() {
    let mut wrong = Vec::new();
    for input_method in ["Telex", "VNI", "Telex + VNI"] {
        for (brackets, keys, want) in [
            (BracketMode::Everywhere, "[[ ", "[ "),
            (BracketMode::Everywhere, "]] ", "] "),
            (BracketMode::Everywhere, "{{ ", "{ "),
            (BracketMode::Everywhere, "[{ ", "{ "),
            // It ends the word, as a plain bracket does.
            (BracketMode::Everywhere, "[[la]] ", "[la] "),
            (BracketMode::Everywhere, "[[[ ", "[ơ "),
            (BracketMode::Everywhere, "t[[ ", "t[ "),
            (BracketMode::NonStart, "t[[ ", "t[ "),
            (BracketMode::NonStart, "t]] ", "t] "),
            (BracketMode::NonStart, "m[[an ", "m[an "),
            // Where no word has the vowel, the first shows as typed and the second adds nothing.
            (BracketMode::NonStart, "a[[0]] ", "a[0]] "),
            (BracketMode::Everywhere, "la] ", "la] "),
            // One bracket still types the vowel, and a stray key still leaves the word.
            (BracketMode::NonStart, "[[ ", "[[ "),
            (BracketMode::NonStart, "ch]a ", "chưa "),
            (BracketMode::NonStart, "t[k ", "tơk "),
        ] {
            let mut t = typing(Settings {
                input_method: input_method.to_string(),
                brackets,
                ..Settings::default()
            });
            let text = typed(&mut t, keys);
            if text != want {
                wrong.push((input_method, brackets, keys, text));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_input_method_with_its_own_brackets_keeps_them() {
    for brackets in [BracketMode::Disabled, BracketMode::Everywhere] {
        let mut t = typing(Settings {
            input_method: "Microsoft layout".to_string(),
            brackets,
            ..Settings::default()
        });
        assert_eq!(typed(&mut t, "ng[]] "), "ng[] ");
        t.set_macros(Some(&Macros::new([("ng", "Nguyễn")], true)));
        assert_eq!(typed(&mut t, "ng[[ "), "ng[ ");
    }
}

#[test]
fn backspace_and_enter() {
    let mut t = telex();
    typed(&mut t, "vieejt");
    assert!(t.key(Key::Backspace));
    assert_eq!(t.preedit(), "việ");
    // Enter finishes the word and is left to the caller to send.
    assert!(!t.key(Key::Enter));
    assert_eq!(t.take_commit(), "việ");
    assert_eq!(t.preedit(), "");
}

#[test]
fn digits_stay_in_the_word() {
    let mut t = telex();
    typed(&mut t, "a1");
    assert_eq!(t.preedit(), "a1");
}

#[test]
fn fullwidth_characters_are_no_function_keys() {
    let mut t = telex();
    typed(&mut t, "vieejt");
    // U+FF08 has the value of the BackSpace key.
    t.key(Key::Char('（'));
    assert_ne!(t.preedit(), "việ");
    assert_eq!(t.take_commit(), "việt");
}

#[test]
fn commit_word_reset_rebuild_and_reopen() {
    let mut t = telex();
    typed(&mut t, "vieejt");
    t.commit_word();
    assert_eq!(t.take_commit(), "việt");
    typed(&mut t, "nam");
    t.reset();
    assert_eq!(t.preedit(), "");
    t.rebuild("Người");
    t.key(Key::Char('z'));
    assert_eq!(t.preedit(), "Ngươi");
    t.reset();
    let committed = typed(&mut t, "chaof ");
    assert_eq!(committed, "chào ");
    t.reopen_committed(committed.trim_end());
    assert_eq!(t.preedit(), "chào");
    t.key(Key::Char('s'));
    assert_eq!(t.preedit(), "cháo");
}

#[test]
fn private_field_keeps_extra_keys() {
    let mut t = telex();
    t.set_drop_kept_tail(true);
    t.set_private();
    typed(&mut t, "dduowcjd");
    t.key(Key::Char(' '));
    assert_eq!(t.take_commit(), "đượcd ");
    typed(&mut t, "dduowcjd");
    t.set_drop_kept_tail(true);
    t.key(Key::Char(' '));
    assert_eq!(t.take_commit(), "đượcd ");
}

#[test]
fn private_field_stays_private() {
    let mut t = telex();
    t.set_private();
    assert!(t.engine.private_field);
    assert_eq!(typed(&mut t, "vieejt "), "việt ");
    assert!(t.engine.private_field);
}

/// Key sequences the checks below type; `⌫` is Backspace and `⏎` Enter.
const TELEX: &[&str] = &[
    "Tieengs Vieejt raast hay, tooi ddi hocj luc 7h30. ",
    "Hoaf thuyr DDuwowngf nguowif khoer. ",
    "issue file juts commit push kiss tesst is ist ",
    "dduowcjd khoongd bieetss ",
    "vieejt⌫⌫et nam⌫⌫⌫ ⌫⌫ xin chaof⏎ban ",
    "123 4.5, (abc) \"trichs\" ok! a1 b2c ",
    "zaayj fair ddag wa ",
    "abc（！）vieejt（ ",
];

const VNI: &[&str] = &[
    "Tie61ng Vie65t ra61t hay, to6i d9i ho5c 7h30. ",
    "Hoa2 thuy3 D9u7o7ng2 issue file ",
];

/// Each key through `Typing` and through the C interface with the Linux addon's default options
/// must leave the same text. This checks the wrapper and its defaults, not the C++ shell.
#[cfg(all(unix, not(target_os = "android")))]
mod same_as_c {
    use std::ffi::{CStr, CString, c_char};
    use std::io::Write;

    use super::*;
    use crate::{
        DeleteObject, EngineOption, EngineProcessKeyEvent, EnginePullCommit, EnginePullDroppedWord,
        EnginePullPreedit, EngineSetDropKeptTail, EngineSetEnglishWords, EngineSetKeepGuard,
        EngineSetOption, NewDictionary, NewEngine, NewMacroTable, NewWordList,
    };

    fn take_string(p: *mut c_char) -> String {
        assert!(!p.is_null());
        // SAFETY: the C interface allocates its strings with malloc.
        unsafe {
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            libc::free(p.cast());
            s
        }
    }

    /// Hands `text` over through a pipe, as C++ hands over an opened file. A thread writes, since
    /// a list is larger than the pipe holds.
    fn pipe_of(text: &'static str) -> usize {
        let mut fds = [0; 2];
        // SAFETY: `fds` has room for both ends of the pipe.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: the write end was just opened and is owned here.
        let mut writer = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(fds[1]) };
        std::thread::spawn(move || writer.write_all(text.as_bytes()).unwrap());
        fds[0] as usize
    }

    /// The C engine as the Linux addon sets it up, with the defaults of `src/core/ngosen-options.h`.
    struct CEngine {
        handles: [usize; 5],
    }

    impl CEngine {
        fn new(settings: &Settings) -> CEngine {
            let dictionary = NewDictionary(pipe_of(LISTED_WORDS));
            let english = NewWordList(pipe_of(ENGLISH));
            let keep = NewWordList(pipe_of(KEEP));
            // SAFETY: null is an empty table.
            let table = unsafe { NewMacroTable(std::ptr::null()) };
            let name = CString::new(settings.input_method.as_str()).unwrap();
            // SAFETY: a valid C string.
            let engine = unsafe { NewEngine(name.as_ptr(), dictionary, table) };
            assert_ne!(engine, 0);
            EngineSetEnglishWords(engine, english);
            EngineSetKeepGuard(engine, keep);
            let option = EngineOption {
                auto_non_vn_restore: true,
                dd_free_style: true,
                macro_enabled: true,
                auto_capitalize_macro: true,
                spell_check_with_dicts: true,
                output_charset: c"Unicode".as_ptr(),
                modern_style: settings.modern_tone_place,
                free_marking: true,
                w2u: 1,
                bracket_transform: 0,
                time_format: c"%H:%M".as_ptr(),
                date_format: c"%d/%m/%Y".as_ptr(),
                teencode: settings.teencode,
                short_finals: settings.short_finals,
                short_onsets: settings.short_onsets,
                field_holds_keys: false,
            };
            // SAFETY: the option and its strings outlive the call.
            unsafe { EngineSetOption(engine, &option) };
            CEngine {
                handles: [engine, dictionary, english, keep, table],
            }
        }

        fn engine(&self) -> usize {
            self.handles[0]
        }
    }

    impl Drop for CEngine {
        fn drop(&mut self) {
            self.handles.iter().for_each(|&handle| DeleteObject(handle));
        }
    }

    /// What one key left: whether the engine took it, the preedit, commit and dropped word.
    type Step = (bool, String, String, String);

    fn rust_steps(settings: &Settings, lists: &Lists, keys: &str, drop: bool) -> Vec<Step> {
        let mut t = Typing::new(settings, lists);
        keys.chars()
            .map(|c| {
                t.set_drop_kept_tail(drop && c == ' ');
                let took = t.key(key_of(c));
                let commit = t.take_commit();
                (took, t.preedit().to_string(), commit, t.take_dropped_word())
            })
            .collect()
    }

    fn c_steps(settings: &Settings, keys: &str, drop: bool) -> Vec<Step> {
        let c = CEngine::new(settings);
        let e = c.engine();
        keys.chars()
            .map(|ch| {
                EngineSetDropKeptTail(e, (drop && ch == ' ') as u8);
                let took = EngineProcessKeyEvent(e, key_of(ch).key_value(), 0) != 0;
                let commit = take_string(EnginePullCommit(e));
                let preedit = take_string(EnginePullPreedit(e));
                (took, preedit, commit, take_string(EnginePullDroppedWord(e)))
            })
            .collect()
    }

    fn check(settings: Settings, sequences: &[&str]) {
        let lists = Lists::new(ENGLISH, KEEP);
        for keys in sequences {
            for drop in [false, true] {
                let rust = rust_steps(&settings, &lists, keys, drop);
                let c = c_steps(&settings, keys, drop);
                for (i, (r, c)) in rust.iter().zip(&c).enumerate() {
                    let typed: String = keys.chars().take(i + 1).collect();
                    assert_eq!(r, c, "{settings:?}, drop {drop}, after {typed:?}");
                }
            }
        }
    }

    #[test]
    fn telex_matches_the_c_interface() {
        check(Settings::default(), TELEX);
    }

    #[test]
    fn new_tone_place_matches_the_c_interface() {
        let settings = Settings {
            modern_tone_place: false,
            ..Settings::default()
        };
        check(settings, TELEX);
    }

    #[test]
    fn teencode_matches_the_c_interface() {
        let settings = Settings {
            teencode: true,
            ..Settings::default()
        };
        check(settings, TELEX);
    }

    #[test]
    fn short_finals_match_the_c_interface() {
        let settings = Settings {
            short_finals: true,
            ..Settings::default()
        };
        check(settings.clone(), TELEX);
        check(settings, &["khoog saks ak ah ddawks bag, tieeg "]);
    }

    #[test]
    fn vni_matches_the_c_interface() {
        let settings = Settings {
            input_method: "VNI".to_string(),
            ..Settings::default()
        };
        check(settings, VNI);
    }
}

/// `peek` must tell what each key then does, and leave the engine as if it had not been asked.
mod peek {
    use super::*;

    #[derive(Clone, Copy)]
    enum Op<'a> {
        Keys(&'a str),
        DropTail,
        CommitWord,
        Reset,
        Rebuild(&'a str),
        /// Takes back the dropped word, or else the last commit without its Space.
        Reopen,
        /// Backspace right after a Space that dropped keys or expanded an abbreviation.
        TakeBack,
    }
    use Op::*;

    /// Runs `ops` on an engine asked to peek before every key and on one never asked, checking at
    /// each key that the peek told what the key did and that both engines show the same.
    fn check(settings: &Settings, ops: &[Op]) {
        check_with(settings, &|_| {}, ops);
    }

    /// [`check`] with engines first given what `setup` sets.
    fn check_with(settings: &Settings, setup: &dyn Fn(&mut Typing), ops: &[Op]) {
        let lists = Lists::new(ENGLISH, KEEP);
        let mut asked = Typing::new(settings, &lists);
        let mut left = Typing::new(settings, &lists);
        setup(&mut asked);
        setup(&mut left);
        let (mut last_commit, mut dropped) = (String::new(), String::new());
        for (i, op) in ops.iter().enumerate() {
            let mut both = |f: &dyn Fn(&mut Typing)| {
                f(&mut asked);
                f(&mut left);
            };
            match *op {
                Keys(keys) => {
                    for c in keys.chars() {
                        let key = key_of(c);
                        // Other keys asked about first must change nothing.
                        asked.peek(Key::Char('a'));
                        asked.peek(Key::Backspace);
                        let peek = asked.peek(key);
                        let took = asked.key(key);
                        left.key(key);
                        let commit = asked.take_commit();
                        let at = format!("{settings:?}, op {i}, key {c:?}");
                        assert_eq!(peek.took, took, "{at}");
                        assert_eq!(peek.preedit, asked.preedit(), "{at}");
                        assert_eq!(peek.commit, commit, "{at}");
                        assert_eq!(left.take_commit(), commit, "{at}");
                        assert_eq!(left.preedit(), asked.preedit(), "{at}");
                        if !commit.is_empty() {
                            last_commit = commit;
                        }
                        let d = asked.take_dropped_word();
                        assert_eq!(left.take_dropped_word(), d, "{at}");
                        dropped = d;
                    }
                }
                DropTail => both(&|t| t.set_drop_kept_tail(true)),
                CommitWord => {
                    both(&|t| t.commit_word());
                    let commit = asked.take_commit();
                    assert_eq!(left.take_commit(), commit);
                    last_commit = commit;
                }
                Reset => both(&|t| t.reset()),
                Rebuild(word) => both(&|t| t.rebuild(word)),
                Reopen => {
                    let word = if dropped.is_empty() {
                        last_commit.trim_end().to_string()
                    } else {
                        std::mem::take(&mut dropped)
                    };
                    both(&|t| t.reopen_committed(&word));
                }
                TakeBack => {
                    let shown = asked.take_back_word();
                    assert_eq!(left.take_back_word(), shown, "op {i}");
                    assert!(shown.is_some(), "op {i}");
                    dropped.clear();
                }
            }
        }
    }

    #[test]
    fn telex_sequences() {
        for keys in TELEX {
            check(&Settings::default(), &[Keys(keys)]);
        }
    }

    #[test]
    fn vni_and_teencode_sequences() {
        let vni = Settings {
            input_method: "VNI".to_string(),
            ..Settings::default()
        };
        for keys in VNI {
            check(&vni, &[Keys(keys)]);
        }
        let teencode = Settings {
            teencode: true,
            ..Settings::default()
        };
        for keys in TELEX {
            check(&teencode, &[Keys(keys)]);
        }
    }

    #[test]
    fn macros_and_abbreviations_peek_as_typed() {
        let setup = |t: &mut Typing| {
            t.set_macros(Some(&Macros::new([("vn", "Việt Nam")], true)));
            // One each, so that a take-back counts once.
            t.set_shorthand(Some(&ChatShorthand::open(None)));
        };
        let s = Settings::default();
        check_with(&s, &setup, &[Keys("vn ko. Vn, ko ")]);
        check_with(
            &s,
            &setup,
            &[Keys("ko "), Reopen, Keys(" ko "), Reopen, Keys(" ko ")],
        );
        check_with(&s, &setup, &[Keys("ko "), Reopen, Keys("⌫x ")]);
        check_with(
            &s,
            &setup,
            &[Keys("ko "), TakeBack, Keys(" ko "), TakeBack, Keys(" ko ")],
        );
    }

    #[test]
    fn rebuilt_reopened_and_reset_words() {
        let s = Settings::default();
        check(
            &s,
            &[Keys("chaof "), Reopen, Keys("s "), Reopen, Keys("⌫⌫x ")],
        );
        check(
            &s,
            &[Keys("dduowcjd"), DropTail, Keys(" "), Reopen, Keys("⌫ ")],
        );
        check(&s, &[Keys("kiss "), Reopen, Keys("⌫⌫ss ")]);
        check(&s, &[Rebuild("Người"), Keys("z ")]);
        check(
            &s,
            &[Keys("toi "), Rebuild("ddi"), Keys("f "), Reopen, Keys("j ")],
        );
        check(
            &s,
            &[
                Keys("vieejt"),
                CommitWord,
                Keys("nam"),
                Reset,
                Keys("hoaf "),
            ],
        );
        check(&s, &[Keys("isue"), CommitWord, Reopen, Keys("s ")]);
    }

    #[test]
    fn private_field() {
        let mut t = telex();
        t.set_private();
        typed(&mut t, "dduowcjd");
        t.set_drop_kept_tail(true);
        assert_eq!(t.peek(Key::Char(' ')).commit, "đượcd ");
    }

    #[test]
    fn an_unread_commit_shows_in_the_peek() {
        let mut t = telex();
        t.key(Key::Char('a'));
        t.key(Key::Char(' '));
        assert_eq!(t.peek(Key::Char('b')).commit, "a ");
        t.key(Key::Char('b'));
        assert_eq!(t.take_commit(), "a ");
    }

    #[test]
    fn a_peek_after_erased_words_starts_a_word() {
        let mut t = telex();
        for _ in 0..50 {
            typed(&mut t, "ab⌫⌫");
        }
        assert_eq!(t.peek(Key::Char('a')).preedit, "a");
    }

    #[test]
    fn a_peek_after_a_long_text_types_on_the_word() {
        let mut t = telex();
        for _ in 0..50 {
            typed(&mut t, TELEX[0]);
        }
        typed(&mut t, "Vieej");
        assert_eq!(t.peek(Key::Char('t')).preedit, "Việt");
    }

    #[test]
    fn a_word_rebuilt_after_an_english_one_peeks_as_typed() {
        let mut t = telex();
        typed(&mut t, "cafe");
        t.key(Key::Backspace);
        t.rebuild("chàod");
        let asked = t.peek(Key::Char(' '));
        t.key(Key::Char(' '));
        // The keys typed before the rebuild still shape it.
        assert_eq!(asked.commit, t.take_commit());
    }
}

mod bian_as_typed;
mod bian_english_pick;
mod bian_learns;
mod bian_letters;
mod bian_pairs;
mod bian_rank;
mod bian_remembers;
mod bian_reopened;
mod bian_swap;
mod bian_words;
mod chat_slip;
mod choices;
mod command_line;
mod corrections;
mod english_offers;
mod expand;
mod fixing;
mod hand_typed;
mod horn_swap;
mod kept_tail;
mod marks;
mod misspellings;
mod raw_word;
mod reopened;
mod runs;
mod shared;
mod short_typing;
mod space_slip;
mod store;
mod swipe;
mod wide_fixing;

#[test]
fn a_word_reads_as_keys_and_as_composed() {
    let mut t = telex();
    typed(&mut t, "tieengs");
    assert_eq!(t.raw_text(), "tieengs");
    assert_eq!(t.composed_text(), "tiếng");
    let mut t = telex();
    typed(&mut t, "rose");
    assert_eq!((t.preedit(), t.raw_text().as_str()), ("rose", "rose"));
    assert_eq!(t.composed_text(), "roé");
    let mut t = telex();
    typed(&mut t, "html");
    assert_eq!(t.raw_text(), "html");
    assert_eq!(t.composed_text(), "", "no Vietnamese word starts so");
    t.reset();
    assert_eq!(
        (t.raw_text(), t.composed_text()),
        (String::new(), String::new())
    );
}

#[test]
fn convert_text_takes_charset_names() {
    assert_eq!(
        convert_text(
            "TiÕng ViÖt",
            "TCVN3 (ABC)",
            "Unicode",
            LetterCase::Keep,
            false
        )
        .as_deref(),
        Some("Tiếng Việt")
    );
    assert_eq!(
        convert_text("Tiếng Việt", "Unicode", "Unicode", LetterCase::Upper, true).as_deref(),
        Some("TIENG VIET")
    );
    assert_eq!(
        convert_text("a", "Latin-1", "Unicode", LetterCase::Keep, false),
        None
    );
    assert_eq!(
        convert_text("a", "Unicode", "Latin-1", LetterCase::Keep, false),
        None
    );
}

#[test]
fn charset_names_start_with_unicode_then_by_name() {
    let names = charset_names();
    assert_eq!(names[0], "Unicode");
    assert!(names[1..].windows(2).all(|w| w[0] <= w[1]));
    for name in &names {
        assert!(
            convert_text("a", name, "Unicode", LetterCase::Keep, false).is_some(),
            "{name}"
        );
    }
}

#[test]
fn a_name_syllable_in_the_dictionary_keeps_its_marks() {
    assert_eq!(typed(&mut telex(), "Duaanr "), "Duẩn ");
}

#[test]
fn chat_slang_in_the_dictionary_keeps_its_marks() {
    assert_eq!(typed(&mut telex(), "xinhj "), "xịnh ");
}

#[test]
fn restoring_non_vietnamese_words_can_be_off() {
    for (restore, windows) in [(true, "windows "), (false, "windớ ")] {
        let mut t = typing(Settings {
            restore_non_vietnamese: restore,
            ..Settings::default()
        });
        assert_eq!(typed(&mut t, "windows "), windows, "restore {restore}");
        assert_eq!(typed(&mut t, "tieengs "), "tiếng ", "restore {restore}");
    }
}

#[test]
fn the_output_charset_encodes_what_is_typed() {
    for (charset, dong) in [
        ("Unicode", "đồng "),
        ("TCVN3 (ABC)", "®ång "),
        ("VNI Windows", "ñoàng "),
        ("nonsense", "đồng "),
    ] {
        let mut t = typing(Settings {
            output_charset: charset.to_string(),
            ..Settings::default()
        });
        assert_eq!(typed(&mut t, "ddoongf "), dong, "{charset}");
        assert_eq!(super::is_charset(charset), charset != "nonsense");
    }
    // Only the names listed; the engine would read these aliases yet type Unicode.
    for alias in ["TCVN3", "vni", "unicode", "viqr"] {
        assert!(!super::is_charset(alias), "{alias}");
    }
}

#[test]
fn a_legacy_charset_takes_nothing_back_from_the_field() {
    for (charset, dong) in [("TCVN3 (ABC)", "®ång"), ("VNI Windows", "ñoàng")] {
        let settings = Settings {
            output_charset: charset.to_string(),
            ..Settings::default()
        };
        // The field holds the legacy text, which the engine would read as Unicode.
        let mut t = typing(settings.clone());
        typed(&mut t, "dduowcjd");
        t.set_drop_kept_tail(true);
        typed(&mut t, " ");
        assert_eq!(t.take_back_shown(), None, "{charset}");
        assert_eq!(t.take_back_word(), None, "{charset}");
        for word in [dong, "đồng"] {
            let mut t = typing(settings.clone());
            t.rebuild(word);
            assert_eq!(t.preedit(), "", "{charset} {word}");
            t.reopen_committed(word);
            assert_eq!(t.preedit(), "", "{charset} {word}");
        }
        // Plain letters read the same in every charset.
        let mut t = typing(settings);
        t.rebuild("dong");
        assert_eq!(t.preedit(), "dong", "{charset}");
    }
    // VIQR writes a marked word in plain letters too: `ddang` is `đang`.
    let mut t = typing(Settings {
        output_charset: "VIQR".to_string(),
        ..Settings::default()
    });
    t.rebuild("ddang");
    assert_eq!(t.preedit(), "", "VIQR");
}

#[test]
fn dictionary_edits_add_and_remove_words() {
    let lists = Lists::new(ENGLISH, KEEP);
    let typed_with = |lists: &Lists, keys: &str| {
        let mut t = Typing::new(&Settings::default(), lists);
        typed(&mut t, keys)
    };
    // A syllable the spelling rules allow but no listed word starts with (#613).
    let added = lists.with_dictionary_edits("ROÉ\r\n", "");
    assert_eq!(typed_with(&lists, "rose "), "rose ");
    assert_eq!(typed_with(&added, "rose "), "roé ");
    let removed = lists.with_dictionary_edits("", "tôi");
    assert_eq!(typed_with(&lists, "tooi "), "tôi ");
    assert_eq!(typed_with(&removed, "tooi "), "tooi ");
    // Either way of placing the tone removes the word.
    for remove in ["loá", "lóa"] {
        let removed = lists.with_dictionary_edits("", remove);
        assert_eq!(typed_with(&removed, "loas "), "loas ", "{remove}");
    }
    // Edits start again from the built-in list and share the other lists.
    assert_eq!(
        typed_with(&added.with_dictionary_edits("", ""), "rose "),
        "rose "
    );
    assert!(Arc::ptr_eq(&lists.english, &added.english) && Arc::ptr_eq(&lists.keep, &added.keep));
}

#[test]
fn english_words_stay_with_the_syllables_of_an_older_list() {
    let older = Lists::new(ENGLISH, KEEP).with_dictionary_edits(OLDER_SYLLABLES, "");
    for word in ["per", "term", "ore", "zoo", "ehr", "perry"] {
        let mut t = Typing::new(&Settings::default(), &older);
        assert_eq!(typed(&mut t, &format!("{word} ")), format!("{word} "));
    }
}

#[test]
fn a_key_too_many_in_a_rebuilt_word_costs_it_no_mark() {
    for (shown, keys, text) in [
        ("tệp", "e⌫ ", "tệp "),
        ("lề", "e⌫ ", "lề "),
        ("tườ", "ngf ", "tường "),
        ("sướ", "ngs ", "sướng "),
    ] {
        let mut t = telex();
        t.engine.rebuild_from_text(shown);
        assert_eq!(typed(&mut t, keys), text, "{shown} {keys}");
    }
}
