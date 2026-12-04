# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The apps that have something of their own, each with a button to take it off."""

from core.per_app_page import PerAppList
from gi.repository import Adw, Gtk
from i18n import _

from core import per_app_page

ICON = "view-list-symbolic"


class PerAppPage:
    """show_message(text, undo) shows a toast; undo() returns True, False or what it left."""

    def __init__(self, dbus, show_message):
        self.dbus = dbus
        self.show_message = show_message
        self.list = PerAppList(dbus)
        self.page = Adw.PreferencesPage(title=_("Per app"), icon_name=ICON)
        self.group = Adw.PreferencesGroup()
        self.rows = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE, css_classes=["boxed-list"])
        # App names and values are the user's own entries, not settings to find.
        self.rows.searchable = False
        self.group.add(self.rows)
        self.page.add(self.group)
        self._shown = None
        self._expanded = set()
        self._buttons = []
        self._app_rows = []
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
        return [(app.name, [(i.table, i.value) for i in items]) for app, items in self.list.apps()]

    def _show(self, focus=None):
        self._shown = self._key()
        self.group.set_description(per_app_page.description(self.list.each_app))
        self._expanded = {row.app_name for row in self._app_rows if row.get_expanded()}
        self.rows.remove_all()
        self._buttons = []
        self._app_rows = []
        apps = self.list.apps() if self._loaded else []
        for app, items in apps:
            self.rows.append(self._app_row(app, items))
        if not apps:
            text = (
                per_app_page.empty_text(self._values)
                if self._loaded
                else per_app_page.read_failed_text()
            )
            empty = Adw.ActionRow(title=text, use_markup=False, css_classes=["dim-label"])
            empty.set_title_lines(0)
            empty.set_activatable(False)
            self.rows.append(empty)
        if focus is not None:
            self._focus(*focus)

    def _app_row(self, app, items):
        row = Adw.ExpanderRow(title=app.name, use_markup=False)
        row.set_subtitle(" · ".join(item.title for item in items))
        row.app_name = app.name
        row.set_expanded(app.name in self._expanded)
        buttons = []
        for item in items:
            line = Adw.ActionRow(title=item.title, subtitle=item.value, use_markup=False)
            if item.removable:
                button = Gtk.Button(label=item.button, valign=Gtk.Align.CENTER)
                button.update_property([Gtk.AccessibleProperty.LABEL], [item.accessible_name])
                button.connect(
                    "clicked",
                    lambda _b, i=item, a=len(self._buttons), n=len(buttons): self.remove(i, a, n),
                )
                line.add_suffix(button)
                buttons.append(button)
            row.add_row(line)
        self._buttons.append(buttons)
        self._app_rows.append(row)
        return row

    def _focus(self, app_index, button_index):
        # The same app's next button, else the next app's row, else the one before.
        if app_index < len(self._buttons) and self._buttons[app_index]:
            row = self._app_rows[app_index]
            row.set_expanded(True)
            buttons = self._buttons[app_index]
            buttons[min(button_index, len(buttons) - 1)].grab_focus()
        elif self._app_rows:
            self._app_rows[min(app_index, len(self._app_rows) - 1)].grab_focus()
        else:
            self.rows.grab_focus()

    def remove(self, item, app_index=0, button_index=0):
        if self.list.needs_confirm(item):
            return self._confirm(item, app_index, button_index)
        self._remove(item, app_index, button_index)
        return None

    def _confirm(self, item, app_index, button_index):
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
            lambda _d, response: (
                response == "forget" and self._remove(item, app_index, button_index)
            ),
        )
        dialog.present(self.page.get_root())
        return dialog

    def _remove(self, item, app_index, button_index):
        message, _error, undo = self.list.remove(item)
        self._loaded = self.list.found is not None
        self._show(focus=(app_index, button_index))
        self.show_message(message, self._undo(undo) if undo else None)

    def _undo(self, undo):
        def take_back():
            result = undo()
            self._loaded = self.list.found is not None
            self._show()
            return result

        return take_back
