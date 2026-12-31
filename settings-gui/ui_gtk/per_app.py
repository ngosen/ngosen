# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""What each app has of its own: one row per app that opens to its settings."""

from core.catalog import SettingsCategory
from core.per_app_page import PerAppList
from gi.repository import Adw, GLib, Gtk
from i18n import _

from core import per_app_page
from ui_gtk.pages import SettingsPage

ICON = "view-list-symbolic"


def _focus_row(row):
    # child_focus() would move on from a focus already inside the row.
    root = row.get_root()
    focus = root.get_focus() if root else None
    if focus is not None and focus.is_ancestor(row):
        return
    # grab_focus() on an expander row does nothing on libadwaita 1.5; this reaches its header.
    row.child_focus(Gtk.DirectionType.TAB_FORWARD)


def _with_button(label, on_click):
    """A line with one button at its end, as (row, button)."""
    row = Adw.ActionRow(use_markup=False)
    row.set_title_lines(0)
    row.set_subtitle_lines(0)
    button = Gtk.Button(label=label, valign=Gtk.Align.CENTER)
    button.connect("clicked", lambda _b: on_click())
    row.add_suffix(button)
    return row, button


class ValueRow(Adw.ComboRow):
    """A choice of one value, with a hint below its name when there is something to say."""

    def __init__(self, name, on_pick):
        super().__init__(title=name, use_markup=False)
        self.set_subtitle_lines(0)
        self._on_pick = on_pick
        # Setting it from here must not count as the user changing it.
        self._filling = False
        self._picking = False
        self._options = []
        self._latest = ("", [], "")
        self.connect("notify::selected", self._picked)

    def show_value(self, value, options, hint):
        self._latest = (value, options, hint)
        self._filling = True
        # libadwaita 1.5 crashes when the choices change while it reports the one picked. Only the
        # last can go by picking another, so the ones before keep their places until later.
        if options != self._options and not self._picking:
            self._options = options
            self.set_model(Gtk.StringList.new([text for _value, text in options]))
        self.set_selected([held for held, _text in options].index(value))
        self.set_subtitle(hint)
        self._filling = False

    def _picked(self, *_args):
        at = self.get_selected()
        if self._filling or at >= len(self._options):
            return
        value = self._options[at][0]
        # A choice put back after a failed save is reported late, once _filling is over.
        if value in (per_app_page.MIXED, self._latest[0]):
            return
        self._picking = True
        self._on_pick(value)
        self._picking = False
        if self._latest[1] != self._options:
            GLib.idle_add(self._catch_up)

    def _catch_up(self):
        self.show_value(*self._latest)
        return GLib.SOURCE_REMOVE


class AppRow(Adw.ExpanderRow):
    """One app. Its controls stay for as long as the app is listed, so focus stays on them too."""

    def __init__(self, page, key):
        super().__init__(use_markup=False)
        self.app_key = key
        self._page = page
        # Setting a switch from here must not count as the user changing it.
        self._filling = False
        self.mode = ValueRow(_("Mode"), lambda value: page.set_mode(key, value))
        self.add_row(self.mode)
        self.choices = {}
        for table, (_key, name) in per_app_page.CHOICES.items():
            choice = ValueRow(_(name), lambda v, t=table: page.change("set_choice", key, t, v))
            self.add_row(choice)
            self.choices[table] = choice
        self.switches = {}
        for table in per_app_page.SWITCHES:
            switch = Adw.SwitchRow(use_markup=False)
            switch.set_subtitle_lines(0)
            switch.connect("notify::active", self._switched, table)
            self.add_row(switch)
            self.switches[table] = switch
        self.language, self.forget = _with_button(_("Forget"), lambda: page.forget_language(key))
        self.language.set_title(_("Language by the switch key"))
        self.add_row(self.language)
        self.ident, self.remove_button = _with_button(
            _("Remove own settings"), lambda: page.remove(key)
        )
        self.remove_button.add_css_class("destructive-action")
        self.add_row(self.ident)

    def update_from(self, row):
        self._row = row
        self._filling = True
        self.set_title(row.name)
        self.set_subtitle(row.summary)
        self.mode.show_value(row.mode, row.modes, row.mode_hint)
        for choice in row.choices:
            box = self.choices[choice.table]
            box.show_value(choice.value, choice.options, choice.locked or choice.hint)
            box.set_sensitive(not choice.locked)
            box.set_visible(choice.shown)
        for held in row.switches:
            switch = self.switches[held.table]
            switch.set_title(held.title)
            switch.set_subtitle(held.locked or held.hint)
            switch.set_active(held.on)
            switch.set_sensitive(not held.locked)
            switch.set_visible(held.shown)
        self.language.set_subtitle(row.language)
        self.language.set_visible(bool(row.language))
        self.ident.set_title(_("The app calls itself {}").format(row.ident))
        self.remove_button.set_sensitive(row.removable)
        # Each starts with the button's own words, so voice control finds it by them.
        for button, label in (
            (self.remove_button, _("Remove own settings of {}")),
            (self.forget, _("Forget the language of {}")),
        ):
            button.update_property([Gtk.AccessibleProperty.LABEL], [label.format(row.name)])
        self._filling = False

    def _switched(self, switch, _pspec, table):
        held = next(s.on for s in self._row.switches if s.table == table)
        if not self._filling and switch.get_active() != held:
            self._page.change("set_switch", self.app_key, table, switch.get_active())


