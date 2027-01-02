---
name: Ngó Sen settings
description: A native KDE/GNOME settings window with a few Ngó Sen marks.
colors:
  enamel: "#1c6b5f"
  enamel-dark: "#247b6c"
  on-enamel: "#f0f5ee"
  cap: "#f1ead9"
  saved-bg: "#e1efe9"
  saved-bg-dark: "#183a33"
  saved-border: "#1c6b5f"
  saved-border-dark: "#3f9c8b"
typography:
  family: "system font"
  wordmark:
    fontSize: "22px in the Qt sidebar, 30px on the Qt About page, 26px in the GTK window"
  typed:
    fontSize: "16-17px"
---

# Design: Ngó Sen settings window

The window looks like it belongs to the desktop it runs on. Layout, widgets and fonts come from the
platform style (Breeze on KDE, the Qt style in use on GNOME); the accent colour is Ngó Sen's enamel
green. Ngó Sen also shows itself in the icon, the wordmark, the current typing mode and text that
shows typing. The colours and icon come from the website's design (`ngosen.github.io`, its `DESIGN.md`); the type does not.

Mockups the direction was chosen from: <https://claude.ai/artifact/7cDzgu8A56Mk9fvc4bBDQs>
(board "Giao diện hệ thống + chút website").

## Rules

1. **Native first.** Use stock Qt widgets with the platform style. No global stylesheet, no custom
   checkbox or combo box drawing. The palette is the platform's except its accent (`Highlight`,
   `Accent`, `HighlightedText`), set to enamel in `brand.install_accent` and set again whenever
   the desktop sends a new palette. A stylesheet is allowed only on the few
   brand widgets below, scoped by object name. One exception: on GNOME, Qt has no GNOME style and
   falls back to Fusion, whose scroll bars are wide with arrows. There, and only while the style is
   Fusion, each scroll bar gets a stylesheet for GNOME's thin rounded bar, drawn in the text colour
   seen through (`settings-gui/ui/scroll_bars.py`).
2. **Four brand marks, nothing more.**
   - The app icon (`fcitx-ngosen`, a lotus-root slice on enamel green), shown once: the window
     manager draws it in the title bar, so the sidebar does not repeat it.
   - The wordmark "Ngó Sen" at the top of the sidebar, at a fixed large size, with diacritics, never in bold.
   - The current typing mode (Gõ Sen, Gạch chân) as a segmented row of buttons; the checked
     one is filled enamel with `on-enamel` text.
   - Typed text at a fixed size: the keys-to-result example under the input method
     (`vieetj → việt`) and the test field.
3. **Ngó Sen's own name and marks.** No lotus flower logo; the README credits the projects it builds on.
4. **Changes save at once.** No OK, Apply or Cancel. After a change, a message floats over the
   bottom of the page, which scrolls only if the focused control would be under it, and says
   "Đã lưu “<setting>”." with a Hoàn tác button
   (`KMessageWidget`-style: enamel border, light enamel fill; `saved-*` colours). One message,
   replaced by the next change. It leaves after 5 seconds unless the pointer or focus is on it;
   errors and messages whose Undo takes back a whole fix or list stay until closed.
5. **Ship no font.** All text uses the system font: distributions keep fonts in their own packages,
   and a monospace fallback can misplace stacked Vietnamese tones.

## Layout

- Window: sidebar list on the left, page on the right. Below about 620px wide the form labels go
  above their fields.
- Sidebar: the wordmark, a search field, then eight pages with a small line icon each:
  Gõ chữ, Gõ nhanh, Nâng cao, Theo từng app, Chuyển mã, Có gì mới & mẹo, Kiểm tra máy, Giới thiệu. The current page uses
  the platform's selection look. A ninth page, Gõ BiAn, comes right after Gõ chữ while the common
  Kiểu gõ or that of any app is BiAn.
- Gõ BiAn (its icon is a B made of two stacked keycaps): Học BiAn (links to the lessons on the website), Cấp độ, Khung gợi ý and Cách gõ, then a note on
  the features BiAn does not use. The level's own line and example change with the choice. Under
  Kiểu gõ, BiAn shows its example and a Mở trang Gõ BiAn button. Gõ chữ, Gõ nhanh and Nâng cao say which
  of their settings BiAn does not use. While the page is hidden its settings keep their values, and
  search still finds them but leads to Kiểu gõ.
