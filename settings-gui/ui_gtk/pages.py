# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The pages of the GTK window, drawn from the same catalog as the Qt window."""

from core.brand import FEATURE_REQUEST_URL, REPO_URL
from core.catalog import (
    DEPENDS,
    HINTS,
    LEARNING_GROUP,
    MENU_ENTRIES,
    MODE_BUTTON_ORDER,
    MODE_HINTS,
    SETTINGS_MAP,
    SHORT_TYPING_GROUP,
    SUGGESTIONS_GROUP,
    TRAY_MENU,
    TYPING_EXAMPLES,
    TYPING_GROUP,
    SettingsCategory,
    menu_entry_count,
    shown_mode,
)
from core.corrections import Corrections
from core.corrections import line as corrections_line
from core.learned import Learned, how_it_learns
from core.suggest_apps import SuggestApps
from core.suggest_apps import toggle_hint as suggest_hint
from core.teencode_apps import TeencodeApps, toggle_hint
from gi.repository import Adw, Gtk
from i18n import _

from core import key_savings, page_status, per_app_page
from ui_gtk import brand
from ui_gtk.check_page import open_uri
from ui_gtk.learned_words import LearnedWords
from ui_gtk.status_row import older_fcitx_group, show_status, status_row
from ui_gtk.whats_new import tip_text


def _hinted(row, key):
    row.set_use_markup(False)
    if key in HINTS:
        row.set_subtitle(_(HINTS[key]))
    return row


def _show_value_whole(row):
    # Adwaita cuts the value short when a long hint shares the row.
    whole = Gtk.SignalListItemFactory()
    whole.connect("setup", lambda _f, item: item.set_child(Gtk.Label(xalign=0)))
    whole.connect("bind", lambda _f, item: item.get_child().set_label(item.get_item().get_string()))
    # The list keeps its own look, with the mark on the chosen value.
    row.set_list_factory(row.get_factory())
    row.set_factory(whole)