class PerAppPage(SettingsPage):
    """The apps with something of their own, then the keys that change an app from the keyboard.

    show_message(text, undo) shows a toast; undo() returns True, False or what it left.
    on_apps_change() runs after a change to an app, for the pages that depend on it. open_check()
    shows the Check my machine page.
    """

    def __init__(self, model, on_change, show_message, on_apps_change=None, open_check=None):
        self.show_message = show_message
        self.on_apps_change = on_apps_change or (lambda: None)
        self.open_check = open_check or (lambda: None)
        self.list = PerAppList(model.dbus)
        self.dialog = None
        # What "Add app…" lists while open, and its rows by app key.
        self._offer = None
        self.offered = {}
        self.app_rows = {}
        super().__init__(model, on_change, SettingsCategory.PER_APP, _("Per app"), ICON)
        self.refresh_status()

    def _add_header(self):
        self.group = Adw.PreferencesGroup(title=_("Apps with own settings"))
        self.add_button = Gtk.Button(label=_("Add app…"), valign=Gtk.Align.CENTER)
        self.add_button.search_title = per_app_page.search_text()
        self.add_button.connect("clicked", lambda _b: self.show_offer())
        self.group.set_header_suffix(self.add_button)
        self.apps_box = Gtk.ListBox(
            selection_mode=Gtk.SelectionMode.NONE, css_classes=["boxed-list"]
        )
        # App names and values are the user's own entries, not settings to find.
        self.apps_box.searchable = False
        self.empty = Adw.ActionRow(use_markup=False, css_classes=["dim-label"], activatable=False)
        self.empty.set_title_lines(0)
        self.apps_box.append(self.empty)
        self.group.add(self.apps_box)
        self.page.add(self.group)

    def refresh_status(self):
        """Reads again from fcitx5; rows still listed keep their controls and focus."""
        super().refresh_status()
        self.list.load()
        self._show()
        if self._offer is not None:
            # The user may have come back from opening the app to add.
            self._fill_offer()

    def _show(self):
        read = self.list.found is not None
        older = self.list.older
        self.group.set_description(
            per_app_page.older_text() if older else per_app_page.description()
        )
        self.add_button.set_sensitive(read and not older)
        rows = self.list.rows()
        text = per_app_page.empty_text(self.list.values) if read else ""
        self.empty.set_title(text or per_app_page.read_failed_text())
        self.empty.set_visible(not rows)
        self._drop({row.key for row in rows})
        for place, row in enumerate(rows):
            widget = self.app_rows.get(row.key)
            if widget is None:
                widget = self.app_rows[row.key] = AppRow(self, row.key)
                # The empty text is the first row, shown or not.
                self.apps_box.insert(widget, place + 1)
            widget.update_from(row)

    def _drop(self, listed):
        root = self.page.get_root()
        focus = root.get_focus() if root else None
        gone = [w for key, w in self.app_rows.items() if key not in listed]
        for widget in gone:
            at = widget.get_index()
            held = focus is not None and (focus is widget or focus.is_ancestor(widget))
            del self.app_rows[widget.app_key]
            self.apps_box.remove(widget)
            if held:
                self._focus_near(at, listed)

    def _focus_near(self, at, listed):
        # The app now in its place, else the one before, else the button that adds one.
        left = sorted(
            (w for key, w in self.app_rows.items() if key in listed), key=lambda w: w.get_index()
        )
        if left:
            _focus_row(next((w for w in left if w.get_index() >= at), left[-1]))
        else:
            self.add_button.grab_focus()

    def show_offer(self):
        """Lists the apps open now, to add one or go to its row."""
        self.dialog = dialog = Adw.Dialog(title=_("Choose an open app"), content_width=420)
        self._offer_group = Adw.PreferencesGroup()
        self._offer_rows = Gtk.ListBox(
            selection_mode=Gtk.SelectionMode.NONE, css_classes=["boxed-list"]
        )
        self._offer_group.add(self._offer_rows)
        self._offer_check = Gtk.Button(label=_("Check my machine"), halign=Gtk.Align.START)
        self._offer_check.connect("clicked", lambda _b: self._leave_for_check())
        self._offer_group.add(self._offer_check)
        page = Adw.PreferencesPage()
        page.add(self._offer_group)
        view = Adw.ToolbarView(content=page)
        view.add_top_bar(Adw.HeaderBar())
        dialog.set_child(view)
        self.offered = {}
        self._fill_offer()
        dialog.connect("closed", self._offer_closed)
        dialog.present(self.page.get_root())

    def _offer_closed(self, _dialog):
        self._offer = None

    def _fill_offer(self):
        """Shows what is open now; rows still listed stay, so focus stays on them."""
        self._offer = offer = self.list.offer()
        self._offer_group.set_description(offer.note)
        self._offer_rows.set_visible(bool(offer.apps))
        self._offer_check.set_visible(offer.open_check)
        listed_now = [key for key, _name, _listed in offer.apps]
        for key in [key for key in self.offered if key not in listed_now]:
            self._offer_rows.remove(self.offered.pop(key))
        for key, name, listed in offer.apps:
            row = self.offered.get(key)
            if row is None:
                row = self.offered[key] = Adw.ActionRow(use_markup=False, activatable=True)
                row.connect("activated", lambda _r, k=key: self.pick(k))
                self._offer_rows.append(row)
            row.set_title(name)
            row.set_subtitle(_("Already here, choose to change it") if listed else "")
        self._offer_rows.set_sort_func(lambda a, b: self._offer_place(a) - self._offer_place(b))

    def _offer_place(self, row):
        keys = [key for key, _name, _listed in self._offer.apps]
        return next(i for i, key in enumerate(keys) if self.offered.get(key) is row)

    def _leave_for_check(self):
        self.dialog.close()
        self.open_check()

    def open_app(self, app):
        """Opens the row of the app the tray menu was opened in and returns it for the focus.

        None for an app that cannot have a row, and while closing a dialog moves the focus there."""
        key = per_app_page.offered_key(app)
        if not key:
            return None
        if self._offer is not None:
            self.pick(key)
            return None
        self._open_row(key)
        return self.app_rows.get(key)

    def _open_row(self, key):
        self.list.add(key)
        self.refresh_status()
        row = self.app_rows.get(key)
        if row is not None:
            row.set_expanded(True)

    def pick(self, key):
        """Opens the app's row, adding it when it is new."""
        self._open_row(key)
        if self.dialog is None:
            return
        # Once closed, libadwaita gives focus back to the button that opened the dialog.
        self.dialog.connect("closed", lambda _d: GLib.idle_add(self._refocus, key))
        self.dialog.close()

    def _refocus(self, key):
        # The window may have closed, or the user moved to another page, while this waited.
        if self.page.get_mapped() and key in self.app_rows:
            _focus_row(self.app_rows[key])
        return GLib.SOURCE_REMOVE

    def change(self, action, *args):
        """Runs a change of self.list, then shows and tells what came of it."""
        message, _error, undo = getattr(self.list, action)(*args)
        self._show()
        self.on_apps_change()
        self.show_message(message, self._undo(undo) if undo else None)

    def set_mode(self, key, mode):
        self._unless_last(key, lambda: self.change("set_mode", key, mode))

    def remove(self, key):
        self._unless_last(key, lambda: self.change("remove", key), removing=True)

    def forget_language(self, key):
        self._unless_last(key, lambda: self._forget(key))

    def _unless_last(self, key, action, removing=False):
        """Runs an action that forgets the app's language, asking first for the last one."""
        if self.list.empties_languages(key, removing):
            self.dialog = self._confirm(key, action)
            # A mode picked shows only once it is saved.
            self._show()
        else:
            action()

    def _forget(self, key):
        self.change("forget_language", key)
        # The button goes with the language.
        row = self.app_rows.get(key)
        if row is not None and not row.language.get_visible() and self.page.get_mapped():
            _focus_row(row)

    def _confirm(self, key, action):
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
        dialog.connect("response", lambda _d, answer: action() if answer == "forget" else None)
        # The button that opened the dialog, where libadwaita puts focus back, may be gone.
        dialog.connect("closed", lambda _d: GLib.idle_add(self._refocus, key))
        dialog.present(self.page.get_root())
        return dialog

    def _undo(self, undo):
        def take_back():
            result = undo()
            self._show()
            self.on_apps_change()
            return result

        return take_back
