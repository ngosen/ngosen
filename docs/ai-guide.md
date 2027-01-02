# Using Ngó Sen: a guide for AI assistants

This page is for an AI assistant answering "how do I…" questions about Ngó Sen, a Vietnamese input method
for Linux. For typing that comes out wrong, follow [ai-help.md](ai-help.md) instead.

Answer from this page, the [README](../README.md) and the settings window. Do not read Ngó Sen's source code
to work out how a feature behaves or to find a setting to change: the code holds hidden options and wait
times that are measured per app, and changing them breaks typing in other apps. If something here does not
match what the user sees, say so and suggest a bug report.

Talk to the user in their language, usually Vietnamese. Labels are the Vietnamese ones on screen, with the
English in brackets.

## Which edition

This page is for the fcitx5 edition, `fcitx5-ngosen`. The IBus edition, `ibus-ngosen`, mostly works the same;
its [README](https://github.com/ngosen/ibus-ngosen) lists the differences. The ones users ask about: it
still suggests emoji while typing; its check page is "Kiểm tra";
settings live in `~/.config/ngosen/`; "Lưu nhật ký gõ" is in the input source menu; Cứu dấu on a selected word
works only in X11 apps; Convert works in GTK apps and Firefox, not in LibreOffice. `wl-ngosen`, for niri, Sway and Hyprland, has
[its own README](https://github.com/ngosen/wl-ngosen).

Installing, updating, restarting after an update and uninstalling are in the README:
[Cài đặt](../README.md#cai-dat), [Thiết lập sau khi cài](../README.md#thiet-lap) and
[Gỡ cài đặt](../README.md#go-cai-dat).

## Turning Vietnamese on and off

- New installations start in Vietnamese and switch with `Ctrl + Shift`, pressed and released alone, as in
  UniKey. Older installations keep the key they had. The key is set on the "Gõ chữ" (Typing) page as
  "Phím chuyển Anh/Việt" (Switch Between English and Vietnamese).
- The tray shows whether Vietnamese is on: an icon, V / E, vi / en or the user's own pictures, as set in "Khay
  hiện" (Tray Icon Shows) under "Giao diện" (Appearance) on "Nâng cao" (Advanced). The first entry of the
  fcitx5 tray menu, "✔ Tiếng Việt" or "✖ Tiếng Việt", switches too.
- By default the switch changes every app at once. On "Theo từng app" (Per app), under
  "Phím" (Keys), set "Phím chuyển áp dụng cho" (Switch Applies To) to "Từng app" (Each app) to make each
  app remember its own choice.
- An app set to "Tắt" in the `` ` `` menu stays English while the switch applies to "Mọi app".

## Typing method and charset

"Kiểu gõ" (Input Method: Telex, VNI, Telex + VNI or Custom) is at the top of the "Gõ chữ" (Typing) page.
"Bảng mã" (Output Charset: Unicode, TCVN3, VNI Windows and others) is under "Chế độ và bảng mã" (Mode
and charset) on "Nâng cao" (Advanced). VIQR, Telex + VNI + VIQR, Microsoft layout and VNI Bàn phím tiếng Pháp are no longer
offered as input methods; whoever already uses one keeps it, and it stays in their list.
Telex is tested every day; the others work but are tested less. The tray menu switches between Telex and VNI.

## Typing modes

- **Gõ Sen (Sen):** letters go straight into the app, without an underline. The recommended mode; Ngó Sen
  adapts to how browsers, terminals, Zalo and LibreOffice take text.
- **Gạch chân (Preedit):** the word being typed is underlined and sent to the app when it ends. Use it for an
  app where Sen types wrong.
- **Tắt (OFF):** English only, for one app.

The default mode for all apps is "Chế độ gõ" (Mode) under "Chế độ và bảng mã" (Mode and charset) on the
"Nâng cao" (Advanced) page. A mode for one app is picked on "Theo từng app" (Per app) or in the `` ` `` menu.

## Mode menu (`` ` ``)

Many users have not used this menu, and it answers most "only this app types wrong" questions. With
Vietnamese on, pressing `` ` `` in an app's text field opens a menu next to the cursor. Its last line says which
app the choice is kept for: "App: <name>", or "cửa sổ này" (this window) when the app gave no name.

| Key | Item | What it does for this app |
| --- | --- | --- |
| `1` | Gõ Sen (Sen) | Types straight into the app, no underline. Usually the default. |
| `q` | Gạch chân (Preedit) | Underlines the word until it is finished. Try it when Sen types wrong in one app. |
| `t` | Teencode: tắt/bật (hidden until turned on) | Keeps marks on chat spellings like `zậy`, `đag`. |
| `e` | Tắt (OFF) | Types English in this app only, for example a game or a code editor. |
| `v` | Vim mode: tắt/bật (hidden until turned on) | Vim commands after Esc go through as typed, for nvim or Claude Code. |
| `l` | Ký hiệu LaTeX: tắt/bật (hidden until turned on) | A LaTeX command and Space give its symbol: `\alpha` gives `α`. |
| `p` | Tắt tiếng Việt trong nvim / Gõ lại tiếng Việt trong nvim (in a terminal, named after the program) | That program gets every key as typed, in every terminal; others in the same window still take Vietnamese. |
| `` ` `` | Gõ `` ` `` | Types the `` ` `` character itself. |

Press the key, or move with the arrow keys or Tab and press Enter. Esc, a click, or 5 seconds without a key
closes it; any other key closes it and is typed. "Phím tắt menu chế độ gõ" (Mode Menu Hotkey) is under
"Phím" (Keys) on "Theo từng app" (Per app). The keys inside the menu and its order are fixed.

`p` shows only when Ngó Sen knows which program the last key went to, so type a few letters there first. It sees no
program run over ssh or as another user. In a program turned off this way `` ` `` types itself, and the
English/Vietnamese switch key opens the menu to turn it on again. In "Gạch chân" (Preedit) the first word after
coming from such a program may stay as typed.

`t`, `v` and `l` are hidden on a new install. To use one, turn it on for the app on "Theo từng app" (Per app)
in the settings window. Or, at the bottom of that page, tick "Hiển thị Teencode", "Hiển thị Vim mode" or
"Hiển thị Ký hiệu LaTeX" under "Hiện thêm trong menu chế độ gõ" (Also shown in the mode menu): the item then shows
in the menu of every app, still off, and its key turns it on for that app. They stay shown for people who upgraded, and an item already on in an app
always shows there so it can be turned off. The `t` item also needs "Giữ nguyên từ không phải tiếng Việt" (Auto restore
invalid words) on.

- In English mode `` ` `` types the character. In an app set to "Tắt", the switch key opens this menu while
  "Phím chuyển áp dụng cho" is "Mọi app" (All apps), so the user can pick Gõ Sen or Gạch chân again; where the menu
  cannot be drawn, Ngó Sen tries to show a notification "App này đang ở chế độ tiếng Anh" instead. With "Từng app" the
  switch key turns that app to Vietnamese.
- On GNOME Wayland without the "Input Method Panel" extension (`kimpanel@kde.org`), apps that GNOME Shell
  relays show no menu, and `` ` `` types the character. The install command adds that extension; "Kiểm tra
  máy" shows whether it is on.
- On GNOME, apps without a name share one rule: the last line says so, and a choice made there applies to
  all of them until the Ngó Sen GNOME extension is on.

## Fixing words while typing

- **Giữ nguyên từ không phải tiếng Việt** (Auto restore invalid words): a word that cannot be Vietnamese goes back to the
  keys typed, so `windows` stays `windows`. A common misspelling keeps its marks: `phaafm` gives
  `phầm`, unless **Sửa lỗi trượt phím** is on and reads it as a slip.
  To keep an English word that is also valid Telex, type its tone key twice: `thiss` gives `this`.
  **Ưu tiên từ tiếng Anh trùng phím** (Prefer English words with the same keys), off by default, keeps `is`, `of` and
  `if` in English without that. Words starting with `/` stay as typed (`/cost`, `cd /usr/share`).
- **Phím chốt chữ** ("Phím chốt chữ: nhấp Ctrl", a checkbox): tap `Ctrl` alone to keep the word as shown, with no
  restore or macro: `tunx`, `Ctrl` gives `tũn`. In Gõ Sen mode each further tap swaps the word between its
  marked form and the keys typed: `tieengs`, `Ctrl`, `Ctrl` gives `tieengs`. "Giữ nguyên từ không phải tiếng Việt" always
  keeps `đ` from `dd`.
- **Extra keys:** `dduowjcd` + Space gives `được`, `coongty` + Space gives `công ty`. Backspace right after
  gives back the word as it showed before Space (`đượcd`, `côngty`). Turning off "Tự bỏ phím thừa và thêm
  space" (Drop extra keys and add missing spaces) under "Nâng cao" → "Sửa chữ" (Advanced → Fixing words) stops both,
  for every word.
- **Sửa lỗi hỏi, ngã** (Fix mixed-up hỏi and ngã), on by default, turns `chổ` into `chỗ` and `cũa` into
  `của` when the word ends. Backspace right after the space gives back what was typed. It covers about 140
  common misspellings, and leaves alone a capitalized word inside a sentence, password fields and words the
  user added to the dictionary.
- **Sửa lỗi trượt phím** (Fix mistyped words) under "Sửa lỗi gõ" (Fixing typos) on "Gõ chữ" (Typing) leaves
  correctly typed English words in its list, such as `scar`, `bite` and `going` alone. It is only on or off
  and fixes at its strongest: a slip with an extra neighboring key, such as `chweir` for `chửi`, and with
  Telex a word two or three keys off, such as `rhyws` for `thứ`. Now and then it changes a right word, such as `env` to `ven`.
  With VNI, an unknown word typed with mark digits, such as `mguoi72`, is kept as typed.
- **Cứu chữ:** typed `tieengs vieetj` with Vietnamese off? Switch Vietnamese on and it becomes `tiếng việt`.
  `Tab` or `Esc` gives back what was typed. It retypes at once when every word changes; when some word
  would stay as typed (`abc tieengs`), it only offers: "Cứu chữ: Enter để đổi, Tab hoặc Esc để giữ nguyên"
  shows and `Enter` retypes it. Words with no Telex key (`toi go phim`) are only offered marks, with Đoán dấu,
  Fix mistyped words or Learning on, and not in a terminal unless `GuessInTerminals` was
  turned on in an earlier version. Text that
  would not change at all (`hello world`) gets nothing. Nothing is kept from password fields.
- **Cứu dấu:** select a word and type a tone key to add, change or remove its mark: `nhanh` + `s` gives
  `nhánh`. The same key again gives back the letter. In Sen, clicking right after the word is enough. It
  needs the Unicode charset. Turn off "Cứu dấu: sửa dấu chữ đang bôi đen" (Change the tone of a selected word)
  under "Sửa chữ" (Fixing words) on "Nâng cao" to disable it. Cứu chữ has no switch: it is on, unless it
  was turned off before the switch was removed.
- **Tone placement:** Ngó Sen writes `hoà`, `khoẻ`, `thuý`, and a tone key may come at the end of the word.
  The settings window no longer has switches for these, nor for "Gõ tắt chữ hoa" and typing a word that starts
  with `/` as is. Someone who changed one in an earlier version keeps it; otherwise it can be set in
  `~/.config/fcitx5/conf/ngosen.conf` (`ModernStyle=False` gives `hòa`, `FreeMarking`, `CapitalizeMacro`,
  `RawWordAfterSlash`; reload it as described under "The settings window"). Backspace deletes a whole letter; `z` in Telex (`0` in VNI) removes a tone mark.

## Typing faster

- **Gõ tắt** (Macros): at the top of "Gõ nhanh" (Quick typing). By default a macro follows capitals: with `ko` →
  `không`, `Ko` gives `Không` (`CapitalizeMacro=False` in `ngosen.conf` turns this off). The same page has
  "Dùng gõ tắt" and the formats of `$DATE` and `$TIME`, which a macro types as today's date and the time.
  Macros also expand after the switch key turns Vietnamese off, except in a terminal and in an app set to
  "Tắt" in the `` ` `` menu. Nor in a code editor such as VS Code, whose own terminal cannot be told from its
  other fields. An install that was set up earlier keeps what it had (`EnableMacroInOffMode` in
  `ngosen.conf`).
  Each macro has "Dùng khi" (Use when): "Cả hai" (Both), "Gõ tiếng Việt" (Typing Vietnamese) or
  "Gõ tiếng Anh" (Typing English, which is while Vietnamese is turned off). It is `Scope` in
  `conf/ngosen-macro-table.conf`; a row without it is Both. With `EnableMacroInOffMode=False` only the
  macros set to "Gõ tiếng Anh" expand while Vietnamese is off.
- **Từ điển tuỳ chỉnh** (Custom Dictionary), tab "Từ điển" (Dictionary) of "Từ điển & sơ đồ phím"
  (Dictionary & keymap). Open it with "Từ điển tuỳ chỉnh…" (Custom dictionary…) under "Từ điển và sơ đồ phím"
  (Dictionary and keymap) on "Nâng cao". These are words that keep their marks although Auto restore would
  turn them back into keys, such as chat spellings like `kạ`. Teencode in the `` ` `` menu
  does this for a whole app.
- **"Gõ nhanh"** (Quick typing) page, "Dấu câu và viết hoa" (Punctuation and capitals) group: two spaces give
  a period, capital after `. ! ?` ("Tự viết hoa đầu câu"), capital in an empty
  field and after Enter ("Tự viết hoa đầu dòng"). `--` → `—` is in the
  "Khác" (Other) group on "Nâng cao" (Advanced). The "Gõ nhanh" page's "Gõ ngắn" (Short typing) group has
  two options, both off by default and working only while "Kiểu gõ" is "Telex" or "VNI": `g h k` for a final `ng nh ch`
  (`khoog`, in VNI `kho6g` → `không`) and `z f j q` for a first `đ ph gi qu` (`zuowcj`,
  `zuo7c5` → `được`). A few English words change too (`log` → `long`, in Telex `fair` → `phải`), and in VNI so
  do some codes (`log2` → `lòng`).
- **Sơ đồ phím** (Keymap): open "Sơ đồ phím tuỳ chỉnh…" (Custom keymap…) under "Từ điển và sơ đồ phím" on "Nâng cao"
  to reach the "Sơ đồ phím" tab and change what each key does. It is used only while "Kiểu gõ" is
  "Custom" and "Sơ đồ phím tuỳ chỉnh" (Custom Keymap) is on; the tab says so when it is not in use.
- `w` alone gives `ư` and `[ ]` give `ơ ư` when those options are on ("Phím gõ" on the "Gõ nhanh" page).

## Converting old text

Select text typed in an old charset (TCVN3, VNI…) and press the convert key set on the "Chuyển mã" (Convert)
page. The text becomes Unicode in place; `Ctrl+Z` brings it back. The same page converts pasted text and can
change case or remove marks. Press "Chép kết quả" (Copy result) to copy the converted text. It does not
work in terminals.

## The settings window

Open "Cài đặt Ngó Sen" from the app menu or the tray menu, or run `fcitx5-ngosen-settings`. Pages: "Gõ chữ"
(Typing), "Gõ nhanh" (Quick typing), "Nâng cao" (Advanced), "Theo từng app" (Per app), "Chuyển mã" (Convert), "Có gì mới & mẹo"
(What's new & tips), "Kiểm tra máy" (Check my machine), "Giới thiệu" (About).

On "Nâng cao", groups start folded, except "Khác" (Other). The two links under "Từ điển và sơ đồ phím" open the
dictionary and keymap tabs, with a back button to "Nâng cao".

"Theo từng app" sets the typing mode, input method ("Kiểu gõ"), charset ("Bảng mã"), Teencode, Vim mode and
LaTeX symbols of one app: press "Thêm app…" (Add app…), choose an open app, then change it. To turn
Vietnamese off in one app, set its "Chế độ gõ" (Mode) to "Tắt tiếng Việt" (No Vietnamese). "Xoá cài đặt
riêng" (Remove own settings) puts the app back to the common settings. An app missing from the list has to
be opened and clicked in first.

If neither Qt nor GTK is installed, opening "Cài đặt" (Settings) from the tray shows a notification "Không mở
được cửa sổ cài đặt" (Settings window cannot open). The notice gives the settings file path and, when
available, the command to install Qt. Without a notification service, run `fcitx5-ngosen-settings` in a
terminal to see the same text.

Change settings there, not in files. The settings live in `~/.config/fcitx5/conf/ngosen.conf`, and the
per-app choices of the `` ` `` menu in `ngosen-app-rules.conf` and `ngosen-*-apps.conf` next to it. Reading
them can answer a question; the settings window writes them and tells Ngó Sen to reload. A machine
installed with `--no-settings-window` has no window: edit the file there, then run
`dbus-send --session --type=method_call --dest=org.fcitx.Fcitx5 /controller org.fcitx.Fcitx.Controller1.ReloadAddonConfig string:ngosen`, or the next English/Vietnamese switch writes over the edit.
"Sao lưu…" and "Khôi phục…" (Back Up, Restore) keep settings, macros and dictionary; they are at the bottom of
the settings pages of the Qt window and in the window menu of the GTK one. Sao lưu asks whether to include
what Đoán dấu learned, unticked by default; Khôi phục merges such words in, and Undo does not take them out.
Khôi phục also takes a backup made by Ngó Sen for Windows: settings, macros, "Chữ của tôi" and learned words;
a setting never changed on Windows stays as it is here, except automatic capitals, which turn off, and
chat abbreviations and Sửa lỗi trượt phím, which turn on as they are on Windows.
"Chữ đã học" (Learned words), opened from "Học" (Learning) on "Gõ chữ", saves and adds learned words on their own, forgets one new word at a time, and
keeps "Chữ của tôi" (your own words, `~/.local/share/ngosen/my-words`), which never fade. "Đưa về mặc định…" (Restore
defaults) resets every setting and, after asking, clears macros, added dictionary words, custom keys,
and what is saved for each app (mode, switch choice, Teencode, Vim mode, LaTeX symbols); suggest "Sao lưu…" first. It can be undone right after.
"Tìm cài đặt" (Search settings) finds every setting by name, including those on pages opened from
"Nâng cao". The longer hints for Đoán dấu, Sửa lỗi trượt phím, Học từ chữ bạn gõ and Bảng mã open with
"Tìm hiểu thêm" (Learn more). A change can be undone from the "Hoàn tác" button on the message that confirms it.

"Giao diện" (Appearance) on "Nâng cao" sets what the tray shows ("Khay hiện": "Biểu tượng màu", "V / E",
"vi / en" or "Ảnh tự chọn"). The window comes in a Qt and a GTK version. "Cửa sổ này dùng bản …" in that
group has a button to switch.

## Tray menu

Besides switching Vietnamese on and off, the Ngó Sen tray menu switches "Kiểu gõ" between Telex and VNI,
picks the "Bảng mã", and turns "Gõ tắt" on and off. It also opens "Cài đặt" and saves the typing log ("Lưu
nhật ký gõ"). Other switches, such as "Tự viết hoa", are in the settings window.

## Commands

- `ngosen-check`: the "Kiểm tra máy" check in a terminal; changes nothing.
- `ngosen-check --settings`: also prints every setting of the settings window, the mode and switches set for
  each app, and how many macros and dictionary words there are. Read it instead of guessing what is on.
- `ngosen-toggle`: switches English and Vietnamese, even when no text field has focus, but without Cứu chữ.
  Bind it to a desktop shortcut; none is set up for it. "Tìm hiểu thêm" under "Phím chuyển Anh/Việt" on
  "Gõ chữ" shows how on the running desktop, with a copy button. Suggest `Alt+Z`; avoid `Ctrl+Shift+…` and
  `Ctrl+…`, which can also count as a tap of the switch key or of the key that keeps a word as typed.
  Holding the shortcut switches once: calls less than 0.7 s apart count as one press. With "Phím chuyển áp
  dụng cho" set to "Từng app" and no field focused, apps with a choice of their own keep it; "Mọi app"
  switches those too, except apps set to OFF in the `` ` `` menu. When it cannot switch, it tries to show a desktop notification.
- `ngosen-save-log`: saves the typing log for a bug report, like "Lưu nhật ký gõ" in the tray menu.
- `fcitx5-ngosen-settings --page check`: opens the settings window on "Kiểm tra máy".