class SettingsPage:
    """One category of the catalog as rows; each change goes to on_change(key, value) at once."""

    def __init__(self, model, on_change, category, title, icon):
        self.model = model
        self.on_change = on_change
        self.rows = {}
        self._following = False
        self.menu_entries = None
        self.page = Adw.PreferencesPage(title=title, icon_name=icon)
        older, self.older_note = older_fcitx_group(model, category)
        self.page.add(older)
        self._add_header()
        for title, keys in SETTINGS_MAP[category].items():
            # The page title already says this one.
            group = Adw.PreferencesGroup(title="" if title == TYPING_GROUP else _(title))
            add = group.add
            if title == SHORT_TYPING_GROUP:
                self.short_typing_group = group
                group.set_visible(any(key in model.metadata for key in keys))
            if title == TRAY_MENU:
                # A Ngó Sen older than the tray menu options has none to show.
                if not any(key in model.metadata for key in keys):
                    continue
                group.set_title("")
                self.menu_entries = Adw.ExpanderRow(title=_(title))
                group.add(self.menu_entries)
                add = self.menu_entries.add_row
            for key in keys:
                item = model.metadata.get(key)
                if item:
                    for row in self._rows_for(item):
                        add(row)
            self._add_extras(title, group)
            self.page.add(group)
        for key, row in self.rows.items():
            row.setting_key = key
        self._show_menu_count()
        self._apply_locks()

    def _add_header(self):
        """Rows a page shows above its settings."""

    def _add_extras(self, title, group):
        """Rows a page adds after a group's settings."""

    def control_for(self, key):
        """The row that edits a setting, for the window to show and focus."""
        return self.rows.get(key)

    def value_of(self, key):
        return self.model.value_of(key)

    def refresh_status(self):
        """Follows what fcitx5 holds, for a change made elsewhere while the window was open."""
        model = page_status.read(self.model.dbus)
        if model and not self.model.modified:
            self.model.follow(model)
            self._show_values()

    def _apply_locks(self):
        for key in DEPENDS.keys() & self.rows.keys():
            row = self.rows[key]
            row.locked = self.model.locked_by(key) is not None
            row.set_visible(not row.locked)

    def _changed(self, key, value):
        if self._following:
            return
        self.on_change(key, value)
        if key in MENU_ENTRIES:
            self._show_menu_count()
        self._apply_locks()

    def _show_menu_count(self):
        if self.menu_entries is None:
            return
        keys = [key for key in MENU_ENTRIES if key in self.rows]
        shown = sum(self.value(key).lower() == "true" for key in keys)
        self.menu_entries.set_subtitle(menu_entry_count(shown, len(keys)))

    def _show_values(self):
        """Moves the rows to the model's values, as nothing the user changed."""
        self._following = True
        for key, row in self.rows.items():
            if isinstance(row, Adw.SwitchRow):
                row.set_active(self.value(key).lower() == "true")
            elif isinstance(row, Adw.ComboRow) and self.value(key) in row.values:
                row.set_selected(row.values.index(self.value(key)))
        if "Mode" in self.rows and shown_mode(self.value("Mode")) in self.mode_buttons:
            self.mode_buttons[shown_mode(self.value("Mode"))].set_active(True)
        self._following = False
        self._show_menu_count()
        self._apply_locks()

    def _shown(self, key, value):
        return _(value)

    def _switch_title(self, key, label):
        return _(label)

    def value(self, key):
        return str(self.model.current.get(key, self.model.default(key)))

    def _rows_for(self, item):
        key, kind, label, _default, annotations = item
        if key == "Mode":
            return [self._mode_row(key, label, annotations)]
        if "Enum" in annotations:
            row = self._combo_row(key, label, annotations["Enum"])
            if key == "InputMethod":
                self._show_example(row)
            return [row]
        if kind == "Boolean":
            return [self._switch_row(key, label)]
        return []

    def _mode_row(self, key, label, annotations):
        row = _hinted(Adw.ActionRow(title=_(label)), key)
        box = Gtk.Box(css_classes=["linked"], valign=Gtk.Align.CENTER)
        modes = set(annotations.get("Enum", {}).values())
        first = None
        self.mode_buttons = {}
        for mode in MODE_BUTTON_ORDER:
            if mode not in modes:
                continue
            button = Gtk.ToggleButton(label=_(mode), css_classes=["mode-button"])
            button.set_group(first)
            first = first or button
            button.set_active(mode == shown_mode(self.value(key)))
            button.connect("toggled", self._on_mode, key, mode)
            box.append(button)
            self.mode_buttons[mode] = button
        row.add_suffix(box)
        self.rows[key] = row
        self._show_mode_hint(shown_mode(self.value(key)))
        return row

    def _show_mode_hint(self, mode):
        self.rows["Mode"].set_subtitle(_(MODE_HINTS[mode]) if mode in MODE_HINTS else "")

    def _on_mode(self, button, key, mode):
        if button.get_active():
            self._show_mode_hint(mode)
            self._changed(key, mode)

    def _combo_row(self, key, label, enum):
        values = [
            str(enum[k]) for k in sorted(enum, key=lambda k: int(k) if str(k).isdigit() else k)
        ]
        row = _hinted(Adw.ComboRow(title=_(label)), key)
        _show_value_whole(row)
        row.set_model(Gtk.StringList.new([self._shown(key, v) for v in values]))
        if self.value(key) in values:
            row.set_selected(values.index(self.value(key)))
        row.values = values
        row.connect("notify::selected", self._on_combo, key)
        self.rows[key] = row
        return row

    def _on_combo(self, row, _param, key):
        self._changed(key, row.values[row.get_selected()])

    def _show_example(self, combo):
        self.example = Gtk.Label(css_classes=["typed"], valign=Gtk.Align.CENTER)

        def show(*_args):
            self.example.set_text(TYPING_EXAMPLES.get(combo.values[combo.get_selected()], ""))

        combo.connect("notify::selected", show)
        show()
        combo.add_suffix(self.example)

    def _switch_row(self, key, label):
        row = _hinted(Adw.SwitchRow(title=self._switch_title(key, label)), key)
        row.set_active(self.value(key).lower() == "true")
        row.connect("notify::active", self._on_switch, key)
        self.rows[key] = row
        return row

    def _on_switch(self, row, _param, key):
        self._changed(key, "True" if row.get_active() else "False")


