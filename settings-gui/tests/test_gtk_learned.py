# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import unittest

# isort: off
import window_display
from fake_fcitx import FakeDBusHandler
import ui_gtk

# isort: on
from core.ngosen_call import TOO_OLD
from learned_sample import SAVED, write

from core import corrections, learned, my_words

CAN_RUN = window_display.can_run(ui_gtk.available())

if CAN_RUN:
    from gi.repository import Adw, Gtk, Pango
    from test_gtk_window import isolate, settle_until
    from ui_gtk import window


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkLearnedTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.file = learned.path()
        write(self.file, SAVED)
        self.addCleanup(learned.remove_files, self.file)
        self.dbus = FakeDBusHandler(values={"GuessDiacritics": "False", "FixTypos": "False"})
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)
        self.window.present()
        settle_until()
        self.typing = self.window.typing
        self.page = self.window.learned
        self.messages = []
        self.page.show_message = lambda text, undo: self.messages.append(text)

    def test_the_words_it_changes_are_listed_and_one_can_be_stopped(self):
        write(corrections.path(), "ngosen-corrections 1\nbaon\tbạn\ncvais\tcái\n")
        self.page.refresh_status()
        rows = self.page.correction_rows
        self.assertEqual(
            [(r.get_title(), r.get_subtitle()) for r in rows], [("baon", "bạn"), ("cvais", "cái")]
        )
        self.assertEqual(self.page.corrections_list.get_subtitle(), "Words it changes: 2.")
        self.page.drop_correction("cvais")
        self.assertEqual(self.messages, ["cvais stays as typed from now on."])
        self.assertEqual([r.get_title() for r in self.page.correction_rows], ["baon"])
        self.assertEqual(
            corrections.read_file(corrections.path()), [corrections.Correction("baon", "bạn")]
        )

    def test_buttons_work_with_guessing_off(self):
        self.assertTrue(self.typing.rows["LearnDiacritics"].get_visible())
        self.assertTrue(self.page.learned_row.get_visible())
        self.assertEqual(self.page.learned_row.get_subtitle(), "Phrases learned: 4.")

    def test_the_chosen_choice_is_shown_whole(self):
        row = self.window.quick.rows["W2U"]

        def shown(widget):
            # Labels on the row itself; the list it opens has its own.
            if isinstance(widget, Gtk.Popover):
                return []
            labels = [widget] if isinstance(widget, Gtk.Label) else []
            child = widget.get_first_child()
            while child:
                labels += shown(child)
                child = child.get_next_sibling()
            return labels

        model = row.get_model()
        for index in range(model.get_n_items()):
            name = model.get_string(index)
            row.set_selected(index)
            settle_until()
            labels = [label for label in shown(row) if label.get_label() == name]
            self.assertTrue(labels, name)
            for label in labels:
                self.assertEqual(label.get_ellipsize(), Pango.EllipsizeMode.NONE, name)

    def test_view_shows_and_hides(self):
        self.assertFalse(self.page.learned_view.get_visible())
        self.page.view_button.emit("clicked")
        self.assertTrue(self.page.learned_view.get_visible())
        self.assertFalse(self.page.learned_text.get_editable())
        buffer = self.page.learned_text.get_buffer()
        text = buffer.get_text(buffer.get_start_iter(), buffer.get_end_iter(), False)
        self.assertIn("ngó sen", text)
        self.assertEqual(self.page.view_button.get_label(), "Hide")
        self.page.view_button.emit("clicked")
        self.assertFalse(self.page.learned_view.get_visible())

    def test_forget_asks_first(self):
        self.assertTrue(self.page.forget_button.has_css_class("destructive-action"))
        dialog = self.page.confirm_forget()
        dialog.emit("response", "cancel")
        self.assertTrue(os.path.exists(self.file))
        dialog.force_close()
        dialog = self.page.confirm_forget()
        self.assertEqual(
            dialog.get_response_appearance("forget"), Adw.ResponseAppearance.DESTRUCTIVE
        )
        dialog.emit("response", "forget")
        dialog.force_close()
        self.assertFalse(os.path.exists(self.file))
        self.assertEqual(self.messages, ["Forgot everything Đoán dấu learned."])
        self.assertEqual(self.page.learned_row.get_subtitle(), "Nothing learned yet.")

    def test_a_failed_forget_keeps_the_file(self):
        self.dbus.ngosen_answers = {"ForgetLearned": TOO_OLD}
        self.page.forget()
        self.assertTrue(os.path.exists(self.file))
        self.assertIn("Restart fcitx5", self.messages[0])

    def test_how_it_learns_lists_every_line(self):
        lines = self.page.how_it_learns_lines
        self.assertEqual([label.get_label() for label in lines], learned.how_it_learns())

    def test_missing_table_note(self):
        self.assertFalse(self.typing.table_note.get_visible())
        self.dbus.ngosen_answers = {"DiacriticsStatus": ("missing", "")}
        self.typing.refresh_status()
        self.assertTrue(self.typing.table_note.get_visible())

    def test_typing_sums_it_up_and_opens_the_page(self):
        row = self.typing.learned_row
        self.assertTrue(row.get_visible())
        self.assertTrue(row.get_activatable())
        self.assertEqual(
            row.get_subtitle(), "Phrases learned: 4. It changes no word you typed over yet."
        )
        row.emit("activated")
        self.assertEqual(self.window.stack.get_visible_child_name(), "learned")
        self.assertTrue(self.window.back.get_visible())
        self.assertEqual(self.window.back.page_name, "typing")


