# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Keymap Editor Page. Edits ngosen-custom-keymap.conf.
Implements custom keymap presets and TSV import/export.
"""

from core.dbus_handler import NgoSenDBusHandler
from i18n import _
from qtpy.QtCore import QSignalBlocker
from qtpy.QtGui import QIcon
from qtpy.QtWidgets import (
    QAbstractItemView,
    QCheckBox,
    QComboBox,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QLineEdit,
    QPushButton,
    QTableWidget,
    QTableWidgetItem,
    QVBoxLayout,
)

from core import keymap, page_status
from ui.components import NoWheelComboBox, without_auto_capitals
from ui.confirm import confirm
from ui.pages.base_editor import BaseEditorPage
from ui.pages.dynamic_settings import CardWidget, read_failed_line
from ui.typography import page_title


class KeymapEditorPage(BaseEditorPage):
    """UI for editing the Ngó Sen custom keymap."""

    def __init__(self, dbus_handler: NgoSenDBusHandler, parent=None):
        super().__init__(parent)
        self.dbus = dbus_handler
        self.keymap = keymap.Keymap(dbus_handler)
        self._setup_ui()
        self.load_data()

    def _setup_ui(self):
        main_layout = self._scrolling_layout()

        title = page_title(_("Keymap"))
        main_layout.addWidget(title)
        self._add_status_line(main_layout)

        # Configuration card
        config_card = CardWidget()
        config_layout = QVBoxLayout()

        # Row 1: Enable checkbox and Search
        top_row = QHBoxLayout()
        self.cb_enable = QCheckBox(_("Custom Keymap"))
        self.cb_enable.setting_key = "EnableCustomKeymap"
        self.cb_enable.toggled.connect(self._on_item_changed)
        self.cb_enable.toggled.connect(lambda _checked: self.refresh_status())
        top_row.addWidget(self.cb_enable)
        top_row.addStretch()

        self.search_input = QLineEdit()
        without_auto_capitals(self.search_input)
        self.search_input.setPlaceholderText(_("Search keys..."))
        self.search_input.setClearButtonEnabled(True)
        self.search_input.setFixedWidth(200)
        self.search_input.textChanged.connect(self.on_search_changed)
        top_row.addWidget(QLabel(_("Search:")))
        top_row.addWidget(self.search_input)
        config_layout.addLayout(top_row)

        # Row 2: Original Input Method (Preset)
        bottom_row = QHBoxLayout()
        bottom_row.addWidget(QLabel(_("Original Input Method:")))
        self.combo_preset = NoWheelComboBox()
        self.combo_preset.addItems(keymap.PRESETS.keys())
        bottom_row.addWidget(self.combo_preset)

        self.btn_load_preset = QPushButton(QIcon.fromTheme("document-import"), _("Apply Preset"))
        self.btn_load_preset.clicked.connect(self.on_load_preset)
        bottom_row.addWidget(self.btn_load_preset)
        bottom_row.addStretch()
        config_layout.addLayout(bottom_row)

        config_card.content_layout.addLayout(config_layout)
        main_layout.addWidget(config_card)

        # Editor card
        editor_card = CardWidget()
        editor_layout = QVBoxLayout()
        editor_card.content_layout.addLayout(editor_layout)
        main_layout.addWidget(editor_card)

        self.read_failed_line = read_failed_line(keymap.read_failed_text(), False)
        editor_layout.addWidget(self.read_failed_line)

        # Input Area
        input_layout = QHBoxLayout()
        self.input_key = QLineEdit()
        without_auto_capitals(self.input_key)
        self.input_key.setPlaceholderText(_("Key (Example: s)"))
        self.input_key.setMaxLength(1)
        self.input_key.setClearButtonEnabled(True)

        self.combo_action = NoWheelComboBox()
        for action_code, action_name in keymap.BAMBOO_ACTIONS:
            self.combo_action.addItem(action_name, action_code)

        self.btn_add = QPushButton(QIcon.fromTheme("list-add"), _("Add"))
        self.btn_add.setToolTip(_("Add Keymap"))
        self.btn_add.clicked.connect(self.on_add)
        self.input_key.textChanged.connect(self._update_add_button_icon)

        input_layout.addWidget(self.input_key)
        input_layout.addWidget(self.combo_action)
        input_layout.addWidget(self.btn_add)
        editor_layout.addLayout(input_layout)

        # Table
        self.table = QTableWidget(0, 2)
        # The page scrolls before the table gets too short to use.
        self.table.setMinimumHeight(180)
        self.table.setHorizontalHeaderLabels([_("Key"), _("Action")])
        self.table.horizontalHeader().setSectionResizeMode(0, QHeaderView.ResizeToContents)
        self.table.horizontalHeader().setSectionResizeMode(1, QHeaderView.Stretch)
        self.table.setSelectionBehavior(QAbstractItemView.SelectRows)
        self.table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        self.table.setAlternatingRowColors(True)
        self.apply_table_style()
        self.table.cellClicked.connect(self.on_row_selected)
        editor_layout.addWidget(self.table)

        # 3. Bottom Toolbar Layout
        toolbar_layout = QHBoxLayout()
        toolbar_layout.setContentsMargins(0, 5, 0, 0)

        self.btn_remove = QPushButton(QIcon.fromTheme("list-remove"), _("Remove"))
        self.btn_remove.setToolTip(_("Remove selected row"))
        self.btn_remove.clicked.connect(self.on_remove)

        toolbar_layout.addWidget(self.btn_remove)
        toolbar_layout.addStretch()

        editor_layout.addLayout(toolbar_layout)
        self.update_button_states()

    def read_again(self):
        # A reload would drop a change waiting to be saved.
        if not self.keymap.read_failed or self.is_modified():
            return False
        self.load_data()
        return True

    def load_data(self):
        self.blockSignals(True)
        try:
            self.keymap.load()
            self.read_failed_line.setVisible(self.keymap.read_failed)
            self.btn_load_preset.setEnabled(not self.keymap.read_failed)
            self.cb_enable.setChecked(self.keymap.enabled)
            self.table.setRowCount(0)
            for item in self.keymap.entries:
                self._add_row(item["Key"], item["Value"])
            self._update_add_button_icon()
        finally:
            self.blockSignals(False)
            self.on_search_changed()
            self.refresh_status()

    def _follow(self, value_of):
        self.keymap.follow(value_of)
        with QSignalBlocker(self.cb_enable):
            self.cb_enable.setChecked(self.keymap.enabled)

    def _shown_switches(self):
        return {"EnableCustomKeymap": self.cb_enable.isChecked()}

    def _status_text(self, model):
        return page_status.keymap_line(model)

    def restore_defaults(self):
        """Clears all custom keymap entries and turns the custom keymap off."""
        self.keymap.reset()
        self.cb_enable.setChecked(False)
        self.table.setRowCount(0)
        self._on_item_changed()

    def is_modified_from_default(self):
        return not keymap.is_default(*self._shown_values())

    def is_modified(self):
        return keymap.state(*self._shown_values()) != self.keymap.saved_state

    def _shown_values(self):
        # Read without storing: the main window asks is_modified() while load_data
        # is still filling the widgets from the model.
        entries = []
        for row in range(self.table.rowCount()):
            key_item = self.table.item(row, 0)
            combo_widget = self.table.cellWidget(row, 1)
            if key_item and combo_widget:
                entries.append({"Key": key_item.text(), "Value": combo_widget.currentData()})
        return self.cb_enable.isChecked(), entries

    def save_data(self) -> bool:
        self.keymap.enabled, self.keymap.entries = self._shown_values()
        return self.keymap.save()

    def on_search_changed(self):
        """Filters the table rows based on the search input."""
        search_text = self.search_input.text().lower()
        for row in range(self.table.rowCount()):
            key_item = self.table.item(row, 0)
            action_item = (
                self.table.cellWidget(row, 1)
                if isinstance(self.table.cellWidget(row, 1), QComboBox)
                else self.table.item(row, 1)
            )

            key = key_item.text().lower() if key_item else ""
            action = ""
            if isinstance(action_item, QComboBox):
                action = action_item.currentText().lower()
            elif action_item:
                action = action_item.text().lower()

            self.table.setRowHidden(row, search_text not in key and search_text not in action)

    def on_add(self):
        """Adds or updates a keymap entry."""
        key = self.input_key.text().strip()
        if not key:
            return

        self.upsert_row(key, self.combo_action.currentData())
        self.input_key.clear()
        self.input_key.setFocus()

    def upsert_row(self, key: str, action_code: str):
        """Adds or updates a row in the keymap table."""
        row = self._find_row_by_key(key)
        if row is not None:
            # Update existing
            cell_combo = self.table.cellWidget(row, 1)
            if cell_combo:
                idx = cell_combo.findData(action_code)
                if idx >= 0:
                    cell_combo.setCurrentIndex(idx)
            self._on_item_changed()
            return

        # Insert new
        self._add_row(key, action_code)
        self.on_search_changed()
        self.update_button_states()
        self._on_item_changed()

    def _find_row_by_key(self, key: str) -> int | None:
        """Finds row index for a given key. Returns None if not found."""
        for r in range(self.table.rowCount()):
            item = self.table.item(r, 0)
            if item and item.text() == key:
                return r
        return None

    def _update_add_button_icon(self, *_args):
        """Changes the Add button icon to Update if key exists."""
        key = self.input_key.text().strip()

        # Disable button if key is empty
        # A row added to a table that was not read could never be saved.
        self.btn_add.setEnabled(bool(key) and not self.keymap.read_failed)

        found = self._find_row_by_key(key) is not None
        if found:
            self.btn_add.setIcon(QIcon.fromTheme("document-save"))
            self.btn_add.setText(_("Update"))
            self.btn_add.setToolTip(_("Update Keymap"))
        else:
            self.btn_add.setIcon(QIcon.fromTheme("list-add"))
            self.btn_add.setText(_("Add"))
            self.btn_add.setToolTip(_("Add Keymap"))

    def on_load_preset(self):
        """Loads a predefined set of keymaps."""
        preset_name = self.combo_preset.currentText()
        if not confirm(
            self,
            _("Confirm"),
            _("This operation will replace all existing keys with ")
            + preset_name
            + _(". Are you sure?"),
            _("&Replace"),
        ):
            return

        self.table.setRowCount(0)
        for key, action_code in keymap.PRESETS.get(preset_name, []):
            self._add_row(key, action_code)
        self._on_item_changed()

    def _add_row(self, key: str, action_code: str):
        """Helper to insert a row and properly set the combobox."""
        row = self.table.rowCount()
        self.table.insertRow(row)
        self.table.setItem(row, 0, QTableWidgetItem(key))
        cell_combo = NoWheelComboBox()
        for code, name in keymap.BAMBOO_ACTIONS:
            cell_combo.addItem(name, code)

        idx = cell_combo.findData(action_code)
        if idx >= 0:
            cell_combo.setCurrentIndex(idx)

        cell_combo.currentIndexChanged.connect(self._on_item_changed)
        self.table.setCellWidget(row, 1, cell_combo)

    def on_row_selected(self, row, column):
        """Syncs the selected row data to the input fields."""
        key_item = self.table.item(row, 0)
        if key_item:
            self.input_key.setText(key_item.text())

        cell_combo = self.table.cellWidget(row, 1)
        if cell_combo:
            self.combo_action.setCurrentIndex(cell_combo.currentIndex())
