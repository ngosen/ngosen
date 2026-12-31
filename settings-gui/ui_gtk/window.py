# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The GTK window: pages in a sidebar, as in GNOME Settings."""

from datetime import datetime

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")

from core.brand import APP_ID, BIAN_ICON  # noqa: E402
from core.catalog import SUBPAGES, SettingsCategory, locked_by  # noqa: E402
from core.cli import parse_args  # noqa: E402
from core.dbus_handler import NgoSenDBusHandler  # noqa: E402
from core.dictionary import Dictionary  # noqa: E402
from core.keymap import Keymap  # noqa: E402
from core.macros import MacroTable  # noqa: E402
from core.settings_model import SettingsModel  # noqa: E402
from core.whats_new_content import random_tip  # noqa: E402
from gi.repository import Adw, Gio, GLib, Gtk, Pango  # noqa: E402
from i18n import _  # noqa: E402

from core import (  # noqa: E402
    backup,
    check_reminder,
    defaults,
    macro_templates,
    page_status,
    settings_snapshot,
)
from ui_gtk import brand, pages, per_app, search  # noqa: E402
from ui_gtk.advanced import AdvancedPage  # noqa: E402
from ui_gtk.check_page import CheckPage  # noqa: E402
from ui_gtk.convert import ConvertPage  # noqa: E402
from ui_gtk.dictionary import DictionaryPage  # noqa: E402
from ui_gtk.entries import without_auto_capitals  # noqa: E402
from ui_gtk.focus import focus_when_laid_out  # noqa: E402
from ui_gtk.keymap import KeymapPage  # noqa: E402
from ui_gtk.learned_page import LearnedPage  # noqa: E402
from ui_gtk.lists import PageList  # noqa: E402
from ui_gtk.macro_templates import MacroTemplatesPage  # noqa: E402
from ui_gtk.macros import MacroPage  # noqa: E402
from ui_gtk.per_app import PerAppPage  # noqa: E402
from ui_gtk.whats_new import WhatsNewPage  # noqa: E402

try:
    from version import __version__
except ImportError:
    __version__ = "dev version"


# The widest a toast's title gets before it wraps.
WRAPPED_TOAST_CHARS = 60
MIN_TOAST_CHARS = 16
# Room the toast's margins, Undo and close buttons take, in pixels.
TOAST_BUTTONS_WIDTH = 240
CHECK_DELAY_MS = 200


def _focus_when_opened(row):
    """Focuses a row, first opening the closed group holding it."""
    group = row.get_ancestor(Adw.ExpanderRow)
    revealer = row.get_ancestor(Gtk.Revealer)
    if group is None or revealer is None or group.get_expanded():
        focus_when_laid_out(row)
        return
    group.set_expanded(True)
    if revealer.get_child_revealed():
        focus_when_laid_out(row)
        return

    # Scrolling to the row while the group slides open would stop short of it.
    def revealed(revealer, _param):
        if revealer.get_child_revealed():
            revealer.disconnect(handler)
            focus_when_laid_out(row)

    handler = revealer.connect("notify::child-revealed", revealed)


