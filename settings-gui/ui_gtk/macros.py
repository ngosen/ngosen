# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Macros page: its switches and formats, an editor and the list, each saved at once."""

import os

from core.catalog import locked_by
from gi.repository import Adw, Gio, GLib, Gtk
from i18n import N_, _

from core import chat_shorthand, macro_file, macro_templates, macros, page_status
from ui_gtk import lists
from ui_gtk.entries import without_auto_capitals
from ui_gtk.pages import hinted, show_hint
from ui_gtk.status_row import refusal_row, show_refusal, show_status, status_row

SWITCHES = {
    "EnableMacro": N_("Enable Macro"),
}
# Pixels of macro list shown before it scrolls.
LIST_HEIGHT = 400
FORMAT_TITLES = {"TimeFormat": N_("Time Format:"), "DateFormat": N_("Date Format:")}


class MacroPage:
    """on_save(write, label) runs every save, so the window can offer to undo it.
    show_message(text, undo) shows a toast. open_templates() returns the page for texts of several
    lines, now shown."""

    def __init__(self, table, on_save, show_message=None, page=None, open_templates=None):
        self.table = table
        self.on_save = on_save
        self.show_message = show_message
        self.open_templates = open_templates
        # Called after a file changed the macros.
        self.on_added = None
        # Called when an added file leaves something to check or choose on this page.
        self.on_details = None
        # The text typed before the box showed a macro of several lines, which it cannot edit.
        self._set_aside = None
        # Set while the page itself changes the text box.
        self._filling = False
        self.chat = chat_shorthand.ChatShorthand(table.dbus)
        self.chat_entries = None
        self._drawn = None
        self.filter = "all"
        self._syncing = False
        # Given a page, the macros go on it with whatever else it holds.
        self.page = page or Adw.PreferencesPage(
            title=_("Macros"), icon_name="accessories-text-editor-symbolic"
        )
        self.page.add(self._options())
        self.page.add(self._chat())
        # Above the list, which grows long with the built-in abbreviations.
        self.page.add(self._files())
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
        row = hinted(Adw.SwitchRow(title=title), key)
        row.set_active(self.table.options[key])
        row.connect("notify::active", self._on_switch, key)
        row.setting_key = key
        self.switches[key] = row
        return row

    def _chat(self):
        group = Adw.PreferencesGroup(title=_("Chat abbreviations"))
        group.add(self._switch("ChatShorthand", _("Expand chat abbreviations")))
        group.add(self._chat_offer())
        group.add(
            self._switch(
                "ChatShorthandInTerminals",
                _("Also in terminals, with slip fixes"),
            )
        )
        return group

    def _chat_offer(self):
        """In place of the switch while it is off: a row that lists the abbreviations first."""
        row = self.chat_offer = Adw.ExpanderRow(
            title=_(chat_shorthand.OFFER).rstrip("…"),
            subtitle=_(chat_shorthand.OFFER_HINT),
            use_markup=False,
        )
        row.setting_key = "ChatShorthand"
        row.connect("notify::expanded", lambda r, _p: r.get_expanded() and self._fill_chat_boxes())
        self.chat_text = Adw.ActionRow(use_markup=False)
        self.chat_text.searchable = False
        row.add_row(self.chat_text)
        self.chat_flow = Gtk.FlowBox(
            selection_mode=Gtk.SelectionMode.NONE, max_children_per_line=3, homogeneous=True
        )
        self.chat_flow.set_margin_start(12)
        self.chat_flow.set_margin_end(12)
        flow_row = Gtk.ListBoxRow(activatable=False, child=self.chat_flow)
        flow_row.searchable = False
        row.add_row(flow_row)
        self.chat_turn_on = Gtk.Button(valign=Gtk.Align.CENTER)
        self.chat_turn_on.add_css_class("suggested-action")
        self.chat_turn_on.connect("clicked", lambda _b: self._turn_on_chat())
        buttons = Adw.ActionRow(subtitle=_(chat_shorthand.PREVIEW_NOTE), use_markup=False)
        buttons.searchable = False
        buttons.add_suffix(self.chat_turn_on)
        row.add_row(buttons)
        self.chat_boxes = []
        self._chat_seen = {}
        return row

    def _fill_chat_boxes(self):
        # Read now: a Ngó Sen started since the page opened has the list.
        self._show_builtin()
        entries = self.chat_entries or []
        self.chat_flow.remove_all()
        self.chat_boxes = []
        for entry in entries:
            box = Gtk.CheckButton(label=f"{entry.key} → {entry.text}", active=not entry.kept)
            box.key = entry.key
            box.connect("toggled", lambda _b: self._count_ticked())
            self.chat_flow.append(box)
            self.chat_boxes.append(box)
        self.chat_text.set_title(chat_shorthand.preview_title(entries))
        self.chat_text.set_subtitle(
            chat_shorthand.preview_text(self.table.options["ChatShorthandInTerminals"])
        )
        self._chat_seen = self._ticked()
        self._count_ticked()

    def _ticked(self):
        return {box.key: box.get_active() for box in self.chat_boxes}

    def _follow_in_preview(self, key, expands):
        """Shows a word changed in the list the same way in an open preview."""
        for box in self.chat_boxes:
            if box.key == key:
                self._chat_seen[key] = expands
                box.set_active(expands)
        self._count_ticked()

    def _count_ticked(self):
        ticked = sum(box.get_active() for box in self.chat_boxes) if self.chat_boxes else None
        self.chat_turn_on.set_label(chat_shorthand.turn_on_label(ticked))
        self.chat_turn_on.set_sensitive(ticked != 0)

    def _turn_on_chat(self):
        entries, why = self.chat.entries()
        if self.chat_boxes and not entries:
            # Without the list, the words the user unticked could not be kept as typed.
            if self.show_message:
                self.show_message(why or _("Could not turn off the ones you unticked."), None)
            return
        if entries and not self.chat_boxes:
            # Ngó Sen answered only now: show what it holds before turning anything on.
            self._forget_entries()
            self._fill_chat_boxes()
            return
        keep = (
            chat_shorthand.kept_after(entries, self._chat_seen, self._ticked()) if entries else None
        )
        kept_failed = []

        def write():
            # In the save, after the window took what Undo goes back to; and before the switch,
            # so none the user unticked ever expands.
            if keep is not None and not self.chat.keep_only(keep):
                kept_failed.append(True)
                return False
            # The words stay kept if this fails: harmless while chat is off, and what the user
            # chose once part of the save turned it on.
            return self.table.save()

        switch = self.switches["ChatShorthand"]
        done = self._change(
            lambda: self.table.options.update({"ChatShorthand": True}), switch.get_title(), write
        )
        self._forget_entries()
        self._show_builtin()
        if kept_failed and self.show_message:
            self.show_message(_("Could not turn off the ones you unticked."), None)
        if done:
            self.chat_offer.set_expanded(False)
            switch.grab_focus()

    def _forget_entries(self):
        self.chat_entries = None
        # Or _show_builtin() would take the list it reads again for the one already drawn.
        self._drawn = None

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
            self._mark_builtin(key)
        else:
            # A failed write can still change what Ngó Sen holds in memory.
            self.chat_entries = self.chat.entries()[0] or self.chat_entries
            self.refresh()
        if done:
            self._follow_in_preview(key, expands)
        if not undoing:
            self._focus_switch(key)
            if self.show_message:
                undo = (lambda: self.set_expands(key, not expands, undoing=True)) if done else None
                self.show_message(line, undo)
        return done

    def _mark_builtin(self, key):
        """Shows the change on the row's own switch: a new switch would take the focus before it has a
        place on screen, and the list would scroll to the top."""
        entry = next((e for e in self.chat_entries or [] if e.key == key), None)
        index = 0
        while (row := self.list.get_row_at_index(index)) is not None:
            if row.entry.get("builtin") and row.entry["Key"] == key:
                break
            index += 1
        if entry is None or row is None:
            self.refresh()
            return
        shadowed = not row.switch.get_sensitive()
        row.entry["kept"] = entry.kept
        row.set_subtitle(f"{entry.text} · {chat_shorthand.source(True, shadowed, entry.kept)}")
        row.switch.handler_block(row.expand_handler)
        row.switch.set_active(not entry.kept)
        row.switch.set_state(not entry.kept)
        row.switch.handler_unblock(row.expand_handler)
        self.count_line.set_label(
            chat_shorthand.count_line(len(self.table.entries), self.chat_entries)
        )
        self._drawn = (self.chat_entries, *self._drawn[1:])
        self._refilter()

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
        if key == "ChatShorthand" and not self.table.options[key]:
            return self.chat_offer
        return self.switches.get(key) or self.formats.get(key)

    def value_of(self, key):
        return self.table.options.get(key)

    def _apply_locks(self):
        for key, row in (*self.switches.items(), *self.formats.items()):
            row.locked = locked_by(key, self.value_of) is not None
            row.set_visible(not row.locked)
        on = self.table.options["ChatShorthand"]
        self.switches["ChatShorthand"].set_visible(on)
        # Still found by its name, and opens the offer in its place.
        self.switches["ChatShorthand"].locked = not on
        self.chat_offer.set_visible(not on)
        if on:
            self.chat_offer.set_expanded(False)

    def refresh_status(self):
        """Shows why this page is not in use now, and reads an outdated table again."""
        if not self.table.is_modified() and self.table.is_outdated():
            scope_untouched = self.scope_row.get_selected() == 0
            self.table.load()
            # A newer engine may have given the macro being edited a scope.
            if scope_untouched:
                self._show_scope_of_key()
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
        # Settings that could not be read say nothing about the input method.
        for key, row in self.switches.items() if model else ():
            show_hint(row, key, page_status.hint(model, key), page_status.example(model, key))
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
        group = self.editor_group = Adw.PreferencesGroup(title=_("Your macros"))
        self.key_row = Adw.EntryRow(title=_("Abbreviation (e.g. kg)"))
        without_auto_capitals(self.key_row)
        self.value_row = Adw.EntryRow(title=_("Full text (e.g. khô gà)"))
        without_auto_capitals(self.value_row)
        self.value_row.add_css_class("typed-input")
        self._scope_is_of_row = False
        self.scope_row = Adw.ComboRow(
            title=_(macros.SCOPE_TITLE),
            model=Gtk.StringList.new([macros.scope_label(scope) for scope in macros.SCOPES]),
        )
        self.add_button = Gtk.Button(label=_("Add"), valign=Gtk.Align.CENTER)
        self.add_button.add_css_class("suggested-action")
        self.add_button.connect("clicked", lambda _b: self._add())
        self.scope_row.add_suffix(self.add_button)
        self.scope_row.connect("notify::selected", lambda *_a: self._check())
        self.key_row.connect("changed", lambda _r: self._show_scope_of_key())
        for row in (self.key_row, self.value_row):
            row.connect("changed", lambda _r: self._on_editor_typed())
            row.connect("entry-activated", lambda _r: self._add())
            group.add(row)
            if row is self.key_row:
                self.key_note = refusal_row()
                group.add(self.key_note)
        group.add(self.scope_row)
        self.templates_row = Adw.ActionRow(
            title=_(macro_templates.OPEN).rstrip("…"),
            subtitle=_(macro_templates.OPEN_HINT),
            activatable=True,
            use_markup=False,
        )
        self.templates_row.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
        self.templates_row.connect(
            "activated", lambda _r: self.open_templates and self.open_templates().open_first()
        )
        group.add(self.templates_row)
        return group

    def _list(self):
        group = self.list_group = Adw.PreferencesGroup()
        self.search = Gtk.SearchEntry(placeholder_text=_("Search macros..."))
        without_auto_capitals(self.search)
        self.search.connect("search-changed", lambda _s: self._refilter())
        group.set_header_suffix(self.search)
        group.add(self._filter_line())
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE)
        self.list.add_css_class("boxed-list")
        self.empty = lists.add_empty_line(self.list)
        self.list.set_filter_func(self._matches)
        # The user's own entries are not settings to find.
        self.list.searchable = False
        # The list grows long; capped, the settings below it stay in reach.
        self.scroller = Gtk.ScrolledWindow(child=self.list, hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.scroller.searchable = False
        self.scroller.connect("map", lambda _w: self._fit_list())
        group.add(self.scroller)
        self.chat_why = Gtk.Label(xalign=0, wrap=True, visible=False, margin_top=6)
        self.chat_why.add_css_class("dim-label")
        group.add(self.chat_why)
        return group

    def _files(self):
        group = Adw.PreferencesGroup(title=_("Macro Files"))
        self.file_row = Adw.ActionRow(title=_("Bring or take your macros"), use_markup=False)
        self.export_button = Gtk.Button(
            label=_("Save…"), valign=Gtk.Align.CENTER, tooltip_text=_("Save to a file…")
        )
        self.export_button.connect("clicked", lambda _b: self.choose_export())
        self.file_row.add_suffix(self.export_button)
        import_button = Gtk.Button(
            label=_("Add…"), valign=Gtk.Align.CENTER, tooltip_text=_("Add from a file…")
        )
        import_button.connect("clicked", lambda _b: self.choose_import())
        self.file_row.add_suffix(import_button)
        group.add(self.file_row)
        # What to check after adding a file; the toast has room for Undo only.
        self.details_row = Adw.ActionRow(use_markup=False, visible=False)
        self.use_file_button = Gtk.Button(
            label=_("Use the File's Text"), valign=Gtk.Align.CENTER, visible=False
        )
        self.use_file_button.connect("clicked", lambda _b: self._take_from_file())
        self.details_row.add_suffix(self.use_file_button)
        group.add(self.details_row)
        self._differing = []
        return group

    def _file_dialog(self, title, name, *suffixes):
        lists = Gtk.FileFilter(name=name)
        for suffix in suffixes:
            lists.add_suffix(suffix)
        filters = Gio.ListStore.new(Gtk.FileFilter)
        filters.append(lists)
        return Gtk.FileDialog(title=title, modal=True, filters=filters, default_filter=lists)

    def _picked(self, finish, result, use):
        try:
            file = finish(result)
        except GLib.Error:
            return  # Cancelled.
        if file is not None and file.get_path():
            use(file.get_path())

    def choose_import(self):
        dialog = self._file_dialog(
            _("Add Macros From a File"), _(macro_file.OPEN_FILTER_NAME), "txt", "tsv"
        )
        dialog.open(
            self.list.get_root(),
            None,
            lambda d, result: self._picked(d.open_finish, result, self.import_from),
        )

    def choose_export(self):
        dialog = self._file_dialog(_("Save Macros to a File"), _(macro_file.FILTER_NAME), "txt")
        dialog.set_initial_name(macro_file.FILE_NAME)
        dialog.save(
            self.list.get_root(),
            None,
            lambda d, result: self._picked(d.save_finish, result, self.export_to),
        )

    def _say(self, text, undo=None):
        if self.show_message:
            self.show_message(text, undo)

    def _show_details(self, text="", differing=()):
        self._differing = list(differing)
        self.details_row.set_title(text)
        self.details_row.set_visible(bool(text))
        self.use_file_button.set_visible(bool(self._differing))
        if text and self.on_details:
            self.on_details()

    def import_from(self, path):
        # fcitx5 may have been restarted since the page last read the table.
        self.refresh_status()
        self._show_details()
        if self.table.read_failed:
            self._say(macros.read_failed_text())
            return
        try:
            found = macro_file.read(path)
        except (OSError, ValueError) as e:
            self._say(macro_file.error_text(path, e))
            return
        before = [dict(e) for e in self.table.entries]
        merged = macro_file.merge(before, found.entries)
        if not self.table.can_save_scopes(merged.entries):
            self._say(macros.older_engine_text())
            return
        if not merged.added:
            self._say(macro_file.nothing_new_text(path))
            self._show_details(macro_file.details_text(merged, found.skipped), merged.differing)
            return
        if self._put_from_file(merged.entries):
            self._say(macro_file.added_text(os.path.basename(path), merged), self._undo_to(before))
            self._show_details(macro_file.details_text(merged, found.skipped), merged.differing)

    def _take_from_file(self):
        before = [dict(e) for e in self.table.entries]
        keys = [entry["Key"] for entry in self._differing]
        if self._put_from_file(macro_file.take_from_file(before, self._differing)):
            self._say(macro_file.took_text(keys), self._undo_to(before))

    def _put_from_file(self, entries):
        done = self._put(entries)
        if self.on_added:
            self.on_added()
        return done

    def _undo_to(self, entries):
        return lambda: self._put(entries, undoing=True)

    def _put(self, entries, undoing=False):
        """Saves `entries` as the user's macros; on failure the page keeps what it had."""
        had = self.table.entries
        self.table.entries = [dict(e) for e in entries]
        ok = self.table.save()
        if ok:
            self._show_details()
        else:
            self.table.entries = had
            if not undoing:
                self._say(_("Could not save. Check that fcitx5 is running."))
        self.refresh()
        self.refresh_status()
        return ok

    def export_to(self, path):
        if self.table.read_failed:
            # The table is then empty, which must not replace a file.
            self._say(macros.read_failed_text())
            return
        try:
            macro_file.write(path, self.table.entries)
        except OSError as e:
            self._say(macro_file.error_text(path, e))
            return
        self._say(macro_file.saved_text(os.path.basename(path), len(self.table.entries)))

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

    def _refilter(self):
        self.list.invalidate_filter()
        GLib.idle_add(self._fit_list)

    def _fit_list(self):
        # A page lays out a scrolled window at its smallest height, which here is one row.
        rows = self.list.measure(Gtk.Orientation.VERTICAL, self.scroller.get_width())[1]
        self.scroller.set_min_content_height(min(rows, LIST_HEIGHT))
        return GLib.SOURCE_REMOVE

    def _on_filter(self, button, kind):
        if button.get_active():
            self.filter = kind
            self._refilter()

    def _index(self, key):
        # The engine ignores case in macro keys.
        return next(
            (i for i, e in enumerate(self.table.entries) if e["Key"].lower() == key.lower()), None
        )

    def _show_scope_of_key(self):
        """Shows the scope of the macro whose key is typed, so Update keeps it unless it is changed."""
        index = self._index(self.key_row.get_text())
        if index is not None:
            scope = macros.scope_of(self.table.entries[index])
            self.scope_row.set_selected(macros.SCOPES.index(scope))
        elif self._scope_is_of_row:
            self.scope_row.set_selected(0)
        # A scope picked for a new key stays while that key is corrected.
        self._scope_is_of_row = index is not None

    # What the page for texts of several lines edits.

    def entries(self):
        return [dict(e) for e in self.table.entries]

    def put(self, entries):
        return self._put(entries)

    def can_read(self):
        return not self.table.read_failed

    def can_save_scope(self, scope):
        return not self.table.read_failed and self.table.can_save_scope(scope)

    def _on_editor_typed(self):
        if self._filling:
            return
        text = self.value_row.get_text()
        if macros.has_lines(text) and self._set_aside is None:
            self._take_lines(macro_templates.clean(text))
        else:
            self._check()

    def _take_lines(self, text):
        """Takes a pasted text of several lines to the page that has room for it."""
        if not macros.has_lines(text) or self.open_templates is None:
            # Not while the entry is still putting the paste in.
            GLib.idle_add(self.value_row.set_text, text.replace("\n", " "))
            return
        self._filling = True
        key = self.key_row.get_text().strip()
        scope = macros.SCOPES[self.scope_row.get_selected()]
        known = self._index(key) is not None

        def move():
            self._clear_editor()
            page = self.open_templates()
            if known:
                page.open_key(key, text, scope)
            else:
                page.open_new(key, text, scope)

        GLib.idle_add(move)

    def _clear_editor(self):
        # A text of several lines is still there when the key goes, and must not move twice.
        self._filling = True
        self.key_row.set_text("")
        self.value_row.set_text("")
        self.value_row.set_editable(True)
        self._set_aside = None
        self._filling = False
        self.scope_row.set_selected(0)
        self._check()

    def _show_lines_of_key(self, index):
        """Shows the first line of a macro of several lines without letting one line replace it."""
        text = self.table.entries[index]["Value"] if index is not None else ""
        if macros.has_lines(text):
            if self._set_aside is None:
                self._set_aside = self.value_row.get_text()
            shown = macros.summary(text)
        elif self._set_aside is not None:
            shown, self._set_aside = self._set_aside, None
        else:
            return
        self.value_row.set_editable(self._set_aside is None)
        self._filling = True
        self.value_row.set_text(shown)
        self._filling = False

    def _check(self):
        key = self.key_row.get_text()
        index = self._index(key)
        self._show_lines_of_key(index)
        bad = macros.is_invalid_key(key)
        show_refusal(self.key_row, self.key_note, _(macros.INVALID_KEY) if bad else "")
        if self._set_aside is not None:
            self.add_button.set_label(_("Edit template…"))
            self.add_button.set_sensitive(True)
            return
        self.add_button.set_label(_("Update") if index is not None else _("Add"))
        scope = macros.SCOPES[self.scope_row.get_selected()]
        self.add_button.set_sensitive(
            bool(key)
            and not bad
            and bool(self.value_row.get_text())
            and self.table.can_save_scope(scope)
        )

    def _add(self):
        if not self.add_button.get_sensitive():
            return
        key, value = self.key_row.get_text(), self.value_row.get_text()
        if self._set_aside is not None:
            scope = macros.SCOPES[self.scope_row.get_selected()]
            picked = scope != macros.scope_of(self.table.entries[self._index(key)])
            self._open_lines_of(key, scope if picked else None)
            return
        entry = macros.row(key, value, macros.SCOPES[self.scope_row.get_selected()])
        index = self._index(key)

        def put():
            if index is None:
                self.table.entries.append(entry)
            else:
                self.table.entries[index] = entry

        if self._change(put, _("Macros")):
            self.editor_group.set_description(None)
            self._clear_editor()
            self.key_row.grab_focus()

    def _remove(self, key):
        index = self._index(key)
        if index is not None:
            self._change(lambda: self.table.entries.pop(index), _("Macros"))

    def _open_lines_of(self, key, scope=None):
        self._clear_editor()
        self.open_templates().open_key(key, scope=scope)

    def _edit(self, entry):
        if macros.has_lines(entry["Value"]) and self.open_templates:
            self._open_lines_of(entry["Key"])
            return
        self.key_row.set_text(entry["Key"])
        self.value_row.set_text(entry["Value"])
        # A key that was already typed sends no change.
        self._show_scope_of_key()
        self.editor_group.set_description(
            _(chat_shorthand.BUILTIN_HINT) if entry.get("builtin") else None
        )
        self.value_row.grab_focus()

    def _change(self, change, label, write=None):
        """Applies and saves a change, or puts the page back as it was if fcitx5 refuses it.

        write, when given, saves in place of the table and also changes the kept words.
        """
        # Not reloaded on failure: an fcitx5 that is restarting cannot be read, and the page would
        # show no macros.
        self._show_details()
        options, entries = dict(self.table.options), [dict(e) for e in self.table.entries]
        change()
        ok = (
            self.on_save(write, label, with_kept=True)
            if write
            else self.on_save(self.table.save, label)
        )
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
        self.scope_row.set_subtitle(self.table.scope_hint())
        self.empty.set_label("" if self.table.read_failed else _("No macros found."))
        lists.clear(self.list)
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
        own = bool(self.table.entries)
        self.export_button.set_sensitive(own)
        self.file_row.set_subtitle(_(macro_file.HINT if own else macro_file.EMPTY_HINT))
        self._drawn = (
            self.chat_entries,
            self.table.options["EnableMacro"],
            self.table.options["ChatShorthand"],
        )
        self._check()
        GLib.idle_add(self._fit_list)

    def _row(self, entry):
        row = Adw.ActionRow(use_markup=False, activatable=True)
        row.set_title(entry["Key"])
        parts = [macros.summary(entry["Value"]), chat_shorthand.source(False)]
        if macros.scope_of(entry) != macros.SCOPES[0]:
            parts.append(macros.scope_label(entry["Scope"]))
        row.set_subtitle(" · ".join(parts))
        row.entry = entry
        if not self.table.options["EnableMacro"]:
            row.add_css_class("dim-label")
        if macros.is_invalid_key(entry["Key"]):
            row.add_css_class("error")
            row.set_tooltip_text(_(macros.INVALID_KEY))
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
        row.expand_handler = switch.connect(
            "state-set", lambda _s, on: self._on_expand(entry.key, on)
        )
        row.add_suffix(switch)
        row.switch = switch
        return row

    def _on_expand(self, key, expands):
        # The switch then shows what Ngó Sen answered, not the click.
        self.set_expands(key, expands)
        return True
