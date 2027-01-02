# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The GTK per-app page: what it lists, adding an app, and changing one with Undo."""

import os
import shutil
import tempfile
import unittest
from unittest import mock

# isort: off
import window_display
from fake_fcitx import FakeDBusHandler
import ui_gtk

# isort: on

CAN_RUN = window_display.can_run(ui_gtk.available())

if CAN_RUN:
    from gi.repository import Adw, Gdk, Gtk
    from test_gtk_window import settle_until
    from ui_gtk import search, window

TABLES = {
    "app_rules": [{"App": "kate", "Mode": "0"}, {"App": "writer", "Mode": "5"}],
    "app_switches": [{"App": "kitty", "Vietnamese": "False"}],
    "teencode_apps": [{"App": "zalo"}, {"App": "discord"}],
    "vim_apps": [{"App": "kate"}],
}


def tables():
    return {name: [dict(row) for row in rows] for name, rows in TABLES.items()}


def children(widget):
    child = widget.get_first_child()
    while child is not None:
        yield child
        yield from children(child)
        child = child.get_next_sibling()


def _open(dialog):
    # libadwaita opens a dialog's sheet a few frames after mapping it and ignores a close before.
    return any(
        c.__gtype__.name in ("AdwFloatingSheet", "AdwBottomSheet") and c.get_property("open")
        for c in children(dialog)
    )


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkPerAppPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        tmp = tempfile.mkdtemp(prefix="ngosen-gtk-per-app-")
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        patcher = mock.patch.dict(
            os.environ,
            {
                "XDG_DATA_HOME": os.path.join(tmp, "data"),
                "XDG_CONFIG_HOME": os.path.join(tmp, "config"),
            },
        )
        patcher.start()
        self.addCleanup(patcher.stop)
        no_apps = mock.patch("core.app_names.data_dirs", return_value=[])
        no_apps.start()
        self.addCleanup(no_apps.stop)

    def older_ngosen(self, **options):
        """One that keeps Vim mode in a file only it writes."""
        conf = os.path.join(os.environ["XDG_CONFIG_HOME"], "fcitx5", "conf")
        os.makedirs(conf)
        with open(os.path.join(conf, "ngosen-vim-apps.conf"), "w", encoding="utf-8") as f:
            f.write("kate\n")
        absent = ("vim_apps", "latex_apps")
        return FakeDBusHandler(sub_configs=tables(), absent_tables=absent, **options)

    def window(self, fake, show=False):
        w = window.Window(None, fake)
        self.addCleanup(w.destroy)
        if show:
            w.present()
            w.show_page("per-app")
            settle_until()
        return w

    def messages(self, w):
        shown = []
        w.per_app.show_message = lambda text, undo: shown.append((text, undo))
        return shown

    def names(self, w):
        return [
            r.get_title() for r in children(w.per_app.apps_box) if isinstance(r, Adw.ExpanderRow)
        ]

    def focus_in(self, w, key):
        focus = w.get_focus()
        return focus is not None and focus.is_ancestor(w.per_app.app_rows[key])

    def offered(self, w):
        return [
            r
            for r in children(w.per_app.dialog)
            if isinstance(r, Adw.ActionRow) and r.get_activatable()
        ]

    def test_the_page_is_in_the_sidebar_after_advanced(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        names = [name for name, _title, _icon in w.pages]
        self.assertEqual(names[names.index("advanced") + 1], "per-app")
        w.show_page("per-app")
        self.assertFalse(w.back.get_visible())

    def test_the_dictionary_and_keymap_open_on_their_tab_and_go_back(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        for name in ("keymap", "dictionary"):
            w.advanced.links[name].activate()
            self.assertEqual(w.stack.get_visible_child_name(), "lists")
            self.assertEqual(w.tabs[name].get_visible_child_name(), name)
            self.assertTrue(w.back.get_visible())
        w.back.emit("clicked")
        self.assertEqual(w.stack.get_visible_child_name(), "advanced")
        self.assertFalse(w.back.get_visible())

    def test_lists_each_app_with_what_it_has(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        self.assertEqual(self.names(w), ["discord", "kate", "writer", "zalo"])
        self.assertEqual(w.per_app.app_rows["writer"].get_subtitle(), "Preedit")
        self.assertFalse(w.per_app.empty.get_visible())

    def test_building_the_page_saves_nothing(self):
        fake = FakeDBusHandler(sub_configs=tables())
        writes = []
        write = fake.set_sub_config_list
        fake.set_sub_config_list = lambda *args: writes.append(args) or write(*args)
        w = self.window(fake)
        fake.sub_configs["vim_apps"] = [{"App": "zalo"}]
        fake.sub_configs["app_rules"] = [{"App": "zalo", "Mode": "5"}]
        w._refresh_statuses()
        self.assertTrue(w.per_app.app_rows["zalo"].switches["vim_apps"].get_active())
        self.assertEqual(writes, [])

    def test_a_switch_saves_at_once_and_undoes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = self.messages(w)
        w.per_app.app_rows["zalo"].switches["vim_apps"].set_active(True)
        self.assertEqual(fake.sub_configs["vim_apps"], [{"App": "kate"}, {"App": "zalo"}])
        text, undo = shown[0]
        self.assertEqual(text, "Saved for zalo: Teencode · Vim mode.")
        self.assertIs(undo(), True)
        self.assertEqual(fake.sub_configs["vim_apps"], TABLES["vim_apps"])
        self.assertFalse(w.per_app.app_rows["zalo"].switches["vim_apps"].get_active())
        self.assertEqual(len(shown), 1)

    def test_picking_a_mode_saves_it(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = self.messages(w)
        row = w.per_app.app_rows["zalo"]
        row.mode.set_selected([value for value, _text in row.mode._options].index("Off"))
        self.assertIn({"App": "zalo", "Mode": "0"}, fake.sub_configs["app_rules"])
        self.assertFalse(row.switches["vim_apps"].get_sensitive())
        self.assertEqual(len(shown), 1)

    def test_picking_an_input_method_and_a_charset_saves_them(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = self.messages(w)
        row = w.per_app.app_rows["zalo"]
        for table, value in (("input_method_apps", "VNI"), ("charset_apps", "TCVN3 (ABC)")):
            choice = row.choices[table]
            choice.set_selected([held for held, _text in choice._options].index(value))
            self.assertEqual(fake.sub_configs[table], [{"App": "zalo", "Value": value}])
        self.assertEqual(row.get_subtitle(), "VNI · TCVN3 (ABC) · Teencode")
        self.assertFalse(row.switches["latex_apps"].get_sensitive())
        self.assertEqual(len(shown), 2)
        self.assertIs(shown[1][1](), True)
        self.assertEqual(fake.sub_configs["charset_apps"], [])
        self.assertEqual(row.choices["charset_apps"].get_selected(), 0)

    def test_an_older_ngosen_hides_the_choices(self):
        absent = ("input_method_apps", "charset_apps")
        w = self.window(FakeDBusHandler(sub_configs=tables(), absent_tables=absent))
        choices = w.per_app.app_rows["zalo"].choices.values()
        self.assertEqual([c.get_visible() for c in choices], [False, False])

    def test_two_spellings_with_different_modes_become_one_when_one_is_picked(self):
        fake = FakeDBusHandler(sub_configs=tables())
        fake.sub_configs["app_rules"].append({"App": "kate.desktop", "Mode": "5"})
        w = self.window(fake)
        shown = self.messages(w)
        row = w.per_app.app_rows["kate"]
        self.assertEqual(row.mode.get_selected(), 4)
        row.mode.set_selected(1)
        self.assertTrue(settle_until(lambda: row.mode.get_model().get_n_items() == 4))
        self.assertEqual(row.mode.get_selected(), 1)
        self.assertEqual(
            fake.sub_configs["app_rules"],
            [{"App": "writer", "Mode": "5"}, {"App": "kate", "Mode": "2"}],
        )
        self.assertEqual(len(shown), 1)

    def test_a_change_that_could_not_be_saved_goes_back(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = self.messages(w)
        fake.set_sub_config_list = lambda *_args: False
        row = w.per_app.app_rows["writer"]
        row.mode.set_selected(1)
        self.assertEqual(row.mode.get_selected(), 2)
        switch = row.switches["teencode_apps"]
        switch.set_active(True)
        self.assertFalse(switch.get_active())
        self.assertEqual([undo for _text, undo in shown], [None, None])

    def test_removing_an_app_undoes_and_moves_focus_to_the_next(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake, show=True)
        shown = self.messages(w)
        row = w.per_app.app_rows["discord"]
        row.set_expanded(True)
        settle_until()
        row.remove_button.grab_focus()
        row.remove_button.emit("clicked")
        settle_until()
        self.assertNotIn("discord", self.names(w))
        self.assertTrue(self.focus_in(w, "kate"))
        self.assertIs(shown[0][1](), True)
        self.assertEqual(self.names(w), ["discord", "kate", "writer", "zalo"])
        self.assertEqual({t: fake.sub_configs[t] for t in TABLES}, TABLES)

    def test_choosing_an_open_app_adds_it_open_and_focused(self):
        fake = FakeDBusHandler(sub_configs=tables())
        fake.ngosen_answers = {"OpenApps": ["vesktop", "zalo"]}
        w = self.window(fake, show=True)
        w.per_app.add_button.emit("clicked")
        dialog = w.per_app.dialog
        self.assertTrue(settle_until(lambda: _open(dialog)))
        rows = self.offered(w)
        self.assertEqual([r.get_title() for r in rows], ["vesktop", "zalo"])
        self.assertEqual([bool(r.get_subtitle()) for r in rows], [False, True])
        rows[1].grab_focus()
        fake.ngosen_answers = {"OpenApps": ["vesktop", "gedit", "zalo"]}
        w._refresh_statuses()
        rows = self.offered(w)
        self.assertEqual([r.get_title() for r in rows], ["vesktop", "gedit", "zalo"])
        self.assertTrue(settle_until(lambda: w.get_focus() is rows[2]))
        closed = []
        dialog.connect("closed", lambda _d: closed.append(True))
        rows[0].activate()
        self.assertTrue(settle_until(lambda: closed))
        settle_until()
        self.assertTrue(w.per_app.app_rows["vesktop"].get_expanded())
        self.assertTrue(self.focus_in(w, "vesktop"))
        self.assertEqual(fake.sub_configs, TABLES)

    def test_the_tray_menu_opens_the_row_of_the_app_in_use(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        w.start_on("per-app", app="vesktop.desktop")
        w.present()
        self.assertTrue(settle_until(lambda: self.focus_in(w, "vesktop")))
        self.assertTrue(w.per_app.app_rows["vesktop"].get_expanded())
        for name in ("python3", "io.github.ngosen.NgoSen.Settings"):
            w.start_on("per-app", False, app=name)
        self.assertEqual(self.names(w), ["discord", "kate", "vesktop", "writer", "zalo"])
        self.assertEqual(fake.sub_configs, TABLES)

    def test_the_tray_menu_opens_the_app_over_the_list_of_open_apps(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()), show=True)
        w.per_app.add_button.emit("clicked")
        dialog = w.per_app.dialog
        self.assertTrue(settle_until(lambda: _open(dialog)))
        w.start_on("per-app", False, app="vesktop")
        self.assertTrue(settle_until(lambda: self.focus_in(w, "vesktop")))
        self.assertIsNone(w.per_app._offer)

    def test_an_empty_offer_on_gnome_opens_the_check_page(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()), show=True)
        w.per_app.list.env = {"XDG_CURRENT_DESKTOP": "GNOME"}
        w.per_app.add_button.emit("clicked")
        self.assertTrue(settle_until(lambda: _open(w.per_app.dialog)))
        button = next(
            b
            for b in children(w.per_app.dialog)
            if isinstance(b, Gtk.Button) and b.get_label() == "Check my machine"
        )
        button.emit("clicked")
        self.assertEqual(w.stack.get_visible_child_name(), "check")

    def test_adding_waits_for_a_newer_ngosen(self):
        fake = self.older_ngosen()
        w = self.window(fake)
        self.assertFalse(w.per_app.add_button.get_sensitive())
        self.assertFalse(w.per_app.app_rows["kate"].switches["vim_apps"].get_visible())
        fake.absent_tables.clear()
        w._refresh_statuses()
        self.assertTrue(w.per_app.add_button.get_sensitive())
        self.assertTrue(w.per_app.app_rows["kate"].switches["vim_apps"].get_visible())

    def test_forgetting_the_last_language_asks_first(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        w = self.window(fake)
        w.per_app.app_rows["kitty"].forget.emit("clicked")
        self.assertIs(w.per_app.dialog.get_root(), w)
        w.per_app.dialog.emit("response", "cancel")
        self.assertEqual(fake.sub_configs["app_switches"], TABLES["app_switches"])
        w.per_app.app_rows["kitty"].forget.emit("clicked")
        w.per_app.dialog.emit("response", "forget")
        self.assertEqual(fake.sub_configs["app_switches"], [])

    def test_whatever_forgets_the_last_language_asks_first(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        w = self.window(fake)
        row = w.per_app.app_rows["kitty"]
        row.mode.set_selected(1)
        self.assertEqual(row.mode.get_selected(), 0)
        w.per_app.dialog.emit("response", "cancel")
        row.remove_button.emit("clicked")
        w.per_app.dialog.emit("response", "cancel")
        self.assertEqual(fake.sub_configs, TABLES)
        row.mode.set_selected(1)
        w.per_app.dialog.emit("response", "forget")
        self.assertIn({"App": "kitty", "Mode": "2"}, fake.sub_configs["app_rules"])
        self.assertEqual(fake.sub_configs["app_switches"], [])
        self.assertEqual(row.mode.get_selected(), 1)

    def test_the_page_follows_the_keyboard_and_keeps_focus(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake, show=True)
        row = w.per_app.app_rows["zalo"]
        row.set_expanded(True)
        settle_until()
        row.switches["vim_apps"].child_focus(Gtk.DirectionType.TAB_FORWARD)
        held = w.get_focus()
        self.assertTrue(self.focus_in(w, "zalo"))
        fake.sub_configs["teencode_apps"].append({"App": "anki"})
        w._refresh_statuses()
        settle_until()
        self.assertEqual(self.names(w)[0], "anki")
        self.assertIs(w.get_focus(), held)
        self.assertTrue(row.get_expanded())

    def test_a_message_shows_an_app_name_as_it_is(self):
        fake = FakeDBusHandler(sub_configs={"teencode_apps": [{"App": "a<b>&c"}]})
        w = self.window(fake)
        w.per_app.app_rows["a<b>&c"].switches["teencode_apps"].set_active(False)
        self.assertEqual(window_display.toast_text(w.toast), "Saved for a<b>&c: Like other apps.")
        self.assertFalse(w.toast.get_use_markup())

    def test_an_undo_that_failed_can_be_tried_again(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        shown = self.messages(w)
        w.show_check_message = lambda text, undo: shown.append((text, undo))

        def undo():
            return False

        w._undo_fix(undo)
        self.assertIs(shown[0][1], undo)

    def test_undo_text_shows_in_a_toast(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        text = "Not all put back in writer: it was set again from the keyboard."
        w._undo_fix(lambda: text)
        self.assertEqual(window_display.toast_text(w.toast), text)

    def test_a_failed_read_is_not_an_empty_list(self):
        fake = FakeDBusHandler(sub_configs=tables(), failing_tables={"teencode_apps"})
        w = self.window(fake)
        self.assertEqual(self.names(w), [])
        self.assertTrue(w.per_app.empty.get_title().startswith("Could not read"))
        self.assertFalse(w.per_app.add_button.get_sensitive())

    def test_app_names_are_not_found_by_search(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        pages = [("per-app", w.per_app.page)]
        self.assertEqual(search.find(pages, "zalo"), [])
        # Only the mode menu switch, not each app's own.
        found = search.find(pages, "Teencode")
        switch = w.per_app.rows["ShowModeTeencode"]
        self.assertEqual([row for _title, row, _page, _key in found], [switch])

    def test_a_mode_menu_switch_turns_nothing_on_in_an_app(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        for key in ("ShowModeTeencode", "ShowModeVim", "ShowModeLatex"):
            with self.subTest(key=key):
                self.assertFalse(w.per_app.rows[key].get_active())
                w.per_app.rows[key].set_active(True)
                self.assertEqual(fake.values[key], "True")
        self.assertEqual(fake.sub_configs, tables())

    def test_the_teencode_switch_says_when_the_menu_leaves_it_out(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        row = w.per_app.rows["ShowModeTeencode"]
        self.assertTrue(row.get_subtitle().startswith("Key t in the menu."))
        fake.values["AutoNonVnRestore"] = "False"
        w._refresh_statuses()
        self.assertEqual(
            row.get_subtitle(), "Not in the menu while Auto Restore Invalid Words is off."
        )

    def test_an_older_ngosen_shows_no_empty_group_of_menu_switches(self):
        fake = FakeDBusHandler(sub_configs=tables())
        config = fake.get_config()
        config["metadata"][0][1] = [
            item for item in config["metadata"][0][1] if not item[0].startswith("ShowMode")
        ]
        fake.get_config = lambda: config
        groups = {
            child.get_title(): child.get_visible()
            for child in children(self.window(fake).per_app.page)
            if isinstance(child, Adw.PreferencesGroup)
        }
        self.assertFalse(groups["Also shown in the mode menu"])
        self.assertTrue(groups["Keys"])

    def test_the_mode_menu_key_follows_a_change_made_elsewhere(self):
        fake = FakeDBusHandler({"ModeMenuKey": {"0": "grave"}})
        w = self.window(fake)
        button = w.per_app.hotkeys["ModeMenuKey"]
        fake.values["ModeMenuKey"] = {"0": "F12"}
        button.set_active(True)
        w._refresh_statuses()
        self.assertTrue(button.get_active())
        button.keys.emit("key-pressed", Gdk.KEY_Escape, 9, Gdk.ModifierType(0))
        self.assertFalse(button.get_active())
        self.assertEqual([label.get_label() for label in children(button.caps)], ["F12"])

    def test_a_new_switch_scope_shows_in_the_list_at_once(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        self.assertNotIn("kitty", self.names(w))
        w.per_app.rows["ToggleScope"].set_selected(1)
        self.assertIn("kitty", self.names(w))


if __name__ == "__main__":
    unittest.main()
