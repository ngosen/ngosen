# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Macro Editor Page. Edits ngosen-macro-table.conf.
Implements UI with row reordering and TSV import/export.
"""

from core.catalog import HINTS, locked_by
from core.dbus_handler import NgoSenDBusHandler
from i18n import _
from qtpy.QtCore import QSignalBlocker, Qt
from qtpy.QtGui import QColor, QIcon
from qtpy.QtWidgets import (
    QAbstractItemView,
    QCheckBox,
    QGridLayout,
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

from core import chat_shorthand, macros, page_status
from ui.components import NoWheelComboBox
from ui.pages.base_editor import BaseEditorPage
from ui.pages.dynamic_settings import CardWidget, HintLabel, read_failed_line, with_hint_below
from ui.typography import mute, page_title


class MacroEditorPage(BaseEditorPage):
    """UI for editing Ngó Sen macros."""

    def __init__(
        self,
        dbus_handler: NgoSenDBusHandler,
        parent=None,
    ):
        super().__init__(parent)
        self.dbus = dbus_handler
        self.macros = macros.MacroTable(dbus_handler)
        self.chat = chat_shorthand.ChatShorthand(dbus_handler)
        self._setup_ui()
        self.load_data()

    def _setup_ui(self):
        main_layout = self._scrolling_layout()

        title = page_title(_("Macros"))
        main_layout.addWidget(title)
        self._add_status_line(main_layout)

        # Macro behavior toggles
        toggles_card = CardWidget()
        toggles_layout = QVBoxLayout()
        self._hinted = {}
        self.cb_enable = QCheckBox(_("Enable Macro"))
        self.cb_capitalize = QCheckBox(_("Capitalize Macro"))
        self.cb_enable_off_mode = QCheckBox(_("Macro in Off Mode"))
        self.cb_enable.toggled.connect(self._on_item_changed)
        self.cb_enable.toggled.connect(lambda _checked: self._apply_locks())
        # The chat abbreviations do not follow this switch, so the engine is not asked for them.
        self.cb_enable.toggled.connect(lambda _checked: BaseEditorPage.refresh_status(self))
        self.cb_capitalize.toggled.connect(self._on_item_changed)
        self.cb_enable_off_mode.toggled.connect(self._on_item_changed)
        toggles_layout.addWidget(self.cb_enable)
        for box, key in (
            (self.cb_capitalize, "CapitalizeMacro"),
            (self.cb_enable_off_mode, "EnableMacroInOffMode"),
        ):
            self._hinted[key] = with_hint_below(box, _(HINTS[key]))[0]
            toggles_layout.addWidget(self._hinted[key])

        self.search_input = QLineEdit()
        self.search_input.setPlaceholderText(_("Search macros..."))
        self.search_input.setClearButtonEnabled(True)
        self.search_input.setMaximumWidth(200)
        self.search_input.textChanged.connect(self.on_search_changed)

        toggles_card.content_layout.addLayout(toggles_layout)
        main_layout.addWidget(toggles_card)

        # Main content area
        editor_card = CardWidget()
        content_layout = QVBoxLayout()
        editor_card.content_layout.addLayout(content_layout)

        # Next to the switch it depends on; the macro table would push it far away.
        self.dynamic_card = dynamic_card = CardWidget()
        dynamic_layout = QVBoxLayout()

        # Hint text
        self.placeholder_hint = QLabel(_("Macros support dynamic placeholders: $TIME and $DATE."))
        self.placeholder_hint.setWordWrap(True)
        mute(self.placeholder_hint)
        dynamic_layout.addWidget(self.placeholder_hint)

        # Format Inputs
        fmt_container = QWidget()
        # One row each: side by side they overflow the smallest window on Breeze.
        fmt_grid = QGridLayout(fmt_container)
        fmt_grid.setContentsMargins(0, 5, 0, 0)
        fmt_grid.setColumnStretch(2, 1)

        # Time Format
        self.input_time_format = NoWheelComboBox()
        self.input_time_format.setEditable(False)
        self.input_time_format.currentIndexChanged.connect(self._on_item_changed)

        for fmt in macros.FORMATS["TimeFormat"]:
            self.input_time_format.addItem(_(macros.EXAMPLES[fmt]), fmt)

        self.time_label = QLabel(_("Time Format:"))
        self.time_label.setBuddy(self.input_time_format)
        fmt_grid.addWidget(self.time_label, 0, 0)
        fmt_grid.addWidget(self.input_time_format, 0, 1)

        # Date Format
        self.input_date_format = NoWheelComboBox()
        self.input_date_format.setEditable(False)
        self.input_date_format.currentIndexChanged.connect(self._on_item_changed)

        for fmt in macros.FORMATS["DateFormat"]:
            self.input_date_format.addItem(_(macros.EXAMPLES[fmt]), fmt)

        self.date_label = QLabel(_("Date Format:"))
        self.date_label.setBuddy(self.input_date_format)
        # Search then opens the formats, or the switch they wait for.
        self.placeholder_hint.setBuddy(self.input_time_format)
        fmt_grid.addWidget(self.date_label, 1, 0)
        fmt_grid.addWidget(self.input_date_format, 1, 1)

        dynamic_layout.addWidget(fmt_container)

        dynamic_card.content_layout.addLayout(dynamic_layout)
        main_layout.addWidget(dynamic_card)
        main_layout.addWidget(self._chat_card())
        main_layout.addWidget(editor_card)

        self.read_failed_line = read_failed_line(macros.read_failed_text(), False)
        content_layout.addWidget(self.read_failed_line)

        # 1. Input Row (Top)
        input_layout = QHBoxLayout()
        self.input_key = QLineEdit()
        self.input_key.setPlaceholderText(_("Abbreviation (e.g. kg)"))
        self.input_key.setClearButtonEnabled(True)

        self.input_val = QLineEdit()
        self.input_val.setPlaceholderText(_("Full text (e.g. khô gà)"))
        self.input_val.setClearButtonEnabled(True)
        self.input_val.returnPressed.connect(self.on_add)

        self.btn_add = QPushButton(QIcon.fromTheme("list-add"), _("Add"))
        self.btn_add.clicked.connect(self.on_add)
        self.input_key.textChanged.connect(self._update_add_button_icon)
        self.input_val.textChanged.connect(self._update_add_button_icon)

        key_label = QLabel(_("Abbreviation:"))
        key_label.setBuddy(self.input_key)
        input_layout.addWidget(key_label)
        input_layout.addWidget(self.input_key, 1)
        value_label = QLabel(_("Expanded Text:"))
        value_label.setBuddy(self.input_val)
        input_layout.addWidget(value_label)
        input_layout.addWidget(self.input_val, 2)
        input_layout.addWidget(self.btn_add)
        content_layout.addLayout(input_layout)

        # 2. Table Area
        self.table = QTableWidget(0, 2)
        # The page scrolls before the table gets too short to use.
        self.table.setMinimumHeight(180)
        self.table.setHorizontalHeaderLabels([_("Abbreviation"), _("Expanded Text")])
        self.table.horizontalHeader().setSectionResizeMode(0, QHeaderView.ResizeToContents)
        self.table.horizontalHeader().setSectionResizeMode(1, QHeaderView.Stretch)
        self.table.setSelectionBehavior(QAbstractItemView.SelectRows)
        self.table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        self.table.setAlternatingRowColors(True)
        self.apply_table_style()  # Apply custom table styling
        self.table.cellClicked.connect(self.on_row_selected)
        content_layout.addWidget(self.table)

        # 3. Bottom Toolbar
        toolbar_layout = QHBoxLayout()
        toolbar_layout.setContentsMargins(0, 5, 0, 0)

        self.btn_remove = QPushButton(QIcon.fromTheme("list-remove"), _("Remove"))
        self.btn_up = QPushButton(QIcon.fromTheme("go-up"), "")
        self.btn_up.setToolTip(_("Move Up"))
        self.btn_down = QPushButton(QIcon.fromTheme("go-down"), "")
        self.btn_down.setToolTip(_("Move Down"))

        self.btn_remove.clicked.connect(self.on_remove)
        self.btn_up.clicked.connect(self.on_move_up)
        self.btn_down.clicked.connect(self.on_move_down)

        toolbar_layout.addWidget(self.btn_remove)
        toolbar_layout.addWidget(self.btn_up)
        toolbar_layout.addWidget(self.btn_down)
        toolbar_layout.addStretch()
        toolbar_layout.addWidget(QLabel(_("Search:")))
        toolbar_layout.addWidget(self.search_input)

        content_layout.addLayout(toolbar_layout)
        self.update_button_states()
        self.controls = {
            "EnableMacro": self.cb_enable,
            "CapitalizeMacro": self.cb_capitalize,
            "EnableMacroInOffMode": self.cb_enable_off_mode,
            "ChatShorthand": self.cb_chat,
            "ChatShorthandInTerminals": self.cb_chat_terminals,
            "TimeFormat": self.input_time_format,
            "DateFormat": self.input_date_format,
        }

    def _chat_card(self):
        card = CardWidget()
        self.cb_chat = QCheckBox(_("Expand chat abbreviations"))
        self.cb_chat.toggled.connect(self._on_item_changed)
        self.cb_chat.toggled.connect(lambda _checked: self._apply_locks())
        self._hinted["ChatShorthand"] = with_hint_below(self.cb_chat, _(HINTS["ChatShorthand"]))[0]
        card.content_layout.addWidget(self._hinted["ChatShorthand"])
        self.cb_chat_terminals = QCheckBox(_("Also in terminals, with slip fixes"))
        self.cb_chat_terminals.toggled.connect(self._on_item_changed)
        self._hinted["ChatShorthandInTerminals"] = with_hint_below(
            self.cb_chat_terminals, _(HINTS["ChatShorthandInTerminals"])
        )[0]
        card.content_layout.addWidget(self._hinted["ChatShorthandInTerminals"])
        line = QHBoxLayout()
        self.chat_view_button = QPushButton(_("View the list"))
        self.chat_view_button.clicked.connect(self._toggle_chat_list)
        line.addWidget(self.chat_view_button)
        self.chat_line = HintLabel("")
        self.chat_line.searchable = False
        mute(self.chat_line)
        line.addWidget(self.chat_line, 1)
        card.content_layout.addLayout(line)
        self.chat_table = QTableWidget(0, 3)
        self.chat_table.setHorizontalHeaderLabels(
            [_("Abbreviation"), _("Expanded Text"), _("Kept as typed")]
        )
        header = self.chat_table.horizontalHeader()
        header.setSectionResizeMode(0, QHeaderView.ResizeToContents)
        header.setSectionResizeMode(1, QHeaderView.Stretch)
        header.setSectionResizeMode(2, QHeaderView.ResizeToContents)
        self.chat_table.verticalHeader().setVisible(False)
        self.chat_table.setShowGrid(False)
        self.chat_table.setSelectionMode(QAbstractItemView.NoSelection)
        self.chat_table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        # Tab goes on to the buttons and out of the list; the arrow keys move between cells.
        self.chat_table.setTabKeyNavigation(False)
        self.chat_table.setAlternatingRowColors(True)
        self.chat_table.setAccessibleName(_("Chat abbreviations"))
        self.chat_table.setMinimumHeight(180)
        self.chat_table.setMaximumHeight(260)
        # The built-in entries are not settings to find.
        self.chat_table.searchable = False
        self.chat_table.hide()
        card.content_layout.addWidget(self.chat_table)
        return card

    def _show_chat(self, opening=False):
        entries, why = self.chat.entries()
        self.chat_line.setText(why or chat_shorthand.kept_line(entries))
        if self.chat_table.isHidden() and not opening:
            return
        if entries is not None:
            self._fill_chat_list(entries)
            return
        self._hide_chat_list()
        if opening:
            self._page_message(why, error=True)

    def _fill_chat_list(self, entries):
        self.chat_table.setRowCount(0)
        self.chat_table.setRowCount(len(entries))
        # A new button would be last on the page for Tab.
        before = self.chat_table
        for row, entry in enumerate(entries):
            self.chat_table.setItem(row, 0, QTableWidgetItem(entry.key))
            self.chat_table.setItem(row, 1, QTableWidgetItem(entry.text))
            if not entry.kept:
                continue
            button = QPushButton(_("Expand again"))
            button.setAccessibleName(_("Expand {} again").format(entry.key))
            button.clicked.connect(lambda _checked=False, key=entry.key: self._expand_again(key))
            self.chat_table.setCellWidget(row, 2, button)
            QWidget.setTabOrder(before, button)
            before = button
        self.chat_table.show()
        self.chat_view_button.setText(_("Hide the list"))

    def _hide_chat_list(self):
        self.chat_table.hide()
        self.chat_table.setRowCount(0)
        self.chat_view_button.setText(_("View the list"))

    def _toggle_chat_list(self):
        if self.chat_table.isHidden():
            self._show_chat(opening=True)
        else:
            self._hide_chat_list()

    def _expand_again(self, key):
        # Its button goes with the row.
        self.chat_view_button.setFocus()
        done, line = self.chat.expand_again(key)
        self._page_message(line, error=not done)
        self._show_chat()

    def _page_message(self, text, error=False):
        window = self.window()
        if hasattr(window, "show_page_message"):
            window.show_page_message(text, error=error)

    def refresh_status(self):
        super().refresh_status()
        self._show_chat()

    def control_for(self, key):
        """The widget that edits a setting, for the window to scroll to and focus."""
        return self.controls.get(key)

    def value_of(self, key):
        return self._shown_options().get(key)

    def _follow(self, value_of):
        self.macros.follow(value_of)
        for key, box in (
            ("EnableMacro", self.cb_enable),
            ("CapitalizeMacro", self.cb_capitalize),
            ("EnableMacroInOffMode", self.cb_enable_off_mode),
            ("ChatShorthand", self.cb_chat),
            ("ChatShorthandInTerminals", self.cb_chat_terminals),
        ):
            with QSignalBlocker(box):
                box.setChecked(self.macros.options[key])
        self._apply_locks()

    def _shown_switches(self):
        return {"EnableMacro": self.cb_enable.isChecked()}

    def _status_text(self, model):
        return page_status.macro_line(model)

    def _apply_locks(self):
        for key, control in self.controls.items():
            self._hinted.get(key, control).setVisible(locked_by(key, self.value_of) is None)
        # The card holds only the formats and their hint.
        self.dynamic_card.setVisible(locked_by("TimeFormat", self.value_of) is None)

    def read_again(self):
        # A reload would drop a change waiting to be saved.
        if not self.macros.read_failed or self.is_modified():
            return False
        self.load_data()
        return True

    def load_data(self):
        self.blockSignals(True)
        try:
            self.macros.load()
            self.read_failed_line.setVisible(self.macros.read_failed)
            self._show_options()
            self.table.setRowCount(0)
            for item in self.macros.entries:
                self.upsert_row(item["Key"], item["Value"], sort=False)
            self.on_search_changed()
            self._update_add_button_icon()
        finally:
            self.blockSignals(False)
        self.refresh_status()

    def _show_options(self):
        options = self.macros.options
        self.cb_enable.setChecked(options["EnableMacro"])
        self.cb_capitalize.setChecked(options["CapitalizeMacro"])
        self.cb_enable_off_mode.setChecked(options["EnableMacroInOffMode"])
        self.cb_chat.setChecked(options["ChatShorthand"])
        self.cb_chat_terminals.setChecked(options["ChatShorthandInTerminals"])
        for combo, key in (
            (self.input_time_format, "TimeFormat"),
            (self.input_date_format, "DateFormat"),
        ):
            combo.setCurrentIndex(combo.findData(options[key]))
        self._apply_locks()

    def _shown_options(self):
        return {
            "EnableMacro": self.cb_enable.isChecked(),
            "CapitalizeMacro": self.cb_capitalize.isChecked(),
            "EnableMacroInOffMode": self.cb_enable_off_mode.isChecked(),
            "ChatShorthand": self.cb_chat.isChecked(),
            "ChatShorthandInTerminals": self.cb_chat_terminals.isChecked(),
            "TimeFormat": self.input_time_format.currentData(),
            "DateFormat": self.input_date_format.currentData(),
        }

    def _shown_values(self):
        # Read without storing: the main window asks is_modified() while load_data
        # is still filling the widgets from the model.
        options = self._shown_options()
        entries = []
        for row in range(self.table.rowCount()):
            key_item = self.table.item(row, 0)
            val_item = self.table.item(row, 1)
            if key_item and key_item.text():
                entries.append(
                    {"Key": key_item.text(), "Value": val_item.text() if val_item else ""}
                )
        return options, entries

    def restore_defaults(self):
        """Resets macros to default (empty table, enabled checkboxes)."""
        self.blockSignals(True)
        try:
            self.macros.reset()
            self._show_options()
            self.table.setRowCount(0)
            self._on_item_changed()
        finally:
            self.blockSignals(False)

    def is_modified_from_default(self):
        return not macros.is_default(*self._shown_values())

    def is_modified(self):
        return macros.state(*self._shown_values()) != self.macros.saved_state

    def save_data(self) -> bool:
        self.macros.options, self.macros.entries = self._shown_values()
        return self.macros.save()

    def _find_row_by_key(self, key: str) -> int | None:
        """Finds row index for a given key. Returns None if not found."""
        # The typing core ignores the case of a macro key.
        key = key.lower()
        for r in range(self.table.rowCount()):
            item = self.table.item(r, 0)
            if item and item.text().lower() == key:
                return r
        return None

    def upsert_row(self, key: str, value: str, sort: bool = True):
        # Update existing
        row = self._find_row_by_key(key)
        if row is not None:
            self.table.item(row, 1).setText(value)
            self._apply_row_highlight(row, key)
            if sort:
                self.on_search_changed()  # Re-apply filter
            self.update_button_states()
            self._on_item_changed()
            return

        # Insert new
        row = self.table.rowCount()
        self.table.insertRow(row)
        self.table.setItem(row, 0, QTableWidgetItem(key))
        self.table.setItem(row, 1, QTableWidgetItem(value))
        self._apply_row_highlight(row, key)
        self.on_search_changed()
        if sort:
            self.on_search_changed()  # Re-apply filter
        self.update_button_states()
        self._on_item_changed()

    def _apply_row_highlight(self, row: int, key: str):
        """Applies red background and warning icon to rows with invalid keys."""
        is_invalid = macros.is_invalid_key(key)
        bg_color = Qt.transparent
        tooltip = ""
        icon = QIcon()
        if is_invalid:
            # Use a soft red for warning background
            bg_color = QColor(Qt.red)
            bg_color.setAlpha(60)
            icon = QIcon.fromTheme("dialog-warning")
            tooltip = _("Macro keys cannot contain spaces or special characters.")

        for col in range(self.table.columnCount()):
            item = self.table.item(row, col)
            if item:
                item.setBackground(bg_color)
                item.setToolTip(tooltip)
                # Show icon in the first column
                if col == 0:
                    item.setIcon(icon)
                else:
                    item.setIcon(QIcon())

    def on_search_changed(self):
        """Filters the table rows based on the search input."""
        search_text = self.search_input.text().lower()
        for row in range(self.table.rowCount()):
            key_item = self.table.item(row, 0)
            val_item = self.table.item(row, 1)
            key = key_item.text().lower() if key_item else ""
            val = val_item.text().lower() if val_item else ""

            # Show row if either key or value matches search text
            self.table.setRowHidden(row, search_text not in key and search_text not in val)

    def on_add(self):
        key = self.input_key.text().strip()
        val = self.input_val.text().strip()
        if not key or not val:
            return

        self.upsert_row(key, val)
        self.input_key.clear()
        self.input_val.clear()
        self.input_key.setFocus()

    def _update_add_button_icon(self):
        """Changes the Add button icon to Update if key exists and handles validation."""
        key = self.input_key.text().strip()
        val = self.input_val.text().strip()
        is_invalid = macros.is_invalid_key(key)

        # Validation feedback for input field
        if is_invalid:
            self.input_key.setStyleSheet("color: red;")
            self.input_key.setToolTip(_("Macro keys cannot contain spaces or special characters."))
        else:
            self.input_key.setStyleSheet("")
            self.input_key.setToolTip("")

        # Disable button if key is invalid, empty, or value is empty
        # A row added to a table that was not read could never be saved.
        self.btn_add.setEnabled(
            not is_invalid and bool(key) and bool(val) and not self.macros.read_failed
        )

        found = self._find_row_by_key(key) is not None
        if found:
            self.btn_add.setIcon(QIcon.fromTheme("document-save"))
            self.btn_add.setText(_("Update"))
        else:
            self.btn_add.setIcon(QIcon.fromTheme("list-add"))
            self.btn_add.setText(_("Add"))

    def on_row_selected(self, row, column):
        key_item = self.table.item(row, 0)
        if key_item:
            self.input_key.setText(key_item.text())
        val_item = self.table.item(row, 1)
        if val_item:
            self.input_val.setText(val_item.text())
        self.update_button_states()