if __name__ == "__main__":
    unittest.main()


@unittest.skipUnless(CAN_RUN, "needs GTK 4, libadwaita 1.5 and NGOSEN_WINDOW_TESTS")
class GtkLearnedWordsTest(unittest.TestCase):
    def setUp(self):
        Adw.init()
        isolate(self)
        self.dbus = FakeDBusHandler()
        self.dbus.ngosen_answers = {
            "LearnedNewWords": (True, "côg\t2\ngemini\t5"),
            "ForgetLearnedWord": ("forgotten", ""),
            "ReloadMyWords": ("loaded", ""),
            "SaveLearned": ("unchanged", ""),
            "ImportLearned": ("imported", ""),
        }
        self.window = window.Window(None, self.dbus)
        self.addCleanup(self.window.destroy)
        self.window.present()
        settle_until()
        self.typing = self.window.typing
        self.page = self.window.learned
        self.messages = []
        self.page.show_message = lambda text, undo: self.messages.append(text)
        self.words = self.page.learned_words
        self.addCleanup(lambda: os.path.exists(my_words.path()) and os.remove(my_words.path()))

    def test_new_words_are_listed_found_and_forgotten(self):
        self.page.refresh_status()
        self.assertEqual(self.words.list.get_subtitle(), "New words learned: 2.")
        self.assertEqual([r.get_title() for r in self.words.word_rows], ["côg", "gemini"])
        self.words.search.set_text("GEM")
        self.assertEqual([r.get_title() for r in self.words.word_rows], ["gemini"])
        self.words.forget("côg")
        self.assertIn("ForgetLearnedWord", self.dbus.ngosen_calls)
        self.assertIn("learned again", self.messages[-1])

    def test_own_words_are_added_and_removed(self):
        self.words.phrase.set_text(" công ty  Ngó Sen ")
        self.words.add()
        self.assertEqual(my_words.read(my_words.path()), ["công ty Ngó Sen"])
        self.assertEqual([r.get_title() for r in self.words.phrase_rows], ["công ty Ngó Sen"])
        self.assertEqual(self.words.phrase.get_text(), "")
        self.words.remove("công ty Ngó Sen")
        self.assertEqual(self.words.phrase_rows, [])

    def test_a_saved_file_adds_back(self):
        write(learned.path(), SAVED)
        self.addCleanup(learned.remove_files, learned.path())
        path = os.path.join(os.path.dirname(learned.path()), "out.json")
        self.addCleanup(os.remove, path)
        self.words.export_to(path)
        self.words.import_from(path)
        self.assertEqual(self.messages[-1], "Added what the file holds.")

    def test_the_backup_asks_about_learned_words_unticked(self):
        dialog = self.window.choose_backup_file()
        settle_until()
        tick = dialog.get_extra_child()
        self.assertFalse(tick.get_active())
        dialog.close()
