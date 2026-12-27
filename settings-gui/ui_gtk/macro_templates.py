# SPDX-FileCopyrightText: 2026 Ngó Sen contributors
#
# SPDX-License-Identifier: GPL-3.0-or-later
"""The user's macros with room for texts of several lines: the list, and the macro picked in it."""

from core.macro_templates import TERMINAL_NOTE, Templates
from gi.repository import Adw, Gio, GLib, Gtk, Pango
from i18n import _

from core import macro_templates, macros
from ui_gtk import lists
from ui_gtk.entries import without_auto_capitals
from ui_gtk.status_row import refusal_row, show_refusal, show_status, status_row

# Below this the list and the macro show one at a time.
NARROW = "max-width: 520sp"
SCROLL_TRIES = 40


def _dim(label="", **properties):
    return Gtk.Label(label=label, css_classes=["dim-label", "caption"], **properties)


class _Row(Gtk.ListBoxRow):
    def __init__(self, draft):
        super().__init__()
        self.draft = draft
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, margin_top=6, margin_bottom=6)
        top = Gtk.Box(spacing=6)
        self.name = Gtk.Label(xalign=0, hexpand=True, ellipsize=Pango.EllipsizeMode.END)
        self.note = _dim()
        top.append(self.name)
        top.append(self.note)
        box.append(top)
        self.line = _dim(xalign=0, ellipsize=Pango.EllipsizeMode.END)
        box.append(self.line)
        self.set_child(box)
        self.show_draft()

    def show_draft(self):
        draft = self.draft
        self.name.set_label(draft.key.strip() or _("Untitled template"))
        lines = macros.lines_text(draft.value) if macros.has_lines(draft.value) else ""
        self.note.set_label(_("Not saved") if draft.is_changed() else lines)
        self.line.set_label(macros.first_line(draft.value))


