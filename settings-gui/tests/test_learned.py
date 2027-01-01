# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import unittest
from unittest import mock

from core.ngosen_call import NO_REPLY, NOT_LOADED, NOT_RUNNING, TOO_OLD
from learned_sample import SAVED, write
from qtpy.QtWidgets import QLabel, QLineEdit, QPlainTextEdit, QPushButton
from support import FakeDBusHandler, app, shown  # noqa: F401
from ui.pages import learned_page
from ui.pages.dynamic_settings import DynamicSettingsPage, SettingsCategory
from ui.pages.learned_page import LearnedPage

from core import learned


class FileTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.file = os.path.join(self.folder, "learned-diacritics")

    def test_path_is_in_ngosen_data(self):
        self.assertEqual(
            learned.path({"XDG_DATA_HOME": "/data", "HOME": "/home/a"}),
            "/data/ngosen/learned-diacritics",
        )
        self.assertEqual(
            learned.path({"HOME": "/home/a"}), "/home/a/.local/share/ngosen/learned-diacritics"
        )

    def test_how_it_learns_names_where_the_file_is(self):
        home = os.path.expanduser("~")
        file = learned.path({"HOME": home})
        lines = learned.how_it_learns(file)
        self.assertTrue(any("~/.local/share/ngosen/learned-diacritics" in line for line in lines))
        self.assertTrue(any("~/.local/share/ngosen/kept-chat-shorthand" in line for line in lines))
        self.assertTrue(any("without marks" in line and "twice" in line for line in lines))
        self.assertEqual(learned.shown_path("/data/ngosen/x", "/home/a"), "/data/ngosen/x")
        self.assertEqual(learned.shown_path("/home/ab/x", "/home/a"), "/home/ab/x")

    def test_phrases_skip_the_header_and_run_counts(self):
        found = learned.phrases(SAVED + "2\tx\tbad\tcount\n4\t1\ttoo\tlong\n")
        self.assertEqual(
            found,
            [(5, ["ngó", "sen"]), (3, ["ngó"]), (1, ["<s>", "ngó"]), (1, ["ngó", "sen", "</s>"])],
        )

    def test_a_file_with_only_its_header_holds_nothing(self):
        self.assertEqual(learned.phrases("timsen-personal 1\n"), [])

    def test_remove_files_takes_what_the_engine_leaves(self):
        names = [
            "learned-diacritics",
            ".learned-diacritics.tmp",
            "learned-diacritics.recent",
            "learned-diacritics.recent.tmp",
            "learned-diacritics.corrections",
            "learned-diacritics.corrections.tmp",
            "learned-diacritics.kept",
            "learned-diacritics.kept.tmp",
            "learned-diacritics.put-back",
            "learned-diacritics.put-back.tmp",
            "learned-diacritics.bian-keys",
            "learned-diacritics.bian-keys.tmp",
            "learned-diacritics.forgotten",
            "learned-diacritics.forgotten.tmp",
            "learned-diacritics.broken",
            "learned-diacritics.broken.2",
        ]
        kept = ["learned-diacritics.broken.x", "diacritics.timsen"]
        for name in names + kept:
            write(os.path.join(self.folder, name), "")
        learned.remove_files(self.file)
        self.assertEqual(sorted(os.listdir(self.folder)), sorted(kept))

    def test_remove_files_with_nothing_there(self):
        learned.remove_files(os.path.join(self.folder, "none", "learned-diacritics"))


