[Tiếng Việt](README.md)

# Ngó Sen

Ngó Sen is a Vietnamese input method for fcitx5 on Linux that types like UniKey on Windows.
fcitx5 runs on GNOME, KDE, Xfce, Sway and Hyprland and uses little RAM.
[The IBus version](https://github.com/ngosen/ibus-ngosen) runs on IBus, GNOME's built-in input method, and on
Cinnamon, Xfce and KDE Plasma set up with IBus. Both versions share the same typing core, so they currently
have the same features; pick whichever you prefer. New features reach the IBus version a little later.

The settings window comes in two versions: Qt and GTK (styled like GNOME apps). GNOME, Linux Mint
(Cinnamon) and Xfce open the GTK version; other desktops open Qt. On KDE and GNOME, the window follows the system's
light or dark theme. Changes are saved immediately, with a "Hoàn tác" (Undo) button.

GTK version on GNOME:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-gtk-dark.png">
  <img alt="Ngó Sen settings window, GTK version, Typing page, on GNOME" src="docs/screenshots/settings-gtk-light.png" width="750">
</picture>

Qt version on KDE Plasma:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-dark.png">
  <img alt="Ngó Sen settings window, Qt version, Typing page, on KDE Plasma" src="docs/screenshots/settings-light.png" width="750">
</picture>

## Main features

- Cứu chữ (convert text typed before switching to Vietnamese): if you forgot to enable Vietnamese and
  typed `tieengs vieetj`, press the key to switch to Vietnamese and the text becomes `tiếng việt`.
  Tab or Esc restores what you typed. If the text contains a word that cannot be converted, such as
  `abc`, Ngó Sen only shows a suggestion; press Enter to accept it. Cứu chữ remembers nothing in password fields.
- Cứu dấu (add, change or remove a tone mark): select a word and type a tone key, such as
  `nhanh` + `s` → `nhánh`. In Gõ Sen (direct typing, no underline), you can also click just after a word
  and type a tone key without selecting it: `nhanh|` + `s` → `nhánh`.
  This works in apps that let the input method read surrounding text. Chromium, Vivaldi, Cốc Cốc and WPS
  on X11 also support it through selected text. Tab or Esc restores the keys you typed.
  OnlyOffice does not support it yet, because the app reports neither surrounding text nor selected
  text to the input method. Tested with OnlyOffice 10.0.0 Document Editor on X11. Typing a tone key
  replaces the selected text as normal typing would. Ctrl+Z restores the text.
  - In Sen, to add missing marks across a sentence, select two or more words on one line and press `w`
    (Telex) or either `7` or `8` (VNI), as in `toi go phim` → `tôi gõ phím`. If the suggestion box appears next
    to the cursor, use `←` or `→` to change the current word, press `Enter` to keep it and move on,
    or click a suggestion.
- Per-app mode menu: press `` ` `` to open a menu next to the cursor.
  Choose "Gõ Sen" (key 1), "Gạch chân" (preedit with an underline, q) or "Tắt" (off, e); Ngó Sen
  remembers the choice for that app. "Gợi ý emoji" (w) turns emoji suggestions on or off for the app, "Gợi ý chữ" (g) word suggestions. Select the app's original mode again
  (usually Gõ Sen) to return to the global settings; choosing "Tắt" is still remembered for that app.
  The menu only opens while Vietnamese is enabled.
- Emoji suggestions: off until turned on for an app with "Gợi ý emoji" (w). Then after a word such as
  `cười`, `con mèo` or `haha`, emoji for it appear next to the cursor (`; 😂 Tab 🤣 1. 😄 …` after
  `cười`). The key shown picks that emoji, Backspace right after takes it back, Esc keeps the text. Left
  alone for 4 seconds, the list goes away. A new install starts with the built-in keywords off: turn words
  on, or "Bật hết" for one emoji, on the Emoji page.
- Word suggestions: need Đoán dấu (adding marks to words typed without them), "Sửa chữ gõ sai" (Fix mistyped
  words) or "Học từ chữ bạn gõ" (Learn from what you type) on, and are off until turned on for an app with "Gợi ý chữ" (g). While a word is being typed, a small list under the cursor shows a row of
  up to five words it may become, going by the words before it. A sentence's first word typed without marks,
  which Đoán dấu leaves plain, also gets its spellings with marks (`viet` offers `Việt`), and the name it
  starts when the next word is nearly sure (`viet` offers `Việt Nam`); a pick is learned. After a word with a
  capital, a word that makes a name with it is offered with one too (`Việt`, then `Nam`). With Đoán dấu off,
  the list reads the words before typed without marks as if they had them, so `toi di` then `h` still offers
  `học`, while the field keeps them as typed. Right after a word
  and a space (or a pick), when the words that usually follow are likely enough, the list shows them before
  any letter is typed: `;` or Tab takes one, Esc hides the list, and typing on changes it to the word being
  typed. It does not show after a full stop. While typing, `;` takes the highlighted first word, Tab the
  second, and 1, 2 and 3 the third to fifth. Digits pick only once two letters are typed, so `x2` and `t5` stay
  as typed. A key the input method types marks with, such as a digit in VNI, picks nothing. A click takes any
  word. To type a digit right after a word while the list shows, tap the word lock key (Ctrl by default) first. After Backspace takes back a pick made with a digit, digits type until the word ends. On the
  "Đoán chữ" (Word guessing) settings page, "Gợi ý cụm chữ" (Phrase suggestions, on by default) adds up to four
  phrases right after the first word (which stays a single word), where Tab takes the first (with no other word, a phrase takes the first row): the word being typed with a word that often follows
  it (`cong` offers `công ty`, `cộng hoà`; `troi` offers `trời ơi`, `trời đất`). Phrases do not show for a word that is one of your macros (Tab still expands it), show from the second letter
  on, and a sentence's
  first word left without marks does not count as context. The word comes
  with a space: `.` `,` `!` `?` `)` typed right after take the place of that space, and Space right after adds no second one.
  Backspace right after a pick brings back what was typed; Esc closes the list until the word ends. The
  list does not show in terminals, password fields or address bars. On GNOME Wayland it does not show in apps
  that type through GNOME Shell's IBus either: they report their text too late to pick a word safely. Firefox
  on KDE Wayland does not report its text again after a pick, so there Backspace right after a pick only
  deletes the space.
- Separate English/Vietnamese toggle: new installations start in Vietnamese and use Ctrl+Shift, as in UniKey;
  existing installations keep their switch key and current language setting. By default, the switch changes
  all apps at once, and the choice survives logouts. In English mode, typing works as if no input method were
  active. Choose Each app under Switch Applies To on the Shortcuts page to keep a separate choice for each
  app, as before. Apps set to OFF in the ` menu stay in English.