class MacroTemplatesPage:
    """Edits the macros of `source`, the macros on the Quick typing page, which saves them.
    show_message(text, undo) shows a toast."""

    def __init__(self, source, show_message):
        self.source = source
        self.show_message = show_message
        self.templates = Templates(source)
        self.draft = None
        self.replaced = False
        self._showing = False
        self.split = Adw.NavigationSplitView(
            min_sidebar_width=200, max_sidebar_width=300, sidebar_width_fraction=0.38
        )
        self.split.set_sidebar(Adw.NavigationPage(title=_("Your macros"), child=self._list_pane()))
        self.split.set_content(Adw.NavigationPage(title=_("Macro"), child=self._text_pane()))
        self.page = Adw.BreakpointBin(child=self.split, width_request=300, height_request=150)
        narrow = Adw.Breakpoint.new(Adw.BreakpointCondition.parse(NARROW))
        narrow.add_setter(self.split, "collapsed", True)
        self.page.add_breakpoint(narrow)
        self.page.connect("unmap", lambda _w: self._leave())
        self.refresh_status()

    def _list_pane(self):
        pane = Gtk.Box(
            orientation=Gtk.Orientation.VERTICAL,
            spacing=8,
            margin_top=12,
            margin_bottom=12,
            margin_start=12,
            margin_end=12,
        )
        self.read_failed_line = Gtk.Label(
            label=macros.read_failed_text(), wrap=True, xalign=0, visible=False
        )
        pane.append(self.read_failed_line)
        self.search = Gtk.SearchEntry(placeholder_text=_("Find an abbreviation or text"))
        without_auto_capitals(self.search)
        self.search.connect("search-changed", lambda _s: self._fill())
        pane.append(self.search)
        self.list = lists.PageList()
        self.list.update_property([Gtk.AccessibleProperty.LABEL], [_("Your macros")])
        self.empty = lists.add_empty_line(self.list)
        self.list.connect("row-selected", self._on_selected)
        self.list.connect("row-activated", lambda _l, _row: self.split.set_show_content(True))
        self.scroller = Gtk.ScrolledWindow(
            child=self.list, vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER
        )
        pane.append(self.scroller)
        buttons = Gtk.Box(spacing=8)
        self.add_button = Gtk.Button(label=_("New template"), hexpand=True, halign=Gtk.Align.START)
        self.add_button.connect("clicked", lambda _b: self.open_new())
        buttons.append(self.add_button)
        menu = Gio.Menu()
        actions = Gio.SimpleActionGroup()
        self.actions = {}
        for name, label, run in (
            ("import", _("Add from a file…"), self._import),
            ("export", _("Save to a file…"), self._export),
        ):
            menu.append(label, f"macros.{name}")
            action = self.actions[name] = Gio.SimpleAction.new(name, None)
            action.connect("activate", lambda *_args, run=run: run())
            actions.add_action(action)
        file_button = Gtk.MenuButton(label=_("File"), menu_model=menu)
        file_button.insert_action_group("macros", actions)
        buttons.append(file_button)
        pane.append(buttons)
        return pane

    def _text_pane(self):
        page = Adw.PreferencesPage()
        self.detail = Adw.PreferencesGroup()
        page.add(self.detail)
        self.key_row = Adw.EntryRow(title=_("Abbreviation (e.g. kg)"))
        without_auto_capitals(self.key_row)
        self.key_row.connect("changed", lambda _r: self._on_typed())
        self.key_row.connect("entry-activated", lambda _r: self.commit())
        self._commit_on_leave(self.key_row)
        self.key_note = refusal_row()
        self.detail.add(self.key_row)
        self.detail.add(self.key_note)
        self.detail.add(self._text_row())
        self.text_note = refusal_row()
        self.detail.add(self.text_note)
        self.note = status_row()
        self.detail.add(self.note)
        self.scope_row = Adw.ComboRow(
            title=_(macros.SCOPE_TITLE),
            model=Gtk.StringList.new([macros.scope_label(scope) for scope in macros.SCOPES]),
        )
        self.scope_row.connect("notify::selected", lambda *_a: self._on_scope())
        self.detail.add(self.scope_row)
        self.remove_button = Gtk.Button(
            label=_("Remove template"), halign=Gtk.Align.END, css_classes=["destructive-action"]
        )
        self.remove_button.connect("clicked", lambda _b: self._remove())
        last = Adw.PreferencesGroup()
        last.add(self.remove_button)
        page.add(last)
        # What the user writes here is not a setting to find.
        page.searchable = False
        return page

    def _text_row(self):
        row = Adw.PreferencesRow(activatable=False, focusable=False)
        box = Gtk.Box(
            orientation=Gtk.Orientation.VERTICAL,
            spacing=6,
            margin_top=10,
            margin_bottom=10,
            margin_start=12,
            margin_end=12,
        )
        line = Gtk.Box(spacing=6)
        title = _dim(_("Expanded Text:").rstrip(":"), xalign=0, hexpand=True)
        line.append(title)
        self.count = _dim()
        line.append(self.count)
        box.append(line)
        self.text = Gtk.TextView(
            wrap_mode=Gtk.WrapMode.WORD_CHAR, accepts_tab=False, css_classes=["typed", "inline"]
        )
        self.text.update_property([Gtk.AccessibleProperty.LABEL], [title.get_label()])
        self.text.get_buffer().connect("changed", lambda _b: self._on_typed())
        self._commit_on_leave(self.text)
        box.append(
            Gtk.ScrolledWindow(
                child=self.text,
                min_content_height=180,
                max_content_height=360,
                propagate_natural_height=True,
                hscrollbar_policy=Gtk.PolicyType.NEVER,
            )
        )
        row.set_child(box)
        return row

    def _commit_on_leave(self, widget):
        focus = Gtk.EventControllerFocus()
        focus.connect("leave", lambda _c: self.commit())
        widget.add_controller(focus)

    # The list

    def refresh_status(self):
        """Shows the macros as they are saved now, with what is typed here and not saved yet."""
        self.templates.sync()
        self._fill()

    def take_over(self, old):
        """Goes on from the page this one replaces: its drafts, its search and the macro shown."""
        self.templates.adopt(old.templates)
        self.search.set_text(old.search.get_text())
        self._fill()
        if old.draft is not None:
            shown = next((d for d in self.templates.drafts if d.key == old.draft.key), None)
            self._pick(shown or self.draft)
        self.split.set_show_content(old.split.get_show_content())

    def _fill(self):
        failed = self.source.table.read_failed
        found = self.templates.matching(self.search.get_text())
        draft = self.draft
        if draft in self.templates.drafts and draft not in found and draft.is_changed():
            found.append(draft)
        if [row.draft for row in self._rows()] != found:
            self._showing = True
            lists.clear(self.list)
            for each in found:
                self.list.append(_Row(each))
            self._showing = False
        self.read_failed_line.set_visible(failed)
        self.empty.set_label("" if failed else _("No macros found."))
        saved = any(d.saved for d in self.templates.drafts)
        self.actions["export"].set_enabled(saved and self.source.can_read())
        self.actions["import"].set_enabled(not failed)
        self.add_button.set_sensitive(not failed)
        self._pick(draft if draft in found else (found[0] if found else None))

    def _rows(self):
        rows, index = [], 0
        while (row := self.list.get_row_at_index(index)) is not None:
            rows.append(row)
            index += 1
        return rows

    def _on_selected(self, _list, row):
        if row is not None and not self._showing and row.draft is not self.draft:
            self._pick(row.draft)

    def _pick(self, draft):
        switched = draft is not self.draft
        if switched:
            self.commit()
            self.draft = draft
            if draft is not None:
                # Undo goes back to here.
                draft.opened = draft.saved
        self._showing = True
        row = next((r for r in self._rows() if r.draft is draft), None)
        if self.list.get_selected_row() is not row:
            self.list.select_row(row)
            # A row just added has no place yet.
            tries = iter(range(SCROLL_TRIES))
            GLib.timeout_add(
                50, lambda: not self._scroll_to_picked() and next(tries, None) is not None
            )
        self._showing = False
        self._show(switched)

    def _scroll_to_picked(self):
        """False while the row has no place in the list yet."""
        row = self.list.get_selected_row()
        if row is None:
            return True
        known, box = row.compute_bounds(self.list)
        bar = self.scroller.get_vadjustment()
        bottom = box.origin.y + box.size.height
        if not known or row.get_height() == 0 or bottom > bar.get_upper():
            return False
        bar.clamp_page(box.origin.y, bottom)
        return True

    def _show(self, switched=False):
        draft = self.draft
        self._showing = True
        if self.key_row.get_text() != (draft.key if draft else ""):
            self.key_row.set_text(draft.key if draft else "")
        # Setting the same text again still drops the undo steps of the macro shown before.
        if switched or self._typed_text() != (draft.value if draft else ""):
            self.text.get_buffer().set_text(draft.value if draft else "")
        self.scope_row.set_selected(macros.SCOPES.index(draft.scope) if draft else 0)
        self._showing = False
        usable = draft is not None and not self.source.table.read_failed
        self.detail.set_sensitive(usable)
        self.remove_button.set_sensitive(usable)
        self._show_state()

    def _show_state(self):
        """What the draft shown still needs, under the box it is about."""
        draft = self.draft
        key_problem = self.templates.key_problem(draft) if draft else ""
        text_problem = self.templates.text_problem(draft) if draft else ""
        show_refusal(self.key_row, self.key_note, key_problem)
        show_status(self.text_note, text_problem)
        if text_problem:
            self.text_note.add_css_class("error")
        self.count.set_label(
            macro_templates.length_text(draft.value) if draft and draft.value else ""
        )
        note = ""
        if draft and not key_problem and not text_problem:
            note = self.templates.problem(draft)
            if not note and macros.has_lines(draft.value):
                note = _(TERMINAL_NOTE)
        show_status(self.note, note)
        for row in self._rows():
            row.show_draft()

    # Editing

    def _typed_text(self):
        buffer = self.text.get_buffer()
        return buffer.get_text(*buffer.get_bounds(), False)

    def _on_typed(self):
        if self._showing or self.draft is None:
            return
        self.draft.key = self.key_row.get_text()
        self.draft.value = self._typed_text()
        self._show_state()

    def _on_scope(self):
        if not self._showing and self.draft is not None:
            self.draft.scope = macros.SCOPES[self.scope_row.get_selected()]
            self.commit()

    def _leave(self):
        self.commit()
        if not self.replaced:
            self.templates.drop_blank()
            self._fill()

    def commit(self):
        """Saves the draft shown once it is whole; it is not saved while a key is being typed."""
        draft = self.draft
        # Filling the boxes moves the focus, with one box still holding the previous macro.
        if draft is None or self._showing or self.replaced:
            return
        if self.templates.commit(draft):
            self.show_message(_("Saved “{}”.").format(draft.key.strip()), self._undo_of(draft))
        self._show_state()

    def _undo_of(self, draft):
        undo = self.templates.undo_of(draft)

        def run():
            done = undo()
            if draft not in self.templates.drafts:
                self.draft = None
            self._fill()
            return done

        return run

    def _remove(self):
        draft = self.draft
        index = self.list.get_selected_row().get_index()
        key = draft.key.strip()
        done, undo = self.templates.remove(draft)
        if not done:
            return
        self.draft = None
        self._fill()
        rows = self._rows()
        if rows:
            self._pick(rows[min(index, len(rows) - 1)].draft)
        self.split.set_show_content(False)
        if undo:

            def back():
                restored = undo()
                self._fill()
                return restored

            self.show_message(_("Removed “{}”.").format(key), back)

    # From the window and the Quick typing page

    def back(self):
        """Goes from the macro to the list where only one shows; False when there is no such step."""
        if not (self.split.get_collapsed() and self.split.get_show_content()):
            return False
        self.commit()
        self.split.set_show_content(False)
        return True

    def show_list(self):
        self.split.set_show_content(False)

    def open_key(self, key, value=None, scope=None):
        """Shows a saved macro, with a new text or scope for it when one is given."""
        self.templates.sync()
        self.search.set_text("")
        self._fill()
        draft = self.templates.find(key)
        if value is not None and draft.is_changed():
            # What is typed there and not saved stays; the new text waits beside it.
            self.open_new(key, value, scope)
            return
        self._pick(draft)
        draft.value = draft.value if value is None else value
        draft.scope = scope or draft.scope
        self._show()
        self.split.set_show_content(True)
        self.text.grab_focus()

    def open_first(self):
        """Starts a macro when there is none to show."""
        if self.source.can_read() and not self.templates.drafts:
            self.open_new()

    def open_new(self, key="", value="", scope=None):
        self.commit()
        self.search.set_text("")
        draft = self.templates.add(key, value, scope or macros.SCOPES[0])
        self._fill()
        self._pick(draft)
        self.split.set_show_content(True)
        (self.text if key else self.key_row).grab_focus()

    def unsaved_keys(self):
        """Names what would be lost if the window closed now."""
        self.commit()
        return [d.key.strip() or _("Untitled template") for d in self.templates.unsaved()]

    def _import(self):
        self.commit()
        self.source.choose_import()

    def _export(self):
        self.commit()
        self.source.choose_export()
