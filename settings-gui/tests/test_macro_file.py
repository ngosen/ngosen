# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import unittest

from core import macro_file

UNIKEY = ";DO NOT DELETE THIS LINE*** version=1 ***\nbt:biết\nhn:Hà Nội\nsđt:số điện thoại\n"
EVKEY = "\x04<<Đây là dòng làm dấu Unicode, không được sửa hoặc xoá dòng này>>\x04\r\n"


class ReadTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)

    def file(self, data, name="ukmacro.txt"):
        path = os.path.join(self.folder.name, name)
        with open(path, "wb") as f:
            f.write(data)
        return path

    def test_reads_a_unikey_file(self):
        found = macro_file.read(self.file(UNIKEY.encode()))
        self.assertEqual(
            found.entries,
            [
                {"Key": "bt", "Value": "biết"},
                {"Key": "hn", "Value": "Hà Nội"},
                {"Key": "sđt", "Value": "số điện thoại"},
            ],
        )
        self.assertEqual(found.skipped, [])

    def test_reads_the_windows_encodings(self):
        # Unikey on Windows writes a byte order mark and CRLF line ends.
        windows = UNIKEY.replace("\n", "\r\n")
        for data in (
            b"\xef\xbb\xbf" + windows.encode(),
            windows.encode("utf-16"),
            b"\xfe\xff" + windows.encode("utf-16-be"),
        ):
            found = macro_file.read(self.file(data))
            self.assertEqual([e["Key"] for e in found.entries], ["bt", "hn", "sđt"])
            self.assertEqual(found.entries[1]["Value"], "Hà Nội")

    def test_reads_an_evkey_file(self):
        text = EVKEY + ">=||≥\r\ng.h||GitHub\r\nweb||https://a.b/c||d\r\nusa||United States"
        found = macro_file.read(self.file(b"\xef\xbb\xbf" + text.encode(), "evkmacro.txt"))
        self.assertEqual(
            found.entries,
            [
                {"Key": ">=", "Value": "≥"},
                {"Key": "g.h", "Value": "GitHub"},
                {"Key": "web", "Value": "https://a.b/c||d"},
                {"Key": "usa", "Value": "United States"},
            ],
        )
        self.assertEqual(found.skipped, [])

    def test_reads_the_line_breaks_of_evkey(self):
        found = macro_file.parse(EVKEY + "sig||one\ufffe\ufffetwo\r\nko||không\r\n")
        self.assertEqual(
            found.entries, [{"Key": "sig", "Value": "one\n\ntwo"}, {"Key": "ko", "Value": "không"}]
        )
        self.assertEqual(found.skipped, [])

    def test_reads_the_tab_file_of_ngosen_for_windows(self):
        rows = {
            "warn": "DO NOT DELETE THIS LINE 😊",
            "g.h": "Git: Hub",
            "hn": "Hà Nội",
            "mau": "Dạ:\n\n1\t2",
            "vui": ": 😊",
            "muc": "  - thụt vào ",
            "tab": "    ",
            "#dc": "địa chỉ",
            ";;": "hết",
        }
        text = "".join(
            f"{k}\t{v}\r\n".replace("\n", "\ufffe", v.count("\n")) for k, v in rows.items()
        )
        text += "#đc\tx\r\n"
        read = macro_file.read(self.file(text.encode(), "Ngosen-Macros.TSV"))
        self.assertEqual({e["Key"]: e["Value"] for e in read.entries}, rows)
        self.assertEqual(read.skipped, [10])

    def test_a_file_saved_here_under_the_windows_suffix_comes_back(self):
        path = os.path.join(self.folder.name, "macros.tsv")
        macro_file.write(path, [{"Key": "hn", "Value": "Hà Nội"}])
        self.assertEqual(macro_file.read(path).entries, [{"Key": "hn", "Value": "Hà Nội"}])

    def test_a_tab_ends_no_key_in_a_unikey_file(self):
        read = macro_file.parse("hn:Hà Nội\nhn\tbad key:Not Hà Nội\nko\t:\tkhông\n")
        self.assertEqual(
            [(e["Key"], e["Value"]) for e in read.entries], [("hn", "Hà Nội"), ("ko", "không")]
        )
        self.assertEqual(read.skipped, [2])

    def test_a_text_of_several_lines_survives_a_file(self):
        entries = [
            {
                "Key": "stk",
                "Value": "VCB 0123\n\nNội dung: tên + số 😊\n- hết",
                "Scope": "Vietnamese",
            },
            {"Key": "kg", "Value": "khô gà"},
        ]
        path = os.path.join(self.folder.name, "macros.txt")
        macro_file.write(path, entries)
        found = macro_file.read(path)
        self.assertEqual(found.entries, entries)
        self.assertEqual(found.skipped, [])

    def test_windows_line_breaks_in_a_text_are_written_once(self):
        path = os.path.join(self.folder.name, "macros.txt")
        macro_file.write(path, [{"Key": "a", "Value": "one\r\ntwo"}])
        self.assertEqual(macro_file.read(path).entries, [{"Key": "a", "Value": "one\ntwo"}])

    def test_a_line_after_a_mark_is_a_macro_or_a_note(self):
        notes = "# ghi chú: của tôi\n; ghi chú: x\n;to do\n#!/bin/sh\n#\n;\n"
        found = macro_file.parse(notes + "#kg:khô gà\n;tk:số: 1\n;;:hết\n;ngosen:x\n#đc:y\n")
        self.assertEqual(
            [(e["Key"], e["Value"]) for e in found.entries],
            [("#kg", "khô gà"), (";tk", "số: 1"), (";;", "hết"), (";ngosen", "x")],
        )
        self.assertEqual(found.skipped, [11])

    def test_macros_turned_off_in_an_ibus_bamboo_file_stay_out(self):
        text = "# DO NOT DELETE THIS LINE*** version=1 ***\n#\n#vn:Việt Nam\n;kg:khô gà\nko:không\n"
        self.assertEqual(
            macro_file.parse(text), macro_file.Read([{"Key": "ko", "Value": "không"}], [])
        )

    def test_an_evkey_file_has_no_scope_lines(self):
        found = macro_file.parse(EVKEY + ";ngosen ||x\n;ngosen english hn||y\nhn||Hà Nội\n")
        self.assertEqual(
            found.entries, [{"Key": ";ngosen", "Value": "x"}, {"Key": "hn", "Value": "Hà Nội"}]
        )

    def test_keys_that_begin_with_a_mark_survive_a_file(self):
        entries = [
            {"Key": "#dc", "Value": "địa chỉ", "Scope": "English"},
            {"Key": ";;", "Value": "hết", "Scope": "Vietnamese"},
            {"Key": ";ngosen", "Value": "english hn"},
            {"Key": "hn", "Value": "Hà Nội"},
        ]
        path = os.path.join(self.folder.name, "macros.txt")
        macro_file.write(path, entries)
        self.assertEqual(macro_file.read(path), macro_file.Read(entries, []))

    def test_two_bars_split_nothing_in_a_unikey_file(self):
        found = macro_file.parse("or:a||b\n")
        self.assertEqual(found.entries, [{"Key": "or", "Value": "a||b"}])

    def test_the_unikey_linux_header_has_no_semicolon(self):
        found = macro_file.read(
            self.file(b"DO NOT DELETE THIS LINE*** version=1 ***\nko:kh\xc3\xb4ng")
        )
        self.assertEqual(found.entries, [{"Key": "ko", "Value": "không"}])
        self.assertEqual(found.skipped, [])

    def test_text_after_the_first_colon_is_kept(self):
        found = macro_file.read(self.file("gio:giờ: $TIME\n".encode()))
        self.assertEqual(found.entries, [{"Key": "gio", "Value": "giờ: $TIME"}])

    def test_reports_the_lines_it_cannot_use(self):
        text = "# ibus-bamboo comment\nbt:biết\nno colon here\nđ.t:điện thoại\nx:\n\nkq:kết quả\n"
        found = macro_file.read(self.file(text.encode()))
        self.assertEqual([e["Key"] for e in found.entries], ["bt", "kq"])
        self.assertEqual(found.skipped, [3, 4, 5])

    def test_reads_keys_with_symbols(self):
        found = macro_file.parse(">=:≥\n+-:±\nv n:x\n@gm:gmail.com\n")
        self.assertEqual([e["Key"] for e in found.entries], [">=", "+-", "@gm"])
        self.assertEqual(found.skipped, [3])

    def test_only_the_first_line_is_a_header(self):
        found = macro_file.parse("bt:biết\nnote:DO NOT DELETE THIS LINE\n")
        self.assertEqual(found.entries[-1], {"Key": "note", "Value": "DO NOT DELETE THIS LINE"})

    def test_a_line_ends_only_at_a_line_break(self):
        found = macro_file.parse("sig:one\u2028two\nko:không\n")
        self.assertEqual(found.entries[0], {"Key": "sig", "Value": "one\u2028two"})

    def test_a_line_with_control_characters_is_skipped(self):
        # fcitx5 cannot take a NUL over D-Bus, and one would block the whole table.
        found = macro_file.parse("bad:hello\x00world\nok:valid\n")
        self.assertEqual(found.entries, [{"Key": "ok", "Value": "valid"}])
        self.assertEqual(found.skipped, [1])

    def test_the_last_line_of_a_key_wins(self):
        found = macro_file.read(self.file(b"vn:Vi\xe1\xbb\x87t\nVN:Vi\xe1\xbb\x87t Nam\n"))
        self.assertEqual(found.entries, [{"Key": "vn", "Value": "Việt Nam"}])

    def test_an_old_charset_is_refused(self):
        # TCVN3 bytes are not UTF-8; guessing between TCVN3 and VNI would add wrong text.
        with self.assertRaisesRegex(ValueError, "not Unicode"):
            macro_file.read(self.file(b"bt:bi\xd5t\n"))

    def test_a_file_with_no_macros_is_refused(self):
        with self.assertRaisesRegex(ValueError, "No macros found in “notes.txt”"):
            macro_file.read(self.file(b"shopping list\nmilk\n", "notes.txt"))

    def test_a_file_of_only_unusable_lines_names_them(self):
        with self.assertRaisesRegex(ValueError, "No macros found.* 1, 2"):
            macro_file.read(self.file("#á:một\n#é:hai\n".encode()))

    def test_line_breaks_around_a_text_come_back(self):
        path = os.path.join(self.folder.name, "out.txt")
        entries = [{"Key": "a", "Value": "\n  one\ntwo\n"}]
        macro_file.write(path, entries)
        self.assertEqual(macro_file.read(path).entries, entries)


