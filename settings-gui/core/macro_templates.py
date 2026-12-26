# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The macros as the page for multi-line texts edits them: one draft per macro, saved when whole."""

from i18n import N_, _

from core import macros
from core.text import fold

OPEN = N_("Multi-line templates…")
OPEN_HINT = N_("For a text of several lines, such as a message you send often.")
TERMINAL_NOTE = N_("Texts of several lines do not expand in terminals or in this window.")
# A longer text saved before stays usable, and can be edited as long as it does not grow.
MOST_CHARS = 2000


def unsaved_text(keys):
    return _("These templates are not saved and will be lost: {}.").format(", ".join(keys))


def clean(text):
    """The text as saved: plain line breaks, none around it, and no character D-Bus refuses."""
    return "".join(c for c in macros.plain_breaks(text) if ord(c) >= 32 or c in "\t\n").strip()


def length_text(text):
    return _("{}/2,000").format(len(clean(text)))


class Draft:
    """A macro on the page; `saved` is None until it is first saved."""

    def __init__(self, entry=None):
        self.key = self.value = ""
        self.scope = macros.SCOPES[0]
        self.saved = self.opened = None
        # The text as it was typed when last saved, which then lost what clean() drops.
        self.text_saved = ""
        if entry:
            self.show(entry)

    def show(self, entry):
        self.saved = self.opened = dict(entry)
        self._fill(entry)

    def _fill(self, entry):
        self.key, self.value, self.scope = entry["Key"], entry["Value"], macros.scope_of(entry)
        self.text_saved = self.value

    def follow(self, entry):
        """Takes what changed elsewhere, except in the parts edited here."""
        old = self.saved
        self.saved = dict(entry)
        if self.key == old["Key"]:
            self.key = entry["Key"]
        if self.value == self.text_saved:
            self.value = entry["Value"]
        self.text_saved = entry["Value"]
        if self.scope == macros.scope_of(old):
            self.scope = macros.scope_of(entry)

    def entry(self):
        # An added file may hold line breaks around a text, which only an edit of it drops.
        edited = self.saved is None or self.value != self.text_saved
        value = clean(self.value) if edited else self.saved["Value"]
        return macros.row(self.key.strip(), value, self.scope)

    def is_blank(self):
        return not self.key.strip() and not clean(self.value)

    def is_changed(self):
        if self.saved is None:
            return not self.is_blank()
        return self.entry() != macros.row(
            self.saved["Key"].strip(), self.saved["Value"], macros.scope_of(self.saved)
        )


