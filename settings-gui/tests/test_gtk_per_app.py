# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The GTK per-app page: what it lists, and taking one thing off an app with Undo."""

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
    from gi.repository import Adw, Gtk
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

    def older_ngosen(self, **options):
        """One that keeps Vim mode in a file only it writes."""
        conf = os.path.join(os.environ["XDG_CONFIG_HOME"], "fcitx5", "conf")
        os.makedirs(conf)
        with open(os.path.join(conf, "ngosen-vim-apps.conf"), "w", encoding="utf-8") as f:
            f.write("kate\n")
        return FakeDBusHandler(sub_configs=tables(), absent_tables=("vim_apps",), **options)

    def window(self, fake):
        w = window.Window(None, fake)
        self.addCleanup(w.destroy)
        return w

    def app_rows(self, w):
        return [r for r in children(w.per_app.rows) if isinstance(r, Adw.ExpanderRow)]

    def click(self, w, label, app):
        row = next(r for r in self.app_rows(w) if r.get_title() == app)
        button = next(
            b for b in children(row) if isinstance(b, Gtk.Button) and b.get_label() == label
        )
        button.emit("clicked")

    def test_the_page_opens_from_advanced_and_goes_back(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        names = [name for name, _title, _icon in w.pages]
        self.assertNotIn("per-app", names)
        self.assertNotIn("lists", names)
        w.advanced.links["per-app"].activate()
        self.assertEqual(w.stack.get_visible_child_name(), "per-app")
        self.assertEqual(w.content.get_title(), "Per app")
        self.assertTrue(w.back.get_visible())
        self.assertEqual(names[w.sidebar.get_selected_row().get_index()], "advanced")
        w.back.emit("clicked")
        self.assertEqual(w.stack.get_visible_child_name(), "advanced")
        self.assertFalse(w.back.get_visible())

    def test_the_dictionary_and_keymap_open_on_their_tab(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        for name in ("keymap", "dictionary"):
            w.advanced.links[name].activate()
            self.assertEqual(w.stack.get_visible_child_name(), "lists")
            self.assertEqual(w.tabs[name].get_visible_child_name(), name)
            self.assertTrue(w.back.get_visible())

    def test_lists_each_app_with_what_it_has(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        rows = self.app_rows(w)
        self.assertEqual([r.get_title() for r in rows], ["discord", "kate", "writer", "zalo"])
        kate = rows[1]
        self.assertEqual(kate.get_subtitle(), "Mode · Vim mode")

    def test_turning_teencode_off_leaves_the_rest_and_undoes(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = []
        w.per_app.show_message = lambda text, undo: shown.append((text, undo))
        w.per_app.remove(("zalo", "teencode_apps", 0, 0))
        self.assertEqual(fake.sub_configs["teencode_apps"], [{"App": "discord"}])
        text, undo = shown[0]
        self.assertEqual(text, "Teencode is off in zalo.")
        self.assertIs(undo(), True)
        self.assertEqual(fake.sub_configs["teencode_apps"], TABLES["teencode_apps"])

    def test_undo_says_what_the_keyboard_set_again(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = []
        w.per_app.show_message = lambda text, undo: shown.append((text, undo))
        w.per_app.remove(("writer", "app_rules", 0, 0))
        fake.sub_configs["app_rules"].append({"App": "writer", "Mode": "1"})
        self.assertEqual(
            shown[0][1](), "Not put back in writer: it was set again from the keyboard."
        )

    def test_vim_mode_turns_off_and_comes_back(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        shown = []
        w.per_app.show_message = lambda text, undo: shown.append((text, undo))
        w.per_app.remove(("kate", "vim_apps", 0, 0))
        self.assertEqual(shown[0][0], "Vim mode is off in kate.")
        self.assertEqual(fake.sub_configs["vim_apps"], [])
        self.assertTrue(shown[0][1]())
        self.assertEqual(fake.sub_configs["vim_apps"], TABLES["vim_apps"])

    def test_vim_mode_has_no_button_while_an_older_ngosen_runs(self):
        w = self.window(self.older_ngosen())
        kate = self.app_rows(w)[1]
        buttons = [b for b in children(kate) if isinstance(b, Gtk.Button) and b.get_label()]
        self.assertEqual([b.get_label() for b in buttons], ["Remove own mode"])

    def test_forgetting_the_last_language_asks_first(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        w = self.window(fake)
        self.click(w, "Forget", "kitty")
        self.assertIs(w.per_app.dialog.get_root(), w)
        w.per_app.dialog.emit("response", "cancel")
        self.assertEqual(fake.sub_configs["app_switches"], TABLES["app_switches"])
        self.click(w, "Forget", "kitty")
        w.per_app.dialog.emit("response", "forget")
        self.assertEqual(fake.sub_configs["app_switches"], [])

    def test_focus_stays_on_an_app_row_when_the_list_redraws(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        w.present()
        w.show_page("per-app")
        settle_until()

        def focus_in(title):
            row = next(r for r in self.app_rows(w) if r.get_title() == title)
            focus = w.get_focus()
            return focus is not None and focus.is_ancestor(row)

        row = next(r for r in self.app_rows(w) if r.get_title() == "zalo")
        row.child_focus(Gtk.DirectionType.TAB_FORWARD)
        settle_until()
        self.assertTrue(focus_in("zalo"))
        fake.sub_configs["teencode_apps"].append({"App": "anki"})
        w._refresh_statuses()
        settle_until()
        self.assertEqual(w.get_focus().get_title(), "zalo")

    def shown(self, fake):
        w = self.window(fake)
        w.present()
        w.show_page("per-app")
        settle_until()
        return w

    def focus_in(self, w, title):
        row = next(r for r in self.app_rows(w) if r.get_title() == title)
        focus = w.get_focus()
        return focus is not None and focus.is_ancestor(row)

    def test_focus_moves_to_the_next_app_row_not_its_button(self):
        fake = FakeDBusHandler(sub_configs=tables())
        fake.sub_configs["teencode_apps"].append({"App": "anki"})
        w = self.shown(fake)
        row = next(r for r in self.app_rows(w) if r.get_title() == "anki")
        row.child_focus(Gtk.DirectionType.TAB_FORWARD)
        settle_until()
        self.assertTrue(self.focus_in(w, "anki"))
        fake.sub_configs["teencode_apps"].pop()
        w._refresh_statuses()
        settle_until()
        self.assertEqual(w.get_focus().get_title(), "discord")

    def test_cancel_returns_to_an_app_left_with_only_vim_mode(self):
        fake = self.older_ngosen(values={"ToggleScope": "Each app"})
        fake.sub_configs["app_rules"] = [{"App": "writer", "Mode": "5"}]
        fake.sub_configs["app_switches"] = [{"App": "kate", "Vietnamese": "True"}]
        w = self.shown(fake)
        self.click(w, "Forget", "kate")
        self.assertTrue(settle_until(lambda: _open(w.per_app.dialog)))
        fake.values["ToggleScope"] = "All apps"
        w._refresh_statuses()
        dialog = w.per_app.dialog
        closed = []
        dialog.connect("closed", lambda _d: closed.append(True))
        # Closes it the way a response button does.
        dialog.force_close()
        self.assertTrue(settle_until(lambda: closed))
        settle_until()
        self.assertEqual(w.get_focus().get_title(), "kate")

    def test_forget_leaves_focus_on_the_next_app_row(self):
        fake = FakeDBusHandler(values={"ToggleScope": "Each app"}, sub_configs=tables())
        fake.sub_configs["app_switches"] = [{"App": "anki", "Vietnamese": "True"}]
        w = self.shown(fake)
        next(r for r in self.app_rows(w) if r.get_title() == "discord").set_expanded(True)
        self.click(w, "Forget", "anki")
        dialog = w.per_app.dialog
        self.assertTrue(settle_until(lambda: _open(dialog)))
        closed = []
        dialog.connect("closed", lambda _d: closed.append(True))
        forget = next(
            b for b in children(dialog) if isinstance(b, Gtk.Button) and b.get_label() == "Forget"
        )
        forget.emit("clicked")
        self.assertTrue(settle_until(lambda: closed))
        settle_until()
        self.assertEqual(fake.sub_configs["app_switches"], [])
        # The row's own header, not the setting lines inside the open row.
        self.assertEqual(w.get_focus().get_title(), "discord")

    def test_an_open_row_stays_open_when_the_other_spelling_joins(self):
        fake = FakeDBusHandler(sub_configs={"app_rules": [{"App": "gedit.desktop", "Mode": "5"}]})
        w = self.window(fake)
        row = next(r for r in self.app_rows(w) if r.get_title() == "gedit.desktop")
        row.set_expanded(True)
        fake.sub_configs["app_rules"].append({"App": "gedit", "Mode": "1"})
        w._refresh_statuses()
        row = next(r for r in self.app_rows(w) if r.get_title() == "gedit")
        self.assertTrue(row.get_expanded())

    def test_the_typing_page_line_follows_a_change_made_here(self):
        fake = FakeDBusHandler(sub_configs=tables())
        w = self.window(fake)
        self.assertEqual(w.advanced.teencode.row.get_title(), "On in zalo, discord")
        w.per_app.show_message = lambda text, undo: None
        w.per_app.remove(("zalo", "teencode_apps", 0, 0))
        self.assertEqual(w.advanced.teencode.row.get_title(), "On in discord")

    def test_undo_text_shows_in_a_toast(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        w._undo_fix(lambda: "Not put back in writer: it was set again from the keyboard.")
        self.assertEqual(
            window_display.toast_text(w.toast),
            "Not put back in writer: it was set again from the keyboard.",
        )

    def test_a_failed_read_is_not_an_empty_list(self):
        fake = FakeDBusHandler(sub_configs=tables(), failing_tables={"teencode_apps"})
        w = self.window(fake)
        self.assertEqual(self.app_rows(w), [])
        titles = [r.get_title() for r in children(w.per_app.rows) if isinstance(r, Adw.ActionRow)]
        self.assertTrue(titles[0].startswith("Could not read"))

    def test_app_names_are_not_found_by_search(self):
        w = self.window(FakeDBusHandler(sub_configs=tables()))
        pages = [("per-app", w.per_app.page)]
        self.assertEqual(search.find(pages, "zalo"), [])
        self.assertEqual(search.find(pages, "Teencode"), [])


if __name__ == "__main__":
    unittest.main()