class ScopeTest(unittest.TestCase):
    SCOPED = [
        {"Key": "who", "Value": "World Health Organization", "Scope": "English"},
        {"Key": "hn", "Value": "Hà Nội", "Scope": "Vietnamese"},
        {"Key": ">=", "Value": "≥", "Scope": "English"},
        {"Key": "kg", "Value": "kính gửi"},
    ]

    def written(self, entries):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "go-tat.txt")
            macro_file.write(path, entries)
            with open(path, encoding="utf-8") as f:
                return f.read().splitlines(), macro_file.read(path)

    def test_scopes_come_back_from_a_file_ngosen_wrote(self):
        lines, found = self.written(self.SCOPED)
        self.assertEqual(found, macro_file.Read(self.SCOPED, []))

    def test_unikey_skips_the_scope_lines(self):
        # Unikey takes every line with a colon as a macro and skips the others.
        lines, _found = self.written(self.SCOPED)
        macro_lines = [line for line in lines[1:] if ":" in line]
        self.assertEqual(
            macro_lines, ["who:World Health Organization", "hn:Hà Nội", ">=:≥", "kg:kính gửi"]
        )
        self.assertEqual(lines[1:3], [";ngosen vietnamese hn", ";ngosen english who >="])

    def test_a_file_without_scopes_has_no_scope_line(self):
        lines, _found = self.written([{"Key": "kg", "Value": "kính gửi"}])
        self.assertEqual(lines[1:], ["kg:kính gửi"])

    def test_a_key_the_line_cannot_hold_is_left_out_of_it(self):
        entries = [{"Key": "a:b", "Value": "x", "Scope": "English"}, *self.SCOPED]
        lines, _found = self.written(entries)
        self.assertEqual(lines[1:3], [";ngosen vietnamese hn", ";ngosen english who >="])

    def test_an_unknown_scope_word_limits_nothing(self):
        found = macro_file.parse(";ngosen french hn\n;ngosen english WHO\nwho:x\nhn:y\n")
        self.assertEqual(
            found.entries,
            [{"Key": "who", "Value": "x", "Scope": "English"}, {"Key": "hn", "Value": "y"}],
        )

    def test_the_files_text_keeps_every_scope(self):
        differing = [{"Key": "HN", "Value": "Hanoi"}]
        self.assertEqual(
            macro_file.take_from_file(self.SCOPED, differing),
            [
                {**self.SCOPED[0]},
                {"Key": "hn", "Value": "Hanoi", "Scope": "Vietnamese"},
                *self.SCOPED[2:],
            ],
        )


