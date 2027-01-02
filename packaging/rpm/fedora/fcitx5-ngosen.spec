Name:           fcitx5-ngosen
# Ngó Sen numbers its own releases from 0.5.0; the epoch keeps them above the 3.5.10 builds.
Epoch:          1
Version:        1.23.7
Release:        1%{?dist}
Summary:        Ngó Sen, a Vietnamese input method for fcitx5
License:        GPL-3.0-or-later AND CC-BY-SA-4.0 AND ODC-By-1.0
URL:            https://github.com/ngosen/ngosen
Source0:        %{url}/archive/v%{version}/%{name}-%{version}.tar.gz

BuildRequires:  cmake
BuildRequires:  extra-cmake-modules
BuildRequires:  gcc-c++
BuildRequires:  gettext-devel
BuildRequires:  cmake(Fcitx5Core)

BuildRequires:  cargo
BuildRequires:  rust >= 1.88
BuildRequires:  python3-devel
BuildRequires:  librsvg2-tools

Requires:       fcitx5
# The settings window runs on Qt or on libadwaita. Gtk 4 needs the cairo
# typelib, which Fedora ships in gobject-introspection.
Recommends:     ((python3-QtPy and (python3-pyqt6 or python3-pyside6) and qt6-qtsvg) or (python3-gobject and gobject-introspection and libadwaita >= 1.5))
Requires:       python3-dbus
# Loaded with dlopen at runtime, so the automatic soname requires miss it.
Requires:       libxcb
Requires(posttrans): shadow-utils

%description
Ngó Sen is a Vietnamese input method for fcitx5.

%prep
%setup -q -n %{name}-%{version}

%build
%cmake -DNGOSEN_BYTECOMPILE_PYTHON:BOOL=OFF -DBUILD_TESTING:BOOL=ON
%cmake_build

%install
%cmake_install
%find_lang %{name}
# fcitx5 5.1.25 ships its own default/vi_VN, and an RPM built against an older fcitx5 would keep
# ours and conflict with it after an update (#1120).
rm -f %{buildroot}%{_datadir}/fcitx5/default/vi_VN
%py_byte_compile %{__python3} %{buildroot}%{_datadir}/fcitx5-ngosen

%check
%ctest

%files -f %{name}.lang
%{_datadir}/licenses/%{name}/GPL-3.0-or-later.txt
%{_datadir}/licenses/%{name}/LGPL-2.1-or-later.txt
%{_datadir}/licenses/%{name}/CC-BY-SA-4.0.txt
%{_datadir}/licenses/%{name}/ODC-By-1.0.txt
%{_datadir}/licenses/%{name}/*.license

%dir %{_datadir}/licenses/%{name}
%{_bindir}/fcitx5-ngosen-settings
%{_bindir}/ngosen-check
%{_bindir}/ngosen-save-log
%{_bindir}/ngosen-toggle

%{_libdir}/fcitx5/libngosen.so
%{_libdir}/fcitx5/libngosenmigrate.so

%{_prefix}/lib/environment.d/60-ngosen.conf
%config(noreplace) %{_sysconfdir}/profile.d/ngosen.sh

%{_datadir}/fcitx5/addon/ngosen.conf
%{_datadir}/fcitx5/addon/ngosenmigrate.conf
%{_datadir}/fcitx5/inputmethod/ngosen.conf

%{_datadir}/fcitx5/ngosen/
%{_datadir}/fcitx5-ngosen/
%{_datadir}/applications/io.github.ngosen.NgoSen.Settings.desktop
%{_datadir}/metainfo/io.github.ngosen.NgoSen.metainfo.xml
%{_datadir}/gnome-shell/extensions/forward-keys@ngosen.github.io/
%{_datadir}/kwin/effects/ngosen_click_tell/
%{_datadir}/kwin/effects/ngosen_click_watch/

%{_datadir}/icons/hicolor/scalable/apps/*fcitx-ngosen*.svg
%{_datadir}/icons/hicolor/scalable/apps/ngosen.svg
%{_datadir}/icons/hicolor/scalable/apps/io.github.ngosen.NgoSen.Settings.svg
%{_datadir}/icons/hicolor/scalable/actions/ngosen-*.svg
%{_datadir}/icons/hicolor/scalable/status/fcitx-ngosen*.svg
%{_datadir}/icons/hicolor/*/status/fcitx-ngosen*.png

%dir %{_datadir}/icons/breeze
%dir %{_datadir}/icons/breeze/status
%dir %{_datadir}/icons/breeze/status/22
%dir %{_datadir}/icons/breeze/status/24
%{_datadir}/icons/breeze/status/*/fcitx-ngosen*.svg

%dir %{_datadir}/icons/breeze-dark
%dir %{_datadir}/icons/breeze-dark/status
%dir %{_datadir}/icons/breeze-dark/status/22
%dir %{_datadir}/icons/breeze-dark/status/24
%{_datadir}/icons/breeze-dark/status/*/fcitx-ngosen*.svg

%posttrans
# install.sh says what to do next itself.
[ -n "${NGOSEN_INSTALLER:-}" ] && exit 0
echo "--- Cấu hình Ngó Sen ---"
# posttrans cannot tell an install from an upgrade. KWin starts fcitx5 itself on KDE Wayland, and
# one started with fcitx5 -rd cannot serve Qt apps.
if pgrep -x kwin_wayland >/dev/null 2>&1; then
    echo "Mở 'Fcitx5 Configuration' và thêm bộ gõ Ngó Sen, hoặc đăng xuất rồi đăng nhập lại nếu vừa cập nhật."
    echo "KDE Wayland: chọn 'Fcitx 5' trong System Settings → Virtual Keyboard."
else
    echo "Mở 'Fcitx5 Configuration' và thêm bộ gõ Ngó Sen, hoặc khởi động lại fcitx5 nếu vừa cập nhật: fcitx5 -rd"
fi

