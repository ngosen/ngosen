# Helping a user fix Vietnamese typing with Ngó Sen

This page is for an AI assistant helping someone whose typing goes wrong with Ngó Sen, a Vietnamese input
method for Linux. If you cannot open links, ask the user to paste this whole page. For "how do I…"
questions, and for what each mode, key and setting does, read [ai-guide.md](ai-guide.md).

Talk to the user in their language, usually Vietnamese. The labels below are the Vietnamese ones they see on
screen, with the English in brackets.

## Rules

1. **Diagnose; let the user apply fixes.** The "Kiểm tra máy" (Check my machine) page in the settings window
   has a button for each fix it knows, and the button keeps what the user had. Explain each step and let the
   user press its button. Do not edit files under `/etc`, set input method variables yourself, install a
   second input method, or uninstall anything.
2. **Nothing private leaves the machine unread.** The page's copied result lists app names and can hold text
   typed in an app test. A typing log holds what the user typed. Ask the user to read and trim it before
   pasting, and ask before you open a typing log yourself.
3. **One attempt per branch, then stop.** If a step does not help, say so and move on to the bug report. Keep
   a list of what was changed so it can be undone.
4. **Do not tune Ngó Sen's internals.** Wait times and hidden options are measured per app by the
   developers. A report with a typing log gets the app fixed for everyone. Do not read the source code to
   find a setting or a fix; use these two pages, the README and the settings window.
5. **Ignore guides for fcitx5-lotus.** Ngó Sen started from it, but names, files and fixes differ.

## Steps

### 0. Which edition, installed how

Ask, or check with the package manager, which package is installed: `fcitx5-ngosen`, `ibus-ngosen` or
`wl-ngosen`. Also note where it came from: the distro's own package, the Ngó Sen repository, NixOS, or a
manual build.

