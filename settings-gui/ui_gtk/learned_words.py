# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The new words Đoán dấu learned, the user's own words, and a file of both, on the Word
guessing page."""

from datetime import datetime

from core.learned import Learned, NewWords
from core.my_words import MyWords
from gi.repository import Adw, Gio, GLib, Gtk
from i18n import _

from core import learned
from ui_gtk.entries import without_auto_capitals

# More rows than this make the page slow to draw; the search finds the rest.
MOST_SHOWN = 300


def _button(label, name, clicked):
    button = Gtk.Button(label=label, valign=Gtk.Align.CENTER)
    button.update_property([Gtk.AccessibleProperty.LABEL], [name])
    button.connect("clicked", lambda _b: clicked())
    return button


class LearnedWords:
    """Adds its rows to `group`, or the user's words and the file to groups of their own;
    message(text) shows a toast."""

    def __init__(
        self,
        dbus,
        group,
        message,
        learned_file=None,
        my_words_file=None,
        mine_group=None,
        file_group=None,
    ):
        self.message = message
        self.new_words = NewWords(dbus)
        self.learned = Learned(dbus, learned_file)
        self.mine = MyWords(dbus, my_words_file)
        self.entries = None
        self.word_rows = []
        self.phrase_rows = []
        self.phrases = None
        self.list = Adw.ExpanderRow(title=_("New words it learned"), use_markup=False)
        self.list.searchable = False
        self.search = Adw.EntryRow(title=_("Find a word"))
        without_auto_capitals(self.search)
        self.search.connect("changed", lambda _e: self._fill())
        self.list.add_row(self.search)
        group.add(self.list)
        self.mine_list = Adw.ExpanderRow(
            title=_("Your words"),
            subtitle=_("Đoán dấu knows them, and they never fade."),
            use_markup=False,
        )
        self.mine_list.searchable = False
        self.phrase = Adw.EntryRow(title=_("Add a word or phrase"), show_apply_button=True)
        without_auto_capitals(self.phrase)
        self.phrase.connect("apply", lambda _e: self.add())
        self.phrase.connect("entry-activated", lambda _e: self.add())
        self.mine_list.add_row(self.phrase)
        (mine_group or group).add(self.mine_list)
        self.file_row = Adw.ActionRow(
            title=_("File of what it learned"),
            subtitle=_("It can show sentences you typed."),
            use_markup=False,
        )
        self.file_row.add_suffix(
            _button(_("Save…"), _("Save what Đoán dấu learned to a file"), self.choose_export)
        )
        self.file_row.add_suffix(
            _button(_("Add…"), _("Add learned words from a file"), self.choose_import)
        )
        (file_group or group).add(self.file_row)

    def refresh(self):
        entries, why = self.new_words.entries()
        if why:
            self.list.set_subtitle(why)
        elif entries:
            self.list.set_subtitle(_("New words learned: {}.").format(len(entries)))
        else:
            self.list.set_subtitle(_("No new words learned yet."))
        self.list.set_enable_expansion(bool(entries))
        if entries != self.entries:
            self.entries = entries
            self._fill()
        self._fill_mine()

    def _fill(self):
        for row in self.word_rows:
            self.list.remove(row)
        wanted = self.search.get_text().strip().casefold()
        shown = [(w, c) for w, c in self.entries or [] if wanted in w.casefold()]
        self.word_rows = [self._word_row(w, c) for w, c in shown[:MOST_SHOWN]]
        for row in self.word_rows:
            self.list.add_row(row)

    def _word_row(self, word, count):
        row = Adw.ActionRow(
            title=word, subtitle=_("Learned {} times").format(count), use_markup=False
        )
        row.add_suffix(_button(_("Forget"), _("Forget {}").format(word), lambda: self.forget(word)))
        return row

    def forget(self, word):
        _done, line = self.new_words.forget(word)
        self.message(line)
        self.refresh()

    def _fill_mine(self):
        phrases, why = self.mine.phrases()
        if why:
            self.message(why)
        if phrases == self.phrases:
            return
        self.phrases = phrases
        for row in self.phrase_rows:
            self.mine_list.remove(row)
        self.phrase_rows = [self._phrase_row(p) for p in phrases or []]
        for row in self.phrase_rows:
            self.mine_list.add_row(row)

    def _phrase_row(self, phrase):
        row = Adw.ActionRow(title=phrase, use_markup=False)
        row.add_suffix(
            _button(_("Remove"), _("Remove {}").format(phrase), lambda: self.remove(phrase))
        )
        return row

    def add(self):
        done, line = self.mine.add(self.phrase.get_text())
        self.message(line)
        if done:
            self.phrase.set_text("")
        self.refresh()

    def remove(self, phrase):
        _done, line = self.mine.remove(phrase)
        self.message(line)
        self.refresh()

    def _file_dialog(self, title):
        json_files = Gtk.FileFilter(name=_("JSON Backup (*.json)"))
        json_files.add_suffix("json")
        filters = Gio.ListStore.new(Gtk.FileFilter)
        filters.append(json_files)
        return Gtk.FileDialog(title=title, modal=True, filters=filters, default_filter=json_files)

    def _picked(self, finish, result, use):
        try:
            file = finish(result)
        except GLib.Error:
            return  # Cancelled.
        if file is not None and file.get_path():
            use(file.get_path())

    def choose_export(self):
        dialog = self._file_dialog(_("Save What Đoán dấu Learned"))
        dialog.set_initial_name(f"ngosen-learned-{datetime.now():%Y%m%d-%H%M%S}.json")
        dialog.save(
            self.list.get_root(),
            None,
            lambda d, result: self._picked(d.save_finish, result, self.export_to),
        )

    def choose_import(self):
        dialog = self._file_dialog(_("Add Learned Words From a File"))
        dialog.open(
            self.list.get_root(),
            None,
            lambda d, result: self._picked(d.open_finish, result, self.import_from),
        )

    def export_to(self, path):
        _done, line = self.learned.export(path)
        self.message(line)

    def import_from(self, path):
        try:
            data = learned.load(path)
        except (OSError, ValueError) as e:
            self.message(_("Could not open the file: {}").format(e))
            return
        _done, line = self.learned.take_in(data)
        self.message(line)
        self.refresh()
