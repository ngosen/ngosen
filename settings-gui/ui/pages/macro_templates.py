# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The user's macros with room for texts of several lines: the list, and the macro picked in it."""

from core.macro_templates import TERMINAL_NOTE, Templates
from i18n import _
from qtpy.QtCore import QEvent, QRect, QSignalBlocker, QSize, Qt
from qtpy.QtGui import QColor, QIcon, QPalette
from qtpy.QtWidgets import (
    QAbstractItemView,
    QApplication,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QMenu,
    QPlainTextEdit,
    QPushButton,
    QStyle,
    QStyledItemDelegate,
    QStyleOptionViewItem,
    QVBoxLayout,
)

from core import macro_templates, macros
from ui import brand
from ui.components import NoWheelComboBox, for_macros, without_auto_capitals
from ui.pages.base_editor import BaseEditorPage
from ui.pages.dynamic_settings import HintLabel
from ui.typography import mute, page_title

DRAFT = Qt.UserRole
PADDING = 6


def _redden(label):
    palette = label.palette()
    palette.setColor(QPalette.WindowText, QColor(brand.pick(label, brand.ERROR_BORDER)))
    label.setPalette(palette)


def _plain(text):
    label = QLabel(text)
    # What the user writes here is not a setting to find.
    label.searchable = False
    return label


class _TwoLines(QStyledItemDelegate):
    """The abbreviation with its number of lines, over the first line of the text."""

    def sizeHint(self, option, index):
        return QSize(0, 2 * option.fontMetrics.height() + 2 * PADDING)

    def paint(self, painter, option, index):
        option = QStyleOptionViewItem(option)
        self.initStyleOption(option, index)
        option.text = ""
        style = option.widget.style() if option.widget else QApplication.style()
        style.drawControl(QStyle.CE_ItemViewItem, option, painter, option.widget)
        draft = index.data(DRAFT)
        picked = bool(option.state & QStyle.State_Selected)
        color = option.palette.color(QPalette.HighlightedText if picked else QPalette.Text)
        area = option.rect.adjusted(PADDING + 2, PADDING, -PADDING - 2, -PADDING)
        height = option.fontMetrics.height()
        top = QRect(area.left(), area.top(), area.width(), height)
        painter.save()
        painter.setFont(option.font)
        painter.setPen(color)
        note = _note(draft)
        room = option.fontMetrics.horizontalAdvance(note) + PADDING if note else 0
        name = draft.key.strip() or _("Untitled template")
        painter.drawText(
            top.adjusted(0, 0, -room, 0),
            Qt.AlignLeft | Qt.AlignVCenter,
            option.fontMetrics.elidedText(name, Qt.ElideRight, top.width() - room),
        )
        if not picked:
            color.setAlphaF(0.65)
        painter.setPen(color)
        painter.drawText(top, Qt.AlignRight | Qt.AlignVCenter, note)
        line = option.fontMetrics.elidedText(
            macros.first_line(draft.value), Qt.ElideRight, area.width()
        )
        painter.drawText(top.translated(0, height), Qt.AlignLeft | Qt.AlignVCenter, line)
        painter.restore()


def _note(draft):
    if draft.is_changed():
        return _("Not saved")
    return macros.lines_text(draft.value) if macros.has_lines(draft.value) else ""


