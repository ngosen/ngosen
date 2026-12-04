# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps that have something of their own, each with a button to take it off."""

from core.per_app_page import PerAppList
from gi.repository import Adw, Gtk
from i18n import _

from core import per_app_page

ICON = "view-list-symbolic"


def _focus_row(row):
    # grab_focus() on an expander row does nothing on libadwaita 1.5; this reaches its header.
    row.child_focus(Gtk.DirectionType.TAB_FORWARD)


class PerAppPage:
    """show_message(text, undo) shows a toast; undo() returns True, False or what it left.

    on_change() runs after a change here, for the pages that list the same apps.
    """

    def __init__(self, dbus, show_message, on_change=None):
        self.dbus = dbus
        self.show_message = show_message
        self.on_change = on_change or (lambda: None)
        self.list = PerAppList(dbus)
        self.page = Adw.PreferencesPage(title=_("Per app"), icon_name=ICON)
        self.group = Adw.PreferencesGroup()
        self.rows = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE, css_classes=["boxed-list"])
        # App names and values are the user's own entries, not settings to find.
        self.rows.searchable = False
        self.group.add(self.rows)
        self.page.add(self.group)
        self.dialog = None
        self._shown = None
        self._expanded = set()
        # Per app, its row and its buttons as (app key, table, button).
        self._app_rows = []
        self._buttons = []
        self.refresh_status(always=True)

    def refresh_status(self, always=False):
        """Follows what the keyboard changed while the window was open, without a needless redraw."""
        before = self._shown
        self._read()
        if always or self._key() != before:
            self._show()

    def _read(self):
        self._values = (self.dbus.get_config() or {}).get("values") or {}
        self._loaded = self.list.load(self._values)

    def _key(self):
        if not self._loaded:
            return None
        apps = [
            (i.key, i.table, i.app.name, i.value) for _app, items in self.list.apps() for i in items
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
        self.group.set_description(per_app_page.description(self.list.each_app))
        self._expanded = {row.app_key for row in self._app_rows if row.get_expanded()}
        self.rows.remove_all()
        self._buttons = []
        self._app_rows = []
        apps = self.list.apps() if self._loaded else []
        for _app, items in apps:
            self.rows.append(self._app_row(items))
        if not apps:
            empty = Adw.ActionRow(
                title=self._empty_text(), use_markup=False, css_classes=["dim-label"]
            )
            empty.set_title_lines(0)
            empty.set_activatable(False)
            self.rows.append(empty)
        if focus is not None:
            self._focus(*focus)

    def _app_row(self, items):
        row = Adw.ExpanderRow(title=items[0].app.name, use_markup=False)
        row.set_subtitle(" · ".join(item.title for item in items))
        # Kept by the bare name, so a row stays open when the other spelling joins it.
        row.app_key = items[0].key
        row.set_expanded(row.app_key in self._expanded)
        buttons = []
        index = len(self._buttons)
        for item in items:
            line = Adw.ActionRow(title=item.title, subtitle=item.value, use_markup=False)
            if item.removable:
                button = Gtk.Button(label=item.button, valign=Gtk.Align.CENTER)
                button.update_property([Gtk.AccessibleProperty.LABEL], [item.accessible_name])
                button.connect(
                    "clicked",
                    lambda _b, k=item.key, t=item.table, a=index, n=len(buttons): self.remove(
                        k, t, a, n
                    ),
                )
                line.add_suffix(button)
                buttons.append((item.key, item.table, button))
            row.add_row(line)
        self._buttons.append(buttons)
        self._app_rows.append(row)
        return row

    def _place(self, key, table, app_index, button_index):
        """Where the button is now, after a redraw while a dialog was open; else where it was."""
        for a, buttons in enumerate(self._buttons):
            for n, (k, t, _button) in enumerate(buttons):
                if (k, t) == (key, table):
                    return a, n
        # That entry is gone, but the app may still have others.
        for a, buttons in enumerate(self._buttons):
            if buttons and buttons[0][0] == key:
                return a, 0
        return app_index, button_index

    def _focused(self):
        root = self.page.get_root()
        widget = root.get_focus() if root else None
        for a, buttons in enumerate(self._buttons):
            for n, (key, table, button) in enumerate(buttons):
                if button is widget:
                    return a, n, (key, table)
        for a, row in enumerate(self._app_rows):
            if widget is not None and (widget is row or widget.is_ancestor(row)):
                return a, 0, (row.app_key, None)
        return None

    def _focus(self, app_index, button_index, same=None):
        # The same button if it is still there, else the same app's next one, else the next app's
        # row, else the one before.
        for row, buttons in zip(self._app_rows, self._buttons):
            for key, table, button in buttons:
                if (key, table) == same:
                    row.set_expanded(True)
                    button.grab_focus()
                    return
        # Focus was on the app's own row rather than one of its buttons.
        for row in self._app_rows:
            if same == (row.app_key, None):
                _focus_row(row)
                return
        if app_index < len(self._buttons) and self._buttons[app_index]:
            self._app_rows[app_index].set_expanded(True)
            buttons = self._buttons[app_index]
            buttons[min(button_index, len(buttons) - 1)][2].grab_focus()
        elif self._app_rows:
            _focus_row(self._app_rows[min(app_index, len(self._app_rows) - 1)])
        else:
            self.rows.grab_focus()

    def remove(self, key, table, app_index=0, button_index=0):
        """Takes the app's table entry off, after asking when it is the last language."""
        item = self.list.current(key, table)
        if item is not None and self.list.needs_confirm(item):
            self.dialog = self._confirm(key, table, app_index, button_index)
            return
        self._remove(item, app_index, button_index)

    def _confirm(self, key, table, app_index, button_index):
        dialog = Adw.AlertDialog(
            heading=_("Forget the last remembered language?"),
            body=_(
                "No app will have a remembered language left, so Ngó Sen also forgets the language"
                " it kept for open windows without a name."
            ),
        )
        dialog.add_response("cancel", _("&Cancel").replace("&", "_"))
        dialog.add_response("forget", _("Forget"))
        dialog.set_response_appearance("forget", Adw.ResponseAppearance.DESTRUCTIVE)
        dialog.set_default_response("cancel")
        dialog.set_close_response("cancel")
        dialog.connect(
            "response",
            lambda _d, response: self._answered(response, key, table, app_index, button_index),
        )
        dialog.present(self.page.get_root())
        return dialog

    def _answered(self, response, key, table, app_index, button_index):
        # The page may have redrawn while the dialog was open, so the clicked button is found again.
        app_index, button_index = self._place(key, table, app_index, button_index)
        if response == "forget":
            self._remove(self.list.current(key, table), app_index, button_index)
        else:
            self._focus(app_index, button_index, (key, table))

    def _remove(self, item, app_index, button_index):
        if item is None:
            # Gone or unreadable since the page drew: show what fcitx5 holds now.
            self._loaded = self.list.found is not None
            self._show(focus=(app_index, button_index))
            self.on_change()
            return
        message, _error, undo = self.list.remove(item)
        self._loaded = self.list.found is not None
        self._show(focus=(app_index, button_index))
        self.on_change()
        self.show_message(message, self._undo(undo) if undo else None)

    def _undo(self, undo):
        def take_back():
            result = undo()
            self._loaded = self.list.found is not None
            self._show()
            self.on_change()
            return result

        return take_back
