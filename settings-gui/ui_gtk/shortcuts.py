# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Shortcuts and Modes pages: the switch key, the mode keys and the order of the mode menu."""

from core.catalog import (
    HINTS,
    MODE_KEY_TO_INTERNAL_NAME,
    MODE_LIST_HELP,
    MODE_LIST_HINTS,
    MODE_LISTS,
    MODE_SHORTCUT_TO_VISIBILITY,
    MODE_SWITCHES,
    SETTINGS_MAP,
    SettingsCategory,
    mode_group,
    mode_order,
)
from gi.repository import Adw, Gdk, GLib, GObject, Gtk
from i18n import _

from core import mode_page
from ui_gtk.hotkey_button import HotkeyButton
from ui_gtk.status_row import older_fcitx_group


class ShortcutsPage:
    """on_change(key, value) saves each change at once; other_methods says fcitx5 has more."""

    def __init__(
        self,
        model,
        on_change,
        other_methods=False,
        category=SettingsCategory.SHORTCUTS,
        dbus=None,
        open_setting=None,
    ):
        self.model = model
        self.on_change = on_change
        self.dbus = dbus
        self.open_setting = open_setting or (lambda _key: False)
        self.hotkeys = {}
        self.mode_lists = []
        self.mode_rows = {}
        self.mode_checks = {}
        self.mode_keys = {}
        self.mode_status = {}
        self.mode_notes = {}
        self._menu = None
        self._refocus = None
        self._rebuild_pending = False
        if category == SettingsCategory.MODES:
            title, icon = _("Modes"), "view-list-symbolic"
        else:
            title, icon = _("Shortcuts"), "preferences-desktop-keyboard-shortcuts-symbolic"
        self.page = Adw.PreferencesPage(title=title, icon_name=icon)
        older, self.older_note = older_fcitx_group(model, category)
        self.page.add(older)
        for group_title, keys in SETTINGS_MAP[category].items():
            if group_title in MODE_LISTS:
                self.page.add(self._modes(group_title, MODE_LISTS[group_title]))
            else:
                # The Shortcuts tab needs no group title; the Modes page names its keys.
                shown = _(group_title) if category == SettingsCategory.MODES else None
                self.page.add(self._hotkeys(keys, other_methods, shown))
        self._fill_modes()
        self.refresh_status()

    def _hotkeys(self, keys, other_methods, title=None):
        group = Adw.PreferencesGroup(title=title) if title else Adw.PreferencesGroup()
        for key in keys:
            item = self.model.metadata.get(key)
            if not item:
                continue
            if "Enum" in item[4]:
                group.add(self._choice(key, item))
                continue
            toggle = key == "ToggleKey"
            shown = self.model.shown_toggle_key(key) if toggle else self._first(key)
            row = Adw.ActionRow(title=_(item[2]), use_markup=False)
            lines = [_(HINTS[key])] if key in HINTS else []
            if toggle and other_methods:
                lines.append(
                    _("fcitx5 has other input methods too; its own key still switches to them.")
                )
            row.set_subtitle(" ".join(lines))
            button = HotkeyButton(shown)
            button.connect("recorded", lambda _b, text, k=key: self._record(k, text))
            clear = Gtk.Button(
                icon_name="edit-clear-symbolic",
                valign=Gtk.Align.CENTER,
                tooltip_text=_("Clear hotkey"),
                css_classes=["flat"],
            )
            clear.connect("clicked", lambda _b, k=key: self._record(k, ""))
            row.add_suffix(button)
            row.add_suffix(clear)
            self.hotkeys[key] = button
            group.add(row)
            if toggle:
                group.add(self._offer(key))
        return group

    def _choice(self, key, item):
        enum = item[4]["Enum"]
        values = [str(enum[k]) for k in sorted(enum, key=int)]
        row = Adw.ComboRow(title=_(item[2]), use_markup=False)
        if key in HINTS:
            row.set_subtitle(_(HINTS[key]))
        row.set_model(Gtk.StringList.new([_(v) for v in values]))
        current = str(self.model.current.get(key, self.model.default(key)))
        if current in values:
            row.set_selected(values.index(current))
        row.connect("notify::selected", lambda r, _p: self._changed(key, values[r.get_selected()]))
        self.hotkeys[key] = row
        return row

    def _offer(self, key):
        # Upgrades kept Ctrl+Space; UniKey's key is one click away.
        self.offer = Adw.ActionRow(
            title=_("Switch with Ctrl+Shift, as in UniKey?"), use_markup=False
        )
        use = Gtk.Button(label=_("Use Ctrl+Shift"), valign=Gtk.Align.CENTER)
        use.connect("clicked", lambda _b: self._use_ctrl_shift(key))
        self.offer.add_suffix(use)
        self.offer.set_visible(not self.model.toggle_is_ctrl_shift(key))
        return self.offer

    def control_for(self, key):
        """The row or button that edits a setting, for the window to show and focus."""
        return self.hotkeys.get(key) or self.mode_rows.get(key) or self.mode_checks.get(key)

    def value_of(self, key):
        return self.model.value_of(key)

    def _first(self, key):
        return next(iter(self.model.hotkeys(key)), "")

    def _record(self, key, text):
        if key == "ToggleKey":
            self.model.set_toggle_key(text, key)
            self.hotkeys[key].set_key(self.model.shown_toggle_key(key))
            self.offer.set_visible(not self.model.toggle_is_ctrl_shift(key))
        else:
            self.model.set_first_hotkey(key, text)
            self.hotkeys[key].set_key(self._first(key))
        self._changed(key, self.model.current[key])

    def _changed(self, key, value):
        self.on_change(key, value)
        self.show_conflicts()
        self._apply_locks()

    def _apply_locks(self):
        for key, button in self.mode_keys.items():
            button.set_sensitive(self.model.locked_by(key) is None)

    def _use_ctrl_shift(self, key):
        self.hotkeys[key].set_active(False)
        self._record(key, "")

    def _modes(self, title, names):
        group = Adw.PreferencesGroup(title=_(title), description=_(MODE_LIST_HINTS[title]))
        modes = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE, css_classes=["boxed-list"])
        modes.names = names
        self.mode_lists.append(modes)
        group.add(modes)
        for mode in names:
            if mode_page.hidden_note(mode, {}) is not None:
                group.add(self._hidden_note(mode))
        if names == MODE_SWITCHES:
            help_text = Gtk.Label(
                label=_(MODE_LIST_HELP),
                wrap=True,
                xalign=0,
                margin_top=12,
                css_classes=["dim-label"],
            )
            group.add(help_text)
        return group

    def _hidden_note(self, mode):
        # A row would join the group's own list, above the modes it is about.
        note = Gtk.Box(spacing=12, margin_top=12, visible=False)
        note.text = Gtk.Label(wrap=True, xalign=0, hexpand=True, css_classes=["dim-label"])
        button = Gtk.Button(label=_("Open setting"), valign=Gtk.Align.CENTER)
        button.connect("clicked", lambda _b: self._open_hidden_setting(mode))
        note.append(note.text)
        note.append(button)
        self.mode_notes[mode] = note
        return note

    def _saved_values(self):
        # A change that failed to save is still in the model, but not in the engine's menu.
        if self.dbus is None:
            return self.model.current
        return (self.dbus.get_config() or {}).get("values") or self.model.current

    def _open_hidden_setting(self, mode):
        found = mode_page.hidden_note(mode, self._saved_values())
        if found:
            self.open_setting(found[1])

    def refresh_status(self):
        """Says which apps have each switch on, and why a switch is missing from the menu."""
        if self.dbus is not None and self.mode_lists:
            self.mode_status = mode_page.switch_apps(self.dbus)
        keys = {name: key for key, name in MODE_KEY_TO_INTERNAL_NAME.items()}
        values = self._saved_values()
        for mode, note in self.mode_notes.items():
            found = mode_page.hidden_note(mode, values)
            title = _(self.model.metadata.get(keys[mode], (None, None, mode))[2])
            note.text.set_label(f"{title}: {found[0]}" if found else "")
            note.set_visible(found is not None)
        self.show_conflicts()

    def order(self):
        # The addon renames old mode names before it hands the config out.
        return mode_order(self.model.current.get("ModeOrder", ""))

    def _fill_modes(self):
        if self._menu is not None and self._menu.get_parent() is not None:
            # Its opener is about to be destroyed, so closing must not focus it.
            self._menu.opener = None
            self._menu.popdown()
            self._menu.unparent()
        self.mode_rows.clear()
        self.mode_checks.clear()
        self.mode_keys.clear()
        keys = {name: key for key, name in MODE_KEY_TO_INTERNAL_NAME.items()}
        order = self.order()
        for modes in self.mode_lists:
            modes.remove_all()
            for name in [n for n in order if n in modes.names]:
                key = keys.get(name)
                if key and key in self.model.metadata:
                    modes.append(self._mode_row(key, name))
        self._apply_locks()

    def _mode_row(self, key, name):
        row = Adw.ActionRow(title=_(self.model.metadata[key][2]), use_markup=False)
        row.add_prefix(Gtk.Image(icon_name="list-drag-handle-symbolic"))
        visible_key = MODE_SHORTCUT_TO_VISIBILITY[key]
        shown = Gtk.CheckButton(valign=Gtk.Align.CENTER)
        shown.set_active(str(self.model.current.get(visible_key, "True")).lower() == "true")
        shown.connect(
            "toggled", lambda b: self._changed(visible_key, "True" if b.get_active() else "False")
        )
        row.add_prefix(shown)
        self.mode_checks[visible_key] = shown
        button = HotkeyButton(
            str(self.model.current.get(key, self.model.default(key))), single=True
        )
        button.connect("recorded", lambda _b, text: self._changed(key, text))
        row.add_suffix(button)
        self.mode_keys[key] = button
        row.setting_key = key
        row.mode = name

        source = Gtk.DragSource(actions=Gdk.DragAction.MOVE)
        source.connect("prepare", lambda *_a: Gdk.ContentProvider.new_for_value(name))
        row.add_controller(source)
        target = Gtk.DropTarget.new(GObject.TYPE_STRING, Gdk.DragAction.MOVE)
        target.connect("drop", lambda _t, value, _x, _y: self.move(value, name))
        row.add_controller(target)
        row.keys = Gtk.EventControllerKey()
        row.keys.connect(
            "key-pressed", lambda _c, keyval, _code, state: self._on_key(name, keyval, state)
        )
        row.add_controller(row.keys)
        click = Gtk.GestureClick(button=Gdk.BUTTON_SECONDARY)
        click.connect("pressed", lambda *_a: self.open_menu(name))
        row.add_controller(click)
        self.mode_rows[key] = row
        return row

    def _on_key(self, name, keyval, state):
        # A key button waiting for a key keeps it in its own capture phase, so it never gets here.
        state &= Gtk.accelerator_get_default_mod_mask()
        if state == Gdk.ModifierType.ALT_MASK and keyval in (Gdk.KEY_Up, Gdk.KEY_Down):
            self.step(name, -1 if keyval == Gdk.KEY_Up else 1)
            return True
        if (keyval, state) in ((Gdk.KEY_Menu, 0), (Gdk.KEY_F10, Gdk.ModifierType.SHIFT_MASK)):
            self.open_menu(name)
            return True
        return False

    def _focus(self):
        root = self.page.get_root()
        return root.get_focus() if root else None

    def _group_of(self, name):
        shown = {MODE_KEY_TO_INTERNAL_NAME[key] for key in self.mode_rows}
        return [n for n in self.order() if n in shown and mode_group(n) == mode_group(name)]

    def open_menu(self, name):
        menu = self.row_menu(name)
        menu.opener = self._focus()
        menu.popup()

    def row_menu(self, name):
        """Move up and Move down for a mode, the keyboard's way to what a drag does."""
        if self._menu is None:
            self._menu = Gtk.Popover()
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            self._menu.up = Gtk.Button(label=_("Move up"), css_classes=["flat"])
            self._menu.down = Gtk.Button(label=_("Move down"), css_classes=["flat"])
            self._menu.up.connect("clicked", lambda _b: self._menu_step(-1))
            self._menu.down.connect("clicked", lambda _b: self._menu_step(1))
            box.append(self._menu.up)
            box.append(self._menu.down)
            self._menu.set_child(box)
            self._menu.opener = None
            self._menu.connect("closed", self._on_menu_closed)
        if self._menu.get_parent() is not None:
            self._menu.unparent()
        key = {n: k for k, n in MODE_KEY_TO_INTERNAL_NAME.items()}[name]
        self._menu.set_parent(self.mode_rows[key])
        self._menu.mode = name
        group = self._group_of(name)
        self._menu.up.set_sensitive(group.index(name) > 0)
        self._menu.down.set_sensitive(group.index(name) < len(group) - 1)
        return self._menu

    def _on_menu_closed(self, menu):
        opener, menu.opener = menu.opener, None
        if opener is not None:
            # Newer GTK puts the focus on the popover's parent after "closed" runs.
            GLib.idle_add(self._refocus_opener, opener, menu, menu.get_parent())

    def _refocus_opener(self, opener, menu, row):
        focus = self._focus()
        # Focus the user moved on to stays where it is.
        left_behind = focus is None or focus is row or focus.is_ancestor(menu)
        if left_behind and opener.get_root() is not None:
            opener.grab_focus()
        return GLib.SOURCE_REMOVE

    def _menu_step(self, step):
        opener, self._menu.opener = self._menu.opener, None
        self._menu.popdown()
        self.step(self._menu.mode, step, opener)

    def step(self, name, step, focus=None):
        """Moves a mode one place up or down within its group, keeping the focus on it."""
        group = self._group_of(name)
        to = group.index(name) + step
        if not 0 <= to < len(group):
            return False
        key = {n: k for k, n in MODE_KEY_TO_INTERNAL_NAME.items()}[name]
        focus = focus or self._focus()
        visible_key = MODE_SHORTCUT_TO_VISIBILITY[key]
        if focus is self.mode_checks.get(visible_key):
            self._refocus = lambda: self.mode_checks[visible_key]
        elif focus is self.mode_keys.get(key):
            self._refocus = lambda: self.mode_keys[key]
        else:
            self._refocus = lambda: self.mode_rows[key]
        return self.move(name, group[to])

    def move(self, name, onto):
        """Puts mode name where onto is, as a drop does."""
        order = self.order()
        if name == onto or name not in order or onto not in order:
            return False
        # The engine lists typing styles before the switches, so a drop across them would not stick.
        if mode_group(name) != mode_group(onto):
            return False
        # Dragged down it lands below the row, dragged up above it.
        below = order.index(onto) > order.index(name)
        order.remove(name)
        order.insert(order.index(onto) + below, name)
        self._changed("ModeOrder", ",".join(order))
        # The drop is still running on a row that rebuilding would destroy.
        if not self._rebuild_pending:
            self._rebuild_pending = True
            GLib.idle_add(self._rebuild_modes)
        return True

    def _rebuild_modes(self):
        self._rebuild_pending = False
        self._fill_modes()
        self.show_conflicts()
        if self._refocus is not None:
            self._refocus().grab_focus()
            self._refocus = None
        return GLib.SOURCE_REMOVE

    def show_conflicts(self):
        """Marks modes that share a key; nothing is saved until they no longer do."""
        conflicts = {
            key: message for message, keys in self.model.shortcut_conflicts() for key in keys
        }
        for key, row in self.mode_rows.items():
            message = conflicts.get(key)
            row.set_subtitle(message or self.mode_status.get(row.mode, ""))
            if message:
                row.add_css_class("error")
            else:
                row.remove_css_class("error")
        return bool(conflicts)
