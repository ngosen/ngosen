# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
import shutil
import tempfile
import time
import unittest
from unittest import mock
from urllib.parse import unquote

# isort: off
import window_display
from chat_sample import ChatEngine
from core.key_savings import SHORT_TYPING_KEYS
from fake_fcitx import DEFAULTS, FakeDBusHandler, OlderFcitx, lock_groups, unlocker
import ui_gtk

# isort: on

CAN_RUN = window_display.can_run(ui_gtk.available())
# The smallest width libadwaita's adaptive windows are meant to fit.
NARROWEST_WINDOW = 360

if CAN_RUN:
    from core.brand import MESSENGER_URL
    from core.catalog import (
        EXAMPLES,
        HINTS,
        MODE_BUTTON_ORDER,
        MODE_HINTS,
        MORE,
        SETTINGS_MAP,
        TYPING_EXAMPLES,
        SettingsCategory,
    )
    from gi.repository import Adw, Gdk, Gio, GLib, Gtk
    from ui_gtk import brand, check_page, pages, search, window
    from ui_gtk.hotkey_button import HotkeyButton
    from ui_gtk.macros import LIST_HEIGHT

    from core import (
        dictionary,
        global_shortcut,
        keymap,
        login_waits,
        macros,
        page_status,
        session_setup,
        steam_launcher,
        system_check,
        typing_log,
        update_repo,
        whats_new_content,
    )


def settle(seconds=0.5):
    """Runs the main loop for a while, so animations and layout finish."""
    end = time.monotonic() + seconds
    context = GLib.MainContext.default()
    while time.monotonic() < end:
        context.iteration(False)
        time.sleep(0.005)


def settle_until(until=lambda: True, seconds=5):
    """Runs the main loop until it is idle and until() holds."""
    context = GLib.MainContext.default()
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        while context.pending():
            context.iteration(False)
        if until():
            return True
        context.iteration(False)
        time.sleep(0.005)
    return False


def isolate(test):
    """Keeps the dictionary files of the machine running the tests out of reach."""
    tmp = tempfile.TemporaryDirectory()
    test.addCleanup(tmp.cleanup)
    for patcher in (
        mock.patch.dict(os.environ, {"XDG_DATA_HOME": tmp.name}),
        mock.patch.object(dictionary, "BUNDLED_PATHS", [os.path.join(tmp.name, "bundled.dict")]),
    ):
        patcher.start()
        test.addCleanup(patcher.stop)
    with open(dictionary.BUNDLED_PATHS[0], "w", encoding="utf-8") as f:
        f.write("hello\nworld\n")
    return os.path.join(tmp.name, "fcitx5/ngosen/vietnamese.cm.dict")


class NoFcitx(FakeDBusHandler):
    def get_config(self):
        return {}


class Restarting(FakeDBusHandler):
    """fcitx5 gone for a moment: nothing is written and every read comes back empty."""

    down = False

    def get_config(self):
        return {} if self.down else super().get_config()

    def set_config(self, values):
        return not self.down and super().set_config(values)

    def get_sub_config_list(self, path, root_key):
        return [] if self.down else super().get_sub_config_list(path, root_key)

    def read_sub_config_list(self, path, root_key):
        from core.ngosen_call import CallError

        if self.down:
            raise CallError(None)
        return super().read_sub_config_list(path, root_key)

    def set_sub_config_list(self, path, root_key, data_list):
        return not self.down and super().set_sub_config_list(path, root_key, data_list)


