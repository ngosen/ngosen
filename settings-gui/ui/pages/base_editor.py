# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Base class for Table-based editors (Macros, Keymap).
"""

from qtpy.QtCore import Qt
from qtpy.QtWidgets import (
    QFrame,
    QScrollArea,
    QVBoxLayout,
    QWidget,
)

from core import page_status
from ui.pages.dynamic_settings import HintLabel
from ui.typography import mute


class BaseEditorPage(QWidget):
    """Base UI for table-based editors."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self.table = None

    def _scrolling_layout(self):
        """The layout for the page's content; the page scrolls when the window is too small."""
        outer = QVBoxLayout(self)
        outer.setContentsMargins(0, 0, 0, 0)
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        outer.addWidget(scroll)
        content = QWidget()
        scroll.setWidget(content)
        layout = QVBoxLayout(content)
        layout.setContentsMargins(30, 20, 30, 20)
        layout.setSpacing(15)
        return layout

    def _add_status_line(self, layout):
        self.status_line = HintLabel("")
        self.status_line.setObjectName("StatusLine")
        self.status_line.searchable = False
        mute(self.status_line)
        self.status_line.hide()
        layout.addWidget(self.status_line)

    def refresh_status(self):
        """Shows why this page is not in use now, without rebuilding it."""
        model = self.settings = page_status.read(self.dbus)
        if model is None:
            self.status_line.hide()
            return
        if not self.is_modified():
            self._follow(model.value_of)
        model.current.update(self._shown_switches())
        text = self._status_text(model)
        self.status_line.setText(text)
        self.status_line.setVisible(bool(text))

    def apply_table_style(self):
        """Applies modern styling to the table and connects signals."""
        if not self.table:
            return

        self.table.setFocusPolicy(Qt.NoFocus)
        self.table.verticalHeader().setVisible(False)
        self.table.setShowGrid(False)
        self.table.itemSelectionChanged.connect(self.update_button_states)

    def _on_item_changed(self):
        """Notifies parent window of change."""
        main_win = self.window()
        if hasattr(main_win, "on_changed"):
            main_win.on_changed()
        self.update_button_states()

    def update_button_states(self):
        """Standard button state update logic."""
        if not self.table:
            return

        row = self.table.currentRow()
        count = self.table.rowCount()
        selected = len(self.table.selectedRanges()) > 0

        if hasattr(self, "btn_up"):
            self.btn_up.setEnabled(row > 0)
        if hasattr(self, "btn_down"):
            self.btn_down.setEnabled(0 <= row < count - 1)
        if hasattr(self, "btn_remove"):
            self.btn_remove.setEnabled(selected)

    def _swap_rows(self, row1, row2):
        """Swaps two rows in the table, preserving widgets if any."""
        for col in range(self.table.columnCount()):
            # Swap Items
            item1 = self.table.takeItem(row1, col)
            item2 = self.table.takeItem(row2, col)
            self.table.setItem(row1, col, item2)
            self.table.setItem(row2, col, item1)

            # Swap Widgets
            w1 = self.table.cellWidget(row1, col)
            w2 = self.table.cellWidget(row2, col)

            if w1:
                self.table.removeCellWidget(row1, col)
            if w2:
                self.table.removeCellWidget(row2, col)

            if w1:
                self.table.setCellWidget(row2, col, w1)
            if w2:
                self.table.setCellWidget(row1, col, w2)

    def on_move_up(self):
        row = self.table.currentRow()
        if row <= 0:
            return
        self._swap_rows(row, row - 1)
        self.table.selectRow(row - 1)
        self.update_button_states()
        self._on_item_changed()

    def on_move_down(self):
        row = self.table.currentRow()
        if row < 0 or row >= self.table.rowCount() - 1:
            return
        self._swap_rows(row, row + 1)
        self.table.selectRow(row + 1)
        self.update_button_states()
        self._on_item_changed()

    def on_remove(self):
        selected_ranges = self.table.selectedRanges()
        if not selected_ranges:
            return

        rows_to_delete = set()
        for r in selected_ranges:
            for i in range(r.topRow(), r.bottomRow() + 1):
                rows_to_delete.add(i)

        for row in sorted(list(rows_to_delete), reverse=True):
            self.table.removeRow(row)

        self.update_button_states()
        self._on_item_changed()
