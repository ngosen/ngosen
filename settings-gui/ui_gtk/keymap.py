# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Keymap page: its switch, presets, an editor and the key list, each saved at once."""

from gi.repository import Adw, Gtk
from i18n import _

from core import keymap, page_status
from ui_gtk import lists
from ui_gtk.entries import without_auto_capitals
from ui_gtk.status_row import refusal_row, show_refusal, show_status, status_row

ACTION_CODES = [code for code, _name in keymap.BAMBOO_ACTIONS]
ACTION_NAMES = [name for _code, name in keymap.BAMBOO_ACTIONS]


class KeymapPage:
    """on_save(write, label) runs every save, so the window can offer to undo it."""

    def __init__(self, table, on_save):
        self.table = table
        self.on_save = on_save
        self._syncing = False
        self.page = Adw.PreferencesPage(
            title=_("Keymap"), icon_name="preferences-desktop-keyboard-symbolic"
        )
        self.page.add(self._options())
        self.page.add(self._editor())
        self.page.add(self._list())
        self.refresh()
        self.refresh_status()

    def _options(self):
        group = Adw.PreferencesGroup()
        self.status = status_row()
        group.add(self.status)
        self.switch = Adw.SwitchRow(title=_("Custom Keymap"), use_markup=False)
        self.switch.setting_key = "EnableCustomKeymap"
        self.switch.connect("notify::active", self._on_switch)
        group.add(self.switch)
        self.preset = Adw.ComboRow(title=_("Original Input Method:").rstrip(":"), use_markup=False)
        self.preset.set_model(Gtk.StringList.new(list(keymap.PRESETS)))
        apply = Gtk.Button(label=_("Apply Preset"), valign=Gtk.Align.CENTER)
        apply.connect("clicked", lambda _b: self._confirm_preset())
        self.preset.add_suffix(apply)
        group.add(self.preset)
        return group

    def refresh_status(self):
        """Shows why this page is not in use now, and reads a table that could not be read before."""
        if self.table.read_failed and not self.table.is_modified():
            self.table.load()
            self.refresh()
        model = page_status.read(self.table.dbus)
        if model and not self.table.is_modified():
            self.table.follow(model.value_of)
            self._syncing = True
            self.switch.set_active(self.table.enabled)
            self._syncing = False
        show_status(self.status, page_status.keymap_line(model) if model else "")

    def _on_switch(self, row, _param):
        if not self._syncing:
            self._change(lambda: setattr(self.table, "enabled", row.get_active()))

    def _confirm_preset(self):
        name = list(keymap.PRESETS)[self.preset.get_selected()]
        dialog = Adw.AlertDialog(
            heading=_("Confirm"),
            body=_("This operation will replace all existing keys with ")
            + name
            + _(". Are you sure?"),
        )
        dialog.add_response("cancel", _("&Cancel").replace("&", "_"))
        dialog.add_response("apply", _("Apply Preset"))
        dialog.set_response_appearance("apply", Adw.ResponseAppearance.DESTRUCTIVE)
        dialog.connect("response", lambda _d, response: response == "apply" and self.apply(name))
        dialog.present(self.page)

    def apply(self, name):
        entries = [{"Key": k, "Value": v} for k, v in keymap.PRESETS[name]]
        self._change(lambda: setattr(self.table, "entries", entries))

    def _editor(self):
        group = Adw.PreferencesGroup()
        self.key_row = Adw.EntryRow(title=_("Key (Example: s)"))
        without_auto_capitals(self.key_row)
        self.key_row.add_css_class("typed-input")
        self.add_button = Gtk.Button(label=_("Add"), valign=Gtk.Align.CENTER)
        self.add_button.add_css_class("suggested-action")
        self.add_button.connect("clicked", lambda _b: self._add())
        self.key_row.add_suffix(self.add_button)
        self.key_row.connect("changed", lambda _r: self._check())
        self.key_row.connect("entry-activated", lambda _r: self._add())
        group.add(self.key_row)
        self.key_note = refusal_row()
        group.add(self.key_note)
        self.action = Adw.ComboRow(title=_("Action"), use_markup=False)
        self.action.set_model(Gtk.StringList.new(ACTION_NAMES))
        group.add(self.action)
        return group

    def _list(self):
        group = self.list_group = Adw.PreferencesGroup()
        self.search = Gtk.SearchEntry(placeholder_text=_("Search keys..."))
        without_auto_capitals(self.search)
        self.search.connect("search-changed", lambda _s: self.list.invalidate_filter())
        group.set_header_suffix(self.search)
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        self.list.add_css_class("boxed-list")
        self.empty = lists.add_empty_line(self.list)
        self.list.set_filter_func(self._matches)
        # The user's own entries are not settings to find.
        self.list.searchable = False
        group.add(self.list)
        return group

    def _matches(self, row):
        needle = self.search.get_text().casefold()
        key, action = row.entry["Key"], ACTION_NAMES[ACTION_CODES.index(row.entry["Value"])]
        return not needle or needle in key.casefold() or needle in action.casefold()

    def _edit(self, entry):
        self.key_row.set_text(entry["Key"])
        self.action.set_selected(ACTION_CODES.index(entry["Value"]))
        self.action.grab_focus()

    def _index(self, key):
        return next((i for i, e in enumerate(self.table.entries) if e["Key"] == key), None)

    def _check(self):
        key = self.key_row.get_text().strip()
        self.add_button.set_label(_("Update") if self._index(key) is not None else _("Add"))
        # The engine reads one character per rule.
        self.add_button.set_sensitive(len(key) == 1)
        error = _("A key is one character, not a space.") if len(key) > 1 else ""
        show_refusal(self.key_row, self.key_note, error)

    def _add(self):
        if not self.add_button.get_sensitive():
            return
        key = self.key_row.get_text().strip()
        action = ACTION_CODES[self.action.get_selected()]
        index = self._index(key)

        def put():
            if index is None:
                self.table.entries.append({"Key": key, "Value": action})
            else:
                self.table.entries[index] = {"Key": key, "Value": action}

        if self._change(put):
            self.key_row.set_text("")
            self.key_row.grab_focus()

    def _set_action(self, key, position):
        index = self._index(key)
        action = ACTION_CODES[position]
        if index is not None and self.table.entries[index]["Value"] != action:
            # The dropdown already shows the new action; rebuilding would destroy it mid-signal.
            self._change(lambda: self.table.entries[index].update({"Value": action}), rebuild=False)

    def _remove(self, key):
        index = self._index(key)
        if index is not None:
            self._change(lambda: self.table.entries.pop(index))

    def _change(self, change, rebuild=True):
        """Applies and saves a change, or puts the page back as it was if fcitx5 refuses it."""
        # Not reloaded on failure, for the reason given in MacroPage._change.
        enabled, entries = self.table.enabled, [dict(e) for e in self.table.entries]
        change()
        ok = self.on_save(self.table.save, _("Keymap"))
        if not ok:
            self.table.enabled, self.table.entries = enabled, entries
        if ok and not rebuild:
            self._check()
        else:
            self.refresh()
        return ok

    def refresh(self):
        self._syncing = True
        self.switch.set_active(self.table.enabled)
        self._syncing = False
        self.list_group.set_description(
            keymap.read_failed_text() if self.table.read_failed else None
        )
        empty = _("No keys found.") if self.table.entries else _("No keys yet.")
        self.empty.set_label("" if self.table.read_failed else empty)
        lists.clear(self.list)
        for entry in self.table.entries:
            self.list.append(self._row(entry))
        self._check()

    def _row(self, entry):
        row = Adw.ActionRow(activatable=True)
        row.entry = entry
        row.connect("activated", lambda _r: self._edit(entry))
        row.add_prefix(Gtk.Label(label=entry["Key"], width_chars=3, css_classes=["typed"]))
        actions = Gtk.DropDown(model=Gtk.StringList.new(ACTION_NAMES), valign=Gtk.Align.CENTER)
        actions.set_selected(ACTION_CODES.index(entry["Value"]))
        actions.connect(
            "notify::selected", lambda d, _p: self._set_action(entry["Key"], d.get_selected())
        )
        row.add_suffix(actions)
        remove = Gtk.Button(
            icon_name="user-trash-symbolic", valign=Gtk.Align.CENTER, tooltip_text=_("Remove")
        )
        remove.add_css_class("flat")
        remove.connect("clicked", lambda _b: self._remove(entry["Key"]))
        row.add_suffix(remove)
        return row