- Nâng cao: groups start folded. A line under the title says that search finds every setting.
  Sửa chữ holds Đoán dấu, Giữ nguyên từ không phải tiếng Việt, Tự bỏ phím thừa và thêm space, Cứu dấu and Phím chốt chữ.
  Chế độ và bảng mã holds the default mode and the output charset.
  Từ điển và sơ đồ phím has Từ điển tuỳ chỉnh… and Sơ đồ phím tuỳ chỉnh…, which open the two tabs,
  Từ điển and Sơ đồ phím, on a page with a back button to Nâng cao.
  Giao diện holds the interface language, settings window and tray icon settings.
  Khác, last and not folded, holds what would be a group of one: Hai gạch nối ra gạch dài.
- Theo từng app: one line per app with something of its own, naming what differs from the common
  settings. The line opens in place to Chế độ gõ, Kiểu gõ, Bảng mã, Teencode, Vim mode, Ký hiệu LaTeX, the language the
  switch key remembered (only when the switch is per app), the name the app gives itself and Xoá cài
  đặt riêng, which takes everything off with Undo. A setting that does nothing now is greyed and says
  why. Thêm app… lists the apps open now (Qt: under the button; GTK: a dialog); choosing one opens its
  line, and nothing is saved until something is changed. App names come from the installed `.desktop`
  files. In GTK each app is an `AdwExpanderRow`.
  Phím, below the apps, holds the mode menu key and the switch scope. Hiện thêm trong menu
  chế độ gõ, last, has one checkbox (GTK: switch row) each for Teencode, Vim mode and LaTeX, which add
  that item to the mode menu of every app and turn nothing on. Each hint says the item's key and what it
  does, or why the engine leaves it out of the menu.
- Chuyển mã: the hotkey that converts text selected in an app, the two charsets with a Đảo chiều
  button, what to do after converting, then two text boxes in the typed size: text pasted in the
  first shows converted in the second as it is typed, through the running Ngó Sen.
  Chép kết quả copies the converted text. It is a page of its own, set once and rarely opened again.
- Gõ nhanh: the macro switches, date and time formats, macro table and chat abbreviations come first.
  Macros can be brought in with Nhập từ tệp… and saved with Lưu ra tệp… (GTK: Nhập… and Lưu…). A new
  macro is typed right above the list, with Dùng khi (Cả hai, Gõ tiếng Việt, Gõ tiếng Anh) under its
  two boxes; Qt shows it in a column, GTK on the rows it limits. The file buttons are below the table
  in Qt, before both in GTK. The
  built-in chat abbreviations have a preview and a switch for terminals.
  A macro of several lines shows its first line and "(6 dòng)" there and is edited on a page of its own.
- Gõ tắt của bạn, opened by Soạn mẫu nhiều dòng… on Gõ nhanh: the user's macros in the order of that
  table on the left, found by abbreviation or text, and the picked one on the right. It has no Save
  button, since Enter ends a line: a macro is saved when it is left, with Hoàn tác back to how it was
  opened. One that cannot be saved (abbreviation taken, over 2.000 characters) says why in red under
  its box, is marked Chưa lưu in the list and is kept until the window closes, which asks first. In
  GTK below 520 the list and the macro show one at a time, with the one back button of the window.
  Below them are Phím gõ, Gõ ngắn and Dấu câu và viết hoa. What keeps a word as typed is in Sửa chữ
  on Nâng cao.
  With Telex and VNI, each setting says about how many keys it saves and the top line gives the total for what
  is on (`core/key_savings.py`). Gõ ngắn needs a setting of another page, so with another Kiểu gõ it
  stays as it is and a line beside the group name says what to choose; it is neither hidden nor greyed.
- Gõ chữ: Kiểu gõ and Phím chuyển Anh/Việt come first, followed by Sửa lỗi gõ (Sửa lỗi trượt phím) and Học.
  Học holds Học từ chữ bạn gõ and a row that opens the Chữ đã học page, which lists what was learned.
  Gõ thử comes last. Đoán dấu is in Sửa chữ on Nâng cao.
- Có gì mới & mẹo: one card per recent feature (name, how to use it, a typed example, an "Mở cài đặt" button that jumps to the setting) of the newest version, then the tips as plain lines, then the earlier versions folded under one header. Nothing
  on it is a control, so the search field skips it. Gõ chữ shows one tip, picked at random, above
  its form.
- Page: title in the system font (semibold, about 1.3× body), then a form layout (`QFormLayout`):
  labels right-aligned with a colon, controls left-aligned. Groups are separated by a thin line,
  the group name in the label column ("Sửa lỗi gõ:", "Dấu câu và viết hoa:"). A group with no checkbox to
  carry the name ("Phím gõ:") gets a line of its own.
