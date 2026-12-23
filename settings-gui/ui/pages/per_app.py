# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps that have something of their own, each with a button to take it off."""

from core.per_app_page import PerAppList
from i18n import _
from qtpy.QtCore import Qt, QTimer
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
    # An app name is shown as it is stored, never read as markup.
    label.setTextFormat(Qt.PlainText)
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
        # Per app, its buttons as (app key, table, button).
        self._buttons = []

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

        self.title = page_title(_("Per app"))
        # Where focus goes when the last row it was on is gone.
        self.title.setFocusPolicy(Qt.TabFocus)
        layout.addWidget(self.title)
        self.hint = mute(HintLabel(""))
        self.hint.setFocusPolicy(Qt.TabFocus)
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
        self._values = (self.dbus.get_config() or {}).get("values") or {}
        self._loaded = self.list.load(self._values)

    def _key(self):
        if not self._loaded:
            return None
        apps = [
            (i.key, i.table, i.app.name, i.value, i.removable)
            for _app, items in self.list.apps()
            for i in items
        ]
        return per_app_page.description(self.list.each_app), self._empty_text(), apps

    def _empty_text(self):
        if not self._loaded:
            return per_app_page.read_failed_text()
        return per_app_page.empty_text(self._values)

    def _show(self, focus=None):
        # A redraw the user did not ask for keeps focus on the button it was on.
        focus = focus or self._focused()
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
            empty = _label(self._empty_text(), mute)
            empty.setContentsMargins(10, 8, 10, 8)
            rows.addWidget(empty)
        for _app, items in apps:
            row = self._app_row(items)
            rows.addWidget(row)
            # Shown now rather than on the next event loop pass, so the focus set below sticks
            # even while another window is active.
            row.show()
        # New buttons join the end of the Tab order, after the window's bottom bar.
        getattr(self.window(), "keep_bottom_bar_last", lambda: None)()
        if focus is not None:
            self._focus(*focus)

    def _app_row(self, items):
        row = Row()
        column = QVBoxLayout(row)
        column.setContentsMargins(10, 6, 6, 6)
        column.setSpacing(2)
        column.addWidget(_label(items[0].app.name, emphasize))
        buttons = []
        index = len(self._buttons)
        for item in items:
            line = QHBoxLayout()
            line.addWidget(_label(f"{item.title}: {item.value}"), 1)
            if item.removable:
                button = QPushButton(item.button)
                button.setAccessibleName(item.accessible_name)
                button.clicked.connect(
                    lambda _c=False, k=item.key, t=item.table, a=index, n=len(buttons): (
                        self._clicked((k, t, a, n))
                    )
                )
                line.addWidget(button)
                buttons.append((item.key, item.table, button))
            column.addLayout(line)
        self._buttons.append(buttons)
        return row

    def _focused(self):
        """(app key, table, app position, button position) of the focused button, or None."""
        # The window's own record, which holds even while another window is active.
        widget = self.window().focusWidget()
        for a, buttons in enumerate(self._buttons):
            for n, (key, table, button) in enumerate(buttons):
                if button is widget:
                    return key, table, a, n
        return None

    def _focus(self, key, table, app_index, button_index):
        self._give_focus(self._target(key, table, app_index, button_index))

    def _target(self, key, table, app_index, button_index):
        # The same button, else the same app's button in that place, else the app now in its
        # place, else the one before, else the page title.
        for buttons in self._buttons:
            for k, t, button in buttons:
                if (k, t) == (key, table):
                    return button
        for buttons in self._buttons:
            if buttons and buttons[0][0] == key:
                return buttons[min(button_index, len(buttons) - 1)][2]
        later = [b for buttons in self._buttons[app_index:] for b in buttons]
        earlier = [b for buttons in self._buttons[:app_index] for b in buttons]
        return later[0][2] if later else earlier[-1][2] if earlier else self._landing()

    def _landing(self):
        # In a tab the title is hidden, and focus on a hidden widget falls to the bottom bar.
        return self.hint if self.title.isHidden() else self.title

    def _give_focus(self, widget):
        widget.setFocus(Qt.OtherFocusReason)
        # Rows added above push it down only when laid out on the next pass, and an inactive
        # window does not scroll to it at all, so it is scrolled to then.
        QTimer.singleShot(0, lambda: self._reveal(widget))

    def _reveal(self, widget):
        live = [b for buttons in self._buttons for _k, _t, b in buttons] + [self._landing()]
        if any(widget is b for b in live) and self.window().focusWidget() is widget:
            self.scroll.ensureWidgetVisible(widget)

    def _clicked(self, place):
        """place is (app key, table, app position, button position) of the clicked button."""
        key, table = place[:2]
        item = self.list.current(key, table)
        if item is not None and self.list.needs_confirm(item):
            if not confirm(
                self,
                _("Forget the last remembered language?"),
                _(
                    "No app will have a remembered language left, so Ngó Sen also forgets the"
                    " language it kept for open windows without a name."
                ),
                _("Forget"),
            ):
                self._focus(*place)
                return
            item = self.list.current(key, table)
        window = self.window()
        tell = getattr(window, "show_page_message", lambda *_a, **_k: None)
        if item is None:
            # Gone or unreadable since the page drew: show what fcitx5 holds now.
            self._loaded = self.list.found is not None
            self._show(focus=place)
            self._tell_window()
            if self.list.read_failed:
                tell(per_app_page.read_failed_text(), error=True)
            return
        message, error, undo = self.list.remove(item)
        self._loaded = self.list.found is not None
        self._show(focus=place)
        self._tell_window()
        tell(message, undo=undo and self._undo(undo), error=error)

    def _tell_window(self):
        # Other pages list the same apps, and Restore defaults depends on them.
        window = self.window()
        getattr(window, "per_app_changed", getattr(window, "read_per_app", lambda: None))()

    def _undo(self, undo):
        def take_back():
            result = undo()
            self._loaded = self.list.found is not None
            self._show()
            self._tell_window()
            return result

        return take_back
