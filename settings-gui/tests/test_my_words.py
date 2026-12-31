# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import json
import os
import shutil
import stat
import tempfile
import unittest

# fake_fcitx puts the settings window on sys.path, so it has to come first.
# isort: off
from fake_fcitx import FakeDBusHandler
from core import backup, learned, my_words
from core.ngosen_call import TOO_OLD
from learned_sample import SAVED, write

# isort: on


def mode(file):
    return stat.S_IMODE(os.stat(file).st_mode)


class Folder(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder)
        self.fake = FakeDBusHandler()
        self.file = os.path.join(self.folder, "my-words")


class MyWordsTest(Folder):
    def words(self):
        return my_words.MyWords(self.fake, self.file)

    def test_the_file_sits_beside_what_was_learned(self):
        env = {"XDG_DATA_HOME": "/data"}
        self.assertEqual(my_words.path(env), "/data/ngosen/my-words")
        self.assertEqual(os.path.dirname(learned.path(env)), "/data/ngosen")

    def test_phrases_are_tidied_and_kept_once_case_aside(self):
        text = my_words.HEADER + "\n  công ty   Ngó Sen\n\nCông ty ngó sen\ngemini\n"
        self.assertEqual(my_words.parse(text), ["công ty Ngó Sen", "gemini"])
        self.assertEqual(my_words.parse("gemini\n"), [], "a file without its header")

    def test_adding_writes_a_private_file_and_tells_ngosen(self):
        self.fake.ngosen_answers = {"ReloadMyWords": ("loaded", "")}
        self.assertEqual(self.words().add(" gemini "), (True, "Added gemini."))
        self.assertEqual(self.words().add("Gemini")[0], True)
        self.assertEqual(my_words.read(self.file), ["gemini"])
        self.assertEqual(mode(self.file), 0o600)
        self.assertEqual(self.fake.ngosen_calls, ["ReloadMyWords", "ReloadMyWords"])

    def test_a_file_that_cannot_be_understood_is_left_alone(self):
        saved = (b"gemini\n", b"ngosen-my-words 2\ngemini\n", b"ngosen-my-words 1\ncaf\xe9\n")
        for data in saved:
            with open(self.file, "wb") as f:
                f.write(data)
            with self.subTest(data):
                self.assertIsNone(self.words().phrases()[0])
                self.assertFalse(self.words().add("zorvek")[0])
                self.assertFalse(self.words().remove("gemini")[0])
                with open(self.file, "rb") as f:
                    self.assertEqual(f.read(), data)

    def test_a_byte_order_mark_from_an_editor_keeps_the_words(self):
        with open(self.file, "wb") as f:
            f.write(b"\xef\xbb\xbfngosen-my-words 1\ngemini\n")
        self.assertTrue(self.words().add("zorvek")[0])
        with open(self.file, "rb") as f:
            self.assertEqual(f.read(), b"ngosen-my-words 1\ngemini\nzorvek\n")

    def test_an_empty_file_holds_no_words(self):
        open(self.file, "w").close()
        self.assertEqual(my_words.read(self.file), [])

    def test_a_phrase_must_be_short_and_not_empty(self):
        self.assertFalse(self.words().add("   ")[0])
        self.assertFalse(self.words().add("một hai ba bốn năm sáu bảy")[0])
        self.assertFalse(os.path.exists(self.file))

    def test_with_ngosen_not_running_the_file_is_read_when_it_starts(self):
        self.assertEqual(self.words().add("gemini")[0], True)
        self.assertEqual(self.words().remove("gemini")[0], True)
        self.assertEqual(self.words().phrases(), ([], None))

    def test_an_old_ngosen_is_told(self):
        self.fake.ngosen_answers = {"ReloadMyWords": TOO_OLD}
        added, line = self.words().add("gemini")
        self.assertFalse(added)
        self.assertIn("older", line)


class NewWordsTest(Folder):
    def test_the_running_ngosen_lists_them(self):
        self.fake.ngosen_answers = {"LearnedNewWords": (True, "gemini\t4\nbroken\nzorvek\t1")}
        self.assertEqual(
            learned.NewWords(self.fake).entries(), ([("gemini", 4), ("zorvek", 1)], None)
        )

    def test_the_users_own_words_are_not_offered_to_forget(self):
        my_words.write(self.file, ["công ty Gemini"])
        self.fake.ngosen_answers = {"LearnedNewWords": (True, "gemini\t4\nzorvek\t1\nzz\t²")}
        self.assertEqual(learned.NewWords(self.fake, self.file).entries(), ([("zorvek", 1)], None))

    def test_with_guessing_closed_they_cannot_be_listed(self):
        self.fake.ngosen_answers = {"LearnedNewWords": (False, "")}
        found, why = learned.NewWords(self.fake).entries()
        self.assertIsNone(found)
        self.assertIn("Turn on", why)
        self.fake.ngosen_answers = {}
        self.assertIn("Start fcitx5", learned.NewWords(self.fake).entries()[1])

    def test_forgetting_asks_the_running_ngosen(self):
        self.fake.ngosen_answers = {"ForgetLearnedWord": ("forgotten", "")}
        forgot, line = learned.NewWords(self.fake).forget("côg")
        self.assertTrue(forgot)
        self.assertIn("learned again", line)
        self.fake.ngosen_answers = {"ForgetLearnedWord": ("failed", "disk full")}
        self.assertEqual(
            learned.NewWords(self.fake).forget("côg"), (False, "Could not forget it: disk full")
        )


