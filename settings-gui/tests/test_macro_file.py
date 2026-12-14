# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import tempfile
import unittest

from core import macro_file

UNIKEY = ";DO NOT DELETE THIS LINE*** version=1 ***\nbt:biết\nhn:Hà Nội\nsđt:số điện thoại\n"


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
        text = "# ibus-bamboo comment\nbt:biết\nno colon here\n@gm:gmail.com\nx:\n\nkq:kết quả\n"
        found = macro_file.read(self.file(text.encode()))
        self.assertEqual([e["Key"] for e in found.entries], ["bt", "@gm", "kq"])
        self.assertEqual(found.skipped, [3, 5])

    def test_reads_keys_with_symbols(self):
        found = macro_file.parse(">=:≥\n+-:±\nv n:x\n")
        self.assertEqual(found.entries, [{"Key": ">=", "Value": "≥"}, {"Key": "+-", "Value": "±"}])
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