class LearnedTest(unittest.TestCase):
    def setUp(self):
        self.dbus = FakeDBusHandler()
        self.file = os.path.join(tempfile.mkdtemp(), "ngosen", "learned-diacritics")
        write(self.file, SAVED)
        self.learned = learned.Learned(self.dbus, self.file)

    def answer(self, **answers):
        self.dbus.ngosen_answers = answers

    def test_forgetting_without_a_running_ngosen_removes_the_file(self):
        for name in NOT_RUNNING + NOT_LOADED:
            with self.subTest(name=name):
                write(self.file, SAVED)
                self.answer(ForgetLearned=name)
                forgot, line = self.learned.forget()
                self.assertTrue(forgot, line)
                self.assertFalse(os.path.exists(self.file))

    def test_forgetting_without_a_running_ngosen_leaves_the_kept_abbreviations(self):
        # Which ones stay as typed is the user's pick on the Macros page, not something learned.
        kept = os.path.join(os.path.dirname(self.file), "kept-chat-shorthand")
        names = (kept, kept + ".tmp", kept + ".forgets")
        for name in NOT_RUNNING + NOT_LOADED:
            with self.subTest(name=name):
                write(self.file, SAVED)
                for each in names:
                    write(each, "ko\t2\n")
                self.answer(ForgetLearned=name)
                forgot, line = self.learned.forget()
                self.assertTrue(forgot, line)
                self.assertEqual([os.path.exists(each) for each in names], [True] * 3)

    def test_forgetting_keeps_the_file_while_ngosen_may_hold_more(self):
        lines = {
            TOO_OLD: "Restart fcitx5",
            NO_REPLY: "may not have forgotten",
            None: "No desktop session bus",
            "org.freedesktop.DBus.Error.AccessDenied": "Could not forget",
        }
        for name, line in lines.items():
            with self.subTest(name=name):
                self.answer(ForgetLearned=name)
                forgot, said = self.learned.forget()
                self.assertFalse(forgot)
                self.assertIn(line, said)
                self.assertTrue(os.path.exists(self.file))

    def test_forgetting_is_left_to_the_running_ngosen(self):
        self.answer(ForgetLearned=(True, ""))
        self.assertEqual(self.learned.forget(), (True, "Forgot everything Đoán dấu learned."))
        # It removes the file itself, after dropping what it holds.
        self.assertTrue(os.path.exists(self.file))
        self.answer(ForgetLearned=(False, "No space left on device"))
        forgot, line = self.learned.forget()
        self.assertFalse(forgot)
        self.assertIn("No space left on device", line)

    def test_status_counts_after_saving(self):
        self.answer(DiacriticsStatus=("loaded", ""), SaveLearned=("saved", ""))
        self.assertEqual(self.learned.status(), ("Phrases learned: 4.", False, False))
        self.assertEqual(self.dbus.ngosen_calls, ["DiacriticsStatus", "SaveLearned"])

    def test_status_without_a_running_ngosen_reads_the_file(self):
        self.assertEqual(self.learned.status().line, "Phrases learned: 4.")
        os.remove(self.file)
        self.assertEqual(self.learned.status().line, "Nothing learned yet.")

    def test_status_says_what_went_wrong(self):
        self.answer(DiacriticsStatus=("loaded", "bad line 3"))
        status = self.learned.status()
        self.assertTrue(status.error)
        self.assertIn("bad line 3", status.line)
        self.assertIn("Forget all", status.line)
        self.answer(DiacriticsStatus=("loaded", ""), SaveLearned=("failed", "Permission denied"))
        status = self.learned.status()
        self.assertTrue(status.error)
        self.assertIn("Permission denied", status.line)

    def test_status_tells_a_missing_table(self):
        self.answer(DiacriticsStatus=("missing", ""))
        self.assertTrue(self.learned.status().table_missing)
        self.answer(DiacriticsStatus=("off", ""))
        self.assertFalse(self.learned.status().table_missing)

    def test_view_shows_phrases_most_seen_first(self):
        text, failed = self.learned.view()
        self.assertIsNone(failed)
        self.assertEqual(
            [line.split() for line in text.splitlines()],
            [
                ["5", "ngó", "sen"],
                ["3", "ngó"],
                ["1", "(start)", "ngó"],
                ["1", "ngó", "sen", "(end)"],
            ],
        )

    def test_only_a_ngosen_not_running_leaves_the_file_as_all_of_it(self):
        lines = {
            TOO_OLD: "Restart fcitx5",
            NO_REPLY: "did not answer",
            None: "No desktop session bus",
        }
        for name, line in lines.items():
            with self.subTest(name=name):
                self.answer(SaveLearned=name)
                status = self.learned.status()
                self.assertTrue(status.error)
                self.assertIn(line, status.line)
                text, failed = self.learned.view()
                self.assertIsNone(text)
                self.assertIn(line, failed)
        for name in NOT_RUNNING + NOT_LOADED:
            with self.subTest(name=name):
                self.answer(SaveLearned=name)
                self.assertEqual(self.learned.status().line, "Phrases learned: 4.")

    def test_view_without_anything_learned(self):
        os.remove(self.file)
        self.assertEqual(self.learned.view(), ("Nothing learned yet.", None))

    def test_view_opens_nothing_when_the_save_failed(self):
        self.answer(SaveLearned=("failed", "Read-only file system"))
        text, failed = self.learned.view()
        self.assertIsNone(text)
        self.assertIn("Read-only file system", failed)


