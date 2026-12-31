# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What each app has of its own: one line per app that opens to its settings."""

from core.per_app_page import PerAppList
from i18n import _
from qtpy.QtCore import QSignalBlocker, Qt, QTimer
from qtpy.QtWidgets import (
    QCheckBox,
    QFormLayout,
    QFrame,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QScrollArea,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from core import per_app_page
from ui.components import Lines, NoWheelComboBox, Row
from ui.confirm import confirm
from ui.pages.dynamic_settings import HintLabel, with_hint_below
from ui.typography import emphasize, mute, page_title


def _label(text, *style, kind=QLabel):
    label = kind(text)
    label.setWordWrap(True)
    # An app name is shown as it is stored, never read as markup.
    label.setTextFormat(Qt.PlainText)
    # App names and values are the user's own, not settings to find.
    label.searchable = False
    for apply in style:
        apply(label)
    return label


class Header(QWidget):
    """The app's name and summary; a click anywhere on it opens or closes the row."""

    def __init__(self, toggle):
        super().__init__()
        self._toggle = toggle
        layout = QHBoxLayout(self)
        layout.setContentsMargins(10, 6, 6, 6)
        texts = QVBoxLayout()
        texts.setSpacing(0)
        self.name = _label("", emphasize)
        self.summary = _label("", mute)
        texts.addWidget(self.name)
        texts.addWidget(self.summary)
        layout.addLayout(texts, 1)
        self.arrow = QToolButton()
        self.arrow.setAutoRaise(True)
        self.arrow.clicked.connect(toggle)
        layout.addWidget(self.arrow)

    def mouseReleaseEvent(self, event):
        if event.button() == Qt.LeftButton and self.rect().contains(event.pos()):
            self._toggle()
        super().mouseReleaseEvent(event)


class ValueBox(QWidget):
    """A choice of one value, with a hint below it when there is something to say."""

    def __init__(self, name, on_pick):
        super().__init__()
        column = QVBoxLayout(self)
        column.setContentsMargins(0, 0, 0, 0)
        column.setSpacing(2)
        self.combo = NoWheelComboBox()
        self.combo.setAccessibleName(name)
        self.combo.activated.connect(self._picked)
        self.hint = _label("", mute, kind=HintLabel)
        column.addWidget(self.combo, 0, Qt.AlignLeft)
        column.addWidget(self.hint)
        self._on_pick = on_pick

    def _picked(self, index):
        value = self.combo.itemData(index)
        if value != per_app_page.MIXED:
            self._on_pick(value)

    def show_value(self, value, options, hint):
        combo = self.combo
        with QSignalBlocker(combo):
            if options != [(combo.itemData(i), combo.itemText(i)) for i in range(combo.count())]:
                combo.clear()
                for held, text in options:
                    combo.addItem(text, held)
            combo.setCurrentIndex(combo.findData(value))
        self.hint.setText(hint)
        self.hint.setVisible(bool(hint))
        combo.setAccessibleDescription(hint)


class AppRow(Row):
    """One app. Its controls stay for as long as the app is listed, so focus stays on them too."""

    def __init__(self, page, key):
        super().__init__()
        self.page = page
        self.key = key
        column = QVBoxLayout(self)
        column.setContentsMargins(0, 0, 0, 0)
        column.setSpacing(0)
        self.header = Header(self.toggle)
        column.addWidget(self.header)

        self.body = QWidget()
        body = QVBoxLayout(self.body)
        body.setContentsMargins(28, 0, 10, 10)
        body.setSpacing(6)
        # One form, so the boxes start at the same place.
        self.form = form = QFormLayout()
        form.setFieldGrowthPolicy(QFormLayout.FieldsStayAtSizeHint)
        self.mode = ValueBox(_("Mode"), lambda value: self.page.set_mode(key, value))
        form.addRow(_("Mode") + ":", self.mode)
        self.choices = {}
        for table, (_key, name) in per_app_page.CHOICES.items():
            box = ValueBox(_(name), lambda v, t=table: self.page.change("set_choice", key, t, v))
            form.addRow(_(name) + ":", box)
            self.choices[table] = box
        body.addLayout(form)

        self.switches = {}
        for table in per_app_page.SWITCHES:
            box = QCheckBox()
            box.searchable = False
            box.clicked.connect(lambda on, t=table: self.page.change("set_switch", key, t, on))
            line, hint = with_hint_below(box, "")
            hint.searchable = False
            body.addWidget(line)
            self.switches[table] = (box, hint, line)

        self.language = QWidget()
        language = QHBoxLayout(self.language)
        language.setContentsMargins(0, 0, 0, 0)
        self.language_text = _label("")
        self.forget = QPushButton(_("Forget"))
        self.forget.clicked.connect(lambda: self.page.forget_language(key))
        language.addWidget(self.language_text, 1)
        language.addWidget(self.forget)
        body.addWidget(self.language)

        last = QHBoxLayout()
        self.ident = _label("", mute)
        self.remove = QPushButton(_("Remove own settings"))
        self.remove.clicked.connect(lambda: self.page.remove(key))
        last.addWidget(self.ident, 1)
        last.addWidget(self.remove)
        body.addLayout(last)
        column.addWidget(self.body)
        self.set_open(False)

    def controls(self):
        """Everything Tab can reach, top to bottom."""
        boxes = [box for box, _hint, _line in self.switches.values()]
        choices = [self.mode.combo, *(c.combo for c in self.choices.values())]
        return [self.header.arrow, *choices, *boxes, self.forget, self.remove]

    def toggle(self):
        self.set_open(self.body.isHidden())

    def set_open(self, on):
        self.body.setVisible(on)
        self.header.arrow.setArrowType(Qt.UpArrow if on else Qt.DownArrow)
        self._name_arrow()

    def _name_arrow(self):
        action = _("Open settings of {}") if self.body.isHidden() else _("Close settings of {}")
        self.header.arrow.setAccessibleName(action.format(self.header.name.text()))
        self.header.arrow.setAccessibleDescription(self.header.summary.text())

    def update_from(self, row):
        self.header.name.setText(row.name)
        self.header.summary.setText(row.summary)
        self._name_arrow()
        self.mode.show_value(row.mode, row.modes, row.mode_hint)
        for choice in row.choices:
            box = self.choices[choice.table]
            box.show_value(choice.value, choice.options, choice.locked or choice.hint)
            box.combo.setEnabled(not choice.locked)
            box.setVisible(choice.shown)
            self.form.labelForField(box).setVisible(choice.shown)
        for switch in row.switches:
            box, hint, line = self.switches[switch.table]
            line.setVisible(switch.shown)
            box.setText(switch.title)
            box.setChecked(switch.on)
            box.setEnabled(not switch.locked)
            hint.setText(switch.locked or switch.hint)
            box.setAccessibleDescription(hint.text())
        self.language_text.setText(
            "{}: {}".format(_("Language by the switch key"), row.language) if row.language else ""
        )
        self.language.setVisible(bool(row.language))
        self.ident.setText(_("The app calls itself {}").format(row.ident))
        self.remove.setEnabled(row.removable)
        # Each starts with the button's own words, so voice control finds it by them.
        self.remove.setAccessibleName(_("Remove own settings of {}").format(row.name))
        self.forget.setAccessibleName(_("Forget the language of {}").format(row.name))


class PerAppPage(QWidget):
    def __init__(self, dbus_handler, parent=None):
        super().__init__(parent)
        self.dbus = dbus_handler
        self.list = PerAppList(dbus_handler)
        self.app_rows = {}
        # What "Add app…" lists while open, and its buttons by app key.
        self._offer = None
        self.offered = {}

        root = QVBoxLayout(self)
        root.setContentsMargins(0, 0, 0, 0)
        self.scroll = scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        root.addWidget(scroll)
        content = QWidget()
        layout = QVBoxLayout(content)
        layout.setContentsMargins(30, 20, 30, 20)
        layout.setSpacing(12)
        layout.setAlignment(Qt.AlignTop)
        scroll.setWidget(content)

        layout.addWidget(page_title(_("Per app")))
        layout.addWidget(mute(HintLabel(per_app_page.description())))
        self.older = _label(per_app_page.older_text(), kind=HintLabel)
        layout.addWidget(self.older)
        self.add = QPushButton(_("Add app…"))
        self.add.setCheckable(True)
        self.add.search_text = per_app_page.search_text()
        self.add.toggled.connect(self._show_offer)
        layout.addWidget(self.add, 0, Qt.AlignLeft)
        self.offer = Lines()
        self.offer.setMaximumWidth(620)
        self.offer.hide()
        layout.addWidget(self.offer)
        self.lines = Lines()
        self.lines.setMaximumWidth(620)
        self.empty = _label("", mute)
        self.empty.setContentsMargins(10, 8, 10, 8)
        self.lines.rows.addWidget(self.empty)
        layout.addWidget(self.lines)
        self._sections = layout
        self.load_data()

    def add_section(self, widget):
        """Puts another page's settings below the apps, in the same scroll area."""
        self._sections.addWidget(widget)

    def load_data(self):
        """Reads again from fcitx5; rows still listed keep their controls and focus."""
        self.list.load()
        self._show()
        if self.add.isChecked():
            # The user may have come back from opening the app to add.
            self._fill_offer()

    refresh_status = load_data

    def _show(self):
        read = self.list.found is not None
        rows = self.list.rows()
        self.older.setVisible(self.list.older)
        self.add.setEnabled(read and not self.list.older)
        text = per_app_page.empty_text(self.list.values) if read else ""
        self.empty.setText(text or per_app_page.read_failed_text())
        self.empty.setVisible(not rows)
        self._drop({row.key for row in rows})
        added = False
        for place, row in enumerate(rows):
            widget = self.app_rows.get(row.key)
            if widget is None:
                widget = self.app_rows[row.key] = AppRow(self, row.key)
                added = True
            # The empty text comes first in the layout.
            if self.lines.rows.indexOf(widget) != place + 1:
                self.lines.rows.insertWidget(place + 1, widget)
            widget.update_from(row)
            # Shown now rather than on the next event loop pass, so focus set below sticks even
            # while another window is active.
            widget.show()
        if added:
            self._order_tabs()

    def _drop(self, listed):
        order = [self.lines.rows.itemAt(i).widget() for i in range(self.lines.rows.count())]
        gone = [w for w in order if isinstance(w, AppRow) and w.key not in listed]
        focus = self.window().focusWidget()
        for widget in gone:
            if focus is not None and widget.isAncestorOf(focus):
                self._focus_near(order, widget, listed)
            del self.app_rows[widget.key]
            self.lines.rows.removeWidget(widget)
            widget.hide()
            widget.deleteLater()

    def _focus_near(self, order, gone, listed):
        # The app now in its place, else the one before, else the button that adds one.
        at = order.index(gone)
        near = [*order[at + 1 :], *reversed(order[:at])]
        left = (w for w in near if isinstance(w, AppRow) and w.key in listed)
        row = next(left, None)
        self._give_focus(row.header.arrow if row else self.add)

    def _order_tabs(self):
        # New controls join the end of the Tab order, after the window's bottom bar.
        before = self.add
        rows = [self.lines.rows.itemAt(i).widget() for i in range(self.lines.rows.count())]
        controls = [c for row in rows if isinstance(row, AppRow) for c in row.controls()]
        for control in [*self.offered.values(), *controls]:
            QWidget.setTabOrder(before, control)
            before = control
        getattr(self.window(), "keep_bottom_bar_last", lambda: None)()

    def _give_focus(self, widget):
        widget.setFocus(Qt.OtherFocusReason)
        # A row just added or opened is laid out only on the next pass, and an inactive window
        # does not scroll to its focus at all.
        QTimer.singleShot(0, self._reveal_focus)

    def _reveal_focus(self):
        widget = self.window().focusWidget()
        if widget is not None and self.scroll.widget().isAncestorOf(widget):
            self.scroll.ensureWidgetVisible(widget)

    def _show_offer(self, on):
        self.offer.setVisible(on)
        self._clear_offer()
        if on:
            self._fill_offer()
            if self.offered:
                self._give_focus(next(iter(self.offered.values())))

    def _clear_offer(self):
        rows = self.offer.rows
        while rows.count():
            widget = rows.takeAt(0).widget()
            widget.hide()
            widget.deleteLater()
        self._offer = None
        self.offered = {}

    def _fill_offer(self):
        offer = self.list.offer()
        if offer == self._offer:
            return
        focus = self.window().focusWidget()
        held = next((key for key, button in self.offered.items() if button is focus), None)
        self._clear_offer()
        self._offer = offer
        for key, name, listed in offer.apps:
            text = _("{} (already here)").format(name) if listed else name
            # A single & would become the button's shortcut.
            button = QPushButton(text.replace("&", "&&"))
            button.setFlat(True)
            button.setStyleSheet("text-align: left; padding: 6px 10px;")
            button.searchable = False
            button.clicked.connect(lambda _c=False, k=key: self.pick(k))
            self.offered[key] = button
            self.offer.rows.addWidget(button)
        note = _label(offer.note, mute, kind=HintLabel)
        note.setContentsMargins(10, 8, 10, 8)
        self.offer.rows.addWidget(note)
        if offer.open_check:
            check = QPushButton(_("Check my machine"))
            check.clicked.connect(lambda: self.window().show_page("check"))
            self.offered[""] = check
            self.offer.rows.addWidget(check, 0, Qt.AlignLeft)
        for button in self.offered.values():
            # Hidden until the next event loop pass otherwise, and focus would not stick.
            button.show()
        self._order_tabs()
        if held is not None:
            self._give_focus(self.offered.get(held, self.add))

    def open_app(self, app):
        """Opens the row of the app the tray menu was opened in; one that cannot have a row is ignored."""
        if key := per_app_page.offered_key(app):
            self.pick(key)

    def pick(self, key):
        """Opens the app's row, adding it when it is new."""
        self.list.add(key)
        self.add.setChecked(False)
        self.load_data()
        row = self.app_rows.get(key)
        if row is None:
            self._give_focus(self.add)
            return
        row.set_open(True)
        self._give_focus(row.mode.combo)

    def change(self, action, *args):
        """Runs a change of self.list, then shows and tells what came of it."""
        self._save_keys()
        message, error, undo = getattr(self.list, action)(*args)
        self._show()
        self._tell_window()
        tell = getattr(self.window(), "show_page_message", lambda *_a, **_k: None)
        tell(message, undo=undo and self._undo(undo), error=error)

    def _save_keys(self):
        # What a change does depends on the switch scope, which saves only after a pause.
        getattr(self.window(), "save_pending", lambda: None)()

    def _may_forget(self, key, removing=False):
        self._save_keys()
        return not self.list.empties_languages(key, removing) or confirm(
            self,
            _("Forget the last remembered language?"),
            _(
                "No app will have a remembered language left, so Ngó Sen also forgets the"
                " language it kept for open windows without a name."
            ),
            _("Forget"),
        )

    def set_mode(self, key, mode):
        if self._may_forget(key):
            self.change("set_mode", key, mode)
        else:
            # Puts the choice back to the mode still held.
            self._show()

    def remove(self, key):
        if self._may_forget(key, removing=True):
            self.change("remove", key)

    def forget_language(self, key):
        if not self._may_forget(key):
            return
        row = self.app_rows.get(key)
        self.change("forget_language", key)
        # The button goes with the language.
        if row is not None and self.app_rows.get(key) is row and row.language.isHidden():
            self._give_focus(row.remove)

    def _tell_window(self):
        # Other pages list the same apps, and Restore defaults depends on them.
        window = self.window()
        getattr(window, "per_app_changed", getattr(window, "read_per_app", lambda: None))()

    def _undo(self, undo):
        def take_back():
            result = undo()
            self._show()
            self._tell_window()
            return result

        return take_back
