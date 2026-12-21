# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""A fake fcitx5 whose Ngó Sen holds chat abbreviations, as the engine lists them."""

from fake_fcitx import FakeDBusHandler

TABLE = {"ko": "không", "ae": "anh em", "dc": "được"}


class ChatEngine(FakeDBusHandler):
    """Its user has turned the abbreviations on, as the rows are muted otherwise."""

    def __init__(self, kept=(), refuses="", holds=False, missing=(), table=TABLE):
        super().__init__({"ChatShorthand": "True"})
        self.kept = set(kept)
        self.refuses = refuses
        # The engine keeps a key in memory even when it could not write the file.
        self.holds = holds
        # Methods an older Ngó Sen lacks.
        self.missing = set(missing)
        self.table = table
        self.asked = []

    def call_ngosen(self, method, *args):
        self.asked.append((method, *args))
        if method in self.missing:
            # Here, as some tests put core on the path only after importing this.
            from core.ngosen_call import TOO_OLD, CallError

            raise CallError(TOO_OLD)
        if method == "ChatShorthandList":
            # In the order the engine gives them, which is not the order shown.
            return "\n".join(
                f"{key}\t{text}\t{'kept' if key in self.kept else ''}"
                for key, text in sorted(self.table.items())
            )
        if method == "ExpandShorthandAgain":
            if not self.refuses:
                self.kept.discard(args[0])
            return (not self.refuses, self.refuses)
        if method == "KeepShorthandAsTyped":
            if not self.refuses or self.holds:
                self.kept.add(args[0])
            return (not self.refuses, self.refuses)
        return super().call_ngosen(method, *args)