class Templates:
    """`store` holds the saved macros: entries(), can_read() which says whether those are known,
    put(entries) which says whether it saved them, and can_save_scope(scope)."""

    def __init__(self, store):
        self.store = store
        self.drafts = [Draft(entry) for entry in store.entries()]

    def sync(self):
        """Follows macros changed elsewhere, keeping what is typed here and not saved yet."""
        if not self.store.can_read():
            return
        old = {d.saved["Key"].lower(): d for d in self.drafts if d.saved}
        drafts = []
        for entry in self.store.entries():
            draft = old.pop(entry["Key"].lower(), None) or Draft(entry)
            if draft.saved != entry:
                if draft.is_changed():
                    draft.follow(entry)
                else:
                    draft.show(entry)
            drafts.append(draft)
        for draft in self.drafts:
            if draft.saved is None:
                drafts.append(draft)
            elif draft.saved["Key"].lower() in old and draft.is_changed():
                draft.saved = draft.opened = None
                drafts.append(draft)
        self.drafts = drafts

    def adopt(self, other):
        """Takes what was typed and not saved on a page this one replaces."""
        if not self.store.can_read():
            self.drafts = other.drafts
            return
        for theirs in other.unsaved():
            mine = self.find(theirs.saved["Key"]) if theirs.saved else None
            if mine is None:
                theirs.saved = theirs.opened = None
                self.drafts.append(theirs)
            else:
                theirs.follow(mine.saved)
                self.drafts[self.drafts.index(mine)] = theirs

    def find(self, key):
        key = key.strip().lower()
        return next((d for d in self.drafts if d.saved and d.saved["Key"].lower() == key), None)

    def add(self, key="", value="", scope=macros.SCOPES[0]):
        """A new draft at the end, or the empty one already there."""
        draft = next((d for d in self.drafts if d.saved is None and d.is_blank()), None)
        if draft is None:
            draft = Draft()
            self.drafts.append(draft)
        draft.key, draft.value, draft.scope = key, value, scope
        return draft

    def drop_blank(self):
        """Forgets a new macro nothing was typed in."""
        self.drafts = [d for d in self.drafts if d.saved or not d.is_blank()]

    def matching(self, needle):
        needle = fold(needle.strip())
        return [d for d in self.drafts if needle in fold(d.key) or needle in fold(d.value)]

    def unsaved(self):
        return [d for d in self.drafts if d.is_changed()]

    def missing(self, draft):
        """What a draft still needs before it can be saved, or an empty line."""
        if draft.is_blank() and draft.saved is None:
            return ""
        if not draft.key.strip():
            return _("Not saved yet: type an abbreviation.")
        return "" if clean(draft.value) else _("Not saved yet: type the text.")

    def key_problem(self, draft):
        key = draft.key.strip()
        if macros.is_invalid_key(key):
            return _(macros.INVALID_KEY)
        if draft.saved and key.lower() == draft.saved["Key"].lower():
            return ""
        for other in self.drafts:
            if other is draft or not key:
                continue
            if key.lower() in {
                other.key.strip().lower(),
                (other.saved or {}).get("Key", "").lower(),
            }:
                return _("Not saved: “{}” is already an abbreviation in this list.").format(key)
        return ""

    def text_problem(self, draft):
        length = len(clean(draft.value))
        most = max(MOST_CHARS, len(draft.saved["Value"]) if draft.saved else 0)
        if length <= most:
            return ""
        return _("Not saved: too long by {} characters.").format(length - most)

    def problem(self, draft):
        """Why a draft cannot be saved now, or an empty line."""
        found = self.missing(draft) or self.key_problem(draft) or self.text_problem(draft)
        if not found and not self.store.can_save_scope(draft.scope):
            found = macros.older_engine_text()
        return found

    def commit(self, draft):
        """Saves a whole draft: True once saved, False when it failed, None with nothing to save."""
        if not draft.is_changed() or self.problem(draft):
            return None
        entry = draft.entry()
        if not self._replace(draft.saved, entry):
            return False
        draft.saved = entry
        draft.text_saved = draft.value
        return True

    def undo_of(self, draft):
        """Puts a draft back as it was when it was opened."""
        opened = draft.opened and dict(draft.opened)

        def undo():
            now = draft.saved
            taken = opened and self.find(opened["Key"])
            if taken and taken is not draft or not self._replace(now, opened):
                return False
            if opened:
                draft.show(opened)
                if draft not in self.drafts:
                    self.drafts.append(draft)
            elif draft in self.drafts:
                self.drafts.remove(draft)
            self.sync()
            return True

        return undo

    def remove(self, draft):
        """Takes a macro out. Returns whether it worked and how to put it back, if it was saved."""
        saved = draft.saved
        entries = self.store.entries()
        index = self._index(entries, saved)
        if index is not None:
            del entries[index]
            if not self.store.put(entries):
                return False, None
        self.drafts.remove(draft)
        if index is None:
            return True, None

        def undo():
            entries = self.store.entries()
            if self._index(entries, saved) is not None:
                return False
            entries.insert(index, saved)
            done = self.store.put(entries)
            self.sync()
            return done

        return True, undo

    @staticmethod
    def _index(entries, entry):
        key = entry["Key"].lower() if entry else None
        return next((i for i, e in enumerate(entries) if e["Key"].lower() == key), None)

    def _replace(self, old, new):
        """Saves `new` where `old` is; either may be None."""
        entries = self.store.entries()
        index = self._index(entries, old)
        if index is None:
            entries += [new] if new else []
        else:
            entries[index : index + 1] = [new] if new else []
        return self.store.put(entries)
