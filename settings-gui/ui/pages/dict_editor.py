# SPDX-FileCopyrightText: 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com>
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""
Dictionary Editor Page. Edits the user dictionary.
Implements UI with row reordering and TSV import/export.
"""

from core.dbus_handler import NgoSenDBusHandler
from i18n import _
from qtpy.QtCore import QItemSelectionModel, QSignalBlocker, QSize, QStringListModel, Qt
from qtpy.QtGui import QColor, QIcon
from qtpy.QtWidgets import (
    QAbstractItemView,
    QCheckBox,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListView,
    QMessageBox,
    QPushButton,
    QVBoxLayout,
)

from core import dictionary, page_status
from ui.components import without_auto_capitals
from ui.pages.base_editor import BaseEditorPage
from ui.pages.dynamic_settings import CardWidget, read_failed_line
from ui.typography import mute, page_title


class WordListModel(QStringListModel):
    """The dictionary words, with words the engine cannot use flagged."""

    item_size = QSize()

    def data(self, index, role=Qt.DisplayRole):
        if role == Qt.SizeHintRole:
            return self.item_size
        if role in (Qt.BackgroundRole, Qt.ToolTipRole, Qt.DecorationRole):
            if " " not in (super().data(index, Qt.DisplayRole) or ""):
                return None
            if role == Qt.BackgroundRole:
                color = QColor(Qt.red)
                color.setAlpha(60)
                return color
            if role == Qt.ToolTipRole:
                return _("Warning: Dictionary words should not contain spaces.")
            return QIcon.fromTheme("dialog-warning")
        return super().data(index, role)


class DictEditorPage(BaseEditorPage):
    """UI for editing the Ngó Sen dictionary."""

    def __init__(
        self,
        dbus_handler: NgoSenDBusHandler,
        parent=None,
    ):
        super().__init__(parent)
        self.dbus = dbus_handler
        # Through a method, so tests can point the page at their own bundled words.
        self.dictionary = dictionary.Dictionary(dbus_handler, lambda: self._get_global_dict_path())
        self._is_loaded = False
        self._setup_ui()

    @property
    def words(self):
        return self.dictionary.words

    @words.setter
    def words(self, words):
        self.dictionary.words = words

    def _on_enable_toggled(self, checked):
        self.dictionary.enabled = checked

    def _get_global_dict_path(self) -> str:
        return dictionary.bundled_path()

    def _setup_ui(self):
        main_layout = self._scrolling_layout()

        title = page_title(_("Custom Dictionary"))
        main_layout.addWidget(title)

        explanation = QLabel(
            _(
                "Words in the custom dictionary will be excluded from 'Auto Restore Invalid Words'. Use this for names, technical terms, or words not yet in the built-in dictionary."
            )
        )
        explanation.setWordWrap(True)
        mute(explanation)
        main_layout.addWidget(explanation)
        self._add_status_line(main_layout)

        # Dictionary behavior toggles
        toggles_card = CardWidget()
        toggles_layout = QHBoxLayout()
        self.cb_enable = QCheckBox(_("Custom Dictionary"))
        self.cb_enable.setting_key = "EnableDictionary"
        self.cb_enable.toggled.connect(self._on_enable_toggled)
        self.cb_enable.toggled.connect(self._on_item_changed)
        self.cb_enable.toggled.connect(lambda _checked: self.refresh_status())
        toggles_layout.addWidget(self.cb_enable)
        toggles_layout.addStretch()

        self.search_input = QLineEdit()
        without_auto_capitals(self.search_input)
        self.search_input.setPlaceholderText(_("Search words..."))
        self.search_input.setClearButtonEnabled(True)
        self.search_input.setFixedWidth(200)
        self.search_input.textChanged.connect(self.on_search_changed)
        toggles_layout.addWidget(QLabel(_("Search:")))
        toggles_layout.addWidget(self.search_input)

        toggles_card.content_layout.addLayout(toggles_layout)
        main_layout.addWidget(toggles_card)

        # Main content area
        editor_card = CardWidget()
        content_layout = QVBoxLayout()
        editor_card.content_layout.addLayout(content_layout)
        main_layout.addWidget(editor_card)

        # 1. Input Row (Top)
        input_layout = QHBoxLayout()
        self.input_word = QLineEdit()
        without_auto_capitals(self.input_word)
        self.input_word.setPlaceholderText(_("Word (e.g. khongdau)"))
        self.input_word.setClearButtonEnabled(True)
        self.input_word.returnPressed.connect(self.on_add)

        self.btn_add = QPushButton(QIcon.fromTheme("list-add"), _("Add"))
        self.btn_add.clicked.connect(self.on_add)
        self.input_word.textChanged.connect(self._update_add_button_icon)

        input_layout.addWidget(QLabel(_("Word:")))
        input_layout.addWidget(self.input_word, 1)
        input_layout.addWidget(self.btn_add)
        content_layout.addLayout(input_layout)
        self.word_note = read_failed_line(_(dictionary.INVALID_WORD), False)
        content_layout.addWidget(self.word_note)

        # The view holds only the matching words; filtering in Qt would call the Python
        # data() of every word on each key press.
        self.model = WordListModel(self)
        self.list_view = QListView()
        # The page scrolls before the list gets too short to use.
        self.list_view.setMinimumHeight(180)
        self.list_view.setModel(self.model)
        self.list_view.setFlow(QListView.LeftToRight)
        self.list_view.setWrapping(True)
        self.list_view.setResizeMode(QListView.Adjust)
        self.list_view.setUniformItemSizes(True)
        # Uniform sizes ask only the first word, so every cell gets the full column width.
        self.model.item_size = QSize(144, self.fontMetrics().height() + 6)
        self.list_view.setGridSize(QSize(150, self.fontMetrics().height() + 10))
        self.list_view.setSelectionMode(QAbstractItemView.ExtendedSelection)
        self.list_view.setEditTriggers(QAbstractItemView.NoEditTriggers)
        self.list_view.clicked.connect(self.on_word_clicked)
        self.list_view.selectionModel().selectionChanged.connect(self.update_button_states)
        content_layout.addWidget(self.list_view)

        # 3. Bottom Toolbar
        toolbar_layout = QHBoxLayout()
        toolbar_layout.setContentsMargins(0, 5, 0, 0)

        self.btn_remove = QPushButton(QIcon.fromTheme("list-remove"), _("Remove"))
        self.btn_remove.clicked.connect(self.on_remove)

        toolbar_layout.addWidget(self.btn_remove)
        toolbar_layout.addStretch()

        content_layout.addLayout(toolbar_layout)
        self.update_button_states()

    def showEvent(self, event):
        super().showEvent(event)
        self._ensure_loaded()

    def _ensure_loaded(self):
        # The page sits behind a tab, so it may be built long before its words are read.
        if not self._is_loaded:
            self.load_data()

    def load_data(self):
        self.blockSignals(True)
        try:
            error = self.dictionary.load()
            self.cb_enable.setChecked(self.dictionary.enabled)
            if error:
                print(f"Failed to read dictionary {self.dictionary.path}: {error}")
                QMessageBox.warning(
                    self,
                    _("Warning"),
                    _(
                        "Failed to load dictionary completely: {}\nSaving is disabled to prevent data loss."
                    ).format(error),
                )
            self._show_words()
            self._is_loaded = True
        finally:
            self.blockSignals(False)
            self.on_search_changed()
            self.update_button_states()
            self.refresh_status()

    def _show_words(self):
        needle = self.search_input.text().strip().casefold()
        self.model.setStringList([w for w in self.words if needle in w.casefold()])
        self.update_button_states()

    def shown_words(self):
        return self.model.stringList()

    def flagged_words(self):
        rows = (self.model.index(r, 0) for r in range(self.model.rowCount()))
        return [i.data() for i in rows if i.data(Qt.BackgroundRole) is not None]

    def select_words(self, words):
        selection = self.list_view.selectionModel()
        selection.clearSelection()
        for r in range(self.model.rowCount()):
            index = self.model.index(r, 0)
            if index.data() in words:
                selection.select(index, QItemSelectionModel.Select)

    def update_button_states(self, *_args):
        self.btn_remove.setEnabled(self.list_view.selectionModel().hasSelection())

    def restore_defaults(self):
        """Turns the custom dictionary off and goes back to the bundled words."""
        self._ensure_loaded()
        self.blockSignals(True)
        try:
            self.dictionary.reset()
            self.cb_enable.setChecked(False)
            self._show_words()
            self._on_item_changed()
        finally:
            self.blockSignals(False)

    def is_modified_from_default(self):
        """Returns True if the dictionary is on or its words differ from the bundled ones."""
        self._ensure_loaded()
        return self.dictionary.is_modified_from_default()

    def _follow(self, value_of):
        self.dictionary.follow(value_of)
        with QSignalBlocker(self.cb_enable):
            self.cb_enable.setChecked(self.dictionary.enabled)

    def _shown_switches(self):
        return {"EnableDictionary": self.cb_enable.isChecked()}

    def _status_text(self, model):
        return page_status.dictionary_line(model)

    def is_modified(self):
        if not self._is_loaded:
            return False
        return self.dictionary.is_modified()

    def save_data(self) -> bool:
        try:
            return self.dictionary.save()
        except dictionary.LoadFailedError:
            QMessageBox.warning(
                self,
                _("Error"),
                _(
                    "Cannot save dictionary because loading failed earlier. Please fix the file format first."
                ),
            )
        except Exception as e:
            QMessageBox.warning(self, _("Error"), _("Failed to save dictionary: {}").format(e))
        return False

    def upsert_row(self, word: str, sort: bool = True):
        if word in self.words:
            return
        self.words.append(word)
        if sort:
            self.words.sort()
        self._show_words()
        self._on_item_changed()

    def _is_invalid_word(self, word: str) -> bool:
        """Checks if word contains spaces."""
        if not word:
            return False
        return " " in word

    def on_search_changed(self):
        self._show_words()

    def on_add(self):
        word = self.input_word.text().strip()
        if not word:
            return

        self.upsert_row(word)
        self.input_word.clear()
        self.input_word.setFocus()

    def _update_add_button_icon(self):
        """Handles validation and Add button state."""
        word = self.input_word.text().strip()
        is_invalid = self._is_invalid_word(word)

        self.input_word.setStyleSheet("color: red;" if is_invalid else "")
        self.word_note.setVisible(is_invalid)

        self.btn_add.setEnabled(not is_invalid and bool(word))

        if word in self.words:
            self.btn_add.setIcon(QIcon.fromTheme("document-save"))
            self.btn_add.setText(_("Exists"))
            self.btn_add.setEnabled(False)
        else:
            self.btn_add.setIcon(QIcon.fromTheme("list-add"))
            self.btn_add.setText(_("Add"))

    def on_word_clicked(self, index):
        self.input_word.setText(index.data())

    def on_remove(self):
        selected = {i.data() for i in self.list_view.selectionModel().selectedIndexes()}
        if not selected:
            return
        self.words = [w for w in self.words if w not in selected]
        self._show_words()
        self.update_button_states()
        self._on_item_changed()
        self._update_add_button_icon()