class MacroTemplatesPage(BaseEditorPage):
    """Edits the macros of `source`, the Quick typing page, which saves them."""

    def __init__(self, source, parent=None):
        super().__init__(parent)
        self.source = source
        self.templates = Templates(source)
        self.draft = None
        self._setup_ui()
        self.sync()

    def _setup_ui(self):
        layout = self._scrolling_layout()
        layout.addWidget(page_title(_("Your macros")))
        self.read_failed_line = HintLabel(macros.read_failed_text())
        self.read_failed_line.searchable = False
        self.read_failed_line.hide()
        layout.addWidget(self.read_failed_line)
        panes = QHBoxLayout()
        panes.setSpacing(12)
        panes.addLayout(self._list_pane(), 2)
        panes.addLayout(self._text_pane(), 3)
        layout.addLayout(panes, 1)

    def _list_pane(self):
        pane = QVBoxLayout()
        self.search = QLineEdit()
        without_auto_capitals(self.search)
        self.search.setPlaceholderText(_("Find an abbreviation or text"))
        self.search.setAccessibleName(_("Find an abbreviation or text"))
        self.search.setClearButtonEnabled(True)
        self.search.textChanged.connect(lambda _text: self._fill())
        pane.addWidget(self.search)
        self.list = QListWidget()
        self.list.setItemDelegate(_TwoLines(self.list))
        self.list.setSelectionMode(QAbstractItemView.SingleSelection)
        self.list.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self.list.setAccessibleName(_("Your macros"))
        self.list.setMinimumSize(150, 160)
        self.list.currentItemChanged.connect(self._on_picked)
        pane.addWidget(self.list, 1)
        self.empty = HintLabel("")
        self.empty.searchable = False
        mute(self.empty)
        pane.addWidget(self.empty)
        buttons = QHBoxLayout()
        self.btn_add = QPushButton(QIcon.fromTheme("list-add"), _("New template"))
        self.btn_add.clicked.connect(lambda: self.open_new())
        buttons.addWidget(self.btn_add)
        buttons.addStretch()
        self.btn_file = QPushButton(_("File"))
        menu = QMenu(self.btn_file)
        menu.addAction(_("Add from a file…"), self._import)
        self.export_action = menu.addAction(_("Save to a file…"), self._export)
        self.btn_file.setMenu(menu)
        buttons.addWidget(self.btn_file)
        pane.addLayout(buttons)
        return pane

    def _text_pane(self):
        pane = QVBoxLayout()
        self.key_label = _plain(_("Abbreviation:"))
        self.key = QLineEdit()
        for_macros(without_auto_capitals(self.key))
        self.key.setPlaceholderText(_("Abbreviation (e.g. kg)"))
        self.key_label.setBuddy(self.key)
        self.key.textEdited.connect(self._on_key_typed)
        self.key.editingFinished.connect(self.commit)
        self.key_note = self._problem_line()
        pane.addWidget(self.key_label)
        pane.addWidget(self.key)
        pane.addWidget(self.key_note)
        line = QHBoxLayout()
        self.text_label = _plain(_("Expanded Text:"))
        line.addWidget(self.text_label)
        line.addStretch()
        self.count = _plain("")
        mute(self.count)
        line.addWidget(self.count)
        pane.addLayout(line)
        self.text = for_macros(QPlainTextEdit())
        self.text.setTabChangesFocus(True)
        self.text.setMinimumSize(180, 120)
        self.text_label.setBuddy(self.text)
        self.text.textChanged.connect(self._on_text_typed)
        self.text.installEventFilter(self)
        pane.addWidget(self.text, 1)
        self.text_note = self._problem_line()
        pane.addWidget(self.text_note)
        self.note = HintLabel("")
        self.note.searchable = False
        mute(self.note)
        pane.addWidget(self.note)
        self.scope_label = _plain(_("Use when:"))
        self.scope = NoWheelComboBox()
        for scope in macros.SCOPES:
            self.scope.addItem(macros.scope_label(scope), scope)
        self.scope_label.setBuddy(self.scope)
        self.scope.currentIndexChanged.connect(lambda _index: self._on_scope())
        pane.addWidget(self.scope_label)
        line = QHBoxLayout()
        line.addWidget(self.scope)
        line.addStretch()
        pane.addLayout(line)
        line = QHBoxLayout()
        line.addStretch()
        self.btn_remove = QPushButton(QIcon.fromTheme("edit-delete"), _("Remove template"))
        self.btn_remove.clicked.connect(self._remove)
        line.addWidget(self.btn_remove)
        pane.addLayout(line)
        return pane

    @staticmethod
    def _problem_line():
        line = HintLabel("")
        line.searchable = False
        brand.follow_theme(line, _redden)
        line.hide()
        return line

    # The list

    def sync(self):
        """Shows the macros as they are saved now, with what is typed here and not saved yet."""
        self.templates.sync()
        self.read_failed_line.setVisible(self.source.macros.read_failed)
        self._fill()

    def load_data(self):
        self.sync()

    def refresh_status(self):
        self.sync()

    def _fill(self):
        found = self.templates.matching(self.search.text())
        if (
            self.draft in self.templates.drafts
            and self.draft not in found
            and self.draft.is_changed()
        ):
            found.append(self.draft)
        with QSignalBlocker(self.list):
            self.list.clear()
            for draft in found:
                item = QListWidgetItem()
                item.setData(DRAFT, draft)
                item.setData(Qt.AccessibleTextRole, f"{draft.key}, {macros.summary(draft.value)}")
                self.list.addItem(item)
                if draft is self.draft:
                    self.list.setCurrentItem(item)
        self.empty.setText("" if found or self.source.macros.read_failed else _("No macros found."))
        self.empty.setVisible(bool(self.empty.text()))
        saved = any(d.saved for d in self.templates.drafts)
        self.export_action.setEnabled(saved and self.source.can_read())
        self.btn_add.setEnabled(not self.source.macros.read_failed)
        if self.draft not in found:
            self._pick(found[0] if found else None)
        else:
            self._show()

    def _on_picked(self, item, _previous):
        if item is not None:
            self._pick(item.data(DRAFT))

    def _pick(self, draft):
        switched = draft is not self.draft
        if switched:
            self.commit()
            self.draft = draft
            if draft is not None:
                # Undo goes back to here.
                draft.opened = draft.saved
        if draft is not None:
            for row in range(self.list.count()):
                if self.list.item(row).data(DRAFT) is draft:
                    with QSignalBlocker(self.list):
                        self.list.setCurrentRow(row)
        self._show(switched)

    def _show(self, switched=False):
        draft = self.draft
        with QSignalBlocker(self.key), QSignalBlocker(self.text), QSignalBlocker(self.scope):
            if self.key.text() != (draft.key if draft else ""):
                self.key.setText(draft.key if draft else "")
            # Setting the same text again still drops the undo steps of the macro shown before.
            if switched or self._typed_text() != (draft.value if draft else ""):
                self.text.setPlainText(draft.value if draft else "")
            self.scope.setCurrentIndex(macros.SCOPES.index(draft.scope) if draft else 0)
        usable = draft is not None and not self.source.macros.read_failed
        for control in (self.key, self.text, self.scope, self.btn_remove):
            control.setEnabled(usable)
        self._show_state()

    def _show_state(self):
        """What the draft shown still needs, under the box it is about."""
        draft = self.draft
        key_problem = self.templates.key_problem(draft) if draft else ""
        text_problem = self.templates.text_problem(draft) if draft else ""
        for line, problem in ((self.key_note, key_problem), (self.text_note, text_problem)):
            line.setText(problem)
            line.setVisible(bool(problem))
        self.count.setText(
            macro_templates.length_text(draft.value) if draft and draft.value else ""
        )
        note = ""
        if draft and not key_problem and not text_problem:
            note = self.templates.problem(draft)
            if not note and macros.has_lines(draft.value):
                note = _(TERMINAL_NOTE)
        self.note.setText(note)
        self.note.setVisible(bool(note))
        item = self.list.currentItem()
        if item is not None and item.data(DRAFT) is draft:
            item.setData(Qt.AccessibleTextRole, f"{draft.key}, {macros.summary(draft.value)}")
        self.list.viewport().update()

    # Editing

    def _typed_text(self):
        # toPlainText() would turn no-break spaces into plain ones.
        text = self.text.document().toRawText()
        return text.replace("\u2029", "\n").replace("\u2028", "\n")

    def _on_key_typed(self, text):
        if self.draft is not None:
            self.draft.key = text
            self._show_state()

    def _on_text_typed(self):
        if self.draft is not None:
            self.draft.value = self._typed_text()
            self._show_state()

    def _on_scope(self):
        if self.draft is not None:
            self.draft.scope = self.scope.currentData()
            self.commit()

    def eventFilter(self, watched, event):
        # The text box's own menu takes the focus only for a while.
        if (
            watched is self.text
            and event.type() == QEvent.FocusOut
            and event.reason() != Qt.PopupFocusReason
        ):
            self.commit()
        return super().eventFilter(watched, event)

    def hideEvent(self, event):
        self.commit()
        # Minimizing the window hides the page too, but does not leave it.
        if not event.spontaneous():
            self.templates.drop_blank()
        super().hideEvent(event)

    def showEvent(self, event):
        super().showEvent(event)
        self.sync()

    def commit(self):
        """Saves the draft shown once it is whole; it is not saved while a key is being typed."""
        draft = self.draft
        if draft is None:
            return
        saved = self.templates.commit(draft)
        if saved:
            self._message(_("Saved “{}”.").format(draft.key.strip()), self._undo_of(draft))
        self._show_state()

    def _undo_of(self, draft):
        undo = self.templates.undo_of(draft)

        def run():
            done = undo()
            if draft not in self.templates.drafts:
                self.draft = None
            self._fill()
            self._show()
            return done

        return run

    def _remove(self):
        draft = self.draft
        row = self.list.currentRow()
        key = draft.key.strip()
        done, undo = self.templates.remove(draft)
        if not done:
            return
        self.draft = None
        self._fill()
        if self.list.count():
            self.list.setCurrentRow(min(row, self.list.count() - 1))
        if undo:

            def back():
                restored = undo()
                self._fill()
                return restored

            self._message(_("Removed “{}”.").format(key), back)

    def _message(self, text, undo):
        window = self.window()
        if hasattr(window, "show_page_message"):
            window.show_page_message(text, undo=undo, brief=True)

    # From the Quick typing page

    def open_key(self, key, value=None, scope=None):
        """Shows a saved macro, with a new text or scope for it when one is given."""
        self.templates.sync()
        draft = self.templates.find(key)
        if value is not None and draft.is_changed():
            # What is typed there and not saved stays; the new text waits beside it.
            self.open_new(key, value, scope)
            return
        self.search.clear()
        self._pick(draft)
        draft.value = draft.value if value is None else value
        draft.scope = scope or draft.scope
        self._fill()
        self._show()
        self.text.setFocus(Qt.OtherFocusReason)

    def open_first(self):
        """Starts a macro when there is none to show."""
        if self.source.can_read() and not self.templates.drafts:
            self.open_new()

    def open_new(self, key="", value="", scope=None):
        self.commit()
        self.search.clear()
        draft = self.templates.add(key, value, scope or macros.SCOPES[0])
        self._fill()
        self._pick(draft)
        (self.text if key else self.key).setFocus(Qt.OtherFocusReason)

    def unsaved_keys(self):
        """Names what would be lost if the window closed now."""
        self.commit()
        return [d.key.strip() or _("Untitled template") for d in self.templates.unsaved()]

    def _import(self):
        self.commit()
        self.source.choose_import()
        self.sync()

    def _export(self):
        self.commit()
        self.source.choose_export()
