//! The user's one personal dictionary, kept by the input method and read by every field through
//! snapshots.

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::sync::Arc;

use crate::{Error, Personal, Table, Typing, tone};

mod disk;

use disk::Disk;
pub use disk::{SaveJob, SyncJob};

/// Owns the personal dictionary for one user. Each run reads the snapshot taken when it started:
/// learning, a clear or a reload makes a new snapshot that only later runs see, so a run never mixes
/// two sets of counts and the ids it holds stay valid until it ends.
///
/// One opened with [`Dictionary::open`] also keeps its file: see [`Dictionary::begin_save`].
pub struct Dictionary {
    table: Arc<Table>,
    current: Arc<Personal<'static>>,
    /// Moves on every clear and reload, so a save begun before one is dropped.
    generation: u64,
    /// The cap learning fades to, see [`Dictionary::set_fade`].
    fade: Option<u64>,
    /// Stored spellings of the words fading leaves alone, see [`Dictionary::set_pinned`].
    pinned: HashSet<String>,
    disk: Option<Disk>,
}

impl Dictionary {
    /// An empty dictionary for this table.
    pub fn new(table: Arc<Table>) -> Dictionary {
        let current = Arc::new(Personal::shared(Arc::clone(&table)));
        Dictionary {
            table,
            current,
            generation: 0,
            fade: None,
            pinned: HashSet::new(),
            disk: None,
        }
    }

    /// A dictionary read from a file written by [`Dictionary::save`] or [`Personal::save`].
    pub fn load(table: Arc<Table>, input: impl BufRead) -> Result<Dictionary, Error> {
        let mut d = Dictionary::new(table);
        d.current = Arc::new(Personal::load_shared(Arc::clone(&d.table), input)?);
        Ok(d)
    }

    pub fn table(&self) -> &Arc<Table> {
        &self.table
    }

