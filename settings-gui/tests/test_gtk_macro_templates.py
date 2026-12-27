# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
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
    from gi.repository import Adw, GLib
    from test_gtk_window import isolate
    from ui_gtk import window

BANK = {"Key": "stk", "Value": "VCB 0123\nNGUYEN VAN A"}


def settle(ms=60):
    loop = GLib.MainLoop()
    GLib.timeout_add(ms, loop.quit)
    loop.run()


@unittest.skipUnless(CAN_RUN, "needs GTK, libadwaita and a display")
class GtkMacroTemplatesTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler(
            sub_configs={"ngosen-macro": [{"Key": "kg", "Value": "khô gà"}, dict(BANK)]}
        )
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)
        self.macros = self.window.macros

    def saved(self):
        return self.dbus.sub_configs["ngosen-macro"]

    def shown(self):
        return self.window.stack.get_visible_child_name()

    def open(self, key):
        self.window._open_templates().open_key(key)
        return self.window.templates

    def test_a_row_of_several_lines_opens_the_page(self):
        row = self.macros.list.get_row_at_index(1)
        self.assertIn("VCB 0123 (2 lines)", row.get_subtitle())
        row.emit("activated")
        self.assertEqual(self.shown(), "templates")
        self.assertEqual(self.window.templates._typed_text(), BANK["Value"])

    def test_one_line_cannot_replace_a_text_of_several(self):
        self.macros.value_row.set_text("đang gõ")
        self.macros.key_row.set_text("stk")
        self.assertFalse(self.macros.value_row.get_editable())
        self.macros.key_row.set_text("stka")
        self.assertEqual(self.macros.value_row.get_text(), "đang gõ")
        self.assertTrue(self.macros.value_row.get_editable())
        self.macros.key_row.set_text("STK")
        self.macros.add_button.emit("clicked")
        self.assertEqual(self.shown(), "templates")
        self.assertEqual(self.saved()[1], BANK)

    def test_a_pasted_text_of_several_lines_moves_to_the_page(self):
        self.macros.key_row.set_text("hen")
        self.macros.value_row.set_text("Mai em ghé.\n9 giờ nhé.\n")
        settle()
        page = self.window.templates
        self.assertEqual(self.shown(), "templates")
        self.assertEqual(page.key_row.get_text(), "hen")
        self.assertEqual(self.macros.value_row.get_text(), "")
        page.commit()
        self.assertEqual(self.saved()[-1], {"Key": "hen", "Value": "Mai em ghé.\n9 giờ nhé."})

    def test_a_pasted_line_break_at_the_end_is_dropped(self):
        self.macros.value_row.set_text("khô gà\n")
        settle()
        self.assertEqual(self.shown(), "typing")
        self.assertEqual(self.macros.value_row.get_text(), "khô gà")

    def test_typing_saves_only_when_the_template_is_left(self):
        page = self.open("stk")
        page.text.get_buffer().set_text("một\nhai")
        self.assertEqual(self.saved()[1], BANK)
        page.list.select_row(page.list.get_row_at_index(0))
        self.assertEqual(self.saved()[1]["Value"], "một\nhai")
        self.assertEqual(page.key_row.get_text(), "kg")

    def test_undo_puts_the_text_back_as_it_was_opened(self):
        page = self.open("stk")
        for text in ("một", "một\nhai"):
            page.text.get_buffer().set_text(text)
            page.commit()
        self.window.toast.emit("button-clicked")
        self.assertEqual(self.saved()[1], BANK)
        self.assertEqual(page._typed_text(), BANK["Value"])

    def test_a_reload_keeps_what_is_typed_and_not_saved(self):
        page = self.open("stk")
        page.open_new("KG", "một ký\nhai ký")
        self.window.reload()
        page = self.window.templates
        self.assertEqual(len(self.saved()), 2)
        self.assertEqual(page._typed_text(), "một ký\nhai ký")
        self.assertTrue(page.key_note.get_visible())
        self.assertEqual(self.shown(), "templates")

    def test_closing_over_an_unsaved_template_asks_first(self):
        self.assertFalse(self.window._on_close(self.window))
        self.open("stk").open_new("KG", "một ký")
        self.assertTrue(self.window._on_close(self.window))

    def test_undo_of_another_macro_is_not_saved_over(self):
        self.window.present()
        self.macros.key_row.set_text("hn")
        self.macros.value_row.set_text("Hà Nội")
        self.macros.add_button.emit("clicked")
        page = self.open("stk")
        settle(300)
        self.assertTrue(page.text.has_focus())
        page.text.get_buffer().set_text("một\nhai")
        self.window.undo()
        settle(400)
        self.assertEqual([e["Key"] for e in self.saved()], ["kg", "stk"])
        self.assertEqual(self.window.templates._typed_text(), "một\nhai")

    def test_drafts_outlive_a_reload_without_fcitx5(self):
        self.open("stk").open_new("KG", "một ký")
        with mock.patch.object(window.SettingsModel, "load", return_value=False):
            self.window.reload()
        self.assertTrue(self.window._on_close(self.window))
        self.window.reload()
        self.assertEqual([d.value for d in self.window.templates.templates.unsaved()], ["một ký"])

    def test_a_file_that_differs_leads_to_its_choice(self):
        self.open("stk")
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            file.write("kg:kính gửi\n")
            file.flush()
            self.macros.import_from(file.name)
        self.assertEqual(self.shown(), "quick")
        self.assertTrue(self.macros.use_file_button.get_visible())

    def test_undo_keys_stay_within_a_template(self):
        page = self.open("kg")
        buffer = page.text.get_buffer()
        buffer.delete(*buffer.get_bounds())
        buffer.insert_at_cursor(BANK["Value"])
        page.list.select_row(page.list.get_row_at_index(1))
        self.assertFalse(buffer.get_can_undo())

    def test_the_scope_picked_goes_along(self):
        self.macros.key_row.set_text("stk")
        self.macros.scope_row.set_selected(2)
        self.macros.add_button.emit("clicked")
        self.window.templates.commit()
        self.assertEqual(self.saved()[1], {**BANK, "Scope": "English"})

    def test_editing_again_keeps_the_scope_not_saved_yet(self):
        page = self.open("stk")
        page.templates.find("stk").key = "a b"
        page.templates.find("stk").scope = "English"
        self.window.show_page("quick")
        self.macros.key_row.set_text("stk")
        self.macros.add_button.emit("clicked")
        self.assertEqual(page.draft.scope, "English")

    def test_an_unreadable_table_is_not_written_over_a_file(self):
        page = self.open("kg")
        self.macros.table.read_failed = True
        page.refresh_status()
        self.assertFalse(page.actions["export"].get_enabled())
        with tempfile.NamedTemporaryFile("w+", suffix=".txt") as file:
            file.write("kg:khô gà\n")
            file.flush()
            self.macros.export_to(file.name)
            with open(file.name) as kept:
                self.assertEqual(kept.read(), "kg:khô gà\n")

    def test_fcitx5_hears_the_name_of_the_window(self):
        # The engine keeps texts of several lines from expanding here by this name.
        GLib.set_prgname("main.py")
        window.App(self.dbus)
        self.assertEqual(GLib.get_prgname(), "io.github.ngosen.NgoSen.Settings")

    def test_with_no_macros_the_page_starts_one(self):
        self.window.present()
        self.macros._put([])
        self.macros.templates_row.emit("activated")
        settle(200)
        page = self.window.templates
        self.assertTrue(page.key_row.get_sensitive())
        self.assertIsNotNone(page.key_row.get_focus_child())
        self.window.show_page("quick")
        settle()
        self.assertEqual(self.saved(), [])
        self.assertEqual(page.unsaved_keys(), [])
        self.macros._put([dict(BANK)])
        self.macros.templates_row.emit("activated")
        settle(200)
        self.assertEqual([d.key for d in page.templates.drafts], ["stk"])
        self.assertEqual(page.key_row.get_text(), "stk")

    def test_macros_added_from_a_file_show_at_once(self):
        page = self.open("stk")
        with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
            file.write("hn:Hà Nội\n")
            file.flush()
            self.macros.import_from(file.name)
        self.assertIsNotNone(page.templates.find("hn"))
        self.window.toast.emit("button-clicked")
        self.assertIsNone(page.templates.find("hn"))

    def test_removing_can_be_undone(self):
        self.open("kg").remove_button.emit("clicked")
        self.assertEqual(self.saved(), [BANK])
        self.window.toast.emit("button-clicked")
        self.assertEqual([e["Key"] for e in self.saved()], ["kg", "stk"])

    def test_the_list_scrolls_to_a_new_template(self):
        rows = [{"Key": f"k{n}", "Value": "một\nhai"} for n in range(40)]
        self.dbus.sub_configs["ngosen-macro"] = rows
        self.window.reload()
        self.window.present()
        page = self.window._open_templates()
        settle(300)
        page.open_new()
        settle(300)
        bar = page.scroller.get_vadjustment()
        self.assertAlmostEqual(bar.get_value(), bar.get_upper() - bar.get_page_size(), delta=20)

    def test_a_narrow_window_steps_back_through_the_list(self):
        self.window.set_default_size(360, 600)
        self.window.present()
        settle(300)
        page = self.open("stk")
        settle(300)
        self.assertTrue(page.split.get_collapsed())
        self.assertFalse(self.window.header.get_show_back_button())
        self.window.back.emit("clicked")
        self.assertEqual(self.shown(), "templates")
        self.assertFalse(page.split.get_show_content())
        self.window.back.emit("clicked")
        self.assertEqual(self.shown(), "quick")
        self.assertTrue(self.window.header.get_show_back_button())


if __name__ == "__main__":
    unittest.main()
