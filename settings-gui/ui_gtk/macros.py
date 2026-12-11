# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Macros page: its switches and formats, an editor and the list, each saved at once."""

from core.catalog import HINTS, locked_by
from gi.repository import Adw, Gtk
from i18n import N_, _

from core import chat_shorthand, macros, page_status
from ui_gtk.status_row import show_status, status_row

SWITCHES = {
    "EnableMacro": N_("Enable Macro"),
    "CapitalizeMacro": N_("Capitalize Macro"),
    "EnableMacroInOffMode": N_("Macro in Off Mode"),
}
FORMAT_TITLES = {"TimeFormat": N_("Time Format:"), "DateFormat": N_("Date Format:")}
INVALID_KEY = N_("Macro keys cannot contain spaces or special characters.")


class MacroPage:
    """on_save(write, label) runs every save, so the window can offer to undo it.
    show_message(text, undo) shows a toast."""

    def __init__(self, table, on_save, show_message=None):
        self.table = table
        self.on_save = on_save
        self.show_message = show_message
        self.chat = chat_shorthand.ChatShorthand(table.dbus)
        self.chat_entries = None
        self._drawn = None
        self.filter = "all"
        self._syncing = False
        self.page = Adw.PreferencesPage(
            title=_("Macros"), icon_name="accessories-text-editor-symbolic"
        )
        self.page.add(self._options())
        self.page.add(self._chat())
        self.page.add(self._editor())
        self.page.add(self._list())
        self.refresh()
        self.refresh_status()

    def _options(self):
        group = Adw.PreferencesGroup(
            title=_("Macros"),
            description=_("Macros support dynamic placeholders: $TIME and $DATE."),
        )
        self.status = status_row()
        group.add(self.status)
        self.switches = {}
        for key, title in SWITCHES.items():
            group.add(self._switch(key, _(title)))
        self.formats = {}
        for key, title in FORMAT_TITLES.items():
            row = Adw.ComboRow(title=_(title).rstrip(":"), use_markup=False)
            row.set_model(Gtk.StringList.new([_(macros.EXAMPLES[f]) for f in macros.FORMATS[key]]))
            row.set_selected(macros.FORMATS[key].index(self.table.options[key]))
            row.connect("notify::selected", self._on_format, key)
            row.setting_key = key
            self.formats[key] = row
            group.add(row)
        return group

    def _switch(self, key, title):
        row = Adw.SwitchRow(title=title, use_markup=False)
        if key in HINTS:
            row.set_subtitle(_(HINTS[key]))
        row.set_active(self.table.options[key])
        row.connect("notify::active", self._on_switch, key)
        row.setting_key = key
        self.switches[key] = row
        return row

    def _chat(self):
        group = Adw.PreferencesGroup(title=_("Chat abbreviations"))
        group.add(self._switch("ChatShorthand", _("Expand chat abbreviations")))
        group.add(
            self._switch(
                "ChatShorthandInTerminals",
                _("Also in terminals, with slip fixes"),
            )
        )
        return group

    def _show_builtin(self):
        """Lists the built-in abbreviations as the running Ngó Sen holds them."""
        entries, why = self.chat.entries()
        self.chat_why.set_label(why or "")
        self.chat_why.set_visible(bool(why))
        # The switches decide which rows are dimmed or hidden by a macro of the user's.
        drawn = (entries, self.table.options["EnableMacro"], self.table.options["ChatShorthand"])
        if drawn != self._drawn:
            self.chat_entries = entries
            self.refresh()

    def set_expands(self, key, expands, undoing=False):
        """Asks Ngó Sen to expand a built-in abbreviation or keep it as typed, and shows the result."""
        done, line = self.chat.set_expands(key, expands)
        if done:
            self.chat_entries = [
                entry._replace(kept=not expands) if entry.key == key else entry
                for entry in self.chat_entries or []
            ]
        else:
            # A failed write can still change what Ngó Sen holds in memory.
            self.chat_entries = self.chat.entries()[0] or self.chat_entries
        self.refresh()
        if not undoing:
            self._focus_switch(key)
            if self.show_message:
                undo = (lambda: self.set_expands(key, not expands, undoing=True)) if done else None
                self.show_message(line, undo)
        return done

    def _focus_switch(self, key):
        """Puts focus back on the switch just used, which the list drew again, or on the next one
        shown when the filter now hides its row."""
        found = False
        index = 0
        while (row := self.list.get_row_at_index(index)) is not None:
            index += 1
            if not row.entry.get("builtin"):
                continue
            found = found or row.entry["Key"] == key
            if found and row.get_child_visible() and row.switch.get_sensitive():
                row.switch.grab_focus()
                return
        self.filter_buttons[self.filter].grab_focus()

    def control_for(self, key):
        """The row that edits a setting, for the window to show and focus."""
        return self.switches.get(key) or self.formats.get(key)

    def value_of(self, key):
        return self.table.options.get(key)

    def _apply_locks(self):
        for key, row in (*self.switches.items(), *self.formats.items()):
            row.locked = locked_by(key, self.value_of) is not None
            row.set_visible(not row.locked)

    def refresh_status(self):
        """Shows why this page is not in use now, and reads a table that could not be read before."""
        if self.table.read_failed and not self.table.is_modified():
            self.table.load()
            self.refresh()
        model = page_status.read(self.table.dbus)
        if model and not self.table.is_modified():
            self.table.follow(model.value_of)
            self._syncing = True
            for key, row in self.switches.items():
                row.set_active(self.table.options[key])
            self._syncing = False
            self._apply_locks()
        show_status(self.status, page_status.macro_line(model) if model else "")
        self._show_builtin()

    def _on_switch(self, row, _param, key):
        if not self._syncing:
            self._change(
                lambda: self.table.options.update({key: row.get_active()}), row.get_title()
            )

    def _on_format(self, row, _param, key):
        if not self._syncing:
            value = macros.FORMATS[key][row.get_selected()]
            self._change(lambda: self.table.options.update({key: value}), row.get_title())

    def _editor(self):
        group = self.editor_group = Adw.PreferencesGroup()
        self.key_row = Adw.EntryRow(title=_("Abbreviation (e.g. kg)"))
        self.value_row = Adw.EntryRow(title=_("Full text (e.g. khô gà)"))
        self.value_row.add_css_class("typed-input")
        self.add_button = Gtk.Button(label=_("Add"), valign=Gtk.Align.CENTER)
        self.add_button.add_css_class("suggested-action")
        self.add_button.connect("clicked", lambda _b: self._add())
        self.value_row.add_suffix(self.add_button)
        for row in (self.key_row, self.value_row):
            row.connect("changed", lambda _r: self._check())
            row.connect("entry-activated", lambda _r: self._add())
            group.add(row)
        return group

    def _list(self):
        group = self.list_group = Adw.PreferencesGroup()
        self.search = Gtk.SearchEntry(placeholder_text=_("Search macros..."))
        self.search.connect("search-changed", lambda _s: self.list.invalidate_filter())
        group.set_header_suffix(self.search)
        group.add(self._filter_line())
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        self.list.add_css_class("boxed-list")
        self.list.set_filter_func(self._matches)
        # The user's own entries are not settings to find.
        self.list.searchable = False
        group.add(self.list)
        self.chat_why = Gtk.Label(xalign=0, wrap=True, visible=False, margin_top=6)
        self.chat_why.add_css_class("dim-label")
        group.add(self.chat_why)
        return group

    def _filter_line(self):
        # libadwaita 1.5 has no AdwToggleGroup, so the filters are linked toggle buttons.
        # The count goes on a line of its own, so the buttons fit the narrowest window.
        line = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin_bottom=6)
        self.count_line = Gtk.Label(xalign=0, wrap=True)
        self.count_line.add_css_class("dim-label")
        line.append(self.count_line)
        buttons = Gtk.Box(halign=Gtk.Align.START)
        buttons.add_css_class("linked")
        buttons.update_property([Gtk.AccessibleProperty.LABEL], [_("Show:").rstrip(":")])
        self.filter_buttons = {}
        first = None
        for kind, title in chat_shorthand.FILTERS:
            button = Gtk.ToggleButton(label=_(title), active=kind == self.filter, group=first)
            button.connect("toggled", self._on_filter, kind)
            first = first or button
            self.filter_buttons[kind] = button
            buttons.append(button)
        line.append(buttons)
        return line

    def _on_filter(self, button, kind):
        if button.get_active():
            self.filter = kind
            self.list.invalidate_filter()

    def _index(self, key):
        # The engine ignores case in macro keys.
        return next(
            (i for i, e in enumerate(self.table.entries) if e["Key"].lower() == key.lower()), None
        )

    def _check(self):
        key = self.key_row.get_text()
        bad = macros.is_invalid_key(key)
        if bad:
            self.key_row.add_css_class("error")
        else:
            self.key_row.remove_css_class("error")
        self.key_row.set_tooltip_text(_(INVALID_KEY) if bad else None)
        self.add_button.set_label(_("Update") if self._index(key) is not None else _("Add"))
        self.add_button.set_sensitive(bool(key) and not bad and bool(self.value_row.get_text()))

    def _add(self):
        if not self.add_button.get_sensitive():
            return
        key, value = self.key_row.get_text(), self.value_row.get_text()
        index = self._index(key)

        def put():
            if index is None:
                self.table.entries.append({"Key": key, "Value": value})
            else:
                self.table.entries[index] = {"Key": key, "Value": value}

        if self._change(put, _("Macros")):
            self.editor_group.set_description(None)
            self.key_row.set_text("")
            self.value_row.set_text("")
            self.key_row.grab_focus()

    def _remove(self, key):
        index = self._index(key)
        if index is not None:
            self._change(lambda: self.table.entries.pop(index), _("Macros"))

    def _edit(self, entry):
        self.key_row.set_text(entry["Key"])
        self.value_row.set_text(entry["Value"])
        self.editor_group.set_description(
            _(chat_shorthand.BUILTIN_HINT) if entry.get("builtin") else None
        )
        self.value_row.grab_focus()

    def _change(self, change, label):
        """Applies and saves a change, or puts the page back as it was if fcitx5 refuses it."""
        # Not reloaded on failure: an fcitx5 that is restarting cannot be read, and the page would
        # show no macros.
        options, entries = dict(self.table.options), [dict(e) for e in self.table.entries]
        change()
        ok = self.on_save(self.table.save, label)
        if not ok:
            self.table.options, self.table.entries = options, entries
        self.refresh()
        return ok

    def _matches(self, row):
        entry = row.entry
        return chat_shorthand.shows(
            self.filter,
            entry.get("builtin", False),
            entry.get("kept", False),
            self.search.get_text(),
            entry["Key"],
            entry["Value"],
        )

    def refresh(self):
        self._syncing = True
        for key, row in self.switches.items():
            row.set_active(self.table.options[key])
        for key, row in self.formats.items():
            row.set_selected(macros.FORMATS[key].index(self.table.options[key]))
        self._syncing = False
        self._apply_locks()
        self.list_group.set_description(
            macros.read_failed_text() if self.table.read_failed else None
        )
        self.list.remove_all()
        for entry in self.table.entries:
            self.list.append(self._row(entry))
        # The engine looks up the user's macros only while they are turned on.
        own = (
            chat_shorthand.own_keys(self.table.entries)
            if self.table.options["EnableMacro"]
            else set()
        )
        for entry in self.chat_entries or []:
            self.list.append(self._builtin_row(entry, entry.key.lower() in own))
        self.count_line.set_label(
            chat_shorthand.count_line(len(self.table.entries), self.chat_entries)
        )
        self._drawn = (
            self.chat_entries,
            self.table.options["EnableMacro"],
            self.table.options["ChatShorthand"],
        )
        self._check()

    def _row(self, entry):
        row = Adw.ActionRow(use_markup=False, activatable=True)
        row.set_title(entry["Key"])
        row.set_subtitle(f"{entry['Value']} · {chat_shorthand.source(False)}")
        row.entry = entry
        if not self.table.options["EnableMacro"]:
            row.add_css_class("dim-label")
        if macros.is_invalid_key(entry["Key"]):
            row.add_css_class("error")
            row.set_tooltip_text(_(INVALID_KEY))
        row.connect("activated", lambda _r: self._edit(entry))
        remove = Gtk.Button(
            icon_name="user-trash-symbolic", valign=Gtk.Align.CENTER, tooltip_text=_("Remove")
        )
        remove.add_css_class("flat")
        remove.connect("clicked", lambda _b: self._remove(entry["Key"]))
        row.add_suffix(remove)
        return row

    def _builtin_row(self, entry, shadowed):
        row = Adw.ActionRow(use_markup=False, activatable=True)
        row.set_title(entry.key)
        row.set_subtitle(f"{entry.text} · {chat_shorthand.source(True, shadowed, entry.kept)}")
        row.entry = {"Key": entry.key, "Value": entry.text, "builtin": True, "kept": entry.kept}
        if shadowed or not self.table.options["ChatShorthand"]:
            row.add_css_class("dim-label")
        row.connect("activated", lambda _r: self._edit(row.entry))
        switch = Gtk.Switch(active=not entry.kept, valign=Gtk.Align.CENTER, sensitive=not shadowed)
        switch.update_property([Gtk.AccessibleProperty.LABEL], [_("Expand {}").format(entry.key)])
        switch.set_tooltip_text(_("Expand"))
        switch.connect("state-set", lambda _s, on: self._on_expand(entry.key, on))
        row.add_suffix(switch)
        row.switch = switch
        return row

    def _on_expand(self, key, expands):
        # The list is drawn again from what Ngó Sen answered, so the switch shows the saved state.
        self.set_expands(key, expands)
        return True