    /// The counts as they are now; later changes do not reach it.
    pub fn snapshot(&self) -> Arc<Personal<'static>> {
        Arc::clone(&self.current)
    }

    /// A new run on the current snapshot.
    pub fn typing(&self) -> Typing<'static> {
        Typing::with_shared_personal(self.snapshot())
    }

    pub fn is_empty(&self) -> bool {
        self.current.is_empty()
    }

    /// Fades what is learned from now on: whenever learning takes the words the table lacks over
    /// `cap`, as [`Personal::new_weight`] weighs them, [`Personal::faded`] takes them back to it.
    /// `None`, the default, never fades. Setting a cap fades nothing by itself, and neither does
    /// loading a file; the next run learned does.
    pub fn set_fade(&mut self, cap: Option<u64>) {
        self.fade = cap;
    }

    /// Words fading leaves whole from now on, as [`Personal::faded_sparing`] does: the words the
    /// user added on purpose. They replace the words set before.
    pub fn set_pinned<S: AsRef<str>>(&mut self, words: impl IntoIterator<Item = S>) {
        self.pinned = (words.into_iter())
            .map(|w| tone::stored_spelling(w.as_ref()))
            .collect();
    }

    /// Learns a run as [`Personal::learn`] does, then fades as [`Dictionary::set_fade`] says. The
    /// counts are copied first only while a run still holds the current snapshot.
    pub fn learn(&mut self, run: &[Option<&str>]) {
        Arc::make_mut(&mut self.current).learn_fading(run, self.fade, &self.pinned);
        if let Some(disk) = &mut self.disk {
            disk.learned(run, self.fade);
        }
    }

    /// Forgets everything learned; runs already started keep what they had.
    pub fn clear(&mut self) {
        self.current = Arc::new(Personal::shared(Arc::clone(&self.table)));
        self.generation += 1;
        if let Some(disk) = &mut self.disk {
            disk.replaced();
        }
    }

    /// Replaces the counts with a file's, and forgets what was learned since. A file that does not
    /// load leaves the dictionary as it was. [`Dictionary::reload_file`] keeps what was learned.
    pub fn reload(&mut self, input: impl BufRead) -> Result<(), Error> {
        let loaded = Personal::load_shared(Arc::clone(&self.table), input)?;
        self.current = Arc::new(loaded);
        self.generation += 1;
        if let Some(disk) = &mut self.disk {
            disk.replaced();
        }
        Ok(())
    }

    pub fn save(&self, out: &mut impl Write) -> std::io::Result<()> {
        self.current.save(out)
    }

    /// Forgets a learned word the table lacks and every n-gram holding it, as
    /// [`Personal::forgot`] does, in the runs not yet saved too; returns whether it was learned.
    /// Runs already started keep what they had. A file kept by [`Dictionary::open`] still holds
    /// the word until the next save, so reading it again first brings the word back.
    pub fn forget_word(&mut self, word: &str) -> bool {
        let forgot = self.current.forgot(word);
        self.forget(word, forgot)
    }

    /// [`Dictionary::forget_word`] for the table's words too, as [`Personal::forgot_learned`]
    /// does.
    pub fn forget_learned(&mut self, word: &str) -> bool {
        let forgot = self.current.forgot_learned(word);
        self.forget(word, forgot)
    }

    fn forget(&mut self, word: &str, forgot: Option<Personal<'static>>) -> bool {
        let Some(forgot) = forgot else {
            return false;
        };
        self.current = Arc::new(forgot);
        self.generation += 1;
        if let Some(disk) = &mut self.disk {
            disk.forgot(&tone::stored_spelling(word));
        }
        true
    }

    /// Takes in a file written by [`Dictionary::save`], each n-gram at the larger of its count
    /// here and there as [`Personal::joined`] gives it, then fades as learning does. Taking in a
    /// file again adds no count, but may raise new words a fade had lowered, so the next fade
    /// takes more from the least learned. A file that does not load changes nothing. As with
    /// [`Dictionary::forget_word`], a kept file holds the counts only once saved: reading it
    /// again first drops them.
    pub fn take_in(&mut self, input: impl BufRead) -> Result<(), Error> {
        let other = Personal::load_shared(Arc::clone(&self.table), input)?;
        let mut joined = self.current.joined(&other);
        if let Some(faded) = (self.fade).and_then(|cap| joined.faded_sparing(cap, &self.pinned)) {
            joined = faded;
        }
        self.current = Arc::new(joined);
        self.generation += 1;
        if let Some(disk) = &mut self.disk {
            disk.changed();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToneStyle;

    fn dictionary() -> Dictionary {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny.timsen");
        Dictionary::new(Arc::new(Table::open(path).unwrap()))
    }

    fn guess(typing: &mut Typing, run: &[&str]) -> Vec<String> {
        for syllable in run {
            typing.push(syllable);
        }
        typing.finish(ToneStyle::New)
    }

    fn learn_times(d: &mut Dictionary, word: &str, times: usize) {
        for _ in 0..times {
            d.learn(&[Some(word)]);
        }
    }

    #[test]
    fn without_a_cap_learning_never_fades() {
        let mut d = dictionary();
        learn_times(&mut d, "zorvek", 100);
        assert_eq!(d.snapshot().new_weight(), 100);
    }

    #[test]
    fn with_a_cap_learning_takes_the_new_words_back_to_it() {
        let mut d = dictionary();
        d.set_fade(Some(3));
        learn_times(&mut d, "zorvek", 3);
        assert_eq!(d.snapshot().new_weight(), 3);
        learn_times(&mut d, "zorvek", 1);
        assert_eq!(d.snapshot().new_weight(), 2);
    }

    #[test]
    fn pinned_words_never_fade() {
        let mut d = dictionary();
        d.set_fade(Some(3));
        d.set_pinned(["Zorvek"]);
        learn_times(&mut d, "zorvek", 8);
        learn_times(&mut d, "quazzle", 8);
        let snapshot = d.snapshot();
        assert!(snapshot.new_words().contains(&("zorvek", 8)));
        assert!(snapshot.new_weight() <= 8 + 3);
    }

    #[test]
    fn a_forgotten_word_is_gone_and_a_table_word_is_not_forgotten() {
        let mut d = dictionary();
        learn_times(&mut d, "zorvek", 2);
        d.learn(&[Some("nhà")]);
        assert!(!d.forget_word("nhà"));
        assert!(d.forget_word("zorvek"));
        assert!(!d.snapshot().knows("zorvek"));
        assert!(d.snapshot().knows("nhà"));
    }

    #[test]
    fn taking_in_a_file_twice_counts_it_once() {
        let mut d = dictionary();
        learn_times(&mut d, "zorvek", 2);
        let file = "timsen-personal 1\n1\t5\tzorvek\n";
        d.take_in(file.as_bytes()).unwrap();
        d.take_in(file.as_bytes()).unwrap();
        assert_eq!(d.snapshot().new_words(), vec![("zorvek", 5)]);
        assert!(d.take_in("not a file\n".as_bytes()).is_err());
        assert_eq!(d.snapshot().new_words(), vec![("zorvek", 5)]);
    }

    #[test]
    fn setting_a_cap_fades_nothing_until_a_run_is_learned() {
        let mut d = dictionary();
        learn_times(&mut d, "zorvek", 8);
        d.set_fade(Some(3));
        assert_eq!(d.snapshot().new_weight(), 8);
        d.learn(&[Some("nhà")]);
        assert_eq!(d.snapshot().new_weight(), 2);
    }

    #[test]
    fn a_run_holding_the_snapshot_keeps_the_counts_from_before_the_fade() {
        let mut d = dictionary();
        d.set_fade(Some(0));
        let mut before = d.typing();
        before.push("ngo");
        d.learn(&[Some("ngó"), Some("sen")]);
        assert_eq!(d.snapshot().new_weight(), 0);
        before.push("sen");
        assert_eq!(before.finish(ToneStyle::New), ["ngo", "sen"]);
        let mut d = dictionary();
        d.set_fade(Some(1));
        learn_times(&mut d, "ngó", 1);
        let held = d.typing();
        learn_times(&mut d, "ngó", 3);
        assert_eq!(d.snapshot().new_weight(), 1);
        drop(held);
        assert_eq!(guess(&mut d.typing(), &["ngo"]), ["ngó"]);
    }

    #[test]
    fn a_run_holding_the_snapshot_still_knows_a_word_a_fade_forgot() {
        let mut d = dictionary();
        d.learn(&[Some("ngó"), Some("sen")]);
        let held = d.typing();
        d.set_fade(Some(0));
        d.learn(&[Some("nhà")]);
        assert_eq!(guess(&mut d.typing(), &["ngo", "sen"]), ["ngo", "sen"]);
        let mut held = held;
        assert_eq!(guess(&mut held, &["ngo", "sen"]), ["ngó", "sen"]);
    }

    #[test]
    fn the_cap_stays_through_a_clear_and_a_reload() {
        let mut d = dictionary();
        d.set_fade(Some(3));
        d.clear();
        learn_times(&mut d, "zorvek", 4);
        assert_eq!(d.snapshot().new_weight(), 2);
        let text = "timsen-personal 1\n1\t9\tzorvek\n";
        d.reload(text.as_bytes()).unwrap();
        assert_eq!(d.snapshot().new_weight(), 9);
        learn_times(&mut d, "zorvek", 1);
        assert_eq!(d.snapshot().new_weight(), 2);
    }

    #[test]
    fn a_run_keeps_its_snapshot_and_the_next_run_sees_the_learning() {
        let mut d = dictionary();
        let mut before = d.typing();
        before.push("ngo");
        d.learn(&[Some("ngó"), Some("sen")]);
        before.push("sen");
        assert_eq!(before.finish(ToneStyle::New), ["ngo", "sen"]);
        assert_eq!(guess(&mut d.typing(), &["ngo", "sen"]), ["ngó", "sen"]);
    }

    #[test]
    fn learning_while_no_run_holds_the_snapshot_does_not_copy_it() {
        let mut d = dictionary();
        d.learn(&[Some("ngó"), Some("sen")]);
        let at = Arc::as_ptr(&d.current);
        d.learn(&[Some("gỗ")]);
        assert_eq!(Arc::as_ptr(&d.current), at);
        let held = d.snapshot();
        d.learn(&[Some("gõ")]);
        assert_ne!(Arc::as_ptr(&d.current), Arc::as_ptr(&held));
    }

    #[test]
    fn a_clear_reaches_only_later_runs() {
        let mut d = dictionary();
        d.learn(&[Some("ngó"), Some("sen")]);
        let mut before = d.typing();
        d.clear();
        assert!(d.is_empty());
        assert_eq!(guess(&mut before, &["ngo", "sen"]), ["ngó", "sen"]);
        assert_eq!(guess(&mut d.typing(), &["ngo", "sen"]), ["ngo", "sen"]);
    }

    #[test]
    fn a_file_that_does_not_load_leaves_the_dictionary_as_it_was() {
        let mut d = dictionary();
        d.learn(&[Some("ngó"), Some("sen")]);
        let at = Arc::as_ptr(&d.current);
        assert!(d.reload("not a dictionary\n".as_bytes()).is_err());
        assert_eq!(Arc::as_ptr(&d.current), at);
        assert_eq!(guess(&mut d.typing(), &["ngo", "sen"]), ["ngó", "sen"]);
    }

    #[test]
    fn a_reload_replaces_the_counts_for_later_runs() {
        let mut d = dictionary();
        let mut file = Vec::new();
        d.learn(&[Some("ngó"), Some("sen")]);
        d.save(&mut file).unwrap();
        d.clear();
        let mut before = d.typing();
        d.reload(file.as_slice()).unwrap();
        assert_eq!(guess(&mut before, &["ngo", "sen"]), ["ngo", "sen"]);
        assert_eq!(guess(&mut d.typing(), &["ngo", "sen"]), ["ngó", "sen"]);
    }
}
