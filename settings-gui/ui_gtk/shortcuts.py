# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Shortcuts and Modes pages: the switch key, the mode menu key and what the menu lists."""

from core.catalog import (
    HINTS,
    SETTINGS_MAP,
    SettingsCategory,
)
from gi.repository import Adw, Gtk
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
    ):
        self.model = model
        self.on_change = on_change
        self.dbus = dbus
        self.hotkeys = {}
        self.switches = {}
        if category == SettingsCategory.MODES:
            title, icon = _("Modes"), "view-list-symbolic"
        else:
            title, icon = _("Shortcuts"), "preferences-desktop-keyboard-shortcuts-symbolic"
        self.page = Adw.PreferencesPage(title=title, icon_name=icon)
        older, self.older_note = older_fcitx_group(model, category)
        self.page.add(older)
        for group_title, keys in SETTINGS_MAP[category].items():
            # The Shortcuts tab needs no group title; the Modes page names its groups.
            shown = _(group_title) if category == SettingsCategory.MODES else None
            self.page.add(self._settings(keys, other_methods, shown))
        self.refresh_status()

    def _settings(self, keys, other_methods, title=None):
        group = Adw.PreferencesGroup(title=title) if title else Adw.PreferencesGroup()
        for key in keys:
            item = self.model.metadata.get(key)
            if not item:
                continue
            if key in mode_page.SWITCH_TABLES:
                group.add(self._switch(key, item))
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

    def _switch(self, key, item):
        row = Adw.SwitchRow(title=_(item[2]), use_markup=False)
        row.set_active(str(self.value_of(key)).lower() == "true")
        row.connect("notify::active", lambda r, _p: self._changed(key, str(r.get_active())))
        self.switches[key] = row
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
        return self.hotkeys.get(key) or self.switches.get(key)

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

    def _use_ctrl_shift(self, key):
        self.hotkeys[key].set_active(False)
        self._record(key, "")

    def refresh_status(self):
        """Says which apps have each switch on, and why one is missing from the menu."""
        if self.dbus is None or not self.switches:
            return
        # A change that failed to save is still in the model, but not in the engine's menu.
        values = (self.dbus.get_config() or {}).get("values") or self.model.current
        hints = mode_page.switch_hints(self.dbus, values)
        for key, row in self.switches.items():
            row.set_subtitle(hints[key])