class AppsOnGroup:
    """Which apps a mode menu key turned something on in, as one row that opens the Per app page.

    read_apps() gives the apps; hint() gives the group's description; group, if given, takes the
    row under the settings it has.
    """

    def __init__(self, read_apps, title, hint, group=None):
        self._read_apps = read_apps
        self._hint = hint
        self.group = group or Adw.PreferencesGroup(title=title)
        self.list = Gtk.ListBox(selection_mode=Gtk.SelectionMode.NONE, css_classes=["boxed-list"])
        if group:
            # libadwaita leaves no gap between the group's rows and other widgets.
            self.list.set_margin_top(12)
        # App names are the user's own entries, not settings to find.
        self.list.searchable = False
        self.row = Adw.ActionRow(use_markup=False)
        self.arrow = Gtk.Image(icon_name="go-next-symbolic")
        self.row.add_suffix(self.arrow)
        self.row.connect("activated", self._open)
        self.list.append(self.row)
        self.group.add(self.list)

    def refresh(self):
        # The keyboard may have turned it on in an app since the page was built.
        self.show(self._read_apps())

    def show(self, apps):
        self.group.set_description(self._hint())
        self.row.set_title(per_app_page.apps_on_text(apps))
        # With no app there is nothing to open, so the row is no Tab stop either.
        self.row.set_activatable(bool(apps))
        self.row.set_focusable(bool(apps))
        self.row.set_tooltip_text(_("View on the Per app page") if apps else None)
        self.arrow.set_visible(bool(apps))
        if apps:
            self.row.remove_css_class("dim-label")
        else:
            self.row.add_css_class("dim-label")

    def _open(self, _row):
        # AdwActionRow says it was activated even when it is not activatable.
        if self.row.get_activatable():
            getattr(self.row.get_root(), "show_page", lambda _name: None)("per-app")


def _try_it_group():
    group = Adw.PreferencesGroup()
    entry = Adw.EntryRow(title=_("Type here to test"))
    entry.add_css_class("typed")
    group.add(entry)
    return group


class TypingPage(SettingsPage):
    """tip, if given, shows above the settings; on_tip(…) runs when it is clicked."""

    def __init__(self, model, on_change, tip=None, on_tip=None):
        self.tip = tip
        self.on_tip = on_tip
        self.custom_note = status_row()
        super().__init__(
            model, on_change, SettingsCategory.TYPING, _("Typing"), "input-keyboard-symbolic"
        )
        self.teencode = AppsOnGroup(
            TeencodeApps(model.dbus).read,
            _("Teencode"),
            lambda: toggle_hint(self.value_of("ModeMenuKey"), self.value_of("ShortcutTeencode")),
        )
        self.page.add(self.teencode.group)
        self.page.add(_try_it_group())
        self.refresh_status()

    def _rows_for(self, item):
        rows = super()._rows_for(item)
        if item[0] == "InputMethod":
            rows.append(self.custom_note)
        return rows

    def refresh_status(self):
        """Shows the notes that depend on what fcitx5 holds, without rebuilding the page."""
        model = page_status.read(self.model.dbus)
        if model and not self.model.modified:
            self.model.follow(model)
            self._show_values()
        show_status(
            self.custom_note,
            page_status.custom_without_keys_line(model, self.model.dbus) if model else "",
        )
        self.teencode.refresh()

    def _add_header(self):
        if self.tip is None:
            return
        group = Adw.PreferencesGroup()
        row = Adw.ActionRow(
            title=_("Tip: {}").format(tip_text(self.tip)), use_markup=False, activatable=True
        )
        row.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
        if self.on_tip:
            row.connect("activated", lambda _r: self.on_tip())
        # A tip may name a setting, which the search would then open in its place.
        row.searchable = False
        self.tip_row = row
        group.add(row)
        self.page.add(group)


class QuickPage(SettingsPage):
    """open_macros() shows the macro list."""

    def __init__(self, model, on_change, open_macros):
        super().__init__(
            model,
            on_change,
            SettingsCategory.QUICK,
            _("Quick typing"),
            "media-seek-forward-symbolic",
        )
        macros = Adw.PreferencesGroup(title=_("Macros"))
        self.macros_row = Adw.ActionRow(title=_("Open the macro list…"), activatable=True)
        # Search leads to the macro page itself.
        self.macros_row.searchable = False
        self.macros_row.add_suffix(Gtk.Image(icon_name="go-next-symbolic"))
        self.macros_row.connect("activated", lambda _r: open_macros())
        macros.add(self.macros_row)
        self.page.add(macros)
        self.page.add(_try_it_group())
        self._show_savings()

    def _add_header(self):
        self.savings_note = status_row()
        self.savings_group = Adw.PreferencesGroup()
        self.savings_group.add(self.savings_note)
        self.page.add(self.savings_group)

    def refresh_status(self):
        super().refresh_status()
        self._show_savings()

    def _changed(self, key, value):
        super()._changed(key, value)
        self._show_savings()

    def _show_savings(self):
        line = page_status.savings_line(self.model)
        show_status(self.savings_note, line)
        # A group whose only row is hidden still draws an empty frame.
        self.savings_group.set_visible(bool(line))
        self.short_typing_group.set_description(page_status.short_typing_line(self.model))
        for key in key_savings.KEYS:
            if key in self.rows:
                self.rows[key].set_subtitle(page_status.hint_with_saving(self.model, key))