- Typing English while Vietnamese is enabled: words that cannot become Vietnamese revert to the exact
  keys you typed, usually as you type and at the latest when you press Space. Measured with Telex and
  default settings on 9,884 common English words: 92.9% are correct before Space and 96.9% after Space.
  Most of the remaining 3.1% match the keystrokes for a Vietnamese word: `this` → `thí`, `is` → `í`,
  `has` → `há`, `too` → `tô`, `been` → `bên`, `car` → `cả`, `test` → `tét`, `box` → `bõ`;
  a few are proper names with doubled letters (`russia` → `rusia`). To keep English, double the tone key:
  `thiss` → `this`, `russsia` → `russia`.
- Word finalization key: press and release Ctrl alone (the default) to keep the word as displayed,
  without adding tone marks or expanding macros. The next key starts a new word. For example, type
  `tunx`, press and release Ctrl, then press Space to keep `tũn`.
- Đoán dấu (adding marks) is off by default because it can also change words you meant to leave plain
  (`mac` can become `mạc` or `mắc`). Turn on "Add marks to words typed without them" on the "Đoán chữ"
  (Word guessing) settings page. Upgrading turns Đoán dấu off in saved settings, even if it was on.
  When it is on, typing `toi di hoc` gives `toi đi học`, and `tôi khong biet` gives `tôi không biết`.
  The first word of a sentence keeps the marks you typed, as nothing before it tells which it needs.
  Once a sentence has a word you typed with marks, a plain word that is a word as it is stays so
  (`tôi thay pin` keeps `thay`): someone who types marks left it plain on purpose.
  Names of people and places of two words or more, typed with each word
  capitalized mid-sentence, take their marks from a list of 15,170 names (from Wikidata), rare ones included.
  With "Biết ca dao, tục ngữ và thơ xưa" (Know sayings and old verse) on, ca dao, tục ngữ and old verse
  typed without marks take theirs from a list of about 43,000 lines once four words in a row match
  (`ai ai cung tuong bau hien` gives `ai ai cũng tưởng bậu hiền`); it is off by default, as it takes about
  8 MB more memory. With suggestions on, the box offers the rest of a line once four words of it in a
  row are typed (`mot con sau lam` offers `rầu nồi canh`). A line with variants offers each, up to three
  (`cong cha nhu nui` offers `thái sơn` and `ngất trời`); four words that go on more ways offer none. After a few runs common in
  prose, such as `có thể thay đổi`, the box waits for one more word of the line.
  The sayings switch works with Đoán dấu off too, as long as Fix mistyped words or Learning is on: a line
  then keeps the marks typed, and the box still offers the rest of a line typed with marks (`một con sâu làm`
  offers `rầu nồi canh`).
  Cứu chữ offers marks for words typed without them (`di hoc` → `đi học`) with Đoán dấu off too, as long as
  Fix mistyped words or Learning is on; it only offers them, and `Tab` or `Esc` keeps what was typed.
