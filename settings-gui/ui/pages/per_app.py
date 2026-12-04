# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps that have something of their own, each with a button to take it off."""

from core.per_app_page import PerAppList
from i18n import _
from qtpy.QtCore import Qt
from qtpy.QtWidgets import (
    QFrame,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QScrollArea,
    QVBoxLayout,
    QWidget,
)

from core import per_app_page
from ui.components import Lines, Row
from ui.confirm import confirm
from ui.pages.dynamic_settings import HintLabel
from ui.typography import emphasize, mute, page_title


def _label(text, *style):
    label = QLabel(text)
    label.setWordWrap(True)
    # App names and values are the user's own, not settings to find.
    label.searchable = False
    for apply in style:
        apply(label)
    return label


class PerAppPage(QWidget):
    def __init__(self, dbus_handler, parent=None):
        super().__init__(parent)
        self.dbus = dbus_handler
        self.list = PerAppList(dbus_handler)
        self._shown = None
        self._buttons = []

        root = QVBoxLayout(self)
        root.setContentsMargins(0, 0, 0, 0)
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        root.addWidget(scroll)
        content = QWidget()
        layout = QVBoxLayout(content)
        layout.setContentsMargins(30, 20, 30, 20)
        layout.setSpacing(12)
        layout.setAlignment(Qt.AlignTop)
        scroll.setWidget(content)

        self.title = page_title(_("Per app"))
        # Where focus goes when the last row it was on is gone.
        self.title.setFocusPolicy(Qt.TabFocus)
        layout.addWidget(self.title)
        self.hint = mute(HintLabel(""))
        layout.addWidget(self.hint)
        self.lines = Lines()
        self.lines.setMaximumWidth(620)
        layout.addWidget(self.lines)
        self.load_data()

    def load_data(self):
        """Reads again from fcitx5 and draws the list."""
        self._read()
        self._show()

    def refresh_status(self):
        """Follows what the keyboard changed while the window was open, without a needless redraw."""
        before = self._shown
        self._read()
        if self._key() != before:
            self._show()

    def _read(self):
        values = (self.dbus.get_config() or {}).get("values") or {}
        self._values = values
        self._loaded = self.list.load(values)

    def _key(self):
        if not self._loaded:
            return None
        return [(app.name, [(i.table, i.value) for i in items]) for app, items in self.list.apps()]

    def _show(self, focus=None):
        self._shown = self._key()
        self.hint.setText(per_app_page.description(self.list.each_app))
        rows = self.lines.rows
        while rows.count():
            widget = rows.takeAt(0).widget()
            widget.hide()
            widget.deleteLater()
        self._buttons = []
        apps = self.list.apps() if self._loaded else []
        if not apps:
            text = (
                per_app_page.empty_text(self._values)
                if self._loaded
                else per_app_page.read_failed_text()
            )
            empty = _label(text, mute)
            empty.setContentsMargins(10, 8, 10, 8)
            rows.addWidget(empty)
        for app, items in apps:
            rows.addWidget(self._app_row(app, items))
        if focus is not None:
            self._focus(*focus)

    def _app_row(self, app, items):
        row = Row()
        column = QVBoxLayout(row)
        column.setContentsMargins(10, 6, 6, 6)
        column.setSpacing(2)
        column.addWidget(_label(app.name, emphasize))
        buttons = []
        for index, item in enumerate(items):
            line = QHBoxLayout()
            line.addWidget(_label(f"{item.title}: {item.value}"), 1)
            if item.removable:
                button = QPushButton(item.button)
                button.setAccessibleName(item.accessible_name)
                button.clicked.connect(
                    lambda _c=False, i=item, a=len(self._buttons), n=len(buttons): self._remove(
                        i, a, n
                    )
                )
                line.addWidget(button)
                buttons.append(button)
            column.addLayout(line)
        self._buttons.append(buttons)
        return row

    def _focus(self, app_index, button_index):
        # The next button in reading order, else the one before, else the page title.
        flat = [b for buttons in self._buttons for b in buttons]
        before = sum(len(buttons) for buttons in self._buttons[:app_index])
        if app_index < len(self._buttons):
            before += min(button_index, len(self._buttons[app_index]))
        target = flat[min(before, len(flat) - 1)] if flat else self.title
        target.setFocus(Qt.OtherFocusReason)

    def _remove(self, item, app_index, button_index):
        if self.list.needs_confirm(item) and not confirm(
            self,
            _("Forget the last remembered language?"),
            _(
                "No app will have a remembered language left, so Ngó Sen also forgets the language"
                " it kept for open windows without a name."
            ),
            _("Forget"),
        ):
            return
        message, error, undo = self.list.remove(item)
        self._loaded = self.list.found is not None
        self._show(focus=(app_index, button_index))
        window = self.window()
        getattr(window, "read_per_app", lambda: None)()
        if undo is not None:
            undo = self._undo(undo)
        if hasattr(window, "show_page_message"):
            window.show_page_message(message, undo=undo, error=error)

    def _undo(self, undo):
        def take_back():
            result = undo()
            self._loaded = self.list.found is not None
            self._show()
            getattr(self.window(), "read_per_app", lambda: None)()
            return result

        return take_back