class MergeTest(unittest.TestCase):
    def test_adds_new_keys_and_keeps_the_users_text(self):
        own = [{"Key": "bt", "Value": "bít"}, {"Key": "hn", "Value": "Hà Nội"}]
        found = [
            {"Key": "BT", "Value": "biết"},
            {"Key": "hn", "Value": "Hà Nội"},
            {"Key": "kq", "Value": "kết quả"},
        ]
        merged = macro_file.merge(own, found)
        self.assertEqual(merged.entries, own + [{"Key": "kq", "Value": "kết quả"}])
        self.assertEqual(merged.added, 1)
        self.assertEqual(merged.differing, [{"Key": "BT", "Value": "biết"}])
        self.assertEqual(
            macro_file.take_from_file(merged.entries, merged.differing)[0],
            {"Key": "bt", "Value": "biết"},
        )

    def test_the_message_names_a_few_and_counts_the_rest(self):
        merged = macro_file.Merged([], 120, [{"Key": k, "Value": ""} for k in "abcdefg"])
        self.assertEqual(
            macro_file.added_text("ukmacro.txt", merged), "Added 120 macros from “ukmacro.txt”."
        )
        text = macro_file.details_text(merged, [14, 37])
        self.assertIn("a, b, c, d, e and 2 more", text)
        self.assertIn("14, 37", text)


class WriteTest(unittest.TestCase):
    def test_unikey_reads_back_what_is_written(self):
        entries = [{"Key": "hn", "Value": "Hà Nội"}, {"Key": "gio", "Value": "giờ: $TIME"}]
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "go-tat.txt")
            macro_file.write(path, entries)
            with open(path, encoding="utf-8") as f:
                self.assertEqual(f.readline(), macro_file.HEADER + "\n")
            self.assertEqual(macro_file.read(path), macro_file.Read(entries, []))


if __name__ == "__main__":
    unittest.main()
