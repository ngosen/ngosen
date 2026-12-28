# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Macro Editor Page. Edits ngosen-macro-table.conf.
Implements UI with row reordering and Unikey macro file import/export.
"""

import os

from core.catalog import EXAMPLES, locked_by
from core.dbus_handler import NgoSenDBusHandler
from i18n import _
from qtpy.QtCore import QEvent, QItemSelectionModel, QModelIndex, QSignalBlocker, Qt
from qtpy.QtGui import QBrush, QColor, QIcon, QPalette
from qtpy.QtWidgets import (
    QAbstractItemView,
    QCheckBox,
    QFileDialog,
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

from core import chat_shorthand, macro_file, macro_templates, macros, page_status
from ui import brand
from ui.components import NoWheelComboBox, for_macros, without_auto_capitals
from ui.pages.base_editor import BaseEditorPage
from ui.pages.dynamic_settings import (
    CardWidget,
    HintLabel,
    read_failed_line,
    with_hint_and_example,
)
from ui.typography import mute, page_title

# The macro table's columns; Expand is ticked only on the built-in rows.
EXPAND, KEY, VALUE, SCOPE, SOURCE = range(5)
# The key cell of a row holds the macro's scope, so moving or editing the row keeps it.
SCOPE_ROLE = Qt.UserRole + 1
# The text cell shows one line; this holds the whole text.
TEXT_ROLE = Qt.UserRole + 2


class MacroEditorPage(BaseEditorPage):
    """UI for editing Ngó Sen macros."""

    def __init__(
        self,
        dbus_handler: NgoSenDBusHandler,
        parent=None,
        open_templates=None,
    ):
        """open_templates() returns the page for texts of several lines, now shown."""
        super().__init__(parent)
        self.open_templates = open_templates
        # The text typed before the box showed a macro of several lines, which it cannot edit.
        self._set_aside = None
        self.dbus = dbus_handler
        self.macros = macros.MacroTable(dbus_handler)
        self.chat = chat_shorthand.ChatShorthand(dbus_handler)
        self.chat_entries = None
        # What the preview showed, and the words to keep as typed with the next save.
        self._chat_seen = {}
        self._keep_on_save = None
        self._keep_failed = False
        self._filling = False
        self._setup_ui()
        self.load_data()

    def _setup_ui(self):
        main_layout = self._main_layout = self._scrolling_layout()

        title = page_title(_("Quick typing"))
        main_layout.addWidget(title)
        self._add_status_line(main_layout)

        # Macro behavior toggles
        toggles_card = CardWidget()
        toggles_layout = QVBoxLayout()
        self._hinted = {}
        self.cb_enable = QCheckBox(_("Enable Macro"))
        self.cb_enable.toggled.connect(self._on_item_changed)
        self.cb_enable.toggled.connect(lambda _checked: self._apply_locks())
        # The chat abbreviations do not follow this switch, so the engine is not asked for them.
        self.cb_enable.toggled.connect(lambda _checked: BaseEditorPage.refresh_status(self))
        self.cb_enable.toggled.connect(lambda _checked: self._paint_rows())
        toggles_layout.addWidget(self.cb_enable)

        self.search_input = QLineEdit()
        without_auto_capitals(self.search_input)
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

        input_layout = QGridLayout()
        self.input_key = QLineEdit()
        for_macros(without_auto_capitals(self.input_key))
        self.input_key.setPlaceholderText(_("Abbreviation (e.g. kg)"))
        self.input_key.setClearButtonEnabled(True)

        self.input_val = QLineEdit()
        for_macros(without_auto_capitals(self.input_val))
        self.input_val.setPlaceholderText(_("Full text (e.g. khô gà)"))
        self.input_val.setClearButtonEnabled(True)
        self.input_val.returnPressed.connect(self.on_add)
        self.input_val.textChanged.connect(self._on_text_typed)

        self.btn_add = QPushButton(QIcon.fromTheme("list-add"), _("Add"))
        self.btn_add.clicked.connect(self.on_add)
        self.input_key.textChanged.connect(self._update_add_button_icon)
        self.input_key.textChanged.connect(self._show_scope_of_key)
        self.input_val.textChanged.connect(self._update_add_button_icon)

        # One line each, so the boxes show their whole hint in the smallest window.
        key_label = QLabel(_("Abbreviation:"))
        key_label.setBuddy(self.input_key)
        input_layout.addWidget(key_label, 0, 0)
        input_layout.addWidget(self.input_key, 0, 1)
        value_label = QLabel(_("Expanded Text:"))
        value_label.setBuddy(self.input_val)
        input_layout.addWidget(value_label, 1, 0)
        input_layout.addWidget(self.input_val, 1, 1)
        self.input_scope = NoWheelComboBox()
        self._scope_is_of_row = False
        for scope in macros.SCOPES:
            self.input_scope.addItem(macros.scope_label(scope), scope)
        self.input_scope.currentIndexChanged.connect(lambda _i: self._update_add_button_icon())
        scope_label = QLabel(_("Use when:"))
        scope_label.setBuddy(self.input_scope)
        input_layout.addWidget(scope_label, 2, 0)
        input_layout.addWidget(self.input_scope, 2, 1, Qt.AlignLeft)
        input_layout.addWidget(self.btn_add, 2, 2)
        content_layout.addLayout(input_layout)
        self.scope_hint = self._muted_line(self.macros.scope_hint(), hidden=False)
        content_layout.addWidget(self.scope_hint)
        self.key_note = read_failed_line(_(macros.INVALID_KEY), False)
        content_layout.addWidget(self.key_note)
        content_layout.addLayout(self._templates_line())

        content_layout.addLayout(self._filter_line())

        # 2. Table Area
        self.table = QTableWidget(0, 5)
        # The page scrolls before the table gets too short to use.
        self.table.setMinimumHeight(180)
        self.table.setHorizontalHeaderLabels(
            [
                _("Expand"),
                _("Abbreviation"),
                _("Expanded Text"),
                _(macros.SCOPE_TITLE),
                _("Source"),
            ]
        )
        header = self.table.horizontalHeader()
        for col in (EXPAND, KEY, SCOPE, SOURCE):
            header.setSectionResizeMode(col, QHeaderView.ResizeToContents)
        header.setSectionResizeMode(VALUE, QHeaderView.Stretch)
        self.table.setSelectionBehavior(QAbstractItemView.SelectRows)
        self.table.setEditTriggers(QAbstractItemView.NoEditTriggers)
        self.table.setAlternatingRowColors(True)
        self.table.setAccessibleName(_("Macros"))
        self.apply_table_style()  # Apply custom table styling
        # Reachable with Tab, so Space can tick Expand and Enter loads the row into the editor.
        self.table.setFocusPolicy(Qt.StrongFocus)
        self.table.setTabKeyNavigation(False)
        self.table.installEventFilter(self)
        self.table.cellClicked.connect(self._on_cell_clicked)
        self.table.cellDoubleClicked.connect(lambda row, _column: self._open_lines_of(row))
        # Ctrl+arrow moves the current row without selecting it; the moves follow the selection.
        self.table.currentCellChanged.connect(lambda *_cells: self.update_button_states())
        self.table.itemChanged.connect(self._on_cell_changed)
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
        content_layout.addLayout(self._file_line())
        # On a line of its own: beside the buttons it wraps to three lines in a narrow window.
        self.file_hint = self._muted_line(_(macro_file.EMPTY_HINT))
        content_layout.addWidget(self.file_hint)
        self.builtin_hint = self._muted_line(_(chat_shorthand.BUILTIN_HINT))
        content_layout.addWidget(self.builtin_hint)
        self.chat_why = self._muted_line("")
        content_layout.addWidget(self.chat_why)
        brand.follow_theme(self.table, lambda _table: self._paint_rows())
        self.update_button_states()
        self.controls = {
            "EnableMacro": self.cb_enable,
            "ChatShorthand": self.cb_chat,
            "ChatShorthandInTerminals": self.cb_chat_terminals,
            "TimeFormat": self.input_time_format,
            "DateFormat": self.input_date_format,
        }

    def add_section(self, widget):
        """Puts another page's settings below the macros, in the same scroll area."""
        self._main_layout.addWidget(widget)
        # Under the title, where the other editions say how much typing is saved.
        for lift in ("lift_savings_note", "lift_bian_note"):
            note = getattr(widget, lift, lambda: None)()
            if note is not None:
                self._main_layout.insertWidget(self._main_layout.indexOf(self.status_line), note)

    def _templates_line(self):
        line = QHBoxLayout()
        self.btn_templates = QPushButton(_(macro_templates.OPEN))
        self.btn_templates.search_text = _(macro_templates.OPEN).rstrip("…")
        self.btn_templates.clicked.connect(
            lambda: self.open_templates and self.open_templates().open_first()
        )
        line.addWidget(self.btn_templates)
        hint = HintLabel(_(macro_templates.OPEN_HINT))
        hint.searchable = False
        mute(hint)
        line.addWidget(hint, 1)
        return line

    def _file_line(self):
        line = QHBoxLayout()
        self.btn_import = QPushButton(QIcon.fromTheme("document-import"), _("Add from a file…"))
        self.btn_import.clicked.connect(self.choose_import)
        self.btn_export = QPushButton(QIcon.fromTheme("document-export"), _("Save to a file…"))
        self.btn_export.clicked.connect(self.choose_export)
        line.addWidget(self.btn_import)
        line.addWidget(self.btn_export)
        line.addStretch()
        return line

    def choose_import(self):
        path, _filter = QFileDialog.getOpenFileName(
            self,
            _("Add Macros From a File"),
            os.path.expanduser("~"),
            _(macro_file.OPEN_FILTER),
        )
        if path:
            self.import_from(path)

    def choose_export(self):
        path, _filter = QFileDialog.getSaveFileName(
            self,
            _("Save Macros to a File"),
            os.path.join(os.path.expanduser("~"), macro_file.FILE_NAME),
            _(macro_file.FILTER),
        )
        if path:
            self.export_to(path)

    def import_from(self, path):
        # fcitx5 may have been restarted since the page last read the table.
        self.read_again()
        if self.macros.read_failed:
            self._page_message(macros.read_failed_text(), error=True)
            return
        try:
            found = macro_file.read(path)
        except (OSError, ValueError) as e:
            self._page_message(macro_file.error_text(path, e), error=True)
            return
        before = self._shown_values()[1]
        merged = macro_file.merge(before, found.entries)
        if not self.macros.can_save_scopes(merged.entries):
            self._page_message(macros.older_engine_text(), error=True)
            return
        details = macro_file.details_text(merged, found.skipped)
        action = None
        if merged.differing:
            action = (_("Use the File's Text"), lambda: self._take_from_file(merged.differing))
        if not merged.added:
            text = " ".join(filter(None, [macro_file.nothing_new_text(path), details]))
            self._page_message(text, keep=True, action=action)
            return
        if not self._put_own(merged.entries):
            return
        name = os.path.basename(path)
        self._page_message(
            " ".join(filter(None, [macro_file.added_text(name, merged), details])),
            undo=lambda: self._put_own(before, undoing=True),
            action=action,
        )

    def _take_from_file(self, differing):
        before = self._shown_values()[1]
        if self._put_own(macro_file.take_from_file(before, differing)):
            keys = [entry["Key"] for entry in differing]
            self._page_message(
                macro_file.took_text(keys), undo=lambda: self._put_own(before, undoing=True)
            )

    def _put_own(self, entries, undoing=False):
        """Shows `entries` as the user's macros and saves them; False when saving failed."""
        before = self._shown_values()[1]
        self._show_own(entries)
        done = self.save_data()
        if not done:
            # Left in the table, the rows would be saved by the window's next try.
            self._show_own(before)
            if not undoing:
                self._page_message(_("Could not save. Check that fcitx5 is running."), error=True)
        self._on_item_changed()
        self._update_add_button_icon()
        self.refresh_status()
        return done

    # What the page for texts of several lines edits.

    def entries(self):
        return self._shown_values()[1]

    def put(self, entries):
        return self._put_own(entries)

    def can_read(self):
        return not self.macros.read_failed

    def can_save_scope(self, scope):
        return not self.macros.read_failed and self.macros.can_save_scope(scope)

    def _show_own(self, entries):
        self._filling = True
        try:
            for row in reversed(range(self._own_rows())):
                self.table.removeRow(row)
            for entry in entries:
                self.upsert_row(
                    entry["Key"], entry["Value"], sort=False, scope=macros.scope_of(entry)
                )
        finally:
            self._filling = False
        self.on_search_changed()

    def export_to(self, path):
        if self.macros.read_failed:
            # The table then shows empty, which must not replace a file.
            self._page_message(macros.read_failed_text(), error=True)
            return
        entries = self._shown_values()[1]
        try:
            macro_file.write(path, entries)
        except OSError as e:
            self._page_message(macro_file.error_text(path, e), error=True)
            return
        self._page_message(macro_file.saved_text(os.path.basename(path), len(entries)))

    def _filter_line(self):
        line = QHBoxLayout()
        self.filter_box = NoWheelComboBox()
        for kind, title in chat_shorthand.FILTERS:
            self.filter_box.addItem(_(title), kind)
        self.filter_box.currentIndexChanged.connect(lambda _index: self.on_search_changed())
        label = QLabel(_("Show:"))
        label.setBuddy(self.filter_box)
        # The filter is not a setting to find.
        label.searchable = False
        line.addWidget(label)
        line.addWidget(self.filter_box)
        self.count_line = self._muted_line("", hidden=False)
        line.addWidget(self.count_line, 1)
        return line

    def _muted_line(self, text, hidden=True):
        label = HintLabel(text)
        label.searchable = False
        mute(label)
        # Only hide() here: show() before the label has a parent opens it as a window.
        if hidden:
            label.hide()
        return label

    def _chat_card(self):
        card = CardWidget()
        self.cb_chat = QCheckBox(_("Expand chat abbreviations"))
        self.cb_chat.toggled.connect(self._on_item_changed)
        self.cb_chat.toggled.connect(lambda _checked: self._apply_locks())
        self.cb_chat.toggled.connect(lambda _checked: self._paint_rows())
        self._hinted["ChatShorthand"] = with_hint_and_example(
            self.cb_chat, "ChatShorthand", EXAMPLES["ChatShorthand"]
        )[0]
        card.content_layout.addWidget(self._hinted["ChatShorthand"])
        card.content_layout.addWidget(self._chat_offer())
        card.content_layout.addWidget(self._chat_preview())
        self.cb_chat_terminals = QCheckBox(_("Also in terminals, with slip fixes"))
        self.cb_chat_terminals.toggled.connect(self._on_item_changed)
        self._hinted["ChatShorthandInTerminals"], _hint, self._terminal_keys = (
            with_hint_and_example(
                self.cb_chat_terminals,
                "ChatShorthandInTerminals",
                EXAMPLES["ChatShorthandInTerminals"],
            )
        )
        card.content_layout.addWidget(self._hinted["ChatShorthandInTerminals"])
        return card

    def _chat_offer(self):
        """In place of the switch while it is off: a button that lists the abbreviations first."""
        self.chat_offer_button = QPushButton(_(chat_shorthand.OFFER))
        self.chat_offer_button.setCheckable(True)
        self.chat_offer_button.setting_key = "ChatShorthand"
        self.chat_offer_button.toggled.connect(self._show_chat_preview)
        row = QWidget()
        line = QHBoxLayout(row)
        line.setContentsMargins(0, 0, 0, 0)
        line.addWidget(self.chat_offer_button)
        line.addStretch()
        hint = HintLabel(_(chat_shorthand.OFFER_HINT))
        mute(hint)
        self.chat_offer = QWidget()
        layout = QVBoxLayout(self.chat_offer)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.addWidget(row)
        layout.addWidget(hint)
        return self.chat_offer

    def _chat_preview(self):
        self.chat_preview = QWidget()
        self.chat_preview.hide()
        layout = QVBoxLayout(self.chat_preview)
        layout.setContentsMargins(0, 0, 0, 0)
        self.chat_preview_title = QLabel()
        self.chat_preview_title.setObjectName("CardTitle")
        self.chat_preview_title.searchable = False
        layout.addWidget(self.chat_preview_title)
        text = self.chat_preview_text = HintLabel("")
        mute(text)
        text.searchable = False
        layout.addWidget(text)
        self.chat_boxes_grid = QGridLayout()
        layout.addLayout(self.chat_boxes_grid)
        self.chat_boxes = []
        buttons = QHBoxLayout()
        self.chat_turn_on = QPushButton()
        self.chat_turn_on.clicked.connect(self._turn_on_chat)
        cancel = QPushButton(_("Not now"))
        cancel.clicked.connect(lambda: self.chat_offer_button.setChecked(False))
        note = QLabel(_(chat_shorthand.PREVIEW_NOTE))
        note.setWordWrap(True)
        note.searchable = False
        mute(note)
        buttons.addWidget(self.chat_turn_on)
        buttons.addWidget(cancel)
        buttons.addWidget(note, 1)
        layout.addLayout(buttons)
        return self.chat_preview

    def _show_chat_preview(self, shown):
        if shown:
            # Read now: a Ngó Sen started since the page opened has the list.
            self._show_builtin()
            self._fill_chat_boxes(self.chat_entries or [])
        self.chat_preview.setVisible(shown)

    def _fill_chat_boxes(self, entries):
        for box in self.chat_boxes:
            self.chat_boxes_grid.removeWidget(box)
            box.deleteLater()
        self.chat_boxes = []
        for index, entry in enumerate(entries):
            box = QCheckBox(f"{entry.key} → {entry.text}")
            box.searchable = False
            box.setChecked(not entry.kept)
            box.setProperty("key", entry.key)
            box.toggled.connect(lambda _checked: self._count_ticked())
            self.chat_boxes_grid.addWidget(box, index // 3, index % 3)
            self.chat_boxes.append(box)
        self.chat_preview_title.setText(chat_shorthand.preview_title(entries))
        self.chat_preview_text.setText(
            chat_shorthand.preview_text(self.cb_chat_terminals.isChecked())
        )
        self._chat_seen = self._ticked()
        self._count_ticked()

    def _ticked(self):
        return {box.property("key"): box.isChecked() for box in self.chat_boxes}

    def _follow_in_preview(self, key, expands):
        """Shows a word changed in the list the same way in an open preview."""
        for box in self.chat_boxes:
            if box.property("key") == key:
                with QSignalBlocker(box):
                    box.setChecked(expands)
                self._chat_seen[key] = expands
        self._count_ticked()

    def _count_ticked(self):
        ticked = sum(box.isChecked() for box in self.chat_boxes) if self.chat_boxes else None
        self.chat_turn_on.setText(chat_shorthand.turn_on_label(ticked))
        self.chat_turn_on.setEnabled(ticked != 0)

    def _turn_on_chat(self):
        entries, why = self.chat.entries()
        if self.chat_boxes and not entries:
            # Without the list, the words the user unticked could not be kept as typed.
            self._page_message(why or _("Could not turn off the ones you unticked."), error=True)
            return
        if entries and not self.chat_boxes:
            # Ngó Sen answered only now: show what it holds before turning anything on.
            self.chat_entries = None
            self._show_builtin()
            self._fill_chat_boxes(self.chat_entries or entries)
            return
        if entries:
            self._keep_on_save = chat_shorthand.kept_after(entries, self._chat_seen, self._ticked())
        self._keep_failed = False
        self.cb_chat.setChecked(True)
        # Saved now, so Undo takes back the switch and the words together.
        saved = getattr(self.window(), "save_pending", self.save_data)()
        if saved is False:
            if self._keep_failed:
                self._page_message(_("Could not turn off the ones you unticked."), error=True)
            return
        self.chat_offer_button.setChecked(False)
        self.chat_entries = None
        self._show_builtin()
        self.cb_chat.setFocus(Qt.OtherFocusReason)

    def _show_chat_switch(self):
        """Shows the switch while chat abbreviations are on, and the offer while they are off."""
        on = self.cb_chat.isChecked()
        self._hinted["ChatShorthand"].setVisible(on)
        self.chat_offer.setVisible(not on)
        if on:
            self.chat_offer_button.setChecked(False)

    def _builtin(self, row):
        """The built-in abbreviation a row shows, or None for a macro of the user's."""
        item = self.table.item(row, KEY)
        return item.data(Qt.UserRole) if item else None

    def _own_rows(self):
        """How many rows hold the user's macros; the built-in ones come after them."""
        for row in range(self.table.rowCount()):
            if self._builtin(row):
                return row
        return self.table.rowCount()

    def _show_builtin(self):
        """Lists the built-in abbreviations as the running Ngó Sen holds them."""
        entries, why = self.chat.entries()
        self.chat_why.setText(why or "")
        self.chat_why.setVisible(bool(why))
        if entries != self.chat_entries:
            self.chat_entries = entries
            self._fill_builtin(entries or [])
        self._paint_rows()

    def _fill_builtin(self, entries):
        picked = self._builtin(self.table.currentRow())
        own = self._own_rows()
        self._filling = True
        try:
            self.table.setRowCount(own)
            self.table.setRowCount(own + len(entries))
            for row, entry in enumerate(entries, own):
                check = QTableWidgetItem()
                check.setFlags(Qt.ItemIsUserCheckable | Qt.ItemIsSelectable | Qt.ItemIsEnabled)
                check.setCheckState(Qt.Unchecked if entry.kept else Qt.Checked)
                check.setData(Qt.AccessibleTextRole, _("Expand {}").format(entry.key))
                self.table.setItem(row, EXPAND, check)
                key = QTableWidgetItem(entry.key)
                key.setData(Qt.UserRole, entry)
                self.table.setItem(row, KEY, key)
                self.table.setItem(row, VALUE, QTableWidgetItem(entry.text))
                self.table.setItem(row, SCOPE, QTableWidgetItem())
                self.table.setItem(row, SOURCE, QTableWidgetItem())
                if picked and picked.key == entry.key:
                    self.table.selectRow(row)
        finally:
            self._filling = False
        self.on_search_changed()
        self.update_button_states()

    def _paint_rows(self):
        """Mutes the rows a switch leaves unused and the built-in ones a macro of the user's hides."""
        if self.table is None or not hasattr(self, "builtin_hint"):
            return
        muted = self.table.palette().color(QPalette.Text)
        muted.setAlphaF(0.55)
        # The engine looks up the user's macros only while they are turned on.
        own = (
            chat_shorthand.own_keys(self._shown_values()[1])
            if self.cb_enable.isChecked()
            else set()
        )
        self._filling = True
        try:
            for row in range(self.table.rowCount()):
                entry = self._builtin(row)
                shadowed = bool(entry) and entry.key.lower() in own
                if entry:
                    dim = shadowed or not self.cb_chat.isChecked()
                    flags = Qt.ItemIsUserCheckable | Qt.ItemIsSelectable
                    self.table.item(row, EXPAND).setFlags(
                        flags if shadowed else flags | Qt.ItemIsEnabled
                    )
                else:
                    dim = not self.cb_enable.isChecked()
                source = self.table.item(row, SOURCE)
                if source:
                    source.setText(chat_shorthand.source(bool(entry), shadowed))
                for col in (KEY, VALUE, SCOPE, SOURCE):
                    item = self.table.item(row, col)
                    if item:
                        item.setData(Qt.ForegroundRole, QBrush(muted) if dim else None)
        finally:
            self._filling = False
        own_rows = self._own_rows()
        self.count_line.setText(chat_shorthand.count_line(own_rows, self.chat_entries))
        self.btn_export.setEnabled(bool(own_rows))
        self.file_hint.setVisible(not own_rows)

    def _on_cell_changed(self, item):
        if self._filling or item.column() != EXPAND:
            return
        entry = self._builtin(item.row())
        expands = item.checkState() == Qt.Checked
        if entry and expands == entry.kept:
            self._set_expands(entry.key, expands)

    def _set_expands(self, key, expands, undoing=False):
        """Asks Ngó Sen to expand a built-in abbreviation or keep it as typed, and shows the result."""
        done, line = self.chat.set_expands(key, expands)
        if done:
            self.chat_entries = [
                entry._replace(kept=not expands) if entry.key == key else entry
                for entry in self.chat_entries or []
            ]
        else:
            # A failed write can still change what Ngó Sen holds in memory.
            entries = self.chat.entries()[0]
            if entries is not None and entries != self.chat_entries:
                self.chat_entries = entries
                self._fill_builtin(entries)
        self._mark_builtin(key)
        if done:
            self._follow_in_preview(key, expands)
        if not undoing:
            undo = (lambda: self._set_expands(key, not expands, undoing=True)) if done else None
            self._page_message(line, error=not done, undo=undo)
        return done

    def _mark_builtin(self, key):
        """Shows the row of a built-in abbreviation as the page last heard from Ngó Sen."""
        entry = next((e for e in self.chat_entries or [] if e.key == key), None)
        for row in range(self._own_rows(), self.table.rowCount()):
            if entry and self._builtin(row).key == key:
                self._filling = True
                try:
                    self.table.item(row, KEY).setData(Qt.UserRole, entry)
                    self.table.item(row, EXPAND).setCheckState(
                        Qt.Unchecked if entry.kept else Qt.Checked
                    )
                finally:
                    self._filling = False
        self.on_search_changed()
        self._paint_rows()

    def eventFilter(self, watched, event):
        if watched is not self.table or event.type() != QEvent.KeyPress:
            return super().eventFilter(watched, event)
        row = self.table.currentRow()
        if event.key() in (Qt.Key_Return, Qt.Key_Enter):
            if row >= 0 and not self.table.isRowHidden(row) and not self._open_lines_of(row):
                self.on_row_selected(row, KEY)
            return True
        # Space ticks Expand from any cell of the row, as the row is what the user moved to.
        if event.key() == Qt.Key_Space:
            item = None if self.table.isRowHidden(row) else self.table.item(row, EXPAND)
            if item and self._builtin(row) and item.flags() & Qt.ItemIsEnabled:
                checked = item.checkState() == Qt.Checked
                item.setCheckState(Qt.Unchecked if checked else Qt.Checked)
            return True
        return super().eventFilter(watched, event)

    def _page_message(self, text, error=False, undo=None, action=None, keep=False):
        # `keep` wraps a long message instead of cutting it to one line.
        window = self.window()
        if hasattr(window, "show_page_message"):
            window.show_page_message(text, undo=undo, error=error, action=action, keep=keep)

    def refresh_status(self):
        super().refresh_status()
        # Settings that could not be read say nothing about the input method.
        if self.settings is not None:
            keys = page_status.example(self.settings, "ChatShorthandInTerminals")
            self._terminal_keys.setText(keys)
        self._show_builtin()

    def control_for(self, key):
        """The widget that edits a setting, for the window to scroll to and focus."""
        if key == "ChatShorthand" and not self.cb_chat.isChecked():
            return self.chat_offer_button
        return self.controls.get(key)

    def value_of(self, key):
        return self._shown_options().get(key)

    def _follow(self, value_of):
        self.macros.follow(value_of)
        for key, box in (
            ("EnableMacro", self.cb_enable),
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
        self._show_chat_switch()

    def read_again(self):
        # A reload would drop a change waiting to be saved.
        if self.is_modified() or not self.macros.is_outdated():
            return False
        scope_untouched = self.input_scope.currentIndex() == 0
        self.load_data()
        # A newer engine may have given the macro being edited a scope.
        if scope_untouched:
            self._show_scope_of_key()
        return True

    def load_data(self):
        self._keep_on_save = None
        self.blockSignals(True)
        try:
            self.macros.load()
            self.scope_hint.setText(self.macros.scope_hint())
            self.read_failed_line.setVisible(self.macros.read_failed)
            self._show_options()
            self.table.setRowCount(0)
            # The built-in rows are filled again after the user's.
            self.chat_entries = None
            for item in self.macros.entries:
                self.upsert_row(item["Key"], item["Value"], sort=False, scope=macros.scope_of(item))
            self.on_search_changed()
            self._on_item_changed()
            self._update_add_button_icon()
        finally:
            self.blockSignals(False)
        self.refresh_status()

    def _show_options(self):
        options = self.macros.options
        self.cb_enable.setChecked(options["EnableMacro"])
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
        # The built-in rows belong to Ngó Sen and are never written to the macro table.
        for row in range(self._own_rows()):
            key_item = self.table.item(row, KEY)
            if key_item and key_item.text():
                scope = key_item.data(SCOPE_ROLE)
                entries.append(macros.row(key_item.text(), self._text_of(row), scope))
        return options, entries

    def restore_defaults(self):
        """Resets macros to default (empty table, enabled checkboxes)."""
        self.blockSignals(True)
        try:
            self.macros.reset()
            self._show_options()
            self.table.setRowCount(0)
            self.chat_entries = None
            self._show_builtin()
            self._on_item_changed()
        finally:
            self.blockSignals(False)

    def is_modified_from_default(self):
        return not macros.is_default(*self._shown_values())

    def is_modified(self):
        if self._keep_on_save is not None:
            return True
        return macros.state(*self._shown_values()) != self.macros.saved_state

    def keeps_words_on_save(self):
        """Whether the next save also changes which built-in abbreviations expand."""
        return self._keep_on_save is not None

    def save_data(self) -> bool:
        if self._keep_on_save is not None:
            # In the same save as the switch, after the window took what Undo goes back to; and
            # before it, so none the user unticked ever expands.
            keep, self._keep_on_save = self._keep_on_save, None
            if not self.chat.keep_only(keep):
                self._keep_failed = True
                with QSignalBlocker(self.cb_chat):
                    self.cb_chat.setChecked(False)
                self._apply_locks()
                return False
        self.macros.options, self.macros.entries = self._shown_values()
        return self.macros.save()

    def _find_row_by_key(self, key: str) -> int | None:
        """Finds row index for a given key. Returns None if not found."""
        # The typing core ignores the case of a macro key.
        key = key.lower()
        for r in range(self._own_rows()):
            item = self.table.item(r, KEY)
            if item and item.text().lower() == key:
                return r
        return None

    def _text_of(self, row):
        item = self.table.item(row, VALUE)
        if item is None:
            return ""
        text = item.data(TEXT_ROLE)
        return item.text() if text is None else text

    def _set_text(self, row, text):
        item = self.table.item(row, VALUE)
        item.setText(macros.summary(text))
        item.setData(TEXT_ROLE, text)

    def upsert_row(self, key: str, value: str, sort: bool = True, scope: str | None = None):
        """Sets the text of a macro, adding its row if new. Without a scope a row keeps its own."""
        row = self._find_row_by_key(key)
        if row is not None:
            if scope is not None:
                self._set_scope(row, scope)
            self._set_text(row, value)
            self._apply_row_highlight(row, key)
            if sort:
                self.on_search_changed()  # Re-apply filter
            self.update_button_states()
            self._on_item_changed()
            return

        # Insert new, after the user's macros and before the built-in ones.
        row = self._own_rows()
        self.table.insertRow(row)
        blank = QTableWidgetItem()
        blank.setFlags(Qt.ItemIsSelectable | Qt.ItemIsEnabled)
        self.table.setItem(row, EXPAND, blank)
        self.table.setItem(row, KEY, QTableWidgetItem(key))
        self.table.setItem(row, VALUE, QTableWidgetItem())
        self._set_text(row, value)
        self.table.setItem(row, SCOPE, QTableWidgetItem())
        self._set_scope(row, scope)
        self.table.setItem(row, SOURCE, QTableWidgetItem())
        self._apply_row_highlight(row, key)
        # Loading many rows filters and repaints once, after the last one.
        if sort:
            self.on_search_changed()
            self.update_button_states()
            self._on_item_changed()

    def _set_scope(self, row, scope):
        self.table.item(row, KEY).setData(SCOPE_ROLE, scope)
        self.table.item(row, SCOPE).setText(macros.scope_label(scope))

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
            tooltip = _(macros.INVALID_KEY)

        for col in range(self.table.columnCount()):
            item = self.table.item(row, col)
            if item:
                item.setBackground(bg_color)
                item.setToolTip(tooltip)
                # Show the icon beside the key
                if col == KEY:
                    item.setIcon(icon)
                else:
                    item.setIcon(QIcon())

    def on_search_changed(self):
        """Shows the rows that pass the filter and match the search text."""
        kind = self.filter_box.currentData()
        needle = self.search_input.text()
        for row in range(self.table.rowCount()):
            key_item = self.table.item(row, KEY)
            entry = self._builtin(row)
            key = key_item.text() if key_item else ""
            val = self._text_of(row)
            shown = chat_shorthand.shows(kind, bool(entry), entry and entry.kept, needle, key, val)
            self.table.setRowHidden(row, not shown)
        self._leave_hidden_rows()
        self._paint_rows()

    def _leave_hidden_rows(self):
        """Keeps Remove, the moves and Space away from rows the filter or search hides."""
        model = self.table.selectionModel()
        self._filling = True
        try:
            for index in model.selectedRows():
                if self.table.isRowHidden(index.row()):
                    model.select(index, QItemSelectionModel.Deselect | QItemSelectionModel.Rows)
            current = self.table.currentRow()
            if current >= 0 and self.table.isRowHidden(current):
                rows = range(self.table.rowCount())
                shown = next((r for r in rows if not self.table.isRowHidden(r)), None)
                index = self.table.model().index(shown, KEY) if shown is not None else QModelIndex()
                model.setCurrentIndex(index, QItemSelectionModel.NoUpdate)
        finally:
            self._filling = False
        self.update_button_states()

    def on_add(self):
        # Enter in the text box comes here too, past the checks that disable the button.
        if not self.btn_add.isEnabled():
            return
        key = self.input_key.text().strip()
        if self._set_aside is not None:
            row = self._find_row_by_key(key)
            scope = self.input_scope.currentData()
            picked = scope != self.table.item(row, KEY).data(SCOPE_ROLE)
            self._open_lines_of(row, scope if picked else None)
            return
        val = self.input_val.text().strip()

        self.upsert_row(key, val, scope=self.input_scope.currentData())
        self._clear_editor()
        self.input_key.setFocus()

    def _show_scope_of_key(self):
        """Shows the scope of the macro whose key is typed, so Update keeps it unless it is changed."""
        row = self._find_row_by_key(self.input_key.text().strip())
        if row is not None:
            scope = self.table.item(row, KEY).data(SCOPE_ROLE)
            self.input_scope.setCurrentIndex(max(self.input_scope.findData(scope), 0))
        elif self._scope_is_of_row:
            self.input_scope.setCurrentIndex(0)
        # A scope picked for a new key stays while that key is corrected.
        self._scope_is_of_row = row is not None

    def _on_text_typed(self, text):
        """Takes a pasted text of several lines to the page that has room for it."""
        if not macros.has_lines(text) or self._set_aside is not None:
            return
        text = macro_templates.clean(text)
        if not macros.has_lines(text) or self.open_templates is None:
            with QSignalBlocker(self.input_val):
                self.input_val.setText(text)
            return
        key, scope = self.input_key.text().strip(), self.input_scope.currentData()
        known = self._find_row_by_key(key) is not None
        self._clear_editor()
        page = self.open_templates()
        if known:
            page.open_key(key, text, scope)
        else:
            page.open_new(key, text, scope)

    def _clear_editor(self):
        self.input_key.clear()
        self.input_val.clear()
        self.input_scope.setCurrentIndex(0)

    def _open_lines_of(self, row, scope=None):
        """Opens a macro of several lines where all of it shows; False for any other row."""
        if row is None or self._builtin(row) or not macros.has_lines(self._text_of(row)):
            return False
        if self.open_templates is None:
            return False
        key = self.table.item(row, KEY).text()
        self._clear_editor()
        self.open_templates().open_key(key, scope=scope)
        return True

    def _show_lines_of_key(self, row):
        """Shows the first line of a macro of several lines without letting one line replace it."""
        text = self._text_of(row) if row is not None else ""
        if macros.has_lines(text):
            if self._set_aside is None:
                self._set_aside = self.input_val.text()
            shown = macros.summary(text)
        elif self._set_aside is not None:
            shown, self._set_aside = self._set_aside, None
        else:
            return
        with QSignalBlocker(self.input_val):
            self.input_val.setText(shown)
        self.input_val.setReadOnly(self._set_aside is not None)

    def _update_add_button_icon(self):
        """Changes the Add button icon to Update if key exists and handles validation."""
        key = self.input_key.text().strip()
        self._show_lines_of_key(self._find_row_by_key(key) if key else None)
        val = self.input_val.text().strip()
        is_invalid = macros.is_invalid_key(key)

        # Validation feedback for input field
        self.input_key.setStyleSheet("color: red;" if is_invalid else "")
        self.key_note.setVisible(is_invalid)

        # Disable button if key is invalid, empty, or value is empty
        # A row added to a table that was not read could never be saved.
        self.btn_add.setEnabled(
            not is_invalid
            and bool(key)
            and bool(val)
            and not self.macros.read_failed
            and self.macros.can_save_scope(self.input_scope.currentData())
        )

        found = self._find_row_by_key(key) is not None
        if self._set_aside is not None:
            self.btn_add.setIcon(QIcon.fromTheme("document-edit"))
            self.btn_add.setText(_("Edit template…"))
        elif found:
            self.btn_add.setIcon(QIcon.fromTheme("document-save"))
            self.btn_add.setText(_("Update"))
        else:
            self.btn_add.setIcon(QIcon.fromTheme("list-add"))
            self.btn_add.setText(_("Add"))

    def _on_cell_clicked(self, row, column):
        # Ticking Expand must not throw away what the user is typing in the editor.
        if column != EXPAND:
            self.on_row_selected(row, column)

    def on_row_selected(self, row, column):
        key_item = self.table.item(row, KEY)
        if key_item:
            self.input_key.setText(key_item.text())
        if self._set_aside is None:
            self.input_val.setText(self._text_of(row))
        # A key that was already typed sends no change.
        self._show_scope_of_key()
        self.update_button_states()

    def update_button_states(self):
        """Remove and the moves only touch the user's macros, which stay above the built-in rows."""
        if not hasattr(self, "builtin_hint"):
            return
        row = self._moving_row()
        own = self._own_rows()
        shown = self._shown_selection()
        self.btn_remove.setEnabled(any(r < own for r in shown))
        self.btn_up.setEnabled(0 < row < own)
        self.btn_down.setEnabled(0 <= row < own - 1)
        self.builtin_hint.setVisible(any(r >= own for r in shown))

    def _shown_selection(self):
        # Shift+arrow and Ctrl+A also select the rows the filter or search hides.
        rows = self.table.selectionModel().selectedRows()
        return {i.row() for i in rows if not self.table.isRowHidden(i.row())}

    def _moving_row(self):
        row = self.table.currentRow()
        return row if row in self._shown_selection() else -1

    def on_move_up(self):
        if 0 < self._moving_row() < self._own_rows():
            super().on_move_up()

    def on_move_down(self):
        if 0 <= self._moving_row() < self._own_rows() - 1:
            super().on_move_down()

    def on_remove(self):
        own = self._own_rows()
        rows = sorted((r for r in self._shown_selection() if r < own), reverse=True)
        if not rows:
            return
        for row in rows:
            self.table.removeRow(row)
        self.update_button_states()
        self._on_item_changed()
        self._update_add_button_icon()
        self._paint_rows()