def focused_in(w, row):
    """Whether the focus is on a row or inside it, as on the header of an expander row."""
    focus = w.get_focus()
    return focus is row or (focus is not None and focus.is_ancestor(row))


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkWindowTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler()
        self.window = window.Window(None, self.dbus)

    def test_a_switch_saves_at_once(self):
        row = self.window.advanced.rows["AutoNonVnRestore"]
        row.set_active(not row.get_active())
        self.assertEqual(self.dbus.values["AutoNonVnRestore"], str(row.get_active()))
        self.assertIsNotNone(self.window.toast)

    def test_a_long_toast_goes_on_more_lines_than_one(self):
        line = "Restored from a-backup-with-a-long-name.json, a backup from Windows. " * 2
        self.window.show_check_message(line, None)
        title = self.window.toast.get_custom_title()
        self.assertIsInstance(title, Gtk.Label)
        self.assertTrue(title.get_wrap())
        self.assertEqual(title.get_label(), line)
        # A short one keeps its title, which the overlay reads out.
        self.window.show_check_message("Saved.", None)
        self.assertIsNone(self.window.toast.get_custom_title())
        self.assertEqual(self.window.toast.get_title(), "Saved.")

    def test_words_and_searches_ask_for_no_automatic_capitals(self):
        w = self.window
        for page, entry in (
            (w.macros, "key_row"),
            (w.macros, "value_row"),
            (w.macros, "search"),
            (w.dictionary, "word_row"),
            (w.dictionary, "search"),
            (w.keymap, "key_row"),
            (w.keymap, "search"),
            (w, "search_entry"),
        ):
            with self.subTest(page=type(page).__name__, entry=entry):
                hints = getattr(page, entry).get_delegate().get_input_hints()
                self.assertTrue(hints & Gtk.InputHints.LOWERCASE)
                self.assertTrue(hints & Gtk.InputHints.NO_SPELLCHECK)

    def test_a_combo_saves_the_value_not_the_label(self):
        row = self.window.typing.rows["InputMethod"]
        row.set_selected(row.values.index("VNI"))
        self.assertEqual(self.dbus.values["InputMethod"], "VNI")

    def test_the_mode_buttons_save_the_picked_mode(self):
        box = self.window.advanced.rows["Mode"]
        buttons = [b for b in _children(box) if isinstance(b, window.Gtk.ToggleButton)]
        buttons[1].set_active(True)
        self.assertEqual(self.dbus.values["Mode"], "Preedit")

    def test_the_mode_line_says_what_the_picked_mode_does(self):
        page = self.window.advanced
        for mode in MODE_BUTTON_ORDER:
            page.mode_buttons[mode].set_active(True)
            self.assertEqual(page.rows["Mode"].get_subtitle(), MODE_HINTS[mode], mode)

    def test_the_example_is_on_the_input_method_row(self):
        page = self.window.typing
        combo = page.rows["InputMethod"]
        self.assertIs(page.example.get_ancestor(Adw.ComboRow), combo)
        self.assertEqual(page.example.get_text(), TYPING_EXAMPLES["Telex"])
        combo.set_selected(combo.values.index("VNI"))
        self.assertEqual(page.example.get_text(), TYPING_EXAMPLES["VNI"])
        groups = [w for w in _children(page.page) if isinstance(w, Adw.PreferencesGroup)]
        typed = [
            r
            for r in _children(groups[-1])
            if isinstance(r, Adw.PreferencesRow) and r.has_css_class("typed")
        ]
        # The test field comes last, after everything it tests.
        self.assertEqual([type(r) for r in typed], [Adw.EntryRow])
        self.assertEqual(groups[-1].get_title(), "Try it")

    def test_the_fcitx5_note_is_part_of_the_switch_key_row(self):
        note = "fcitx5 has other input methods too; its own key still switches to them."
        for other_methods, expected in ((True, True), (False, False)):
            page = pages.TypingPage(
                self.window.model, lambda *_args: None, other_methods=other_methods
            )
            row = page.hotkeys["ToggleKey"].get_ancestor(Adw.ActionRow)
            self.assertEqual(note in row.get_subtitle(), expected)
            self.assertIn(HINTS["ToggleKey"], row.get_subtitle())

    def test_the_switch_key_offers_a_desktop_shortcut_to_copy(self):
        copied = []
        first, second = (global_shortcut.Guide("More & how:", c) for c in ("Alt+Z", "Super+Z"))
        with (
            mock.patch.object(global_shortcut, "guide", return_value=first) as guide,
            mock.patch.object(pages, "copy_text", copied.append),
        ):
            page = pages.TypingPage(self.window.model, lambda *_args: None)
            row = page.rows["ToggleKey"]
            self.assertNotIn("Alt+Z", row.get_subtitle())
            row.more_button.emit("clicked")
            self.assertEqual(row.get_subtitle(), f"{HINTS['ToggleKey']}\nMore & how:\nAlt+Z")
            self.assertEqual(row.more_button.get_tooltip_text(), "Copy command")
            self.assertEqual(copied, [])
            row.more_button.emit("clicked")
            self.assertEqual(row.more_button.get_tooltip_text(), "Copied")
            # The open guide follows the switch key.
            guide.return_value = second
            page.hotkeys["ToggleKey"].emit("recorded", "Alt+Alt_L")
            self.assertIn("Super+Z", row.get_subtitle())
            row.more_button.emit("clicked")
            # So does a change made in another window.
            guide.return_value = first
            page._show_values()
            self.assertIn("Alt+Z", row.get_subtitle())
        self.assertEqual(copied, ["Alt+Z", "Super+Z"])

    def test_the_switch_key_offers_nothing_without_the_command(self):
        with mock.patch.object(global_shortcut, "guide", return_value=None):
            page = pages.TypingPage(self.window.model, lambda *_args: None)
        self.assertFalse(hasattr(page.rows["ToggleKey"], "more_button"))

    def test_english_is_left_to_the_switch_key(self):
        self.assertEqual(list(self.window.advanced.mode_buttons), MODE_BUTTON_ORDER)
        self.assertNotIn("OFF", MODE_BUTTON_ORDER)

    def test_a_saved_off_shows_as_the_sen_it_types(self):
        dbus = FakeDBusHandler({"Mode": "OFF"})
        opened = window.Window(None, dbus)
        self.addCleanup(opened.destroy)
        self.assertTrue(opened.advanced.mode_buttons["Sen"].get_active())
        self.assertEqual(opened.advanced.rows["Mode"].get_subtitle(), MODE_HINTS["Sen"])
        self.assertEqual(dbus.values["Mode"], "OFF")

    def test_a_mode_saved_outside_the_window_moves_the_button_and_the_line(self):
        page = self.window.advanced
        self.dbus.values["Mode"] = "Preedit"
        before = dict(self.dbus.values)
        page.refresh_status()
        self.assertTrue(page.mode_buttons["Preedit"].get_active())
        self.assertEqual(page.rows["Mode"].get_subtitle(), MODE_HINTS["Preedit"])
        self.assertEqual(self.dbus.values, before)

    def test_tabs_put_their_labels_under_the_icons_in_a_narrow_window(self):
        # Side by side, "Chuyển mã" next to two other tabs is cut short in a narrow window and just
        # above the width where the sidebar comes back.
        def opened(width):
            w = window.Window(None, FakeDBusHandler())
            self.addCleanup(w.destroy)
            w.set_default_size(width, 600)
            w.present()
            context = GLib.MainContext.default()
            for _ in range(300):
                if w.get_width() > 0 and w.split.get_width() > 0:
                    break
                context.iteration(False)
                time.sleep(0.01)
            for _ in range(20):
                context.iteration(False)
            if w.get_width() == 0 and not window_display.REQUIRED:
                self.skipTest("the window was never laid out, as on a locked desktop")
            return w

        def policies(w):
            return [w.stack.get_child_by_name(n).get_first_child().get_policy() for n in ("lists",)]

        def sp(value):
            return round(Adw.LengthUnit.to_px(Adw.LengthUnit.SP, value, None))

        narrow, wide = Adw.ViewSwitcherPolicy.NARROW, Adw.ViewSwitcherPolicy.WIDE
        w = opened(NARROWEST_WINDOW)
        self.assertTrue(0 < w.get_width() <= sp(600))
        self.assertTrue(w.split.get_collapsed())
        self.assertEqual(policies(w), [narrow])
        w.reload()
        self.assertEqual(policies(w), [narrow])
        w = opened(sp(630))
        self.assertTrue(sp(600) < w.get_width() <= sp(660))
        self.assertFalse(w.split.get_collapsed())
        self.assertEqual(policies(w), [narrow])
        w = opened(sp(900))
        self.assertGreater(w.get_width(), sp(660))
        self.assertIsNone(w.get_current_breakpoint())
        self.assertEqual(policies(w), [wide])

    def test_every_page_fits_the_narrowest_window(self):
        # A breakpoint window does not grow for its content, and the stack takes its widest page's
        # width, so one wide page cuts off every page on the right.
        pages = self.window.stack.get_pages()
        for i in range(pages.get_n_items()):
            page = pages.get_item(i)
            with self.subTest(page=page.get_name()):
                width = page.get_child().measure(Gtk.Orientation.HORIZONTAL, -1)[0]
                self.assertLessEqual(width, NARROWEST_WINDOW)

    def test_the_window_has_a_minimum_size_for_its_breakpoints(self):
        width, height = self.window.get_size_request()
        self.assertGreater(height, 0)
        self.assertEqual(width, NARROWEST_WINDOW)

    def test_show_page_switches_and_ignores_pages_not_built_yet(self):
        self.window.show_page("about")
        self.assertEqual(self.window.stack.get_visible_child_name(), "about")
        self.window.show_page("system")
        self.assertEqual(self.window.stack.get_visible_child_name(), "about")

    def test_without_fcitx5_the_page_says_so(self):
        other = window.Window(None, NoFcitx())
        self.assertIsNone(other.typing)
        self.assertIsInstance(other.stack.get_child_by_name("typing"), Adw.StatusPage)

    def test_the_accent_follows_the_libadwaita_version(self):
        self.assertIn("@define-color accent_bg_color #1c6b5f", brand.css(False, 5))
        self.assertIn("--accent-bg-color: #247b6c", brand.css(True, 6))

    def test_the_sidebar_shows_one_logo_where_the_desktop_adds_its_icon(self):
        # Plasma asks GTK apps for the app icon left of the title buttons.
        settings = Gtk.Settings.get_default()
        before = settings.props.gtk_decoration_layout
        self.addCleanup(setattr, settings.props, "gtk_decoration_layout", before)
        settings.props.gtk_decoration_layout = "icon:minimize,maximize,close"
        header = window.Window(None, self.dbus).sidebar_header
        self.assertEqual(header.get_decoration_layout(), ":minimize,maximize,close")
        settings.props.gtk_decoration_layout = "close,icon:"
        self.assertEqual(header.get_decoration_layout(), "close:")

    def test_the_marks_keep_the_system_font(self):
        self.assertNotIn("font-family", brand.css(False, 6))

    def test_the_accent_beats_the_users_gtk_css(self):
        # Desktops such as Plasma write their accent to ~/.config/gtk-4.0/gtk.css.
        theme = Gtk.CssProvider()
        theme.load_from_string(
            "@define-color accent_color #545a92; :root { --accent-color: #545a92; }"
        )
        display = Gdk.Display.get_default()
        Gtk.StyleContext.add_provider_for_display(display, theme, Gtk.STYLE_PROVIDER_PRIORITY_USER)
        self.addCleanup(Gtk.StyleContext.remove_provider_for_display, display, theme)
        ours = brand.install()
        self.addCleanup(Gtk.StyleContext.remove_provider_for_display, display, ours)
        label = Gtk.Label(label="x", css_classes=["accent"])
        self.addCleanup(Gtk.Window(child=label).destroy)
        color = label.get_color()
        shade = 1 if Adw.StyleManager.get_default().get_dark() else 0
        expected = Gdk.RGBA()
        expected.parse(brand.ENAMEL_TEXT[shade])
        self.assertEqual(
            (round(color.red * 255), round(color.green * 255), round(color.blue * 255)),
            (round(expected.red * 255), round(expected.green * 255), round(expected.blue * 255)),
        )


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkMacroPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler(sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô"}]})
        self.page = window.Window(None, self.dbus).macros

    def saved(self):
        return self.dbus.sub_configs["ngosen-macro"]

    def test_adding_saves_the_table_at_once(self):
        self.page.key_row.set_text("hn")
        self.page.value_row.set_text("Hà Nội")
        self.page.add_button.emit("clicked")
        self.assertEqual(self.saved()[-1], {"Key": "hn", "Value": "Hà Nội"})
        self.assertEqual(self.page.key_row.get_text(), "")

    def test_a_key_in_another_case_updates_the_entry(self):
        self.page.key_row.set_text("KG")
        self.page.value_row.set_text("khô gà")
        self.assertEqual(self.page.add_button.get_label(), window._("Update"))
        self.page.add_button.emit("clicked")
        self.assertEqual(self.saved(), [{"Key": "KG", "Value": "khô gà"}])

    def scoped_page(self):
        rows = [
            {"Key": "kg", "Value": "khô", "Scope": "Vietnamese"},
            {"Key": "who", "Value": "WHO", "Scope": "English"},
        ]
        self.dbus = FakeDBusHandler(sub_configs={"ngosen-macro": rows})
        page = window.Window(None, self.dbus).macros
        page.show_message = lambda text, undo: None
        return page

    def test_updating_the_text_keeps_the_scope(self):
        page = self.scoped_page()
        page.key_row.set_text("KG")
        page.value_row.set_text("khô gà")
        page.add_button.emit("clicked")
        self.assertEqual(self.saved()[0], {"Key": "KG", "Value": "khô gà", "Scope": "Vietnamese"})

    def test_a_new_macro_takes_the_scope_picked(self):
        self.page.key_row.set_text("who")
        self.page.value_row.set_text("WHO")
        self.page.scope_row.set_selected(2)
        self.page.add_button.emit("clicked")
        self.assertEqual(self.saved()[-1], {"Key": "who", "Value": "WHO", "Scope": "English"})
        self.assertEqual(self.page.scope_row.get_selected(), 0)

    def test_typing_the_key_of_a_macro_shows_its_scope_and_update_changes_it(self):
        page = self.scoped_page()
        page.key_row.set_text("WHO")
        self.assertEqual(page.scope_row.get_selected(), 2)
        page.value_row.set_text("WHO")
        page.scope_row.set_selected(0)
        page.add_button.emit("clicked")
        self.assertEqual(self.saved()[1], {"Key": "WHO", "Value": "WHO"})

    def test_correcting_a_new_key_keeps_the_scope_picked(self):
        self.page.key_row.set_text("whoo")
        self.page.scope_row.set_selected(2)
        self.page.key_row.set_text("who")
        self.assertEqual(self.page.scope_row.get_selected(), 2)

    def test_leaving_the_key_of_a_macro_drops_the_scope_it_showed(self):
        page = self.scoped_page()
        page.key_row.set_text("who")
        page.key_row.set_text("whom")
        self.assertEqual(page.scope_row.get_selected(), 0)

    def test_picking_a_row_shows_its_scope_though_its_key_is_already_typed(self):
        page = self.scoped_page()
        page.key_row.set_text("who")
        page.table.entries[1]["Scope"] = "Vietnamese"
        page._edit(page.table.entries[1])
        self.assertEqual(page.scope_row.get_selected(), 1)

    def test_a_scope_waits_for_a_restart_when_the_running_engine_drops_it(self):
        self.dbus.symbols_scoped = False
        page = window.Window(None, self.dbus).macros
        self.assertIn("Restart fcitx5", page.scope_row.get_subtitle())
        page.key_row.set_text("who")
        page.value_row.set_text("WHO")
        self.assertTrue(page.add_button.get_sensitive())
        page.scope_row.set_selected(2)
        self.assertFalse(page.add_button.get_sensitive())

        self.dbus.symbols_scoped = True
        page.refresh_status()
        self.assertEqual(page.scope_row.get_subtitle(), macros.SCOPE_HINT)
        self.assertTrue(page.add_button.get_sensitive())
        self.assertEqual(page.scope_row.get_selected(), 2)

    def test_a_restart_during_an_edit_shows_the_scope_the_new_engine_gave(self):
        old = {"Key": ">=", "Value": "≥"}
        self.dbus = FakeDBusHandler(sub_configs={"ngosen-macro": [old]})
        self.dbus.symbols_scoped = False
        page = window.Window(None, self.dbus).macros
        page._edit(page.table.entries[0])

        self.dbus.symbols_scoped = True
        self.dbus.sub_configs["ngosen-macro"] = [{**old, "Scope": "Vietnamese"}]
        page.refresh_status()
        self.assertEqual(page.scope_row.get_selected(), 1)

    def test_a_file_with_scopes_waits_for_a_restart_when_the_running_engine_drops_them(self):
        self.dbus.symbols_scoped = False
        page = window.Window(None, self.dbus).macros
        said = []
        page.show_message = lambda text, undo: said.append(text)
        before = [dict(row) for row in self.saved()]
        page.import_from(self.macro_file(";ngosen english who\nwho:WHO\n"))
        self.assertEqual(self.saved(), before)
        self.assertEqual(said, [macros.older_engine_text()])

        self.dbus.symbols_scoped = True
        page.import_from(self.macro_file(";ngosen english who\nwho:WHO\n"))
        self.assertEqual(self.saved()[-1], {"Key": "who", "Value": "WHO", "Scope": "English"})

    def test_a_row_names_a_scope_that_limits_it(self):
        page = self.scoped_page()
        rows = [row.get_subtitle() for row in page.list if getattr(row, "entry", None)]
        self.assertEqual(rows, ["khô · Yours · Typing Vietnamese", "WHO · Yours · Typing English"])

    def test_the_files_text_keeps_every_scope(self):
        page = self.scoped_page()
        page.import_from(self.macro_file("kg:khô gà\nhn:Hà Nội\n"))
        page.use_file_button.emit("clicked")
        self.assertEqual(
            self.saved(),
            [
                {"Key": "kg", "Value": "khô gà", "Scope": "Vietnamese"},
                {"Key": "who", "Value": "WHO", "Scope": "English"},
                {"Key": "hn", "Value": "Hà Nội"},
            ],
        )

    def test_a_key_the_engine_cannot_match_is_refused(self):
        self.page.key_row.set_text("k g")
        self.page.value_row.set_text("x")
        self.assertFalse(self.page.add_button.get_sensitive())
        self.assertIn("no spaces or colons", shown_note(self.page.key_note))
        self.page.key_row.set_text("kg")
        self.assertIsNone(shown_note(self.page.key_note))

    def test_a_list_with_nothing_to_show_says_so(self):
        self.page.refresh()
        self.page.search.set_text("zzqq")
        self.page._refilter()
        self.assertTrue(self.page.empty.get_child_visible())
        self.assertIsNotNone(self.page.empty.get_parent())

    def test_removing_saves(self):
        self.page._remove("kg")
        self.assertEqual(self.saved(), [])

    def macro_file(self, text):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = os.path.join(folder.name, "ukmacro.txt")
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def test_a_new_macro_is_typed_right_above_the_list(self):
        groups = []
        child = self.page.editor_group.get_parent().get_first_child()
        while child:
            groups.append(child)
            child = child.get_next_sibling()
        files = groups.index(self.page.file_row.get_ancestor(Adw.PreferencesGroup))
        editor = groups.index(self.page.editor_group)
        self.assertEqual([files, editor], [editor - 1, groups.index(self.page.list_group) - 1])
        # Without a name the entries would read as part of the files above.
        self.assertEqual(self.page.editor_group.get_title(), "Your macros")

    def test_adding_a_file_keeps_the_users_text_until_asked(self):
        said = []
        self.page.show_message = lambda text, undo: said.append((text, undo))
        self.page.import_from(self.macro_file("kg:khô gà\nhn:Hà Nội\n"))
        self.assertEqual(
            self.saved(), [{"Key": "kg", "Value": "khô"}, {"Key": "hn", "Value": "Hà Nội"}]
        )
        self.assertIn("Added 1 macros from “ukmacro.txt”.", said[-1][0])
        self.assertIn("kg", self.page.details_row.get_title())
        self.assertTrue(self.page.use_file_button.get_visible())
        self.page.use_file_button.emit("clicked")
        self.assertEqual(self.saved()[0], {"Key": "kg", "Value": "khô gà"})
        self.assertFalse(self.page.details_row.get_visible())
        self.assertTrue(said[-1][1]())
        self.assertEqual(self.saved()[0], {"Key": "kg", "Value": "khô"})

    def test_a_file_that_only_differs_adds_nothing_but_offers_its_text(self):
        said = []
        self.page.show_message = lambda text, undo: said.append((text, undo))
        self.page.import_from(self.macro_file("kg:khô gà\n"))
        self.assertIn("Nothing to add", said[-1][0])
        self.assertIsNone(said[-1][1])
        self.assertTrue(self.page.use_file_button.get_visible())
        self.page.use_file_button.emit("clicked")
        self.assertEqual(self.saved(), [{"Key": "kg", "Value": "khô gà"}])

    def test_undo_takes_back_the_whole_file(self):
        said = []
        self.page.show_message = lambda text, undo: said.append((text, undo))
        self.page.import_from(self.macro_file("hn:Hà Nội\nbt:biết\n"))
        self.assertFalse(self.page.details_row.get_visible())
        self.assertTrue(said[-1][1]())
        self.assertEqual(self.saved(), [{"Key": "kg", "Value": "khô"}])

    def test_a_failed_save_keeps_the_choice_to_use_the_file(self):
        dbus = Restarting(sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô"}]})
        page = window.Window(None, dbus).macros
        page.show_message = lambda text, undo: None
        page.import_from(self.macro_file("kg:khô gà\nhn:Hà Nội\n"))
        dbus.down = True
        page.use_file_button.emit("clicked")
        self.assertTrue(page.use_file_button.get_visible())
        self.assertEqual(page.table.entries[0], {"Key": "kg", "Value": "khô"})

    def test_skipped_lines_show_even_with_nothing_new(self):
        self.page.show_message = lambda text, undo: None
        self.page.import_from(self.macro_file("kg:khô\nđ.t:điện thoại\n"))
        self.assertIn("2", self.page.details_row.get_title())

    def test_saving_a_file_waits_for_a_macro(self):
        self.assertTrue(self.page.export_button.get_sensitive())
        self.page._remove("kg")
        self.assertFalse(self.page.export_button.get_sensitive())
        self.assertIn("ukmacro.txt", self.page.file_row.get_subtitle())

    def test_a_failed_save_keeps_the_table_for_the_next_one(self):
        dbus = Restarting(sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô"}]})
        page = window.Window(None, dbus).macros
        dbus.down = True
        page.key_row.set_text("hn")
        page.value_row.set_text("Hà Nội")
        page.add_button.emit("clicked")
        dbus.down = False
        page.key_row.set_text("tks")
        page.value_row.set_text("cảm ơn")
        page.add_button.emit("clicked")
        self.assertEqual([e["Key"] for e in dbus.sub_configs["ngosen-macro"]], ["kg", "tks"])

    def test_a_table_that_could_not_be_read_says_so_and_is_kept(self):
        old = [{"Key": "kg", "Value": "khô"}]
        dbus = FakeDBusHandler(sub_configs={"ngosen-macro": old}, failing_tables={"ngosen-macro"})
        page = window.Window(None, dbus).macros
        self.assertEqual(page.list_group.get_description(), macros.read_failed_text())
        self.assertEqual(page.empty.get_label(), "")
        page.switches["EnableMacro"].set_active(False)
        self.assertEqual(dbus.values["EnableMacro"], "False")
        page.key_row.set_text("hn")
        page.value_row.set_text("Hà Nội")
        page.add_button.emit("clicked")
        self.assertEqual(dbus.sub_configs["ngosen-macro"], old)
        self.assertFalse(self.page.list_group.get_description())

    def test_a_table_is_read_again_once_fcitx5_answers(self):
        old = [{"Key": "kg", "Value": "khô"}]
        dbus = FakeDBusHandler(sub_configs={"ngosen-macro": old}, failing_tables={"ngosen-macro"})
        page = window.Window(None, dbus).macros
        dbus.failing_tables.clear()
        page.refresh_status()
        self.assertFalse(page.list_group.get_description())
        self.assertEqual(page.list.get_row_at_index(0).entry["Key"], "kg")
        page.key_row.set_text("hn")
        page.value_row.set_text("Hà Nội")
        page.add_button.emit("clicked")
        self.assertEqual(len(dbus.sub_configs["ngosen-macro"]), 2)

    def test_a_switch_that_could_not_be_saved_turns_back(self):
        dbus = Restarting()
        page = window.Window(None, dbus).macros
        dbus.down = True
        page.switches["EnableMacro"].set_active(False)
        self.assertTrue(page.switches["EnableMacro"].get_active())
        self.assertTrue(page.table.options["EnableMacro"])

    def test_switches_and_formats_save_their_values(self):
        self.page.switches["EnableMacro"].set_active(False)
        self.assertEqual(self.dbus.values["EnableMacro"], "False")
        self.page.formats["TimeFormat"].set_selected(1)
        self.assertEqual(self.dbus.values["TimeFormat"], "%H:%M:%S")

    def list_rows(self, page):
        rows, index = [], 0
        while (row := page.list.get_row_at_index(index)) is not None:
            switch = next((w for w in _children(row) if isinstance(w, Gtk.Switch)), None)
            rows.append((row, switch))
            index += 1
        return rows

    def shown(self, page):
        return [row.get_title() for row, _switch in self.list_rows(page) if row.get_child_visible()]

    def builtin(self, page, key):
        return next(
            (row, switch)
            for row, switch in self.list_rows(page)
            if row.entry.get("builtin") and row.get_title() == key
        )

    def test_the_chat_switch_saves_and_does_not_wait_for_the_macro_switch(self):
        row = self.page.switches["ChatShorthand"]
        self.assertFalse(row.get_active())
        self.assertIs(self.page.control_for("ChatShorthand"), self.page.chat_offer)
        self.assertEqual(
            row.get_subtitle(), HINTS["ChatShorthand"] + "\n" + EXAMPLES["ChatShorthand"]
        )
        row.more_button.emit("clicked")
        self.assertEqual(
            row.get_subtitle(),
            "Backspace right after the space gives back what you typed."
            " To keep one as typed, turn off Expand for it in the macro list."
            "\nko → không    dc → được",
        )
        self.page.switches["EnableMacro"].set_active(False)
        self.assertTrue(self.page.chat_offer.get_visible())
        row.set_active(True)
        self.assertTrue(row.get_visible())
        self.assertIs(self.page.control_for("ChatShorthand"), row)
        self.assertEqual(self.dbus.values["ChatShorthand"], "True")
        self.assertTrue(
            window.Window(None, self.dbus).macros.switches["ChatShorthand"].get_active()
        )

    def test_the_terminal_switch_is_off_and_hides_with_the_chat_switch(self):
        row = self.page.switches["ChatShorthandInTerminals"]
        self.assertFalse(row.get_visible())
        self.page.switches["ChatShorthand"].set_active(True)
        self.assertFalse(row.get_active())
        self.assertEqual(
            row.get_subtitle(),
            HINTS["ChatShorthandInTerminals"] + "\n" + EXAMPLES["ChatShorthandInTerminals"],
        )
        self.dbus.values["InputMethod"] = "VNI"
        self.page.refresh_status()
        self.assertTrue(row.get_subtitle().endswith("\ncd ko → cd không    hoc5 snih → học sinh"))
        self.assertTrue(row.get_visible())
        row.set_active(True)
        self.assertEqual(self.dbus.values["ChatShorthandInTerminals"], "True")
        self.page.switches["ChatShorthand"].set_active(False)
        self.assertFalse(row.get_visible())

    def test_one_list_holds_the_users_macros_then_the_built_in_ones(self):
        dbus = ChatEngine(kept=["ko"])
        dbus.sub_configs["ngosen-macro"] = [{"Key": "kg", "Value": "khô gà"}]
        page = window.Window(None, dbus).macros
        self.assertEqual(
            [
                (row.get_title(), row.get_subtitle(), switch and switch.get_active())
                for row, switch in self.list_rows(page)
            ],
            [
                ("kg", "khô gà · Yours", None),
                ("ae", "anh em · Built-in", True),
                ("dc", "được · Built-in", True),
                ("ko", "không · Built-in · kept as typed", False),
            ],
        )
        self.assertEqual(page.count_line.get_label(), "1 yours · 3 built-in, 1 turned off")
        self.assertFalse(page.chat_why.get_visible())
        self.assertFalse(page.list_group.get_description())

    def test_the_offer_turns_on_only_the_ticked_ones(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        self.assertFalse(page.switches["ChatShorthand"].get_visible())
        self.assertIs(page.control_for("ChatShorthand"), page.chat_offer)
        page.chat_offer.set_expanded(True)
        self.assertEqual(
            [box.get_label() for box in page.chat_boxes],
            ["ae → anh em", "dc → được", "ko → không"],
        )
        next(box for box in page.chat_boxes if box.key == "ko").set_active(False)
        self.assertEqual(page.chat_turn_on.get_label(), "Turn on 2")
        page.chat_turn_on.emit("clicked")
        self.assertEqual(dbus.kept, {"ko"})
        self.assertEqual(dbus.values["ChatShorthand"], "True")
        self.assertTrue(page.switches["ChatShorthand"].get_visible())
        self.assertFalse(page.chat_offer.get_visible())

    def test_the_list_shows_every_row_until_it_grows_long(self):
        def scroller_for(table):
            w = window.Window(None, ChatEngine(table=table))
            self.addCleanup(w.destroy)
            w.set_default_size(900, 1200)
            w.present()
            w.show_page("quick")
            page = w.macros
            settle_until(lambda: page.scroller.get_height() > 0)
            settle()
            return page

        few = scroller_for({"ae": "anh em", "ko": "không"})
        rows = few.list.measure(Gtk.Orientation.VERTICAL, few.scroller.get_width())[1]
        self.assertGreaterEqual(few.scroller.get_height(), rows)
        many = scroller_for({f"k{i}": "không" for i in range(40)})
        self.assertEqual(many.scroller.get_height(), LIST_HEIGHT)

    def test_chat_stays_off_when_an_unticked_one_cannot_be_kept(self):
        dbus = ChatEngine(refuses="Permission denied")
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        page.chat_boxes[0].set_active(False)
        page.chat_turn_on.emit("clicked")
        self.assertEqual(dbus.values["ChatShorthand"], "False")
        self.assertTrue(page.chat_offer.get_visible())

    def test_a_change_made_while_the_preview_is_open_stays(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        dbus.kept.add("dc")
        next(box for box in page.chat_boxes if box.key == "ko").set_active(False)
        page.chat_turn_on.emit("clicked")
        self.assertEqual(dbus.kept, {"dc", "ko"})

    def test_a_list_lost_after_the_preview_opened_turns_nothing_on(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        page.chat_boxes[0].set_active(False)
        dbus.missing.add("ChatShorthandList")
        page.chat_turn_on.emit("clicked")
        self.assertEqual(dbus.values["ChatShorthand"], "False")

    def test_a_failed_save_leaves_the_unticked_words_kept(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        next(box for box in page.chat_boxes if box.key == "ko").set_active(False)
        with mock.patch.object(page.table, "save", return_value=False):
            page.chat_turn_on.emit("clicked")
        self.assertEqual(dbus.kept, {"ko"})

    def test_a_word_changed_in_the_list_shows_in_the_preview(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        page.set_expands("dc", False)
        self.assertFalse(next(b for b in page.chat_boxes if b.key == "dc").get_active())
        self.assertEqual(page.chat_turn_on.get_label(), "Turn on 2")

    def test_a_failed_turn_on_keeps_the_built_in_rows(self):
        dbus = ChatEngine(refuses="Permission denied")
        dbus.values["ChatShorthand"] = "False"
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        page.chat_boxes[0].set_active(False)
        page.chat_turn_on.emit("clicked")
        page.key_row.set_text("hn")
        page.value_row.set_text("Hà Nội")
        page.add_button.emit("clicked")
        self.assertEqual(
            [row.get_title() for row, _s in self.list_rows(page)], ["hn", "ae", "dc", "ko"]
        )

    def test_the_preview_says_they_expand_in_terminals_when_chosen_before(self):
        dbus = ChatEngine()
        dbus.values.update({"ChatShorthand": "False", "ChatShorthandInTerminals": "True"})
        page = window.Window(None, dbus).macros
        page.chat_offer.set_expanded(True)
        self.assertIn("in terminals they can", page.chat_text.get_subtitle())

    def test_undo_takes_back_the_switch_and_the_unticked_words(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        w = window.Window(None, dbus)
        self.addCleanup(w.destroy)
        page = w.macros
        page.chat_offer.set_expanded(True)
        next(box for box in page.chat_boxes if box.key == "ko").set_active(False)
        page.chat_turn_on.emit("clicked")
        self.assertEqual((dbus.kept, dbus.values["ChatShorthand"]), ({"ko"}, "True"))
        w.toast.emit("button-clicked")
        self.assertEqual((dbus.kept, dbus.values["ChatShorthand"]), (set(), "False"))

    def test_the_hidden_chat_switch_is_found_and_opens_the_offer(self):
        dbus = ChatEngine()
        dbus.values["ChatShorthand"] = "False"
        w = window.Window(None, dbus)
        self.addCleanup(w.destroy)
        w.present()
        w.search_entry.set_text(w.macros.switches["ChatShorthand"].get_title())
        w._on_search(w.search_entry)
        row = w.results.get_row_at_index(0)
        self.assertEqual(row.found[2], "ChatShorthand")
        w.open_result(row)
        offer = w.macros.chat_offer
        # Past the page's first layout, where a late focus call could still go astray.
        self.assertTrue(
            settle_until(
                lambda: offer.get_ancestor(Gtk.ScrolledWindow).get_vadjustment().get_page_size() > 0
            )
        )
        settle()
        self.assertTrue(focused_in(w, offer))

    def test_the_built_in_rows_are_never_saved(self):
        dbus = ChatEngine()
        dbus.sub_configs["ngosen-macro"] = [{"Key": "kg", "Value": "khô gà"}]
        page = window.Window(None, dbus).macros
        page.key_row.set_text("hn")
        page.value_row.set_text("Hà Nội")
        page.add_button.emit("clicked")
        self.assertEqual(
            dbus.sub_configs["ngosen-macro"],
            [{"Key": "kg", "Value": "khô gà"}, {"Key": "hn", "Value": "Hà Nội"}],
        )
        self.assertEqual(
            [row.get_title() for row, _s in self.list_rows(page)], ["kg", "hn", "ae", "dc", "ko"]
        )

    def test_the_filters_and_search_cover_both_kinds(self):
        dbus = ChatEngine(kept=["ko"])
        dbus.sub_configs["ngosen-macro"] = [{"Key": "kg", "Value": "khô gà"}]
        page = window.Window(None, dbus).macros
        self.assertEqual(
            [b.get_label() for b in page.filter_buttons.values()],
            ["All", "Yours", "Built-in", "Turned off"],
        )
        page.filter_buttons["off"].set_active(True)
        self.assertFalse(page.filter_buttons["all"].get_active())
        self.assertEqual(self.shown(page), ["ko"])
        page.filter_buttons["mine"].set_active(True)
        self.assertEqual(self.shown(page), ["kg"])
        page.filter_buttons["all"].set_active(True)
        page.search.set_text("KHÔ")
        settle(0.3)
        self.assertEqual(self.shown(page), ["kg", "ko"])

    def test_a_switch_keeps_it_as_typed_and_undo_expands_it_again(self):
        dbus = ChatEngine()
        main = window.Window(None, dbus)
        page = main.macros
        undos = []
        page.show_message = lambda text, undo: undos.append((text, undo))
        _row, switch = self.builtin(page, "ko")
        switch.set_active(False)
        self.assertIn(("KeepShorthandAsTyped", "ko"), dbus.asked)
        self.assertEqual(dbus.kept, {"ko"})
        self.assertEqual(undos[-1][0], "Saved “ko”: kept as typed.")
        self.assertFalse(self.builtin(page, "ko")[1].get_active())
        self.assertEqual(page.count_line.get_label(), "0 yours · 3 built-in, 1 turned off")
        self.assertTrue(undos[-1][1]())
        self.assertEqual(dbus.asked[-1], ("ExpandShorthandAgain", "ko"))
        self.assertTrue(self.builtin(page, "ko")[1].get_active())
        self.assertEqual(len(undos), 1)

    def test_the_toast_says_it_was_saved_and_focus_stays_on_the_switch(self):
        main = window.Window(None, ChatEngine(kept=["ko"]))
        main.present()
        self.addCleanup(main.destroy)
        settle(0.2)
        self.builtin(main.macros, "ko")[1].set_active(True)
        self.assertEqual(window_display.toast_text(main.toast), "Saved “ko”: expands.")
        settle(0.2)
        self.assertIs(main.get_focus(), self.builtin(main.macros, "ko")[1])

    def test_a_switch_keeps_the_list_where_it_was_scrolled(self):
        dbus = ChatEngine()
        dbus.sub_configs["ngosen-macro"] = [
            {"Key": f"m{i:02d}", "Value": f"value {i}"} for i in range(40)
        ]
        main = window.Window(None, dbus)
        main.set_default_size(900, 600)
        main.present()
        self.addCleanup(main.destroy)
        main.show_page("macros")
        settle(0.3)
        _row, switch = self.builtin(main.macros, "ko")
        scrolled = switch.get_ancestor(Gtk.ScrolledWindow)
        bar = scrolled.get_vadjustment()
        bar.set_value(bar.get_upper() - bar.get_page_size())
        settle(0.3)
        at = bar.get_value()
        self.assertGreater(at, 0)
        switch.set_active(False)
        settle(0.3)
        self.assertEqual(dbus.kept, {"ko"})
        self.assertAlmostEqual(bar.get_value(), at, delta=1)

    def test_a_change_ngosen_refused_turns_back_and_says_why(self):
        main = window.Window(None, ChatEngine(kept=["ko"], refuses="Permission denied"))
        self.builtin(main.macros, "ko")[1].set_active(True)
        self.assertEqual(
            window_display.toast_text(main.toast), "Could not change “ko”: Permission denied"
        )
        self.assertFalse(self.builtin(main.macros, "ko")[1].get_active())

    def test_a_refused_keep_shows_what_ngosen_holds(self):
        main = window.Window(None, ChatEngine(refuses="No space left on device", holds=True))
        self.builtin(main.macros, "ko")[1].set_active(False)
        self.assertEqual(
            window_display.toast_text(main.toast), "Could not change “ko”: No space left on device"
        )
        self.assertFalse(self.builtin(main.macros, "ko")[1].get_active())

    def test_the_rows_follow_the_macro_switch_changed_elsewhere(self):
        dbus = ChatEngine()
        dbus.sub_configs["ngosen-macro"] = [{"Key": "dc", "Value": "đi chơi"}]
        page = window.Window(None, dbus).macros
        self.assertFalse(self.builtin(page, "dc")[1].get_sensitive())
        # Turned off from the tray menu, which the page hears of on its next refresh.
        dbus.values["EnableMacro"] = "False"
        page.refresh_status()
        self.assertFalse(page.switches["EnableMacro"].get_active())
        self.assertTrue(self.builtin(page, "dc")[1].get_sensitive())
        self.assertTrue(self.list_rows(page)[0][0].has_css_class("dim-label"))

    def test_a_switched_off_macro_does_not_hide_the_built_in_one(self):
        dbus = ChatEngine()
        dbus.sub_configs["ngosen-macro"] = [{"Key": "dc", "Value": "đi chơi"}]
        page = window.Window(None, dbus).macros
        page.switches["EnableMacro"].set_active(False)
        row, switch = self.builtin(page, "dc")
        self.assertEqual(row.get_subtitle(), "được · Built-in")
        self.assertTrue(switch.get_sensitive())

    def test_focus_moves_on_when_the_switched_row_leaves_the_filter(self):
        main = window.Window(None, ChatEngine(kept=["dc", "ko"]))
        main.present()
        self.addCleanup(main.destroy)
        page = main.macros
        page.filter_buttons["off"].set_active(True)
        settle(0.2)
        self.builtin(page, "dc")[1].set_active(True)
        settle(0.2)
        self.assertIs(main.get_focus(), self.builtin(page, "ko")[1])
        self.builtin(page, "ko")[1].set_active(True)
        settle(0.2)
        self.assertIs(main.get_focus(), page.filter_buttons["off"])

    def test_a_macro_of_the_users_hides_the_built_in_one(self):
        dbus = ChatEngine()
        dbus.sub_configs["ngosen-macro"] = [{"Key": "DC", "Value": "đi chơi"}]
        page = window.Window(None, dbus).macros
        row, switch = self.builtin(page, "dc")
        self.assertEqual(row.get_subtitle(), "được · Built-in · your macro is used")
        self.assertFalse(switch.get_sensitive())
        self.assertTrue(row.has_css_class("dim-label"))
        self.assertTrue(self.builtin(page, "ae")[1].get_sensitive())

    def test_a_built_in_row_fills_the_editor_and_says_how_to_change_it(self):
        page = window.Window(None, ChatEngine()).macros
        self.builtin(page, "dc")[0].emit("activated")
        self.assertEqual((page.key_row.get_text(), page.value_row.get_text()), ("dc", "được"))
        self.assertIn("cannot be removed", page.editor_group.get_description())
        self.assertEqual(page.add_button.get_label(), window._("Add"))
        page.value_row.set_text("đi chơi")
        page.add_button.emit("clicked")
        self.assertFalse(page.editor_group.get_description())
        self.assertEqual(self.builtin(page, "dc")[1].get_sensitive(), False)

    def test_the_switches_dim_only_their_own_rows(self):
        dbus = ChatEngine()
        dbus.sub_configs["ngosen-macro"] = [{"Key": "kg", "Value": "khô gà"}]
        page = window.Window(None, dbus).macros
        page.switches["ChatShorthand"].set_active(False)
        mine = self.list_rows(page)[0][0]
        row, switch = self.builtin(page, "ae")
        self.assertFalse(mine.has_css_class("dim-label"))
        self.assertTrue(row.has_css_class("dim-label"))
        self.assertTrue(switch.get_sensitive())
        page.switches["ChatShorthand"].set_active(True)
        page.switches["EnableMacro"].set_active(False)
        self.assertTrue(self.list_rows(page)[0][0].has_css_class("dim-label"))
        self.assertFalse(self.builtin(page, "ae")[0].has_css_class("dim-label"))

    def test_without_a_running_ngosen_only_the_users_macros_show(self):
        self.assertEqual([row.get_title() for row, _s in self.list_rows(self.page)], ["kg"])
        self.assertTrue(self.page.chat_why.get_visible())
        self.assertEqual(
            self.page.chat_why.get_label(),
            "Ngó Sen is not running. Type something with it, then try again.",
        )
        self.assertEqual(self.page.count_line.get_label(), "1 yours")


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkDictionaryPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        self.local = isolate(self)
        self.dbus = FakeDBusHandler()
        self.window = window.Window(None, self.dbus)
        self.page = self.window.dictionary

    def local_words(self):
        with open(self.local, encoding="utf-8") as f:
            return f.read().split()

    def test_adding_a_word_writes_the_file_and_reloads_fcitx5(self):
        self.page.word_row.set_text("ngosen")
        self.page.add_button.emit("clicked")
        self.assertEqual(sorted(self.local_words()), ["hello", "ngosen", "world"])
        self.assertEqual(self.dbus.reloads, ["ngosen"])

    def test_a_word_with_a_space_or_already_there_is_refused(self):
        self.page.word_row.set_text("hai tu")
        self.assertFalse(self.page.add_button.get_sensitive())
        self.assertIn("spaces", shown_note(self.page.word_note))
        self.page.word_row.set_text("hello")
        self.assertFalse(self.page.add_button.get_sensitive())
        self.assertIsNone(shown_note(self.page.word_note))

    def test_a_word_with_other_whitespace_is_refused(self):
        for word in ("ngo\u00a0sen", "a\tb"):
            self.page.word_row.set_text(word)
            self.assertFalse(self.page.add_button.get_sensitive(), repr(word))

    def test_removing_a_word_removes_every_copy(self):
        os.makedirs(os.path.dirname(self.local), exist_ok=True)
        with open(self.local, "w", encoding="utf-8") as f:
            f.write("hello\nhello\nworld\n")
        page = window.Window(None, self.dbus).dictionary
        page._remove("hello")
        self.assertEqual(window.Window(None, self.dbus).dictionary.dictionary.words, ["world"])

    def test_removing_a_word_changes_only_its_row(self):
        changes = []
        self.page.words.connect("items-changed", lambda _m, *change: changes.append(change))
        self.page._remove("hello")
        self.assertEqual(changes, [(0, 1, 0)])

    def test_removing_a_word_saves(self):
        self.page._remove("hello")
        self.assertEqual(self.local_words(), ["world"])

    def test_the_switch_saves(self):
        self.page.switch.set_active(True)
        self.assertEqual(self.dbus.values["EnableDictionary"], "True")

    def test_a_file_read_in_part_cannot_be_edited(self):
        os.makedirs(os.path.dirname(self.local), exist_ok=True)
        with open(self.local, "wb") as f:
            f.write(b"ok\n\xff\n")
        page = window.Window(None, self.dbus).dictionary
        self.assertFalse(page.switch.get_sensitive())
        self.assertFalse(page.editor.get_sensitive())

    def test_show_page_opens_the_dictionary_tab(self):
        self.window.show_page("dictionary")
        self.assertEqual(self.window.stack.get_visible_child_name(), "lists")
        self.assertEqual(self.window.tabs["dictionary"].get_visible_child_name(), "dictionary")


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkKeymapPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler(
            sub_configs={"custom_keymap": [{"Key": "s", "Value": "DauSac"}]}
        )
        self.page = window.Window(None, self.dbus).keymap

    def saved(self):
        return [(e["Key"], e["Value"]) for e in self.dbus.sub_configs["custom_keymap"]]

    def test_a_key_of_two_characters_says_why_it_is_refused(self):
        self.page.key_row.set_text("sf")
        self.assertFalse(self.page.add_button.get_sensitive())
        self.assertIn("one character", shown_note(self.page.key_note))
        self.page.key_row.set_text("s")
        self.assertIsNone(shown_note(self.page.key_note))

    def test_an_empty_list_says_so(self):
        self.page._remove("s")
        self.assertEqual(self.saved(), [])
        self.assertIsNotNone(self.page.empty.get_parent())
        self.assertEqual(self.page.empty.get_label(), "No keys yet.")

    def test_adding_and_updating_a_key_saves(self):
        self.page.key_row.set_text("f")
        self.page.action.set_selected(2)
        self.page.add_button.emit("clicked")
        self.page.key_row.set_text("s")
        self.assertEqual(self.page.add_button.get_label(), "Update")
        self.page.action.set_selected(0)
        self.page.add_button.emit("clicked")
        self.assertEqual(self.saved(), [("s", "XoaDauThanh"), ("f", "DauHuyen")])

    def test_a_table_that_could_not_be_read_says_so_and_is_kept(self):
        old = [{"Key": "s", "Value": "DauSac"}]
        dbus = FakeDBusHandler(sub_configs={"custom_keymap": old}, failing_tables={"custom_keymap"})
        page = window.Window(None, dbus).keymap
        self.assertEqual(page.list_group.get_description(), keymap.read_failed_text())
        self.assertEqual(page.empty.get_label(), "")
        page.key_row.set_text("f")
        page.add_button.emit("clicked")
        self.assertEqual(dbus.sub_configs["custom_keymap"], old)
        self.assertFalse(self.page.list_group.get_description())

    def test_a_table_is_read_again_once_fcitx5_answers(self):
        old = [{"Key": "s", "Value": "DauSac"}]
        dbus = FakeDBusHandler(sub_configs={"custom_keymap": old}, failing_tables={"custom_keymap"})
        page = window.Window(None, dbus).keymap
        dbus.failing_tables.clear()
        page.refresh_status()
        self.assertFalse(page.list_group.get_description())
        self.assertEqual(page.list.get_row_at_index(0).entry["Key"], "s")
        page.key_row.set_text("f")
        page.add_button.emit("clicked")
        self.assertEqual(len(dbus.sub_configs["custom_keymap"]), 2)

    def test_changing_the_action_in_a_row_saves(self):
        row = self.page.list.get_row_at_index(0)
        dropdown = next(w for w in _children(row) if isinstance(w, Gtk.DropDown))
        dropdown.set_selected(3)
        self.assertEqual(self.saved(), [("s", "DauHoi")])

    def test_a_key_longer_than_one_character_is_refused(self):
        self.page.key_row.set_text("sf")
        self.assertFalse(self.page.add_button.get_sensitive())

    def test_changing_the_action_keeps_the_row(self):
        row = self.page.list.get_row_at_index(0)
        dropdown = next(w for w in _children(row) if isinstance(w, Gtk.DropDown))
        dropdown.set_selected(3)
        self.assertIs(self.page.list.get_row_at_index(0), row)

    def test_a_row_loads_into_the_editor_and_the_search_filters(self):
        self.page.apply("VNI")
        row = self.page.list.get_row_at_index(0)
        row.emit("activated")
        self.assertEqual(self.page.key_row.get_text(), row.entry["Key"])
        self.assertEqual(self.page.add_button.get_label(), "Update")
        self.page.search.set_text("Dấu sắc")
        self.page.list.invalidate_filter()
        rows = (r for r in _children(self.page.list) if hasattr(r, "entry"))
        shown = [r.entry["Key"] for r in rows if r.get_child_visible()]
        self.assertEqual(shown, ["1"])

    def test_removing_a_key_saves(self):
        self.page._remove("s")
        self.assertEqual(self.saved(), [])

    def test_a_preset_replaces_every_key(self):
        self.page.apply("VNI")
        self.assertEqual(self.saved(), list(keymap.PRESETS["VNI"]))

    def test_the_switch_saves(self):
        self.page.switch.set_active(True)
        self.assertEqual(self.dbus.values["EnableCustomKeymap"], "True")

    def test_a_failed_save_keeps_the_keys_for_the_next_one(self):
        dbus = Restarting(sub_configs={"custom_keymap": [{"Key": "s", "Value": "DauSac"}]})
        page = window.Window(None, dbus).keymap
        dbus.down = True
        page.apply("VNI")
        dbus.down = False
        page.key_row.set_text("f")
        page.add_button.emit("clicked")
        self.assertEqual([e["Key"] for e in dbus.sub_configs["custom_keymap"]], ["s", "f"])


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkHotkeyRowsTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler({"ToggleKey": {"0": "Control+space"}})
        self.window = window.Window(None, self.dbus)
        self.page = self.window.typing

    def test_a_recorded_toggle_key_saves_and_ctrl_shift_is_offered_back(self):
        self.page.hotkeys["ToggleKey"].emit("recorded", "F12")
        self.assertEqual(self.dbus.values["ToggleKey"], {"0": "F12"})
        self.assertTrue(self.page.offer.get_visible())
        button = next(w for w in _children(self.page.offer) if isinstance(w, Gtk.Button))
        button.emit("clicked")
        self.assertEqual(self.dbus.values["ToggleKey"], DEFAULTS["ToggleKey"])
        self.assertFalse(self.page.offer.get_visible())
        self.assertEqual(self.page.hotkeys["ToggleKey"].key, "Control+Shift")

    def test_the_switch_scope_is_picked_from_a_list(self):
        row = self.window.per_app.rows["ToggleScope"]
        self.assertIsInstance(row, Adw.ComboRow)
        self.assertEqual(row.get_selected(), 0)
        row.set_selected(1)
        self.assertEqual(self.dbus.values["ToggleScope"], "Each app")

    def test_a_new_menu_key_keeps_the_keys_after_it(self):
        dbus = FakeDBusHandler({"ModeMenuKey": {"0": "grave", "1": "Control+space"}})
        page = window.Window(None, dbus).per_app
        page.hotkeys["ModeMenuKey"].emit("recorded", "F12")
        self.assertEqual(dbus.values["ModeMenuKey"], {"0": "F12", "1": "Control+space"})

    def test_a_held_arrow_after_recording_is_swallowed(self):
        button = self.window.per_app.hotkeys["ModeMenuKey"]
        button.set_active(True)
        alt = Gdk.ModifierType.ALT_MASK
        button.keys.emit("key-pressed", Gdk.KEY_Down, 116, alt)
        self.assertEqual(button.key, "Alt+Down")
        self.assertTrue(button.keys.emit("key-pressed", Gdk.KEY_Down, 116, alt))
        button.keys.emit("key-released", Gdk.KEY_Down, 116, alt)
        self.assertFalse(button.keys.emit("key-pressed", Gdk.KEY_Down, 116, alt))

    def test_leaving_the_key_button_forgets_the_held_key(self):
        button = self.window.per_app.hotkeys["ModeMenuKey"]
        button.set_active(True)
        alt = Gdk.ModifierType.ALT_MASK
        button.keys.emit("key-pressed", Gdk.KEY_Down, 116, alt)
        button.focus_watch.emit("leave")
        self.assertFalse(button.keys.emit("key-pressed", Gdk.KEY_Down, 116, alt))

    def test_show_page_opens_the_keymap_tab(self):
        self.window.show_page("dictionary")
        self.window.show_page("keymap")
        self.assertEqual(self.window.stack.get_visible_child_name(), "lists")
        self.assertEqual(self.window.tabs["keymap"].get_visible_child_name(), "keymap")


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkAdvancedPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler()
        self.page = window.Window(None, self.dbus).advanced

    def test_a_long_hint_shows_the_rest_in_place(self):
        row = self.page.rows["GuessDiacritics"]
        short, more = HINTS["GuessDiacritics"], MORE["GuessDiacritics"]
        shown = EXAMPLES["GuessDiacritics"]
        self.assertEqual(row.get_subtitle(), f"{short}\n{shown}")
        row.more_button.emit("clicked")
        self.assertEqual(row.get_subtitle(), f"{short} {more}\n{shown}")
        self.assertFalse(row.more_button.get_visible())

    def test_the_page_says_what_it_holds(self):
        self.assertEqual(
            self.page.page.get_description(),
            "Settings you seldom need. Search finds every one of them.",
        )

    def test_the_groups_open_folded_and_a_setting_opens_its_group(self):
        w = window.Window(None, FakeDBusHandler())
        self.addCleanup(w.destroy)
        w.present()
        folds = w.advanced.folds
        self.assertTrue(folds)
        self.assertFalse(any(fold.get_expanded() for fold in folds.values()))
        self.assertEqual(folds["Mode and charset"].get_subtitle(), "2 settings")
        self.assertTrue(w.open_setting("OutputCharset"))
        row = w.advanced.control_for("OutputCharset")
        self.assertTrue(settle_until(lambda: w.get_focus() is row))
        self.assertTrue(folds["Mode and charset"].get_expanded())

    def test_no_folded_group_hides_a_single_setting(self):
        sizes = {title: fold.get_subtitle() for title, fold in self.page.folds.items()}
        self.assertNotIn("1 setting", sizes.values())
        row = self.page.rows["DoubleHyphenToEmDash"]
        self.assertIsNone(row.get_ancestor(Adw.ExpanderRow))
        self.assertEqual(row.get_ancestor(Adw.PreferencesGroup).get_title(), "Other")

    def test_switching_reopens_in_qt_when_it_is_installed(self):
        row = self.page.rows["SettingsToolkit"]
        button = next(w for w in _children(row) if isinstance(w, Gtk.Button) and w.get_label())
        self.assertEqual(button.get_label(), "Switch to Qt…")
        app = mock.Mock()
        with (
            mock.patch(
                "ui_gtk.toolkit_switch.Offer", return_value=mock.Mock(ready=True, target="qt")
            ),
            mock.patch("ui_gtk.toolkit_switch.switch", return_value=True) as switch,
            mock.patch.object(Gio.Application, "get_default", return_value=app),
        ):
            button.emit("clicked")
            self.assertFalse(button.get_sensitive())
            context = GLib.MainContext.default()
            for _ in range(500):
                if app.quit.called:
                    break
                context.iteration(False)
                time.sleep(0.01)
        switch.assert_called_once_with(self.page.model, "qt")
        app.quit.assert_called_once()

    def test_each_language_is_named_in_itself(self):
        row = self.page.rows["UiLanguage"]
        names = [row.get_model().get_string(i) for i in range(row.get_model().get_n_items())]
        self.assertIn("Tiếng Việt", names)
        row.set_selected(row.values.index("English"))
        self.assertEqual(self.dbus.values["UiLanguage"], "English")

    def test_tray_preview_follows_the_icon_size(self):
        size = self.page.rows["TrayIconSize"]
        size.set_selected(size.values.index("Large"))
        self.assertEqual(self.dbus.values["TrayIconSize"], "Large")
        names, _dark = self.page.model.tray_icons(False)
        self.assertEqual(names, ("fcitx-ngosen-large", "fcitx-ngosen-off-large"))

    def test_tray_preview_follows_the_icon_settings(self):
        kind = self.page.rows["TrayIconKind"]
        kind.set_selected(kind.values.index("V / E"))
        theme = self.page.rows["IconTheme"]
        theme.set_selected(theme.values.index("Dark"))
        self.assertTrue(self.page.preview.has_css_class("tray-dark"))
        theme.set_selected(theme.values.index("Light"))
        self.assertTrue(self.page.preview.has_css_class("tray-light"))
        self.assertFalse(self.page.preview.has_css_class("tray-dark"))

    def test_letters_unlock_the_icon_colour(self):
        theme = self.page.rows["IconTheme"]
        self.assertFalse(theme.get_visible())
        kind = self.page.rows["TrayIconKind"]
        kind.set_selected(kind.values.index("vi / en"))
        self.assertTrue(theme.get_visible())
        names, _dark = self.page.model.tray_icons(True)
        self.assertTrue(names[0].startswith("fcitx-ngosen-text-vi-"))

    def test_picked_image_goes_where_trays_find_it(self):
        kind = self.page.rows["TrayIconKind"]
        kind.set_selected(kind.values.index("Custom image"))
        self.assertTrue(self.page.rows["TrayImageVietnamese"].get_visible())
        source = os.path.join(os.environ["XDG_DATA_HOME"], "flag.svg")
        with open(source, "w", encoding="utf-8") as f:
            f.write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"/>')
        self.page.use_image("TrayImageVietnamese", source)
        copy = self.dbus.values["TrayImageVietnamese"]
        self.assertIn("/icons/hicolor/scalable/apps/ngosen-tray-vi-", copy)
        self.assertEqual(self.page.model.tray_icons(False)[0][0], copy)


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkConvertPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler()
        self.window = window.Window(None, self.dbus)
        self.page = self.window.convert

    @staticmethod
    def text(view):
        buffer = view.get_buffer()
        return buffer.get_text(buffer.get_start_iter(), buffer.get_end_iter(), False)

    def type(self, text):
        self.page.source.get_buffer().set_text(text)
        context = GLib.MainContext.default()
        for _ in range(100):
            if self.page._pending == 0:
                break
            context.iteration(False)
            time.sleep(0.01)

    def test_pasted_text_shows_converted(self):
        self.type("TiÕng ViÖt")
        self.assertEqual(self.text(self.page.result), "Tiếng Việt")
        self.assertTrue(self.page.copy.get_sensitive())

    def test_a_changed_setting_saves_and_converts_again(self):
        self.type("TiÕng")
        row = self.page.rows["ConvertCase"]
        row.set_selected(row.values.index("UPPER CASE"))
        self.assertEqual(self.dbus.values["ConvertCase"], "UPPER CASE")
        self.assertEqual(self.text(self.page.result), "TIẾNG")

    def test_swap_saves_both_charsets_at_once(self):
        saves = []
        original = self.dbus.set_config
        self.dbus.set_config = lambda values: saves.append(dict(values)) or original(values)
        self.page._swap()
        self.assertEqual(self.dbus.values["ConvertFrom"], "Unicode")
        self.assertEqual(self.dbus.values["ConvertTo"], "TCVN3 (ABC)")
        self.assertEqual(len(saves), 1)

    def test_failure_shows_why(self):
        self.dbus.convert_error = "org.freedesktop.DBus.Error.ServiceUnknown"
        self.type("abc")
        self.assertTrue(self.page.error.get_visible())
        self.assertIn("fcitx5 is not running", self.page.error.get_text())
        self.assertFalse(self.page.copy.get_sensitive())

    def test_convert_is_a_page_of_its_own(self):
        self.window.show_page("convert")
        self.assertEqual(self.window.stack.get_visible_child_name(), "convert")
        self.assertNotIn("convert", self.window.tabs)

    def test_open_setting_focuses_the_hotkey(self):
        self.window.show_page("about")
        self.assertTrue(self.window.open_setting("ConvertKey"))
        self.assertEqual(self.window.stack.get_visible_child_name(), "convert")
        self.assertIs(self.window.get_focus(), self.page.hotkeys["ConvertKey"])

    def test_hotkey_is_saved(self):
        self.page.hotkeys["ConvertKey"].emit("recorded", "Control+Shift+F9")
        self.assertEqual(self.dbus.values["ConvertKey"], {"0": "Control+Shift+F9"})
        self.assertIs(self.page.control_for("ConvertKey"), self.page.hotkeys["ConvertKey"])


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkTypingPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.page = window.Window(None, FakeDBusHandler()).typing

    def test_a_refused_change_is_not_reported_as_running(self):
        row = self.page.rows["InputMethod"]
        model = row.get_model()
        names = [model.get_string(i) for i in range(model.get_n_items())]
        with mock.patch.object(self.page.model.dbus, "set_config", return_value=False):
            row.set_selected(names.index("VNI"))
        self.assertEqual(self.page.running_row.get_title(), "Ngó Sen is running, typing Telex.")

    def test_a_retired_input_method_shows_only_to_who_uses_it(self):
        offered = ["Telex", "VNI", "BiAn", "Telex + VNI", "Custom"]
        self.assertEqual(self.page.rows["InputMethod"].values, offered)
        fake = FakeDBusHandler({"InputMethod": "VIQR"})
        row = window.Window(None, fake).typing.rows["InputMethod"]
        self.assertEqual(row.values[row.get_selected()], "VIQR")
        self.assertEqual(len(row.values), len(offered) + 1)
        self.assertEqual(fake.values["InputMethod"], "VIQR")

    def test_a_retired_input_method_set_elsewhere_is_shown(self):
        self.page.model.dbus.values["InputMethod"] = "VIQR"
        self.page.refresh_status()
        row = self.page.rows["InputMethod"]
        self.assertEqual(row.get_selected_item().get_string(), "VIQR")
        self.assertEqual(self.page.model.dbus.values["InputMethod"], "VIQR")

    def test_the_running_line_follows_the_input_method(self):
        row = self.page.rows["InputMethod"]
        model = row.get_model()
        names = [model.get_string(i) for i in range(model.get_n_items())]
        row.set_selected(names.index("VNI"))
        self.assertEqual(self.page.running_row.get_title(), "Ngó Sen is running, typing VNI.")

    def test_the_running_line_says_so_when_the_group_lacks_ngosen(self):
        with mock.patch.object(
            self.page.model.dbus, "input_method_names", return_value=["keyboard-us"]
        ):
            self.page.refresh_status()
            self.assertIn("not in the fcitx5 input method list", self.page.running_row.get_title())

    def test_the_running_line_says_so_when_fcitx5_does_not_answer(self):
        with mock.patch.object(self.page.model.dbus, "get_config", return_value=None):
            self.page.refresh_status()
            self.assertEqual(self.page.running_row.get_title(), "Ngó Sen is not running.")

    def test_the_lock_key_is_one_switch_that_names_the_key_in_use(self):
        dbus = FakeDBusHandler({"LockWordModifier": "Alt"})
        w = window.Window(None, dbus)
        self.addCleanup(w.destroy)
        row = w.advanced.rows["LockWordModifier"]
        self.assertIsInstance(row, Adw.SwitchRow)
        self.assertEqual(row.get_title(), "Tap Alt to keep the word as typed")
        self.assertTrue(row.get_active())
        row.set_active(False)
        self.assertEqual(dbus.values["LockWordModifier"], "Disabled")
        row.set_active(True)
        self.assertEqual(dbus.values["LockWordModifier"], "Ctrl")
        self.assertEqual(row.get_title(), "Tap Ctrl to keep the word as typed")

    def test_only_the_first_group_has_no_title(self):
        groups = [w for w in _children(self.page.page) if isinstance(w, Adw.PreferencesGroup)]
        titled = [group.get_title() for group in groups if group.get_title()]
        self.assertEqual(titled, ["Fixing typos", "Learning", "Try it"])
        mode_row = self.page.rows["InputMethod"]
        first = next(g for g in groups if mode_row in _children(g))
        self.assertEqual(first.get_title(), "")

    def test_rows_follow_the_catalog(self):
        keys = [k for group in SETTINGS_MAP[SettingsCategory.TYPING].values() for k in group]
        self.assertEqual([k for k in self.page.rows if k in keys], keys)


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkQuickPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler()
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)

    def shown(self):
        return self.window.stack.get_visible_child_name()

    def test_rows_follow_the_catalog(self):
        keys = [k for group in SETTINGS_MAP[SettingsCategory.QUICK].values() for k in group]
        self.assertEqual(list(self.window.quick.rows), keys)

    def test_settings_open_on_the_page_that_has_them(self):
        for key, page in (
            ("W2U", "quick"),
            ("BracketTransform", "quick"),
            ("ShortFinals", "quick"),
            ("DoubleSpaceToPeriod", "quick"),
            ("AutoCapitalizeAfterPunctuation", "quick"),
            ("CapitalizeStartOfText", "quick"),
            ("LockWordModifier", "advanced"),
        ):
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.shown(), page, key)

    def test_the_keys_to_try_end_the_hint_on_a_line_of_their_own(self):
        quick, advanced = self.window.quick, self.window.advanced
        self.assertEqual(
            advanced.rows["LockWordModifier"].get_subtitle(),
            "Tap the key alone to keep the word as shown, with no restore or macro."
            "\ntunx, Ctrl → tũn    virus, Ctrl → víu",
        )
        row = advanced.rows["AutoNonVnRestore"]
        self.assertEqual(row.get_subtitle(), "Typing google still gives google, not gôgle.")
        self.dbus.values["InputMethod"] = "VNI"
        advanced.refresh_status()
        self.assertEqual(row.get_subtitle(), "Typing iphone17 still gives iphone17, not iphoné7.")
        self.dbus.values["InputMethod"] = "Telex"
        self.assertTrue(quick.rows["W2U"].get_subtitle().endswith("\nnhw → như"))
        row = quick.rows["CapitalizeStartOfText"]
        row.more_button.emit("clicked")
        self.assertIn("Not in address bars", row.get_subtitle().split("\n")[0])
        self.assertTrue(row.get_subtitle().endswith("\nxin → Xin"))
        self.dbus.values["InputMethod"] = "VNI"
        quick.refresh_status()
        # The rest of the hint, once asked for, stays while the keys follow the input method.
        self.assertIn("Not in address bars", row.get_subtitle().split("\n")[0])
        row = quick.rows["AutoCapitalizeAfterPunctuation"]
        self.assertTrue(row.get_subtitle().endswith("\nban. to6i → ban. Tôi"))
        advanced.refresh_status()
        self.assertTrue(
            advanced.rows["RetoneSelection"].get_subtitle().endswith("\nnhanh + 1 → nhánh")
        )
        self.assertTrue(
            advanced.rows["LockWordModifier"].get_subtitle().endswith("\ntun4, Ctrl → tũn")
        )

    def test_savings_follow_the_switches_and_the_input_method(self):
        quick = self.window.quick
        row = quick.rows["ShortFinals"]
        self.assertIn("1%", quick.savings_note.get_title())
        row.set_active(True)
        self.assertIn("4%", quick.savings_note.get_title())
        self.assertIn("3%", row.get_subtitle())
        self.assertIn("khoog", row.get_subtitle())
        self.dbus.values["InputMethod"] = "VNI"
        quick.refresh_status()
        self.assertIn("3%", row.get_subtitle())
        self.assertTrue(row.get_subtitle().endswith("\nkho6g → không    ah → anh"))
        self.assertIn("in full", quick.short_typing_group.get_description())
        self.dbus.values["InputMethod"] = "Telex + VNI"
        quick.refresh_status()
        self.assertFalse(quick.savings_group.get_visible())
        self.assertNotIn("%", row.get_subtitle())
        self.assertIn("choose Telex or VNI", quick.short_typing_group.get_description())
        self.assertTrue(row.get_visible() and row.get_sensitive())

    def test_short_typing_is_left_out_for_an_older_fcitx5(self):
        other = window.Window(None, OlderFcitx(missing=SHORT_TYPING_KEYS))
        self.addCleanup(other.destroy)
        self.assertFalse(other.quick.short_typing_group.get_visible())
        self.assertIn("1%", other.quick.savings_note.get_title())

    def test_the_macros_share_the_quick_typing_page(self):
        self.assertIs(self.window.macros.page, self.window.quick.page)
        self.window.show_page("macros")
        self.assertEqual(self.shown(), "quick")

    def test_searching_macros_finds_them_on_quick_typing(self):
        found = search.find(self.window.search_pages, "macro")
        self.assertTrue(found)
        self.assertEqual(found[0][2], "quick")

    def test_a_change_made_elsewhere_shows(self):
        key = "AutoCapitalizeAfterPunctuation"
        on = self.window.quick.rows[key].get_active()
        self.dbus.values[key] = str(not on)
        self.window._refresh_statuses()
        self.assertEqual(self.window.quick.rows[key].get_active(), not on)


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkLocksTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)

    def window(self, values):
        w = window.Window(None, FakeDBusHandler(values))
        self.addCleanup(w.destroy)
        w.present()
        return w

    @staticmethod
    def page_with(w, key):
        pages = (w.typing, w.advanced, w.macros)
        return next(p for p in pages if p.control_for(key) is not None)

    @staticmethod
    def shown(w, page, key):
        """A locked row is hidden."""
        return page.control_for(key).get_visible()

    def test_every_locked_setting_is_out_of_the_way_and_opens_what_unlocks_it(self):
        for values, _unlocked, keys in lock_groups():
            w = self.window(values)
            for key in keys:
                page = self.page_with(w, key)
                self.assertFalse(self.shown(w, page, key), key)
                self.assertTrue(w.open_setting(key), key)
                self.assertTrue(
                    settle_until(lambda: focused_in(w, page.control_for(unlocker(key)))), key
                )

    def test_every_setting_shows_and_opens_itself_when_unlocked(self):
        for _locked, values, keys in lock_groups():
            w = self.window(values)
            for key in keys:
                page = self.page_with(w, key)
                self.assertTrue(self.shown(w, page, key), key)
                self.assertTrue(w.open_setting(key), key)
                self.assertTrue(settle_until(lambda: w.get_focus() is page.control_for(key)), key)

    def test_a_search_result_for_a_locked_setting_opens_what_unlocks_it(self):
        for values, _unlocked, keys in lock_groups():
            w = self.window(values)
            for key in keys:
                page = self.page_with(w, key)
                w.search_entry.set_text(page.control_for(key).get_title())
                w._on_search(w.search_entry)
                index = 0
                while w.results.get_row_at_index(index).found[2] != key:
                    index += 1
                w.open_result(w.results.get_row_at_index(index))
                self.assertTrue(
                    settle_until(lambda: focused_in(w, page.control_for(unlocker(key)))), key
                )

    def test_a_controller_locks_and_unlocks_at_once(self):
        w = self.window({"EnableMacro": "True"})
        for controller, locked, switch in (
            (w.macros.switches["EnableMacro"], w.macros.formats["DateFormat"], True),
        ):
            self.assertTrue(locked.get_visible())
            controller.set_active(not switch)
            self.assertFalse(locked.get_visible())
            controller.set_active(switch)
            self.assertTrue(locked.get_visible())

    def test_locks_follow_undo_and_the_defaults(self):
        w = self.window({"EnableMacro": "True"})
        w.macros.switches["EnableMacro"].set_active(False)
        self.assertFalse(w.macros.formats["DateFormat"].get_visible())
        w.undo()
        self.assertTrue(w.macros.formats["DateFormat"].get_visible())
        w.macros.switches["EnableMacro"].set_active(False)
        w.restore_defaults()
        self.assertTrue(w.macros.formats["DateFormat"].get_visible())

    def test_the_macro_locks_follow_undo(self):
        w = self.window({"EnableMacro": "True"})
        w.macros.switches["EnableMacro"].set_active(False)
        self.assertFalse(w.macros.formats["TimeFormat"].get_visible())
        w.undo()
        self.assertTrue(w.macros.formats["TimeFormat"].get_visible())


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkRestoreDefaultsTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)

    def test_teencode_per_app_is_cleared_and_undone(self):
        tables = {"teencode_apps": [{"App": "zalo"}]}
        fake = FakeDBusHandler(sub_configs={k: list(v) for k, v in tables.items()})
        w = window.Window(None, fake)
        self.addCleanup(w.destroy)
        w.restore_defaults()
        self.assertEqual(fake.sub_configs["teencode_apps"], [])
        w.undo()
        self.assertEqual(fake.sub_configs, {**fake.sub_configs, **tables})


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkStatusLinesTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)

    def window(self, fake):
        w = window.Window(None, fake)
        self.addCleanup(w.destroy)
        return w

    def test_each_page_says_why_it_is_not_in_use(self):
        fake = FakeDBusHandler(
            {"EnableDictionary": "False", "EnableCustomKeymap": "False", "EnableMacro": "False"}
        )
        w = self.window(fake)
        model = page_status.read(fake)
        for page, line in (
            (w.dictionary, page_status.dictionary_line),
            (w.keymap, page_status.keymap_line),
            (w.macros, page_status.macro_line),
        ):
            self.assertTrue(page.status.get_visible())
            self.assertEqual(page.status.get_title(), line(model))

    def test_a_line_goes_when_its_switch_is_turned_on(self):
        fake = FakeDBusHandler({"EnableMacro": "False"})
        w = self.window(fake)
        self.assertTrue(w.macros.status.get_visible())
        w.macros.switches["EnableMacro"].set_active(True)
        self.assertFalse(w.macros.status.get_visible())

    def test_a_setting_on_another_page_changes_the_line(self):
        fake = FakeDBusHandler({"EnableDictionary": "True", "AutoNonVnRestore": "True"})
        w = self.window(fake)
        self.assertFalse(w.dictionary.status.get_visible())
        w.advanced.rows["AutoNonVnRestore"].set_active(False)
        self.assertTrue(w.dictionary.status.get_visible())

    def test_the_switch_follows_a_change_from_the_tray(self):
        fake = FakeDBusHandler({"EnableMacro": "True", "EnableDictionary": "False"})
        w = self.window(fake)
        fake.values.update(EnableMacro="False", EnableDictionary="True")
        written = dict(fake.values)
        w._refresh_statuses()
        self.assertFalse(w.macros.switches["EnableMacro"].get_active())
        self.assertFalse(w.macros.formats["TimeFormat"].get_visible())
        self.assertTrue(w.dictionary.switch.get_active())
        self.assertEqual(fake.values, written)

    def test_a_tray_icon_kind_saved_outside_the_window_shows_its_rows(self):
        fake = FakeDBusHandler({"TrayIconKind": "Colour icon"})
        w = self.window(fake)
        self.assertFalse(w.advanced.rows["IconTheme"].get_visible())
        fake.values["TrayIconKind"] = "V / E"
        w._refresh_statuses()
        self.assertTrue(w.advanced.rows["IconTheme"].get_visible())
        self.assertFalse(w.advanced.rows["TrayIconSize"].get_visible())

    def test_guessing_saved_outside_the_window_shows_and_unlocks(self):
        fake = FakeDBusHandler({"GuessDiacritics": "False"})
        w = self.window(fake)
        fake.values["GuessDiacritics"] = "True"
        written = dict(fake.values)
        w._refresh_statuses()
        self.assertTrue(w.advanced.rows["GuessDiacritics"].get_active())
        self.assertEqual(fake.values, written)

    def test_fixing_is_one_switch(self):
        w = self.window(FakeDBusHandler())
        for key in ("GuessFixStrength", "WideFixing"):
            self.assertNotIn(key, w.typing.rows)
            self.assertNotIn(key, w.advanced.rows)

    def test_the_custom_note_needs_keys_as_in_the_qt_window(self):
        fake = FakeDBusHandler({"InputMethod": "Custom"})
        w = self.window(fake)
        self.assertTrue(w.typing.custom_note.get_visible())
        fake.values["EnableCustomKeymap"] = "True"
        fake.sub_configs["custom_keymap"] = [{"Key": "q", "Value": "XoaDauThanh"}]
        w._refresh_statuses()
        self.assertFalse(w.typing.custom_note.get_visible())

    def test_the_convert_page_says_fcitx5_is_older(self):
        self.assertTrue(self.window(OlderFcitx()).convert.older_note.get_visible())
        self.assertFalse(self.window(FakeDBusHandler()).convert.older_note.get_visible())
        w = self.window(OlderFcitx(missing=("ModeMenuKey",)))
        self.assertTrue(w.per_app.older_note.get_visible())
        self.assertFalse(w.convert.older_note.get_visible())

    def test_no_empty_frame_tops_a_page_when_fcitx5_is_current(self):
        def group(page):
            return page.older_note.get_ancestor(Adw.PreferencesGroup)

        w = self.window(FakeDBusHandler())
        for page in (w.typing, w.advanced):
            self.assertFalse(group(page).get_visible())
        self.assertTrue(group(self.window(OlderFcitx()).convert).get_visible())

    def test_the_retone_note_follows_the_charset(self):
        fake = FakeDBusHandler({"RetoneSelection": "True", "OutputCharset": "Unicode"})
        w = self.window(fake)
        self.assertIn("RetoneSelection", w.advanced.rows)
        self.assertNotIn("RetoneSelection", w.typing.rows)
        row = w.advanced.rows["OutputCharset"]
        self.assertFalse(w.advanced.retone_note.get_visible())
        row.set_selected(row.values.index("VIQR"))
        self.assertTrue(w.advanced.retone_note.get_visible())
        w.advanced.rows["RetoneSelection"].set_active(False)
        self.assertFalse(w.advanced.retone_note.get_visible())

    def test_retyping_after_a_switch_has_no_row(self):
        w = self.window(FakeDBusHandler())
        self.assertFalse(w.open_setting("RetypeAfterSwitch"))

    def test_the_lines_hide_without_fcitx5(self):
        fake = Restarting({"EnableMacro": "False"})
        w = self.window(fake)
        self.assertTrue(w.macros.status.get_visible())
        fake.down = True
        w._refresh_statuses()
        self.assertFalse(w.macros.status.get_visible())

    def test_the_typing_rows_follow_a_change_from_the_tray(self):
        fake = FakeDBusHandler({"AutoNonVnRestore": "True", "OutputCharset": "Unicode"})
        w = self.window(fake)
        fake.values.update(AutoNonVnRestore="False", OutputCharset="VIQR")
        written = dict(fake.values)
        w._refresh_statuses()
        self.assertFalse(w.advanced.rows["AutoNonVnRestore"].get_active())
        row = w.advanced.rows["OutputCharset"]
        self.assertEqual(row.values[row.get_selected()], "VIQR")
        self.assertEqual(fake.values, written)

    def test_a_status_line_is_not_a_search_result(self):
        fake = FakeDBusHandler({"EnableMacro": "False"})
        w = self.window(fake)
        title = w.macros.status.get_title()
        w.search_entry.set_text(title)
        w._on_search(w.search_entry)
        self.assertFalse(hasattr(w.results.get_row_at_index(0), "found"))


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkUndoTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler(
            {"AutoNonVnRestore": "True"},
            sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô"}]},
        )
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)

    def undo(self):
        self.assertTrue(self.window.toast.get_button_label())
        self.window.toast.emit("button-clicked")

    def test_a_fix_with_undo_stays_until_closed(self):
        self.window.show_check_message("Fixed.", lambda: True)
        self.assertEqual(self.window.toast.get_timeout(), 0)
        self.window.show_check_message("Paste it.", None)
        self.assertEqual(self.window.toast.get_timeout(), 5)

    def test_undo_puts_a_setting_back_and_shows_it(self):
        self.window.advanced.rows["AutoNonVnRestore"].set_active(False)
        self.assertEqual(self.dbus.values["AutoNonVnRestore"], "False")
        self.undo()
        self.assertEqual(self.dbus.values["AutoNonVnRestore"], "True")
        self.assertTrue(self.window.advanced.rows["AutoNonVnRestore"].get_active())
        self.assertIsNone(self.window.toast.get_button_label())

    def test_undo_brings_back_a_removed_macro(self):
        self.window.macros._remove("kg")
        self.assertEqual(self.dbus.sub_configs["ngosen-macro"], [])
        self.undo()
        self.assertEqual(self.dbus.sub_configs["ngosen-macro"], [{"Key": "kg", "Value": "khô"}])
        self.assertEqual([e["Key"] for e in self.window.macros.table.entries], ["kg"])

    def test_undo_stays_on_the_tab_shown(self):
        self.window.show_page("dictionary")
        self.window.macros._remove("kg")
        self.undo()
        self.assertEqual(self.window.stack.get_visible_child_name(), "lists")
        self.assertEqual(self.window.tabs["dictionary"].get_visible_child_name(), "dictionary")
        self.assertIn("typing", [name for name, _w in self.window.search_pages])

    def test_undo_stays_on_the_convert_tab(self):
        self.window.show_page("convert")
        before = self.dbus.values["ConvertKey"]
        self.assertEqual(before, "")
        self.window.convert.hotkeys["ConvertKey"].emit("recorded", "Control+Shift+F9")
        self.assertEqual(self.dbus.values["ConvertKey"], {"0": "Control+Shift+F9"})
        self.undo()
        self.assertEqual(self.dbus.values["ConvertKey"], before)
        self.assertEqual(self.window.convert.hotkeys["ConvertKey"].key, "")
        self.assertEqual(self.window.stack.get_visible_child_name(), "convert")

    def test_undo_keeps_what_fcitx5_remembered_since_the_window_opened(self):
        kate = [{"App": "kate", "Mode": "3"}]
        self.dbus.sub_configs["app_rules"] = kate
        self.window.advanced.rows["AutoNonVnRestore"].set_active(False)
        self.dbus.sub_configs["vim_apps"] = [{"App": "konsole"}]
        self.undo()
        self.assertEqual(self.dbus.sub_configs["app_rules"], kate)
        self.assertEqual(self.dbus.sub_configs["vim_apps"], [{"App": "konsole"}])
        self.window.macros._remove("kg")
        self.undo()
        self.assertEqual(self.dbus.sub_configs["app_rules"], kate)

    def test_no_undo_when_fcitx5_could_not_be_read(self):
        with mock.patch.object(window.settings_snapshot, "take", return_value=None):
            self.window.advanced.rows["AutoNonVnRestore"].set_active(False)
        self.assertIsNone(self.window.toast.get_button_label())


class RefusesAppRules(FakeDBusHandler):
    def set_sub_config_list(self, path, root_key, data_list):
        return path != "app_rules" and super().set_sub_config_list(path, root_key, data_list)


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkDefaultsTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        self.local = isolate(self)
        self.dbus = self.fcitx()
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)

    def fcitx(self, cls=FakeDBusHandler):
        return cls(
            {"AutoNonVnRestore": "False", "EnableCustomKeymap": "True"},
            sub_configs={
                "ngosen-macro": [{"Key": "kg", "Value": "khô"}],
                "custom_keymap": [{"Key": "s", "Value": "DauSac"}],
                "app_rules": [{"App": "firefox", "Mode": "5"}],
                "app_switches": [{"App": "kate", "Vietnamese": "False"}],
            },
        )

    def changed(self):
        lists = ("ngosen-macro", "custom_keymap", "app_rules", "app_switches")
        return (
            self.dbus.values["AutoNonVnRestore"],
            self.dbus.values["EnableCustomKeymap"],
            [len(self.dbus.sub_configs[k]) for k in lists],
        )

    def local_words(self):
        with open(self.local, encoding="utf-8") as f:
            return sorted(f.read().split())

    def test_defaults_clear_everything_and_undo_brings_it_back(self):
        self.window.dictionary.word_row.set_text("ngosen")
        self.window.dictionary.add_button.emit("clicked")
        self.window.restore_defaults()
        self.assertEqual(self.changed(), ("True", "False", [0, 0, 0, 0]))
        self.assertFalse(os.path.exists(self.local))
        self.assertTrue(self.window.advanced.rows["AutoNonVnRestore"].get_active())
        self.assertEqual(self.window.macros.table.entries, [])
        self.assertEqual(window_display.toast_text(self.window.toast), "Defaults restored.")
        self.assertEqual(self.window.toast.get_timeout(), 0)
        self.window.toast.emit("button-clicked")
        self.assertEqual(self.changed(), ("False", "True", [1, 1, 1, 1]))
        self.assertEqual(self.local_words(), ["hello", "ngosen", "world"])

    def test_the_dialog_says_the_toggle_key_goes_back_to_ctrl_shift(self):
        self.assertNotIn("Ctrl+Shift", self.window.confirm_defaults().get_body())
        self.window.model.set("ToggleKey", {"0": "Control+space"})
        self.assertIn("goes back to Ctrl+Shift", self.window.confirm_defaults().get_body())

    def test_only_confirming_the_dialog_restores(self):
        dialog = self.window.confirm_defaults()
        dialog.emit("response", "cancel")
        self.assertEqual(self.changed(), ("False", "True", [1, 1, 1, 1]))
        dialog = self.window.confirm_defaults()
        dialog.emit("response", "reset")
        self.assertEqual(self.changed(), ("True", "False", [0, 0, 0, 0]))

    def test_a_dictionary_read_in_part_is_left_as_it_is(self):
        os.makedirs(os.path.dirname(self.local), exist_ok=True)
        with open(self.local, "wb") as f:
            f.write(b"ok\n\xff\n")
        self.window.restore_defaults()
        with open(self.local, "rb") as f:
            self.assertEqual(f.read(), b"ok\n\xff\n")
        self.assertEqual(self.window.toast.get_timeout(), 0)

    def test_undo_brings_back_what_fcitx5_remembered_after_the_window_opened(self):
        self.dbus.sub_configs["app_rules"].append({"App": "kate", "Mode": "3"})
        self.window.restore_defaults()
        self.window.toast.emit("button-clicked")
        self.assertEqual(len(self.dbus.sub_configs["app_rules"]), 2)

    def test_nothing_is_reset_when_it_could_not_be_undone(self):
        with mock.patch.object(window.settings_snapshot, "take", return_value=None):
            self.window.restore_defaults()
        self.assertEqual(self.changed(), ("False", "True", [1, 1, 1, 1]))
        self.assertIsNone(self.window.toast.get_button_label())

    def test_a_partial_reset_says_so_and_can_be_undone(self):
        self.dbus = self.fcitx(RefusesAppRules)
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)
        self.window.restore_defaults()
        self.assertEqual(self.changed(), ("True", "False", [0, 0, 1, 0]))
        self.assertTrue(self.window.advanced.rows["AutoNonVnRestore"].get_active())
        self.assertEqual(self.window.toast.get_timeout(), 0)
        self.window.toast.emit("button-clicked")
        self.assertEqual(self.changed(), ("False", "True", [1, 1, 1, 1]))


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkBackupTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.path = os.path.join(os.environ["XDG_DATA_HOME"], "b.json")
        self.dbus = FakeDBusHandler(
            {"AutoNonVnRestore": "True"},
            sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô"}]},
        )
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)

    def test_restoring_a_backup_puts_it_back_and_can_be_undone(self):
        self.window.export_backup(self.path)
        self.assertTrue(window_display.toast_text(self.window.toast).startswith("Backed up to "))
        self.window.advanced.rows["AutoNonVnRestore"].set_active(False)
        self.window.macros._remove("kg")
        self.window.restore_backup(self.path)
        self.assertEqual(window_display.toast_text(self.window.toast), "Restored from b.json.")
        self.assertEqual(self.dbus.values["AutoNonVnRestore"], "True")
        self.assertTrue(self.window.advanced.rows["AutoNonVnRestore"].get_active())
        self.assertEqual([e["Key"] for e in self.window.macros.table.entries], ["kg"])
        self.window.toast.emit("button-clicked")
        self.assertEqual(self.dbus.values["AutoNonVnRestore"], "False")
        self.assertEqual(self.dbus.sub_configs["ngosen-macro"], [])

    def test_a_backup_with_scopes_waits_for_a_restart_when_the_running_engine_drops_them(self):
        rows = [{"Key": "who", "Value": "WHO", "Scope": "English"}]
        with open(self.path, "w", encoding="utf-8") as f:
            json.dump({"config": {"AutoNonVnRestore": "False"}, "macros": rows}, f)
        before = [dict(row) for row in self.dbus.sub_configs["ngosen-macro"]]
        self.dbus.symbols_scoped = False
        self.window.restore_backup(self.path)
        self.assertEqual(window_display.toast_text(self.window.toast), macros.older_engine_text())
        self.assertEqual(self.dbus.sub_configs["ngosen-macro"], before)
        self.assertNotEqual(self.dbus.values.get("AutoNonVnRestore"), "False")

        # Without the table there is no telling which engine runs.
        self.dbus.failing_tables = {"ngosen-macro"}
        self.window.restore_backup(self.path)
        self.assertEqual(window_display.toast_text(self.window.toast), macros.read_failed_text())

    def test_undoing_a_restore_brings_back_the_abbreviations_turned_off(self):
        dbus = ChatEngine(kept=["ko"])
        win = window.Window(None, dbus)
        self.addCleanup(win.destroy)
        win.export_backup(self.path)
        dbus.kept = {"ae"}
        win.restore_backup(self.path)
        self.assertEqual(dbus.kept, {"ko"})
        win.toast.emit("button-clicked")
        self.assertEqual(dbus.kept, {"ae"})

    def test_a_file_that_is_not_a_backup_changes_nothing(self):
        with open(self.path, "w") as f:
            f.write("[]")
        self.window.restore_backup(self.path)
        self.assertTrue(
            window_display.toast_text(self.window.toast).startswith("Failed to open backup file:")
        )
        self.assertEqual(self.dbus.sub_configs["ngosen-macro"], [{"Key": "kg", "Value": "khô"}])

    def test_a_backup_that_cannot_be_written_says_so(self):
        self.window.export_backup(os.path.join(self.path, "missing", "b.json"))
        self.assertTrue(
            window_display.toast_text(self.window.toast).startswith("Failed to export backup:")
        )

    def test_the_menu_offers_backup_and_restore(self):
        for name in ("backup", "restore-backup", "restore-defaults"):
            self.assertIsNotNone(self.window.lookup_action(name), name)

    def test_a_cancelled_file_dialog_does_nothing(self):
        def cancelled(_result):
            raise GLib.Error("dismissed")

        use = mock.Mock()
        self.window._on_file(None, None, cancelled, use)
        use.assert_not_called()
        picked = mock.Mock(get_path=mock.Mock(return_value=self.path))
        self.window._on_file(None, None, lambda _r: picked, use)
        use.assert_called_once_with(self.path)


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkCheckPageTest(unittest.TestCase):
    NO_IM = {"XDG_SESSION_TYPE": "x11", "XDG_CURRENT_DESKTOP": "XFCE"}

    def setUp(self):
        Adw.init()
        # The fcitx5 and IBus of the machine running the tests must not add a row; its fcitx5 also
        # aborts when run with HOME cleared below.
        machine = {"runs_replaced_addon": False, "ibus_owns_session": False, "_fcitx_version": ""}
        for name, value in machine.items():
            patcher = mock.patch.object(system_check, name, return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        # The login setup of the machine running the tests must not add a row.
        steam = mock.patch.object(steam_launcher, "state", return_value=steam_launcher.MISSING)
        steam.start()
        self.addCleanup(steam.stop)
        answers = {"starts_at_login": True, "saved_environment": {}, "has_im_config": False}
        for name, value in answers.items():
            patcher = mock.patch.object(session_setup, name, return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        env = mock.patch.dict(os.environ, self.NO_IM, clear=True)
        env.start()
        self.addCleanup(env.stop)
        self.dbus = FakeDBusHandler()
        self.toasts = []
        self.counts = []
        self.check = check_page.CheckPage(
            self.dbus,
            "1.4.2",
            lambda text, undo: self.toasts.append((text, undo)),
            self.counts.append,
        )

    def test_a_step_with_a_button_also_says_how_to_do_it_by_hand(self):
        title = "Ngó Sen is not in the fcitx5 input method list"
        self.dbus.group = ("Default", "us", [("keyboard-us", "")])
        self.check.run()
        row = self.row(title)
        self.assertIn("Fcitx 5 Configuration", row.get_subtitle())
        self.assertEqual(row.button.get_label(), "Add Ngó Sen")
        row.copy_button.emit("clicked")
        self.assertEqual(self.clipboard(), "fcitx5-configtool")

    def test_a_step_left_by_a_new_login_shows_as_failed(self):
        state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, state)
        boot = os.path.join(state, "boot_id")
        with open(boot, "w", encoding="ascii") as f:
            f.write("b\n")
        os.environ.update(XDG_STATE_HOME=state, XDG_SESSION_ID="2")
        for name in ("has_im_config", "xinputrc_runs_fcitx5"):
            patcher = mock.patch.object(session_setup, name, return_value=True)
            patcher.start()
            self.addCleanup(patcher.stop)
        with mock.patch.object(login_waits, "BOOT_ID", boot):
            self.check.run()
            first = [f.level for f in self.check.found if f.waiting]
            os.environ["XDG_SESSION_ID"] = "3"
            self.check.run()
        self.assertEqual(first, [system_check.WARN])
        self.assertEqual([f.level for f in self.check.found if f.waiting], [system_check.FAIL])

    def test_copy_icon_is_in_adwaita(self):
        theme = Gtk.IconTheme()
        theme.set_theme_name("Adwaita")
        self.assertTrue(theme.has_icon("edit-copy-symbolic"))

    def test_every_result_icon_is_in_adwaita(self):
        # GNOME's own theme: a name it lacks draws as a broken image there, while Breeze may have it.
        theme = Gtk.IconTheme()
        theme.set_theme_name("Adwaita")
        for icon, _css in check_page.ICONS.values():
            self.assertTrue(theme.has_icon(icon), icon)

    def clipboard(self):
        text = []
        clipboard = Gdk.Display.get_default().get_clipboard()
        clipboard.read_text_async(None, lambda c, result: text.append(c.read_text_finish(result)))
        GLib.timeout_add_seconds(5, lambda: text.append(None))
        while not text:
            GLib.MainContext.default().iteration(True)
        return text[0] or ""

    def levels(self):
        return [row.level for row in self.check.rows]

    def settle(self):
        while self.check.fixes.busy:
            GLib.MainContext.default().iteration(True)

    def row(self, title):
        return next(row for row in self.check.rows if row.get_title() == title)

    def test_a_tip_keeps_the_machine_ready_and_has_its_own_button(self):
        tip = system_check.Finding(
            system_check.TIP, "tip", "", system_check.ENABLE_FORWARD_KEYS, "cmd"
        )
        with mock.patch.object(system_check, "steps", return_value=[tip]):
            self.check.run()
        self.assertEqual(self.counts[-1], 0)
        self.assertEqual(self.check.heading.get_text(), "This machine is ready")
        self.assertIsNotNone(self.check.rows[0].button)
        self.assertEqual(self.check.fixes.fixable(self.check.findings), [])

    def test_lists_every_step_and_apps_and_copies_them(self):
        self.assertEqual(self.levels()[:2], [system_check.OK, system_check.OK])
        self.assertIn(system_check.FAIL, self.levels())
        self.assertEqual(self.counts[-1], 3)
        self.assertEqual([r.get_title() for r in self.check.app_rows], ["kate"])
        fixed = dict(
            self.NO_IM, GTK_IM_MODULE="fcitx", QT_IM_MODULE="fcitx", XMODIFIERS="@im=fcitx"
        )
        old = self.check.rows
        with mock.patch.dict(os.environ, fixed, clear=True):
            self.check.run()
        self.assertNotIn(system_check.FAIL, self.levels())
        self.assertEqual(self.counts[-1], 0)
        self.assertEqual(self.check.heading.get_text(), "This machine is ready")
        self.assertEqual([row.get_parent() for row in old], [None] * len(old))
        self.check.run()
        self.check.copy_btn.emit("clicked")
        self.assertIn("[X] GTK apps have no input method", self.clipboard())
        self.assertEqual(self.toasts[-1][0], "Copied the result.")

    def test_adding_ngosen_fixes_the_step_and_can_be_undone(self):
        self.dbus.group = ("Default", "us", [("keyboard-us", "")])
        self.check.run()
        title = "Ngó Sen is not in the fcitx5 input method list"
        self.row(title).button.emit("clicked")
        self.assertEqual(self.check.heading.get_text(), "Fixing…")
        self.settle()
        self.assertEqual(self.dbus.input_method_names(), ["ngosen"])
        self.assertNotIn(title, [row.get_title() for row in self.check.rows])
        text, undo = self.toasts[-1]
        self.assertEqual(text, "Added Ngó Sen to the input method list.")
        undo()
        self.assertEqual(self.dbus.input_method_names(), ["keyboard-us"])
        self.assertIn(title, [row.get_title() for row in self.check.rows])

    def test_a_failed_fix_offers_its_command(self):
        self.dbus.group = ("Default", "us", [("keyboard-us", "")])
        self.dbus.set_input_method_group = lambda *args: False
        self.check.run()
        title = "Ngó Sen is not in the fcitx5 input method list"
        self.row(title).button.emit("clicked")
        self.settle()
        button = self.row(title).button
        self.assertEqual(button.get_label(), "Copy command")
        self.assertEqual(self.toasts, [])
        button.emit("clicked")
        self.assertEqual(self.clipboard(), "fcitx5-configtool")

    def test_messaging_copies_the_result_and_opens_the_chat(self):
        Gdk.Display.get_default().get_clipboard().set("")
        with mock.patch.object(check_page, "open_uri") as open_uri:
            self.check.message_btn.emit("clicked")
        self.assertEqual(open_uri.call_args[0][1], MESSENGER_URL)
        self.assertIn("Ngó Sen 1.4.2", self.clipboard())
        self.assertIn("Paste", self.toasts[-1][0])

    def test_reporting_opens_an_issue_with_the_result(self):
        with mock.patch.object(check_page, "open_uri") as open_uri:
            self.check.report_btn.emit("clicked")
        self.assertIn("1.4.2", unquote(open_uri.call_args[0][1]))

    def show_repo(self, state):
        with mock.patch.object(update_repo, "state", return_value=state):
            self.check.run()
        return self.check.version.get_text()

    def test_repository_line_says_new_versions_come_with_updates(self):
        self.assertIn("repository on", self.show_repo(update_repo.ON))
        self.assertFalse(self.check.version_link.get_visible())

    def test_missing_repository_links_how_to_get_new_versions(self):
        from core.brand import UPDATE_GUIDE_URL

        before = self.counts[-1]
        self.assertIn("does not have the Ngó Sen repository", self.show_repo(update_repo.OFF))
        self.assertEqual(self.counts[-1], before)
        self.assertTrue(self.check.version_link.get_visible())
        with mock.patch.object(check_page, "open_uri") as open_uri:
            self.check.version_link.emit("activate-link", UPDATE_GUIDE_URL)
        self.assertEqual(open_uri.call_args[0][1], UPDATE_GUIDE_URL)
        self.assertIn(UPDATE_GUIDE_URL, self.check.version_link.get_label())

    def test_unknown_repository_shows_only_the_version(self):
        self.assertEqual(self.show_repo(update_repo.NONE), "Ngó Sen 1.4.2")
        self.assertFalse(self.check.version_link.get_visible())

    def test_user_answers_when_the_app_hides_its_text(self):
        test = typing_log.AppTest(path="log", program="edge", frontend="xim")
        with mock.patch.object(typing_log, "read_latest", return_value=test):
            self.check.read_typing_log()
        self.assertTrue(self.check.wrong_btn.get_visible())
        self.assertIn("edge (xim)", self.check.app_result.get_text())
        self.check.wrong_btn.emit("clicked")
        self.assertFalse(self.check.wrong_btn.get_visible())
        self.assertIn("result: wrong", self.check.report_text())

    def test_opens_on_the_check_page_first_and_for_an_undone_step(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = os.path.join(folder.name, "reminders.json")
        win = window.Window(None, FakeDBusHandler())
        self.addCleanup(win.destroy)
        win.open_check_if_due(path)
        self.assertEqual(win.stack.get_visible_child_name(), "check")
        win.show_page("typing")
        win.open_check_if_due(path)
        self.assertEqual(win.stack.get_visible_child_name(), "typing")

    def test_a_page_launch_or_a_launch_into_the_open_window_does_not_count(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = os.path.join(folder.name, "reminders.json")
        win = window.Window(None, FakeDBusHandler())
        self.addCleanup(win.destroy)
        with mock.patch("core.check_reminder.state_file", return_value=path):
            win.start_on("typing")
            win.start_on(None, opened=False)
            self.assertFalse(os.path.exists(path))
            self.assertEqual(win.stack.get_visible_child_name(), "typing")
            win.start_on(None)
        self.assertEqual(win.stack.get_visible_child_name(), "check")

    def test_after_install_it_lands_on_the_check_page_even_in_the_open_window(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = os.path.join(folder.name, "reminders.json")
        win = window.Window(None, FakeDBusHandler())
        self.addCleanup(win.destroy)
        shown = []
        with mock.patch("core.check_reminder.state_file", return_value=path):
            for opened, after_install in ((True, True), (True, True), (False, True), (True, False)):
                win.show_page("typing")
                win.start_on(None, opened, after_install)
                shown.append(win.stack.get_visible_child_name())
        self.assertEqual(shown, ["check", "check", "check", "typing"])

    def test_window_counts_steps_left_and_checks_again_on_opening(self):
        win = window.Window(None, FakeDBusHandler())
        self.addCleanup(win.destroy)
        self.assertEqual(win.badge.get_text(), "3")
        self.assertTrue(win.badge.get_visible())
        with mock.patch.object(win.check, "run") as run:
            win.show_page("check")
        run.assert_called_once()


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkSearchTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.window = window.Window(None, FakeDBusHandler())
        self.addCleanup(self.window.destroy)

    def search(self, text):
        self.window.search_entry.set_text(text)
        self.window._on_search(self.window.search_entry)
        return [r for r in _children(self.window.results) if hasattr(r, "found")]

    def test_a_folded_group_comes_after_its_settings_and_opens(self):
        results = self.search("charset")
        charset = self.window.advanced.rows["OutputCharset"]
        self.assertIs(results[0].found[0], charset)
        self.assertNotIn(
            self.window.advanced.folds["Mode and charset"], [r.found[0] for r in results]
        )
        self.window.open_result(results[0])
        self.assertTrue(settle_until(lambda: self.window.get_focus() is charset))
        self.assertTrue(self.window.advanced.folds["Mode and charset"].get_expanded())

    def test_a_group_that_opens_pages_is_found_and_opens(self):
        results = self.search("dictionary and keymap")
        self.assertTrue(results)
        self.window.open_result(results[0])
        fold = self.window.advanced.folds["Dictionary and keymap"]
        self.assertTrue(settle_until(fold.get_expanded))

    def test_the_window_switch_is_found_by_its_setting_name(self):
        results = self.search("settings window")
        self.assertIn("SettingsToolkit", [r.found[2] for r in results])

    def test_the_window_switch_is_still_found_by_what_it_shows(self):
        results = self.search("this window uses")
        self.assertEqual([r.found[2] for r in results].count("SettingsToolkit"), 1)

    def test_a_setting_named_like_its_group_is_still_found(self):
        charset = self.window.advanced.rows["OutputCharset"]
        # As in Vietnamese, where both are called Bảng mã.
        self.window.advanced.folds["Mode and charset"].set_title(charset.get_title())
        self.assertIn(charset, [r.found[0] for r in self.search(charset.get_title())])

    def test_a_found_setting_opens_on_its_page_with_the_focus(self):
        results = self.search("restore invalid")
        self.assertIn(self.window.advanced.rows["AutoNonVnRestore"], [r.found[0] for r in results])
        self.window.show_page("about")
        self.window.search_entry.emit("activate")
        self.assertEqual(self.window.stack.get_visible_child_name(), "advanced")
        self.assertIs(self.window.get_focus(), results[0].found[0])
        self.assertEqual(self.window.side_stack.get_visible_child_name(), "pages")

    def test_a_found_convert_hotkey_opens_with_its_key(self):
        row = self.window.convert.hotkeys["ConvertKey"].get_ancestor(Adw.ActionRow)
        results = [r for r in self.search(row.get_title()) if r.found[0] is row]
        self.assertEqual(results[0].found[1:], ("convert", "ConvertKey"))
        self.window.open_result(results[0])
        self.assertIs(self.window.get_focus(), self.window.convert.hotkeys["ConvertKey"])

    def test_guessing_settings_open_where_they_live(self):
        for key, page in (("GuessDiacritics", "advanced"), ("FixTypos", "typing")):
            self.window.show_page("about")
            self.assertTrue(self.window.open_setting(key), key)
            self.assertEqual(self.window.stack.get_visible_child_name(), page, key)

    def test_enter_right_after_typing_opens_what_was_typed(self):
        self.search("about")
        self.window.search_entry.set_text("restore invalid")
        self.window.search_entry.emit("activate")
        self.assertIs(self.window.get_focus(), self.window.advanced.rows["AutoNonVnRestore"])

    def test_a_tip_naming_a_setting_is_not_found(self):
        tip = next(t for t in whats_new_content.TIPS if "keep the word as typed" in t["text"])
        with mock.patch.object(window, "random_tip", return_value=tip):
            self.window = window.Window(None, FakeDBusHandler())
        self.addCleanup(self.window.destroy)
        results = self.search("keep the word as typed")
        found = [r.found[0] for r in results]
        self.assertIs(found[0], self.window.advanced.rows["LockWordModifier"])
        self.assertNotIn(self.window.typing.tip_row, found)

    def test_find_shows_the_sidebar_of_a_narrow_window(self):
        self.window.split.set_collapsed(True)
        self.window.show_page("about")
        self.window.focus_search()
        self.assertFalse(self.window.split.get_show_content())
        self.assertIs(
            self.window.get_focus().get_ancestor(Gtk.SearchEntry), self.window.search_entry
        )

    def test_tab_passes_the_sidebar_in_one_step(self):
        self.window.show_page("advanced")
        row = self.window.sidebar.get_selected_row()
        self.window.present()
        for direction in (Gtk.DirectionType.TAB_FORWARD, Gtk.DirectionType.TAB_BACKWARD):
            with self.subTest(direction=direction.value_nick):
                self.assertTrue(row.grab_focus())
                self.window.child_focus(direction)
                self.assertIsNone(self.window.sidebar.get_focus_child())
                self.assertIs(self.window.sidebar.get_selected_row(), row)

    def test_the_page_follows_the_arrow_keys_in_the_sidebar(self):
        self.window.show_page("typing")
        index = [name for name, *_rest in self.window.pages].index("quick")
        for collapsed in (False, True):
            with self.subTest(collapsed=collapsed):
                self.window.split.set_collapsed(collapsed)
                self.window.split.set_show_content(False)
                self.window.sidebar.select_row(self.window.sidebar.get_row_at_index(index))
                self.assertEqual(self.window.stack.get_visible_child_name(), "quick")
                self.assertEqual(self.window.content.get_title(), self.window.pages[index][1])
                self.assertFalse(collapsed and self.window.split.get_show_content())
                self.window.show_page("typing")

    def test_the_arrow_keys_check_the_machine_only_where_they_stop(self):
        sidebar = self.window.sidebar
        index = [name for name, _title, _icon in self.window.pages].index("check")
        row = sidebar.get_row_at_index(index)
        with mock.patch.object(self.window.check, "run") as run:
            sidebar.select_row(row)
            sidebar.select_row(sidebar.get_row_at_index(index + 1))
            settle_until(lambda: run.called, seconds=1)
            run.assert_not_called()
            sidebar.select_row(row)
            run.assert_not_called()
            settle_until(lambda: run.called)
            run.assert_called_once()

    def test_a_click_checks_the_machine_once_each_time(self):
        sidebar = self.window.sidebar
        names = [name for name, _title, _icon in self.window.pages]
        row = sidebar.get_row_at_index(names.index("check"))
        with mock.patch.object(self.window.check, "run") as run:
            for clicks in (1, 2):
                sidebar.select_row(row)
                sidebar.emit("row-activated", row)
                self.assertEqual(run.call_count, clicks)
            settle_until(lambda: run.call_count > 2, seconds=1)
            self.assertEqual(run.call_count, 2)

    def test_a_setting_in_a_tab_opens_that_tab(self):
        (result,) = self.search("custom keymap")
        self.window.open_result(result)
        self.assertEqual(self.window.stack.get_visible_child_name(), "lists")
        self.assertEqual(self.window.tabs["keymap"].get_visible_child_name(), "keymap")

    def test_the_users_own_entries_and_whats_new_are_not_settings(self):
        for page in (self.window.macros, self.window.keymap):
            page.list.set_filter_func(None)
            page.list.append(Adw.ActionRow(title="zzqq"))
        self.assertEqual(self.search("zzqq"), [])
        self.assertEqual(self.search("Cứu chữ"), [])

    def test_a_group_name_leads_to_its_first_setting(self):
        (result,) = self.search("short typing")
        self.window.show_page("about")
        self.window.open_result(result)
        self.assertEqual(self.window.stack.get_visible_child_name(), "quick")
        self.assertIs(self.window.get_focus(), self.window.quick.rows["ShortFinals"])

    def test_a_setting_comes_before_a_group_with_the_words(self):
        titles = [r.found[0].get_title() for r in self.search("macro")]
        self.assertIn("macro", titles[0].lower())

    def test_a_setting_is_found_by_its_choices_and_usual_names(self):
        w = self.window
        for query, row in (
            ("vni", w.typing.rows["InputMethod"]),
            ("tcvn3", w.advanced.rows["OutputCharset"]),
            ("spelling", w.advanced.rows["AutoNonVnRestore"]),
            ("preedit", w.advanced.rows["Mode"]),
            ("keymap", w.keymap.switch),
        ):
            self.assertIn(row, [r.found[0] for r in self.search(query)], query)
        # Most lists hold it, so it would find nearly every setting.
        self.assertNotIn(w.quick.rows["W2U"], [r.found[0] for r in self.search("disabled")])

    def test_a_setting_named_by_the_words_comes_before_one_with_such_a_choice(self):
        titles = [r.found[0].get_title() for r in self.search("unicode")]
        self.assertTrue(titles)
        self.assertEqual(self.search("macro")[0].found[0].setting_key, "EnableMacro")

    def test_nothing_found_says_so(self):
        self.assertEqual(self.search("no such setting"), [])
        self.assertEqual(self.window.side_stack.get_visible_child_name(), "results")
        self.assertIsNotNone(self.window.results.get_row_at_index(0))
        self.window.search_entry.emit("activate")
        self.assertEqual(self.window.stack.get_visible_child_name(), "typing")
        self.assertEqual(self.search(""), [])
        self.assertEqual(self.window.side_stack.get_visible_child_name(), "pages")


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkWhatsNewPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.window = window.Window(None, FakeDBusHandler())
        self.addCleanup(self.window.destroy)

    def setting_pages(self):
        w = self.window
        return (w.typing, w.quick, w.advanced, w.per_app, w.convert)

    def test_every_button_leads_somewhere_in_this_window(self):
        w = self.window
        buttons = [b for b in _children(w.whats_new.page) if hasattr(b, "target")]
        items = [*whats_new_content.FEATURES, *whats_new_content.TIPS]
        self.assertEqual(len(buttons), sum(item["target"] is not None for item in items))
        for button in buttons:
            kind, name = button.target
            w.show_page("whats-new")
            w.set_focus(None)
            button.emit("clicked")
            if kind == "setting":
                # A setting locked by default sends the user to the one that unlocks it.
                controls = [
                    p.control_for(key)
                    for p in self.setting_pages()
                    for key in {name, unlocker(name)}
                ]
                self.assertIn(w.get_focus(), [c for c in controls if c is not None], name)
            else:
                # The macros share the Quick typing page.
                shown = "quick" if name == "macros" else name
                self.assertEqual(w.stack.get_visible_child_name(), shown)

    def test_the_tips_come_before_earlier_versions(self):
        news = self.window.whats_new
        newest = whats_new_content.FEATURES[0]["version"]
        groups = [g for g in _children(news.page) if isinstance(g, Adw.PreferencesGroup)]
        self.assertEqual([g.get_title() for g in groups], [f"New in {newest}", "Tips", ""])
        self.assertFalse(news.earlier.get_expanded())
        rows = {r.get_title(): r for r in _children(news.page) if isinstance(r, Adw.ActionRow)}
        for feature in whats_new_content.FEATURES:
            version = feature["version"]
            folded = rows[feature["title"]].is_ancestor(news.earlier)
            self.assertEqual(folded, version != newest, feature["title"])
            if folded:
                self.assertTrue(rows[f"New in {version}"].is_ancestor(news.earlier))

    def test_an_example_shares_the_row_of_its_feature(self):
        w = window.Window(None, FakeDBusHandler())
        self.addCleanup(w.destroy)
        rows = [r for r in _children(w.whats_new.page) if isinstance(r, Adw.ActionRow)]
        titled = {r.get_title(): r for r in rows}
        examples = [f for f in whats_new_content.FEATURES if f["example"]]
        self.assertTrue(examples)
        for feature in examples:
            labels = [c for c in _children(titled[feature["title"]]) if isinstance(c, Gtk.Label)]
            self.assertIn(feature["example"], [label.get_text() for label in labels])
        self.assertEqual([r for r in rows if r.has_css_class("typed")], [])

    def test_a_button_keeps_its_label_on_few_lines(self):
        w = self.window
        w.set_default_size(900, 680)
        w.present()
        w.show_page("whats-new")
        w.whats_new.earlier.set_expanded(True)
        buttons = [b for b in _children(w.whats_new.page) if hasattr(b, "target")]
        context = GLib.MainContext.default()
        for _ in range(300):
            if all(b.get_width() > 0 for b in buttons):
                break
            context.iteration(False)
            time.sleep(0.01)
        if w.get_frame_clock().get_frame_counter() == 0 and not window_display.REQUIRED:
            self.skipTest("the window was never drawn, as on a locked desktop")
        for button in buttons:
            lines = button.get_child().get_layout().get_line_count()
            most = 1 if button.target[0] == "setting" else 2
            self.assertLessEqual(lines, most, button.get_label())

    def test_the_about_button_fits_its_label(self):
        w = window.Window(None, FakeDBusHandler())
        self.addCleanup(w.destroy)
        about = w.stack.get_child_by_name("about")
        buttons = [c for c in _children(about) if isinstance(c, Gtk.Button)]
        pills = [b for b in buttons if b.has_css_class("pill")]
        self.assertEqual([b.get_halign() for b in pills], [Gtk.Align.CENTER])

    def assert_scrolled_to(self, open_it, height=500):
        """open_it(window) focuses a row low on a page never shown; the page must scroll to it."""
        w = window.Window(None, FakeDBusHandler())
        self.addCleanup(w.destroy)
        w.set_default_size(900, height)
        w.present()
        row = open_it(w)
        adjustment = row.get_ancestor(Gtk.ScrolledWindow).get_vadjustment()
        context = GLib.MainContext.default()
        for _ in range(300):
            if adjustment.get_value() > 0:
                break
            context.iteration(False)
            time.sleep(0.01)
        if w.get_frame_clock().get_frame_counter() == 0 and not window_display.REQUIRED:
            self.skipTest("the window was never drawn, as on a locked desktop")
        self.assertGreater(adjustment.get_value(), 0)
        self.assertIs(w.get_focus(), row)

    def test_a_row_low_on_a_page_never_shown_is_scrolled_to(self):
        def open_setting(w):
            w.open_setting("SettingsToolkit")
            return w.advanced.control_for("SettingsToolkit")

        self.assert_scrolled_to(open_setting)

    def test_a_search_result_on_a_page_never_shown_is_scrolled_to(self):
        def open_found(w):
            result = Gtk.ListBoxRow()
            result.found = (w.advanced.control_for("SettingsToolkit"), "advanced", None)
            w.open_result(result)
            return result.found[0]

        self.assert_scrolled_to(open_found)

    def test_the_tips_are_scrolled_to_on_a_fresh_window(self):
        def open_tips(w):
            w.show_tips()
            return w.whats_new.tip_rows[0]

        # Low enough that the tips start out of sight after a release with few new features.
        self.assert_scrolled_to(open_tips, height=300)

    def test_open_setting_shows_the_page_and_focuses_the_button(self):
        self.assertTrue(self.window.open_setting("ModeMenuKey"))
        self.assertEqual(self.window.stack.get_visible_child_name(), "per-app")
        self.assertIs(self.window.get_focus(), self.window.per_app.hotkeys["ModeMenuKey"])

    def test_open_setting_reaches_the_macro_and_mode_settings(self):
        w = self.window
        for key, control, page in (
            ("EnableMacro", w.macros.switches["EnableMacro"], "quick"),
            ("TimeFormat", w.macros.formats["TimeFormat"], "quick"),
            ("ToggleScope", w.per_app.rows["ToggleScope"], "per-app"),
        ):
            self.assertTrue(w.open_setting(key), key)
            self.assertEqual(w.stack.get_visible_child_name(), page, key)
            self.assertIs(w.get_focus(), control, key)

    def test_the_tip_on_the_typing_page_opens_the_tips(self):
        self.window.typing.tip_row.emit("activated")
        self.assertEqual(self.window.stack.get_visible_child_name(), "whats-new")

    def test_the_backup_tip_points_at_the_menu(self):
        backup = whats_new_content.TIPS[-1]
        with mock.patch.object(window, "random_tip", return_value=backup):
            other = window.Window(None, FakeDBusHandler())
        self.addCleanup(other.destroy)
        shown = [other.typing.tip_row.get_title(), other.whats_new.tip_rows[-1].get_title()]
        for title in shown:
            self.assertIn("menu", title)
            self.assertNotIn("below", title)

    def test_without_fcitx5_the_lists_still_open(self):
        other = window.Window(None, NoFcitx())
        self.addCleanup(other.destroy)
        for name in ("dictionary", "keymap"):
            other.show_page(name)
            self.assertEqual(other.stack.get_visible_child_name(), "lists")

    def test_without_fcitx5_open_setting_does_nothing(self):
        other = window.Window(None, NoFcitx())
        self.addCleanup(other.destroy)
        self.assertFalse(other.open_setting("RetoneSelection"))


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class HotkeyButtonTest(unittest.TestCase):
    def setUp(self):
        self.button = HotkeyButton("F12")
        self.recorded = []
        self.button.connect("recorded", lambda _b, key: self.recorded.append(key))
        self.button.set_active(True)

    def press(self, keyval, state=0):
        self.assertTrue(self.button._on_press(None, keyval, 0, Gdk.ModifierType(state)))

    def release(self, keyval):
        self.button._on_release(None, keyval, 0, Gdk.ModifierType(0))

    def test_ctrl_shift_pressed_and_let_go_is_recorded(self):
        self.press(Gdk.KEY_Control_L)
        self.press(Gdk.KEY_Shift_L, Gdk.ModifierType.CONTROL_MASK)
        self.release(Gdk.KEY_Shift_L)
        self.assertEqual(self.recorded, ["Control+Shift_L"])
        self.assertFalse(self.button.get_active())

    def test_a_key_with_modifiers_is_recorded_as_fcitx5_names_it(self):
        self.press(Gdk.KEY_Shift_L)
        self.press(Gdk.KEY_ISO_Left_Tab, Gdk.ModifierType.SHIFT_MASK)
        self.assertEqual(self.recorded, ["Shift+Tab"])

    def test_escape_cancels_and_keeps_the_key(self):
        self.press(Gdk.KEY_Escape)
        self.assertEqual(self.recorded, [])
        self.assertFalse(self.button.get_active())
        self.assertEqual(self.button.key, "F12")


def shown_note(row):
    return row.get_title() if row.get_visible() else None


def _children(widget):
    child = widget.get_first_child()
    while child is not None:
        yield child
        yield from _children(child)
        child = child.get_next_sibling()


if __name__ == "__main__":
    unittest.main()