class ExportTest(Folder):
    def setUp(self):
        super().setUp()
        self.learned_file = os.path.join(self.folder, "learned-diacritics")
        write(self.learned_file, SAVED)
        my_words.write(self.file, ["gemini"])
        self.out = os.path.join(self.folder, "out.json")

    def test_a_file_of_learned_words_is_private_and_loads_back(self):
        # A file already there keeps its mode unless it is set again.
        with open(self.out, "w") as f:
            f.write("{}")
        os.chmod(self.out, 0o644)
        written, _line = learned.Learned(self.fake, self.learned_file).export(self.out)
        self.assertTrue(written)
        self.assertEqual(mode(self.out), 0o600)
        data = learned.load(self.out)
        self.assertEqual(data["dictionary"], SAVED)
        self.assertEqual(my_words.parse(data["my_words"]), ["gemini"])

    def test_export_saves_first_so_nothing_learned_lately_is_missed(self):
        self.fake.ngosen_answers = {"SaveLearned": ("failed", "disk full")}
        written, line = learned.Learned(self.fake, self.learned_file).export(self.out)
        self.assertFalse(written)
        self.assertIn("disk full", line)
        self.assertFalse(os.path.exists(self.out))

    def test_a_settings_backup_is_not_a_file_of_learned_words(self):
        with open(self.out, "w") as f:
            json.dump({"dictionary": SAVED, "meta": {"version": 1}}, f)
        with self.assertRaises(ValueError):
            learned.load(self.out)

    def test_damaged_parts_are_refused(self):
        for data in (5, {"dictionary": 5}, {"dictionary": "not a dictionary\n"}):
            with self.assertRaises(ValueError):
                learned.checked(data)

    def test_damaged_words_of_the_users_own_are_refused(self):
        for mine in ("gemini\n", my_words.text(["a\0b"]), my_words.text(["a\ud800"])):
            with self.subTest(ascii(mine)), self.assertRaises(ValueError):
                learned.checked({"dictionary": SAVED, "my_words": mine})

    def test_a_dictionary_the_engine_would_refuse_is_refused(self):
        head = learned.DICTIONARY_HEADER + "\n"
        for line in (
            "2\t3\tgemini",
            "4\t1\ta\tb\tc\td",
            "1\tx\tgemini",
            "1",
            "",
            f"1\t{2**41}\ta",
            "1\t3\ta\0b",
            "+1\t3\ta",
            "1\t3",
        ):
            with self.subTest(line), self.assertRaises(ValueError):
                learned.checked({"dictionary": f"{head}1\t3\tgemini\n{line}\n"})
        for text in (
            "",
            head,
            SAVED,
            SAVED.rstrip("\n"),
            f"{head}2\t1\t<s>\tgemini\n",
        ):
            with self.subTest(text):
                self.assertEqual(learned.checked({"dictionary": text})["dictionary"], text)

    def test_taking_in_merges_the_words_and_sends_the_counts(self):
        sent = []
        answers = {"ReloadMyWords": ("loaded", ""), "ImportLearned": ("imported", "")}
        self.fake.call_ngosen = lambda method, *args: (
            sent.append((method, *args)) or answers[method]
        )
        data = {"dictionary": SAVED, "my_words": my_words.text(["Gemini", "công ty"])}
        done, _line = learned.Learned(self.fake, self.learned_file).take_in(data)
        self.assertTrue(done)
        self.assertEqual(my_words.read(self.file), ["gemini", "công ty"])
        self.assertEqual(sent, [("ReloadMyWords",), ("ImportLearned", SAVED)])

    def test_a_file_with_nothing_to_take_in_says_so(self):
        dictionary = learned.DICTIONARY_HEADER + "\nmalformed row\n1\t²\tzorvek\n"
        done, line = learned.Learned(self.fake, self.learned_file).take_in(
            {"dictionary": dictionary}
        )
        self.assertFalse(done)
        self.assertIn("no learned words", line)
        self.assertEqual(getattr(self.fake, "ngosen_calls", []), [])

    def test_a_file_someone_holds_open_does_not_get_the_new_words(self):
        with open(self.out, "w") as f:
            f.write("{}")
        with open(self.out) as held:
            self.assertTrue(learned.Learned(self.fake, self.learned_file).export(self.out)[0])
            self.assertEqual(held.read(), "{}")
        self.assertEqual(mode(self.out), 0o600)

    def test_taking_in_with_guessing_closed_says_what_to_do(self):
        self.fake.ngosen_answers = {"ImportLearned": ("closed", "")}
        done, line = learned.Learned(self.fake, self.learned_file).take_in({"dictionary": SAVED})
        self.assertFalse(done)
        self.assertIn("Turn on", line)


class BackupTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder)
        self.path = os.path.join(self.folder, "b.json")
        write(learned.path(), SAVED)
        self.addCleanup(os.remove, learned.path())

    def test_learned_words_are_left_out_unless_asked_for(self):
        backup.export(FakeDBusHandler(), self.path)
        self.assertNotIn("learned", backup.load(self.path))
        self.assertIsNone(backup.take_in_learned(FakeDBusHandler(), backup.load(self.path)))

    def test_learned_words_asked_for_come_back_and_the_file_is_private(self):
        backup.export(FakeDBusHandler(), self.path, with_learned=True)
        self.assertEqual(mode(self.path), 0o600)
        data = backup.load(self.path)
        self.assertEqual(data["learned"]["dictionary"], SAVED)
        target = FakeDBusHandler()
        target.ngosen_answers = {"ImportLearned": ("imported", "")}
        self.assertEqual(backup.take_in_learned(target, data)[0], True)
        self.assertIn("ImportLearned", target.ngosen_calls)

    def test_a_backup_with_damaged_learned_words_is_refused(self):
        with open(self.path, "w") as f:
            json.dump({"config": {}, "learned": {"dictionary": 5}}, f)
        with self.assertRaises(ValueError):
            backup.load(self.path)


if __name__ == "__main__":
    unittest.main()
