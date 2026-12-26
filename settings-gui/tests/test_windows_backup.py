# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import copy
import json
import os
import tempfile
import unittest
from unittest import mock

# fake_fcitx puts the settings window on sys.path, so it has to come first.
# isort: off
import fake_fcitx
from chat_sample import ChatEngine
from core import backup, dictionary, my_words
from core.settings_snapshot import local_dict_path

# isort: on

LEARNED = "timsen-personal 1\n1\t3\tgemini\n"
META = {"app": "ngosen", "edition": "windows", "version": 1, "program": "1.2.0", "made": "x"}


def windows(**part):
    return {"meta": dict(META), "windows": part}


class Case(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        env = mock.patch.dict(os.environ, {"XDG_DATA_HOME": os.path.join(self.folder, "data")})
        env.start()
        self.addCleanup(env.stop)
        self.bundled = os.path.join(self.folder, "bundled")
        with open(self.bundled, "w", encoding="utf-8") as f:
            f.write("an\nba\n")
        paths = mock.patch.object(dictionary, "BUNDLED_PATHS", [self.bundled])
        paths.start()
        self.addCleanup(paths.stop)

    def load(self, data, encoding="utf-8"):
        path = os.path.join(self.folder, "b.json")
        with open(path, "w", encoding=encoding) as f:
            json.dump(data, f)
        return backup.load(path)

    def own_words(self):
        path = local_dict_path()
        return dictionary.read_words(path) if os.path.exists(path) else None


class SettingsTest(Case):
    def config(self, **settings):
        return self.load(windows(settings=settings))["config"]

    def test_every_setting_gets_its_name_and_value_here(self):
        for name, value, ours, expected in (
            ("InputMethod", "Microsoft layout", "InputMethod", "Microsoft layout"),
            ("ModernStyle", "0", "ModernStyle", "False"),
            ("ShortFinals", "1", "ShortFinals", "True"),
            ("ShortOnsets", "1", "ShortOnsets", "True"),
            ("PreferEnglish", "1", "PreferEnglish", "True"),
            ("FixMisspellings", "0", "FixMisspellings", "False"),
            ("Macros", "1", "EnableMacro", "True"),
            ("CapitalizeMacros", "0", "CapitalizeMacro", "False"),
            ("W2U", "non-start", "W2U", "Non-Start"),
            ("BracketTransform", "everywhere", "BracketTransform", "Everywhere"),
            ("OutputCharset", "VNI Windows", "OutputCharset", "VNI Windows"),
            ("ConvertFrom", "Unicode tổ hợp", "ConvertFrom", "Unicode tổ hợp"),
            ("LockWordKey", "shift", "LockWordModifier", "Shift"),
            ("LockWordKey", "off", "LockWordModifier", "Disabled"),
            ("TrayIcon", "letters", "TrayIconKind", "V / E"),
            ("ConvertCase", "3", "ConvertCase", "Sentence case"),
            ("ConvertHotkey", "ctrl+shift+f9", "ConvertKey", {"0": "Control+Shift+F9"}),
            ("ConvertHotkey", "off", "ConvertKey", {}),
        ):
            with self.subTest(name=name, value=value):
                self.assertEqual(self.config(**{name: value}), {ours: expected})

    def test_the_values_are_ones_fcitx5_takes(self):
        from core.catalog import HIDDEN_DEFAULTS

        from core import windows_backup

        kinds = {}

        def walk(node):
            if isinstance(node, dict):
                for child in node.values():
                    walk(child)
            elif isinstance(node, list):
                if len(node) == 5 and isinstance(node[0], str):
                    kinds[node[0]] = (node[1], node[4].get("Enum") if node[4] else None)
                else:
                    for child in node:
                        walk(child)

        walk(fake_fcitx.METADATA)
        # fcitx5 still reads the settings the window hides.
        kinds.update(dict.fromkeys(HIDDEN_DEFAULTS, ("Boolean", None)))
        for name, (ours, values) in windows_backup.SETTINGS.items():
            with self.subTest(name):
                kind, choices = kinds[ours]
                if choices:
                    self.assertLessEqual(set(values.values()), set(choices.values()))
                else:
                    self.assertIn(kind, ("Boolean", "List|Key"))

    def test_a_setting_never_changed_there_stays_as_it_is_here(self):
        target = fake_fcitx.FakeDBusHandler({"ModernStyle": "False", "FixTypos": "True"})
        before = copy.deepcopy(target.values)
        data = self.load(windows(settings={"ModernStyle": None, "GuessDiacritics": "1"}))
        self.assertTrue(backup.apply(target, data))
        # Neither of the upgrades an older Linux backup needs may touch the rest.
        self.assertEqual(target.values, {**before, "GuessDiacritics": "True"})

    def test_capitals_never_turned_on_there_are_off_here(self):
        name = "AutoCapitalizeAfterPunctuation"
        lines = "CapitalizeStartOfText"
        self.assertEqual(self.config(**{name: None}), {name: "False", lines: "False"})
        self.assertEqual(self.config(**{name: "1"}), {name: "True", lines: "True"})

    def test_capitals_at_a_line_start_have_their_own_switch(self):
        name, theirs = "AutoCapitalizeAfterPunctuation", "CapitalizeLineStart"
        ours = "CapitalizeStartOfText"
        for sentence, line, want in (
            ("1", "0", ("True", "False")),
            ("0", "1", ("False", "True")),
            ("1", None, ("True", "False")),
            (None, "1", ("False", "True")),
        ):
            with self.subTest(sentence=sentence, line=line):
                config = self.config(**{name: sentence, theirs: line})
                self.assertEqual(config, {name: want[0], ours: want[1]})

    def test_an_unknown_line_start_value_leaves_the_switch_here_alone(self):
        name = "AutoCapitalizeAfterPunctuation"
        found = self.load(windows(settings={name: "0", "CapitalizeLineStart": "7"}))
        self.assertEqual(found["config"], {name: "False"})
        self.assertEqual(found["meta"]["skipped"], 1)

    def test_chat_abbreviations_never_turned_off_there_are_on_here(self):
        name = "ChatShorthand"
        self.assertEqual(self.config(**{name: None}), {name: "True"})
        self.assertEqual(self.config(**{name: "0"}), {name: "False"})

    def test_typo_fixing_never_turned_off_there_is_on_here(self):
        name = "FixTypos"
        self.assertEqual(self.config(**{name: None}), {name: "True"})
        self.assertEqual(self.config(**{name: "0"}), {name: "False"})

    def test_what_was_never_turned_on_in_1_4_is_off_here(self):
        names = ("ChatShorthand", "FixTypos")
        for program, expected in (
            ("1.3.1", "True"),
            ("1.4.0", "False"),
            ("1.10.0", "False"),
            ("2.0.0", "False"),
            ("", "True"),
            (None, "True"),
        ):
            with self.subTest(program):
                data = windows(settings=dict.fromkeys(names))
                data["meta"]["program"] = program
                self.assertEqual(self.load(data)["config"], dict.fromkeys(names, expected))

    def test_what_has_no_place_here_is_counted(self):
        data = self.load(
            windows(
                settings={"ModernStyle": "1", "InputMethod": "Dvorak", "New": "1", "Log": "1"},
            )
        )
        self.assertEqual(data["config"], {"ModernStyle": "True"})
        self.assertEqual(data["meta"]["skipped"], 2)
        line = backup.restored_line("/x/b.json", data)
        self.assertIn("b.json", line)
        self.assertIn("2", line)


class ListsTest(Case):
    def test_abbreviations_turned_off_there_are_off_here(self):
        target = ChatEngine(kept=["ae"])
        data = self.load(windows(keptAbbreviations=["KO", "gone"]))
        self.assertEqual(data["meta"]["skipped"], 0)
        self.assertTrue(backup.apply(target, data))
        self.assertEqual(target.kept, {"ko"})

    def test_a_file_without_them_leaves_the_ones_here(self):
        target = ChatEngine(kept=["ae"])
        self.assertTrue(backup.apply(target, self.load(windows(settings={"ModernStyle": "1"}))))
        self.assertEqual(target.kept, {"ae"})

    def test_macros_replace_the_table_and_an_empty_list_leaves_it(self):
        mine = [{"Key": "vn", "Value": "Việt Nam"}]
        target = fake_fcitx.FakeDBusHandler(sub_configs={"ngosen-macro": mine})
        data = windows(settings={"ModernStyle": "1"}, macros=[])
        self.assertTrue(backup.apply(target, self.load(data)))
        self.assertEqual(target.sub_configs["ngosen-macro"], mine)
        data = windows(macros=[{"key": "kg", "text": "khô gà"}, {"key": "a b", "text": "x"}])
        loaded = self.load(data)
        self.assertTrue(backup.apply(target, loaded))
        self.assertEqual(target.sub_configs["ngosen-macro"], [{"Key": "kg", "Value": "khô gà"}])
        self.assertEqual(loaded["meta"]["skipped"], 1)

    def test_words_join_the_packaged_ones(self):
        target = fake_fcitx.FakeDBusHandler()
        self.assertTrue(backup.apply(target, self.load(windows(words=["tbong", "ba"]))))
        self.assertEqual(self.own_words(), ["an", "ba", "tbong"])

    def test_words_join_those_the_user_added_here(self):
        dictionary.write_words(local_dict_path(), ["an", "kts"])
        target = fake_fcitx.FakeDBusHandler()
        self.assertTrue(backup.apply(target, self.load(windows(words=["tbong"]))))
        self.assertEqual(self.own_words(), ["an", "kts", "tbong"])

    def test_no_new_word_makes_no_dictionary_of_the_users_own(self):
        target = fake_fcitx.FakeDBusHandler()
        data = windows(settings={"ModernStyle": "1"}, words=[])
        self.assertTrue(backup.apply(target, self.load(data)))
        self.assertTrue(backup.apply(target, self.load(windows(words=["ba"]))))
        self.assertIsNone(self.own_words())

    def test_words_join_a_dictionary_the_user_emptied(self):
        dictionary.write_words(local_dict_path(), [])
        target = fake_fcitx.FakeDBusHandler()
        self.assertTrue(backup.apply(target, self.load(windows(words=["tbong"]))))
        self.assertEqual(self.own_words(), ["tbong"])

    def test_text_with_control_characters_is_left_out(self):
        data = windows(macros=[{"key": "kg", "text": "a\u0000"}], words=["b\u0000", "tbong"])
        loaded = self.load(data)
        self.assertNotIn("macros", loaded)
        self.assertEqual(loaded["dictionary_added"], ["tbong"])
        self.assertEqual(loaded["meta"]["skipped"], 2)

    def test_without_the_packaged_words_none_are_written(self):
        os.remove(self.bundled)
        target = fake_fcitx.FakeDBusHandler()
        self.assertFalse(backup.apply(target, self.load(windows(words=["tbong"]))))
        self.assertIsNone(self.own_words())

    def test_words_are_also_kept_from_typo_fixes(self):
        target = fake_fcitx.FakeDBusHandler()
        data = self.load(windows(words=["tbong"]))
        self.assertIn("Undo", backup.learned_note(target, data))
        self.assertEqual(my_words.read(my_words.path()), ["tbong"])

    def test_learned_words_the_engine_would_refuse_change_nothing(self):
        data = windows(settings={"ModernStyle": "1"}, learned=LEARNED + "2\t3\tgemini\n")
        with self.assertRaises(ValueError):
            self.load(data)

    def test_learned_words_are_handed_to_the_engine(self):
        target = fake_fcitx.FakeDBusHandler()
        target.ngosen_answers = {"ImportLearned": ("imported", "")}
        data = self.load(windows(learned=LEARNED))
        self.assertEqual(data["learned"], {"dictionary": LEARNED, "my_words": ""})
        self.assertIn("Undo", backup.learned_note(target, data))
        self.assertEqual(target.ngosen_calls, ["ImportLearned"])


class RefusedTest(Case):
    def test_damaged_and_newer_files_are_refused(self):
        newer = windows(settings={"ModernStyle": "1"})
        newer["meta"]["version"] = 2
        for data in (
            newer,
            {"windows": {"settings": {"ModernStyle": "1"}}},
            {"meta": META, "windows": []},
            windows(),
            windows(settings=[]),
            {**windows(words=["tbong"]), "meta": {"edition": "ibus", "version": 1}},
            # Windows takes no macro without a text.
            windows(macros=[{"key": "kg", "text": ""}]),
            windows(settings={"ModernStyle": "1"}, macros={}),
            windows(macros=[{"key": "a"}]),
            windows(words=[5]),
            windows(words=["a\ud800"]),
            windows(learned={}),
            windows(settings={"ModernStyle": "1"}, learned="other 1\nbroken"),
            # D-Bus cannot carry it, so it would fail with the settings already changed.
            windows(learned=LEARNED + "1\t1\ta\u0000\n"),
            {"config": {}, "dictionary_added": ["\ud800"]},
            windows(learned="other 1\n1\t3\tgemini\n"),
            # Linux lists beside the Windows part are not read.
            {**windows(), "macros": [{"Key": "a", "Value": "b"}]},
        ):
            with self.subTest(data):
                with self.assertRaises(ValueError):
                    self.load(data)

    def test_a_byte_order_mark_is_no_damage(self):
        data = windows(settings={"ModernStyle": "0"})
        self.assertEqual(self.load(data, "utf-8-sig")["config"], {"ModernStyle": "False"})


class ExportTest(Case):
    def export(self):
        path = os.path.join(self.folder, "out.json")
        backup.export(fake_fcitx.FakeDBusHandler(), path)
        with open(path, encoding="utf-8") as f:
            return json.load(f), backup.load(path)

    def test_the_words_added_here_are_listed_apart(self):
        dictionary.write_words(local_dict_path(), ["an", "tbong"])
        written, loaded = self.export()
        self.assertEqual(written["dictionary"], "an\ntbong\n")
        self.assertEqual(written["dictionary_added"], ["tbong"])
        # Restoring here keeps the whole list, with the packaged words the user removed left out.
        dictionary.write_words(local_dict_path(), ["khac"])
        self.assertTrue(backup.apply(fake_fcitx.FakeDBusHandler(), loaded))
        self.assertEqual(self.own_words(), ["an", "tbong"])

    def test_without_the_packaged_words_nothing_is_called_added(self):
        dictionary.write_words(local_dict_path(), ["an", "tbong"])
        with open(self.bundled, "wb") as f:
            f.write(b"\xff\n")
        self.assertNotIn("dictionary_added", self.export()[0])
        os.remove(self.bundled)
        self.assertNotIn("dictionary_added", self.export()[0])


if __name__ == "__main__":
    unittest.main()