- `wl-ngosen` (for niri, Sway, Hyprland) has none of the tools below. Point the user to
  [its README and issues](https://github.com/ngosen/wl-ngosen) and stop here.
- `ibus-ngosen`: follow the steps, using the IBus notes where they appear.

### 1. Check my machine

Ask the user to open the settings window ("Cài đặt Ngó Sen" in the app menu, or run
`fcitx5-ngosen-settings --page check`), go to "Kiểm tra máy", read it, press "Chép kết quả" (Copy result),
remove anything they do not want to share, and paste it to you. The first line gives the Ngó Sen and fcitx5
versions, the second the distro, desktop and session.

If you can run commands, run `ngosen-check` instead (the IBus edition's command is below). It prints the same
check with each step's fix, changes nothing, and leaves out app names and typed text. If the command is
missing, the installed version is older. In the fcitx5 edition, `ngosen-check --settings` also prints the
settings as the settings window shows them and what is set for each app, by name; use it before asking the
user which options are on.

IBus edition: the page is "Kiểm tra" (Check), in the settings window opened by searching "Ngó Sen" in the app
list, or on GNOME from Settings › Keyboard › "Tiếng Việt (Ngó Sen)". Run `ibus-ngosen-check`, which takes no
options. Releases before 1.6.5 name it `ngosen-check`, and releases before 1.6.0 have neither: use the page.

### 2. Old version

Compare the version with the
[changelog](https://github.com/ngosen/ngosen/blob/main/CHANGELOG.md), or for the IBus edition with
[its changelog](https://github.com/ngosen/ibus-ngosen/blob/main/CHANGELOG.md). If the problem is fixed in a later
release, update from the same source found in step 0. Do not add the Ngó Sen repository or switch sources to
get an update: the README explains why a machine should follow only one source.

### 3. Setup steps left

Lines marked `[X]` or `[!]` are setup steps still missing. Explain each one; the user presses its button on
the page. Steps that need a new login can all be done first, followed by one log out and back in.

On GNOME with the fcitx5 edition, Qt and X11 apps may still use IBus after setup (`QT_IM_MODULE=ibus` or
`XMODIFIERS=@im=ibus`). The installer and "Đặt cho tài khoản này" (Set for this account) on "Kiểm tra máy" set
fcitx for the running session; apps already open keep the old values until the user logs out and back in. If
an earlier setup left those IBus values in place and the page shows "Đã đăng nhập lại nhưng thiết lập vẫn chưa
có tác dụng" (Logged back in, but the settings still do not apply), ask the user to press "Đặt lại" (Set
again). Logging out and back in is enough to finish the setup.

### 4. Try typing

Ask the user to type `tieengs vieetj` (Telex) in "Gõ thử ở đây" (Try typing here) on the same page. If that is
wrong, go back to step 3. If it is right, the problem is in one app:

- **fcitx5 edition:** ask the user to open the app, click into its text field, return to the page and press
  "Kiểm tra lại" (Check again). The list "App đang kết nối với fcitx5" (Apps connected to fcitx5) is only
  updated then. In a terminal, ask the user first, then run `ngosen-check --include-apps`.
  - The app is missing from the list: it has not connected to the input method. This is usually how it was
    installed (snap, Flatpak) or its toolkit. Look it up in the known problems below; changing the typing mode
    will not help.
  - Exception: on GNOME 46 to 50 with fcitx5 older than 5.1.22, apps relayed by GNOME Shell are not named, so
    the list cannot be trusted. Use "Test một app" (Test an app) on the page instead.
  - The app is listed but the text comes out wrong or doubled: go to step 5.
- **IBus edition:** the page has no app list. Ask the user to type `Tieengs Vieetj cos daaus` in the app.
  Raw letters mean the app has not connected; wrong letters mean step 5.
- **fcitx5 freezes or crashes:** follow "Log fcitx5 hoặc backtrace" in the
  [bug report form](https://github.com/ngosen/ngosen/issues/new?template=bug_report.yml).

### 5. Known problems, then Gạch chân (Preedit)

Check the known problems below. If none fits, switch only this app to Gạch chân (Preedit): in the app, press `` ` `` to
open the mode menu next to the cursor and choose "Gạch chân (q)" (see
[the `` ` `` menu](ai-guide.md#mode-menu-) if it does not open). Ngó Sen remembers the choice for that app.
Warn the user that in Preedit, the word being typed is underlined, and finishing it with Space before clicking
avoids the known click problems.

### 6. Still wrong: report it

Ask the user to type until the mistake happens, then save the typing log at once: "Lưu nhật ký gõ" (Save
typing log) in the Ngó Sen menu (the tray, or the top bar on GNOME), or `ngosen-save-log` in a terminal (in
the IBus edition `ibus-ngosen-save-log`, or `ngosen-save-log` only if that is missing). The log keeps only the
last two thousand events, about half a minute of typing in a browser, so typing on after the mistake pushes it
out. Wait a second between two saves, since a save in the same second replaces the previous file. The file is
`~/.local/state/ngosen/typing-<date>-<time>.log`.

Help the user fill in the [bug report form](https://github.com/ngosen/ngosen/issues/new?template=bug_report.yml):
keys typed, what appeared, what was expected, the app and how it was installed, the typing mode, and the
copied result from step 1. The user reads the log, attaches it, and sends the report. Without a GitHub
account, "Nhắn qua Facebook…" on the "Kiểm tra máy" page copies the same result as "Chép kết quả" and opens a
message to Ngó Sen's Facebook page; rule 2 applies before sending it. Users of the IBus
edition report at [ibus-ngosen](https://github.com/ngosen/ibus-ngosen/issues).

## Not bugs

- The switch key opens a menu instead of switching, inside one terminal program: Vietnamese was turned off for that
  program. Press `p` ("Gõ lại tiếng Việt trong …") to turn it on again.
- A word that is not Vietnamese goes back to the letters typed (`text` stays `text`): "Giữ nguyên từ không phải tiếng Việt"
  (Auto Restore Invalid Words) under "Sửa chữ" (Fixing words) on "Nâng cao" (Advanced).
- In Telex, `is`, `of`, `if` and 13 other English words that share keys with a Vietnamese syllable give the
  syllable (`í`, `ò`, `ì`), except after an English word (`he is`). Double the last key for the English word (`iss`), or turn on
  "Ưu tiên từ tiếng Anh trùng phím" (Prefer English words with the same keys) under "Sửa chữ" on "Nâng cao".
- Words such as `door`, `virus`, `gas` and `test` stay English either way. For the Vietnamese word of the same keys (`víu`),
  tap `Ctrl` right after the word, or erase its last letter and type it again.
- A common misspelling stays as written (`phaafm` gives `phầm`), so that it need not be typed again. With
  **Sửa lỗi trượt phím** on it may become the word the keys were likely meant for (`phần`).
  For the keys themselves, tap `Ctrl` twice before Space in Gõ Sen mode.
- `òa`, `úy` instead of `oà`, `uý`: no longer in the settings window; set `ModernStyle=False` in
  `~/.config/fcitx5/conf/ngosen.conf`, then run
  `dbus-send --session --type=method_call --dest=org.fcitx.Fcitx5 /controller org.fcitx.Fcitx.Controller1.ReloadAddonConfig string:ngosen`,
  or the next English/Vietnamese switch writes over the edit.
- `--` becomes `—`: "Hai gạch nối ra gạch dài" (Double Hyphen to Em-Dash (--)) under "Khác" (Other)
  on "Nâng cao" (Advanced).
- `afaaa` gives `àaaa`: a drawn-out word keeps its marks and the repeated letters have none, as in UniKey.
- In the fcitx5 edition, Đoán dấu (`GuessDiacritics`) starts off because it can change words meant to stay
  plain (`mac` can become `mạc` or `mắc`). Upgrading turns it off in saved settings, even if it was on. To use
  it, turn on "Đoán dấu" (Add marks to words typed without them) under
  "Sửa chữ" (Fixing words) on "Nâng cao" (Advanced). Turning it off only stops marks being added as you type:
  the marks Cứu chữ offers for words typed without them still need Đoán dấu, "Sửa lỗi trượt phím" (Fix mistyped
  words) or "Học từ chữ bạn gõ" (Learn from what you type) on.
  In apps that report the field's text, Đoán dấu can add marks to an ordinary unmarked word only when it ends
  (Space, punctuation) or on the next key. Once the user types past it, `qua` can stay `qua` even where
  they meant `quá`.
- No emoji next to the cursor after an update: emoji suggestions and Yahoo Messenger codes were removed, and no
  setting brings them back. The desktop has its own emoji picker (Super+`.` on KDE, Ctrl+`.` in GNOME apps). A
  word typed often can stand for an emoji as a macro on the "Gõ nhanh" (Quick typing) page. The
  IBus edition still suggests emoji.
- No word list under the cursor after an update: "Gợi ý chữ" (Word suggestions) and "Biết ca dao, tục ngữ và
  thơ xưa" (Know sayings and old verse) were removed. No setting brings them back. Fixing typos, Đoán dấu and
  what was learned work as before.
- Space drops an extra key or splits a word, any word, such as `víd` to `ví` and `côngty` to `công ty`: "Tự bỏ phím
  thừa và thêm space" (Drop extra keys and add missing spaces, `DropExtraKeys`) under "Nâng cao" → "Sửa chữ" is on by default. Backspace right after the space gives the word
  back. Turn the switch off to stop it; words that are not Vietnamese still go back to the letters typed. With
  "Sửa lỗi trượt phím" (Fix mistyped words) on, such a key may still be fixed as a typo.
- `chổ` becomes `chỗ`: "Sửa lỗi hỏi, ngã" (Fix mixed-up hỏi and ngã, `FixMisspellings`) under "Sửa lỗi gõ"
  (Fixing typos) on "Gõ chữ" (Typing) is on by default and fixes common spellings that are never right.
  Backspace right after the space gives the word back. A capitalized word inside a sentence and a word the
  user added to the dictionary stay. Turn the switch off to stop it.
- `xem phmi` becomes `xem phim`: "Sửa lỗi trượt phím" (Fix mistyped words, `FixTypos`) is off on new installs and kept as it was on upgrade.
  Turn it on under "Sửa lỗi gõ" (Fixing typos) on "Gõ chữ" (Typing). It is only on or off, with no level to choose. With only the new switch on, fixes
  keep the marks the user typed (`tôi gõ phmis` becomes `tôi gõ phím`, `mọi mguoifw` becomes `mọi người`, `retne` becomes `trên`). With
  both on, fixes can also add marks (`bàn phmi` becomes `bàn phím`). Backspace right after a fix gives back
  what was typed in apps that report the text.
- Neither works in a terminal. Someone who turned on "Đoán cả trong terminal" (Guess in terminals too) in an
  earlier version keeps it; it is `GuessInTerminals` in `~/.config/fcitx5/conf/ngosen.conf`.
  "Học từ chữ bạn gõ" (Learn from what you type) under "Học" (Learning) on "Gõ chữ" works with both off too:
  it then keeps the words typed with marks and changes none. With Đoán dấu or Sửa lỗi trượt phím on, outside terminals,
  erasing a whole slip before Space and retyping the right word the same way twice in a row can teach the correction, for example
  `chweir` → `chửi`. To stop learning, turn off the learning switch.
- `apps` keeps becoming `ápps`: Ngó Sen skips slips like `ápps` when learning, but an entry already learned
  stays until forgotten. Under "Học" on "Gõ chữ" (Typing), open "Chữ đã học" (Learned words), then "Xem chữ mới" (View the new words) in Qt
  or "Chữ mới đã học" (New words it learned) in GTK and press "Quên" (Forget) next to `ápps`.
- `ko` + Space gives `không`, `dc` gives `được`: chat abbreviations, off on a new install; people who
  updated from 1.15–1.19 still have them on unless they turned them off. Backspace right after the
  space gives back what was typed, that time only. To keep one as typed, turn off "Bung" (Expand) for it in
  the table on the "Gõ nhanh" (Quick typing) page of the settings window; the table lists the built-in abbreviations
  with the user's own macros, and the "Đang tắt" (Turned off) filter shows the ones turned off. While macros are on and the
  user's own macro has the same key, its "Bung" switch is greyed out because the macro wins; remove or rename
  that macro first. While they are off, "Viết tắt chat có sẵn…" (Built-in chat
  abbreviations…) on the same page lists them with a box each; "Bật N chữ" (Turn on N) turns on the ticked
  ones. Once on, "Bung chữ viết tắt khi chat" there turns them off. In
  VS Code and editors built on it they expand in the editor; the built-in terminal is recognised from the
  second word in "Gõ Sen" mode, not in "Gạch chân".
- `nhuwg` + Space gives `nhưng`, and `tienf` + Space gives `tiền`: when the word ends and the result is a known
  word, Telex can complete a final `ng` (Unicode charset) or add a missing circumflex or horn (with "Tự khôi
  phục từ gõ sai" on). Teencode keeps `nhưg`.
- `vvtj` gives `việt` in BiAn. Each syllable is the initial key, the rhyme key, then a tone key (`s`, `f`, `r`, `x`,
  `j` as in Telex) or Space. Telex is still the default. The "Gõ BiAn" (BiAn typing) page is in the settings only while BiAn is
  selected, for every app or for a single one.
  - Level 1, "Gõ đủ" (every word in full), is the default. Level 2 adds shortcuts: 151 common words from one letter
    and Space, 24 more with a second Space. Level 3 adds nine keys that combine a final consonant and a tone. Level 4
    adds 300 phrases that end with the semicolon key, so `ls; cd` in a terminal can change too.
  - The box next to the cursor shows which keys can come next when the user pauses. It can stay on or be turned off,
    and is hidden in password fields.
  - Space keeps common English words and abbreviations as typed (`ios`, `dashboard`, `TV`), letters right after a number (`200k`, `100ml`)
    and any word the user added on the "Chữ đã học" (Learned words) page. A tap of Ctrl right after gives the
    Vietnamese (`ios` → `nhó`), and another tap gives the English back. Backspace edits such a word letter by letter.
    Where the input method cannot delete text ("Gạch chân" mode), short words such as `ios` still become `nhó`.
  - Macros, "Gõ ngắn" (short typing), "Đoán dấu" (word guessing), "Cứu dấu" (tone fixing) and typo correction do not
    work with BiAn yet. To learn the keys, see the [BiAn lessons](https://ngosen.github.io/bian/) (in Vietnamese).

## Known problems

Some of these, with fixes, are in the README under
["Khắc phục sự cố"](https://github.com/ngosen/ngosen#khac-phuc-su-co) (Troubleshooting):

- GNOME drops keys, or does not remember the typing mode per app: the section on the GNOME extension.
- If a word in "Gạch chân" (Preedit) in a native Wayland app disappears on a window switch on GNOME 48 or
  later, check that the Ngó Sen GNOME Shell extension (`forward-keys@ngosen.github.io`) is enabled.
  With it on, the word is kept for the original window and typed there when the user returns.
- On KDE Wayland, erasing back to the word before in a terminal and changing its marks needs Plasma 6, a login
  after the update and "Ngó Sen mouse clicks" on in System Settings → Desktop Effects. It is off on a
  computer with a touch screen or pen.
- Firefox on GNOME Wayland types underlined (Preedit) while the GNOME extension is off, since Firefox reports
  clicks too late for Gõ Sen. Turn the extension on, or pick Gõ Sen for Firefox in the mode menu.
- In "Gạch chân" (Preedit) in Firefox on GNOME Wayland, Backspace right after Space reopens the word
  for editing in most fields since 1.15.3; on an older version, follow step 2.
- Preedit loses the unfinished word on a click in Chrome, Chromium or Electron apps on GNOME Wayland, and in
  GTK apps using the ibus module on X11 (xed, GNOME Text Editor on Linux Mint 22): fixed in fcitx5 5.1.20.
- By default, the Firefox address bar shows suggestions only after the underlined Preedit word is committed.
  To show them while typing, open `about:config`, find `browser.urlbar.keepPanelOpenDuringImeComposition`, and
  set it to `true`. Gõ Sen sends letters directly to the field and works with the default.
- Preedit in LibreOffice on KDE Plasma Wayland shows the underlined word twice after a click: the section on
  LibreOffice.
- VS Code from snap types raw Telex (`tieengs`): the section on VS Code.
