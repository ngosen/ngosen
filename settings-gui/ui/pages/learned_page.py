# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The page opened from Typing: what Ngó Sen learned, the words it changes and the user's own."""

from core.corrections import Corrections
from core.corrections import line as corrections_line
from core.learned import Learned, how_it_learns
from i18n import _
from qtpy.QtCore import Qt
from qtpy.QtGui import QFontDatabase
from qtpy.QtWidgets import (
    QAbstractItemView,
    QHBoxLayout,
    QHeaderView,
    QPlainTextEdit,
    QPushButton,
    QTableWidget,
    QTableWidgetItem,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from ui.confirm import confirm
from ui.pages.base_editor import BaseEditorPage
from ui.pages.dynamic_settings import HintLabel
from ui.pages.learned_words import LearnedWords
from ui.typography import mute, page_title


class LearnedPage(BaseEditorPage):
    def __init__(self, dbus, parent=None):
        super().__init__(parent)
        self.dbus = dbus
        self._learned = Learned(dbus)
        self._corrections = Corrections(dbus)
        self._setup_ui()
        self.refresh_status()

    def showEvent(self, event):
        super().showEvent(event)
        # Text typed in this window since, such as in the test field, is learned too.
        self.refresh_status()

    def refresh_status(self):
        self._learned_line.setText(self._learned.status().line)
        self._show_corrections()
        self._learned_words.refresh()
        if self._learned_view.isVisible():
            self._fill_learned_view()

    def _page_message(self, text, error=False):
        window = self.window()
        if hasattr(window, "show_page_message"):
            window.show_page_message(text, error=error)

    def _setup_ui(self):
        layout = self._scrolling_layout()
        layout.addWidget(page_title(_("Learned words")))
        buttons = QHBoxLayout()
        self._view_button = QPushButton(_("View"))
        self._view_button.clicked.connect(self._toggle_learned_view)
        forget = QPushButton(_("Forget all…"))
        forget.clicked.connect(self._forget_learned)
        buttons.addWidget(self._view_button)
        buttons.addWidget(forget)
        buttons.addStretch()
        layout.addLayout(buttons)
        self._learned_line = HintLabel("")
        self._learned_line.searchable = False
        mute(self._learned_line)
        layout.addWidget(self._learned_line)
        self._learned_view = QPlainTextEdit()
        self._learned_view.setReadOnly(True)
        self._learned_view.setLineWrapMode(QPlainTextEdit.NoWrap)
        self._learned_view.setFont(QFontDatabase.systemFont(QFontDatabase.FixedFont))
        self._learned_view.setAccessibleName(_("What Đoán dấu learned"))
        self._learned_view.searchable = False
        self._learned_view.hide()
        layout.addWidget(self._learned_view)
        layout.addLayout(self._corrections_line())
        layout.addWidget(self._corrections_table())
        self._learned_words = LearnedWords(
            self.dbus, lambda text, error: self._page_message(text, error=error)
        )
        layout.addWidget(self._learned_words)
        layout.addWidget(self._how_it_learns())
        layout.addStretch()

    def _corrections_line(self):
        line = QHBoxLayout()
        self._corrections_button = QPushButton(_("View the words it changes"))
        self._corrections_button.clicked.connect(self._toggle_corrections)
        line.addWidget(self._corrections_button)
        self._corrections_hint = HintLabel("")
        self._corrections_hint.searchable = False
        mute(self._corrections_hint)
        line.addWidget(self._corrections_hint, 1)
        return line

    def _corrections_table(self):
        table = QTableWidget(0, 3)
        table.setHorizontalHeaderLabels([_("Typed"), _("Becomes"), ""])
        header = table.horizontalHeader()
        header.setSectionResizeMode(0, QHeaderView.ResizeToContents)
        header.setSectionResizeMode(1, QHeaderView.Stretch)
        header.setSectionResizeMode(2, QHeaderView.ResizeToContents)
        table.verticalHeader().setVisible(False)
        table.setShowGrid(False)
        table.setSelectionMode(QAbstractItemView.NoSelection)
        table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        # Tab goes on to the buttons and out of the list; the arrow keys move between cells.
        table.setTabKeyNavigation(False)
        table.setAccessibleName(_("Words Đoán dấu changes"))
        table.setMaximumHeight(260)
        table.searchable = False
        table.hide()
        self._corrections_list = table
        self._corrections_shown = None
        return table

    def _show_corrections(self, opening=False):
        entries, why = self._corrections.entries()
        self._corrections_hint.setText(why or corrections_line(entries))
        if self._corrections_list.isHidden() and not opening:
            return
        if entries:
            self._fill_corrections(entries)
            return
        self._hide_corrections()
        if opening and why:
            self._page_message(why, error=True)

    def _fill_corrections(self, entries):
        table = self._corrections_list
        # Rebuilt buttons would take the keyboard focus away.
        if not table.isHidden() and entries == self._corrections_shown:
            return
        self._corrections_shown = entries
        table.setRowCount(0)
        table.setRowCount(len(entries))
        # A new button would be last on the page for Tab.
        before = table
        for row, entry in enumerate(entries):
            table.setItem(row, 0, QTableWidgetItem(entry.typed))
            table.setItem(row, 1, QTableWidgetItem(entry.meant))
            button = QPushButton(_("Stop changing"))
            button.setAccessibleName(_("Stop changing {}").format(entry.typed))
            button.clicked.connect(lambda _checked=False, typed=entry.typed: self._drop(typed))
            table.setCellWidget(row, 2, button)
            QWidget.setTabOrder(before, button)
            before = button
        table.show()
        self._corrections_button.setText(_("Hide the words it changes"))

    def _hide_corrections(self):
        self._corrections_shown = None
        self._corrections_list.hide()
        self._corrections_list.setRowCount(0)
        self._corrections_button.setText(_("View the words it changes"))

    def _toggle_corrections(self):
        if self._corrections_list.isHidden():
            self._show_corrections(opening=True)
        else:
            self._hide_corrections()

    def _drop(self, typed):
        # Its button goes with the row.
        self._corrections_button.setFocus()
        done, line = self._corrections.drop(typed)
        self._page_message(line, error=not done)
        self._show_corrections()

    def _how_it_learns(self):
        box = QWidget()
        layout = QVBoxLayout(box)
        layout.setContentsMargins(0, 4, 0, 0)
        toggle = QToolButton()
        toggle.setText(_("How it learns and where it is kept"))
        toggle.setToolButtonStyle(Qt.ToolButtonTextBesideIcon)
        toggle.setArrowType(Qt.RightArrow)
        toggle.setCheckable(True)
        toggle.setAutoRaise(True)
        layout.addWidget(toggle)
        lines = QWidget()
        lines_layout = QVBoxLayout(lines)
        lines_layout.setContentsMargins(toggle.iconSize().width() + 8, 0, 0, 0)
        for text in how_it_learns():
            line = HintLabel(text)
            line.searchable = False
            line.setTextInteractionFlags(Qt.TextSelectableByMouse)
            lines_layout.addWidget(line)
        lines.hide()
        layout.addWidget(lines)

        def show(on):
            toggle.setArrowType(Qt.DownArrow if on else Qt.RightArrow)
            lines.setVisible(on)

        toggle.toggled.connect(show)
        self._how_it_learns_toggle = toggle
        self._how_it_learns_lines = lines
        return box

    def _fill_learned_view(self):
        text, failed = self._learned.view()
        if failed:
            self._hide_learned_view()
            self._page_message(failed, error=True)
            return
        self._learned_view.setPlainText(text)
        self._learned_view.show()
        self._view_button.setText(_("Hide"))

    def _hide_learned_view(self):
        self._learned_view.hide()
        self._learned_view.clear()
        self._view_button.setText(_("View"))

    def _toggle_learned_view(self):
        if self._learned_view.isVisible():
            self._hide_learned_view()
        else:
            self._fill_learned_view()

    def _forget_learned(self):
        if not confirm(
            self,
            _("Forget what Đoán dấu learned?"),
            _(
                "Đoán dấu will guess from its table alone, as on a new machine, and keep only"
                " your own words. This cannot be undone."
            ),
            _("Forget all"),
        ):
            return
        forgot, line = self._learned.forget()
        self._page_message(line, error=not forgot)
        self.refresh_status()