class Window(Adw.ApplicationWindow):
    def __init__(self, app, dbus=None):
        super().__init__(
            application=app, title=_("Ngó Sen Settings"), default_width=900, default_height=680
        )
        self.dbus = dbus or NgoSenDBusHandler()
        self.toast = None
        self.toasts = Adw.ToastOverlay()
        self.stack = Gtk.Stack(transition_type=Gtk.StackTransitionType.CROSSFADE)
        self.toasts.set_child(self.stack)
        self.pages = []
        self.templates = None
        # Holds what is typed and not saved while fcitx5 cannot be read.
        self.waiting_templates = None
        self.subpage_titles = {}
        self.search_pages = []
        self.page_titles = {}
        self._undo_to = None

        for name, title, icon, widget, searchable in self._data_pages():
            self._add_page(name, title, icon, widget, searchable)
        # The tray menu can change what a status line says while another window has the focus.
        self.connect("notify::is-active", lambda w, _p: w.is_active() and w._refresh_statuses())
        self.whats_new = WhatsNewPage(self.open_setting, self.show_page)
        self._add_page(
            "whats-new",
            _("What's new & tips"),
            "dialog-information-symbolic",
            self.whats_new.page,
            searchable=False,
        )
        self.badge = Gtk.Label(css_classes=["check-badge"], visible=False, valign=Gtk.Align.CENTER)
        self.check = CheckPage(self.dbus, __version__, self.show_check_message, self._show_count)
        self._add_page(
            "check",
            _("Check my machine"),
            "emblem-system-symbolic",
            self.check.page,
            searchable=False,
        )
        self._add_page("about", _("About"), "help-about-symbolic", pages.about_page(__version__))

        self.split = Adw.NavigationSplitView(min_sidebar_width=220)
        self.split.set_sidebar(Adw.NavigationPage(title="Ngó Sen", child=self._sidebar()))
        content = Adw.ToolbarView(content=self.toasts)
        content.add_top_bar(self._header())
        self.content = Adw.NavigationPage(title=self.pages[0][1], child=content)
        self.split.set_content(self.content)
        self.set_content(self.split)
        self.connect("close-request", self._on_close)

        # Libadwaita 1.6 sets this itself; 1.5 warns about breakpoints on a window without one.
        self.set_size_request(360, 200)
        # Three Vietnamese tab labels do not fit side by side just above 600sp, where the sidebar
        # comes back and takes part of the width.
        self.add_breakpoint(Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 660sp")))
        # Added last, so it is the one used where both match.
        narrow = Adw.Breakpoint.new(Adw.BreakpointCondition.parse("max-width: 600sp"))
        narrow.add_setter(self.split, "collapsed", True)
        self.add_breakpoint(narrow)
        self.connect("notify::current-breakpoint", lambda *_args: self._fit_tabs())

    def _data_pages(self):
        """Builds the pages that show saved settings, as (name, title, icon, widget, searchable)."""
        self.model = SettingsModel(self.dbus)
        self.typing = self.bian = self.quick = self.advanced = self.convert = None
        self.macros = self.dictionary = self.keymap = self.per_app = self.learned = None
        old_templates, self.templates = self.templates or self.waiting_templates, None
        if old_templates:
            # Taking the old page out moves its focus, and it must not save over what was put back.
            old_templates.replaced = True
        self.waiting_templates = old_templates
        self.tabs = {}
        self.tab_parents = {}
        self.switchers = {}
        if self.model.load():
            others = [n for n in (self.dbus.input_method_names() or []) if n != "ngosen"]
            self.typing = pages.TypingPage(
                self.model,
                self.save,
                tip=random_tip(),
                on_tip=self.show_tips,
                open_check=lambda: self.show_page("check"),
                open_learned=lambda: self.show_page("learned"),
                open_bian=lambda: self.show_page("bian"),
                other_methods=bool(others),
            )
            self.bian = pages.SettingsPage(
                self.model, self.save, SettingsCategory.BIAN, _("BiAn typing"), BIAN_ICON
            )
            self.learned = LearnedPage(self.dbus, self.show_check_message)
            table = MacroTable(self.dbus)
            table.load()
            self.quick = pages.QuickPage(
                self.model,
                self.save,
                lambda page: MacroPage(
                    table,
                    self.save_with_undo,
                    self.show_check_message,
                    page=page,
                    open_templates=self._open_templates,
                ),
            )
            self.macros = self.quick.macros
            self.templates = MacroTemplatesPage(
                self.macros, lambda text, undo: self.show_check_message(text, undo, brief=True)
            )
            self.waiting_templates = None
            self.macros.on_added = self.templates.refresh_status
            self.macros.on_details = self._show_file_details
            if old_templates:
                self.templates.take_over(old_templates)
            self.advanced = AdvancedPage(self.model, self.save, open_page=self.show_page)
            self.convert = ConvertPage(self.model, self.save, self.dbus)
            self.dictionary = DictionaryPage(Dictionary(self.dbus), self.save_with_undo)
            keys = Keymap(self.dbus)
            keys.load()
            self.keymap = KeymapPage(keys, self.save_with_undo)
            self.per_app = PerAppPage(
                self.model,
                self.save,
                self.show_check_message,
                self._refresh_statuses,
                open_check=lambda: self.show_page("check"),
            )
        return [
            ("typing", _("Typing"), "input-keyboard-symbolic", _widget(self.typing), True),
            ("bian", _("BiAn typing"), BIAN_ICON, _widget(self.bian), True),
            (
                "quick",
                _("Quick typing"),
                "media-seek-forward-symbolic",
                _widget(self.quick),
                True,
            ),
            (
                "advanced",
                _("Advanced"),
                "preferences-other-symbolic",
                _widget(self.advanced),
                True,
            ),
            ("per-app", _("Per app"), per_app.ICON, _widget(self.per_app), True),
            ("convert", _("Convert"), "ngosen-charset", _widget(self.convert), True),
            (
                "lists",
                _("Dictionary & keymap"),
                "accessories-text-editor-symbolic",
                self._tabs("lists", dictionary=self.dictionary, keymap=self.keymap),
                False,
            ),
            ("learned", _("Learned words"), None, _widget(self.learned), True),
            ("templates", _("Your macros"), None, _widget(self.templates), False),
        ]

    def _open_templates(self):
        self.templates.show_list()
        self.show_page("templates")
        return self.templates

    def _show_file_details(self):
        if self.stack.get_visible_child_name() == "templates":
            self.show_page("quick")
            _focus_when_opened(self.macros.details_row)

    def _go_back(self):
        if self.stack.get_visible_child_name() == "templates" and self.templates:
            if self.templates.back():
                return
            self.show_page(self.back.page_name)
            self.macros.templates_row.grab_focus()
            return
        self.show_page(self.back.page_name)

    def _on_close(self, _window):
        """Asks before closing over a template that could not be saved."""
        templates = self.templates or self.waiting_templates
        unsaved = templates.unsaved_keys() if templates else []
        if not unsaved:
            return False
        dialog = Adw.AlertDialog(
            heading=_("Templates not saved"), body=macro_templates.unsaved_text(unsaved)
        )
        dialog.add_response("cancel", _("&Cancel").replace("&", "_"))
        dialog.add_response("close", _("Close &without saving").replace("&", "_"))
        dialog.set_response_appearance("close", Adw.ResponseAppearance.DESTRUCTIVE)
        dialog.set_default_response("cancel")
        dialog.set_close_response("cancel")
        dialog.connect(
            "response",
            lambda _d, response: (
                self.destroy() if response == "close" else self.show_page("templates")
            ),
        )
        dialog.present(self)
        return True

    def reload(self):
        """Builds the settings pages again from what fcitx5 holds, keeping the page and tab shown."""
        shown = self.stack.get_visible_child_name()
        tabs = [name for name, stack in self.tabs.items() if stack.get_visible_child_name() == name]
        static = [entry for entry in self.search_pages if entry[0] in ("whats-new", "about")]
        self.search_pages = []
        for name, title, _icon, widget, searchable in self._data_pages():
            self.stack.remove(self.stack.get_child_by_name(name))
            self.stack.add_named(widget, name)
            if searchable:
                self.search_pages.append((name, widget))
                self.page_titles[name] = title
        self.search_pages += static
        for name in tabs:
            if name in self.tabs:
                self.tabs[name].set_visible_child_name(name)
        self.stack.set_visible_child_name(shown)
        self._show_bian_entry()

    def undo(self):
        """Puts back the settings from before the last save."""
        if self._undo_to is None:
            return
        if not settings_snapshot.restore(self.dbus, self._undo_to):
            self._show(
                Adw.Toast(title=_("Could not undo. Check that fcitx5 is running."), timeout=0)
            )
            return
        self._undo_to = None
        self.reload()
        self._show(Adw.Toast(title=_("Change undone.")))

    def _refresh_statuses(self):
        self._show_bian_entry()
        for page in (
            self.typing,
            self.bian,
            self.quick,
            self.advanced,
            self.macros,
            self.dictionary,
            self.keymap,
            self.per_app,
            self.learned,
            self.templates,
        ):
            if page:
                page.refresh_status()

    def _parent_of(self, name):
        """The page a page is opened from, for one out of the sidebar."""
        tabs = [tab for tab, parent in self.tab_parents.items() if parent == name]
        return next((SUBPAGES[n] for n in [name, *tabs] if n in SUBPAGES), None)

    def _tabs(self, parent, **pages):
        """Pages that share a sidebar entry, as tabs like the Qt window's."""
        if None in pages.values():
            # Still where the tabs would be, so the window places it as it would them.
            self.tab_parents.update(dict.fromkeys(pages, parent))
            return _widget(None)
        stack = Adw.ViewStack()
        for name, page in pages.items():
            stack.add_titled_with_icon(
                page.page, name, page.page.get_title(), page.page.get_icon_name()
            )
            self.tabs[name] = stack
            self.tab_parents[name] = parent
            self.search_pages.append((name, page.page))
            self.page_titles[name] = page.page.get_title()
        switcher = Adw.ViewSwitcher(stack=stack, policy=self._tab_policy())
        self.switchers[parent] = switcher
        switcher.set_halign(Gtk.Align.CENTER)
        switcher.set_margin_top(6)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        box.append(switcher)
        stack.set_vexpand(True)
        box.append(stack)
        return box

    def _tab_policy(self):
        if self.get_current_breakpoint() is None:
            return Adw.ViewSwitcherPolicy.WIDE
        return Adw.ViewSwitcherPolicy.NARROW

    def _fit_tabs(self):
        for switcher in self.switchers.values():
            switcher.set_policy(self._tab_policy())

    def _add_page(self, name, title, icon, widget, searchable=True):
        self.stack.add_named(widget, name)
        if self._parent_of(name):
            self.subpage_titles[name] = title
        else:
            self.pages.append((name, title, icon))
        if searchable:
            self.search_pages.append((name, widget))
            self.page_titles[name] = title

    def _header(self):
        menu = Gio.Menu()
        for label, name, run in (
            (_("Back U&p…"), "backup", self.choose_backup_file),
            (_("Res&tore…"), "restore-backup", self.choose_restore_file),
            (_("Restore defaults…"), "restore-defaults", self.confirm_defaults),
        ):
            menu.append(label.replace("&", "_"), f"win.{name}")
            action = Gio.SimpleAction.new(name, None)
            action.connect("activate", lambda *_args, run=run: run())
            self.add_action(action)
        header = self.header = Adw.HeaderBar()
        # Shown on a page opened from a row of another, to go back to that one.
        self.back = Gtk.Button(
            icon_name="go-previous-symbolic", tooltip_text=_("Back"), visible=False
        )
        self.back.connect("clicked", lambda _b: self._go_back())
        header.pack_start(self.back)
        header.pack_end(
            Gtk.MenuButton(icon_name="open-menu-symbolic", menu_model=menu, tooltip_text=_("Menu"))
        )
        return header

    def confirm_defaults(self):
        dialog = Adw.AlertDialog(
            heading=_("Restore all settings to defaults?"),
            body=defaults.warning(self.model),
        )
        dialog.add_response("cancel", _("&Cancel").replace("&", "_"))
        dialog.add_response("reset", _("&Defaults").replace("&", "_"))
        dialog.set_response_appearance("reset", Adw.ResponseAppearance.DESTRUCTIVE)
        dialog.set_default_response("cancel")
        dialog.set_close_response("cancel")
        dialog.connect(
            "response", lambda _d, response: response == "reset" and self.restore_defaults()
        )
        dialog.present(self)
        return dialog

    def restore_defaults(self):
        self._replace_all(
            lambda: defaults.restore(self.dbus),
            _("Defaults restored."),
            _("Could not restore every default. Check that fcitx5 is running."),
        )

    def _replace_all(self, write, done, failed, note=None, with_kept=False):
        """Runs a write that changes every page, with Undo back to what fcitx5 held just before.
        note() gives a line to add once the write is done. with_kept says that the write replaces
        the chat abbreviations turned off."""
        # Taken now, since fcitx5 remembers app modes while the window is open.
        before = settings_snapshot.take(self.dbus, with_kept=with_kept)
        if before is None:
            self._show(Adw.Toast(title=failed, timeout=0))
            return
        ok = write()
        # Learned words go in only once the settings did, as Undo cannot take them out.
        extra = note() if note and ok else ""
        # Even a partial write changed fcitx5, so the pages show what it holds and undo stays.
        self.reload()
        self._undo_to = settings_snapshot.without_untouched_apps(self.dbus, before)
        # Undo is the only way back from replacing whole lists, so it stays until closed.
        line = " ".join(filter(None, [done if ok else failed, extra]))
        toast = Adw.Toast(title=line, timeout=0)
        self._show(self._with_undo(toast))

    def choose_backup_file(self):
        """Asks first whether to take what Đoán dấu learned. Unticked at first: a backup is often
        handed to others, and learned words can show what was typed."""
        dialog = Adw.AlertDialog(
            heading=_("Export Backup"),
            body=_(
                "What Đoán dấu learned can show sentences you typed. Leave it out of a file you"
                " give to others."
            ),
        )
        tick = Gtk.CheckButton(label=_("Include what Đoán dấu learned"))
        dialog.set_extra_child(tick)
        dialog.add_response("cancel", _("&Cancel").replace("&", "_"))
        dialog.add_response("export", _("Export…"))
        dialog.set_default_response("export")
        dialog.set_close_response("cancel")
        dialog.connect(
            "response",
            lambda _d, response: (
                response == "export" and self._choose_backup_path(tick.get_active())
            ),
        )
        dialog.present(self)
        return dialog

    def _choose_backup_path(self, with_learned):
        dialog = self._file_dialog(_("Export Backup"))
        dialog.set_initial_name(f"ngosen-backup-{datetime.now():%Y%m%d-%H%M%S}.json")
        dialog.save(
            self,
            None,
            self._on_file,
            dialog.save_finish,
            lambda path: self.export_backup(path, with_learned),
        )

    def choose_restore_file(self):
        dialog = self._file_dialog(_("Select Backup File"))
        dialog.open(self, None, self._on_file, dialog.open_finish, self.restore_backup)

    def _file_dialog(self, title):
        json_files = Gtk.FileFilter(name=_("Ngó Sen backup"))
        json_files.add_suffix("json")
        filters = Gio.ListStore.new(Gtk.FileFilter)
        filters.append(json_files)
        return Gtk.FileDialog(title=title, modal=True, filters=filters, default_filter=json_files)

    def _on_file(self, _dialog, result, finish, use):
        try:
            file = finish(result)
        except GLib.Error:
            return  # Cancelled.
        if file is not None and file.get_path():
            use(file.get_path())

    def export_backup(self, path, with_learned=False):
        try:
            backup.export(self.dbus, path, with_learned)
        except (OSError, ValueError) as e:
            self._show(Adw.Toast(title=_("Failed to export backup:\n").strip() + " " + str(e)))
            return
        self._show(Adw.Toast(title=_("Backed up to {}.").format(path)))

    def restore_backup(self, path):
        try:
            data = backup.load(path)
        except (OSError, ValueError) as e:
            self._show(Adw.Toast(title=_("Failed to open backup file:\n").strip() + " " + str(e)))
            return
        refusal = backup.refusal(self.dbus, data)
        if refusal:
            self._show(Adw.Toast(title=refusal))
            return
        self._replace_all(
            lambda: backup.apply(self.dbus, data),
            backup.restored_line(path, data),
            _("Could not restore. Check that fcitx5 is running."),
            lambda: backup.learned_note(self.dbus, data),
            with_kept="kept_shorthand" in data,
        )

    def _sidebar(self):
        header = Adw.HeaderBar(show_title=False)
        self.sidebar_header = header
        _follow_layout_without_icon(header)
        mark = Gtk.Box(spacing=8)
        mark.append(Gtk.Image(icon_name=brand.LOGO, pixel_size=28))
        mark.append(Gtk.Label(label="Ngó Sen", css_classes=["wordmark"]))
        header.pack_start(mark)
        self.sidebar = PageList()
        self.check_timer = 0
        for name, title, icon in self.pages:
            row = Gtk.Box(spacing=12)
            row.append(Gtk.Image(icon_name=icon))
            row.append(Gtk.Label(label=title, xalign=0, hexpand=True))
            if name == "check":
                row.append(self.badge)
            self.sidebar.append(row)
        self._show_bian_entry()
        self.sidebar.select_row(self.sidebar.get_row_at_index(0))
        self.sidebar.connect("row-selected", self._on_selected)
        self.sidebar.connect("row-activated", self._on_row)
        self.results = Gtk.ListBox(css_classes=["navigation-sidebar"])
        self.results.connect("row-activated", lambda _l, row: self.open_result(row))
        self.side_stack = Gtk.Stack()
        self.side_stack.add_named(Gtk.ScrolledWindow(child=self.sidebar), "pages")
        self.side_stack.add_named(Gtk.ScrolledWindow(child=self.results), "results")
        self.search_entry = Gtk.SearchEntry(
            placeholder_text=_("Search settings"), margin_start=8, margin_end=8, margin_bottom=6
        )
        without_auto_capitals(self.search_entry)
        self.search_entry.connect("search-changed", self._on_search)
        self.search_entry.connect("activate", self._open_first_result)
        find = Gtk.ShortcutController(scope=Gtk.ShortcutScope.MANAGED)
        find.add_shortcut(
            Gtk.Shortcut(
                trigger=Gtk.ShortcutTrigger.parse_string("<Control>f"),
                action=Gtk.CallbackAction.new(lambda *_a: self.focus_search()),
            )
        )
        self.add_controller(find)
        view = Adw.ToolbarView(content=self.side_stack)
        view.add_top_bar(header)
        view.add_top_bar(self.search_entry)
        return view

    def _on_search(self, entry):
        self.results.remove_all()
        text = entry.get_text()
        self.side_stack.set_visible_child_name("results" if text.strip() else "pages")
        if not text.strip():
            return
        for title, row, name, key in search.find(self.search_pages, text):
            result = Gtk.ListBoxRow()
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, margin_top=4, margin_bottom=4)
            box.append(Gtk.Label(label=title, xalign=0, wrap=True))
            page = Gtk.Label(label=self.page_titles[name], xalign=0, css_classes=["dim-label"])
            box.append(page)
            result.set_child(box)
            result.found = (row, name, key)
            self.results.append(result)
        if self.results.get_row_at_index(0) is None:
            empty = Gtk.ListBoxRow(activatable=False, selectable=False)
            empty.set_child(Gtk.Label(label=_("No settings found"), css_classes=["dim-label"]))
            self.results.append(empty)

    def focus_search(self):
        # A narrow window shows the page alone, so the search field has to be brought back.
        self.split.set_show_content(False)
        self.search_entry.grab_focus()
        return True

    def _open_first_result(self, entry):
        # Results follow typing after a short delay; Enter must not open the previous query's.
        self._on_search(entry)
        first = self.results.get_row_at_index(0)
        if first is not None and hasattr(first, "found"):
            self.open_result(first)

    def open_result(self, result):
        """Shows the page and tab holding a found row and puts the focus on it."""
        if not hasattr(result, "found"):
            return
        row, name, key = result.found
        self.search_entry.set_text("")
        self.side_stack.set_visible_child_name("pages")
        if key is None or not self.open_setting(key):
            self.show_page(name)
            _focus_when_opened(row)

    def _on_selected(self, _listbox, row):
        if row is None:
            return
        name, title, _icon = self.pages[row.get_index()]
        shown = self.stack.get_visible_child_name()
        # Tab back into the sidebar selects the row again, also while a page opened from it shows.
        if name not in (shown, self._parent_of(shown)):
            self._switch_to(name, title)
            if name == "check":
                # The check can take a while, too long for a key that only passes this page.
                self.check_timer = GLib.timeout_add(CHECK_DELAY_MS, self._check_if_shown)

    def _check_if_shown(self):
        self.check_timer = 0
        if self.stack.get_visible_child_name() == "check":
            self.check.run()
        return GLib.SOURCE_REMOVE

    def _on_row(self, _listbox, row):
        name, title, _icon = self.pages[row.get_index()]
        self._show_content(name, title)

    def _show_content(self, name, title, parent=None):
        self._switch_to(name, title, parent)
        if name == "check":
            self.check.run()
        self.split.set_show_content(True)

    def _switch_to(self, name, title, parent=None):
        """Changes the page; a narrow window goes on showing the sidebar."""
        if self.check_timer:
            GLib.source_remove(self.check_timer)
            self.check_timer = 0
        self.stack.set_visible_child_name(name)
        self.content.set_title(title)
        self.back.set_visible(parent is not None)
        # In a narrow window the header has a button of its own, back to the sidebar.
        self.header.set_show_back_button(parent is None)
        self.back.page_name = parent
        self._refresh_statuses()

    def _show_bian_entry(self):
        """The BiAn page is in the sidebar while anything types BiAn; returns whether it is."""
        index = [name for name, *_rest in self.pages].index("bian")
        entry = self.sidebar.get_row_at_index(index)
        model = page_status.read(self.dbus)
        # A window opened without fcitx5 has no BiAn page to show; one it stops under keeps it.
        used = page_status.types_bian(model) if model or not self.bian else entry.get_visible()
        entry.set_visible(used)
        if not used and self.stack.get_visible_child_name() == "bian":
            self.show_page("typing")
        return used

    def show_page(self, name):
        """Shows the named page or tab; a page this window does not have yet is ignored."""
        if name == "bian" and not self._show_bian_entry():
            self.open_setting("InputMethod")
            return
        # The macros share the Quick typing page.
        name = "quick" if name == "macros" else name
        if name in self.tabs:
            self.tabs[name].set_visible_child_name(name)
        # Without fcitx5 the tabs are missing, but not the page that holds them.
        name = self.tab_parents.get(name, name)
        parent = self._parent_of(name)
        if parent:
            # The sidebar keeps the page it came from.
            self.show_page(parent)
            self._show_content(name, self.subpage_titles[name], parent)
            return
        for index, (page, title, _icon) in enumerate(self.pages):
            if page == name:
                self._show_content(name, title)
                self.sidebar.select_row(self.sidebar.get_row_at_index(index))

    def open_setting(self, key):
        """Shows and focuses the row of a setting; False for a key no page shows."""
        for name, page in (
            ("typing", self.typing),
            ("bian", self.bian),
            ("quick", self.quick),
            ("advanced", self.advanced),
            ("per-app", self.per_app),
            ("convert", self.convert),
            ("quick", self.macros),
        ):
            control = page.control_for(key) if page else None
            if control is not None:
                if name == "bian" and not self._show_bian_entry():
                    return self.open_setting("InputMethod")
                self.show_page(name)
                # A locked row takes no focus, so the user lands on what unlocks it.
                row = page.control_for(locked_by(key, page.value_of) or key)
                _focus_when_opened(row)
                return True
        return False

    def _show_count(self, count):
        self.badge.set_text(str(count))
        self.badge.set_visible(count > 0)
        self.badge.update_property(
            [Gtk.AccessibleProperty.LABEL], [_("Steps left to fix: {}").format(count)]
        )

    def start_on(self, page, opened=True, after_install=False, app=""):
        """Opens on `page`, or on Check my machine when due; a launch into this window does not count."""
        if page:
            self.show_page(page)
            row = self.per_app.open_app(app) if app and self.per_app else None
            if row is not None:
                _focus_when_opened(row)
        elif opened:
            self.open_check_if_due(always=after_install)
        elif after_install:
            self.show_page("check")

    def open_check_if_due(self, path=None, always=False):
        """Lands on Check my machine the first time, and while a step that stops typing is undone."""
        due = check_reminder.should_open(self.check.found, path or check_reminder.state_file())
        if due or always:
            self.show_page("check")

    def show_check_message(self, text, undo, brief=False):
        """A toast from a page, with Undo when what it did can be taken back.

        One with Undo stays until closed unless it is `brief`."""
        toast = Adw.Toast(title=text, timeout=0 if undo is not None and not brief else 5)
        # App names may hold & or <.
        toast.set_use_markup(False)
        if undo is not None:
            _undo_button(toast, lambda: self._undo_fix(undo))
        self._show(toast)

    def _undo_fix(self, undo):
        result = undo()
        if self.templates:
            self.templates.refresh_status()
        # A text says what the undo could not put back.
        if isinstance(result, str):
            self._show(Adw.Toast(title=result, use_markup=False))
        elif not result:
            self.show_check_message(_("Could not undo. Check that fcitx5 is running."), undo)

    def show_tips(self):
        self.show_page("whats-new")
        self.whats_new.show_tips()

    def save(self, key, value):
        self.model.set(key, value)
        before = settings_snapshot.take(self.dbus)
        ok = self.model.save()
        self._refresh_statuses()
        self._report(ok, self.model.label(key) or key, before)

    def save_with_undo(self, write, label, with_kept=False):
        """Runs a page's write, with Undo back to what fcitx5 held just before it.

        with_kept says that the write also changes which built-in abbreviations expand.
        """
        # Taken now, since fcitx5 remembers app modes while the window is open.
        before = settings_snapshot.take(self.dbus, with_kept=with_kept)
        ok = write()
        self._refresh_statuses()
        self._report(ok, label, before)
        return ok

    def _report(self, ok, label, before):
        if ok:
            self._undo_to = settings_snapshot.without_untouched_apps(self.dbus, before)
            self._show(self._with_undo(Adw.Toast(title=_("Saved “{}”.").format(label))))
        else:
            self._show(
                Adw.Toast(title=_("Could not save. Check that fcitx5 is running."), timeout=0)
            )

    def _with_undo(self, toast):
        if self._undo_to is not None:
            _undo_button(toast, self.undo)
        return toast

    def _show(self, toast):
        if self.toast is not None:
            self.toast.dismiss()
        self.toast = toast
        toast.set_use_markup(False)
        text = toast.get_title()
        # The overlay covers the page, not the sidebar; before it is shown, the window is all we know.
        width = self.toasts.get_width() or self.get_width() or self.get_default_size()[0]
        room = width - TOAST_BUTTONS_WIDTH if width > 0 else 0
        # The overlay sizes a toast for the width its label asks for, before narrowing it to the
        # page, so a title wider than fits beside the Undo and close buttons wraps instead.
        layout = self.toasts.create_pango_layout(text)
        bold = Pango.AttrList()
        bold.insert(Pango.attr_weight_new(Pango.Weight.BOLD))
        layout.set_attributes(bold)
        wide = layout.get_pixel_size()[0]
        if (room > 0 and wide > room) or (room <= 0 and len(text) > WRAPPED_TOAST_CHARS):
            fits = room // _bold_char_width(self.toasts) if room > 0 else WRAPPED_TOAST_CHARS
            toast.set_custom_title(
                _wrapping_title(text, max(MIN_TOAST_CHARS, min(WRAPPED_TOAST_CHARS, fits)))
            )
            # The overlay reads out only the title, which a custom title replaces.
            if hasattr(self.toasts, "announce"):
                self.toasts.announce(text, Gtk.AccessibleAnnouncementPriority.MEDIUM)
        self.toasts.add_toast(toast)


