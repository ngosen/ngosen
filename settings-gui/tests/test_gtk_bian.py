# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The BiAn page of the GTK window: when it shows, and what its rows say and open."""

import unittest
from unittest import mock

# isort: off
import window_display
from fake_fcitx import FakeDBusHandler
import ui_gtk

# isort: on

CAN_RUN = window_display.can_run(ui_gtk.available())

if CAN_RUN:
    from core.catalog import VALUE_HINTS
    from gi.repository import Adw
    from test_gtk_window import isolate, settle_until
    from ui_gtk import search, window

BIAN = {"InputMethod": "BiAn"}
ONE_APP = {"input_method_apps": [{"App": "kate", "Value": "BiAn"}]}


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkBianPageTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)

    def window(self, values=None, sub_configs=None):
        self.fake = FakeDBusHandler(values, sub_configs)
        w = window.Window(None, self.fake)
        self.addCleanup(w.destroy)
        return w

    def in_sidebar(self, w):
        index = [name for name, *_rest in w.pages].index("bian")
        self.assertEqual(index, 1)
        return w.sidebar.get_row_at_index(index).get_visible()

    def choose(self, w, method):
        row = w.typing.rows["InputMethod"]
        row.set_selected(row.values.index(method))

    def test_the_page_is_in_the_sidebar_only_while_bian_is_used(self):
        self.assertFalse(self.in_sidebar(self.window()))
        self.assertTrue(self.in_sidebar(self.window(BIAN)))
        self.assertTrue(self.in_sidebar(self.window(sub_configs=ONE_APP)))

    def test_choosing_bian_shows_the_page_and_leaving_it_hides_it(self):
        w = self.window()
        self.assertFalse(w.typing.bian_row.get_visible())
        self.choose(w, "BiAn")
        self.assertTrue(self.in_sidebar(w))
        self.assertTrue(w.typing.bian_row.get_visible())
        w.typing.bian_row.emit("activated")
        self.assertEqual(w.stack.get_visible_child_name(), "bian")
        self.choose(w, "Telex")
        self.assertFalse(self.in_sidebar(w))
        self.assertEqual(w.stack.get_visible_child_name(), "typing")

    def test_undo_takes_the_page_away_again(self):
        w = self.window()
        self.choose(w, "BiAn")
        w.show_page("bian")
        w.undo()
        self.assertFalse(self.in_sidebar(w))
        self.assertEqual(w.stack.get_visible_child_name(), "typing")

    def test_the_page_stays_while_fcitx5_restarts(self):
        w = self.window(BIAN)
        w.show_page("bian")
        with mock.patch.object(self.fake, "get_config", return_value=None):
            w._refresh_statuses()
        self.assertTrue(self.in_sidebar(w))
        self.assertEqual(w.stack.get_visible_child_name(), "bian")

    def test_a_setting_found_while_hidden_leads_to_the_input_method(self):
        w = self.window()
        w.present()
        found = search.find(w.search_pages, "BiAn level")
        self.assertEqual([key for _title, _row, _name, key in found], ["BiAnLevel"])
        self.assertTrue(w.open_setting("BiAnLevel"))
        self.assertEqual(w.stack.get_visible_child_name(), "typing")
        row = w.typing.rows["InputMethod"]
        self.assertTrue(
            settle_until(
                lambda: w.get_focus() and (w.get_focus() is row or w.get_focus().is_ancestor(row))
            )
        )

    def test_each_level_explains_itself_and_is_saved(self):
        w = self.window(BIAN)
        row = w.bian.rows["BiAnLevel"]
        for level, (hint, example) in VALUE_HINTS["BiAnLevel"].items():
            row.set_selected(row.values.index(level))
            self.assertEqual(row.get_subtitle(), f"{hint}\n{example}")
            self.assertEqual(self.fake.values["BiAnLevel"], level)

    def test_the_shorter_way_needs_the_box(self):
        w = self.window({**BIAN, "BiAnHints": "Off"})
        row = w.bian.rows["BiAnHints"]
        self.assertFalse(w.bian.rows["BiAnHintShorter"].get_visible())
        row.set_selected(row.values.index("Pause"))
        self.assertTrue(w.bian.rows["BiAnHintShorter"].get_visible())

    def test_the_lesson_opened_is_that_of_the_level(self):
        w = self.window({**BIAN, "BiAnLevel": "4"})
        with mock.patch("ui_gtk.pages.open_uri") as open_uri:
            for title, row, name, _key in search.find([("bian", w.bian.page)], "lesson"):
                row.emit("activated")
        self.assertEqual(
            [call.args[1] for call in open_uri.call_args_list],
            ["https://ngosen.github.io/bian/#bai-8"],
        )

    def test_other_pages_say_what_bian_does_not_use(self):
        w = self.window(BIAN)
        for page in (w.typing, w.quick, w.advanced):
            self.assertTrue(page.bian_group.get_visible())
        self.choose(w, "Telex")
        for page in (w.typing, w.quick, w.advanced):
            self.assertFalse(page.bian_group.get_visible())


if __name__ == "__main__":
    unittest.main()
