# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The new words Đoán dấu learned, the user's own words, and a file of both, on the Word
guessing page."""

import os
from datetime import datetime

from core.learned import Learned, NewWords
from core.my_words import MyWords
from i18n import _
from qtpy.QtWidgets import (
    QAbstractItemView,
    QFileDialog,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QLineEdit,
    QPushButton,
    QTableWidget,
    QTableWidgetItem,
    QVBoxLayout,
    QWidget,
)

from core import learned
from ui.components import without_auto_capitals
from ui.typography import mute

# More rows than this make the page slow to draw; the search finds the rest.
MOST_SHOWN = 300


def _hint(text=""):
    label = QLabel(text)
    label.setWordWrap(True)
    label.searchable = False
    mute(label)
    return label


def _table(columns, name):
    table = QTableWidget(0, len(columns))
    table.setHorizontalHeaderLabels(columns)
    header = table.horizontalHeader()
    header.setSectionResizeMode(0, QHeaderView.Stretch)
    for column in range(1, len(columns)):
        header.setSectionResizeMode(column, QHeaderView.ResizeToContents)
    table.verticalHeader().setVisible(False)
    table.setShowGrid(False)
    table.setSelectionMode(QAbstractItemView.NoSelection)
    table.setEditTriggers(QAbstractItemView.NoEditTriggers)
    # Tab goes on to the buttons and out of the list; the arrow keys move between cells.
    table.setTabKeyNavigation(False)
    table.setAccessibleName(name)
    table.setMaximumHeight(260)
    table.searchable = False
    return table


class LearnedWords(QWidget):
    """message(text, error) shows a line at the top of the page."""

    def __init__(self, dbus, message, learned_file=None, my_words_file=None):
        super().__init__()
        self.message = message
        self.new_words = NewWords(dbus)
        self.learned = Learned(dbus, learned_file)
        self.mine = MyWords(dbus, my_words_file)
        self._entries = None
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.addLayout(self._new_words_line())
        self.search = QLineEdit()
        without_auto_capitals(self.search)
        self.search.setPlaceholderText(_("Find a word"))
        self.search.setAccessibleName(_("Find a learned word"))
        self.search.textChanged.connect(lambda _text: self._fill())
        self.search.hide()
        layout.addWidget(self.search)
        self.list = _table([_("Word"), _("Times"), ""], _("New words Đoán dấu learned"))
        self.list.hide()
        layout.addWidget(self.list)
        layout.addWidget(self._mine_section())
        layout.addLayout(self._file_line())

    def _new_words_line(self):
        line = QHBoxLayout()
        self.toggle = QPushButton(_("View the new words"))
        self.toggle.clicked.connect(self._toggle)
        line.addWidget(self.toggle)
        self.hint = _hint()
        line.addWidget(self.hint, 1)
        return line

    def _mine_section(self):
        box = QWidget()
        layout = QVBoxLayout(box)
        layout.setContentsMargins(0, 8, 0, 0)
        layout.addWidget(
            _hint(_("Your words: Đoán dấu and suggestions know them, and they never fade."))
        )
        add = QHBoxLayout()
        self.phrase = QLineEdit()
        without_auto_capitals(self.phrase)
        self.phrase.setPlaceholderText(_("Add a word or phrase"))
        self.phrase.setAccessibleName(_("Add a word or phrase"))
        self.phrase.returnPressed.connect(self._add)
        add.addWidget(self.phrase, 1)
        button = QPushButton(_("Add"))
        button.clicked.connect(self._add)
        add.addWidget(button)
        layout.addLayout(add)
        self.mine_list = _table([_("Word or phrase"), ""], _("Your words"))
        layout.addWidget(self.mine_list)
        return box

    def _file_line(self):
        line = QHBoxLayout()
        export = QPushButton(_("Save to a file…"))
        export.clicked.connect(self._export)
        import_ = QPushButton(_("Add from a file…"))
        import_.clicked.connect(self._import)
        line.addWidget(export)
        line.addWidget(import_)
        line.addStretch()
        return line

    def refresh(self):
        entries, why = self.new_words.entries()
        if why:
            self.hint.setText(why)
        elif entries:
            self.hint.setText(_("New words learned: {}.").format(len(entries)))
        else:
            self.hint.setText(_("No new words learned yet."))
        self._entries = entries
        if not self.list.isHidden():
            self._fill()
        self._fill_mine()

    def _toggle(self):
        if self.list.isHidden():
            self.refresh()
            if not self._entries:
                return
            self.search.show()
            self.list.show()
            self.toggle.setText(_("Hide the new words"))
            self._fill()
        else:
            self.search.hide()
            self.list.hide()
            self.list.setRowCount(0)
            self.toggle.setText(_("View the new words"))

    def _fill(self):
        wanted = self.search.text().strip().casefold()
        shown = [(w, c) for w, c in self._entries or [] if wanted in w.casefold()]
        self.list.setRowCount(0)
        self.list.setRowCount(min(len(shown), MOST_SHOWN))
        for row, (word, count) in enumerate(shown[:MOST_SHOWN]):
            self.list.setItem(row, 0, QTableWidgetItem(word))
            self.list.setItem(row, 1, QTableWidgetItem(str(count)))
            button = QPushButton(_("Forget"))
            button.setAccessibleName(_("Forget {}").format(word))
            button.clicked.connect(lambda _checked=False, w=word: self._forget(w))
            self.list.setCellWidget(row, 2, button)

    def _forget(self, word):
        # Its button goes with the row.
        self.toggle.setFocus()
        done, line = self.new_words.forget(word)
        self.message(line, not done)
        self.refresh()

    def _fill_mine(self):
        phrases, why = self.mine.phrases()
        if why:
            self.message(why, True)
        self.mine_list.setRowCount(0)
        self.mine_list.setRowCount(len(phrases or []))
        self.mine_list.setVisible(bool(phrases))
        for row, phrase in enumerate(phrases or []):
            self.mine_list.setItem(row, 0, QTableWidgetItem(phrase))
            button = QPushButton(_("Remove"))
            button.setAccessibleName(_("Remove {}").format(phrase))
            button.clicked.connect(lambda _checked=False, p=phrase: self._remove(p))
            self.mine_list.setCellWidget(row, 1, button)

    def _add(self):
        done, line = self.mine.add(self.phrase.text())
        self.message(line, not done)
        if done:
            self.phrase.clear()
        self.refresh()

    def _remove(self, phrase):
        self.phrase.setFocus()
        done, line = self.mine.remove(phrase)
        self.message(line, not done)
        self.refresh()

    def _export(self):
        name = f"ngosen-learned-{datetime.now():%Y%m%d-%H%M%S}.json"
        path, _filter = QFileDialog.getSaveFileName(
            self,
            _("Save What Đoán dấu Learned"),
            os.path.join(os.path.expanduser("~"), name),
            _("JSON Backup (*.json);;All Files (*)"),
        )
        if path:
            self.export_to(path)

    def export_to(self, path):
        done, line = self.learned.export(path)
        self.message(line, not done)

    def _import(self):
        path, _filter = QFileDialog.getOpenFileName(
            self,
            _("Add Learned Words From a File"),
            os.path.expanduser("~"),
            _("JSON Backup (*.json);;All Files (*)"),
        )
        if path:
            self.import_from(path)

    def import_from(self, path):
        try:
            data = learned.load(path)
        except (OSError, ValueError) as e:
            self.message(_("Could not open the file: {}").format(e), True)
            return
        done, line = self.learned.take_in(data)
        self.message(line, not done)
        self.refresh()