class GuessingPageTest(unittest.TestCase):
    def setUp(self):
        self.dbus = FakeDBusHandler(values={"GuessDiacritics": "False", "FixTypos": "False"})
        self.file = learned.path()
        write(self.file, SAVED)
        self.addCleanup(learned.remove_files, self.file)
        self.opened = []
        self.typing = DynamicSettingsPage(
            self.dbus, category=SettingsCategory.TYPING, open_page=self.opened.append
        )
        self.page = LearnedPage(self.dbus)
        for page in (self.typing, self.page):
            page.resize(700, 900)
            page.show()
            self.addCleanup(page.close)
        app.processEvents()
        self.messages = []
        self.page._page_message = lambda text, error=False: self.messages.append((text, error))

    def button(self, text):
        return next(b for b in self.page.findChildren(QPushButton) if b.text() == text)

    def test_the_learning_group_keeps_its_name_with_guessing_off(self):
        names = [label for label in self.typing.findChildren(QLabel) if label.text() == "Learning:"]
        self.assertEqual(len(names), 1)
        self.assertTrue(shown(names[0]))

    def test_buttons_work_with_guessing_off(self):
        self.assertTrue(shown(self.typing.control_for("LearnDiacritics")))
        self.assertTrue(shown(self.button("View")))
        self.assertTrue(self.button("View").isEnabled())
        self.assertTrue(self.button("Forget all…").isEnabled())
        self.assertEqual(self.page._learned_line.text(), "Phrases learned: 4.")

    def test_view_shows_and_hides(self):
        view = self.page.findChild(QPlainTextEdit)
        self.assertTrue(view.isHidden())
        self.button("View").click()
        self.assertFalse(view.isHidden())
        self.assertTrue(view.isReadOnly())
        self.assertIn("ngó sen", view.toPlainText())
        self.button("Hide").click()
        self.assertTrue(view.isHidden())

    def test_forget_asks_first(self):
        with mock.patch.object(learned_page, "confirm", return_value=False):
            self.button("Forget all…").click()
        self.assertTrue(os.path.exists(self.file))
        self.assertEqual(self.messages, [])
        with mock.patch.object(learned_page, "confirm", return_value=True):
            self.button("Forget all…").click()
        self.assertFalse(os.path.exists(self.file))
        self.assertEqual(self.messages, [("Forgot everything Đoán dấu learned.", False)])
        self.assertEqual(self.page._learned_line.text(), "Nothing learned yet.")

    def test_a_failed_forget_is_an_error(self):
        self.dbus.ngosen_answers = {"ForgetLearned": TOO_OLD}
        with mock.patch.object(learned_page, "confirm", return_value=True):
            self.button("Forget all…").click()
        self.assertTrue(os.path.exists(self.file))
        self.assertTrue(self.messages[0][1])

    def test_how_it_learns_opens(self):
        self.assertTrue(self.page._how_it_learns_lines.isHidden())
        self.page._how_it_learns_toggle.click()
        self.assertFalse(self.page._how_it_learns_lines.isHidden())
        shown = [label.text() for label in self.page._how_it_learns_lines.findChildren(QLabel)]
        self.assertEqual(shown, learned.how_it_learns())

    def test_missing_table_note(self):
        self.assertTrue(self.typing._table_note.isHidden())
        self.dbus.ngosen_answers = {"DiacriticsStatus": ("missing", "")}
        self.typing.refresh_status()
        self.assertFalse(self.typing._table_note.isHidden())

    def test_typing_sums_it_up_and_opens_the_page(self):
        self.assertEqual(
            self.typing._learned_line.text(),
            "Phrases learned: 4. It changes no word you typed over yet.",
        )
        link = next(
            b for b in self.typing.findChildren(QPushButton) if b.text() == "Learned words…"
        )
        self.assertTrue(shown(link))
        link.click()
        self.assertEqual(self.opened, ["learned"])
        self.assertEqual(
            [b for b in self.typing.findChildren(QPushButton) if b.text() == "View"], []
        )

    def test_an_open_list_follows_what_was_learned_while_the_page_was_away(self):
        self.button("View").click()
        before = self.page._learned_view.toPlainText()
        self.page.hide()
        write(self.file, SAVED.replace("2\t5\tngó\tsen\n", ""))
        self.page.show()
        self.assertNotEqual(self.page._learned_view.toPlainText(), before)

    def test_try_it_comes_last(self):
        fields = [w for w in self.typing.findChildren(QLineEdit) if w.placeholderText()]
        self.assertEqual(fields[-1].placeholderText(), "Type here to test")
        below = fields[-1].mapTo(self.typing, fields[-1].rect().topLeft()).y()
        link = next(
            b for b in self.typing.findChildren(QPushButton) if b.text() == "Learned words…"
        )
        self.assertGreater(below, link.mapTo(self.typing, link.rect().topLeft()).y())


if __name__ == "__main__":
    unittest.main()