- A setting that does nothing because of a switch next to it is hidden, keeping its value
  (`DEPENDS` in `core/catalog.py`), and comes back right under that switch when it is turned on.
  Search still finds it, and it and "Mở cài đặt" land on that switch. Search also finds settings on
  pages opened from Nâng cao and opens folded groups. Lists the user writes (macros, dictionary,
  keymap) stay editable, so they can be filled before being turned on.
- Bottom bar: Đưa về mặc định… on the left; Sao lưu… and Khôi phục… on the right. Only on pages with
  settings: Có gì mới & mẹo, Kiểm tra máy and Giới thiệu have nothing there to reset or back up.

## Colour

- The platform palette everywhere except the accent: checkboxes, selection, the current page and
  focus are enamel, with `on-enamel` text. This window ignores the accent the user picked.
- Both light and dark are designed: `enamel-dark` and `saved-*-dark` in a dark palette (pick by
  the window background's lightness, not by desktop name). `enamel-dark` is a shade darker than
  the website's so `on-enamel` text on it stays at 4.5:1. Against Breeze Dark's window it is 3.1:1;
  on a lighter dark window (`#353535`) it drops to 2.4:1, so a selection there also
  relies on its `on-enamel` text.

## Copy

- Vietnamese, short. Use "test" and "lỗi"; keep common tech terms in English (app, preedit,
  surrounding text, backspace).
- A setting's hint says what the user sees, at most two lines in the default window, muted. The keys
  to try and what they give ("windows → windows") go on a line of their own below it, not in the
  sentence; a setting whose name says enough has only that line. Limits and exceptions wait behind
  Tìm hiểu thêm.

## Check before merging a GUI change

- Offscreen screenshots of every page, light and dark.
- Real windows on KDE (Breeze) and GNOME, and on Qt5 as well as Qt6.
- Keyboard only: every control reachable with Tab, focus visible.

## GTK edition

The same window built with GTK 4 and libadwaita, for GNOME and Cinnamon. It follows the GNOME
Human Interface Guidelines the way the Qt window follows the platform style, and reads and writes
settings only through `settings-gui/core/`, so both windows save the same values.

- **libadwaita 1.5 or newer** (Ubuntu 24.04, Mint 22, Debian 13, Fedora 43). Where the system has an
  older one (Debian 12, Mint 21) the installer picks the Qt window.
- **Stock widgets.** `AdwNavigationSplitView` with the same pages in the sidebar, as in GNOME
  Settings; below about 600sp only one side shows. The arrow keys change the page there, and Tab
  goes past the sidebar in one step. Each page is an `AdwPreferencesPage` of
  `AdwPreferencesGroup`s with `AdwSwitchRow`, `AdwComboRow`, `AdwEntryRow` and `AdwSpinRow`. A
  hint is the row's subtitle. No CSS beyond the brand marks and the accent colour.
- **The same four brand marks.** The icon and wordmark at the top of the sidebar, with the
  desktop's own app icon left out of that title bar (Plasma asks GTK apps for one); typed text in
  a larger size through a `.typed` class; the typing mode as linked toggle buttons, the checked one
  filled enamel with `on-enamel` text (`enamel-dark` in dark mode). libadwaita 1.5 has no
  `AdwToggleGroup`.
- **Changes save at once.** Each change shows an `AdwToast` "Đã lưu “<setting>”." with Hoàn tác,
  one at a time, instead of the Qt window's inline message.
- **A header menu instead of the Qt window's bottom bar**, holding Sao lưu…, Khôi phục… and Đưa về
  mặc định…, as GNOME apps do. Đưa về mặc định… asks first in an `AdwAlertDialog`.
- **Enamel is the window's accent.** The app sets libadwaita's accent colours to `enamel` (light)
  and `enamel-dark` (dark) with `on-enamel` text, so switches, checkboxes, focus rings
  and suggested buttons are enamel. This one window ignores the accent the user picked in GNOME.
- **Light and dark** come from `AdwStyleManager`.
- What cannot be added says why under its box, not in a tooltip, and an empty list says it is empty.
- **Search** is a `GtkSearchEntry` at the top of the sidebar that lists matching rows across pages,
  like the Qt window's search field. Both also find a setting by its choices and the names in
  `core/search_words.py`.
- **Check before merging** a GTK page: screenshots light and dark at 1.5 and the newest
  libadwaita, a real window on GNOME and on Cinnamon, and keyboard-only use.
