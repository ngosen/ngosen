# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Dictionary page: its switch, an editor and the word list, each saved at once."""

from core.dictionary import INVALID_WORD
from gi.repository import Adw, Gtk
from i18n import _

from core import page_status
from ui_gtk.entries import without_auto_capitals
from ui_gtk.status_row import refusal_row, show_refusal, show_status, status_row


class DictionaryPage:
    """on_save(write, label) runs every save, so the window can offer to undo it."""

    def __init__(self, dictionary, on_save):
        self.dictionary = dictionary
        self.on_save = on_save
        self._syncing = False
        error = dictionary.load()
        self.page = Adw.PreferencesPage(
            title=_("Dictionary"), icon_name="accessories-dictionary-symbolic"
        )
        self.page.add(self._options(error))
        self.page.add(self._editor())
        self.page.add(self._list())
        # A file that was not read in full must not be written back.
        for group in (self.editor, self.list_group):
            group.set_sensitive(not dictionary.load_failed)
        self.switch.set_sensitive(not dictionary.load_failed)
        self.refresh()
        self.refresh_status()

    def _options(self, error):
        group = Adw.PreferencesGroup()
        if error:
            message = _(
                "Failed to load dictionary completely: {}\nSaving is disabled to prevent data loss."
            ).format(error)
            row = Adw.ActionRow(title=message, use_markup=False, css_classes=["error"])
            group.add(row)
        self.status = status_row()
        group.add(self.status)
        self.switch = Adw.SwitchRow(title=_("Custom Dictionary"), use_markup=False)
        self.switch.setting_key = "EnableDictionary"
        self.switch.connect("notify::active", self._on_switch)
        group.add(self.switch)
        return group

    def refresh_status(self):
        """Shows why this page is not in use now, without rebuilding it."""
        model = page_status.read(self.dictionary.dbus)
        if model and not self.dictionary.is_modified():
            self.dictionary.follow(model.value_of)
            self._syncing = True
            self.switch.set_active(self.dictionary.enabled)
            self._syncing = False
        show_status(self.status, page_status.dictionary_line(model) if model else "")

    def _on_switch(self, row, _param):
        if not self._syncing:
            self._change(lambda: setattr(self.dictionary, "enabled", row.get_active()))

    def _editor(self):
        self.editor = Adw.PreferencesGroup()
        self.word_row = Adw.EntryRow(title=_("Word (e.g. khongdau)"))
        without_auto_capitals(self.word_row)
        self.word_row.add_css_class("typed-input")
        self.add_button = Gtk.Button(label=_("Add"), valign=Gtk.Align.CENTER)
        self.add_button.add_css_class("suggested-action")
        self.add_button.connect("clicked", lambda _b: self._add())
        self.word_row.add_suffix(self.add_button)
        self.word_row.connect("changed", lambda _r: self._check())
        self.word_row.connect("entry-activated", lambda _r: self._add())
        self.editor.add(self.word_row)
        self.word_note = refusal_row()
        self.editor.add(self.word_note)
        return self.editor

    def _list(self):
        self.list_group = Adw.PreferencesGroup()
        self.search = Gtk.SearchEntry(placeholder_text=_("Search words..."))
        without_auto_capitals(self.search)
        self.search.connect(
            "search-changed", lambda _s: self.filter.changed(Gtk.FilterChange.DIFFERENT)
        )
        self.list_group.set_header_suffix(self.search)
        # The bundled list has thousands of words; a list view draws only the rows on screen.
        self.words = Gtk.StringList()
        self.filter = Gtk.CustomFilter.new(self._matches)
        filtered = Gtk.FilterListModel(model=self.words, filter=self.filter)
        factory = Gtk.SignalListItemFactory()
        factory.connect("setup", self._setup_row)
        factory.connect("bind", self._bind_row)
        view = Gtk.ListView(
            model=Gtk.NoSelection(model=filtered), factory=factory, css_classes=["boxed-list"]
        )
        scroll = Gtk.ScrolledWindow(child=view, height_request=320)
        scroll.add_css_class("card")
        self.list_group.add(scroll)
        return self.list_group

    def _setup_row(self, _factory, item):
        box = Gtk.Box(spacing=6, margin_start=12, margin_end=6, margin_top=2, margin_bottom=2)
        label = Gtk.Label(xalign=0, hexpand=True, css_classes=["typed"])
        remove = Gtk.Button(
            icon_name="user-trash-symbolic", tooltip_text=_("Remove"), css_classes=["flat"]
        )
        remove.connect("clicked", lambda _b: self._remove(label.get_label()))
        box.append(label)
        box.append(remove)
        item.set_child(box)

    def _bind_row(self, _factory, item):
        item.get_child().get_first_child().set_label(item.get_item().get_string())

    def _matches(self, item):
        needle = self.search.get_text().casefold()
        return not needle or needle in item.get_string().casefold()

    def _check(self):
        word = self.word_row.get_text().strip()
        bad = any(c.isspace() for c in word)
        show_refusal(self.word_row, self.word_note, _(INVALID_WORD) if bad else "")
        exists = word in self.dictionary.words
        self.add_button.set_label(_("Exists") if exists else _("Add"))
        self.add_button.set_sensitive(bool(word) and not bad and not exists)

    def _add(self):
        if not self.add_button.get_sensitive():
            return
        word = self.word_row.get_text().strip()
        if self._change(lambda: self.dictionary.words.append(word)):
            self.word_row.set_text("")
            self.word_row.grab_focus()

    def _remove(self, word):
        if word in self.dictionary.words:
            # A hand-edited file can hold a word twice; leaving a copy would keep it active.
            self._change(
                lambda: setattr(
                    self.dictionary, "words", [w for w in self.dictionary.words if w != word]
                )
            )

    def _change(self, change):
        """Applies and saves a change, or puts the page back as it was if it cannot be saved."""
        enabled, words = self.dictionary.enabled, list(self.dictionary.words)
        change()
        ok = self.on_save(self._write, _("Custom Dictionary"))
        if not ok:
            self.dictionary.enabled, self.dictionary.words = enabled, words
        self.refresh()
        return ok

    def _write(self):
        try:
            return self.dictionary.save()
        except OSError:
            return False

    def refresh(self):
        self._syncing = True
        self.switch.set_active(self.dictionary.enabled)
        self._syncing = False
        self._splice(sorted(self.dictionary.words))
        self._check()

    def _splice(self, words):
        """Replaces only the rows that differ, so the list keeps its scroll position."""
        old = [self.words.get_string(i) for i in range(self.words.get_n_items())]
        start = 0
        while start < min(len(old), len(words)) and old[start] == words[start]:
            start += 1
        end = 0
        while end < min(len(old), len(words)) - start and old[-1 - end] == words[-1 - end]:
            end += 1
        if old != words:
            self.words.splice(start, len(old) - start - end, words[start : len(words) - end])