def _bold_char_width(widget):
    """The width GTK gives each of a bold label's max-width-chars, in pixels."""
    context = widget.get_pango_context()
    font = context.get_font_description()
    font.set_weight(Pango.Weight.BOLD)
    width = context.get_metrics(font, None).get_approximate_char_width()
    return max(1, -(-width // Pango.SCALE))


def _wrapping_title(text, chars):
    title = Gtk.Label(
        label=text,
        wrap=True,
        wrap_mode=Pango.WrapMode.WORD_CHAR,
        max_width_chars=chars,
        xalign=0,
    )
    title.add_css_class("heading")
    return title


def without_icon(layout):
    """The title bar layout with the app icon left out; the sidebar shows the logo already."""
    sides = layout.split(":")
    return ":".join(",".join(i for i in side.split(",") if i and i != "icon") for side in sides)


def _follow_layout_without_icon(header):
    settings = Gtk.Settings.get_default()

    def apply(*_args):
        header.set_decoration_layout(without_icon(settings.props.gtk_decoration_layout or ""))

    apply()
    settings.connect("notify::gtk-decoration-layout", apply)


def _undo_button(toast, undo):
    toast.set_button_label(_("&Undo").replace("&", "_"))
    toast.connect("button-clicked", lambda _t: undo())


def _widget(page):
    """The page's widget, or a notice when fcitx5 could not be reached to build it."""
    if page is not None:
        return page.page
    return Adw.StatusPage(
        icon_name="dialog-error-symbolic",
        title=_("fcitx5 is not running"),
        description=_("Cannot reach fcitx5, so changes will not be saved."),
    )


class App(Adw.Application):
    def __init__(self, dbus=None):
        super().__init__(application_id=APP_ID, flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)
        # fcitx5's GTK module reports this name, which would be the script's.
        GLib.set_prgname(APP_ID)
        self.dbus = dbus

    def do_startup(self):
        Adw.Application.do_startup(self)
        brand.install()

    def do_command_line(self, command_line):
        # A second launch, such as the What's new notification, lands here in the running window.
        args = parse_args(command_line.get_arguments()[1:])
        window = self.get_active_window()
        opened = window is None
        if opened:
            window = Window(self, self.dbus)
        window.start_on(args.page, opened, args.after_install, args.app)
        window.present()
        return 0


def run(argv):
    return App().run(argv)