- "Sửa chữ gõ sai" (Fix mistyped words) is on by default. It is in "Sửa lỗi gõ" (Fixing typos) on the
  Word guessing page. It is only on or off, and fixes as boldly as it can: a word with an extra key next to
  the one meant (`chweir` gives `chửi`) and, with Telex, a word two or three keys off, as on phone keyboards
  (`rhyws` gives `thứ`). Now and then it changes a word that was right (`env` to `ven`); in most apps, Backspace
  right after the space gives it back. If you had turned
  Đoán dấu off before upgrading, the new switch starts off too. With only Fix mistyped words on, a fix keeps
  the marks you typed. `xem phmi` becomes `xem phim`, `tôi gõ phmis` becomes `tôi gõ phím`, `mọi mguoifw` becomes
  `mọi người` and `retne` becomes `trên`. This also works for the first word of a sentence. With Đoán dấu on as well,
  fixed words can also get marks (`bàn phmi` becomes `bàn phím`). Backspace right after the space puts
  a word Ngó Sen marked or fixed back as typed (`phim` back to `phmi`). To use either switch in
  terminals and old X11 apps using XIM, turn on "Đoán cả trong terminal" (Guess in terminals too).
  There Ngó Sen cannot correct earlier words, so it guesses wrong more often. Both features learn
  from what you type. See [What word guessing learns](#what-word-guessing-learns).
- Macros: with "Gõ tắt chữ hoa" enabled, a `ko` → `không` macro expands `Ko` to `Không`;
  typing the shortcut in lowercase keeps the capitals you saved (`blackpink` → `BLACKPINK`).
  On the Macros page, use "Thêm từ tệp…" (Add from a file; "Thêm…" in the GTK window) to import macros from Unikey, EVKey, or ibus-bamboo
  (`ukmacro.txt`, `evkmacro.txt`) and "Lưu ra tệp…" (Save to a file; "Lưu…") to save a file all three can open.
  Content that already contains uppercase letters stays unchanged: with `ip` → `iPhone`, typing `Ip`
  still produces `iPhone`.
- Tray menu: switch quickly between Telex and VNI, or toggle individual automatic capitalization options,
  useful when typing terminal commands. You can hide less-used items on the "Giao diện" (Appearance) page;
  "Cài đặt" (Settings) and "Lưu nhật ký gõ" (save typing log) are always shown.
- Settings window: pages include "Gõ chữ" (Typing), "Gõ nhanh" (Quick typing), "Gõ tắt" (Macro), "Phím"
  (Keys), "Giao diện" (Appearance), "Có gì mới & mẹo" (What's new & tips), "Kiểm tra máy" (Check my machine)
  and "Giới thiệu" (About). "Phím" includes the "Phím tắt" (Shortcuts) tab. Options on the "Gõ chữ" page,
  the "Phím tắt" tab of the "Phím" page, and the "Giao diện" page have short explanations, often with
  examples. The "Giao diện" page has a tray icon preview and an interface language selector. "Có gì mới &
  mẹo" explains new features and typing tips. After an update to a version with new features, a notification
  appears once to open this page. The "Giao diện" page has a button to switch to the other settings window
  (Qt or GTK) and install it if needed. GTK requires libadwaita 1.5 or later (Ubuntu 24.04, Linux Mint 22,
  Debian 13); Debian 12 only has the Qt version.
- "Kiểm tra máy" page: shows setup steps, the number of issues still to fix, and buttons to fix each one
  or "Sửa cả N việc" (fix all N issues). It includes a typing field, a way to test an app with a typing log,
  and options to send results through Facebook or GitHub, or copy them.

See [CHANGELOG.md](CHANGELOG.md) for details of each version.

### What word guessing learns

Ngó Sen learns from what you type, even with both Đoán dấu and Fix mistyped words off; it then changes no
word and only learns, so guesses fit better once you turn them on. Learning is on by default, and the first
time it learns, a desktop notification says so once.

- What: words with marks that Ngó Sen put into a field, both words you typed with marks and words you
  put back as typed with Backspace twice after a wrong guess (the count
  is kept in memory only), and words you pick from the suggestion box, with marks or without, unless
  Backspace right after takes the pick back. Words it marked itself only once you leave them so through
  the next run. Not text from macros.
- Words typed without marks on purpose: a word without marks that Ngó Sen does not know, such as the
  name `gemini`, is learned the third time you type it and go on typing, so fixing typos leaves it alone;
  each later time counts again, and from the fifth time the suggestion box can offer it. Only words of 2
  to 10 letters from a to z, and not in a terminal or a field that may be a command line. Until a word is
  learned, its count stays in memory and starts again when fcitx5 restarts.
- Fading: words the guessing table lacks, such as the name `gemini`, fade, with marks or without. Once
  their counts add up to more than 260, they are halved, more than once if needed, as are the runs of two
  or three words holding one; a word whose count reaches zero is forgotten, so Ngó Sen may fix it again.
  A word you keep typing is learned again, so it lasts longer than a slip left alone. Words in the table,
  and runs of only such words, never fade.
- What is kept: runs of one, two and three words with how often each came, and where a run of typing
  started and ended. Put together, they can show short sentences you typed.
- When: when a run of typing ends, that is, you leave the field, click, press Enter, or type 200
  syllables. Text typed and then deleted with Backspace may still have been learned.
- Never: in password or private fields. In a terminal only with "Đoán cả trong terminal" on, and even then
  not when Ngó Sen can tell it hides what you type (judged from signs, so it can miss). Words typed over
  (below) are learned in a terminal with the slip fix switch on the "Gõ tắt" page instead. Nothing in Off
  mode or with learning off.
- Where: `~/.local/share/ngosen/learned-diacritics`, plain text only you can read, saved every 5 minutes
  when there is something new and when fcitx5 quits. Nothing is sent anywhere.
- Used lately: so the suggestion box can offer the words you used lately first, Ngó Sen also notes when
  each learned word was last learned, counted in words learned since rather than in time, in
  `~/.local/share/ngosen/learned-diacritics.recent`. It keeps at most 10,000 words, dropping the ones
  least lately used first and the ones faded from the file above, and is saved and removed together
  with it.
- Words you erase and retype: press Backspace right after a wrong word (a wrong fix, or a typo like
  `cvais`), erase it and type the right word (`cái`) the same way twice in a row, and from then on `cvais`
  and Space gives `cái` with the marks from the word you retyped. Only learned when the old word is no
  Vietnamese or English word, no chat abbreviation and not in capitals, the new one
  is in the spelling list, and without marks they differ in one or two letters (words that differ only in
  marks are left to Đoán dấu). A slip erased whole before Space (`chweir`) and typed over with the right
  word (`chửi`) is learned the same way, when the keys are one slip from the right word, or two for a word
  of four keys or more (not in terminals). Backspace right after the change gives back what you typed and stops it.
  Only where Đoán dấu or Fix mistyped words runs, the output is Unicode and the text is for people: not in
  address bars or password fields, as for chat abbreviations; in a terminal only with the slip fix switch
  on the "Gõ tắt" page on, and only into words with marks. The words it changes are kept in
  `~/.local/share/ngosen/learned-diacritics.corrections`, saved and removed together with the learned
  words; with learning off it stops changing them but keeps the list. On the "Đoán chữ" page, "Xem chữ được thay"
  (View the words it changes) lists them, and "Thôi thay" (Stop changing) drops one.
- View, forget, turn off: the "Đoán chữ" page has "Xem" (View), "Quên hết" (Forget all) and the "Học từ
  chữ bạn gõ" (Learn from what you type) switch. Restoring defaults keeps what was learned and the switch.
- Forget one word, your own words, save to a file: "Chữ mới đã học" (New words it learned) lists the
  learned words the table lacks (names, foreign words, and slips learned by mistake), with a search box and
  a "Quên" (Forget) button each; forgetting a word forgets every phrase holding it, though it is learned
  again if you keep typing it. "Chữ của tôi" (Your words) takes words or phrases of up to 6 words that you
  add: Đoán dấu and suggestions know them at once, they never fade, and Forget all keeps them. They are kept
  in `~/.local/share/ngosen/my-words`. "Lưu ra tệp…" (Save to a file) writes what was learned and your words
  to a file only you can read; "Thêm từ tệp…" (Add from a file) merges it back, each phrase at the larger of
  its two counts, so adding the same file twice counts it once. Export Backup has an "Include what Đoán dấu
  learned" box too, unticked since learned words can show sentences you typed; restoring a backup with them
  merges them, and Undo does not take them out. Needs fcitx5 running with Đoán dấu or Fix mistyped words on.
- Chat abbreviations: press Backspace right after an abbreviation expands, the next time it expands too,
  and from then on it stays as typed. `~/.local/share/ngosen/kept-chat-shorthand` holds only which
  abbreviations were taken back and how many times in a row, nothing else you type. It counts while
  learning is on, with Đoán dấu on or off; "Quên hết" clears it too, and the "Gõ tắt" (Macro) page can
  make each one expand again.

## Which mode to use

Ngó Sen has two modes: Gõ Sen and Preedit. Use Gõ Sen as your main mode: open Ngó Sen settings,
go to "Gõ chữ" and select "Gõ Sen" in the "Chế độ gõ" (typing mode) row.

Gõ Sen sends text straight to the app, without an underline. Suggestions in address bars and search
fields update with each key. Browsers, terminals, Zalo and LibreOffice all use Gõ Sen; Ngó Sen detects
how the app receives text, so you do not need to switch modes.

Telex is used and tested daily. VNI and other input styles work but have not been tested thoroughly.

## Install

The command below installs on Fedora, Ubuntu (24.04 or later), Debian (12 or later), Kali, deepin, LMDE,
Devuan, Parrot, Arch, Artix, CachyOS and openSUSE Tumbleweed on x86_64. Ubuntu 22.04 and Linux Mint 21 can
use versions up to 1.6.4. Fedora, Ubuntu, Debian and Kali also have ARM 64-bit (aarch64) packages:

```
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash
```

The command downloads the package for your distro from the
[latest release](https://github.com/ngosen/ngosen/releases/latest), checks its SHA-256 hash and asks
before installing. Run it again to update to a new version; existing settings are kept.

No need for the settings window (headless, Sway, i3, configuring by file)? With the fcitx5 edition, add `--no-settings-window`
to leave out its Qt and GTK packages; see [Without the settings window](#without-the-settings-window).

The command adds Ngó Sen to the input method list and sets it up for your desktop:

- GNOME (Ubuntu's default desktop): replaces IBus with fcitx5 and enables the typing fix extension.
  If there is no system tray (as on Fedora), it adds the
  [Input Method Panel](https://extensions.gnome.org/extension/261/) extension so the input method icon
  and menu appear in the top bar.
- KDE Plasma (Wayland): selects fcitx5 in System Settings → Virtual Keyboard so Qt apps such as Kate
  and Dolphin can also use it. If WPS Office is installed, sets `QT_IM_MODULE=fcitx` for WPS only.
- Xfce, Cinnamon, MATE (X11, Debian and Ubuntu): uses im-config to set fcitx5 as the input method.
- Sway, Hyprland: run the one-line installer from a terminal in your desktop session to add Ngó Sen to
  the input method list and start fcitx5. No logout is needed; just press the toggle key to start typing.
  The installer does not edit your desktop config. To start fcitx5 automatically on your next login,
  paste the command it prints. If Sway has no user config yet, also run the command printed earlier
  to copy the system config.

On other desktops, log out and back in after installation. Press and release Ctrl+Shift, as in UniKey, to switch
between English and Vietnamese; the tray icon shows V while Vietnamese is enabled. If you installed
Ngó Sen before, your existing toggle key remains (usually Ctrl+Space). To change it, open settings,
go to "Phím", then the "Phím tắt" tab.
Setup only applies to the account running the command. Other accounts on the same machine need to
log in and run the installer again.

### Choose the fcitx5 or IBus version

On the first installation on GNOME, or on Xfce, Cinnamon and MATE using X11 on Debian, Ubuntu and Linux
Mint, the installer asks which version to use if the distro has an IBus package:

1. fcitx5: new features arrive here first; press Enter to select it.
2. IBus: uses IBus instead of fcitx5. The shared typing core gives it the same features; new ones arrive a
   little later.

With `--yes`, the installer skips the question and installs the fcitx5 version. Both versions use
Ctrl+Shift to switch between English and Vietnamese.

The [IBus version](https://github.com/ngosen/ibus-ngosen) (package `ibus-ngosen`) has the fcitx5
version's features: Gõ Sen, emoji suggestions, Teencode, Vim mode, Cứu chữ, text conversion, macros, custom
dictionary, custom keymap and per-app typing modes (press `` ` `` to choose). New features reach it a little
later. Two small things only the fcitx5 version has: Cứu dấu on selected text in every app (the IBus version
does it in X11 apps only), and converting selected text in LibreOffice.

To select the IBus version directly:

```
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --ibus
```

Or select the fcitx5 version directly:

```
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --fcitx5
```

When you run the installer again to update, it keeps the version already installed without asking
again. To switch, run it with `--ibus` or `--fcitx5`.

The two packages cannot be installed together. Switching removes the other package for all accounts
on the machine. On Debian, Ubuntu and Fedora, the old package is removed in the same installation
transaction, so it remains if installation fails. On openSUSE and Arch, the installer stops and prints
the command to remove the other package; remove it, then run the installer again.

When switching from fcitx5 to IBus, the IBus version copies the input style, macros, custom keymap and
custom dictionary from the fcitx5 version on its first run. The installer removes the fcitx5 setup it
created for this account and adds "Tiếng Việt (Ngó Sen)" to GNOME's input sources. On Xfce, Cinnamon
and MATE, it uses im-config to set IBus as the input method and adds Ngó Sen to IBus. Then log out and back in.

When switching from IBus to fcitx5, settings are not copied automatically. Before switching, back up
your settings in the IBus version's settings window, then restore them in the fcitx5 version.
The installer removes the IBus "Tiếng Việt (Ngó Sen)" input source from the account running the command;
other accounts must remove it themselves in GNOME Settings → Keyboard.

See the [IBus README](https://github.com/ngosen/ibus-ngosen#readme) for details and limitations.

### Update through your package manager

Since version 1.5.3, every release is available in signed repos, so you can get new versions through
system updates: `dnf upgrade`, `apt upgrade`, `pacman -Syu` or `zypper up`.

You only need to add the repo once. If you already used the one-line installer, just add the repo.
The package installation command in each block below is for machines without Ngó Sen; after installing,
follow "Setup after installing a package".

The repos share a key with fingerprint `6D4A 2075 F985 3BE8 F6B6 FE7E 7550 1858 158B 36CD`.
Compare this fingerprint with what your package manager shows.

Fedora uses COPR (x86_64 and aarch64):

```
sudo dnf copr enable nguyenphi/ngosen
sudo dnf install fcitx5-ngosen
```

Debian, Ubuntu and their derivatives (Linux Mint, MX…) use the APT repo (x86_64 and arm64):

```
sudo curl -fsSL -o /usr/share/keyrings/ngosen.gpg https://ngosen.github.io/ngosen/apt/ngosen.gpg
echo "deb [signed-by=/usr/share/keyrings/ngosen.gpg] https://ngosen.github.io/ngosen/apt $(. /etc/os-release && echo ${UBUNTU_CODENAME:-$VERSION_CODENAME}) main" | sudo tee /etc/apt/sources.list.d/ngosen.list
sudo apt update
sudo apt install fcitx5-ngosen
```

Kali: replace `$(. /etc/os-release && echo ${UBUNTU_CODENAME:-$VERSION_CODENAME})` with `forky`.
deepin 23 and 25: replace it with `bookworm`. LMDE, Devuan and Parrot: use the underlying Debian version,
`bookworm` or `trixie` (check `/etc/debian_version`: 12 is `bookworm`, 13 is `trixie`).

Arch, CachyOS and EndeavourOS use the pacman repo (x86_64):

```
curl -fsSL https://ngosen.github.io/ngosen/arch/ngosen.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key 6D4A2075F9853BE8F6B6FE7E75501858158B36CD
printf '\n[ngosen]\nServer = https://ngosen.github.io/ngosen/arch/$arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu fcitx5-ngosen
```

openSUSE Tumbleweed uses the zypper repo (x86_64):

```
sudo zypper addrepo https://ngosen.github.io/ngosen/opensuse/ngosen.repo
sudo zypper refresh
sudo zypper install fcitx5-ngosen
```

zypper asks once whether to trust the key; compare the fingerprint, then choose to trust it.

[The IBus version](https://github.com/ngosen/ibus-ngosen) is also in the APT, pacman and zypper repos
above: replace `fcitx5-ngosen` with `ibus-ngosen` in the installation command.

After updating, restart fcitx5 as described in "Restart after installing or updating".

### Setup after installing a package

If Ngó Sen has never been set up on your machine, installing from a repo, a downloaded package or with
`--no-setup` does not add it to the input method list. Ctrl+Shift will not enable Vietnamese yet.

- Open "Cấu hình Fcitx 5" (Fcitx5 Configuration) with `fcitx5-configtool`, go to the input method tab and
  add "Ngó Sen" to the list. If your display language is Vietnamese, fcitx5 adds Ngó Sen automatically
  on its first run, so you can skip this step, unless fcitx5 ships its own Vietnamese list (Arch from
  fcitx5 5.1.25) or you install the RPM package (Fedora, openSUSE): then add it by hand. If
  `fcitx5-configtool` is missing or opens no editor, [edit the profile](#add-by-hand) instead.
- On GNOME, installing from a repo or package does not replace IBus with fcitx5. Run the following block
  to start fcitx5 automatically at login and set environment variables so apps use fcitx5, then log out
  and back in:

  ```sh
  mkdir -p ~/.config/autostart ~/.config/environment.d
  [ -e /etc/xdg/autostart/org.fcitx.Fcitx5.desktop ] || cp /usr/share/applications/org.fcitx.Fcitx5.desktop ~/.config/autostart/
  printf 'GTK_IM_MODULE=fcitx\nQT_IM_MODULE=fcitx\nXMODIFIERS=@im=fcitx\nSDL_IM_MODULE=fcitx\n' > ~/.config/environment.d/90-ngosen.conf
  systemctl --user set-environment GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx SDL_IM_MODULE=fcitx
  ```

  If the top bar has no input method icon, install the
  [Input Method Panel](https://extensions.gnome.org/extension/261/) extension.
  After logging back in, run `gnome-extensions enable forward-keys@ngosen.github.io` once to enable the
  typing fix extension (see "GNOME: typing fix extension").
- On KDE Plasma (Wayland), select Fcitx 5 in System Settings → Virtual Keyboard, then log out and back
  in so KDE starts fcitx5 and Qt apps such as Kate and Dolphin can use it. X11 apps running through
  XWayland (such as older Minecraft versions) need an extra environment variable: run the following
  block before logging out.

  ```sh
  mkdir -p ~/.config/environment.d
  echo 'XMODIFIERS=@im=fcitx' > ~/.config/environment.d/90-ngosen.conf
  ```

  WPS Office, the Flatpak too, needs `QT_IM_MODULE=fcitx`; Ngó Sen sets it for WPS at each login. If
  you install WPS after Ngó Sen, log out and back in.

- On Xfce, Cinnamon and MATE on Debian/Ubuntu/Mint, run `im-config -n fcitx5`, then log out and back in.
  If IBus is installed, this step makes fcitx5 start at login and work in XIM apps such as PlanMaker.

You can run the one-line installer above to perform these steps.
If you already used it and only added a repo for updates, no further setup is needed.

<a id="without-the-settings-window"></a>

### Without the settings window (headless, Sway, i3...)

The settings window needs Qt or GTK. To leave both out, add `--no-settings-window` to the one-line
installer:

```bash
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --no-settings-window
```

It still installs fcitx5's modules that let GTK and Qt apps type, so Qt and GTK libraries remain; what is
left out is the settings window and fcitx5's configuration tool. Installed from a repository or the AUR
without recommended or optional packages, the setup steps above lack `fcitx5-configtool` (and `im-config`
on Debian and Ubuntu X11); run the one-line installer with `--no-settings-window` once to do them.

Settings are in `~/.config/fcitx5/conf/ngosen.conf`, macros in `ngosen-macro-table.conf` next to it.
[docs/ngosen.conf.example](docs/ngosen.conf.example) lists every key with its default value.
`ngosen-check --settings` prints each setting with its name in the file and the value in use. After
editing, run the command below so Ngó Sen reads the files again; otherwise the next English/Vietnamese
switch writes over your edit:

```bash
dbus-send --session --type=method_call --dest=org.fcitx.Fcitx5 /controller org.fcitx.Fcitx.Controller1.ReloadAddonConfig string:ngosen
```

<a id="add-by-hand"></a>

#### Add Ngó Sen to the input method list by hand

Edit the profile by hand when `fcitx5-configtool` is missing or opens no input method editor: the
`fcitx5` package ships that command, but it opens one only with an editor such as `fcitx5-config-qt` or,
on KDE, `kde-config-fcitx5`.

The profile is `~/.config/fcitx5/profile`, or `$XDG_CONFIG_HOME/fcitx5/profile` if your session sets
`XDG_CONFIG_HOME`. fcitx5 writes it back when it exits, so stop it first and wait until it has quit:

```sh
pkill -x fcitx5
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/fcitx5"
```

If there is no profile yet, or it holds only one keyboard (such as `Name=keyboard-us`) and no other input
method, replace the whole file with the one below. Set `Default Layout` to the layout you use (`keyboard-fr`
→ `fr`); otherwise fcitx5 changes your keyboard layout. Do not add Ngó Sen next to that keyboard: Ngó Sen
switches between English and Vietnamese itself, and next to a keyboard it takes the profile for an upgrade
from an old version and may change the switch key.

```ini
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=ngosen

[Groups/0/Items/0]
Name=ngosen
Layout=

[GroupOrder]
0=Default
```

If the profile has other input methods, such as Mozc or a second keyboard, add Ngó Sen to the group you
use. fcitx5 starts in the group named first under `[GroupOrder]`; find the `[Groups/G]` section with that
`Name=` (usually `[Groups/0]`). Unless it already lists `Name=ngosen`, add a `[Groups/G/Items/N]` section
with `Name=ngosen` and an empty `Layout=`, where `N` is the next number in that group. Set
`DefaultIM=ngosen` in that `[Groups/G]` section. If `ngosen` is already the group's first entry, leave
`DefaultIM` as it is: fcitx5 keeps the first entry for when the input method is off.

Start fcitx5 again with `fcitx5 -d`, or on KDE Wayland log out and back in. If you added Ngó Sen to an
existing group, fcitx5 starts on the group's first input method. Click into a terminal that uses fcitx5
and run `fcitx5-remote -n`, which prints the input method in use (`ngosen` is Ngó Sen); this works
without a tray icon. If it is not `ngosen`, press fcitx5's trigger key (Ctrl+Space by default), which turns
on `DefaultIM`, now Ngó Sen. If it is, do not press it: it switches back to the keyboard.

`ngosen-check --settings` shows the English/Vietnamese switch key under `ToggleKey`; a new install uses
Ctrl+Shift.

If Vietnamese does not type, run `ngosen-check`: it reports setup steps still missing, such as the
environment variables that make apps use fcitx5. Then press the English/Vietnamese switch key, since Ngó Sen
may be in English. If `Name=ngosen` is gone from the profile after fcitx5 exits, or the log reports an
error loading `ngosen`, fcitx5 could not load the addon. Read the log: run `fcitx5 -r` in a terminal, or on KDE Wayland read the session log, for example with `journalctl --user -b`.
The usual cause is an install under a prefix other than `/usr` or to the wrong lib directory; see the build
steps in [TU-DUNG.md](TU-DUNG.md).

### Install manually or build from source

To set up your desktop yourself, install with
`curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --no-setup`.

If you prefer not to run a command downloaded from the internet, download a package from
[Releases](https://github.com/ngosen/ngosen/releases) and install it manually. To build from source,
see [TU-DUNG.md](TU-DUNG.md).

### Restart after installing or updating

After each update, or when installing with `--no-setup` or installing a package manually, restart fcitx5:

```
fcitx5 -rd
```

KDE Wayland: log out and back in instead of running that command. fcitx5 started with `fcitx5 -rd`
does not work in Qt apps such as Kate and Dolphin.

### Test features not yet released

Install the [test version](https://github.com/ngosen/ngosen/releases/tag/next-build), built from the `next`
branch when there is a feature to test:

```
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/next-build/install.sh | NGOSEN_RELEASE_URL=https://github.com/ngosen/ngosen/releases/download/next-build bash
```

### NixOS

Add this repo's flake to your configuration, then add the package to the fcitx5 addon list.
Nix builds from the source in this repo:

```nix
# flake.nix
inputs.ngosen.url = "github:ngosen/ngosen";

# configuration.nix, with inputs passed through specialArgs
i18n.inputMethod = {
  enable = true;
  type = "fcitx5";
  fcitx5.addons = [ inputs.ngosen.packages.${pkgs.stdenv.hostPlatform.system}.default ];
};
```

CI builds the package, runs tests and loads it into fcitx5 on a virtual X display.
Open an issue if you encounter a problem. To build from a local clone, see the NixOS section in
[TU-DUNG.md](TU-DUNG.md#nixos).

## Common problems

### GNOME: typing fix extension

The package includes the `forward-keys@ngosen.github.io` extension for GNOME 46 to 51. While you type,
it tells Ngó Sen when a mouse button is pressed, since apps on Wayland do not report clicks to the input
method. Gõ Sen then starts a new word right after a click instead of changing the word before it. The
extension also tells Ngó Sen which app is in use, so typing modes are remembered per app, including apps
without a `.desktop` file. On GNOME 50.0 to 50.3 it delivers keys that GNOME drops
([Launchpad bug report](https://bugs.launchpad.net/ubuntu/+source/mutter/+bug/2169784)).

Typing works without the extension. When it is off, Ngó Sen gets app names from the
`xdg-desktop-portal-gnome` package if it is installed, except for apps without a `.desktop` file. The
"Kiểm tra máy" page reports when the portal has not provided app names and suggests enabling the extension.
On GNOME 46 to 51 (Wayland) it also suggests turning the extension on while it is off, so Gõ Sen knows
about clicks. While the extension is off, Firefox and browsers built on it type in Preedit by default
instead of Gõ Sen, since Firefox reports clicks too late; pick Gõ Sen in the mode menu and Ngó Sen
remembers that choice for Firefox.

The one-line installer enables the extension on GNOME 46 to 51. If you turned it off yourself, the
installer leaves it off, except on GNOME 50.0 to 50.3, where keys are lost without it. After installing
from a repository or a package file, log out and back in, then run once:

```
gnome-extensions enable forward-keys@ngosen.github.io
```

### GNOME Wayland: clicking loses text being typed

In Preedit mode, Chrome, Chromium and Chromium-based apps (Edge, Brave, Electron apps) running natively
on Wayland lose unfinished text when you click, whether in the same field or another one.
GTK apps and all apps on X11 are unaffected.

The bug is in fcitx5 5.1.19 and earlier: when an app resets, fcitx5 tells GNOME Shell to discard the
unfinished text. Version 5.1.20 fixed it. Ubuntu 24.04, Ubuntu 26.04, Debian 13 and openSUSE Tumbleweed
still have older fcitx5 versions; Arch, Fedora 44, Fedora 45 and Debian sid have newer ones.
Ubuntu has been asked to include the fix
([Launchpad bug report](https://bugs.launchpad.net/ubuntu/+source/fcitx5/+bug/2172006)).

Until then, use Gõ Sen, or finish the word with Space before clicking.

### KDE Wayland: LibreOffice repeats text after a click

In Preedit mode on KDE Plasma Wayland, clicking in LibreOffice Writer or Calc while a word is still
underlined makes the word appear twice (type "tiếng", click, type `a`, and you get "tiếngtiếnga").
LibreOffice inserts the underlined text itself without telling the input method; Chinese input methods are
affected too. Use Gõ Sen, finish the word with Space before clicking, or let LibreOffice reach fcitx5 through
its Qt module (this needs the fcitx5 Qt 6 package, such as `fcitx5-frontend-qt6` on Debian/Ubuntu or
`fcitx5-qt6` on Fedora):

```bash
for app in writer calc; do
  cp /usr/share/applications/libreoffice-$app.desktop ~/.local/share/applications/
  sed -i 's|^Exec=libreoffice|Exec=env QT_IM_MODULE=fcitx libreoffice|' \
    ~/.local/share/applications/libreoffice-$app.desktop
done
```

Quit LibreOffice completely, then reopen it from the menu. All LibreOffice windows share one process, so
the first one opened decides for the whole session; Impress is untested. To undo this, delete
`libreoffice-writer.desktop` and `libreoffice-calc.desktop` from `~/.local/share/applications/`.

### Ubuntu: VS Code

Use the `.deb` package from [Microsoft's website](https://code.visualstudio.com/download) or the Flatpak
from [Flathub](https://flathub.org/apps/com.visualstudio.code). Both support Vietnamese typing without
any adjustments.

The snap from App Center lacks the fcitx5 connection, so it produces raw Telex (`tieengs`).
If you must use the snap, route it through XIM (the older X11 input method connection): copy the
`.desktop` file to your home directory, then edit its launch command:

```
cp /var/lib/snapd/desktop/applications/code_code.desktop ~/.local/share/applications/
sed -i 's|^Exec=/snap/bin/code|Exec=env GTK_IM_MODULE=xim XMODIFIERS=@im=fcitx /snap/bin/code|' \
  ~/.local/share/applications/code_code.desktop
```

Quit VS Code completely, then reopen it from the menu. Through XIM, about one sentence in ten has a
word with an incorrect tone mark. To undo this workaround, delete
`~/.local/share/applications/code_code.desktop`.

If you ask an AI assistant for help, send it this along with the problem: "Read
https://github.com/ngosen/ngosen/blob/main/docs/ai-help.md, then help me fix typing with Ngó Sen". The page
tells it to diagnose and leave the fixes to you, and to have you read anything before you paste it. To ask an AI assistant how to use Ngó Sen, such as the `` ` `` menu,
give it this link: https://github.com/ngosen/ngosen/blob/main/docs/ai-guide.md.

Report other problems in [Issues](https://github.com/ngosen/ngosen/issues) on GitHub.
If you do not have a GitHub account, message the
[Facebook page](https://www.facebook.com/profile.php?id=61595753582618). In settings, open "Kiểm tra máy"
and click "Nhắn qua Facebook…" to copy your system information, then paste it into the message.
The Facebook page also posts new version announcements and blog posts.

## Uninstall

The command asks before uninstalling:

```
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --uninstall
```

- GNOME: restores setup for the account running the command. fcitx5 no longer starts at login, apps
  use IBus again, the typing fix extension is disabled, and Input Method Panel is removed if the
  installer added it. Log out and back in to use IBus on GNOME again. Files edited manually after
  installation are kept. fcitx5 remains installed; to remove it too, run `sudo apt autoremove`
  (Ubuntu, Debian) afterwards.
- Xfce, Cinnamon, MATE: restores the system's default input method. If fcitx5 is still installed, it
  may still start automatically; remove it completely with `sudo apt remove fcitx5`.
- KDE: keeps fcitx5 as the virtual keyboard, since it may be used for other input methods.
  To remove it, choose None in System Settings → Virtual Keyboard.
- Sway, Hyprland: when uninstalling with `--uninstall`, remove the line you pasted, then log out and back in.

To uninstall manually:

1. Remove Ngó Sen from the input method list in "Fcitx5 Configuration".
2. Remove the package, then restart fcitx5:

   ```
   sudo dnf remove fcitx5-ngosen       # Fedora
   sudo apt remove fcitx5-ngosen       # Ubuntu, Debian
   sudo pacman -R fcitx5-ngosen        # Arch, CachyOS
   sudo zypper remove fcitx5-ngosen    # openSUSE
   fcitx5 -rd
   ```

Settings are kept for the next installation: `ngosen*.conf` files in `~/.config/fcitx5/conf/`,
and `lotus*.conf` if you used a version before 1.1.0. To remove all settings, delete those files.

## Origins

Based on code from [fcitx5-lotus](https://github.com/LotusInputMethod/fcitx5-lotus) and
[VMK](https://github.com/thanhpy2009/VMK). Licensed under GPL-3.0-or-later.

The core that turns `tieengs` into `tiếng` is the Rust
[bamboo-core](https://github.com/bamboo-vi/bamboo-core) by
[@nguyen10t2](https://github.com/nguyen10t2), ported from the Go
[bamboo-core](https://github.com/BambooEngine/bamboo-core) by
[@t1ld3x](https://github.com/t1ld3x). Both projects are MIT licensed.
The core's English word list comes from [SCOWL](https://wordlist.aspell.net) by Kevin Atkinson.
The table behind diacritic guessing holds word-sequence counts, no sentences, made by
[Tim Sen](https://github.com/ngosen/timsen) from Vietnamese Wikipedia (CC BY-SA 4.0) and FineWeb-2
(ODC-By 1.0); it is licensed CC BY-SA 4.0.
All Ngó Sen packages, including Debian 12, use the Rust version.

Issues and pull requests from before 10/10/2026 are in the archive repo
[ngosen/ngosen-fork-archive](https://github.com/ngosen/ngosen-fork-archive).

### Reusing Ngó Sen's code or ideas

If you copy or modify Ngó Sen's code, keep the GPL-3.0-or-later license and attribution, as the GPL
requires. This also applies when you have AI read the code and rewrite it, because the result is
still code modified from Ngó Sen's code.

If you bring Ngó Sen's approaches to another input method (how it deletes text in each type of app,
how it detects browser address fields…), even if you only take the idea, credit this repository
with a link in your README or release notes.

## Star history

<a href="https://www.star-history.com/#ngosen/ngosen&amp;Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=ngosen/ngosen&amp;type=Date&amp;theme=dark">
    <img alt="Ngó Sen's GitHub stars over time" src="https://api.star-history.com/svg?repos=ngosen/ngosen&amp;type=Date" width="600">
  </picture>
</a>