class GuessingPage(SettingsPage):
    """show_message(text, undo) shows a toast."""

    def __init__(self, model, on_change, show_message=None):
        self.show_message = show_message
        self.learned = Learned(model.dbus)
        self.corrections = Corrections(model.dbus)
        self.retone_note = status_row()
        super().__init__(
            model,
            on_change,
            SettingsCategory.GUESSING,
            _("Word guessing"),
            "tools-check-spelling-symbolic",
        )
        # Text typed in this window since, such as on the Typing page, is learned too.
        self.page.connect("map", lambda _page: self._show_learned())
        self.refresh_status()

    def _add_header(self):
        self.table_note = status_row()
        group = Adw.PreferencesGroup()
        group.add(self.table_note)
        self.page.add(group)

    def _add_extras(self, title, group):
        if title == SUGGESTIONS_GROUP:
            self.suggest = AppsOnGroup(
                SuggestApps(self.model.dbus).read,
                _(title),
                lambda: suggest_hint(
                    self.value_of("ModeMenuKey"),
                    self.value_of("ShortcutSuggest"),
                    self.value_of("LockWordModifier"),
                ),
                group,
            )
        if title != LEARNING_GROUP:
            return
        # Not in DEPENDS: what was learned can be seen and forgotten with guessing off.
        self.learned_row = Adw.ActionRow(title=_("Learned"), use_markup=False)
        self.view_button = Gtk.Button(label=_("View"), valign=Gtk.Align.CENTER)
        self.view_button.connect("clicked", lambda _b: self.toggle_view())
        forget = Gtk.Button(label=_("Forget all…"), valign=Gtk.Align.CENTER)
        forget.connect("clicked", lambda _b: self.confirm_forget())
        self.learned_row.add_suffix(self.view_button)
        self.learned_row.add_suffix(forget)
        group.add(self.learned_row)
        self.learned_text = Gtk.TextView(
            editable=False,
            cursor_visible=False,
            monospace=True,
            top_margin=8,
            bottom_margin=8,
            left_margin=8,
            right_margin=8,
        )
        self.learned_text.update_property(
            [Gtk.AccessibleProperty.LABEL], [_("What Đoán dấu learned")]
        )
        self.learned_view = Gtk.ScrolledWindow(
            child=self.learned_text,
            min_content_height=160,
            max_content_height=320,
            propagate_natural_height=True,
            css_classes=["card"],
            margin_top=12,
            visible=False,
        )
        self.learned_view.searchable = False
        group.add(self.learned_view)
        self.corrections_list = Adw.ExpanderRow(title=_("Words it changes"), use_markup=False)
        self.corrections_list.searchable = False
        self.correction_entries = None
        self.correction_rows = []
        group.add(self.corrections_list)
        self.learned_words = LearnedWords(self.model.dbus, group, self._message)
        self.how_it_learns = Adw.ExpanderRow(
            title=_("How it learns and where it is kept"), use_markup=False
        )
        self.how_it_learns_lines = []
        for text in how_it_learns():
            label = Gtk.Label(
                label=text, wrap=True, xalign=0, selectable=True, margin_top=8, margin_bottom=8
            )
            label.set_margin_start(12)
            label.set_margin_end(12)
            self.how_it_learns.add_row(label)
            self.how_it_learns_lines.append(label)
        group.add(self.how_it_learns)

    def _rows_for(self, item):
        rows = super()._rows_for(item)
        if item[0] == "RetoneSelection":
            rows.append(self.retone_note)
        return rows

    def refresh_status(self):
        super().refresh_status()
        model = page_status.read(self.model.dbus)
        show_status(self.retone_note, page_status.retone_line(model) if model else "")
        self._show_learned()
        self.suggest.refresh()

    def _show_corrections(self):
        entries, why = self.corrections.entries()
        self.corrections_list.set_subtitle(why or corrections_line(entries))
        self.corrections_list.set_enable_expansion(bool(entries))
        if entries == self.correction_entries:
            return
        self.correction_entries = entries
        for row in self.correction_rows:
            self.corrections_list.remove(row)
        self.correction_rows = [self._correction_row(entry) for entry in entries or []]
        for row in self.correction_rows:
            self.corrections_list.add_row(row)

    def _correction_row(self, entry):
        row = Adw.ActionRow(title=entry.typed, subtitle=entry.meant, use_markup=False)
        button = Gtk.Button(label=_("Stop changing"), valign=Gtk.Align.CENTER)
        button.update_property(
            [Gtk.AccessibleProperty.LABEL], [_("Stop changing {}").format(entry.typed)]
        )
        button.connect("clicked", lambda _b: self.drop_correction(entry.typed))
        row.add_suffix(button)
        return row

    def drop_correction(self, typed):
        _done, line = self.corrections.drop(typed)
        self._message(line)
        self._show_corrections()

    def _show_learned(self):
        status = self.learned.status()
        self.learned_row.set_subtitle(status.line)
        self._show_corrections()
        self.learned_words.refresh()
        show_status(
            self.table_note,
            _("The guessing table is not installed, so Đoán dấu cannot add marks yet.")
            if status.table_missing
            else "",
        )
        if self.learned_view.get_visible():
            self._fill_view()

    def _fill_view(self):
        text, failed = self.learned.view()
        if failed:
            self._hide_view()
            self._message(failed)
            return
        self.learned_text.get_buffer().set_text(text)
        self.learned_view.set_visible(True)
        self.view_button.set_label(_("Hide"))

    def _hide_view(self):
        self.learned_view.set_visible(False)
        self.learned_text.get_buffer().set_text("")
        self.view_button.set_label(_("View"))

    def toggle_view(self):
        if self.learned_view.get_visible():
            self._hide_view()
        else:
            self._fill_view()

    def confirm_forget(self):
        dialog = Adw.AlertDialog(
            heading=_("Forget what Đoán dấu learned?"),
            body=_(
                "Đoán dấu will guess from its table alone, as on a new machine, and keep only"
                " your own words. This cannot be undone."
            ),
        )
        dialog.add_response("cancel", _("&Cancel").replace("&", "_"))
        dialog.add_response("forget", _("Forget all"))
        dialog.set_response_appearance("forget", Adw.ResponseAppearance.DESTRUCTIVE)
        dialog.set_default_response("cancel")
        dialog.set_close_response("cancel")
        dialog.connect("response", lambda _d, response: response == "forget" and self.forget())
        dialog.present(self.page.get_root())
        return dialog

    def forget(self):
        _forgot, line = self.learned.forget()
        self._message(line)
        self._show_learned()

    def _message(self, text):
        if self.show_message:
            self.show_message(text, None)