%changelog
* Sat Jan 02 2027 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.7-1
- Chrome on GNOME: a box that redraws after each key no longer loses the mark of the word being typed, tieengs gave tiêngs (#1828)
- Firefox, Konsole and kitty on GNOME, and boxes focused right after the address bar in Chrome: tone marks no longer make the letters flicker (#1822, #1823, #1827)
- Apps that report their text late, such as Firefox: words typed fast get fixed too, and BackSpace gives back what was typed (#1833)
- IBus edition: BackSpace gives back a word just changed, and a tone key typed after the space goes back to its word, nguoif wddi gives người đi, in LibreOffice Writer too (#1830, #1833)
- Settings: the switches for showing Teencode, Vim mode and LaTeX symbols in the mode menu are back (#1831)

* Fri Jan 01 2027 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.6-1
- Gõ Sen in web boxes such as Facebook, in Chrome on GNOME: tone marks no longer make the letters flicker at every word, at most at the first mark in the box (#1798)
- Terminals: the mode menu can turn Vietnamese off for one program, such as nvim; the shell and other programs in the window keep it (#1811, #1812, #1816)
- Terminals, with chat abbreviations and slip fixes on: a file name that ends like an abbreviation, such as foo.ko, stays as typed (#1806)
- Terminals, with chat abbreviations and slip fixes on: VNI also gets two swapped letters fixed in a word with a mark, kha1ch hnag2 gives khách hàng (#1808)

* Thu Dec 31 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.5-1
- Telex: barre.com in an address bar and barre.txt on a command line stay as typed; 1.23.4 dropped an r (#1794)
- Terminals on GNOME: after typing in another app such as Chrome, a word erased back to can be changed again, banf b, two BackSpaces and s give bán (#1796)

* Thu Dec 31 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.4-1
- Chrome and Brave on GNOME Wayland: tone marks in the address bar mostly show at once; letters went missing for a moment at each of them (#1792)
- Telex: doubling a tone key to undo it in an English word gives the common word, casse gives case (#1775)
- A word erased back to keeps its tone when digits follow, việt2026, in terminals and other apps that report no text (#1784, #1788)
- Kitty and Konsole on GNOME: Backspace after a wrong tone key no longer doubles the word (#1783)
- A word erased back to can be changed again in Sublime Text from Snap or Flatpak on GNOME (#1779), and right after switching to a terminal (#1786)
- A corrected typo can be given its tone again after Space and Backspace (#1785)
- The switch key Ctrl+Shift works again and again with Ctrl held (#1791)
- New setting to turn off dropping extra keys and adding missing spaces (#1777); two settings have clearer names (#1770)
- A file of your own words with a mistake in it is kept as it is, and the app test no longer reports an underlined last word as wrong (#1787)

* Tue Dec 29 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.3-1
- Direct typing in terminals, at the prompt and in the chat boxes of Claude Code and Codex: a word erased back to can be changed again (#1754), on GNOME Wayland (#1760) and KDE Plasma 6 Wayland (#1763) too
- The same works in Sublime Text (#1746) and VS Code (#1749) on GNOME Wayland
- A tone key changes the tone of a word erased back to when changing the tone of a selected word is off (#1766, thanks to os-hoanghv)
- Telex and VNI: after a wrong tone on a word opened again with Backspace, the right one can still be typed (#1764, #1767)
- Passwords typed in GNOME Terminal on GNOME Wayland stay as typed (#1754)
- On GNOME Wayland, touching another place in the text no longer lets the next keys change the wrong word (#1759)
- The input method popup no longer stays on screen after a click right after switching (#1757), and Backspace after a corrected typo in Minecraft Java no longer erases a letter too many (#1741)

* Mon Dec 28 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.2-1
- Direct typing: a word erased back to can be changed again in apps on X11 that do not report their text, such as Teams, VS Code and Sublime Text (#1729)
- Direct typing works in Ghostty when it connects to fcitx5 itself (#1719), and paths typed in the address bar of Nautilus stay as typed (#1732)
- Direct typing puts marks right in Minecraft Java on X11 (#1736)
- In terminals, Backspace right after a corrected typo brings back the letters as typed, except in kitty and Konsole on GNOME Wayland (#1717)
- A macro whose keys spell no Vietnamese word, such as tysm, expands at once when English words are not restored (#1723), and names and English words inside a macro stay as written (#1725)

* Sun Dec 27 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.1-1
- Macros of several lines keep every line in Lexical, the editor of Messenger, and in Firefox's plain editable boxes, and the text typed next goes behind them in Tiptap and Quill (#1706)
- A macro key such as #dc expands first in a field and after a word is erased (#1705), and in Google Docs in Chrome on Wayland (#1708)
- Telex: a third e takes the hat off again in an English word, so keeep gives keep (#1709)
- On NixOS the install script points to the NixOS section of the README (#1704)

* Sun Dec 27 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.23.0-1
- Macros of several lines can be written on the Quick typing page (#1675, #1677), keep their line breaks in files (#1673, #1681) and stay out of terminals (#1673); a macro key can begin with # or ; (#1698)
- The syllable comes before the English word with the same keys, such as í for is, except after English words and names, with a setting for the old order (#1686, #1689, #1694, #1695, #1696); the English word list is Ngó Sen's own (#1668)
- Long macros and conversions no longer crash Chrome on Wayland (#1671) nor lose text (#1683, #1685, #1688), and the convert key works after Ctrl+A in GTK 4 apps (#1697)
- didn't, isn't, there's and off stay as typed (#1672); á and há are kept after a borrowed word (#1679)
- Windows backups keep sentence and line capitals apart (#1669), the English setting and the hỏi and ngã fix (#1691, #1693)

* Fri Dec 25 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.22.0-1
- Each macro can expand while typing English, Vietnamese or both (#1640, #1642, #1645, #1649), stays out of password fields (#1647), and expands with Vietnamese off when its keys look like Telex marks (#1639) or a bracket follows (#1648). Macro files saved by EVKey can be added (#1662). A word gone back to with Backspace takes more keys as if typed in one go (#1632), also across several spaces or the next word (#1644), and w turns ông and ôc into ưng and ưc (#1637). Sentence and line capitals are separate settings, and email fields get no capital (#1658). Holding the desktop shortcut switches languages once (#1651).

* Thu Dec 24 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.21.0-1
- Mixed-up hỏi and ngã are fixed at the space and Backspace gives the typed word back (#1602). Common English words and names stay as typed (#1573, #1581, #1587, #1622), and Teencode leaves English and plain words alone (#1600, #1614, #1617–#1620). The spelling list was rebuilt (#1592, #1611, #1616). The settings window has a Per app page with an input method and charset for each app (#1586, #1589, #1597), a Learned words page (#1599), shorter notes and a better search (#1583, #1590, #1593–#1595, #1598, #1603–#1606, #1610, #1613). Gõ Sen types words with several marks right in games run through Wine or Proton (#1584), in the address bar of Helium, Naver Whale and Yandex Browser on X11 (#1580), and on voz.vn (#1585). Vietnamese works in kitty on X11 after logging in again (#1608). Backspace after a fixed word works in LibreOffice Writer on GNOME (#1612).

* Wed Dec 23 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.20.2-1
- Fix words turning back into keys on Space after a tone change at the end of a word in apps with Teencode on (#1568). Abbreviations with symbols now expand after Space in Sublime Text and right after another expansion in Excel Online on Chrome (#1397). Gõ Sen gets tone marks wrong less often in Windows apps run through Wine or Proton on Wayland (ngosen/ibus-ngosen#276). Packages now include the licenses and sources of the Vietnamese and English word lists (#1571).

* Tue Dec 22 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.20.1-1
- Fix scrambled words when typing quickly in Gõ Sen mode in WordCraft on Wayland, with the GNOME extension enabled or disabled (#1558, #1565). The Learning page now lists learned rare words already in the standard dictionary, such as `phuongnam`, so they can be forgotten individually. Restoring Linux or Windows backups with corrupted learned-word data now fails immediately without changing anything. Restoring older backups reports when the removed emoji and word suggestion settings are left out (#1562). Restoring backups from Ngó Sen for Windows 1.4 or later keeps typo fixing and chat abbreviation expansion disabled if the user has never enabled them (#1563). The Typing page reports when Ngó Sen is missing from the active fcitx5 input method group and explains how to add it (#1562). Add the `fcitx5-ngosen-bin` AUR package for prebuilt releases and speed up builds of `fcitx5-ngosen` by using Ninja and skipping repeated test runs (#1564).

* Tue Dec 22 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.20.0-1
- Simplified the KDE and GNOME settings windows, moved the macro table to the top of the Quick typing page and fixed the tray and backtick menu layouts (#1534–#1542, ngosen/ibus-ngosen#276). Removed word and emoji suggestions, Yahoo emoticon codes, full-sentence accent recovery, the tone key option for ending words and several settings (#1520, #1530–#1533, #1536, #1546). Typo correction, automatic capitalization, chat abbreviation expansion and the Teencode, Vim mode and LaTeX menu entries are now off by default for new installations. Existing preferences are preserved except for removed options (#1523, #1528, #1535, #1556). Macros expand in English mode by default, with exceptions for terminals, code editors such as VS Code and apps set to Off (#1546). Added Ngó Sen for Windows backup import and backup support for disabled chat abbreviations (#1524, #1529). Updated the What's New page (#1560). Fixed fresh installations with multiple input method groups and macro settings on KDE and GNOME (#1553, #1554, #1557). Fixed Gõ Sen input in Chrome, VS Code and Firefox on GNOME, word recovery, short typing, bracket input, contextual tone prediction, typo correction and learned and custom dictionary handling (#1517–#1519, #1521, #1522, #1525, #1526, #1548–#1550, #1552).

* Sun Dec 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.19.0-1
- The Quick typing (Gõ nhanh) page groups keystroke-saving settings and keeps existing preferences (#1496). Its three Gõ ngắn options are off by default for Telex and VNI. They shorten final and initial consonants and allow skipping Space when the tone key ends the word. Some English words and numbered VNI input can change (#1500, #1501, #1504, #1505, #1512, #1513). Switching apps or between the browser address bar and web content restores direct input on GNOME with IBus. Affected editors can re-enter preedit. Untested in a real GNOME session (#1499). Fixed capitalization in settings, LaTeX expansion in readable fields and the mode menu key. Qt settings through IBus may still capitalize (#1482). Improved contextual tone prediction, typo correction, word splitting, accent placement, custom dictionary handling, technical term preservation and forgetting learned exceptions. Rare word pairs can still be joined or truncated (#1485, #1488, #1490, #1492, #1509, #1493, #1494, #1495, #1502). Fixed GTK search, lost initial keys in readable fields and macro expansion in Off mode, including Firefox (#1503, #1507, #1506, #1510). Diacritic guessing changes are untested in real Linux apps.

* Fri Dec 18 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.18.1-1
- LaTeX symbols remain disabled by default and can be enabled per app by pressing the backtick key followed by `l`. In VS Code and Obsidian, LaTeX commands typed immediately after Space or Enter in the same field now expand when Space is pressed. In apps where Ngó Sen cannot read the field text, commands at the start of a field, immediately after a click or in `$...$` form remain as typed (#1479). LaTeX expansion now also works in LibreOffice Writer (#1480). Tested on Ubuntu 24.04 GNOME (X11). KDE and Wayland have yet to be tested. Removed the faint empty frame at the top of each GTK settings page (#1477).

* Thu Dec 17 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.18.0-1
- The tray icon shows a small orange dot when typing Vietnamese with an older encoding such as TCVN3 or VNI. English mode and decomposed Unicode use the usual icon, and a custom icon takes precedence (#1462). LaTeX symbols can be enabled per app from the backtick menu and are off by default. Type \alpha and press Space to get α. Conversion is case-sensitive and works in fields Ngó Sen can read, leaving input in terminals and password fields as typed. This was tested in the typing core and with automated tests (#1449, #1451, #1445). Chat expansion adds onl, đh, ktx and stk when enabled, and always leaves uppercase ĐH alone (#1452). The settings and application menu use the updated tray logo (#1458). The backtick menu puts Sen, Preedit and Off before per-app extras and keeps the saved order within each group (#1456). The Modes page brings together the two mode shortcuts, both groups and the per-app tab. Extras show where they are enabled and link to the relevant setting when it keeps them out of the menu. Use Alt+Up or Alt+Down to move a focused item within its group. GTK also offers Move up and Move down from the row menu. The page was checked with automated tests and screenshots, and keyboard reordering with automated tests (#1459, #1461). Capitalization at sentence and line starts is on for new installs, keeps existing preferences and leaves terminal commands as typed. The terminal fix was tested in the core with simulated GNOME Terminal, Konsole and kitty (#1453). In apps that do not report field text, symbol macros such as g.h or >= can expand on Space when typed immediately after Space or Enter in the same field. They stay as typed at the start of a field, after Backspace or Tab, or after a click or focus change. An unreported cursor move or editor completion can still cause characters to be deleted (#1465). The Qt key assignment button grows to fit its prompt (#1463). Typo correction keeps 53 more common names and terms, as well as kk, and keeps listed chat terms even with tone prediction on (#1457, #1446). On GNOME with IBus, Backspace immediately after Space reopens preedit in LibreOffice Writer and Firefox. Both fixes were tested in an Ubuntu 26.04 virtual machine with GNOME 50 (#1450, #1447). Typo correction keeps the word that starts with a key restored by Backspace, leaves words missing only a tone mark as typed when tone prediction is off, and keeps names such as cô An when the capital starts a separate word (#1441, #1437, #1431). LibreOffice Calc keeps Vietnamese marks when AutoInput offers a completion. This was tested in Calc on KDE Plasma and GNOME with Wayland (#1439). In Firefox ESR on X11, the field reporting its text late after a deletion no longer stops Vietnamese marks until fcitx5 restarts (#1467).

* Wed Dec 16 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.17.1-1
- The settings window now has one typo correction switch that uses the strongest setting, one capitalization switch for sentence and line starts, and fewer options on the Emoji and Word guessing pages. Semicolon picks the first emoji, Tab the second, and digits the rest except in VNI. A word put back twice is kept as typed, and phrase suggestions have an on/off switch (#1421, #1426, #1427, #1428). With tone prediction off, Cứu chữ can still offer marks and the Know sayings and old verse switch remains available if typo correction or learning is on. In terminals, Cứu chữ offers marks only if Guess in terminals too is on (#1420). Word suggestions use unmarked text as context without changing it. Word and phrase suggestions also work with tone prediction and typo correction both off if learning is on (#1425, #1413). Two regressions from 1.17.0 are fixed: words losing letters, as when bowvow gave bờ instead of bơ vơ, and keys next to a tone key being corrected where tone prediction does not correct typos. The first was tested in the typing core, the second in the core and a simulated app (#1423, #1430). Space is faster after unfamiliar words. With typo correction off, tone prediction skips trying swapped keys. With typo correction on, Ngó Sen skips redundant checks and can start checking during a pause before Space. The pause improvement was measured with a simulated app (#1424, #1392, #1398). Macro keys can mix symbols with unmarked letters and digits, as in g.h for GitHub, at the start of a word in fields that report their text (#1411, #1412). Enter on the Qt Macros page validates the key just as Add does (#1415). Enter accepts selected app autocomplete, as in Helium's address bar, when Ngó Sen can read it (#1407). Symbol macros work again after Backspace if the app reports text after each key, and leave an app's closing bracket or quote intact when you type that character over it (#1405, #1409). Telex keeps repeated letters in listed English words such as cassis and ruffianisms (#1401). In Firefox and LibreOffice Writer on GNOME (IBus), Backspace after a space reopens preedit only if the reported text matches what you typed (#1417). In Sen mode, Ngó Sen switches to Backspace after a field reports the same stale text twice. This was tested with a simulated app and has yet to be tried in herdr-app on Hyprland (#1419). In rusty-teams and Zed on X11, Sen mode sends the deletion and replacement together to reduce flicker when adding marks (#1418).

* Mon Dec 14 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.17.0-1
- Typo correction now fixes a space pressed one key early or late when typing Telex: truowc sddi gives trước đi, lamfv ieecj gives làm việc, and Backspace right after puts both words back (#1363, #1365, #1368, #1378). A macro key can be keyboard symbols, such as >= for ≥; it is replaced when typed at the start of a word and followed by Space, in fields that report their text (#1384, #1385). The dictionary adds 135 common chat words (#1376), xịnh (#1377) and duẩn (#1380). The Learn from what you type switch works on its own, with tone prediction and typo correction both off (#1375). Typo fixes: a mark key typed early in a known word, as cso for có (#1387); a key next to the mark key, as huowang for hướng (#1381); syllables the dictionary lacks, such as choét, are offered in the suggestion bar (#1362, #1364); marks typed by the keys are kept when fixing a slip (#1361); on a phone, a key that lands fully on its neighbour offers the word in the suggestion bar, as dudownc for được (#1388). In Hylki on GNOME (IBus), ddaafu gives đầu (#1386). In Firefox, typing two keys at once in Sen mode no longer garbles the word (#1366). The command line tools and the settings window run on the system Python, so another Python first in PATH no longer breaks them (#1382).

* Sun Dec 13 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.16.0-1
- The Macros page can import macro files from Unikey, EVKey, and ibus-bamboo and save files all three can open. Imports keep your existing expansions unless you choose “Use the File's Text”. Undo restores the previous list (#1321). The Macros page now lists built-in chat shortcuts alongside your own macros and lets you enable or disable each shortcut. There are 13 new chat shortcuts (#1315, #1316). Backspace immediately after a space still restores what you typed. The shortcut remains enabled for next time (#1313). Typing a shortcut in lowercase preserves the capitalization of its saved expansion (#1340). An experimental Telex option can correct words with two or three keystrokes that hit neighboring keys. It is off by default and can be enabled on the Word guessing page (#1328, #1335, #1344). Word suggestions work again when tone prediction is off and typo correction is on (#1331). With the chat shortcut đky disabled, typing ddky in Telex now produces đky (#1334). Periods and commas can trigger typo correction and word splitting. Enter can do the same in Preedit mode and in supported fields in Gõ Sen mode (#1322, #1327). In Gõ Sen mode, expanding a shortcut before Enter in LibreOffice Calc no longer moves down two cells. SDL games on X11 now receive Enter when a shortcut would otherwise need to erase the typed text to expand (#1324). On GNOME Wayland, switching away from the Froala editor in Chrome no longer leaves all text underlined in the next app (#1318).

* Fri Dec 11 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.15.3-1
- The installer and the system check page now apply fcitx settings to the active GNOME session. If Qt and X11 apps still use IBus after an upgrade, reset the settings on the system check page and log out and back in (#1291, #1294). The Qt and GTK packages for the settings window are now recommended rather than required. If neither is available, opening Settings from the tray shows the configuration file path and the command to install Qt (#1295, #1296). Tone prediction is off by default and is turned off on upgrade. Typo correction is a separate switch, on for new installs and kept on after an upgrade if tone prediction was on (#1278). With tone prediction enabled, most apps can add tones to an unmarked word only when you press Space or the next key. A few words that would benefit from tones now stay as typed (#1300). On GNOME 48 and later, the Ngó Sen GNOME Shell extension keeps unfinished preedit text when you switch windows (#1286, #1302). In Firefox on GNOME Wayland, Backspace immediately after a space reopens the previous word in preedit mode (#1293). Typo correction preserves correctly typed English words and leaves unknown VNI input as typed while you enter tone digits (#1281). Strong correction now handles an extra key next to the intended key (#1283). With learning enabled, Ngó Sen can learn from typos you erase and retype before pressing Space. It no longer learns a mistyped form such as ápps that would then add marks to the English word apps (#1287, #1280). You can search and forget learned words, add persistent custom words and phrases, and import or export learned words. Settings backups omit learned tone prediction words by default and are readable only by the user who created them (#1299).

* Thu Dec 10 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.15.2-1
- Pick an emoji with one key and press Backspace right after it to get the typed word back. The Emoji page lets you change the selection keys, list size and built-in keyword settings (#1252, #1253). With learning on, tone prediction keeps words as typed after you restore them the chosen number of times, two by default, even after restart. Picking a correction from the suggestion list after Backspace also counts (#1256, #1258, #1268). Backspace can now restore words with trailing digits (#1257). Built-in chat abbreviations leave ae@gmail.com and ko/x intact (#1267). Per-app rules carry across IBus and other input paths and survive failed saves (#1259, #1261). Settings keep custom abbreviations, keymaps and emoji keywords when fcitx5 is unavailable and reload them when it responds again (#1262, #1266). The typing log records why input falls back to plain keys (#1263).

* Tue Dec 08 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.15.1-1
- On big-endian machines (s390x), Ngó Sen now sees mouse clicks in X11 apps, so clicking outside closes the backtick menu and typing after clicking elsewhere no longer deletes the wrong letters (#1225). The GNOME Shell extension shipped with fcitx5-ngosen 1.15.1 now lets the IBus edition request a Backspace keypress. Typing chungs as Chunúng in LibreOffice’s X11 interface on GNOME Wayland is fixed only by an ibus-ngosen version that has both the engine change and this extension. ibus-ngosen 1.6.5 does not use this feature yet. Typing with fcitx5 is unchanged (#1229). In Sen mode with Telex, typing iss shows í, then is when the second s removes the tone. Backspace leaves i and typing h now gives ih. The erased s used to come back, giving ish. When Ngó Sen keeps the English word is as typed, the field shows iss, Backspace leaves is, and typing h correctly gives ish (#1232).

* Tue Dec 08 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.15.0-1
- Đoán dấu, on by default, adds marks to words typed without them and fixes slipped keys, learning from what you type; Backspace right after the space gives the word back. Word suggestions (g in the ` menu) offer the next word, names and lines of old verse. Chat abbreviations such as ko for không expand by default. Selecting a sentence typed without marks and pressing a mark key adds marks to all of it. The settings window has a Per app page.

* Mon Dec 07 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.8-1
- Sen in LibreOffice running its X11 interface (VCL gen) on GNOME Wayland no longer leaves old letters behind when a mark is added (chungs gave Chunúng): the Ngó Sen extension presses Backspace like a typed key; log in again after the update so GNOME loads the new extension (#1167). On GNOME Wayland with the Ngó Sen extension off, Firefox and Firefox-based browsers type in Preedit instead of Sen by default, since without the extension Firefox reports clicks too late; with the extension on the default is Sen again, and a mode picked for Firefox from the mode menu is always kept (#1178).

* Fri Dec 04 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.7-1
- On Fedora and openSUSE an upgrade no longer stops because /usr/share/fcitx5/default/vi_VN exists in both fcitx5 5.1.25 and fcitx5-ngosen: the RPM package always leaves the file out (#1140). Preedit: tapping the commit key or Alt closes an open suggestion or emoji list (#1126), and Shift, Caps Lock, Num Lock or AltGr pressed mid-word no longer commits it (#1128). Sen counts keys typed with Num Lock or Caps Lock on, so xterm.js terminals no longer double letters (#1132), and the Froala editor in Chrome switches to preedit instead of scrambling fast typing (#1134). On KDE Plasma with an icon theme that has an fcitx icon, such as Papirus, the menu and notifications show the Ngó Sen icon (#1152). Distribution builds need bamboo-core 0.6.1 or later (#1146). The Check my machine page on GNOME 46 to 51 offers to turn on the Ngó Sen extension when it is off (#1143).

* Thu Dec 03 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.6-1
- Sen in Lark (Brave) no longer deletes a mention picked from the suggestion list when typing goes on (#1114). On GNOME Wayland the Ngó Sen extension tells every program that asks about a mouse button press, not only fcitx5, and a click in an X11 app through Xwayland is no longer counted twice (#1107). On Arch Linux an upgrade no longer stops because /usr/share/fcitx5/default/vi_VN exists in both fcitx5 and fcitx5-ngosen: the package leaves the file out when fcitx5 ships its own (#1120).

* Wed Dec 02 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.5-1
- Sen on GNOME: in Firefox and Chromium pages a corrected word no longer keeps raw keys or lands at the old caret after a click, and corrections show sooner in Firefox, Chromium, VS Code, Messenger and Facebook (#1061, #1063, #1065, #1067, #1075, #1081, #1082, #1083, #1084, #1088, #1091, #1093). The Ngó Sen GNOME extension loads on GNOME 51, and the installer turns it on for GNOME 46 to 51 (#1063, #1066). LibreOffice Writer on X11 no longer falls back to raw keys when typing fast (#1098, #1101). WPS Office waits less after copying or deleting a selection (#1094). The top bar shows "vi"/"en" instead of an empty button when the Input Method Panel prefers text (#1103), and Ubuntu's App Center shows the package name without a "?" (#1057).

* Fri Nov 27 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.4-1
- On KDE Plasma Wayland, WPS Office types Vietnamese without QT_IM_MODULE=fcitx set by hand, also when Ngó Sen comes from a package repository or the AUR or WPS is installed later: at each login Ngó Sen makes the WPS launchers and the WPS Flatpak start with fcitx5 (#1032).

* Thu Nov 26 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.3-1
- In Chrome's rich text editors on GNOME, such as voz.vn's reply box, Sen no longer loses a corrected word now and then when the editor comes back to focus only briefly (#1025). In WPS Office 12 over IBus, adding a mark no longer keeps the old letters, and spreadsheet cells keep it (#1027).

* Thu Nov 26 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.2-1
- Fixes for Antigravity, voz.vn, Chrome on GNOME, Sway and Hyprland: Sen no longer loses or doubles corrected letters there and shows them sooner (#987, #990, #995, #996, #997, #998, #999, #1004); the KDE system check and a rerun of the installer switch KDE's virtual keyboard back on (#982, #1001); ngosen-check --settings prints the settings in use (#984); bamboo-core 0.6.1 shows "tiế" at once for "tieesng" and gives "cươ" for "cuow" (#1009).

* Tue Nov 24 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.1-1
- On voz.vn in Brave on KDE Wayland, fast typing and tone changes no longer push letters into a word, lose letters or delete too much (#964, #967, #971, #972, #977); Firefox no longer loses a letter typed just before a link, and Firefox Flatpak on GNOME Wayland keeps tone marks after a correction (#970, #975); decomposed Unicode no longer loses letters in bash and fish terminals (#952); Telex "booots" gives "boots" and stretched words keep the mark only on the first letter (#976, #980); emoji are off until turned on per app, the list hides after 4 seconds, and digits typed as it appears stay digits (#969, #973, #968); a slow Ctrl+Shift tap still switches (#966); the typing log keeps about half a minute of browser typing (#953).

* Sun Nov 22 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.14.0-1
- The tray can show vi / en or a picture of your own instead of the icon (#908, #911); in Preedit, a selected word can be retoned with the tone key, as in Sen (#921); a guide for AI assistants and the ngosen-check command (#931, #933); the Spell Check option is gone and Auto Restore always checks the dictionary (#925); a first install on KDE keeps the keyboard layout (#942); letters, numbers and chat shorthand no longer offer emoji (#945); the KDE tray letters are drawn on the pixel grid (#946); Vim mode switched on in an unnamed window no longer carries over to a later window (#949).

* Sun Nov 22 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.13.2-1
- On GNOME with fcitx5 5.1.22 or later, Sen keeps its edit protection: Firefox no longer stalls on a second tone change, busy machines lose fewer corrected letters, and one failed correction no longer switches the whole app to Backspace deletion (#920, #922); Firefox snap keeps the word when clicking back into it (#919); Orca IDE's terminal no longer repeats words (#927); xterm.js terminals in other apps are learned after the first words and remembered across restarts (#930), and coming back to one from another window no longer garbles the next word (#936); charset conversion no longer takes another app's selection (#916); emoji page fixes for English words that are also Vietnamese (#915).

* Fri Nov 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.13.1-1
- WPS Office types Vietnamese on KDE Plasma Wayland (#897); Backspace in a word with drawn-out letters or teencode keeps its tone mark (#898); importing emoji words skips a word with a NUL character instead of failing (#899).

* Fri Nov 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.13.0-1
- The switch key changes all apps at once and new installs start in Vietnamese (#825); emoji suggestions wait for the end of a sentence, are picked with number keys, show in the field on GNOME without the Input Method Panel extension, know English words and can be exported and imported (#110); held last letters repeat with their mark (#852); teencode can be turned on per app (#701); a ngosen-toggle command for desktop shortcuts (#828); AUR packages (#873); no doubled letter in xterm.js over IBus (#878) and no lost letters when typing fast in Electron xterm.js terminals (#880).

* Wed Nov 18 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.12.2-1
- Retyping a tone after a final consonant produces the right word, and English words such as aface are no longer truncated (#835); on GNOME, typing quickly right after Firefox opens, deleting with Backspace and continuing no longer scrambles text (#831); Brave on Fedora GNOME no longer loses marks or scrambles letters (#842); Sen gets the first word right in xterm.js terminals after fcitx5 starts, including VaultID on GNOME, though two very fast initial keys can still lose the first letter on KDE (#846, #853, #864); clicking outside the mode menu closes it immediately, including in the active field on KDE, and where clicking cannot close it, it still closes after 5 seconds (#836, #840, #850).

* Tue Nov 17 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.12.1-1
- In Firefox, Yahoo Messenger codes such as :) and =)) show emoji suggestions again (#819); on GNOME two quick Backspaces right after Firefox opens both apply (#815); a key not in the mode menu closes it and types, and the menu closes itself after 5 seconds (#814, #817); with fcitx5 5.1.23 the BackSpace deletion is remembered for the session (#816, #818); Backspace right after a Space that completed a word restores the word in Firefox (#813); restoring a hand-edited backup keeps true, false and number values (#805).

* Mon Nov 16 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.12.0-1
- Emoji suggestions while typing: a Vietnamese word such as cười, a Yahoo Messenger code or :) shows emoji next to the cursor and Tab picks one, with a new Emoji page in the settings window; they replace the Emoji picker mode (#788, #791, #792, #793, #795). The settings window opens Check my machine on first open, while a step that stops typing is left, when a re-login did not apply the setup, and after a first install with install.sh (#798, #801, #802, #806). Three capitalization options lose their experimental label (#796).

* Mon Nov 16 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.11.2-1
- Words no dictionary word starts with, such as rose or Sose, show as typed, Backspace after one takes only the last key, and the lock key swaps such a word between its keys and its marks (#764); on GNOME with IBus, Backspace while a slow app reports keeps the word and its marks (#785, #787), a deletion the Lark chat applies only in part is redone (#790), and on GNOME 50.0-50.3 Backspaces GNOME drops no longer let the next Backspace reach Firefox behind Ngó Sen (#789); on fcitx5 the lock key swaps at once and swaps back in Firefox too (#799, #800), and Firefox on Mint keeps the n it adds to the first word typed after it opens (#804).

* Sun Nov 15 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.11.1-1
- Settings pages tell the user to restart fcitx5 when the running Ngó Sen is older than the window (#777); Firefox on Mint types the last word right when new text arrives before the backspaces (#766); right after the Ubuntu snap Firefox opens, Ngó Sen deletes through surrounding text, waits for its last commit to show and keeps a backspace fallback to that window (#778, #780, #781); GNOME apps such as the Antigravity chat lose fewer keys when the machine is busy (#767, #773); a / word after Ctrl+A and BackSpace stays as typed in Chromium (#775); Space keeps stretched words such as ừaaa (#768); distribution packages skip the Ngó Sen repository line on the Check page, and install.sh warns before replacing one (#774, #776); Luckysheet starts a new word after a click on another cell (#782).

* Sat Nov 14 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.11.0-1
- Convert selected text between charsets with a hotkey and on a new Convert page (#748, #750, #751); extra keys after a word keep its marks, and Space drops them or splits off a word (#756, #757); a final g after a marked word types ng (#760); a Vietnamese on/off item heads the tray menu (#749); the word lists take about 3 MB less memory (#754); web sheets, Firefox and Alt+Tab on GNOME lose fewer keys (#732, #739, #741, #743, #745, #747, #755, #759, #761); a tone typed after a final the rules reject lands on the vowel (#753).

* Thu Nov 12 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.10.1-1
- The Qt settings window no longer crashes on close with PyQt6 6.11 (#731); web sheets such as Handsontable, AG Grid and Lark Base keep tone keys after moving between cells on GNOME (#728, #730); GNOME no longer flashes the word on each edit (#720); the Dolphin search field keeps the preedit word on KDE Plasma Wayland (#722).

* Thu Nov 12 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.10.0-1
- Vim mode for each app in the mode menu (#302, #587); words starting with / stay as typed, in Firefox too (#312, #716, #718, #719, #721); Telex words with a forgotten circumflex or horn come out right (#696); names such as plông and Đakrông type (#706, #708); typing pauses at hidden terminal password prompts (#106, #645); the tray icon can be larger (#675, #671); Check my machine shows the version and whether the repo is on (#657); the installer adds the APT repo (#654) and the repo carries wl-ngosen (#702, #703); Lark sheets in Chrome keep the first word after moving to a cell (#704); BackSpace after an extra d keeps the stroke of đ (#712).

* Wed Nov 11 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.9.3-1
- Lark sheets in Brave/Chrome keep typed words when moving between cells fast (#681) and no longer double the first word on GNOME and KDE Plasma Wayland (#686, #697); the installer recognizes niri (#689, #700); packages pull in the Qt SVG plugin and libxcb-xfixes (#695); misspelt Telex keys such as moot stay as typed (#693); the IBus edition retones and expands macros on Enter (#692).

* Wed Nov 11 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.9.2-1
- The word list's license file links archived copies of its offline source pages (#680); the plain tray icon turns black on light panels in deepin and GNOME 51 (#672, #673) and shows in swaybar (#674); Xfce opens the GTK settings window by default (#670).

* Tue Nov 10 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.9.1-1
- The installer lets GNOME and X11 desktops on Debian, Ubuntu and Mint pick the fcitx5 or the IBus edition (#653); Default Typing leaves the mode menu (#659); Sen gets the first word of a Messenger message right on Chromium (#663); words that are not Vietnamese get their typed keys back as soon as a digit follows, and Backspace into them or into keys shown as typed keeps the word as shown (#643, #646, #651, #661); Cứu dấu, Cứu chữ and capitals work in private browser windows outside GNOME (#647); the GNOME overview search box keeps its own mode (#644); the extension no longer starts fcitx5 on the IBus edition (#656); restoring an IBus edition backup keeps the per-app switches (#648); the installer asks before replacing the IBus edition (#649); the settings window shows one logo and the tray keeps its restore switch's name (#652).

* Sun Nov 08 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.9.0-1
- Per-app modes and settings work on GNOME with the extension off, and the installer leaves the extension off where the desktop portal names apps (#621, #629); Sen shows tone marks at once in terminals and stalls less in Firefox on Hyprland and Sway (#607, #620, #623, #630); -- stays as typed in terminals and address bars (#625); Firefox builds are recognised on GNOME (#634).

* Sun Nov 08 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.8.3-1
- Words that are not Vietnamese keep their typed keys when digits follow them (#614); a tone typed after the final consonant no longer turns the word back into its keys (#622).

* Sat Nov 07 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.8.2-1
- Retype no longer deletes text after a click right after the switch key (#605); a macro typed in English no longer lands after its abbreviation in fields that hide their text (#604); publish ibus-ngosen from the APT, pacman and zypper repositories again (#598).

* Sat Nov 07 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.8.1-1
- Fix swallowed or reordered navigation keys and Ctrl shortcuts pressed right after a word; Ctrl+key still types a letter in Wayland apps on GNOME (#591).

* Sat Nov 07 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.8.0-1
- Add a Check my machine page with setup steps, one-click fixes, a typing test and bug reporting (#463, #563). On GNOME without the extension, type better in Firefox and Chrome's address bar and keep one failing app from making every app type raw keys (#541, #543, #586); with the extension, stop losing letters when typing fast or pressing Backspace (#581, #584). Keep tones in Firefox on KDE and letters on Hyprland and Sway (#582, #583). Install on Fedora 45 and set up Sway and Hyprland (#556, #557, #566). Clearer settings window (#519, #521, #522).

* Mon Nov 02 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.6-1
- Stop repeating letters in Google Docs and Slides on Chromium browsers on X11 (#523, #527). Keep tones when typing faster than a surrounding-text-only field on GNOME answers (#501). Retone a selected word in WPS Office on X11 (#505). Always add the Input Method Panel extension on GNOME and report when it is missing (#506, #507). Fix settings window icons, clipped text and saving of the dictionary and macro choices (#514, #517). Drop --ibus and the ibus-ngosen packages from the installer and repositories (#509, #511).

* Sun Nov 01 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.5-1
- Remember English/Vietnamese per app (#469) and delete through the text on KDE, Sway, Hyprland and X11 (#477). Expand a macro before Enter (#476), keep Enter, Shift+Enter and Tab pressed right after a word in Sen mode (#487, #488, #489), wait for GNOME to show one edit before the next (#490) and after BackSpace (#481), and fix a crash with fcitx5 older than 5.1.7 (#493). Show menu icons on themes without them (#484, #486), install on Fedora remixes (#491) and print rpm-ostree commands on image-based Fedora (#494).

* Sat Oct 31 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.4-1
- Send a held Enter in Preedit on GNOME when the key is released (#465), commit the underlined word when a click in an XIM app comes without a reset (#466), and delete through the text in apps GNOME Shell 50.0-50.3 relays when the forward-keys extension is not running (#467).

* Fri Oct 30 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.3-1
- Recognise Firefox (including the snap), Chrome and LibreOffice by name when they connect through the IBus GTK module on X11, and share the X11 click watcher with the IBus edition (#458).

* Fri Oct 30 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.2-1
- Fix Sen forgetting the word being typed in VS Code on GNOME when VS Code reports the cursor moving to the start of the line and back to the end of the unchanged word (#453).
- Fix Sen producing "tiêsng" for "tieesng" in Qt apps on GNOME in the IBus edition, which shares the typing core with the fcitx5 edition. This fix only changes IBus behaviour (#452).

* Fri Oct 30 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.1-1
- On GNOME, Sen uses surrounding text when the app reports the current word correctly, avoiding delayed Backspace keys that corrupt text. If the app ignores deletion, it repairs leftover text with Backspace and uses Backspace for the rest of the session; if no deletion method remains, it passes keystrokes through without conversion. KDE and other Wayland desktops are unchanged (#443, #446).
- Remove pauses after each deletion and commit in apps that delete through surrounding text, including LibreOffice and GTK4 text fields (#438).
- Fix Sen corrupting words when apps report surrounding text later than keystrokes, including LibreOffice and GTK4 text fields (#441).
- System checks warn when GNOME 50.0–50.3 runs without the forward-keys fix, which prevents lost Enter keys after Preedit text and lost Sen Backspace keys, and provide a command to enable it. Error reports include the GNOME Shell version and fix status (#440).
- System checks no longer warn about IBus running alongside fcitx5 when it only serves other programs, such as IBus started by xpra; warn only when IBus competes for the current session's input method (#442).
- Keep each event in saved typing logs on one line, including Enter keys and app-reported text containing line breaks (#445).
- On GNOME with older fcitx5 versions (Ubuntu 26.04, Debian), typing modes selected from the comma menu or mode-switch key apply to all apps until logout and are no longer saved permanently. The next login restores the default from settings, and old saved rules that overrode it are ignored (#444).

* Thu Oct 29 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.7.0-1
- Settings window: a GTK edition that looks like a GNOME app, opened by default on GNOME and Cinnamon (#386, #396), with buttons to switch between Qt and GTK (#393, #407, #422).
- Settings window: a "What's new & tips" page, announced once after updating to a release with new features (#331, #409, #433).
- Ngó Sen for GNOME (IBus): packages for openSUSE Tumbleweed (#389); install.sh --ibus sets it up on Xfce, Cinnamon and MATE (#341).
- Typing core: the underline mode reopens a word on Backspace (#344); Sen works in apps that take no forwarded keys (#353).
- WPS Office on deepin over D-Bus no longer leaves old letters behind (#430); deepin-editor defaults to the underline mode (#421).
- KDE Wayland: per-app modes keep working after an update without logging in again (#428).
- install.sh: explains what changes on GNOME before asking (#400, #410), asks [y/N] (#398), installs the GTK settings libraries on GNOME and Cinnamon (#387), leaves installed Qt packages alone (#418), skips reinstalling when up to date (#426), switches to the IBus edition cleanly (#420, #425) and uninstalls with im-config 1.1 (#424).
- No packages for Ubuntu 22.04 any more; 1.6.4 is the last one (#332).

* Wed Oct 28 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.6.4-1
- Antigravity on GNOME: tone marks and letters are no longer lost when typing fast; behind GNOME's IBus bridge Sen waits up to 100 ms for a deletion (#362, #395).
- Cứu dấu changes the tone of a selected word in Chrome, Chromium and Brave on X11 (#360, #390).
- Preedit: Super + letter shortcuts reach the desktop instead of being typed (#391, #392).
- Settings window: opens with a user dictionary that is not UTF-8 (#376); undo gives back only the change just saved (#383).
- install.sh: installs the GTK and Qt modules on a Vietnamese desktop (#388), goes on past a broken apt source (#399), and installs on deepin 23 and 25 (#397), LMDE, Devuan, Parrot and Artix (#403).
- install.sh: pulls whiptail with im-config, which im-config 1.1 on deepin and Kali needs (#408).
- The .deb accepts python3-pyqt6 without python3-qtpy (#397).

* Tue Oct 27 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.6.3-1
- Antigravity on GNOME: words in the editor no longer stay as typed (vieetj), and the chat box no longer loses or garbles letters when typing fast (#362, #365).
- Cứu dấu also works after backspacing to the end of an earlier word and after a click inside a word (#358, #370).

* Tue Oct 27 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.6.2-1
- Cứu dấu after a click: click right after a typed word and type a tone key to change its tone, Sen typing only (#118, #327).
- install.sh --ibus installs Ngó Sen for GNOME, the IBus edition (#330, #334).
- The APT and pacman repositories also carry ibus-ngosen (#333).
- install.sh --uninstall turns off only what the installer turned on (#328).
- The Cứu dấu hint in the settings window says it changes only the tone mark (#329).

* Mon Oct 26 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.6.1-1
- Cứu chữ and Cứu dấu hints follow the interface language, Vietnamese by default (#322).
- On a Vietnamese desktop, fcitx5's first profile lists Ngó Sen (#300, #316).
- Debug logging no longer records text typed in password fields (#321).

* Mon Oct 26 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.6.0-1
- Cứu chữ: words typed before switching to Vietnamese are retyped with tones (#71, #80, #82, #83).
- Cứu dấu: select a word and type a tone key to change its tone (#272, #290).
- A toggle key of its own for English and Vietnamese; new installs use Ctrl+Shift (#234, #242, #244).
- Lock-word key, tray menu items for input method and capitalization, menu item settings (#219, #240, #274, #275).
- Settings window: Vietnamese by default, separate Appearance and About pages, hints under options (#276, #277, #281).
- install.sh reloads fcitx5 after an update; the Go core is gone and bamboo-core is 0.5.2 (#223, #230, #298).

* Mon Oct 26 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.8-1
- Settings window: changes are saved again; 1.5.7 could not save any setting (#303, #305).
- README states how to finish setup after installing the package from a repository (#301).

* Sat Oct 24 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.7-1
- Settings window on KDE Plasma Wayland: it opens again when PyQt5 is also installed, by preferring Qt 6 (#278).
- Settings changed while the window was open across an fcitx5 restart are saved again (#279).
- The .deb packages depend on PyQt6 itself instead of the whole PyQt6 set, about 22 MB instead of 456 MB on a clean Ubuntu 26.04 (#280).
- Sen mode in Firefox rich text editors: after deleting a space, a tone key reopens the last word, so toan, space, Backspace, s gives toán (#285).
- Preedit mode on gemini.google.com: one Enter sends the message (#286).
- Sen mode on Firefox X11: keys typed quickly after a toned word stay in order (#289).
- Sen mode in xterm.js terminals on Firefox X11: the last word is reopened after Backspace (#292).

* Fri Oct 23 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.6-1
- Sen mode on X11: Google Sheets in Chromium-based browsers no longer jumps or loses letters (#258, #261).
- Sen mode in GLFW apps under XWayland, such as Minecraft Java: after one Backspace, adding a tone no longer deletes the earlier text (#247).
- KDE Plasma Wayland: the installer now sets XMODIFIERS, so X11 apps under XWayland such as xterm type Vietnamese (#251).
- The About page warns when fcitx5 still runs the Ngó Sen from before an update (#212).
- The typing log saved from the tray keeps about three times as much typing by skipping repeated reports (#213).
- Settings window: About text matches the README (#249), the Typing page fits large system fonts (#250), thin scrollbars on GNOME without a Qt theme (#252), and light/dark follows GNOME with Qt 6.8+ (#253).

* Tue Oct 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.5-1
- Recognise Flatpak apps by their usual program name, so Firefox from Flatpak no longer mixes up words while autofilling an address (#200, #204).
- Macros with an uppercase abbreviation such as VN now expand (#194).
- Sen mode: backspacing into the last word no longer rebuilds macro text that ends in a quote or ellipsis, or a word in a legacy charset; found by a test (#199).
- Typing the next letter of an address Firefox is autofilling is no longer taken for a click, so gox gives gõ and daaus gives dấu (#209).

* Tue Oct 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.4-3
- Rework the issue forms and add discussion forms (#190).

* Tue Oct 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.4-2
- Rewrite the bug report form (#188).

* Tue Oct 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.4-1
- Sen mode: wait for pages that redraw the box after each edit, so Chrome on GNOME no longer drops letters in Draft.js boxes such as TikTok comments (#176, #180).
- Macros whose text starts with the abbreviation keep the space after them (#179).

* Tue Oct 20 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.3-2
- Fedora COPR: build from the release tag again (#169).

* Mon Oct 19 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.3-1
- Sen mode: backspacing into the word before a space and typing on fixes that word (#142).
- Sen mode: fixing a word mid-way in gnome-text-editor no longer loses a letter (#149).
- Typing log: record keys under the right app after switching windows (#143).
- Settings: the Defaults button lights up as soon as there is something to reset (#132).
- Signed package repositories for Fedora (COPR), Debian/Ubuntu, Arch and openSUSE (#133-#140).

* Sun Oct 18 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.2-1
- Keep the mode key buttons on the Shortcuts page inside the list when the window is resized (#128).

* Sun Oct 18 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.1-1
- Same as 1.5.0, which was not released, plus the capitalize-after-Enter fix (#117).

* Sun Oct 18 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.5.0-1
- Add a check of the machine's fcitx5 setup to the settings window; the Rust core in every package but Debian 12.

* Sat Oct 17 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.4.3-1
- Turning Custom Dictionary off brings back the built-in one on fcitx5 older than 5.1.13.

* Fri Oct 16 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.4.2-1
- Fix lost letters with Sen mode on Sway and in empty Wayland fields; add arm64 packages and Kali install.

* Wed Oct 14 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.4.1-1
- The installer makes fcitx5 the KDE input method on Plasma Wayland; CI runs the installer.

* Wed Oct 14 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.4.0-1
- One-line installer sets up fcitx5 on GNOME and X11 desktops and can uninstall; hidden experiment options.

* Tue Oct 13 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.3.0-1
- Backspace can remove only the tone mark; new V icon; tray icon fixes on dark panels.

* Sun Oct 11 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.2.2-1
- Shows vi instead of a lotus next to the cursor; typing into Edge's address bar suggestion keeps tone marks.

* Sun Oct 11 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.2.1-1
- The settings window drops the Applications page; modes picked from the mode menu are still remembered per app.

* Sun Oct 11 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.2.0-1
- New settings window that follows the desktop look and saves at once; letters no longer swap when typing fast in GTK3 apps.

* Sat Oct 10 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.1.0-1
- Installs under ngosen names and carries settings over; new tray icon; a typing log for bug reports.

* Fri Oct 09 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:1.0.0-1
- Fixes for Calc, WPS Office and Google Sheets when clicking another cell; fcitx5 only from now on.

* Fri Oct 09 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:0.5.1-1
- Sen mode types on Sway and Hyprland; a fresh install starts in Sen mode.

* Thu Oct 08 2026 Nguyen Phi <nguyenphidt@gmail.com> - 1:0.5.0-1
- Ngó Sen's own version numbers; the typing core is now the Rust port.

* Sun Oct 04 2026 Nguyen Phi <nguyenphidt@gmail.com> - 3.5.10-4
- First build published on the GitHub Releases page.

* Sat Oct 03 2026 Nguyen Phi <nguyenphidt@gmail.com> - 3.5.10-3
- Take the service user out of group input on upgrade and apply the pointer ACLs to plugged-in devices.
- The server ignores key counts out of range, opens pointer devices only, and caps its backspace queue.
- The server no longer drops a client that connects as the previous one hangs up.
- The server and the addon identify each other by uid; CAP_SYS_PTRACE is dropped.
- udev no longer gives group input access to /dev/uinput and input devices.
- The About page links to this repository and no longer opens upstream's bug tracker.

* Sat Oct 03 2026 Nguyen Phi <nguyenphidt@gmail.com> - 3.5.10-2
- Rename the package to fcitx5-ngosen; it replaces fcitx5-lotus builds of this fork.

* Sat Sep 19 2026 Nguyen Hoang Ky <nhktmdzhg@gmail.com> - 3.5.10-1
- Added desktop notifications when switching typing modes via the mode menu.
- Fixed typing and key event handling for GTK4 applications on Wayland.
- Fixed focus loss issues in Chromium on X11 when using uinput modes.
- Fixed tray icon coloring to match KDE Plasma panel themes dynamically.
- Improved icon rendering by prioritizing scalable vector assets over raster images.
- Preserved per-app typing mode rules across configuration reloads and input context switches.
- Fixed input engine crashes when initialized without an external dictionary loaded.
- Fixed input lag caused by unhandled mouse/touchpad input events.