def _label(text, *css, markup=False):
    label = Gtk.Label(wrap=True, justify=Gtk.Justification.CENTER, max_width_chars=50)
    if markup:
        label.set_markup(text)
    else:
        label.set_text(text)
    for name in css:
        label.add_css_class(name)
    return label


def _link_button(label, uri):
    button = Gtk.Button(label=label, css_classes=["pill"], halign=Gtk.Align.CENTER)
    button.connect("clicked", lambda b: open_uri(b, uri))
    return button


def about_page(version):
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
    box.set_margin_top(24)
    box.set_margin_bottom(24)
    box.append(Gtk.Image(icon_name=brand.LOGO, pixel_size=80))
    box.append(_label("Ngó Sen", "wordmark"))
    box.append(_label(_("Version {}").format(version), "dim-label"))
    box.append(
        _label(_("Vietnamese input method for fcitx5 on Linux that types like UniKey on Windows."))
    )
    box.append(_label(f'<a href="{REPO_URL}">{REPO_URL}</a>', markup=True))
    box.append(_link_button(_("Request Feature"), FEATURE_REQUEST_URL))
    box.append(Gtk.Separator())
    box.append(_label(_("Developed by Nguyen Phi")))
    box.append(Gtk.Separator())
    box.append(_label(_("Licensed under the GNU General Public License v3.0"), "dim-label"))
    clamp = Adw.Clamp(maximum_size=600, child=box)
    return Gtk.ScrolledWindow(child=clamp, hscrollbar_policy=Gtk.PolicyType.NEVER)
