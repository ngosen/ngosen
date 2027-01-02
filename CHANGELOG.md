# Nhật ký thay đổi

Mọi thay đổi đáng kể của Ngó Sen được ghi ở đây. Cách ghi theo
[Keep a Changelog](https://keepachangelog.com/vi/1.1.0/). Mỗi dòng nói người dùng thấy gì thay đổi.

Số version gồm hai phần: phần trước dấu gạch là số của Ngó Sen (nằm trong `CMakeLists.txt`), phần sau là
lần đóng gói. Từ `0.5.0` Ngó Sen đánh số riêng; các version trước mang số `3.5.10` của bản gốc lúc tách ra.
Gói có thêm "epoch" 1 để trình quản lý gói vẫn coi `0.5.0` mới hơn `3.5.10`. Mỗi release có tag
`ngosen-<version>`.

## [Chưa phát hành]

### Thêm

- Kiểu gõ mới **BiAn** trên Linux: gõ ít hơn Telex khoảng một phần ba số phím, nhưng phải học cách gõ mới. Chọn ở **Gõ chữ → Kiểu gõ**; Telex vẫn là mặc định. (#1724, #1726, #1727, #1728)
- **BiAn**: tự giữ nguyên từ tiếng Anh, tên riêng, từ lạ ngoài danh sách, còn `ddk` ra `đk`; từ tiếng Anh dài hiện đúng ngay khi gõ xong, chưa cần bấm Space. Chạm Ctrl ngay sau đó để đổi sang chữ Việt. (#1735, #1737, #1738, #1739, #1743, #1744, #1745)
- **BiAn**: nhấp Ctrl nay chỉ trả lại từ vừa gõ, không kéo theo các chữ Việt trước nó, và gõ tiếp được từ đó. Chưa đúng từ thì nhấp thêm. (#1769, #1799)
- **BiAn**: lỡ bấm phím dấu hoặc Space quá sớm thì bấm Backspace một lần rồi gõ tiếp: `mif`, Backspace, `hf` ra `mình`. (#1765)
- **BiAn**: khi bật **Học từ chữ bạn gõ** (mặc định), BiAn cũng nhớ chữ tiếng Việt bạn gõ ngoài ô mật khẩu để Telex đoán dấu và gợi ý. (#1752)
- **BiAn**: ở dấu nhắc lệnh của terminal, gõ `ls` nay ra nguyên `ls` (trước đây ra “lấy”); chat với AI trong terminal vẫn ra tiếng Việt. Muốn gõ tiếng Việt ở dấu nhắc thì chạm Ctrl, có tác dụng tới khi bấm Enter. (#1807)
- **BiAn**: từ bạn nhấp Ctrl để trả lại như gõ, chẳng hạn `uesugi`, lần sau máy giữ nguyên. Nhấp Ctrl đổi về chữ Việt thì máy thôi nhớ. (#1814)
- **BiAn**: sau khi chạm Ctrl, một ô nhỏ cạnh con trỏ gõ chữ báo từ nào đang gõ bằng Telex hoặc được giữ nguyên, và tắt khi hết từ. Ô vẫn hiện khi bạn tắt gợi ý. (#1824)
- **BiAn**: gõ được `C++`, `C#`, `R&D`, `km/h`, `e-mail`, `Ctrl+C`: chữ cái đứng một mình cạnh các dấu như `+ # & / -` nay giữ nguyên, trước đây `C++` ra `Con++`. (#1825)
- **BiAn**: chạm Ctrl ngay sau một chữ Việt đúng như `việt` nay giữ nguyên chữ đó và gõ Telex cho từ kế tiếp. Muốn trả chữ về phím đã gõ thì chạm thêm lần nữa. (#1826)
- **BiAn**: chữ viết tắt khi chat và chữ gõ thiếu dấu nay nhường chỗ cho chữ Việt có cùng phím: `ko` ra `kho`, `hoc` ra `học`. Cần đúng `ko` thì chạm Ctrl trước khi bấm Space. (#1834)
- **BiAn**: bảng gợi ý phím nay có đủ các vần ít gặp, như `h` rồi `b` ra `huống`, `t` rồi `m` ra `tuệ`, và `xoong`. (#1836)
- **BiAn**: hai chữ Việt gõ liền nhau ít bị nhận nhầm thành từ tiếng Anh: `draws` nay ra `để chứ`, `costs` ra `có tới`. Cần từ tiếng Anh thì chạm Ctrl trước hoặc ngay sau khi gõ. (#1820)
- Gõ được tiếng Việt trong cửa sổ Steam: vào trang **Kiểm tra máy**, bấm **Chỉnh Steam**, thoát hẳn Steam rồi mở lại từ menu ứng dụng. Chỉ có với Steam cài bằng gói của bản phân phối, chưa có với Flatpak và Snap. (#1782)
- Menu khay có mục **Chỉnh riêng cho app này…**: mở thẳng trang **Theo từng app** ở app đang gõ, khỏi phải tìm trong danh sách. Mục này ẩn khi Ngó Sen chưa biết tên app. (#1802)

### Thay đổi

- Phần ghi công các nguồn dữ liệu của danh sách từ và bảng Đoán dấu nay gom về một tệp, `DATA-CREDITS.md`. (#1716)
- Cuối trang **Theo từng app** có lại ba công tắc **Hiển thị Teencode**, **Hiển thị Vim mode** và **Hiển thị Ký hiệu LaTeX**: bật thì menu `` ` `` ở mọi app có thêm mục đó để chọn. Vẫn tắt sẵn. (#1831)

### Sửa

- **Gõ Sen** trong Firefox trên GNOME, khi cài gói bằng tay mà chưa thiết lập sau khi cài: bỏ dấu không còn nháy chữ, và gõ nhanh giữa câu không còn sai chữ. (#1822)
- **Gõ Sen** trong Konsole và kitty trên GNOME: bỏ dấu không còn nháy chữ. Ngó Sen vừa sửa một chữ mà bạn không muốn, bấm Backspace là trả lại chữ đã gõ. (#1823)
- **Gõ Sen** trong Chrome trên GNOME: mở trang từ thanh địa chỉ, như Claude, rồi gõ ngay vào ô có sẵn con trỏ không còn nháy ở mọi dấu. (#1827)
- **Gõ Sen** trong Chrome trên GNOME: ô tự vẽ lại sau mỗi phím không còn làm mất dấu của chữ đang gõ, như `tieengs` ra `tiêngs`. (#1828)
- Bản IBus, khi bật **Đoán dấu** hoặc **Sửa lỗi gõ**: Ngó Sen vừa đổi một chữ, bấm Backspace ngay sau đó là lấy lại chữ đã gõ. (#1830)
- Bản IBus, khi bật **Đoán dấu** hoặc **Sửa lỗi gõ**: bấm phím dấu trễ sau dấu cách nay được đưa về đúng chữ, như `nguoif wddi` ra `người đi`. (#1830)
- **Gõ Sen** trong app báo chữ chậm như Firefox, khi bật **Đoán dấu** hoặc **Sửa lỗi gõ**: gõ nhanh vẫn được sửa chữ, và Backspace vẫn lấy lại được chữ đã gõ. (#1833)
- Bản IBus, trong LibreOffice Writer, khi bật **Đoán dấu** hoặc **Sửa lỗi gõ**: bấm phím dấu trễ sau dấu cách nay được sửa cả ở chế độ gạch chân, và Backspace không còn để thừa dấu cách. (#1833)

## [1.23.6-1] — 01/01/2027
Khi bỏ dấu trên Facebook bằng Chrome trên GNOME, chữ không còn nháy liên tục. Bạn có thể tắt tiếng Việt riêng cho từng chương trình trong terminal.
Tải ở [ngosen-1.23.6-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.6-1).

### Thêm

- Menu `` ` `` trong terminal có thêm mục **Tắt tiếng Việt trong nvim** (`p`), theo tên chương trình đang gõ. Chương trình khác và dấu nhắc lệnh trong cùng cửa sổ vẫn gõ tiếng Việt. (#1811, #1812, #1816)

### Sửa

- **Gõ Sen** trong ô viết trên trang web như Facebook, mở bằng Chrome trên GNOME: bỏ dấu không còn nháy chữ liên tục, chỉ còn có thể nháy ở lần đầu trong ô. (#1798)
- Terminal, khi bật **Cả trong terminal, kèm sửa phím gõ nhầm**: tên tệp có chữ tắt ở cuối như `foo.ko` nay giữ nguyên, trước đây ra `foo.không`. (#1806)
- Terminal, khi bật **Cả trong terminal, kèm sửa phím gõ nhầm**: kiểu gõ VNI nay cũng sửa được hai chữ cái gõ đảo chỗ ở chữ có dấu, như `kha1ch hnag2` ra `khách hàng`. (#1808)

## [1.23.5-1] — 31/12/2026
Giữ đúng chữ khi gõ địa chỉ như `barre.com`; xoá lùi về chữ trước trong terminal trên GNOME lại sửa tiếp được sau khi gõ ở app khác.
Tải ở [ngosen-1.23.5-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.5-1).

### Sửa

- Kiểu gõ Telex: gõ `barre.com` trong thanh địa chỉ hoặc tên tệp như `barre.txt` trong terminal nay giữ nguyên; version 1.23.4 làm mất một chữ `r`. (#1794)
- **Gõ Sen** trong terminal trên GNOME: vừa gõ ở app khác như Chrome rồi sang terminal, xoá lùi về chữ trước nay sửa tiếp được chữ đó, `banf b` xoá hai lần rồi gõ `s` ra `bán`, trước đây ra `bàns`. (#1796)

## [1.23.4-1] — 31/12/2026
Bỏ dấu trong thanh địa chỉ Chrome, Brave trên GNOME phần lớn hiện ngay; giữ dấu khi gõ số sau chữ vừa xoá lùi về; sửa lỗi thừa chữ trong kitty và Konsole.
Tải ở [ngosen-1.23.4-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.4-1).

### Thêm

- Tắt được việc tự bỏ phím thừa và thêm space khi bấm Space, với mọi từ, như `víd` ra `ví`, ở **Nâng cao → Sửa chữ → Tự bỏ phím thừa và thêm space**. Mặc định vẫn bật. (#1777)

### Sửa

- Kiểu gõ Telex: gõ đúp phím dấu để bỏ dấu trong từ tiếng Anh nay ra đúng từ thường dùng. Gõ `casse` ra `case`, `bussy` ra `busy`, trước đây vẫn ra `casse`, `bussy`. (#1775)
- **Gõ Sen** trong Sublime Text cài bằng Snap hoặc Flatpak trên GNOME: xoá lùi về chữ trước nay sửa tiếp được chữ đó, `banf b` xoá hai lần rồi gõ `s` ra `bán`. (#1779)
- **Gõ Sen** trong kitty và Konsole trên GNOME: quay lại từ `được`, gõ nhầm `f` rồi bấm Backspace nay ra lại `được`, trước đây ra `duơcfđược`. (#1783)
- Trong terminal và các app không báo chữ cho bộ gõ: quay lại từ bằng Backspace rồi gõ số nay giữ nguyên dấu, cả VNI và Telex. Từ `việt` gõ tiếp `2026` ra `việt2026`, trước đây ra `viêt2026`. (#1784, #1788)
- Terminal: vừa chuyển sang cửa sổ terminal là xoá lùi về chữ trước rồi sửa dấu được ngay, kể cả khi vừa dùng Vim ở terminal khác. (#1786)
- **Sửa lỗi trượt phím**: quay lại từ `được`, gõ nhầm `f`, bấm Space rồi Backspace, gõ `j` nay luôn ra lại `được`. Trước đây trong app như Sublime Text có lúc ra `duocfj`. (#1785)
- **Gõ Sen** trong thanh địa chỉ Chrome, Brave trên GNOME: bỏ dấu nay phần lớn hiện ngay, trước đây lần nào chữ cũng bị thiếu một thoáng. (#1792)
- **Chữ của tôi**: tệp chữ bị sửa tay sai cách nay được giữ nguyên và báo rõ sai ở đâu; trước đây lần thêm chữ kế tiếp xoá mất các chữ cũ. (#1787)
- **Test một app** không còn báo sai khi chữ cuối còn gạch chân, và khi app gõ đúng thì báo lỗi không còn kèm chữ ở ô khác. (#1787)

### Thay đổi

- Phím chuyển `Ctrl+Shift`: giữ Ctrl rồi bấm Shift nhiều lần để chuyển Anh/Việt qua lại, không cần nhả Ctrl. (#1791)
- Hai mục dễ nhầm trong cài đặt có tên mới: **Sửa lỗi trượt phím** (trước là Sửa chữ gõ sai) và **Giữ nguyên từ không phải tiếng Việt** (trước là Tự khôi phục từ gõ sai). Cài đặt của bạn giữ nguyên. (#1770)

## [1.23.3-1] — 29/12/2026
Sửa tiếp được chữ trước sau khi xoá lùi trong terminal, và trong VS Code, Sublime Text trên GNOME Wayland; sửa lại được dấu khi lỡ bỏ nhầm.
Tải ở [ngosen-1.23.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.3-1).

### Sửa

- **Sửa chữ gõ sai** trong Minecraft Java: bấm Backspace ngay sau khi chữ được sửa không còn xoá lố một chữ. Chỉ gặp khi bật đoán dấu trong terminal. (#1741)
- **Gõ Sen** trong Sublime Text trên GNOME Wayland: lỡ gõ thêm rồi xoá lùi về chữ trước thì nay sửa tiếp được, như trên X11. (#1746)
- **Gõ Sen** trong VS Code trên GNOME Wayland: lỡ gõ thêm rồi xoá lùi về chữ trước thì nay sửa tiếp được, như trong Sublime Text. (#1749)
- **Gõ Sen** trong terminal, ở dấu nhắc lệnh và khung chat của Claude Code, Codex: lỡ gõ thêm rồi xoá lùi về chữ trước thì nay sửa tiếp được: `banf b`, xoá hai lần, gõ `s` ra `bán`. Có trên X11 và GNOME Wayland khi bật extension; Vim vẫn như cũ. (#1754)
- Gõ mật khẩu trong **GNOME Terminal** trên GNOME Wayland, như khi chạy `sudo`, nay luôn giữ nguyên phím đã gõ như ở terminal khác; trước đây `vieetj` thành `việt`. (#1754)
- **Gõ Sen**: khung `Ngó Sen (Telex)` không còn nằm lại trên màn hình khi bạn bấm chuột vào ô chữ ngay sau khi chuyển từ bộ gõ khác sang. (#1757)
- **Gõ Sen** trên GNOME Wayland: xoá lùi về chữ trước rồi sửa tiếp trong kitty, Ptyxis, Konsole nay chạy cả khi tắt extension, trừ trên GNOME 50.0–50.3 và Ubuntu 24.04. (#1760)
- **Gõ Sen** trên GNOME Wayland có màn hình cảm ứng: chạm sang chỗ khác rồi gõ tiếp nay không còn sửa nhầm chữ ở chỗ mới. Cần đăng nhập lại sau khi cập nhật. (#1759)
- Telex và VNI, bấm Backspace ngay sau dấu cách để sửa dấu: lỡ bỏ nhầm dấu thì nay bỏ lại được. Trước đây `được` sửa thành dấu huyền rồi sửa lại dấu nặng ra `duơcfj`. (#1764, #1767)
- **Gõ Sen** trên KDE Plasma 6 (Wayland): lỡ gõ thêm rồi xoá lùi về chữ trước thì nay sửa tiếp được trong terminal như Konsole, kitty. Cần đăng nhập lại sau khi cập nhật; máy có màn hình cảm ứng hoặc bút vẽ thì chưa có. (#1763)
- Xoá lùi về chữ trước rồi gõ phím dấu nay đổi được dấu cả khi tắt **Cứu dấu**: `banf b`, xoá hai lần, gõ `s` ra `bán`. Cảm ơn @os-hoanghv. (#1766)

## [1.23.2-1] — 28/12/2026
Sửa lỗi Gõ Sen trên X11 và trong Ghostty, lỗi gõ đường dẫn trong Nautilus, lỗi gõ dấu trong Minecraft Java, lỗi Backspace trong terminal và hai lỗi gõ tắt.
Tải ở [ngosen-1.23.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.2-1).

### Sửa

- **Sửa chữ gõ sai** trong terminal như kitty, Konsole: bấm Backspace ngay sau khi bị sửa nay trả lại chữ đã gõ, như trong trình duyệt. Gõ `odc` ra `doc`, Backspace ra lại `odc`. kitty và Konsole trên GNOME Wayland thì chưa có. (#1717)
- Gõ Sen gõ đúng trong Ghostty khi Ghostty nối thẳng với fcitx5 (`GTK_IM_MODULE=fcitx`); trước đây chữ có dấu ra lẫn phím thô, như `tie61ngếng`. (#1719)
- Khi tắt **Tự khôi phục từ gõ sai**, từ gõ tắt có phím dấu như `tysm` nay bung ngay; trước đây ra `tým` và phải gõ `tyssm` mới bung. Chữ tiếng Việt vẫn gõ như cũ, `as` vẫn ra `á`. (#1723)
- Tên riêng và chữ tiếng Anh trong nội dung gõ tắt nay giữ nguyên khi bung. Trước đây khi bật **Sửa chữ gõ sai**, chữ như `tbong` có thể bị đổi thành `trong`. (#1725)
- **Gõ Sen** trên X11: lỡ gõ thêm rồi xoá lùi về chữ trước thì nay sửa tiếp được cả trong Teams, VS Code, Sublime Text: `banf b`, xoá hai lần, gõ `s` ra `bán`. (#1729)
- Gõ đường dẫn trong thanh địa chỉ của Nautilus nay giữ nguyên như đã gõ; trước đây `/us` ra `/uú`. (#1732)
- **Gõ Sen** trong Minecraft Java trên X11 nay gõ đúng dấu; trước đây `trowif` ra `trơời`. (#1736)

## [1.23.1-1] — 28/12/2026
Sửa lỗi gõ tắt trên trang web, nhất là mẫu nhiều dòng và từ gõ tắt bắt đầu bằng `#`.
Tải ở [ngosen-1.23.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.1-1).

### Sửa

- Từ gõ tắt có ký hiệu như `#dc` nay bung được khi gõ ngay đầu một ô vừa bấm vào, và ở đầu dòng trong khung soạn của vài trang web; trước đây có lúc phải bấm Enter hoặc phím cách trước. (#1705)
- Chạy lệnh cài hoặc gỡ trên NixOS, lệnh nay chỉ tới mục NixOS trong README, nơi có cách tải bản build sẵn. Trước đây lệnh cài báo chưa có gói và chỉ sang cách tự build. (#1704)
- Gõ tắt nhiều dòng trong ô chat Messenger và các trang dùng cùng khung soạn (Lexical) nay ra đủ các dòng khi phía trước đã có chữ; trước đây chỉ còn dòng đầu. Chrome trên X11 chưa sửa được vì không cho bộ gõ biết chữ trong ô. (#1706, #1711, #1712)
- Gõ tiếp ngay sau một mẫu gõ tắt nhiều dòng trong Tiptap và Quill trên Chrome nay ra đúng chỗ; trước đây chữ gõ tiếp chèn vào giữa mẫu. Chrome trên X11 vẫn còn lỗi này. (#1706)
- Gõ tắt nhiều dòng trong ô soạn thảo của trang web trên Firefox nay xuống dòng đúng; trước đây các dòng có thể dính thành một. (#1706)
- Từ gõ tắt bắt đầu bằng ký hiệu như `#dc` nay bung được trong Google Docs trên Chrome chạy Wayland; trước đây chỉ bung được trên X11. (#1708)
- Telex: gõ thêm một `e` để bỏ dấu mũ trong từ tiếng Anh nay ra đúng từ: `keeep` ra `keep`, trước đây ra `kêep`. (#1709)

## [1.23.0-1] — 27/12/2026
Lưu được mẫu tin nhắn nhiều dòng trong gõ tắt, và từ gõ tắt bắt đầu được bằng `#` hoặc `;`. Gõ riêng `is`, `if` (Telex) nay ra `í`, `ì`, kể cả khi cập nhật từ bản trước.
Tải ở [ngosen-1.23.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.23.0-1).

### Thêm

- Lưu được mẫu tin nhắn nhiều dòng trong gõ tắt. Ở trang **Gõ nhanh**, bấm **Soạn mẫu nhiều dòng…** hoặc dán cả đoạn vào ô **Thay bằng** để mở trang soạn. Mỗi mẫu tối đa 2.000 ký tự. (#1675, #1677)
- Từ gõ tắt nay bắt đầu được bằng `#` hoặc `;`, như `#dc`, `;tk`, kể cả khi nhập từ tệp và khôi phục bản sao lưu. Dòng `#hn:Hà Nội` trong tệp nay là từ gõ tắt `#hn`. (#1698)
- Trên NixOS, máy có thể tải bản Ngó Sen build sẵn từ `ngosen.cachix.org` thay vì tự build. Cách bật nằm trong README, mục NixOS. (#1700)

### Thay đổi

- Danh sách từ tiếng Anh nay do Ngó Sen tự lập, nên gõ tiếng Anh ở chế độ tiếng Việt ít bị đặt nhầm dấu hơn: `Arizona` nay giữ nguyên, trước đây ra `Aiona`. (#1668)
- Gõ `now`, `see`, `tree`, `seen` (Telex) nay lại ra `nơ`, `sê`, `trê`, `sên`. Sau một từ tiếng Anh như `right now` thì vẫn giữ tiếng Anh; ở chỗ khác gõ đúp để ra tiếng Anh: `noww`. (#1686)
- Gõ `is`, `if` riêng lẻ nay ra `í`, `ì`; sau từ tiếng Anh hay tên riêng như `he is`, `Windows is` vẫn giữ nguyên. Muốn ra tiếng Anh trước như cũ, bật **Ưu tiên từ tiếng Anh trùng phím** trong **Nâng cao**. (#1686, #1689, #1694, #1695, #1696)
- Từ gõ tắt có nội dung nhiều dòng nay giữ nguyên chữ đã gõ trong terminal, để terminal không chạy từng dòng như lệnh. Từ gõ tắt một dòng vẫn bung như cũ. (#1673)
- Khi đang soạn gõ tắt trong cửa sổ cài đặt, mẫu nhiều dòng khác không bung chen vào giữa nữa. Từ gõ tắt một dòng vẫn bung. (#1678)

### Sửa

- Bản IBus trên GNOME: bấm Ctrl+A trong app như Text Editor rồi bấm phím chuyển mã thì nay được hỏi lại, bấm lần nữa là chuyển cả bài. Trước đây có lúc bấm mãi vẫn báo chưa bôi đen. (#1697)
- Gõ `didn't`, `isn't`, `hasn't`, `there's`, `this'll`, `must've` nay giữ nguyên, trước đây ra `đin't`, `ín't`, `thể's`. (#1672)
- Gõ `off` nay ra `off`, trước đây mất một chữ `f`. (#1672)
- Gõ `bếp gas á`, `đồng crypto há` nay ra đúng chữ có dấu, trước đây ra `as`, `has`. (#1679)
- Ở trang **Gõ nhanh**, lưu ra tệp và nhập từ tệp nay giữ đủ các dòng của từ gõ tắt nhiều dòng, kể cả tệp của EVKey. (#1673)
- Nhập được tệp gõ tắt đuôi `.tsv` do Ngó Sen cho Windows lưu, khi bảng có mẫu dài hoặc có emoji. Trước đây cửa sổ báo không thấy từ gõ tắt nào. (#1681)
- Trên NixOS, cài và cập nhật nhanh hơn: máy bạn không còn phải build và chạy bộ test của Ngó Sen. (#1667)
- Trên NixOS, Ngó Sen nay nhận ra fcitx5 và IBus đang chạy. Khi khởi động lại fcitx5 lần đầu sau lúc chuyển từ fcitx5-lotus, Ngó Sen chờ bản cũ thoát rồi mới sửa danh sách bộ gõ, và trang **Kiểm tra máy** báo đúng khi IBus đang giữ phiên gõ. (#1701)
- Khôi phục bản sao lưu từ Ngó Sen cho Windows nay giữ riêng **Tự viết hoa đầu câu** và **Tự viết hoa đầu dòng**, khi bản Windows đã tách hai mục này. (#1669)
- Khôi phục bản sao lưu từ Ngó Sen cho Windows nay giữ cả **Ưu tiên từ tiếng Anh trùng phím** và **Sửa lỗi hỏi, ngã**. (#1691, #1693)
- Gõ tắt hoặc chuyển mã một đoạn quá dài (trên 4.000 byte, cỡ 3.000 chữ cái) không còn làm Chrome trên Wayland tắt đột ngột: Ngó Sen gửi đoạn đó thành nhiều phần. (#1671)
- Chuyển mã một đoạn dài mà chuyển sang ô khác giữa chừng không còn mất phần chưa chuyển: Ngó Sen báo, bạn quay lại cuối đoạn rồi bấm lại phím để chèn nốt. (#1683)
- Trong Chrome trên Wayland (cả KDE lẫn GNOME), chuyển mã khi bôi đen quá dài (trên 4.000 byte, cỡ 3.000 chữ cái, như sau Ctrl+A) không còn làm mất chữ: Ngó Sen báo để bạn chuyển từng phần. (#1685, #1688)
- Bản IBus trên GNOME: gõ nhanh qua Enter trong Firefox, chữ đầu dòng sau nay nằm đúng dòng, trước đây có lúc nhảy lên cuối dòng trên. (#1682)

## [1.22.0-1] — 25/12/2026
Bạn có thể chọn cho từng từ gõ tắt bung khi gõ tiếng Anh, khi gõ tiếng Việt hoặc ở cả hai chế độ. Xoá dấu cách rồi gõ tiếp để sửa chữ trước như khi gõ liền. **Tự viết hoa đầu câu** và **Tự viết hoa đầu dòng** nay là hai mục riêng. Nếu đã bật viết hoa tự động, cả hai vẫn bật.
Tải ở [ngosen-1.22.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.22.0-1).

### Thêm

- Lõi gõ có thêm bộ đọc nét vuốt, để bàn phím Android và iOS dùng chung một bản. Trên Linux và Windows không có gì thay đổi. (#1652)
- Lõi gõ có thêm lựa chọn cho bàn phím Android để gợi ý `biết` khi gõ đủ `biet` giữa câu mà không bật tự thêm dấu. Lựa chọn này mặc định tắt. (#1660)
- Trên Arch, gói AUR `fcitx5-ngosen-git` build mã mới nhất trên nhánh `next`, dành cho ai muốn thử trước khi phát hành. (#1629)
- Ở trang **Gõ nhanh**, mỗi từ gõ tắt nay có **Dùng khi**: **Cả hai**, **Gõ tiếng Việt** hoặc **Gõ tiếng Anh** (lúc tắt tiếng Việt). Từ đã thêm trước đó giữ **Cả hai**, riêng từ có ký hiệu giữ **Gõ tiếng Việt**. (#1649)
- Nâng cấp xong mà chưa khởi động lại fcitx5, trang **Gõ nhanh** nhắc việc đó ngay dưới ô **Dùng khi**. Khởi động lại rồi mới thêm được từ với mức **Gõ tiếng Việt** hoặc **Gõ tiếng Anh**. (#1657)
- Nâng cấp xong mà chưa khởi động lại fcitx5, nhập tệp gõ tắt hoặc khôi phục bản sao lưu có từ đặt riêng **Gõ tiếng Việt** hay **Gõ tiếng Anh** thì cửa sổ nhắc khởi động lại trước, để không mất mức đã đặt. (#1659)
- Ở trang **Gõ chữ**, **Tìm hiểu thêm** dưới **Phím chuyển Anh/Việt** nay chỉ cách gán phím tắt đổi Anh/Việt cả khi không có ô gõ, như lúc chơi game, đúng với desktop đang dùng. (#1650)
- Ở trang **Gõ nhanh**, viết hoa tự động tách thành **Tự viết hoa đầu câu** và **Tự viết hoa đầu dòng**; ai đang bật thì cả hai vẫn bật. Tắt mục đầu dòng thì chữ đầu ở ô trống, như ô tên đăng nhập, giữ chữ thường. (#1658)

### Thay đổi

- Từ gõ tắt mới thêm có ký hiệu như `>=` nay bung cả khi tắt tiếng Việt, như các từ gõ tắt khác. Từ gõ tắt có ký hiệu đã thêm trước đó vẫn chỉ bung khi gõ tiếng Việt. (#1645)
- Gõ `w` (Telex) hoặc `7` (VNI) vào chữ có vần `ông`, `ôc` nay đổi sang `ưng`, `ưc`: `công` thành `cưng`, `cộng` thành `cựng` rồi gõ `s` ra `cứng`. Dùng được cả khi vừa xoá dấu cách sau chữ. (#1637)
- Ví dụ của **Phím chốt chữ** nay chỉ thêm cách lấy chữ Việt trùng phím với từ tiếng Anh: gõ `is` (Telex) rồi nhấp `Ctrl` ra `í`. (#1646)

### Sửa

- Ở trang **Gõ nhanh**, nay nhập được `evkmacro.txt` do EVKey 6.2.1 tự lưu, trước đây báo không tìm thấy từ gõ tắt nào. Từ gõ tắt có nội dung nhiều dòng thì bị bỏ qua, cửa sổ báo là dòng nào. (#1662)
- Ô địa chỉ email nay không còn bị tự viết hoa chữ đầu, khi app báo đó là ô email. (#1658)
- Khôi phục bản sao lưu làm từ trước khi có **Dùng khi** thì từ gõ tắt có ký hiệu như `>=` vẫn chỉ bung khi **Gõ tiếng Việt**, như trước khi nâng cấp. (#1655)
- Bấm dấu cách rồi Backspace để gõ thêm phím nay cho kết quả như gõ liền. Ví dụ, `ddaay`, dấu cách, Backspace, `s` ra `đấy` thay vì `days`; thêm `w` vào `nguoif` ra `người`. Từ tiếng Anh như `down` vẫn nhận thêm chữ cái, thành `downs`. (#1632)
- Khi tắt tiếng Việt, từ gõ tắt có phím trùng phím dấu Telex như `usa` nay bung như các từ gõ tắt khác. (#1639)
- **Gõ tắt**: ô mật khẩu nay giữ nguyên nội dung bạn gõ, dù bật hay tắt chế độ gõ tiếng Việt. (#1647)
- Khi bật **Gõ [ ] ra ơ ư** và tắt tiếng Việt, dấu ngoặc vuông nay giữ nguyên như đã gõ, và từ gõ tắt đứng ngay trước dấu ngoặc vẫn bung. (#1648)
- Xoá lùi qua nhiều dấu cách hoặc cả chữ sau rồi gõ tiếp nay sửa được cả nguyên âm và `đ` của chữ trước: `cung ban`, xoá về `cung`, gõ `w` ra `cưng`. Ô nào không cho Ngó Sen đọc chữ thì vẫn như trước. (#1644)
- Trên GNOME và Xfce, giữ phím tắt desktop đã gán cho `ngosen-toggle` nay chỉ đổi Anh/Việt một lần, không còn đổi qua đổi lại. (#1651)

## [1.21.0-1] — 24/12/2026
Ngó Sen sửa lỗi gõ nhầm dấu hỏi và dấu ngã khi bấm dấu cách. Các từ và tên tiếng Anh thường gặp giữ nguyên như đã gõ. Cửa sổ cài đặt có chú thích ngắn hơn, đưa **Theo từng app** ra cột trái và tách **Chữ đã học** thành trang riêng. Version này sửa lỗi Gõ Sen trong game chạy qua Wine hoặc Proton và lỗi gõ tiếng Việt trong kitty trên X11.
Tải ở [ngosen-1.21.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.21.0-1).

### Thêm

- **Sửa lỗi hỏi, ngã**: gõ `chổ` rồi bấm dấu cách nay ra `chỗ`. Bấm Backspace ngay sau đó để lấy lại chữ đã gõ. Có sẵn khi cài hoặc cập nhật, tắt ở trang **Gõ chữ**. (#1602)

### Thay đổi
- Khi bật **Teencode**, `was`, `fair`, `ask` và các từ tiếng Anh khác nay luôn giữ nguyên, không còn thành `wá`, `fải`. Muốn `wá` thì gõ `was`, nhấp `Ctrl` rồi gõ dấu cách. (#1618)
- Cửa sổ cài đặt nay có chú thích ngắn gọn hơn và dòng riêng cho ví dụ gõ như `xem phmi → xem phim`. Bấm **Tìm hiểu thêm** để xem chi tiết. (#1610)
- Trên KDE, trang **Gõ nhanh** nay ghi số phím bớt được ngay dưới tiêu đề, giống bản GNOME, IBus và Windows. (#1604)
- Trong cửa sổ cài đặt GNOME, nút **Quên hết…** ở trang Chữ đã học nay có màu đỏ để cảnh báo thao tác không thể hoàn tác. (#1603)
- Danh sách chính tả tiếng Việt được làm lại, bỏ nhiều chữ sai như `phầm`. Những chữ sai hay gặp này vẫn giữ nguyên dấu, trừ khi **Sửa chữ gõ sai** đổi thành chữ đúng. Từ điển bạn tự sửa được giữ nguyên. (#1592, #1611, #1616)
- Trang **Gõ chữ** trên Linux gọn hơn: các mục xem, quên, lưu và nhập chữ đã học chuyển sang trang riêng **Chữ đã học**, ô **Gõ thử** nằm ở cuối trang. (#1599)
- Gõ tiếng Anh không cần đổi chế độ: từ rất hay gặp như `is`, `of`, `now` nay giữ nguyên thay vì thành `í`, `ò`, `nơ`. Muốn chữ Việt đó thì xoá phím cuối rồi gõ lại. (#1573)
- Thiết lập **Vim mode** và **Ký hiệu LaTeX** riêng cho từng app nay được sao lưu, khôi phục và xoá khi chọn **Đưa về mặc định…**. Có thể tắt ngay tại trang **Theo từng app**, có **Hoàn tác**. (#1586)
- Ngay sau một từ tiếng Anh, từ như `this`, `has`, `last` nay giữ nguyên thay vì thành `thí`, `há`, `lát`: `I think this`. (#1581, #1601)
- Tên riêng tiếng Anh có chữ đúp nay giữ đủ chữ: `Russia`, `Larry`, `Mississippi` thay vì `Rusia`, `Lary`, `Misissippi`. (#1587)
- Khi bật **Teencode**, tên và từ tiếng Anh như `wifi`, `fifa`, `ios` nay giữ nguyên thay vì thành `wìi`, `fìa`, `ió`. Muốn chữ teencode trùng phím (`kos` ra `kó`) thì nhấp `Ctrl` rồi gõ dấu cách. (#1600)
- Trang **Theo từng app** nay ở cột trái. Bấm **Thêm app…** để chọn app đang mở và chỉnh riêng **Chế độ gõ**, **Teencode**, **Vim mode**, **Ký hiệu LaTeX** mà không cần mở menu ` trong app; tự lưu, có **Hoàn tác**. (#1589)
- Trang **Nâng cao** gọn hơn, còn 4 nhóm và mục **Khác**; **Phím tắt menu chế độ gõ** và **Phím chuyển áp dụng cho** sang cuối trang **Theo từng app**. Bỏ ba công tắc hiển thị Teencode, Vim mode, Ký hiệu LaTeX; ai đang bật thì menu ` vẫn như cũ. (#1590, #1606)
- Trang **Có gì mới & mẹo** nay đưa **Mẹo hay** lên ngay sau bản mới nhất. Các bản cũ thu gọn trong **Các bản trước**. (#1593)
- Trong cửa sổ GTK, trang **Gõ nhanh** nay đưa **Tệp gõ tắt** lên trước **Gõ tắt của bạn**, nơi ô thêm nằm ngay trên danh sách gõ tắt. (#1593)
- Cửa sổ cài đặt đổi tên một số mục như **Dùng gõ tắt**, **Đoán dấu** và **Phím chốt chữ** cho thống nhất với bản Windows và IBus. Cách gõ và các cài đặt đã lưu vẫn như cũ. (#1594)
- Cửa sổ cài đặt nay gọi thống nhất **Sơ đồ phím** thay cho Keymap, **Gạch chân** thay cho Preedit và **gõ tắt** thay cho macro. Ô tìm kiếm vẫn nhận tên cũ. (#1605)
- Mục **Kiểu gõ** trong cửa sổ cài đặt nay chỉ còn Telex, VNI, Telex + VNI và Custom. Ai đang dùng VIQR, Telex + VNI + VIQR, Microsoft layout hoặc VNI Bàn phím tiếng Pháp vẫn giữ kiểu gõ và gõ như cũ. (#1583)
- Trang **Theo từng app** nay cho phép chọn riêng **Kiểu gõ** và **Bảng mã**, ví dụ `VNI` cho một app. Các app chưa chỉnh riêng vẫn dùng cài đặt chung. (#1597)

### Sửa
- Khi bật **Teencode**, từ không dấu anh đã thêm ở trang **Chữ đã học** nay cũng giữ nguyên: thêm `vios` thì gõ `vios` không còn thành `vió`. (#1627)
- Từ như `honor`, `virus`, `visa`, `tips`, `reset` nay giữ nguyên thay vì thành `hổn`, `víu`. Tên viết hoa ở giữa câu như `Mary`, `Luis`, `Host` cũng vậy. (#1622)
- Gõ `honorr` rồi bấm Backspace nay ra `honor` thay vì `hổn`. (#1622)
- Khi bật **Teencode**, chữ có vần `oy` nay mang dấu trên chữ `o`: gõ `goyf` ra `gòy`, trước đây ra `goỳ`. (#1620)
- Khi bật **Teencode**, từ không dấu mà văn bản tiếng Việt hay viết như `axit`, `osin`, `maroc` nay giữ nguyên, không còn thành `ãit`. (#1619)
- Khi bật **Teencode**, từ không dấu anh đã thêm vào **Từ điển tuỳ chỉnh** nay giữ nguyên: thêm `vios` thì gõ `vios` không còn thành `vió`. (#1617)
- Khi bật **Teencode**, nhấp `Ctrl` nay lấy được cả chữ teencode mà luật chính tả không nhận: `jos` ra `jó`, `ahs` ra `áh`. Từ tiếng Anh như `wifi` vì thế thành `wìi` khi nhấp `Ctrl`. (#1614)

- Trong LibreOffice Writer trên GNOME, bấm Backspace ngay sau dấu cách nay lấy lại đúng chữ đã gõ, ví dụ gõ `chổ` rồi dấu cách ra `chỗ`, Backspace trả lại `chổ`. (#1612)
- Trong cửa sổ cài đặt, khi chọn VNI, ví dụ ở bốn mục tự viết hoa, chốt chữ, cứu dấu và gõ tắt chat trong terminal nay dùng đúng phím VNI, như `nhanh + 1 → nhánh`. (#1613)
- Trên KDE, **Tìm hiểu thêm** nay chỉ cần bấm Tab một lần để tới. Ô tìm kiếm cũng tìm ra mục theo chữ trong phần chú thích nằm sau **Tìm hiểu thêm**. (#1613)
- **Gõ Sen** không còn tự chuyển sang gạch chân ở ô soạn thảo như của voz.vn, nên trang khác trong trình duyệt không bị gạch chân theo. Ai cần gạch chân thì chọn trong menu `` ` ``. (#1585, ngosen/ibus-ngosen#300)
- **Gõ Sen** trong ô soạn thảo của voz.vn trên Chrome, GNOME nay ít mất đuôi chữ hơn, như `tiviệt` thay vì `tiếng việt`. (#1585)
- Gõ Sen trong thanh địa chỉ của Helium, Naver Whale và Yandex Browser trên X11 nay ra đúng dấu, như `tiếng` thay vì `tieếng`. (#1580)
- **Gõ Sen** trong game chạy qua Wine hoặc Proton, như Play Together, nay ra đúng từ có nhiều dấu, như `đồng` thay vì `đônồng`. (#1584)
- Ô tìm kiếm trong cửa sổ cài đặt nay tìm được theo những tên quen dùng như Telex, VNI, Unicode, TCVN3, macro, chính tả, gạch chân. (#1595)
- Khi nhập chữ gõ tắt hoặc chữ trong từ điển không hợp lệ, lý do hiện ngay dưới ô nhập. Cửa sổ GTK cũng báo khi phím không hợp lệ. (#1595)
- Trong cửa sổ GTK, danh sách gõ tắt và danh sách phím có dòng báo khi không có mục nào. (#1595)
- Trong cửa sổ Qt, bấm vào mẹo ở trang **Gõ chữ** nay cuộn tới đúng phần **Mẹo hay**. (#1595)
- Trong cửa sổ GTK, phím Tab nay đi qua cột trái trong một lần bấm, phím mũi tên đổi trang. Mục được tô sáng ở cột trái luôn khớp với trang đang mở. (#1598)
- kitty trên X11 nay gõ được tiếng Việt, không còn ra phím thô như `vieetj`. Cần đăng xuất rồi đăng nhập lại sau khi cập nhật. (#1608)

## [1.20.2-1] — 23/12/2026
Sửa lỗi chữ bung thành phím khi bấm dấu cách sau khi đổi dấu ở cuối từ trong app bật **Teencode** (#1568). Gõ tắt có ký hiệu nay bung được sau dấu cách trong Sublime Text và ngay sau một chữ vừa bung trong Excel Online trên Chrome (#1397). **Gõ Sen** trong app Windows chạy qua Wine hoặc Proton trên Wayland nay ít bị sai dấu hơn (ngosen/ibus-ngosen#276). Package kèm giấy phép và nguồn danh sách từ tiếng Việt, tiếng Anh, README ghi rõ nguồn danh sách từ tiếng Việt (#1571).
Tải ở [ngosen-1.20.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.20.2-1).

### Sửa

- Trong app bật **Teencode**, chữ được đổi dấu ngay cuối từ nay không bung thành phím khi bấm dấu cách, như `gofr` ra `gỏ`. (#1568)
- Gõ tắt có ký hiệu, như `g.h` hay `>=`, nay bung được sau dấu cách trong Sublime Text. (#1397)
- Gõ tắt có ký hiệu nay bung được ngay sau một chữ vừa bung trong Excel Online trên Chrome, như `vn g.h`. (#1397)
- Gõ Sen trong app Windows chạy qua Wine hoặc Proton trên Wayland nay ít khi sai dấu hơn, như `tiêến` thay vì `tiếng`. (ngosen/ibus-ngosen#276)
- Package nay kèm giấy phép và nguồn các danh sách từ tiếng Việt, tiếng Anh. README ghi rõ nguồn danh sách từ tiếng Việt. (#1571)

## [1.20.1-1] — 22/12/2026
Sửa lỗi rối chữ khi gõ nhanh bằng **Gõ Sen** trong WordCraft trên Wayland, dù bật hay tắt tiện ích GNOME (#1558, #1565). Trang Học cho quên cả chữ hiếm đã học có trong từ điển chuẩn, còn trang Gõ chữ báo khi Ngó Sen chưa có trong nhóm bộ gõ đang dùng và chỉ cách thêm (#1562). Khôi phục tệp sao lưu nay báo lỗi ngay nếu phần chữ đã học bị hỏng và báo khi bỏ qua phần gợi ý emoji, gợi ý chữ của version cũ (#1562). Khi khôi phục sao lưu từ Ngó Sen cho Windows 1.4 trở đi, **Sửa chữ gõ sai** và **Bung chữ viết tắt khi chat** vẫn tắt nếu bạn chưa từng bật (#1563). Trên Arch có thêm gói AUR `fcitx5-ngosen-bin` cài bản dựng sẵn, còn gói `fcitx5-ngosen` build nhanh hơn (#1564).
Tải ở [ngosen-1.20.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.20.1-1).

### Thêm

- Arch: gói AUR mới `fcitx5-ngosen-bin` tải thẳng gói đã dựng sẵn của release, không phải build trên máy. (#1564, ngosen/ibus-ngosen#276)

### Thay đổi

- Arch: gói AUR `fcitx5-ngosen` nay build nhanh hơn nhờ dùng Ninja và không chạy lại bộ test đã chạy trước khi phát hành. (#1564, ngosen/ibus-ngosen#276)

### Sửa

- Trang Học nay hiện cả chữ hiếm đã học có sẵn trong từ điển chuẩn, như `phuongnam`, để quên riêng từng chữ. (#1562)
- Khôi phục tệp sao lưu Linux hoặc Windows có phần chữ đã học bị hỏng nay báo lỗi ngay và không thay đổi gì. (#1562)
- Dòng trạng thái đầu trang Gõ chữ nay báo khi Ngó Sen chưa có trong nhóm bộ gõ đang dùng của fcitx5, kèm cách thêm. (#1562)
- Khôi phục tệp sao lưu cũ nay báo rõ khi bỏ qua phần gợi ý emoji, gợi ý chữ đã bỏ. (#1562)
- Khôi phục tệp sao lưu từ Ngó Sen cho Windows 1.4 trở đi nay giữ **Sửa chữ gõ sai** và **Bung chữ viết tắt khi chat** ở trạng thái tắt nếu bạn chưa từng bật. (#1563)
- Gõ Sen trong WordCraft trên phiên Wayland không còn rối chữ khi gõ nhanh (như `huơướng` thay vì `hướng`), kể cả khi tiện ích GNOME của Ngó Sen đang tắt. (#1558)

## [1.20.0-1] — 22/12/2026
Cửa sổ cài đặt trên KDE và GNOME nay gọn hơn, bảng gõ tắt nằm đầu trang Gõ nhanh, menu khay có 6 mục cố định và menu `` ` `` có phím và thứ tự cố định (#1534, #1535, #1537–#1542, ngosen/ibus-ngosen#276). Bỏ Gợi ý chữ, Gợi ý emoji, Cứu dấu cả câu, Phím dấu kết thúc chữ và một số tuỳ chọn (#1520, #1530–#1533, #1536, #1546). Sửa chữ gõ sai, Tự viết hoa, Bung chữ viết tắt khi chat và ba mục hiển thị Teencode, Vim mode, Ký hiệu LaTeX nay tắt sẵn khi mới cài. Ai đang dùng giữ cài đặt cũ ở các mục còn dùng được (#1523, #1528, #1535, #1556). Khôi phục được tệp sao lưu Ngó Sen cho Windows (#1524, #1529). Sửa lỗi Gõ Sen trên GNOME, Gõ ngắn, Đoán dấu và học chữ (#1517–#1519, #1522, #1525, #1526, #1548, #1549, #1552).
Tải ở [ngosen-1.20.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.20.0-1).

### Thêm

- Nút **Khôi phục…** nay nhận tệp sao lưu Ngó Sen cho Windows, mang sang cài đặt, gõ tắt, chữ của tôi và chữ đã học. Chữ của tôi được thêm vào từ điển đang có, không thay nó. (#1524)
- Những chữ viết tắt khi chat đã tắt nay được lưu và khôi phục, kể cả từ tệp Windows. Bấm **Hoàn tác** để lấy lại danh sách cũ. (#1529)

### Thay đổi

- Trang **Có gì mới & mẹo** có thêm 4 thẻ về cửa sổ cài đặt gọn hơn, bỏ gợi ý emoji và gợi ý chữ, menu khay và menu `` ` `` cố định, khôi phục tệp sao lưu Ngó Sen cho Windows. Thông báo mở trang này hiện một lần sau khi cập nhật lên version 1.20. (#1560)
- **Sửa chữ gõ sai** nay tắt sẵn khi mới cài. Ai đang dùng vẫn giữ như cũ. (#1556)
- Gõ tắt nay mặc định bung cả khi gõ tiếng Anh, trừ terminal, trình soạn code và app chọn Tắt trong menu `` ` ``. Bỏ mục **Gõ tắt trong chế độ Tắt**, ai đang dùng vẫn giữ như cũ. (#1546, ngosen/ibus-ngosen#276)
- Bỏ mục **Đoán cả trong terminal**, Đoán dấu và Sửa chữ gõ sai vẫn mặc định tắt trong terminal. Ai đang dùng vẫn giữ như cũ. (#1546, ngosen/ibus-ngosen#276)
- **Tự viết hoa đầu câu và đầu dòng** nay tắt sẵn khi mới cài. Ai đang dùng vẫn giữ như cũ. (#1523)
- **Bung chữ viết tắt khi chat** nay tắt sẵn khi mới cài. Ai đang dùng vẫn giữ như cũ. (#1528)
- Menu khay trên fcitx5 nay có 6 mục cố định, các mục còn lại nằm trong cửa sổ cài đặt và bỏ nhóm **Hiện trong menu khay**; dòng nào từng ẩn sẽ hiện lại. (#1534, ngosen/ibus-ngosen#276)
- Menu `` ` `` trên fcitx5 nay có phím và thứ tự cố định. Bỏ **Phím chuyển sang cách gõ kế tiếp**, chọn cách gõ ngay trong menu. (#1535, ngosen/ibus-ngosen#276)
- Trên fcitx5, **Hiển thị Teencode**, **Hiển thị Vim mode** và **Hiển thị Ký hiệu LaTeX** nay tắt sẵn khi mới cài. Ai đang dùng vẫn giữ như cũ. (#1535, ngosen/ibus-ngosen#276)
- Bốn mục **Bỏ dấu kiểu mới (oà, uý)**, **Gõ tự do**, **Gõ tắt chữ hoa** và **Gõ thô sau dấu / đầu từ** nay bỏ khỏi cửa sổ cài đặt fcitx5, ai đã đổi vẫn giữ như cũ. Vẫn có thể chỉnh trong `~/.config/fcitx5/conf/ngosen.conf` (ví dụ `ModernStyle=False`) rồi chạy `dbus-send --session --type=method_call --dest=org.fcitx.Fcitx5 /controller org.fcitx.Fcitx.Controller1.ReloadAddonConfig string:ngosen`. (#1536, ngosen/ibus-ngosen#276)
- Bỏ **Backspace xoá dấu thanh** trên fcitx5, Backspace nay luôn xoá cả chữ cái. Muốn bỏ dấu thanh thì gõ `z` (Telex) hoặc `0` (VNI). (#1536, ngosen/ibus-ngosen#276)
- **Phím chốt chữ** trên fcitx5 nay đổi thành ô **Nhấp Ctrl để giữ nguyên chữ**, ai đang dùng Shift hoặc Alt vẫn giữ phím cũ. (#1536, ngosen/ibus-ngosen#276)
- Cửa sổ cài đặt fcitx5 trên KDE và GNOME nay gọn lại: trang Gõ chữ gom các mục chính, các mục còn lại dời vào nhóm thu gọn ở Nâng cao, mọi cài đặt giữ nguyên. (#1537, #1539, #1540, #1541, ngosen/ibus-ngosen#276)
- Bảng gõ tắt nay nằm đầu trang Gõ nhanh, có thể chọn từng chữ viết tắt khi chat. Một số mục cài đặt có thêm ví dụ và hướng dẫn tại chỗ. (#1538, #1542, ngosen/ibus-ngosen#276)
- Khi bật **Sửa chữ gõ sai** và **Học từ chữ bạn gõ**, Ngó Sen nay thôi sửa chữ không dấu chưa biết sau 2 lần gõ xong để yên (trước đây 3 lần). Chữ gõ sai lỡ được nhớ thì xoá ở trang chữ đã học. (#1550)

### Bỏ

- Bỏ **Phím dấu kết thúc chữ** trong **Gõ ngắn**, nay cần bấm dấu cách giữa các chữ. Hai mục **Âm cuối một phím** và **Phụ âm đầu một phím** vẫn dùng được. (#1520)
- Bỏ phần thêm dấu cho cả câu trong **Cứu dấu**: bôi đen nhiều chữ rồi bấm phím dấu nay gõ đè như thường (Ctrl+Z để lấy lại). Cứu dấu từng chữ vẫn như cũ. (#1530)
- Bỏ **Gợi ý chữ** trên fcitx5 cùng hai mục **Gợi ý cụm chữ** và **Biết ca dao, tục ngữ và thơ xưa**. (#1531, ngosen/ibus-ngosen#276)
- Bỏ **Gợi ý emoji** và mã mặt cười Yahoo trên fcitx5, có thể dùng gõ tắt hoặc bảng emoji của KDE, GNOME. Tệp sao lưu cũ vẫn khôi phục được. (#1532, ngosen/ibus-ngosen#276)
- Bỏ 8 tuỳ chọn thời gian chờ và cách xoá chữ trong `ngosen.conf`, Ngó Sen nay dùng giá trị mặc định cho các mục này. (#1533, ngosen/ibus-ngosen#276)

### Sửa

- Sửa lỗi cài mới bằng lệnh một dòng (`install.sh`) trên máy có từ hai nhóm bộ gõ: Ngó Sen nay dùng cài đặt cho người mới (phím đổi Ctrl+Shift) thay vì cài đặt của version cũ, và không đổi bộ gõ mặc định của nhóm khác. (#1557)
- Sửa lỗi chữ gợi ý trong hai ô nhập gõ tắt bị cắt khi cửa sổ cài đặt KDE quá nhỏ. (#1554)
- Sửa lỗi danh sách gõ tắt trên GNOME nhảy về đầu khi bật hoặc tắt từng chữ viết tắt có sẵn (#1397). (#1553)
- Chữ không dấu đã gõ một lần nay không bị quên khi chuyển qua app không học chữ. (#1552)
- Trong chế độ Gõ Sen, **Đoán dấu** không còn học chữ trong terminal của trình soạn code như VS Code. (#1549)
- Sửa lỗi **Cứu chữ** trên GNOME lấy nhầm chữ đã gõ ở app trước. (#1549)
- 39 cụm chữ viết liền không dấu như `khoahoc` nay được học như chữ mới khi bật Sửa chữ gõ sai và học chữ. (#1548)
- Khi bật **Đoán dấu**, chữ có dấu được giữ nguyên khi đưa con trỏ về cuối chữ để gõ tiếp. (#1522)
- Khi bật **Phím [ ] ra ơ ư**, gõ hai lần cùng một dấu ngoặc nay ra dấu ngoặc đó (`t[[` ra `t[`). (#1521)
- **Gõ ngắn**: gõ `fairb` rồi bấm Backspace nay ra lại `phải`; số cân như `ca1kg`, chữ gõ tắt và chữ tự thêm vào từ điển không còn bị đổi nhầm. (#1517)
- Sửa lỗi Gõ Sen trên GNOME bị lặp chữ trong Chrome, sót phím dấu trong VS Code và mất dấu khi chuyển ô bằng Tab trong Firefox. (#1519)
- **Đoán dấu** nay giữ nguyên chữ không dấu bạn đã thêm vào từ điển. (#1518)
- Khi tắt **Đoán dấu** và bật **Sửa chữ gõ sai**, Ngó Sen không còn tự thêm dấu khi sửa chữ gõ sai. (#1526)
- Chữ bạn tự thêm vào từ điển không còn bị mất phím đầu khi gõ sau một chữ có dấu. (#1525)

## [1.19.0-1] — 20/12/2026
Trang Gõ nhanh gom các tuỳ chọn bớt phím, giữ nguyên cài đặt cũ (#1496). Nhóm Gõ ngắn tắt sẵn, dùng với Telex và VNI, gồm Âm cuối một phím, Phím dấu kết thúc chữ và Phụ âm đầu một phím. Vài từ tiếng Anh và mã VNI có số vẫn bị đổi (#1500, #1501, #1504, #1505, #1512, #1513). Sửa lỗi gạch chân trên GNOME với IBus (#1499), Tự viết hoa, Ký hiệu LaTeX và menu chế độ (#1482). Cải thiện Đoán dấu, Sửa chữ gõ sai, tách chữ, giữ từ kỹ thuật và chữ trong từ điển (#1485, #1488, #1490, #1492, #1509, #1493, #1494, #1495, #1502). Sửa tìm cài đặt GTK, dời dấu qua Space và gõ tắt khi tắt tiếng Việt (#1503, #1507, #1506, #1510).
Tải ở [ngosen-1.19.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.19.0-1).

### Thay đổi

- Cửa sổ cài đặt có thêm trang Gõ nhanh, gom các tuỳ chọn giúp bớt phím khi gõ, có nút mở bảng gõ tắt và ô gõ thử. Hai mục Gõ thô sau dấu / đầu từ và Phím chốt chữ được đưa về nhóm Sửa chữ ở trang Gõ chữ. Ngó Sen giữ nguyên mọi cài đặt đã chọn. (#1496)
- Trang Gõ nhanh có thêm nhóm **Gõ ngắn** với ba mục tắt sẵn, dùng được khi Kiểu gõ là Telex hoặc VNI. **Âm cuối một phím** dùng g thay ng, h thay nh, k thay ch (`khoog` hoặc `kho6g` ra `không`, `saks` ra `sách`). **Phím dấu kết thúc chữ** giúp bỏ dấu cách sau chữ có phím dấu ở cuối (`cosnhaf` hoặc `co1nha2` ra `có nhà`), chỉ hợp với người gõ dấu ở cuối chữ. **Phụ âm đầu một phím** dùng z thay đ, f thay ph, j thay gi, q thay qu (`zuowcj` hoặc `zuo7c5` ra `được`). Gõ đủ chữ vẫn ra đúng. `zalo` và `facebook` vẫn giữ nguyên. Vài từ tiếng Anh cũng đổi theo, như `log` ra `long`. Riêng `fair` ra `phải` khi gõ Telex, còn khi gõ VNI thì giữ nguyên. Với VNI, vài mã có số cũng đổi theo, như `log2` ra `lòng`, `co2a` ra `cò a`. Trang Gõ nhanh ghi mỗi mục bớt khoảng bao nhiêu phần trăm số phím và hiện tổng của các mục đang bật ở đầu trang. Bật cả ba mục cùng Gõ w ra ư bớt khoảng 16% số phím so với gõ đủ chữ, ước tính trên văn bản mẫu với cách gõ dấu ở cuối chữ. (#1500, #1501, #1504, #1505, #1512, #1513)

### Sửa

- Trước đây, với bản IBus trên GNOME, sau khi gõ trong ô soạn thảo hay mất focus lúc xoá chữ (như Froala trên voz.vn), mọi chữ gõ trong trình duyệt đó, kể cả thanh địa chỉ và trang khác, đều bị gạch chân ở chế độ Gõ Sen cho tới khi chạy `ibus restart`. Nay chuyển sang app khác, hoặc giữa thanh địa chỉ và trang web, thì Ngó Sen gõ thẳng lại; quay về ô soạn thảo đó thì gạch chân lại sau lần sửa chữ đầu tiên bị ngắt. Chưa test trong phiên GNOME thật. (#1499)
- Trước đây, khi bật **Tự viết hoa**, thêm gõ tắt `kg` trong cửa sổ cài đặt lại lưu thành `Kg`, khiến gõ `a kg` ra `A Khô gà`. Nay các ô nhập chữ và ô tìm kiếm trong cửa sổ cài đặt giữ nguyên chữ bạn gõ. Ngó Sen cũng không tự viết hoa ở ô của app khác khi app báo ô đó không muốn tự viết hoa. Gõ tắt đã lưu thành `Kg` không tự đổi lại. Cửa sổ cài đặt Qt chạy qua IBus vẫn có thể bị viết hoa. Đã test cửa sổ GTK trên Ubuntu 24.04 GNOME (X11), chưa test cửa sổ Qt, KDE và Wayland. (#1482)
- Trước đây, khi bật **Ký hiệu LaTeX**, bấm Delete, Backspace hoặc Ctrl+A trong ô trống rồi gõ `\alpha` thì lệnh không đổi thành `α`. Nay lệnh đổi được ở những ô mà Ngó Sen đọc được chữ. Đã test trong Firefox trên Ubuntu 24.04 GNOME (X11). (#1482)
- Trước đây, khi đặt phím mở menu chế độ là `v`, menu ghi `[v] Gõ v` nhưng bấm `v` lại bật Vim mode. Nay menu ghi `[f] Gõ v`, bấm `f` để gõ chữ `v`. (#1482)
- Trước đây, khi bật **Đoán dấu**, chữ tiếng Anh gõ không dấu như `it`, `that`, `but` luôn bị thêm dấu thành `ít`, `thật`, `bút`, kể cả trong `hear it`. Nay Ngó Sen cân thêm cách để nguyên chữ như đã gõ, và các chữ xung quanh quyết định: `hear it` giữ nguyên, còn `toi it khi di` vẫn ra `ít`. Trên bộ câu thử của bàn phím Android có chen tiếng Anh, 277 chữ được giữ đúng và 14 chữ hỏng; chưa test trong app thật trên Linux. (#1485)
- Trước đây, trên bàn phím Android, chữ gõ trượt một phím rồi thêm phím ở cuối bị cắt mất phần đuôi thành chữ khác: `khoomg` ra `khôm`, `ddiowcj` ra `đi ợc`, `giwets` ra `giư ét`. Nay Ngó Sen xét cả chữ như một lần trượt phím trước khi cắt, nên ra `không`, `được`, `giết`; chữ chỉ thừa phím ở cuối như `dduowcjd` vẫn ra `được`. Trên bộ câu thử của bàn phím Android, 480 chữ được sửa đúng và 10 chữ hỏng. Bản Linux không đổi, vì cách sửa này chỉ chạy khi bật sửa phím trượt theo chỗ chạm, mà chỉ bàn phím Android có. (#1487)
- Trước đây, khi gõ nhầm hoặc thừa một phím ở giữa chữ, bấm Space thì Ngó Sen cắt mất cả phần cuối chữ, như `vowj choodng` (gõ `d` thay cho `f`) ra `vợ chô`, `anh khoodng` (thừa `d`) ra `anh khô`. Nay **Sửa chữ gõ sai** xét cả chữ vừa gõ và các chữ xung quanh, nên hai cụm trên ra `vợ chồng` và `anh không`. Khi không rõ bạn định gõ chữ nào hoặc khi tắt Sửa chữ gõ sai, chữ giữ nguyên như đang hiện, ví dụ `choodng` đứng một mình ra `chôdng`. Gõ thừa phím ở cuối như `dduowjcd` vẫn ra `được`, còn `coongty` vẫn ra `công ty`. (#1488)
- Trước đây, bấm Space sau chữ gõ nhầm có khi Ngó Sen tách thành hai chữ, như `thuwe` ra `thư e`, còn khi quên Space thì `coongsuaats` lại ra `cống uất`. Nay Ngó Sen chỉ tách những chữ hay đi cùng nhau, nên `thuwe` ra `thư`, `coongsuaats` ra `công suất`, `duwjans` ra `dự án`. Bấm Backspace ngay sau khi tách sẽ trả lại chữ lúc chưa tách. Cặp chữ ít gặp vẫn có thể bị dính hoặc mất chữ cuối, như `lafbanj` ra `làbanj`, `ddoongy` ra `đông`. Trên 60.000 chữ lấy từ web, gõ bằng máy với cấu hình Linux, số lần một chữ gõ nhầm bị tách đôi giảm từ khoảng 3.600 xuống 26, số lần quên Space mà vẫn ra đúng tăng từ 38.219 lên 41.670. Chưa test trong app thật. (#1490)
- Trước đây, trên bàn phím Android, khi Ngó Sen hiện các chữ để chọn vì chưa rõ bạn định gõ chữ nào, chọn bao nhiêu lần Ngó Sen cũng không học. Nay nếu bật **Học từ chữ bạn gõ**, chọn cùng một chữ 2 lần liên tiếp cho cùng cách gõ sai (như `thuwe` chọn `thử`), lần sau Ngó Sen tự đổi, tính cả lần xoá rồi gõ lại đúng chữ đó. Cách gõ viết hoa toàn bộ, hoặc trùng chữ tiếng Anh hay chữ viết tắt, thì không học. Bấm Backspace ngay sau khi tự đổi sẽ trả lại chữ cũ và quên cách sửa đã học. Bản Linux không đổi. (#1491)
- Trước đây, Ngó Sen có khi giữ nguyên chữ gõ trượt phím đầu vì bảng chữ lấy từ web có cả chữ gõ sai. Nay chữ có phụ âm đầu không có trong tiếng Việt, ngoài danh sách giữ chữ tiếng Anh và tên riêng, cũng được xét sửa: `frong` ra `trong`, `tloi` ra `tôi`. Khi tắt **Đoán dấu**, Ngó Sen chỉ sửa chữ theo phím gõ gần đúng, không tự thêm dấu, như `ddax frong` vẫn ra `đã frong` thay vì `đã trông`. Trên bàn phím Android, khi chưa chắc thì hiện chữ để chọn, như `fhay` có `thay` và `chạy`. Gõ thử bằng máy 60.000 chữ trượt một phím với cấu hình Linux, thêm 348 chữ đúng, 2 chữ gõ sai trước để nguyên nay ra chữ sai khác. Chữ bạn tự thêm vào từ điển không bị đổi. Chữ không có nguyên âm như `gg`, `kts` không bị tự đổi, `vl`, `cbi`, `csi`, `gru`, `shi`, `shu`, `prô` cũng được giữ nguyên, nhưng vài chữ khác như `gro` có thể bị đổi, bấm Backspace ngay để trả lại. Chưa test trong app thật. (#1492, #1509)
- Trước đây, khi tắt **Bỏ dấu kiểu mới (oà, uý)**, chữ được **Sửa chữ gõ sai** vẫn ra `khoẻ` thay vì `khỏe`. Nay chữ được sửa theo kiểu bỏ dấu đã chọn, ví dụ gõ `tooi kjoer` ra `tôi khỏe`. Dấu bạn tự gõ vẫn được giữ nguyên. (#1493)
- Trước đây, khi gõ Telex hoặc bật **Sửa chữ gõ sai**, bấm Space có thể làm `docx` thành `đọc`, `const` thành `còn`, `passwd` thành `paswd`. Nay Ngó Sen giữ nguyên 43 từ kỹ thuật, gồm lệnh Linux, từ lập trình và tên ký hiệu LaTeX. Những từ trùng cách gõ chữ Việt như `conf` và `tar` vẫn ra `còn` và `tả`. Chưa test trong app thật. (#1494)
- Khi bật **Sửa chữ gõ sai**, nay chữ có phụ âm đầu không có trong tiếng Việt như `frong` được giữ nguyên khi bấm Space nếu bạn đã thêm vào **Từ điển tuỳ chỉnh**. (#1495)
- Khi **Sửa chữ gõ sai** đổi `tbong` thành `thong` và bạn bấm Backspace trả lại 2 lần, Ngó Sen nhớ giữ nguyên `tbong`. Trước đây, bấm **Quên** ở danh sách chữ mới đã học trong cửa sổ cài đặt thì chữ mất khỏi danh sách nhưng vẫn được giữ nguyên. Nay bấm Quên thì gõ `tbong` lại ra `thong` như trước khi học. Chưa test trong app thật. (#1502)
- Trước đây, khi tìm cài đặt ở trang Gõ chữ trong cửa sổ cài đặt GTK, nhấn Enter có thể nhảy tới dòng mẹo đầu trang nếu mẹo có nhắc đến tên cài đặt đó. Nay ô tìm kiếm bỏ qua dòng mẹo. (#1503)
- Trước đây, khi Ngó Sen dời phím dấu gõ lệch qua dấu cách về chữ trước, tên riêng hay chữ tiếng Anh trong danh sách giữ nguyên bị mất phím đầu, như `truowc sitka` ra `trước itka`, `hieeu samadhi` ra `hiếu amadhi`. Nay gõ ra `trước sitka` và `hiếu samadhi`, kể cả ở ô chỉ sửa khi bấm Space (trước đây ra `truowc sitka`). Chỉ áp dụng ở ô mà app báo lại chữ trong ô cho Ngó Sen, như Firefox và LibreOffice Writer. Chrome trên X11 và terminal không báo nên chữ giữ nguyên như gõ. Đã gõ thử trong Firefox và Writer trên Ubuntu 24.04 GNOME (X11). (#1507)
- Trước đây, khi tắt tiếng Việt mà bật **Cho phép gõ tắt trong chế độ "Tắt"**, đặt gõ tắt `không` thành `X` thì gõ `khoong` lại ra `kX`, còn `tienf` tự đổi thành `ttiền`. Nay Ngó Sen thay hết chữ đã gõ khi bung gõ tắt, còn chữ không có trong bảng gõ tắt vẫn giữ nguyên như bạn gõ. (#1506)
- Trước đây, trong Firefox, khi tắt tiếng Việt mà bật **Cho phép gõ tắt trong chế độ "Tắt"**, đặt gõ tắt `không` thành `X` thì gõ `khoong` rồi bấm Space vẫn ra `khoong`, vì Firefox reset bộ gõ sau mỗi phím khiến Ngó Sen quên chữ đang gõ. Nay Ngó Sen nhớ chữ đó và bung gõ tắt khi ô báo đúng chữ ấy ngay trước con trỏ. Đã gõ thử trong Firefox trên Ubuntu 24.04 GNOME (X11). (#1510)

## [1.18.1-1] — 18/12/2026
Ký hiệu LaTeX dùng được trong VS Code và Obsidian sau Space hoặc Enter trong cùng ô (#1479). Sửa lỗi đổi ký hiệu LaTeX trong LibreOffice Writer (#1480). Bỏ khung trống có đường viền mờ ở đầu mỗi trang cài đặt GTK (#1477).
Tải ở [ngosen-1.18.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.18.1-1).

### Sửa

- Trước đây, trong cửa sổ cài đặt GTK (GNOME, Linux Mint…), mỗi trang cài đặt có một đường viền mờ của khung trống và một khoảng trống thừa phía trên dòng Mẹo. Nhóm chứa lời nhắc fcitx5 đang chạy bản Ngó Sen cũ hơn cửa sổ vẫn hiện dù lời nhắc đã ẩn. Nay cửa sổ ẩn cả nhóm khi không có lời nhắc. Gặp lỗi trên Ubuntu 26.04 (libadwaita trên GNOME 50), chưa test trên các bản GNOME cũ hơn. (#1477)
- Trước đây, khi bật **Ký hiệu LaTeX** trong các app không cho Ngó Sen đọc chữ trong ô, như VS Code và Obsidian, gõ `\alpha` rồi bấm Space vẫn ra `\alpha`. Nay lệnh gõ ngay sau Space hoặc Enter vừa bấm trong cùng ô sẽ đổi thành ký hiệu khi bạn bấm Space, ví dụ gõ `ab \alpha` rồi bấm Space ra `ab α`. Ở đầu ô hoặc ngay sau khi bấm chuột, lệnh vẫn giữ nguyên. Dạng `$...$` vẫn chỉ đổi ở ô mà Ngó Sen đọc được chữ, vì editor có thể tự chèn dấu `$` đóng. Đã test trên Ubuntu 24.04 GNOME (X11) với VS Code và Obsidian, còn Firefox vẫn đổi như trước. Chưa test trên KDE hay Wayland. (#1479)
- Trước đây, khi bật **Ký hiệu LaTeX** trong LibreOffice Writer, gõ `ab \alpha` rồi bấm Space vẫn giữ nguyên lệnh `\alpha`. Khi bấm Space sau `ab`, Writer tự viết hoa thành `Ab` và báo lại nội dung trước khi chèn dấu cách, khiến Ngó Sen tưởng dấu `\` nằm giữa một chữ. Nay gõ như trên ra `Ab α`, còn `$\leq$` ra `≤`. Đã test trên Ubuntu 24.04 GNOME (X11) với LibreOffice 24.2, đổi được 4/4 lệnh (trước đây 0/4). Chưa test trên KDE hay Wayland. (#1480)

## [1.18.0-1] — 17/12/2026
Biểu tượng khay có chấm cam khi gõ tiếng Việt bằng bảng mã cũ (#1462). Thêm Ký hiệu LaTeX bật theo từng app và bốn chữ viết tắt khi chat (#1449, #1451, #1445, #1452). Cửa sổ cài đặt có logo mới, trang Chế độ gom các phím tắt và mục bật theo app, còn menu chế độ đưa Gõ Sen, Gạch chân và Tắt lên đầu. Hai nhóm trong trang Chế độ xếp lại được bằng bàn phím (#1458, #1456, #1459, #1461). Tự viết hoa bật sẵn khi mới cài và giữ nguyên lệnh trong terminal (#1453). Gõ tắt có ký hiệu dùng lại được sau Space hoặc Enter trong một số app, và nút đặt phím trên Qt hiện đủ lời nhắc (#1465, #1463). Sửa chữ gõ sai giữ thêm tên và chữ chat, giữ chữ vừa hoàn tác, xử lý đúng chữ thiếu dấu khi tắt Đoán dấu và giữ tên riêng như `cô An` (#1457, #1446, #1441, #1437, #1431). Sửa lỗi Backspace sau Space khi dùng Gạch chân trong LibreOffice Writer và Firefox trên GNOME (IBus), cùng lỗi mất dấu khi LibreOffice Calc hiện gợi ý Nhập tự động (#1450, #1447, #1439). Firefox ESR trên X11 không còn làm Ngó Sen ngừng thêm dấu sau vài chữ (#1467).
Tải ở [ngosen-1.18.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.18.0-1).

### Thêm

- Khi gõ tiếng Việt bằng bảng mã cũ như TCVN3, VNI, biểu tượng Ngó Sen trên khay có thêm một chấm cam nhỏ ở góc dưới
  bên phải, giống bản Windows. Ai quên đổi lại bảng mã sẽ thấy ngay trước khi gõ chữ lỗi vào Zalo hay Facebook. Khay
  hiện biểu tượng thường ở chế độ tiếng Anh và với bảng mã Unicode tổ hợp. Nếu đã chọn ảnh biểu tượng riêng, khay
  hiện ảnh đó. (#1462)
- Thêm **Ký hiệu LaTeX**, bật riêng cho từng app trong menu `` ` `` (bấm phím `` ` `` rồi bấm `l`), tắt sẵn để giữ nguyên `\alpha` trong app dùng để viết mã LaTeX. Khi bật, gõ `\alpha` rồi bấm Space ra `α`, `$\leq$` ra `≤`, `\mathcal{H}` ra `ℋ`, `\tilde{G}` ra `G̃`, có phân biệt hoa thường (`\Gamma` ra `Γ`), và chỉ đổi ở ô mà Ngó Sen đọc được chữ (phần lớn app), còn terminal và ô mật khẩu giữ nguyên chữ gõ. Trong cửa sổ cài đặt, trang **Theo từng app** liệt kê app đã bật và trang **Có gì mới & mẹo** có mục này (mới thử trên lõi gõ và bằng test tự động, chưa thử trong app thật). (Lõi #1449, menu #1451, đề xuất ở #1445)
- Bung chữ viết tắt khi chat có thêm 4 chữ: onl (online), đh (đại học, gõ ddh bằng Telex), ktx (ký túc xá) và stk (số
  tài khoản). Các chữ này chỉ bung khi bật tính năng, còn ĐH viết hoa luôn giữ nguyên. (#1452)

### Thay đổi

- Bàn phím Android sửa được nhiều chữ gõ trượt sang phím bên cạnh hơn, kể cả khi chữ gõ ra vẫn là chữ có thật. Ví dụ "vậy thù có" nay thành "vậy thì có" khi ngón chạm lệch về phía phím i, không cần chạm sát mép như trước. Trên bộ chạm giả lập khoảng 200.000 chữ, số chữ gõ trượt được sửa tăng khoảng một phần tư (461 lên 573), còn số chữ đúng bị đổi nhầm tăng từ 2 lên 3. Bản máy tính không đổi vì không gửi vị trí chạm. (#1470)
- Logo của cửa sổ cài đặt (và trong menu ứng dụng) nay giống icon màu trên khay: chữ V gọn, hai đầu ngó ửng hồng nhẹ, thay cho logo chi tiết cũ có vân và rễ. (#1458)
- Menu chế độ (mở bằng phím `` ` ``) nay luôn xếp ba chế độ gõ Sen, Preedit và OFF lên đầu, rồi mới đến các mục bật thêm theo từng app gồm Emoji, Gợi ý chữ, Teen code, Vim mode và Ký hiệu LaTeX. Trước đây OFF mặc định nằm giữa Teen code và Vim mode, nay đứng thứ ba, sau Sen và Preedit. Trong cửa sổ cài đặt (trang Chế độ, tab Chế độ), chỉ kéo thả được trong cùng nhóm. Ngó Sen giữ nguyên mọi cài đặt, kể cả thứ tự đã chọn trong từng nhóm. (#1456)
- Trong cửa sổ cài đặt, trang Chế độ thay chỗ trang Theo từng app ở cột bên trái. Tab Chế độ có mục Phím tắt menu chế độ gõ và Phím chuyển sang cách gõ kế tiếp (trước đây là Phím tắt chuyển nhanh chế độ). Bên dưới là hai danh sách, Cách gõ (Gõ Sen, Gạch chân, Tắt) và Bật thêm theo app (Gợi ý emoji, Gợi ý chữ, Teencode, Vim mode, Ký hiệu LaTeX). Mỗi mục trong Bật thêm theo app cho biết app nào đã bật mục đó. Nếu một mục vắng trong menu `` ` `` vì tuỳ chọn tương ứng đang tắt, mục đó ghi rõ tên tuỳ chọn và có nút Mở cài đặt. Theo từng app nay là tab thứ hai của trang này. Mới kiểm tra bằng test tự động và ảnh chụp màn hình, chưa thử trên desktop thật. (#1459)
- Trong cửa sổ cài đặt, ở tab Chế độ của trang Chế độ, hai danh sách Cách gõ và Bật thêm theo app nay xếp lại được bằng bàn phím. Khi focus ở ô bật/tắt hoặc nút đặt phím của một chế độ, bấm Alt+↑ hoặc Alt+↓ để dời chế độ đó một vị trí trong cùng danh sách. Focus vẫn ở ô hoặc nút đó. Trong cửa sổ GTK, bấm chuột phải hoặc bấm phím Menu trên một hàng sẽ hiện hai mục “Lên trên” và “Xuống dưới”. Trước đây chỉ kéo thả được bằng chuột. Mới kiểm tra bằng test tự động, chưa thử trên desktop thật. (#1461)
- Tuỳ chọn **Tự viết hoa đầu câu và đầu dòng** nay bật sẵn khi mới cài Ngó Sen. Ngó Sen viết hoa chữ đầu ô trống, chữ đầu sau Enter và chữ đầu sau dấu `.`, `!` hoặc `?` có dấu cách theo sau. Ai đang dùng Ngó Sen thì vẫn giữ thiết lập cũ (chưa từng bật thì vẫn tắt). Có thể tắt tạm bằng mục **Tự viết hoa** trong menu khay. (#1453)

### Sửa

- Khi bật **Tự viết hoa đầu câu và đầu dòng**, Ngó Sen từng viết hoa lệnh gõ trong terminal sau Enter hoặc sau dấu chấm và dấu cách. Gõ `ls`, bấm Enter rồi gõ `cd` thì ra `Cd`, khiến lệnh không chạy. Nay Ngó Sen giữ nguyên chữ gõ trong terminal. Chỉ mới thử trên lõi gõ với app giả lập GNOME Terminal, Konsole và kitty, chưa thử trên máy thật. (#1453)
- Trước đây, gõ vài chữ có dấu trong Firefox ESR trên X11 có thể làm Ngó Sen ngừng thêm dấu (`tooi` vẫn ra `tooi`),
  hoặc chuyển sang xoá bằng Backspace trong cả Firefox. Chuyển sang tiếng Anh rồi quay lại cũng không hết lỗi, phải
  khởi động lại fcitx5. Sau khi xoá, Firefox tạm ngừng báo nội dung ô và chỉ gửi lại cùng phím kế tiếp. Ba lần báo trễ
  liên tiếp khiến Ngó Sen tưởng Firefox không trả lời, dù cả ba lần đều xoá đúng. Nay gõ `tooi` vẫn ra `tôi` khi Firefox
  báo trễ. Báo trễ chỉ ảnh hưởng đến cách xoá trong ô đang gõ. Sang ô khác, Ngó Sen lại thay chữ tại chỗ. Nếu Firefox
  thực sự bỏ sót một lần xoá, Ngó Sen vẫn dùng Backspace trong cả Firefox. Đã chạy test lõi gõ, có phát lại ca người
  dùng báo. Chưa thử bản sửa trên Firefox thật. (#1467)
- Trước đây, ở bản 1.17.1, Ngó Sen giữ nguyên chữ bạn gõ khi dùng gõ tắt có ký hiệu (như `g.h` ra `GitHub` hay `>=` ra
  `≥`) trong các app không cho Ngó Sen đọc chữ trong ô, như VS Code, teams-for-linux, Sublime Text và Zed (người dùng
  báo ở #1397). Nay trong các app đó, Ngó Sen thay chữ khi bạn gõ tắt có ký hiệu ngay sau Space hoặc Enter vừa bấm
  trong cùng ô, rồi bấm Space. Ngó Sen vẫn giữ nguyên chữ bạn gõ ở đầu ô, ngay sau Backspace hoặc Tab, hay khi bạn vừa
  bấm chuột hoặc chuyển ô. Nếu con trỏ dời chỗ mà Ngó Sen không nhận được phím hay cú bấm chuột làm nó di chuyển, lần
  bấm Space sau đó có thể xoá nhầm vài chữ ở chỗ mới, giống khi Ngó Sen sửa dấu trong các app này. Khi sửa tệp code
  trong app như VS Code, nếu editor chèn gợi ý đang hiện lúc bạn gõ dấu chấm trong chữ gõ tắt như `g.h`, lần bấm Space
  sau đó có thể xoá mất một hai chữ cuối của gợi ý (như `getComputedStyle` thành `getComputedStylGitHub`), còn gõ tắt
  toàn ký hiệu như `>=` vẫn bung bình thường. Nếu gặp, bạn báo lại nhé. (#1465)
- Trước đây, lỗi chỉ xảy ra ở cửa sổ cài đặt Qt khi bấm nút đặt phím cho một chế độ gõ. Nút quá hẹp nên dòng “[ Nhấn phím... ]” bị cắt mất một phần. Nay nút tự rộng ra để hiện đủ lời nhắc theo ngôn ngữ đang dùng. (#1463)
- Trước đây, khi bật Sửa chữ gõ sai ở mức Mạnh tay hoặc Thận trọng, Ngó Sen có thể đổi cả tên phần mềm gõ đúng thành
  chữ Việt, như `ngosen` ra `ngón`, `ibus` ra `búi`, `kde` ra `ke`, và đổi tiếng cười `kk` khi chat thành `k`. Lỗi này
  thấy rõ nhất trên bàn phím Android. Nay Ngó Sen giữ nguyên thêm 53 tên phần mềm, hãng và giấy tờ hay gõ (như `zalo`,
  `viettel`, `cccd`, `bhxh`, `unikey`, `ibus`, `fcitx`, `kde`, `flatpak`, `kiotviet`) và chữ chat `kk`. Gõ trượt đúng
  các phím ấy thì không còn được sửa thành chữ Việt, như `ibus` khi định gõ `búi`. Chữ gõ lỗi ngoài danh sách vẫn được
  sửa, như `phmi` ra `phim`. Đã thử trên lõi gõ, cả đường gõ máy tính và bàn phím Android. (#1457)
- Trước đây, khi bật Sửa chữ gõ sai, Ngó Sen có thể đổi cả chữ bạn gõ đúng khi chat, như `ddm` ra `đem`, `vcl` ra
  `vl`, `miaj` ra `mại`. Lỗi này đã có trước khi sửa rộng thành mặc định ở bản 1.17.1 (#1421). Nay Ngó Sen giữ nguyên
  chữ chat trong danh sách, kể cả khi bật Đoán dấu, nên ba chữ trên lần lượt ra `đm`, `vcl` và `mịa`. Chữ gõ lỗi ngoài
  danh sách vẫn được sửa, như `xem phmi` ra `xem phim`. Khi bật Bung chữ viết tắt khi chat ở trang Gõ tắt, `nta` vẫn
  ra `người ta`; khi tắt thì giữ `nta`. Đã thử trên lõi gõ và app giả lập. (#1446)
- Trước đây, từ bản 1.17.1 (#1417), khi dùng chế độ Gạch chân (Preedit) của bản IBus trên GNOME, bấm Backspace ngay sau
  Space trong LibreOffice Writer chỉ xoá dấu cách. Gõ `chao`, bấm Space rồi Backspace và gõ `f` ra `chaof`. Ở bản 1.9.0,
  gõ `go go`, bấm Space rồi Backspace có thể ra `gogo`. Writer gõ xong một chữ không gửi lại văn bản, nên GNOME dùng
  bản cũ còn thiếu dấu cách để xoá và Writer xoá thừa một ký tự. Nay Ngó Sen yêu cầu xoá đúng số ký tự theo bản cũ đó.
  Bấm Backspace ngay sau Space đưa chữ về có gạch chân để sửa, kể cả chữ đầu dòng, và giữ nguyên phần văn bản phía
  trước. Gõ như trên ra `chào`. Đã thử trên máy ảo Ubuntu 26.04 (GNOME 50) với `go`, `xin chao`, `go go` và
  `xin dduowngf` (gõ thêm `s` sau Backspace ra `xin đướng`), mỗi trường hợp 3 lần: Writer đưa về 12/12 chữ; bản 1.9.1
  đưa về 0/6 với `go` và `xin chao`. (#1450)
- Trước đây, từ bản 1.17.1 (#1417), khi dùng chế độ Gạch chân (Preedit) của bản IBus trên GNOME, bấm Backspace ngay sau
  Space trong Firefox chỉ xoá dấu cách. Gõ `chao`, bấm Space rồi Backspace và gõ `f` ra `chaof`. Lỗi xảy ra với mọi chữ
  trong ô Firefox vừa xoá hết nội dung. GNOME dùng bản văn bản gần nhất app gửi để xoá, còn Firefox gõ xong một chữ
  chỉ gửi lại văn bản khi được hỏi, nên bản 1.17.1 bỏ qua bước đưa chữ về để tránh xoá nhầm. Nay sau mỗi chữ, Ngó Sen
  hỏi lại văn bản từ Firefox. Bấm Backspace ngay sau Space đưa chữ về có gạch chân để sửa, nên gõ như trên ra `chào`.
  Đã thử trên máy ảo Ubuntu 26.04 (GNOME 50), Firefox đưa về 6/6 chữ (trước đó 0/6). LibreOffice Writer bỏ qua yêu cầu
  gửi lại văn bản nên lỗi đưa chữ về vẫn còn. (#1447)
- Trước đây, từ bản 1.17.1, Sửa chữ gõ sai mặc định sửa rộng hơn nên vẫn sửa chữ bạn gõ tiếp sau khi bấm Backspace để
  hoàn tác. Chẳng hạn, gõ `truowc`, bấm Space rồi gõ `s`, Ngó Sen dời `s` về chữ trước để ra `trước`. Bấm Backspace
  ngay lúc đó trả `s` về sau Space và khôi phục `truowc`, nhưng gõ tiếp `ddi` lại ra `truowc đi`. Nay gõ như vậy ra
  `truowc sddi`. Ngó Sen giữ nguyên chữ bắt đầu bằng phím vừa trả về và sửa chữ kế tiếp như thường. Đã thử trên lõi gõ
  và app giả lập. (#1441)
- Trước đây, từ bản 1.17.1, Sửa chữ gõ sai mặc định sửa rộng hơn (#1421). Khi bấm Space sau một chữ chỉ thiếu dấu
  thanh như `hieeu` (`hiêu`), Ngó Sen tự đoán dấu dù đã tắt Đoán dấu. Gõ `hieeu rooi` ra `hiệu rooi`. Nếu bấm phím dấu
  hỏi `r` trượt sang sau Space, `hieeu rooif` ra `hiệu rồi` thay vì `hiểu rồi`. Nay khi tắt Đoán dấu, Sửa chữ gõ sai
  chỉ sửa lỗi gõ và giữ nguyên chữ chỉ thiếu dấu thanh. Phím dấu bấm trượt sau Space vẫn thêm dấu cho chữ trước, nên
  `hieeu rooif` lại ra `hiểu rồi`. Đã thử trên lõi gõ và app giả lập. (#1437)
- Trước đây, từ bản 1.17.0, khi bật Sửa chữ gõ sai, gõ `cooAn` rồi bấm Space ra `cốn` thay vì `cô An` như bản 1.16.0.
  Ở ô mà Ngó Sen xoá được chữ bằng Backspace, Ngó Sen coi chữ `A` là phím dấu bấm trượt vì `a` nằm cạnh `s`. Nay chữ
  hoa đứng ngay sau chữ thường, mở đầu một chữ tách riêng được, được coi là đầu tên riêng, không đoán là phím dấu
  nữa; `tooAt` vẫn ra `tốt`, `hUOWANG` (bật Caps Lock sau chữ đầu) vẫn ra `hƯỚNG`. Chỉ mới thử trên lõi gõ. (#1431)
- Trước đây, khi Nhập tự động (menu Công cụ) trong LibreOffice Calc gợi ý từ trong cột, ví dụ A1 có `Total` và bạn gõ
  `Too` ở A2, kết quả là `Too` hoặc `Toô` thay vì `Tô`, và sau đó mọi từ gõ trong Calc đều mất dấu. LibreOffice chỉ báo
  cho bộ gõ phần gợi ý đang được chọn. Nay Ngó Sen xoá phần gợi ý trước rồi sửa từ đã gõ. Đã thử trên Calc với KDE
  Plasma (Wayland) và GNOME (Wayland), chưa thử trên Writer. (#1439)

## [1.17.1-1] — 16/12/2026
Cửa sổ cài đặt gọn hơn ở các mục Sửa chữ gõ sai, Gõ chữ, Emoji và Đoán chữ (#1421, #1426, #1427, #1428). Tắt Đoán dấu vẫn dùng được Cứu chữ và gợi ý ca dao khi bật Sửa chữ gõ sai hoặc Học từ chữ bạn gõ (#1420). Gợi ý chữ hiểu cả chữ gõ không dấu và chạy được khi chỉ bật Học từ chữ bạn gõ (#1425, #1413). Sửa hai lỗi từ bản 1.17.0 khiến `bowvow` mất chữ và `huowang` bị sửa cả ở nơi Đoán dấu không chạy (#1423, #1430). Dấu cách xử lý nhanh hơn sau chữ lạ, Telex giữ đủ chữ cái trong các từ tiếng Anh như `cassis`, và Gõ tắt nhận thêm phím trộn chữ, số với ký hiệu (#1424, #1392, #1398, #1401, #1411, #1412). Sửa lỗi Gõ tắt khi thêm mục bằng Enter trên Qt, chọn gợi ý của app, gõ lại sau Backspace hoặc gõ cạnh dấu ngoặc tự đóng (#1415, #1407, #1405, #1409). Sửa lỗi Backspace trong preedit trên GNOME và lỗi sửa dấu trong Gõ Sen với herdr-app trên Hyprland, rusty-teams và Zed trên X11 (#1417, #1419, #1418).
Tải ở [ngosen-1.17.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.17.1-1).

### Thay đổi

- Khi tắt Đoán dấu, Gợi ý chữ hiểu các chữ phía trước gõ không dấu như có dấu, nên gợi ý không kém đi: `toi di`
  rồi `h` gợi `học`, gõ `mot con sau lam` thì ô đưa `rầu nồi canh`. Chữ đã gõ trên màn hình giữ nguyên. Không cần
  bật thêm gì. (#1425)
- Trang Emoji bỏ hai mục **Phím chọn emoji** và **Số emoji hiện ra**: `;` chọn emoji đầu, Tab chọn emoji thứ hai,
  phím số chọn các emoji sau, mỗi từ hiện tối đa năm emoji. Cách bấm Tab rồi bấm số không còn. Gõ VNI thì phím số
  dùng để bỏ dấu nên không chọn emoji; `;` và Tab vẫn chọn được hai emoji đầu, các emoji sau bấm chuột trong danh
  sách. (#1427)
- Trang **Đoán chữ** bớt hai lựa chọn: chữ bạn trả về hai lần thì từ đó giữ nguyên như đã gõ, không còn
  chọn số lần; **Gợi ý cụm chữ** thành ô bật/tắt (bật sẵn, gợi cụm 2 chữ). Ai đã tắt gợi ý cụm thì vẫn
  tắt. (#1428)
- Trang Gõ chữ gọn hơn: hai công tắc viết hoa gộp thành **Tự viết hoa đầu câu và đầu dòng**, viết hoa cả sau `. ! ?`,
  Enter lẫn chữ đầu ô trống hay đầu dòng. Trên menu khay, Tự viết hoa thành một ô bật tắt thay cho menu con hai ô. Ai
  đang bật riêng viết hoa đầu văn bản thì sau khi cập nhật vẫn được viết hoa. Mục **Vẫn gõ dd ra đ khi tự khôi phục**
  đã bỏ: Tự khôi phục luôn giữ `đ` như mặc định trước đây. (#1426)
- Sửa chữ gõ sai nay chỉ còn một công tắc bật hoặc tắt. Mục **Sửa mạnh tay đến đâu** và công tắc thử nghiệm
  Sửa rộng đã bỏ: khi bật, Ngó Sen luôn sửa ở mức mạnh nhất, kể cả chữ thừa một phím cạnh bên (`tooi chweir` ra
  `tôi chửi`) và, với Telex, chữ gõ lệch hai ba phím (`ngay rhyws` ra `ngay thứ`). Mức đã chọn trước đây không còn
  tác dụng. Đo trên 113 chữ tiếng Anh, chữ kỹ thuật và tên app gõ sau `xem` trong ô giả lập, chữ bị đổi nhầm thêm
  chỉ có `env` thành `ven`; ở đa số app, bấm Backspace ngay sau dấu cách để lấy lại. (#1421)
- Khi bật Đoán dấu và tắt Sửa chữ gõ sai, bấm Space sau chữ như `vscode` hay `shopee` nay nhanh hơn. Trước đây,
  Ngó Sen thử đảo chỗ các phím trong chữ để tìm chữ bạn định gõ, rồi bỏ kết quả vì Sửa chữ gõ sai đang tắt. Nay bỏ
  qua bước đó. Đo trên lõi gõ (bản build release, lấy trung vị của 5 lần chạy), thời gian xử lý Space sau `vscode`
  giảm từ 1,8 ms xuống 0,016 ms, sau `shopee` từ 2,0 ms xuống 0,026 ms. Khi bật Sửa chữ gõ sai, Ngó Sen vẫn xử lý
  như trước. Chữ nào cũng ra như cũ. (#1424)
- Bấm dấu cách sau chữ lạ như tên lệnh hay tên miền nay nhanh hơn. Sửa chữ gõ sai đã bỏ bớt bước thừa khi thử gõ lại
  chữ vừa gõ theo từng phím có thể đã bấm trượt (khoảng một trăm cách) để tìm chữ bạn định gõ. Đo riêng trên lõi gõ,
  thời gian xử lý dấu cách sau `vscode` giảm từ 5,8 ms xuống 2,1 ms, sau `localhost` từ 7,8 ms xuống 5,5 ms và sau chữ
  gõ sai `phmi` từ 1,7 ms xuống 0,7 ms. Chữ Việt và chữ tiếng Anh thông dụng gõ đúng vẫn nhanh như trước.
  Chữ nào cũng ra như cũ. (#1392)
- Khi bật Sửa chữ gõ sai, bấm dấu cách sau chữ chưa có trong từ điển như tên lệnh, tên miền hay chữ tiếng Anh dài nay
  nhanh hơn nếu bạn ngừng gõ một lúc. Trước đây, Ngó Sen mất vài ms lúc bạn bấm dấu cách để thử gõ lại chữ theo từng
  phím có thể đã bấm trượt. Nay Ngó Sen thử dần từng lượt ngắn, bắt đầu 30 ms sau phím cuối; phần chưa thử kịp thì
  dấu cách làm nốt như trước. Đo trên lõi gõ với app giả lập, dấu cách sau khi ngừng gõ 200 ms so với gõ liền: sau
  `hypostatizes` 0,33 ms thay vì 16,2 ms, sau `localhost` 0,40 ms thay vì 6,1 ms. Chưa đo trong app thật. Chữ nào cũng
  ra như cũ. (#1398)
- Gợi ý chữ và gợi ý cụm từ nay dùng được cả khi tắt Đoán dấu lẫn Sửa chữ gõ sai, miễn là đang bật Học từ chữ bạn gõ
  (mặc định bật). Trước đây tắt hai mục đó thì mục Gợi ý chữ biến khỏi menu, dù Ngó Sen vẫn đang học chữ bạn gõ.
  (#1413)
- Nay có thể đặt phím gõ tắt trộn ký hiệu với chữ không dấu và số, như `g.h` (ra `GitHub`), `l.a` (ra `L.A`) hay
  `c/o`. Gõ ở đầu chữ rồi bấm Space. Như gõ tắt bằng ký hiệu, cụm đó chỉ đổi ở app mà Ngó Sen đọc được chữ trong ô.
  Trong terminal và ô mật khẩu, cụm đó vẫn giữ nguyên như bạn gõ. Gõ bằng chữ hoa thì chữ bung ra cũng viết hoa như
  gõ tắt thường (`G.H` ra `GITHUB`). Cụm có chữ bị Telex đổi khi gõ, như `dd` thành `đ`, thì không đổi thành gõ tắt.
  Nếu phần chữ trước ký hiệu cũng là một gõ tắt (như `g`), gõ tắt đó đổi trước nên `g.h` không ra. (#1411, #1412)

### Sửa

- Trước đây, từ bản 1.17.0, dù đã tắt Sửa chữ gõ sai, gõ `huowang` rồi bấm Space vẫn ra `hướng` thay vì `huơ ang`
  như bản 1.16.0. Ở ô mà Ngó Sen xoá được chữ bằng Backspace, Ngó Sen vẫn coi phím cạnh phím dấu thanh là phím dấu
  bấm trượt và sửa chữ, kể cả ở nơi Đoán dấu không chạy. Nay Ngó Sen chỉ sửa theo cách này ở nơi Đoán dấu sửa chữ
  gõ sai. Chỉ mới thử trên lõi gõ và app giả lập. (#1430)
- Tắt Đoán dấu nay chỉ tắt việc tự thêm dấu khi gõ. Cứu chữ vẫn gợi ý dấu cho chữ gõ không dấu (`di hoc` →
  `đi học`, bấm Enter để nhận), và công tắc Biết ca dao, tục ngữ và thơ xưa vẫn hiện, miễn là bật Sửa chữ gõ sai
  hoặc Học từ chữ bạn gõ (cả hai bật sẵn). Khi tắt Đoán dấu, ô gợi ý đưa phần còn lại của câu ca dao gõ có dấu.
  Trong terminal, Cứu chữ không gợi ý dấu trừ khi bật Đoán cả trong terminal. (#1420)
- Trước đây, từ bản 1.17.0, ở ô mà Ngó Sen xoá được chữ bằng Backspace, gõ `bowvow` rồi bấm Space thì ra `bờ` thay vì
  `bơ vơ`, còn `cowmno` ra `cộm` thay vì `cơm no`. Cả hai đều mất hai chữ cái. Bản 1.17.0 bắt đầu coi phím cạnh phím dấu
  thanh (`v` cạnh `f`, `n` cạnh `j`) là phím dấu bấm trượt nếu sửa như vậy ra được một chữ, như `huowang` ra `hướng`.
  Trong hai trường hợp trên, phím `o` gõ sau không thêm chữ cái mà đổi dấu đã có trên nguyên âm (`ơ` thành `ô`) nên chữ
  cái biến mất. Nay Ngó Sen chỉ sửa theo cách đó khi mỗi phím gõ sau đều thêm một chữ cái và không đổi chữ đã có, nên
  `bowvow` lại ra `bơ vơ`, `taamtw` ra `tâm tư` và `ddovo` ra `đo vo`. `huowang` vẫn ra `hướng`. Đổi lại, khi một phím
  gõ sau chỉ thêm hay đổi dấu, như `buwdowc` (ý là `bước`) hay `ddaeta` (ý là `đất`), Ngó Sen không sửa nữa mà xử lý như
  bản 1.16.0, vì từ dãy phím không biết được phím đó là dấu hay chữ mới. Đã thử trên lõi gõ, chưa thử trong app. (#1423)
- Trước đây, ở chế độ Gõ Sen trong app herdr-app trên Hyprland, mỗi lần sửa dấu bạn phải chờ khoảng nửa giây.
  Bạn gõ gì thì app cũng báo lại cùng một mẩu link có sẵn lúc vào ô, nên Ngó Sen chờ chữ mới mãi không thấy. Gõ
  nhanh trong lúc chờ, `dduowjc` có thể ra `dduowjc` thay vì `được`, vì Ngó Sen thấy chữ `d` sau con trỏ trong
  đoạn chữ cũ và tưởng bạn vừa bấm chuột lùi về trước chữ. Nay sau hai lần app báo lại y nguyên đoạn cũ dù Ngó
  Sen đã gõ chữ ra, Ngó Sen coi ô đó như ô không báo chữ: thôi chờ, xoá bằng Backspace rồi đợi khoảng 40 ms, và
  không coi đoạn chữ cũ là dấu hiệu bấm chuột. Vì vậy một hai lần sửa dấu đầu trong ô vẫn khựng, và gõ rất nhanh
  ở chữ thứ hai trong ô vẫn có thể ra chữ thô. Nếu app báo đoạn chữ khác, Ngó Sen trở lại cách xử lý bình thường.
  Vào lại ô thì đếm lại từ đầu. Đã kiểm tra trên lõi gõ với app giả lập luôn báo cùng một đoạn chữ, chưa thử
  trong herdr-app. (#1419)
- Ở kiểu gõ Gạch chân (preedit) trên GNOME (IBus), bấm Backspace ngay sau dấu cách từng làm `go ` thành `go go`
  ở đầu ô trống trong Firefox và LibreOffice Writer. Giữa dòng trong Writer, `go go ` có thể thành `gogo` rồi dính
  vào chữ gõ tiếp. GNOME Shell xoá theo nội dung app gửi lần cuối, có thể là nội dung cũ. Nay Ngó Sen chỉ mở lại chữ
  dưới dạng gạch chân khi nội dung đó khớp với chữ vừa gõ. Nếu app chưa báo kịp, Backspace chỉ xoá dấu cách.
  Đã thử cả hai app trên Ubuntu 26.04 (GNOME 50.1). (#1417)
- Trước đây, ở trang Gõ tắt trong cửa sổ cài đặt Qt (KDE), bấm Enter trong ô Từ đầy đủ vẫn thêm được
  những phím gõ tắt mà nút Thêm từ chối, như `g:h`, `đ.t` hoặc phím bắt đầu bằng `#`. Xuất danh sách ra tệp rồi
  nhập lại thì mục `g:h` → `GitHub` thành `g` → `h:GitHub`. Nay Enter kiểm tra phím gõ tắt giống nút Thêm, như
  bản GTK (GNOME) trước giờ. (#1415)
- Trước đây, gõ `g` trên thanh địa chỉ Helium thì trình duyệt tự điền `github.com` và bôi đen `ithub.com`.
  Khi bạn bấm Enter để mở GitHub, Ngó Sen bung `g` thành `giờ`, khiến Helium tìm chữ `giờ` (#1404).
  Nay nếu Ngó Sen đọc được chữ trong ô và app bôi đen gợi ý ngay sau chữ vừa gõ, bấm Enter sẽ giữ nguyên chữ
  và chọn gợi ý. Ở ô không có gợi ý như ô chat, bấm Enter vẫn bung gõ tắt như trước. (#1407)
- Trước đây, nhiều chữ tiếng Anh trong danh sách giữ nguyên mất một chữ cái khi bấm dấu cách (`cassis` ra `casis`,
  `ruffianisms` ra `rufianisms`), vì Telex hiểu phím dấu `s`, `r` hay `f` gõ lần hai trong chữ là bỏ dấu.
  Nay khoảng 1.200 chữ trong danh sách cũng được giữ nguyên như `boss` và `class` trước giờ.
  Gõ `iss` nay ra `iss` (trước đây ra `is`). Muốn gõ `is`, gõ `i`, chạm nhanh `Ctrl` rồi gõ `s`; `us` cũng gõ
  theo cách đó. Phím thêm dấu thanh vẫn như cũ, gõ `bas` vẫn ra `bá`. Khi bật Sửa chữ gõ sai, vài chữ hiếm như
  `coss` vẫn có thể bị sửa thành chữ Việt (`có`). (#1401)
- Trước đây, gõ tắt bằng ký hiệu như `>=` ra `≥`, nhưng xoá `≥` bằng Backspace rồi gõ lại `>=` và bấm dấu cách
  thì vẫn ra `>=`; ô vừa xoá trắng bằng Backspace cũng vậy. Nay gõ lại sau Backspace thì ra `≥` như lần đầu, nếu app
  kịp báo chữ trong ô sau mỗi phím. Như trước, ký hiệu chỉ đổi khi đứng đầu chữ, ở app Ngó Sen đọc được chữ trong
  ô. (#1405)
- Trước đây, khi gõ tắt bằng ký hiệu có dấu `)` ở cuối (như `:)` ra emoji) trong cặp ngoặc do app như Kate hay
  VS Code tự thêm, phím `)` có thể chỉ đưa con trỏ qua dấu `)` có sẵn. Bấm dấu cách lúc đó, Ngó Sen đổi gõ tắt
  và xoá luôn dấu ngoặc ấy. Nay nếu app báo có dấu ngoặc đóng hay dấu nháy ngay sau con trỏ, gõ đúng dấu đó thì
  gõ tắt giữ nguyên như đã gõ, không mất chữ nào. (#1409)
- Trước đây, khi dùng Gõ Sen trong rusty-teams và Zed trên X11, mỗi lần thêm dấu, chữ cũ biến mất trước rồi chữ
  có dấu mới hiện, nên thấy chậm và chớp (#1406). Preedit vẫn bình thường. Nay Ngó Sen gửi lệnh xoá và chữ mới
  cùng lúc để hai app chỉ vẽ một lần. Chữ có dấu hiện nhanh ngang phím thường, hầu như hết chớp. Đo trên máy ảo
  Ubuntu 24.04 (X11, vẽ bằng CPU nên chậm hơn máy thật), chữ có dấu trong ô chat rusty-teams hiện sau 98–127 ms
  thay vì 154–192 ms. Màn hình chỉ đổi một lần ở 13/14 phím dấu trong rusty-teams và 14/14 trong Zed. Trên Wayland,
  hai app này không đổi. (#1418)

## [1.17.0-1] — 14/12/2026
Sửa chữ gõ sai đưa dấu cách về đúng chỗ khi bấm sớm hoặc trễ một phím lúc gõ Telex, như `truowc sddi` ra `trước đi` và `lamfv ieecj` ra `làm việc` (#1363, #1365, #1368). Gõ tắt dùng được ký hiệu trên bàn phím, như `>=` ra `≥`, kể cả khi thêm từ tệp (#1384). Từ điển thêm 135 chữ hay gặp khi chat, như `gòi`, `chời` và `zậy` (#1376).
Tải ở [ngosen-1.17.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.17.0-1).

### Thêm

- Gõ tắt nay đặt được bằng ký hiệu trên bàn phím, như `>=` thành "≥", `+-` thành "±", `!=` thành "≠", cả khi thêm từ tệp. Gõ tắt ký hiệu đổi khi đứng đầu chữ và có dấu cách ngay sau, ở những app Ngó Sen đọc được chữ trong ô (hầu hết app); gõ `a>=b` liền chữ, gõ trong terminal hay ô mật khẩu vẫn giữ nguyên. ([#1384](https://github.com/ngosen/ngosen/pull/1384))
- Gõ `xinhj` ra "xịnh" ngay từ lần đầu, không còn trả về phím như trước khi chữ chat này vào từ điển. (#1377)
- Từ điển thêm 135 chữ hay gặp khi chat, trước đây gõ ra nguyên phím: kiểu nói (`gòi`, `chời`, `hèng`, `mềnh`,
  `ngừi`, `moá`), teencode (`zị`, `zậy`, `pạn`, `kím`) và vài chữ lóng (`sịp`, `zú`, `chừi`).
  ([#1376](https://github.com/ngosen/ngosen/pull/1376))
- Sửa chữ gõ sai sửa được dấu cách bấm lệch một phím khi gõ Telex: bấm cách sớm làm phím dấu lọt sang chữ sau
  (`truowc sddi` thành "trước đi", `nguoif wddi` thành "người đi"), bấm trễ làm phím đầu của chữ sau dính vào chữ
  trước (`lamfv ieecj` thành "làm việc"). Chữ đổi khi gõ xong chữ sau, và chỉ khi dời phím làm cả hai thành chữ; gõ
  không dấu như `biet sao` vẫn giữ nguyên. Bấm Backspace ngay sau đó thì cả hai chữ về như đã gõ. (#1363)
- Trên Wayland, phím dấu hoặc phụ âm cuối gõ ngay sau dấu cách giờ về chữ trước liền, không chờ chữ sau:
  `dduowc j` thành "được ". Phím mở đầu một chữ Viết tắt chat (s, c, m, n, t với bảng có sẵn) vẫn chờ chữ sau,
  X11 và GNOME cũng vậy. Bấm Backspace ngay sau đó thì phím về chỗ đã gõ. (#1365)
- Chữ trước dấu cách còn thiếu dấu mà chữ đầu của chữ sau là phím dấu hoặc phụ âm cuối thì cả hai chữ đều được:
  `hieeu rooif` thành "hiểu rồi", `truowc sao` thành "trước sao", không còn "hiểu ồi" hay "trước ao". (#1368)

### Thay đổi

- Công tắc **Học từ chữ bạn gõ** nay chạy riêng: tắt cả Đoán dấu lẫn Sửa chữ gõ sai thì Ngó Sen vẫn học chữ có
  dấu bạn gõ, chỉ không đổi chữ nào và không tự thay chữ đã học. Ai chưa từng nhận thông báo học chữ sẽ được báo
  một lần khi bắt đầu học; muốn thôi thì tắt công tắc này ở trang Đoán chữ. (#1375)

### Sửa

- Trên điện thoại, chạm hẳn vào phím bên cạnh phím định bấm, như `dudownc` (n thay cho j), nay đưa `được` lên
  thanh gợi ý thay vì không gợi ý gì; chữ vẫn không bị tự đổi.
- Chữ gõ phím dấu sớm mà bảng sửa lỗi lại coi là chữ có thật, như `cso`, nay được sửa thành `có` (cả `Cso` đầu câu
  thành `Có`); chữ tiếng Anh như `bro` và chữ viết hoa toàn bộ như `CSO` vẫn giữ nguyên.
- Trong Hylki trên GNOME (IBus), gõ `ddaafu` nay ra `đầu` ngay cả khi chữ ký bên dưới con trỏ có chữ `d`. (ngosen/ibus-ngosen#248)
- `ngosen-check`, `ngosen-save-log`, `ngosen-toggle` và cửa sổ cài đặt nay chạy bằng Python của hệ thống, không còn lỗi `No module named 'dbus'` khi máy có Python khác (như của Homebrew) đứng trước trong `PATH`. ([#1382](https://github.com/ngosen/ngosen/pull/1382))
- Gõ `duaanr` ra "duẩn" (như Lê Duẩn), không còn trả về phím vì từ điển thiếu chữ này. ([#1380](https://github.com/ngosen/ngosen/pull/1380))
- Chạm nhầm phím cạnh phím dấu giữa chữ, như `huowang` (a thay cho s), nay ra `hướng` thay vì tách thành `huơ ang`
  ([#1381](https://github.com/ngosen/ngosen/pull/1381)).
- Chữ từ điển chưa có mà lúc gõ vẫn hiện đủ dấu rồi trả về phím khi bấm cách, như `cụa`, `hơm`, nay cũng được đưa lên
  thanh gợi ý để chọn ([#1364](https://github.com/ngosen/ngosen/pull/1364)).
- Chữ đúng luật ghép vần mà từ điển chưa có, như `choét`, nay gõ được: ô chữ vẫn giữ `choets`, thanh gợi ý đưa ra
  `choét`; chọn một lần thì bàn phím nhớ và lần sau tự thêm dấu
  ([#1362](https://github.com/ngosen/ngosen/pull/1362)).
- Khi Đoán dấu không thêm dấu, chữ gõ lệch được sửa giữ lại dấu mà chính các phím gõ ra: `ueng` chạm sát `r` thành
  `ủng` (không còn ra `ung`), `khoong` gõ lệch thành `không` thay vì `khong`
  ([#1361](https://github.com/ngosen/ngosen/pull/1361)).
- Trên Android, chữ gõ chạm lệch sát phím bên cạnh được sửa cả khi phím khác cạnh đó cũng ra chữ: `Faan` với `f`
  chạm sát `d` thành `Dân`, không còn kẹt vì `Tân`, `Vân`
  ([#1358](https://github.com/ngosen/ngosen/pull/1358)).
- Trên Android, chữ gõ chạm lệch sang phím bên cạnh không còn bị tách làm hai khi bấm cách: `ngọy` với `y` chạm sát
  `t` thành `ngọt`, không thành `ngọ y`
  ([#1357](https://github.com/ngosen/ngosen/pull/1357)).
- README và trang Gợi ý chữ trong cửa sổ cài đặt ghi đúng là Gợi ý chữ chạy khi bật Đoán dấu hoặc Sửa chữ gõ sai,
  thay vì chỉ ghi "cần bật Đoán dấu". (#1353)
- Gõ Sen trong Firefox không còn làm hỏng chữ khi bấm dồn hai phím: ở khung trả lời của voz.vn, gõ `bieenr` nhanh
  từng ra `bển n` thay vì `biển`. Firefox có thể xoá chữ trước khi phím vừa gõ tới ô, nên Ngó Sen nay dùng Backspace
  thay vì xoá theo bản chữ Firefox báo trễ. (#1366)

## [1.16.0-1] — 13/12/2026
Thêm và lưu gõ tắt qua tệp dùng chung với Unikey, EVKey và ibus-bamboo (#1321), gộp chữ viết tắt khi chat vào bảng Gõ tắt (#1315), thêm 13 chữ viết tắt khi chat (#1316), giữ chữ hoa đã lưu khi gõ tắt bằng chữ thường (#1340), sửa chữ khi gõ dấu câu (#1322) và khôi phục gợi ý chữ khi tắt Đoán dấu nhưng vẫn bật Sửa chữ gõ sai (#1331).
Tải ở [ngosen-1.16.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.16.0-1).

### Thêm

- Bung chữ viết tắt khi chat có thêm 13 chữ: bth, bthg (bình thường), klq (không liên quan), lsao (làm sao), mqh
  (mối quan hệ), ntin (nhắn tin), nvay (như vậy), qhe (quan hệ), qtrong (quan trọng), sdung (sử dụng), vde
  (vấn đề), đky (đăng ký) và mxh (mạng xã hội). (#1316)
- Trang Gõ tắt có **Thêm từ tệp…** và **Lưu ra tệp…**: mang danh sách gõ tắt từ Unikey, EVKey hoặc ibus-bamboo
  sang (`ukmacro.txt`, `evkmacro.txt`), hoặc lưu ra tệp mà ba bộ gõ đó mở được. Chữ bạn đã có mà tệp ghi khác thì
  giữ nghĩa của bạn, trừ khi bạn chọn **Dùng nghĩa trong tệp**; **Hoàn tác** trả bảng về như trước. (#1321)
- Thử nghiệm: Sửa chữ gõ sai có thể sửa cả chữ có hai, ba phím gõ trượt sang phím bên cạnh như bàn phím điện thoại
  (`rhyws` → `thứ`, `ffuwowhgf` → `trường`, `cswsn` → `cắn`). Chỉ với kiểu gõ Telex. Mặc định tắt; bật ở công tắc
  "Sửa cả chữ trượt 2–3 phím" trong trang Đoán chữ. Ở phần lớn app, chữ bị sửa nhầm thì bấm Backspace ngay sau đó để
  lấy lại. (#1328, #1335, #1344)
- Lõi gõ có thể sửa chữ có thật do chạm lấn sang phím bên cạnh, dựa vào các chữ đứng trước (`tôi đàn` → `tôi đang`,
  `cây đàn` giữ nguyên). Dành cho bàn phím Android, mặc định tắt; bản Linux chưa dùng. (#1339)
- Khi chữ sau làm rõ chữ trước bị chạm lấn (`đàn nghe` → `đang nghe`), lõi gõ có thể **đề nghị** sửa chữ trước
  thay vì tự sửa; người dùng chạm vào đề nghị thì mới đổi. Dành cho bàn phím Android, mặc định tắt. (#1347)
- Từ README, bạn có thể mở `docs/ngosen.conf.example` để tra mọi khoá trong `~/.config/fcitx5/conf/ngosen.conf`,
  kèm giá trị mặc định và các giá trị có thể chọn. Tệp được sinh từ giá trị mặc định trong mã và có test báo lỗi
  nếu hai bên lệch nhau, nên nội dung luôn khớp với mã của bản đó. (#1343)

### Thay đổi

- Chữ viết tắt khi chat (`ko` → `không`) không còn tự thôi bung khi bạn trả lại bằng Backspace hai lần: Backspace
  ngay sau dấu cách vẫn lấy lại chữ đã gõ, nhưng lần sau chữ đó vẫn bung. Muốn một chữ giữ nguyên như gõ thì chọn
  trong trang Gõ tắt. Chữ đã bị giữ nguyên từ trước vẫn giữ, và **Quên hết** ở trang Đoán chữ không còn xoá danh
  sách này. (#1313)
- Trang Gõ tắt gộp chữ viết tắt khi chat có sẵn vào chung bảng với gõ tắt của bạn: cột **Bung** bật hoặc tắt từng
  chữ, cột **Nguồn** ghi "Của bạn" hay "Có sẵn", và bộ lọc **Hiện** chọn xem tất cả, chỉ chữ của bạn, chữ có sẵn
  hoặc chữ đang tắt. Gõ tắt của bạn trùng chữ có sẵn thì chữ có sẵn hiện mờ, vì gõ tắt của bạn được dùng. Nút "Xem
  danh sách" cũ được bỏ. (#1315)
- Bỏ trang lộ trình (`ROADMAP.md`); README không còn trỏ tới nó (#1314).
- Gõ tắt gõ bằng chữ thường giờ giữ nguyên chữ hoa bạn đã viết: `blackpink` ra `BLACKPINK`, `vn` ra `Việt Nam`
  (trước đây ra `blackpink`, `việt nam`). Gõ `Kg` vẫn ra `Khô gà`, `KG` vẫn ra `KHÔ GÀ`. (#1340)
- README hướng dẫn bạn sửa `~/.config/fcitx5/profile` để thêm Ngó Sen vào danh sách bộ gõ khi máy không có
  `fcitx5-configtool`, kèm profile mẫu. `TU-DUNG.md` ghi rõ bạn có thể build Ngó Sen mà không cần Qt hay GTK.
  Bạn chỉ cần cài thêm nếu muốn có cửa sổ cài đặt. (#1341)

### Sửa

- Chữ viết tắt chat `đky` đã chọn để nguyên trong Gõ tắt giờ gõ Telex `ddky` ra `đky`, thay vì trả về `ddky`. (#1334)
- Gợi ý chữ (`g` trong menu `` ` ``) chạy lại khi tắt Đoán dấu mà vẫn bật Sửa chữ gõ sai. Bản 1.15.3 tắt Đoán dấu
  khi nâng cấp, nên ai đang dùng gợi ý chữ bị mất nó mà không được báo. (#1331)
- Ở chế độ Gõ Sen, bung chữ viết tắt (`ko` → `không`) hoặc gõ tắt ngay trước Enter trong LibreOffice Calc không
  còn làm xuống hai ô. Trong game SDL trên X11, chữ viết tắt cần xoá chữ đã gõ thì không bung khi bấm Enter, để
  game vẫn nhận được Enter. (#1324)
- Gõ dấu câu như dấu chấm, dấu phẩy nay cũng bỏ phím thừa hoặc tách từ như Space (`đượcd,` → `được,`,
  `côngty.` → `công ty.`), trừ trong terminal và thanh địa chỉ; ở kiểu gõ Preedit, Enter cũng vậy.
  Backspace ngay sau dấu câu chỉ xoá dấu đó. (#1322)
- Ở kiểu gõ Gõ Sen, Enter cũng bỏ phím thừa hoặc tách từ (`đượcd` + Enter → `được`), trừ các app nhận chữ qua
  D-Bus hay IBus (phần lớn app trên GNOME), terminal, thanh địa chỉ và ô vừa nhảy focus khi đang sửa chữ. (#1327)
- Trên GNOME Wayland, gõ trong trình soạn thảo Froala trên Chrome xong rồi sang app khác, chế độ Sen không còn
  gạch chân mọi chữ ở app đó đến khi khởi động lại Ngó Sen. Trước đây trong Konsole, Ptyxis Backspace ngay sau
  dấu cách không mở lại chữ, và Writer mất một dấu cách. (#1318)

## [1.15.3-1] — 11/12/2026
Trên GNOME, lệnh cài và trang Kiểm tra máy không còn để app Qt và X11 kẹt IBus (#1291, #1294), gói cài không còn bắt cài Qt hay GTK cho cửa sổ cài đặt (#1296), Đoán dấu tắt sẵn, và khi bật thì ở đa số app không thêm dấu cho chữ không dấu bạn đã gõ qua (#1278, #1300), extension GNOME Shell của Ngó Sen giữ chữ đang gạch chân khi đổi cửa sổ trên GNOME 48 trở lên (#1286, #1302), ở chế độ preedit, Backspace ngay sau dấu cách mở lại chữ trong Firefox trên GNOME Wayland (#1293), Sửa chữ gõ sai để nguyên chữ tiếng Anh gõ đúng (#1281), và trang Đoán chữ cho tìm và quên từng chữ đã học (#1299).
Tải ở [ngosen-1.15.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.15.3-1).

### Thêm

- Gói cài không còn bắt cài Qt hay GTK cho cửa sổ cài đặt, chỉ gợi ý; cài bình thường vẫn có cửa sổ như cũ. Dùng
  Sway, i3 và muốn chỉnh bằng file thì thêm `--no-settings-window` vào lệnh cài (bớt khoảng 100 MB trên Debian 13);
  README có mục "Không cài cửa sổ cài đặt". Trên Arch, các gói của cửa sổ cài đặt và `fcitx5-configtool` thành
  tuỳ chọn: cài từ AUR mà không qua lệnh cài thì tự cài thêm nếu cần. (#1296)
- Trang Đoán chữ nay có mục **Chữ mới đã học** để tìm và quên từng chữ học nhầm (quên luôn mọi cụm có chữ đó),
  mục **Chữ của tôi** để tự thêm chữ hoặc cụm chữ không bao giờ phai, và nút lưu ra tệp / thêm từ tệp cho chữ
  đã học. **Xuất sao lưu** có thêm ô **Kèm chữ Đoán dấu đã học**, bỏ trống sẵn vì chữ đã học có thể cho thấy câu
  bạn từng gõ; tệp sao lưu nay chỉ bạn đọc được. (#1299)
- Khi bật học, Ngó Sen nay học cả chữ gõ trượt bạn xoá hết trước khi bấm dấu cách rồi gõ lại: xoá `chweir`, gõ
  `chửi` hai lần thì từ đó gõ `chweir` ra luôn `chửi`. Chỉ học khi chữ mới cách phím đã gõ một hai lần trượt, và
  không học trong terminal. Ctrl+Backspace ngay sau chữ gõ lại thì không tính. (#1287)

### Sửa

- Máy không có Qt lẫn GTK, mở Cài đặt từ khay không còn im lặng: Ngó Sen báo file cài đặt nằm ở đâu và lệnh cài
  Qt để có cửa sổ cài đặt. (#1295)
- Ở chế độ preedit, Backspace ngay sau dấu cách nay mở lại chữ vừa gõ trong Firefox trên GNOME Wayland. Trước đây
  Firefox báo văn bản cũ, chưa có chữ vừa gõ, nên Ngó Sen không dám mở lại chữ. (#1293)
- Trên GNOME, cài Ngó Sen xong rồi đăng nhập lại ngay, app Qt và app X11 có thể vẫn nhận IBus
  (`QT_IM_MODULE=ibus`, `XMODIFIERS=@im=ibus`) đến khi khởi động lại máy, và trang Kiểm tra máy báo thiết lập
  chưa có tác dụng. Lệnh cài và nút thiết lập trong trang Kiểm tra máy nay đặt fcitx cho phiên đang chạy luôn.
  (#1291)
- Máy GNOME đã cài từ bản trước mà còn kẹt IBus như trên: trang Kiểm tra máy nay có nút Đặt lại, bấm rồi đăng
  xuất và đăng nhập lại là xong, không cần khởi động lại máy. (#1294)
- Trên GNOME 48 trở lên, chữ còn gạch chân (chế độ preedit) không còn mất khi bấm sang cửa sổ khác: extension
  GNOME Shell của Ngó Sen giữ chữ lại và gõ vào khi bạn quay về đúng cửa sổ đó (#1286).
- Khi GNOME nhận bản sửa lỗi mất chữ này của mutter (mutter!4618), extension của Ngó Sen không gõ thêm chữ đã giữ
  lần nữa: chữ chỉ vào một lần (#1302).
- Ở mức Mạnh, Sửa chữ gõ sai nay sửa cả chữ thừa một phím nằm cạnh phím đúng (`chweir` thành `chửi`), như mức
  Vừa vẫn làm. Trước đây mức Mạnh lại để nguyên những chữ này. (#1283)
- Sửa chữ gõ sai không còn coi chữ tiếng Anh gõ đúng là gõ trượt phím. Trước đó `scar` thành `cả`, `bite` thành
  `biet` và `going` thành `giong`; chữ tiếng Việt gõ trượt mà trùng một chữ tiếng Anh (`bite` cho `biết`) nay cũng
  để nguyên, trừ khi bàn phím cảm ứng cho biết bạn định bấm phím khác. Với VNI, Ngó Sen tạm giữ nguyên chữ chưa
  biết khi bạn gõ kèm số để thêm dấu. Trước đó `mguoi72` thành `người72`, còn `mguoi7` bị thêm dấu huyền. (#1281)
- Ngó Sen không còn học chữ gõ trượt mà bỏ dấu đi là một chữ tiếng Anh, như ápps. Trước đây học một lần là
  từ đó gõ apps nào cũng bị thêm dấu thành ápps. Chữ đã học nhầm từ trước vẫn còn cho tới khi bạn quên nó. (#1280)

### Thay đổi

- Đoán dấu nay tắt sẵn vì có thể đổi cả chữ cố ý gõ không dấu (`mac` thành `mạc` hay `mắc`).
  Công tắc mới Sửa chữ gõ sai bật sẵn, sửa `xem phmi` thành `xem phim`. Khi cập nhật,
  Ngó Sen tắt Đoán dấu cả khi bạn đã bật trước đó. (#1278)
- Khi bật Đoán dấu, ở các app báo lại nội dung ô gõ (đa số app), chữ không dấu chỉ được thêm dấu lúc bấm Space
  hoặc phím ngay sau đó. Gõ tiếp thì chữ giữ nguyên. Chữ có dấu vẫn có thể được sửa theo các chữ sau, tên gõ đủ
  như Hàn Quốc vẫn được thêm dấu. Vài chữ như `qua` nay giữ nguyên dù cần thành `quá`. Test 2.979 câu không dấu
  cho 93,0% chữ đúng (trước là 93,8%), số chữ cố ý để không dấu bị thêm dấu muộn giảm từ 100/1.723 xuống gần 0. (#1300)

## [1.15.2-1] — 10/12/2026
Chọn emoji bằng một phím (#1252, #1253), khi bật học, Đoán dấu nhớ qua lần khởi động lại những chữ bạn sửa hoặc trả về (#1256, #1258, #1268), gõ `ae@gmail.com` không còn bung chữ tắt (#1267), cửa sổ cài đặt giữ dữ liệu khi fcitx5 chưa trả lời (#1262, #1266), và ở kiểu icon màu, icon tray tiếng Anh nay là chữ E vẽ bằng mầm ngó sen (#1274), còn icon tiếng Việt có chót mầm ửng hồng đào (#1275).
Tải ở [ngosen-1.15.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.15.2-1).

### Thêm

- Chọn emoji nay chỉ cần bấm một phím: `;` chèn emoji đầu, Tab emoji thứ hai, phím số các emoji sau; chỉ có một
  emoji thì `;` hay Tab đều chèn nó. Bấm Backspace ngay sau thì lấy lại chữ. Trang Emoji có thêm ô "Phím chọn
  emoji" (đảo `;` và Tab, chỉ dùng một phím, hoặc giữ cách cũ "Tab mở danh sách rồi bấm số", hợp với VNI) và ô
  "Số emoji hiện ra" (1–5). Ai gõ VNI và muốn chọn emoji thứ ba trở đi bằng bàn phím thì chọn cách cũ. (#1252, #1253)
- Trang Emoji có công tắc "Từ khoá có sẵn" và nút "Bật hết / Tắt hết" cho từng emoji, để chỉ giữ vài emoji mà
  không phải tắt từng từ khoá. Cài mới thì công tắc tắt; máy đang dùng cập nhật lên vẫn giữ bật. (#1252, #1253)
- Khi bật học, trả lại chữ Đoán dấu đã đổi đủ số lần đã chọn thì ngay lần gõ sau, chữ đó được giữ nguyên như gõ ở
  mọi ô, kể cả sau khi khởi động lại. Ví dụ, trả `chất` về `chat` đủ lần bằng Backspace hoặc Ctrl thì `chat` không
  còn bị đổi thành `chất`. Bấm Quên hết để xoá danh sách này. (#1256)
- Ô "Giữ chữ như đã gõ khi trả về" ở trang Đoán dấu nay có các mức Một lần, Hai lần và Ba lần, mặc định Hai lần.
  Mức này quy định phải trả lại chữ Đoán dấu đã đổi bao nhiêu lần bằng Backspace hoặc Ctrl để chữ đó được giữ
  nguyên như gõ. Khi cập nhật, Một lần giữ nguyên, còn Năm lần và Không bao giờ chuyển sang Ba lần. Máy đã lưu
  Ba lần chuyển sang Hai lần vì fcitx5 cũ lưu cả mức mặc định Ba lần, nên không biết ai đã tự chọn mức đó. (#1258)
- Khi bật học, Đoán dấu nay tính cả lần bạn bấm Backspace vào chữ sai rồi chọn chữ đúng trong Khung gợi ý.
  Chỉ chọn để sửa chữ đã gõ mới được tính. Đoán dấu vẫn học sau hai lần sửa liền và nay nhớ lần đầu cả khi
  bạn khởi động lại máy hay Ngó Sen. (#1268)
- Nhật ký gõ nay ghi lý do khi Ngó Sen chuyển sang gõ không dấu: app làm sai một lần xoá nên Ngó Sen gõ phím như
  đã bấm (và giữ như vậy trong ô đó hay trong cả app tới khi khởi động lại fcitx5), một chữ được giữ nguyên như
  gõ, hoặc tiếng Việt vừa bị tắt bằng phím tắt hay menu. Nhờ vậy nhật ký người dùng gửi lên cho biết vì sao bị
  mất dấu, kể cả khi lúc đó không bật nhật ký fcitx5. (#1263)

### Thay đổi

- Icon tray màu xanh và kem lúc tắt tiếng Việt nay là chữ E vẽ bằng các mầm ngó sen thay cho hình lát ngó sen.
  Nét đứng và nét ngang dưới của chữ E mọc chung gốc ở góc dưới bên trái, cùng kiểu với chữ V của icon tiếng Việt. (#1274)
- Ở kiểu icon màu, icon tray khi gõ tiếng Việt nay có chót hai mầm ngó sen ửng hồng đào, giống icon cửa sổ cài
  đặt. Hình dáng không đổi. (#1275)

### Sửa

- Gõ `ae@gmail.com`, `ko_x` hay `ko/x` nay ra đúng như đã gõ. Chữ tắt có sẵn khi chat chỉ bung khi bấm Space,
  Enter hoặc gõ một trong các dấu `, . ! ? ; : ( ) ] } " ' * ~ |`. Gõ dấu khác ngay sau chữ tắt thì chữ giữ nguyên.
  Các mục Gõ tắt tự thêm vẫn bung sau mọi dấu. (#1267)
- Cửa sổ cài đặt không còn xoá mất gõ tắt, keymap tuỳ chỉnh hay từ khoá emoji đã đổi khi lúc mở trang không đọc
  được bảng từ fcitx5 (ví dụ fcitx5 đang khởi động lại). Trước đó trang tưởng bảng trống, thêm một dòng rồi lưu là
  mất hết các dòng cũ; nay trang báo không đọc được và không lưu đè lên bảng. Trang Gõ chữ, Đoán chữ và Emoji cũng
  không báo "Chưa bật ở app nào" chỉ vì đọc danh sách app không được, và trang Theo từng app hiện ngôn ngữ phím
  chuyển đã nhớ cho từng app khi fcitx5 còn chạy Ngó Sen cũ hơn 1.13. (#1262)
- Sau khi báo không đọc được gõ tắt, keymap hay từ khoá emoji, cửa sổ cài đặt nay tự đọc lại khi fcitx5 trả lời lại (lúc
  bấm vào cửa sổ hoặc sau một lần lưu), không cần mở lại cửa sổ. Trong lúc chưa đọc được, nút Xuất từ khoá emoji
  không ghi đè tệp đã chọn bằng tệp rỗng. (#1266)
- Bấm Backspace ngay sau khi Đoán dấu đổi chữ nay lấy lại chữ đã gõ cả khi có số dính ngay sau chữ. Ví dụ,
  `chặt1 ` về `chat1`. Khi bật học, những lần trả lại này cũng được tính để giữ nguyên chữ như gõ khi đủ số lần đã
  chọn. (#1257)
- Gõ tắt nay vẫn giữ `ko` như đã gõ nếu bạn đã trả `không` về `ko` bằng Backspace hai lần liên tiếp ở app khác,
  kể cả khi có lần lưu file thất bại. Ngó Sen cũng chỉ đọc lại file ghi nhớ các chữ này khi file thay đổi. (#1264)
- App đi qua IBus (như Firefox flatpak) nay mang cùng một tên với khi đi đường khác, nên chế độ gõ, ngôn ngữ nhớ theo
  app, Vim mode, emoji, teencode và gợi ý chữ bật ở đường này cũng có ở đường kia. Luật đã lưu dưới tên cũ
  (`gtk3-im:org.mozilla.firefox`) vẫn giữ hiệu lực, và trang Theo từng app gộp hai tên thành một app. (#1261)
- Luật theo từng app (chế độ gõ, Vim mode, emoji, teencode, gợi ý chữ) nay không còn bị mất hết khi máy hết chỗ
  trống hoặc fcitx5 bị tắt ngang đúng lúc đang lưu: tệp cũ được giữ nguyên tới khi tệp mới ghi xong. (#1259)
- Gõ `gieefgs` rồi Space ra `giếng`, bấm Backspace lấy lại `giềgs` rồi Space lần nữa nay giữ `giềgs`. Trước đó
  Space lần hai lại cắt đuôi thành `giề`. (#1240)
- Trong Gõ Sen với Telex, gõ `mess` (chữ tiếng Anh, hiện như gõ), bấm Backspace còn `mes`, rồi gõ `c` nay ra
  `mesc`. Trước đó dấu sắc mà chữ `s` thứ hai đã bỏ quay lại, thành `méc`. Gõ `Sose`, Backspace rồi `t` vẫn ra
  `Sót` như trước, vì ở đó không phím nào bỏ dấu. (#1245)
- Với Telex, gõ `isS`, bấm Backspace rồi gõ `h` nay ra `ih`, như khi gõ `iss`. Trước đó ra `ish`. (#1235)
- Với Telex, nếu đặt gõ tắt `rose` thành `X`, gõ `rose` rồi bấm Enter (hoặc Tab ở chế độ Preedit) nay cũng
  ra `X`. Trước đó bấm Space ra `X`, còn Enter hoặc Tab ra `rose`. Lỗi chỉ gặp ở chữ viết tắt mà Telex sẽ thêm
  dấu khi gõ. (#1246)
- Đoán dấu nay không học lại chữ đang gõ dở lúc bấm Quên hết. (#1234, #1241)
- Bấm Quên hết lúc khung gợi ý chữ đang hiện, rồi bấm `;` hay phím số, nay phím đó ra trong ô. Trước đó phím bị
  nuốt mất: không chọn được chữ nào mà cũng không gõ ra. (#1260)
- App có terminal trong trang (xterm.js) mà Ngó Sen đã nhận ra khi app đi qua IBus nay cũng được nhận ra khi app đi
  đường khác, nên mấy chữ đầu không còn gõ sai trong lúc Ngó Sen nhận ra lại. (#1265)
- Version thử `next-build` nay chỉ build khi có tính năng cần test, không còn build lại mỗi lần nhánh `next`
  thay đổi. (#1238)

## [1.15.1-1] — 08/12/2026
Ngó Sen nhận cú bấm chuột trong app X11 trên máy big-endian (s390x), extension GNOME Shell sẵn sàng để bản IBus hết gõ `chungs` ra `Chunúng` trong LibreOffice giao diện X11 trên GNOME Wayland, và Gõ Sen với Telex nay cho `ih` khi gõ `iss` (hiện `í` rồi `is`), bấm Backspace rồi gõ `h` (#1225, #1229, #1232).
Tải ở [ngosen-1.15.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.15.1-1).

### Sửa

- Máy big-endian (s390x): Ngó Sen nay thấy cú bấm chuột trong app X11, như trên máy thường. Trước đó cú bấm bị
  bỏ qua: bấm ra ngoài không đóng menu `` ` ``, và gõ tiếp sau khi bấm sang chỗ khác có thể xoá nhầm chữ. (#1225)
- Extension GNOME Shell trong `fcitx5-ngosen` 1.15.1 nay cho phép bản IBus nhờ bấm Backspace. Lỗi gõ `chungs` ra
  `Chunúng` trong LibreOffice giao diện X11 trên GNOME Wayland chỉ hết với bản `ibus-ngosen` có cả engine đã sửa và
  extension mới này. Bản `ibus-ngosen` 1.6.5 chưa dùng tính năng này. Cách gõ với fcitx5 vẫn như cũ. (#1229)
- Trong Gõ Sen với Telex, gõ `iss` hiện `í` rồi `is` (`s` thứ hai bỏ dấu). Bấm Backspace còn `i`, rồi gõ `h` nay ra
  `ih`. Trước đó chữ `s` đã xoá hiện lại, thành `ish`. Nếu Ngó Sen giữ chữ tiếng Anh `is` như đã gõ, ô hiện `iss`, bấm
  Backspace còn `is` và gõ `h` ra `ish` là đúng. (#1232)

## [1.15.0-1] — 08/12/2026

Đoán dấu nay bật sẵn: gõ không dấu cũng ra chữ có dấu, chữ gõ trượt phím được sửa, và Đoán dấu học từ chữ bạn gõ; ở hầu hết app, bấm Backspace ngay sau dấu cách là lấy lại đúng chữ đã gõ (#1213). Gợi ý chữ khi gõ, bật cho từng app bằng `g` trong menu `` ` ``; Đoán dấu biết thêm tên người, nơi chốn và, khi bật, ca dao, tục ngữ và thơ xưa. Gõ tắt khi chat bật sẵn (`ko` thành `không`). Bôi đen một câu gõ không dấu rồi bấm phím Cứu dấu để thêm dấu cả câu. Cửa sổ cài đặt có trang **Theo từng app** (#1163).
Tải ở [ngosen-1.15.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.15.0-1).

### Thêm

- Terminal: công tắc **Cả trong terminal, kèm sửa phím gõ nhầm** (tên cũ: Bung chữ viết tắt cả
  trong terminal) giờ sửa luôn chữ gõ đảo hai phím hay thừa một phím khi chắc chắn, ở dấu cách (`xin hcaof` thành
  `xin chào`), kể cả khi Đoán dấu tắt, với bảng mã Unicode (không phải Unicode tổ hợp). Chỉ thêm dấu bạn đã gõ, không bỏ phím gõ đôi, Backspace ngay sau dấu cách
  lấy lại được. Gõ lại 30.935 dòng lệnh của tldr-pages, không chữ nào bị sửa. (#1193, #1194, #1198)
- Terminal: khi bật Đoán dấu, học và công tắc sửa phím gõ nhầm trong terminal, chữ bạn Backspace rồi gõ lại
  thành một chữ có dấu cũng được học trong terminal (gõ lại `cvaif` thành `cái` hai lần, lần sau tự ra
  `cái`). Gõ lại không dấu, như sửa tên lệnh, thì không học. (#1196)
- Sửa phím gõ nhầm: chữ gõ lệch một phím hai chỗ (`retne` cho `trên`) giờ được sửa như chữ đảo hai
  phím, ở ô gõ thường lẫn trong terminal. Trên 2.000 câu thử, ở ô gõ thường số chữ như vậy được sửa đúng
  tăng từ 46% lên 93%, trong terminal từ 30% lên 43%, không chữ nào bị sửa sai; gõ lại 30.935 dòng lệnh
  tldr-pages vẫn không chữ nào bị đổi. (#1208)
- Đoán dấu: công tắc mới **Biết ca dao, tục ngữ và thơ xưa** (tắt sẵn) ở trang Đoán chữ. Bật lên thì ca dao, tục
  ngữ và câu thơ cũ gõ không dấu ra đúng dấu khi khớp từ bốn chữ liền nhau, theo danh sách khoảng 41.000 câu
  (Wikiquote, Wiktionary, Wikisource). Danh sách chỉ giữ dòng thơ 4–8 chữ, nên bỏ được phần lớn lời chú
  thích và văn xuôi lẫn trong trang thơ. Tốn thêm khoảng 8 MB bộ nhớ. (#1192, #1204)
- Gợi ý chữ: khi bật cả **Biết ca dao, tục ngữ và thơ xưa**, gõ xong bốn chữ liền nhau của một câu thì ô gợi ý
  đưa luôn phần còn lại, chọn một lần là xong (`mot con sau lam` gợi `rầu nồi canh`). Câu có dị bản thì đưa
  đủ các bản, tối đa ba (`cong cha nhu nui` gợi `thái sơn` và `ngất trời`). Sau chín cụm văn thường hay dùng như `có thể thay đổi`, `lại một lần
  nữa`, ô gợi ý chờ bạn gõ thêm chữ của câu rồi mới đưa. (#1197, #1203, #1207)
- Đoán dấu biết 15.170 tên người và nơi chốn (từ Wikidata): gõ một tên từ hai chữ trở lên, viết hoa từng chữ
  ở giữa câu, thì tên ra đúng dấu. Gõ thử 3.125 tên không dấu, số tên ra đúng trọn tăng từ 86,8% lên 97,0%.
  Tốn thêm khoảng 2 MB bộ nhớ. (#1189)
- Đoán dấu: tên trong danh sách gõ ở đầu câu cũng ra đúng dấu (`Ha Noi` → Hà Nội), dù chữ đầu câu khác vẫn để
  nguyên như gõ. (#1190)
- Gợi ý chữ: chữ đầu câu gõ không dấu thì khung mời kèm tên riêng nó mở đầu khi chữ sau gần như chắc (`viet` →
  Việt Nam); sau một chữ viết hoa, chữ gợi ý ghép với nó thành tên riêng cũng được viết hoa. (#1191)
- Gợi ý chữ: gõ xong một chữ và dấu cách, hoặc vừa chọn một chữ, thì khung hiện luôn chữ hay đi sau khi Ngó Sen
  khá chắc, chưa cần gõ chữ cái nào: `;` hoặc Tab lấy, Esc ẩn, phím số vẫn gõ ra số. (#1188)
- Gợi ý chữ: chữ đầu câu gõ không dấu (Đoán dấu để nguyên chữ này) thì khung mời luôn bản có dấu của nó:
  gõ `viet` có `Việt`, gõ `toi` có `tôi`. Chọn thì Ngó Sen nhớ. (#1183)
- Công tắc **Bung chữ viết tắt cả trong terminal** ở trang **Gõ tắt**, tắt sẵn: cho ai chat trong app
  terminal, ở kiểu Gõ Sen. Bật lên thì lệnh gõ ra cũng bị bung (`cd ko` thành `cd không`). Chỉ bung ở các
  terminal mà Ngó Sen nhận ra lúc hỏi mật khẩu, nên terminal trong VS Code hay trình duyệt vẫn không. (#1173)
  Trong terminal, chữ viết tắt chỉ bung khi gõ dấu cách, không bung trước dấu chấm, `/`, `|` hay Enter, và
  không đổi những chữ trùng tên lệnh như `dc`, `vd`, `ns`. (#1184)
- Đoán dấu học từ chữ bạn xoá rồi gõ lại: Backspace ngay sau một chữ sai, xoá rồi gõ chữ đúng hai lần liền
  theo cùng một cách (`cvais` thành `cái`), thì lần sau gõ `cvais` rồi dấu cách ra luôn `cái`. Chỉ học khi
  chữ cũ không phải chữ tiếng Việt hay tiếng Anh và hai chữ khác nhau một hai chữ cái; không ở terminal, ô
  địa chỉ. Backspace ngay sau lần thay thì thôi thay. Danh sách chữ thay được lưu cạnh tệp chữ đã học, nên
  khởi động lại fcitx5 vẫn còn; **Quên hết** xoá cả nó. (#1171, #1181)
  Trang **Đoán chữ** có nút **Xem chữ được thay** để xem danh sách và **Thôi thay** từng chữ. (#1182)
- Đoán dấu: gõ `toi di hoc` ra `toi đi học`, `tôi khong biet` ra `tôi không biết`; câu đã có chữ bạn tự gõ
  dấu thì chữ không dấu mà vẫn là một chữ đúng được giữ nguyên (`tôi thay pin` vẫn là `thay`). Bật ở trang
  mới **Đoán chữ** trong cửa sổ cài đặt.
  Đoán dấu cũng sửa âm tiết gõ trượt phím, với ba mức chọn ở trang này: thận trọng, vừa, mạnh. Đoán dấu học từ chữ
  bạn gõ để đoán sát cách bạn viết; việc học bật sẵn, báo một lần bằng thông báo, và trang Đoán chữ có nút
  Xem, Quên hết cùng lời nói rõ học gì, lưu ở đâu. Chữ bung ra từ gõ tắt không bao giờ được học. Trong
  terminal, Đoán dấu nghỉ trừ khi bật **Đoán cả trong terminal**, vì ở đó nó không sửa lại được chữ trước.
  Gói cài có sẵn bảng đoán dấu (12 MB), không cần tải gì thêm và không cần mạng; bảng chỉ đếm trên Wikipedia
  và FineWeb-2, nên các bản phân phối Linux đóng gói kèm được. Dòng giải thích dưới công
  tắc nói rõ Đoán dấu thêm dấu cho chữ gõ không dấu và sửa gõ nhầm lúc gõ hằng ngày, đừng kỳ vọng nhiều khi bỏ dấu cả câu
  hay thử câu lắt léo. (#1034, #1062, #1068, #1153, #1172)
- Bảng đoán dấu có sẵn còn 6.815 chữ có dấu, trước đây có 30.812. Chữ có dấu được giữ theo danh sách chính
  tả của Ngó Sen, có thêm bớt tay vài chục chữ. Bảng bỏ chữ gõ sai như `đuờng` và chữ viết tắt khi chat như
  `đc`, nên Đoán dấu không tự thêm những chữ này. Bảng vẫn giữ chữ không dấu như tên tiếng Anh, và Đoán dấu
  vẫn học chữ bạn gõ như trước. Tỷ lệ đoán đúng gần như trước trên Wikipedia và diễn đàn, giảm khoảng 0,4
  điểm phần trăm trên một tập bình luận mạng xã hội viết nhiều chữ tắt. Một vài từ tiếng Anh như `andre`
  không còn bị thêm dấu thành `andré`. (#1137)
- Đoán chữ sửa được từ gõ trượt phím: bấm nhầm phím bên cạnh (`mguoifw`),
  hai phím ngược thứ tự, bấm đúp một phím (`nguoiwff`) hay thừa một phím (`nguwowpif`) đều ra `người` khi
  các chữ đứng trước cho thấy đó là chữ bạn định gõ, như sau `mọi`. Mỗi từ chỉ sửa một lần trượt, và chỉ
  sửa khi rất chắc, nên nhiều từ gõ trượt vẫn giữ nguyên. Backspace ngay sau khi sửa trả lại đúng chữ đã gõ.
  (#1036)
- Đoán chữ sửa được nhiều từ gõ trượt hơn: từ chưa đủ chắc lúc gõ xong thì được xét lại khi bạn gõ xong từ
  kế tiếp, có thêm từ đó làm căn cứ. Gõ `tooi nois tieegns vieetj` thì `tieegns` thành `tiếng` ngay khi
  `việt` gõ xong. Vì lúc đó chữ được sửa là từ đứng trước, việc này chỉ chạy ở ô nhập cho bộ gõ xem chữ đang
  có. Backspace ngay sau từ kế tiếp trả lại đúng chữ đã gõ; trả lại đủ ba lần thì từ đó về sau giữ nguyên
  chữ ấy. (#1037, #1038, #1054)
- Đoán chữ nay học cả chữ không dấu bạn gõ cố ý: chữ mà Ngó Sen chưa biết, như tên riêng `gemini`,
  sau ba lần gõ rồi gõ tiếp thì được nhớ, và phần sửa âm tiết gõ sai không đổi nó nữa. Chỉ chữ dài 2 đến
  10 chữ cái; không học trong terminal và ô mật khẩu; nút **Xem** hiện chữ đã nhớ, **Quên hết** xoá được.
  (#1047)
- Đoán dấu: chạm nhanh `Ctrl` ngay sau dấu cách thì các chữ Đoán dấu đã đổi trong câu trở về như lúc gõ,
  chạm lần nữa thì lấy lại chữ máy đổi. Câu gõ toàn không dấu thì chỉ chữ bị sửa mới trở về, dấu máy thêm
  vẫn giữ; câu không có chữ nào bị sửa thì dấu máy thêm trở về, để `kho ca dao` không bị kẹt thành
  `khô cá đao`. Chỉ chạy khi phím chốt chữ là `Ctrl`, và ở app báo chữ kịp cho bộ gõ. (#1060, #1064)
- Đoán dấu: bấm Backspace ngay sau dấu cách thì chữ Đoán dấu vừa thêm dấu trở về đúng như đã gõ, như với
  chữ bị sửa: gõ `con` ra `còn`, Backspace lại thành `con`. Nếu chữ đó vừa làm Đoán dấu sửa chữ đứng trước
  thì Backspace trả lại chữ được sửa trước. (#1071)
- Gõ tắt có sẵn chữ viết tắt khi chat, bật sẵn: `ko` thành `không`, `dc` thành `được`, `cviec` thành
  `công việc`. Lần đầu bung, Ngó Sen báo một lần bằng thông báo của desktop. Backspace ngay sau dấu cách trả
  lại chữ đã gõ; chữ nào bạn trả lại hai lần liền thì từ đó giữ nguyên như gõ. Trang Gõ tắt có danh sách
  các chữ viết tắt, chữ đang được giữ nguyên đứng đầu kèm nút **Bung lại**, và công tắc **Bung chữ viết tắt
  khi chat** để tắt. Không bung trong terminal, ô mật khẩu, ô địa chỉ, và ở kiểu gõ gạch chân trong app
  không báo chữ cho bộ gõ. Trong VS Code và các trình soạn code cùng họ, chữ viết tắt bung ở ô soạn thảo,
  còn terminal gắn sẵn được nhận ra từ chữ thứ hai ở kiểu Gõ Sen.
  (#1039, #1040, #1042, #1043, #1045, #1046, #1048, #1049, #1051)
- Gợi ý chữ khi gõ, cần bật Đoán dấu: tắt sẵn, bật cho từng app bằng phím `g` trong menu `` ` ``. Đang gõ một
  chữ thì khung nhỏ dưới con trỏ hiện một hàng có tối đa năm gợi ý cho chữ đó, dựa vào các chữ đứng trước
  (trước đây khung xếp dọc, tối đa ba chữ). `;` lấy chữ đầu đang được tô sáng, Tab lấy chữ thứ hai, `1` `2`
  `3` lấy chữ thứ ba, tư, năm. Phím số chỉ chọn khi đã gõ ít nhất hai chữ cái, nên `x2` và `t5` vẫn gõ ra số;
  nhấp `Ctrl` trước thì số gõ ra số. Lỡ chọn bằng số thì Backspace trả lại chữ đã gõ và phím số gõ ra số tới hết
  chữ đó. Phím nào kiểu gõ dùng để bỏ dấu (như phím số với VNI) thì không chọn chữ. Bấm chuột vào chữ cũng lấy
  được. Ở trang Đoán chữ trong cửa sổ cài đặt, mục “Gợi ý cụm chữ” (mặc định 2 chữ, chọn Tắt để bỏ) cho khung đưa thêm tối đa bốn
  cụm ngay sau ô đầu: chữ đang gõ kèm chữ hay đi sau nó (`cong` gợi `công ty`, `cộng hoà`; `troi` gợi `trời ơi`,
  `trời đất`); chọn “3 chữ (thử nghiệm)” thì thêm chữ thứ ba khi khá chắc. Mục này thay cho “Số gợi ý”: khung
  luôn có tối đa năm ô (#1209). Chữ chọn có sẵn
  dấu cách:
  `.` `,` `!` `?` `)` gõ ngay sau thì thế chỗ dấu cách, Space ngay sau không thêm dấu cách thứ hai. Backspace
  ngay sau khi chọn trả lại đúng chữ đã gõ. Không hiện trong terminal, ô mật khẩu và thanh địa chỉ.
  Trên GNOME, khung hiện cả trong Chrome, Chromium và app Electron như VS Code (#1177).
  Trang Đoán chữ trong cửa sổ cài đặt liệt kê các app đang bật, tắt được từng app. Khung nay dùng thêm những
  gì Đoán dấu đã học để đưa chữ bạn hay gõ liền sau các chữ đứng trước lên đầu. Với chữ chưa có trong bảng,
  khung có thể gợi ý chữ có dấu sau ba lần bạn tự gõ có dấu, chẳng hạn bằng Telex, và chữ không dấu khi đã
  được học rồi bạn gõ thêm vài lần nữa. Khung nay bỏ chữ có dấu
  viết sai như `đâuo`, `laị`, `hóan`, kể cả chữ đã học như `trờii` và `fải`. Khung cũng ẩn chữ không dấu có sẵn
  trong bảng nếu chữ đó nằm ngoài danh sách từ của Ngó Sen, như `khoong`, `nguyen`, `that`, `my` và chữ gõ kiểu
  chat như `ko`, `uk`. Chữ không dấu đã học vẫn có thể hiện, còn gõ bình thường không làm những chữ có sẵn đã bị
  ẩn hiện lại vì Ngó Sen không học chúng khi bạn gõ. Trong khung không còn hai gợi ý chỉ khác nhau ở chỗ đặt
  dấu thanh. Với 19 cặp là hai cách viết của cùng một chữ, như `lý` và `lí`, `kỹ` và `kĩ`, `quý` và `quí`,
  khung chỉ hiện cách viết xếp cao hơn và dùng chỗ trống để hiện thêm chữ khác nếu có. Những chữ trông giống
  nhau như `hai` và `hay` hoặc `ty` và `ti` vẫn hiện riêng. Đoán dấu vẫn khôi phục chữ như trước và giữ nguyên
  những gì đã học. Bấm Quên hết ở trang Đoán chữ thì khung cũng quên theo.
  (#1072, #1073, #1076, #1077, #1078, #1079, #1080, #1092, #1095, #1099, #1116, #1117, #1119,
  #1122, #1124, #1133)
- Chữ ngoài bảng đoán dấu, như tên riêng `gemini`, nay phai dần dù có dấu hay không. Khi tổng số đếm hiện có
  của nhóm này vượt 260, số đếm của mỗi chữ và mỗi cụm 2–3 chữ có chứa chữ ngoài bảng giảm một nửa, nhiều lần
  nếu cần; chữ về 0 thì bị quên và Đoán dấu có thể sửa lại. Chữ vẫn hay gõ thì được học lại nên còn lâu hơn chữ
  gõ nhầm; chữ trong bảng và cụm chỉ gồm chữ trong bảng không phai.
  (#1095)
- Chữ bạn mở lại bằng Backspace ngay sau dấu cách nay chỉ được Đoán dấu học khi bạn gõ xong chữ đó. Trước
  đây, chữ được học cả lúc mở lại lẫn lúc gõ xong. Giờ chữ đó chỉ được học một lần, theo chữ bạn gõ xong, nên
  chữ gõ nhầm mở lại để sửa không bị học. Chữ đã học sau `.` hoặc Enter, và chữ Ngó Sen vừa tự sửa khi bạn
  bấm dấu cách, vẫn được tính thêm một lần nếu bạn mở lại rồi gõ xong lần nữa.
  (#1097)
- Đoán dấu nay học cả chữ nó thêm dấu mà bạn để nguyên, như gõ `di` ra `đi` rồi giữ chữ đó. Trước đây chỉ
  học chữ bạn tự gõ có dấu, chữ bạn sửa lại cho đúng hoặc chữ không dấu bạn gõ đủ nhiều lần. Ngó Sen chờ
  tới khi bạn gõ xong đợt kế tiếp (tới `.` hay Enter) để bạn còn kịp sửa. Nếu bạn dùng Cứu dấu, bấm phím
  Cứu chữ để trả lại chữ đã gõ, hoàn tác, xoá hay gõ đè lên chữ, hoặc mở lại chữ bằng Backspace thì chữ đoán
  đó không được học. Cách này bỏ qua chữ đầu câu (vẫn giữ nguyên không dấu) và chữ đã được sửa lỗi gõ sai.
  Việc học dùng công tắc sẵn có. Tắt học hoặc bấm Quên hết thì bỏ các chữ đang chờ.
  Đo trên tập tin nhắn chat dùng để test, mô phỏng gõ không dấu và giữ lại một phần tư số chữ đoán sai, tỉ lệ
  phím tiết kiệm được nhờ khung gợi ý tăng khoảng 1,5 điểm phần trăm và tỉ lệ chữ Đoán dấu hiện đúng tăng
  khoảng 1,2 điểm phần trăm so với chỉ học chữ đã sửa. Chữ đoán sai mà bạn không để ý cũng bị học theo.
  (#1099)
- Chữ bạn chọn từ khung Gợi ý chữ nay được Đoán dấu học như chữ bạn tự gõ có dấu, kể cả chữ không dấu.
  Trước đây chữ chọn không được học, nên chọn từ khung nhiều thì Đoán dấu đoán kém hơn cả lúc tắt khung.
  Bấm Backspace ngay sau khi chọn để trả lại chữ đã gõ, hay rời ô ngay sau khi chọn, thì chữ đó không được
  học. Đo trên tin nhắn chat chưa
  dùng để chỉnh, mô phỏng người chọn từ khung một nửa số lần có thể: chữ Đoán dấu hiện đúng tăng khoảng 0,5
  điểm phần trăm khi gõ không dấu và 1,2 khi gõ Telex, phím tiết kiệm tăng khoảng 0,5 đến 0,6. (#1127)
- Đoán dấu không thêm dấu cho chữ đầu câu, hay chữ đầu tiên sau khi bấm chuột sang chỗ khác: chưa có chữ
  nào đứng trước thì chưa biết chữ đó cần dấu gì, và trước đây cứ 4 lần thì đoán sai khoảng 1. Gõ
  `toi di hoc` nay ra `toi đi học`. Các chữ sau vẫn đoán đúng như trước, và chữ đầu gõ trượt phím
  (`mguoifw`) vẫn được sửa. (#1074)
- Phần sửa âm tiết gõ sai nay sửa được nhiều chữ gõ ngược hai phím liền nhau hơn, cả chữ đầu câu: `lmaf` ra
  `làm`, `toi tahyas` ra `toi thấy`. Hai phím gõ ngược hiếm khi tình cờ ra một chữ khác, nên chữ chỉ cách
  một lần đảo phím được ưu tiên hơn giữ nguyên chữ đã gõ. Ngược lại, thừa một phím nằm xa phím bên cạnh
  nay ít được coi là gõ trượt hơn. Backspace ngay sau khi sửa vẫn trả lại đúng chữ đã gõ. (#1086)
- Ở mức sửa **vừa**, chữ gõ thừa một phím nằm cạnh phím đúng nay được sửa khi gõ xong từ kế tiếp:
  `tôi cvais này` thành `tôi cái này`. Chữ đó chỉ được sửa khi từ kế tiếp cũng cho thấy rõ, vì thừa một
  phím cạnh bên hay tình cờ ra một chữ khác. Mức thận trọng và mức mạnh không đổi; phím gõ đúp và phím
  dấu (s f r x j w) không tính. (#1087)
- Đoán dấu hiện chữ tiếng Anh đúng như gõ ngay khi đang gõ, khi các chữ đứng trước cho thấy rất rõ đó là
  chữ tiếng Anh: sau `viết`, gõ `test` hiện `tes`, `test` chứ không còn `té`, `tét` rồi mới đổi khi bấm
  Space. Chữ đầu câu, ô mật khẩu và terminal vẫn gõ như cũ. (#1089)
- Khung gợi ý ưu tiên chữ bạn mới dùng hơn chữ dùng đã lâu, ngoài việc tính chữ nào được học nhiều. Độ
  gần đây tính theo số chữ bạn gõ sau đó, không theo giờ, nên nghỉ một tuần không làm chữ nào tụt hạng. Ngó
  Sen ghi lần dùng cuối của tối đa 10.000 chữ vào tệp `learned-diacritics.recent` cạnh tệp chữ đã học;
  Quên hết xoá cả tệp này, và tắt học thì không ghi thêm. Đo trên tập tin nhắn chat dùng để test, tỉ lệ
  phím tiết kiệm được nhờ khung gợi ý tăng khoảng 0,9 điểm phần trăm. (#1129)
- Cứu dấu nay thêm dấu cho cả câu đang bôi đen. Bôi đen `toi go phim` rồi bấm `w` (Telex) hoặc `7` hay `8` (VNI)
  để ra `tôi gõ phím`. Chữ nào bảng Đoán dấu chưa đủ chắc thì giữ nguyên như đã gõ. Bấm Tab, Esc hoặc bấm lại
  phím Cứu dấu vừa dùng thì phần bôi đen được thay bằng ký tự của phím đó. Gõ tiếp một chữ cái hay chữ số thì
  phần bôi đen bị gõ đè như trước. Các phím dấu thanh `s`, `f`, `r`, `x`, `j` vẫn gõ đè khi bôi đen nhiều từ.
  Cứu dấu trên một từ vẫn dùng như trước. Cứu dấu cả câu chạy với phần bôi đen từ hai từ trở lên trên cùng một
  dòng, tối đa 300 ký tự, khi dùng bảng mã Unicode trong app cho bộ gõ đọc chữ quanh con trỏ (surrounding text)
  và chỉ ở kiểu gõ Gõ Sen, nên bôi đen nhiều từ rồi bấm phím Cứu dấu ở kiểu gõ Gạch chân (Preedit) sẽ không
  thêm dấu cho cả câu. Tắt Đoán dấu vẫn dùng được. Bảng Đoán dấu được nạp lần đầu dùng Cứu dấu cả câu, và bộ
  gõ không học từ phần bôi đen. (#1150)
- Cứu dấu cả câu hiện tối đa ba cách viết cho từng từ chưa chắc trong khung gợi ý cạnh con trỏ, kèm một dòng
  bên dưới ghi từ đang hỏi, từ liền trước và liền sau, cùng số thứ tự trên tổng số từ cần hỏi
  (ví dụ `tôi ‹bạn› gỗ · 1/1`). Ngó Sen điền ngay cách đoán tốt nhất nếu chỉ thêm dấu. Bấm `←` hoặc `→` để
  đổi chữ ngay trong app, bấm `Enter` để giữ và sang từ tiếp theo, hoặc bấm chuột vào cách viết muốn chọn
  để chọn và sang từ tiếp theo. Sau một trong các thao tác này, gõ chữ cái hay chữ số sẽ giữ nguyên câu
  và bắt đầu một từ mới sau câu. Trước đó, gõ chữ cái hay chữ số vẫn gõ đè phần bôi đen. Bấm Tab, Esc hoặc
  bấm lại phím Cứu dấu vừa dùng vẫn thay phần bôi đen bằng ký tự của phím đó. (#1151)
- Cửa sổ cài đặt có trang **Theo từng app** ở cột trái. Trang liệt kê app có chế độ gõ riêng, Emoji,
  Teencode, **Gợi ý chữ** hoặc ngôn ngữ mà phím chuyển đã nhớ khi **Phím chuyển áp dụng cho** là **Từng app**.
  Bạn có thể bỏ từng mục, kể cả chế độ gõ riêng, rồi bấm **Hoàn tác** để khôi phục.
  Vim mode chỉ hiển thị. Bạn vẫn thêm app từ menu chế độ trong app. (#1163)

### Thay đổi

- Đoán dấu nay bật sẵn, ở mức sửa **Thận trọng**: gõ không dấu cũng ra chữ có dấu, chữ gõ trượt phím được sửa.
  Lần đầu, Ngó Sen báo một lần rằng ở hầu hết app, bấm Backspace ngay sau dấu cách là lấy lại đúng chữ đã gõ.
  Không muốn dùng thì tắt ở trang **Đoán chữ**. (#1213)
- Trong cửa sổ cài đặt, danh sách app đã bật Teencode ở **Gõ chữ**, Gợi ý chữ ở **Đoán chữ** và Emoji ở
  **Emoji** nay thu gọn thành một dòng ghi tên nếu có tối đa 3 app, ghi số lượng nếu có nhiều hơn hoặc ghi
  "Chưa bật ở app nào." Bấm **Xem** (bấm vào dòng ở version GTK) để mở **Theo từng app**. (#1164)
- Trong cửa sổ cài đặt, công tắc **Cứu dấu** chuyển từ nhóm **Sửa chữ** ở trang **Gõ chữ** sang nhóm riêng
  **Cứu dấu** ở cuối trang **Đoán chữ**. Cứu dấu vẫn dùng được khi tắt Đoán dấu. Công tắc **Cứu chữ** không còn
  trong cửa sổ cài đặt và Cứu chữ nay luôn bật, trừ khi bạn đã tắt từ trước. (#1142)
- Trong cửa sổ cài đặt, các mục trước đây hiện mờ khi tắt công tắc mà chúng phụ thuộc nay được ẩn đi.
  Khi bật lại công tắc, các mục hiện ngay bên dưới và giữ nguyên giá trị đã chọn. Tắt **Đoán dấu** thì
  trang **Đoán chữ** chỉ còn công tắc **Đoán dấu**, nhóm **Học** (nút **Xem**, **Quên hết**), **Gợi ý chữ**
  và **Cứu dấu**. Tắt **Bật gõ tắt** thì các ô định dạng giờ, ngày ẩn đi. Ô tìm kiếm vẫn tìm được các mục
  đang ẩn và đưa bạn tới công tắc cần bật. Riêng ở trang **Phím tắt**, phím của từng chế độ vẫn hiện mờ
  nếu chế độ đó không có trong menu, để danh sách giữ nguyên thứ tự. (#1159)
- Trong cửa sổ cài đặt, trang **Giao diện** thu gọn **Hiện trong menu khay** thành một dòng ghi số mục đang bật,
  ví dụ "6/7 mục". Bấm vào dòng này để xem các ô chọn. Ô tìm kiếm vẫn tìm được từng mục. Khi mở một kết quả,
  nhóm tự mở trước. Các mục đang hiện trong menu khay giữ nguyên. (#1160)
- Trong cửa sổ cài đặt, **Chuyển mã** chuyển từ cột bên trái sang tab thứ ba của trang **Phím**, sau **Phím tắt**
  và **Keymap**, cùng phím tắt chuyển mã, các bảng mã và ô dán văn bản. Trên trang **Có gì mới & mẹo**, thẻ
  **Chuyển mã chữ bôi đen** nay có nút **Mở cài đặt** đi thẳng tới phím tắt chuyển mã. (#1166)
- Icon tray lúc tắt tiếng Việt (lát ngó sen) nay có màu xanh và kem như icon tiếng Việt thay vì màu xám, nên
  không còn trông như đang bị tắt. Hai chế độ khác nhau ở hình. (#1170)

### Sửa

- Firefox trên X11: Đoán dấu nay thêm dấu khi gõ cả câu không dấu (`toi di hoc` ra `toi đi học`), và Backspace
  ngay sau dấu cách lại lấy lại được chữ đã gõ. Trước đó Firefox báo làm lại từ đầu sau mỗi dấu cách nên mọi chữ
  đều bị coi là chữ đầu câu và để nguyên. (#1217)
- Ca dao và câu thơ có bản chép sai chính tả trong nguồn (`bờ song`, `êch ngồi đáy giếng`, `hải đường là
  ngọn` cho câu Kiều `lả ngọn`) nay được Đoán dấu thêm dấu và ô gợi ý đưa phần còn lại: gõ `hai duong la ngon`
  ra `hải đường lả ngọn` rồi mời `đông lân`, trước đó ra `hai dương là ngôn`. Sửa 17 lỗi, số cụm bốn chữ bị
  chặn vì đọc được hai cách giảm từ 98 xuống 77; số còn lại là hai câu khác nhau hay cách viết cũ, giữ nguyên. (#1212)
- Ô gợi ý: gõ trọn một chữ thông dụng thì không còn mời chữ dài hơn mà hiếm hơn cả nghìn lần, như `nhân` mời
  `nhâng`, `dân` mời `đâng`, `nên` mời `nếnh`. Chữ dài hơn hay dùng vẫn được mời: `dân` → dâng, `vân` → vâng,
  `xin` → xinh. (#1186)
- Đoán dấu: gõ riêng một chữ tiếng Anh mà Telex đọc ra chữ Việt, như `test`, `best`, `here`, nay giữ nguyên
  chữ tiếng Anh khi bảng chữ thấy chữ đó hay gặp hơn. Trước đây phải chắc tới 99% mới giữ, nên `test` ra
  `tét`. Có chữ Việt đứng trước thì vẫn theo chữ Việt: `cái rét này`. (#1180)
- Gõ đúp chữ cái cuối rồi Space, như `khoongg` hay `nguwowfii`, nay ra `không`, `người`. Trước đây chữ thừa
  còn lại (`khôngg`) hoặc bị tách thành một từ riêng (`người i`). Gõ từ ba lần trở lên (`khônggg`) vẫn giữ
  nguyên, và Backspace ngay sau Space trả lại đúng chữ đã gõ. (#1138)
- Đoán dấu: nhấn Enter ngay sau chữ cuối, như khi gửi tin nhắn, nay vẫn thêm dấu cho chữ đó và sửa lại chữ
  đứng trước khi cần. Trước đây phần đoán bị bỏ qua, nên trên Messenger "được bao nhiêu" gửi đi thành
  "được bảo nhiêu". (#1058)
- Đoán dấu: xoá lùi vào chữ trước để sửa rồi gõ tiếp, nay phần gõ thêm giữ nguyên như đã gõ. Trước đây máy
  tưởng đó là một chữ mới và thêm dấu riêng cho nó, nên sửa "dấy" thành "dấu" lại ra "dấừ". (#1059)
- Terminal của Xfce (xfce4-terminal) được nhận ra là terminal như Konsole: ở dấu nhắc mật khẩu phím vào
  đúng như gõ, và chữ có dấu tách rời xoá đúng bằng Backspace. (#1034)
- Trên KDE Plasma (Wayland), WPS Office gõ được tiếng Việt mà không cần tự đặt `QT_IM_MODULE=fcitx`, kể cả khi cài
  Ngó Sen từ kho gói hay AUR hoặc cài WPS sau: mỗi lần đăng nhập, Ngó Sen tự cho lối tắt WPS (và bản Flatpak) chạy
  với fcitx5 (#1032).
- Gói cài khai đủ giấy phép của bảng đoán dấu (CC BY-SA 4.0 và ODC-By 1.0) và kèm nguyên văn hai giấy phép
  này, cho gói Debian, Fedora, openSUSE, Arch, AUR và Nix. (#1070)
- Ở kiểu Gõ Sen, khi khung Gợi ý chữ đang mở, nhấp phím chốt chữ (mặc định là `Ctrl`) thì khung nay đóng lại.
  Trước đây khung vẫn còn trên màn hình. Bấm Tab hay phím số ngay sau đó thì phím bị nuốt, không gõ ra gì
  và cũng không chọn chữ.
  (#1125)
- Trong app bật Teencode, gõ tắt bạn tự đặt mà tên trùng với cách gõ một chữ teencode nay bung khi bấm dấu
  cách hay dấu câu. Trước đây, nếu đặt gõ tắt là `was` và dùng Telex, bấm dấu cách hay dấu câu sẽ ra `wá`.
  Bấm Enter hay Tab thì gõ tắt vẫn bung như trước. (#1141)
- Khi cửa sổ cài đặt không đọc được từ fcitx5 danh sách app đang bật Teencode, Gợi ý chữ hoặc emoji,
  bấm **Tắt** cạnh tên một app nay báo lỗi và giữ nguyên danh sách. **Sao lưu** cũng báo lỗi nếu
  không đọc được bảng cần lưu. **Khôi phục** nay chỉ chạy khi lưu được trạng thái cũ để **Hoàn tác**.
  Trước đây, bấm **Tắt** cho một app có thể tắt luôn tính năng đó ở mọi app khác. Tệp sao lưu có thể ghi
  bảng trống, khiến bảng tương ứng bị xoá khi khôi phục trên máy khác. Bản Qt còn có thể khôi phục mà không
  **Hoàn tác** được. Nếu đã tắt emoji bằng phím trong app, bấm **Tắt** cho app đó nay không còn hiện nút
  **Hoàn tác** để bật lại.
  (#1158)
- **Đưa về mặc định** tắt Teencode và **Gợi ý chữ** ở các app đã bật riêng. Hộp xác nhận cho biết Vim mode
  từng app vẫn giữ nguyên. Trong cửa sổ Qt (KDE), nút bấm được dù chỉ khác mặc định ở chế độ gõ, Teencode
  hoặc **Gợi ý chữ** của app. Nút cũng bỏ chế độ gõ đã chọn cho app từ menu khay sau khi mở cửa sổ cài đặt.
  Bấm **Hoàn tác** ngay sau đó để khôi phục mọi thứ. (#1161)

## [1.14.8-1] — 07/12/2026
Gõ Sen trong LibreOffice giao diện X11 trên GNOME Wayland không còn để sót chữ cũ khi thêm dấu; Firefox trên GNOME khi extension Ngó Sen đang tắt mặc định gõ kiểu Gạch chân (#1167, #1178).
Tải ở [ngosen-1.14.8-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.8-1).

### Sửa

- Gõ Sen trong LibreOffice chạy giao diện X11 (VCL `gen`) trên GNOME Wayland không còn để sót chữ cũ khi thêm dấu
  (`chungs` ra `Chunúng`): extension Ngó Sen bấm Backspace như phím gõ thật. Cần đăng nhập lại sau khi cập nhật để
  GNOME nạp extension mới. (#1167)
- Trên GNOME (Wayland) khi extension của Ngó Sen đang tắt, Firefox và các trình duyệt dựa trên Firefox mặc
  định gõ kiểu Gạch chân thay vì Gõ Sen. Không có extension, Firefox báo cú bấm chuột quá muộn nên Gõ Sen có
  thể sửa nhầm chữ gõ trước cú bấm. Bật extension thì mặc định về lại Gõ Sen; chế độ chọn riêng cho Firefox
  trong menu chế độ thì luôn được giữ. (#1178)

## [1.14.7-1] — 04/12/2026
Trên Fedora và openSUSE cập nhật máy không còn dừng vì file `default/vi_VN` trùng với gói fcitx5; kiểu gõ Gạch chân và Gõ Sen sửa nhiều lỗi khi Caps Lock, Num Lock đang bật, khi gõ trong terminal xterm.js và trình soạn thảo Froala; menu ở khay KDE hiện đúng icon Ngó Sen với bộ icon như Papirus (#1126, #1128, #1132, #1134, #1140, #1143, #1146, #1152).
Tải ở [ngosen-1.14.7-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.7-1).

### Thêm

- Trang "Kiểm tra máy" trên GNOME 46 đến 51 (Wayland) gợi ý bật extension Ngó Sen khi nó đang tắt, kèm nút bật.
  Có extension, Gõ Sen biết lúc bấm chuột nên bắt đầu từ mới thay vì sửa từ gõ trước đó, như trong Firefox và
  Chromium. (#1143)

### Sửa

- Trên Fedora và openSUSE, cập nhật máy không còn dừng vì `/usr/share/fcitx5/default/vi_VN` có trong cả
  fcitx5 5.1.25 và fcitx5-ngosen. Gói RPM của Ngó Sen nay luôn bỏ tệp đó ra, kể cả khi được dựng trước lúc
  fcitx5 5.1.25 về máy. Ai cài bằng gói RPM (không qua `install.sh`) phải tự thêm Ngó Sen trong Fcitx5
  Configuration. (#1140)
- Gói của các distro dựng Ngó Sen bằng thư viện bamboo-core của distro nay phải dùng bamboo-core 0.6, từ 0.6.1 trở
  lên. Với bản 0.5, chữ gõ lại sau Backspace bị sai (gõ `tieesng`, xoá hai chữ cái rồi gõ `nf` ra `tiếnf` thay vì
  `tiền`) mà gói vẫn dựng được. (#1146)
- Trên KDE Plasma với bộ icon có sẵn icon fcitx (như Papirus), menu ở khay và thông báo của Ngó Sen nay hiện
  đúng icon Ngó Sen thay vì icon bàn phím của bộ icon đó. (#1152)
- Với kiểu gõ Gạch chân (Preedit) và Gợi ý emoji đang bật, nhấp phím chốt chữ (mặc định là Ctrl) hoặc Alt nay
  đóng hẳn gợi ý hoặc bảng emoji đang mở. Trước đây khung biến mất khỏi màn hình mà vẫn nhận phím. Nếu bảng đã
  mở, bấm Tab hoặc phím số ngay sau đó sẽ chèn một emoji không nhìn thấy. Nếu mới chỉ có gợi ý, Tab bị nuốt. (#1126)
- Với kiểu gõ Gạch chân (Preedit), khi Num Lock hoặc Caps Lock đang bật, bấm Shift giữa chừng không còn chốt
  chữ đang gạch chân. Bấm phím Caps Lock, Num Lock hay AltGr giữa chừng cũng không còn chốt chữ, dù đèn khoá
  bật hay tắt. Trước đây gõ `vieet`, bấm Caps Lock rồi gõ `j` ra `viêtj` thay vì `việt`. (#1128)
- Trong chế độ Gõ Sen, khi Num Lock hoặc Caps Lock đang bật, Ngó Sen nay tính cả chữ gõ lúc đó khi theo dõi ô
  gõ, như khi đèn tắt. Trước đây Ngó Sen bỏ qua các chữ này nên có thể không nhận ra terminal dùng xterm.js
  (như terminal trong VS Code và các app Electron), làm chữ bị lặp, như "đây" thành "đaây". Cũng vì vậy, trên
  GNOME, trang web đang bận có thể nhận chữ mới trước khi xoá chữ cũ, khiến "ngữ" thành "ngưx". Ngoài ra, bấm
  Delete ở ô trống rồi gõ không còn làm Ngó Sen tưởng ô thường là terminal. (#1132)
- Trình soạn thảo Froala (loại ô voz.vn dùng) trên Chrome: khi thấy ô rời focus hai lần cho mỗi chữ bị xoá,
  Ngó Sen chuyển ô đó sang gõ gạch chân, nên gõ nhanh không còn đảo hay tách chữ. Một hai chữ đầu sau khi bấm
  vào ô vẫn có thể sai trước khi kịp chuyển. Các trình soạn thảo khác vẫn gõ kiểu Sen như cũ. (#1134)

### Tài liệu

- README có thêm biểu đồ lượt sao ở cuối trang (#1139).

## [1.14.6-1] — 03/12/2026

Tag người khác trong Lark (Brave) không còn bị xoá khi gõ tiếp sau khi chọn tên; trên Arch Linux cập nhật máy không còn dừng vì file `default/vi_VN` trùng với gói fcitx5; extension của Ngó Sen trên GNOME báo cú bấm chuột cho mọi chương trình xin nhận, không riêng fcitx5 (#1107, #1114, #1120).
Tải ở [ngosen-1.14.6-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.6-1).

### Sửa

- Tag người khác trong Lark (Brave): chọn tên trong danh sách gợi ý rồi gõ tiếp, nay không còn xoá mất thẻ tag.
  Trước đây Ngó Sen vẫn coi chữ `anh` vừa gõ sau `@` là chữ đang gõ dở, nên phím kế tiếp thêm dấu cho nó và
  xoá lùi vào thẻ tag: "@Anh Thư xử" thành "ãnh ử". (#1114)
- Trên GNOME (Wayland), extension của Ngó Sen nay báo cú bấm chuột cho từng chương trình đang xin nhận, thay vì
  chỉ cho fcitx5. fcitx5 tắt hay khởi động lại không còn làm chương trình khác mất thông báo, và IBus dùng được
  thông báo này. Chương trình nào trong phiên cũng xin được, miễn cứ 30 giây xin lại; thông báo vẫn chỉ nói có
  nút chuột được bấm, không kèm vị trí. Câu "Thông báo chỉ gửi cho fcitx5" ở 1.14.5 không còn đúng. Khi app
  X11 chạy qua Xwayland, cú bấm X server đã báo không bị tính hai lần (#1107).
- Arch Linux: cập nhật máy không còn dừng với lỗi `/usr/share/fcitx5/default/vi_VN exists in both 'fcitx5' and
  'fcitx5-ngosen'`. fcitx5 bản mới tự mang danh sách bộ gõ cho máy tiếng Việt, nên gói Ngó Sen không cài file này
  nữa khi fcitx5 đã có. Danh sách của fcitx5 không có Ngó Sen, nên trên máy đó ai cài bằng gói (không qua
  `install.sh`) phải tự thêm Ngó Sen trong Fcitx5 Configuration như trên máy không đặt tiếng Việt. (#1120)

### Tài liệu

- README có thêm hướng dẫn bật gợi ý trên thanh địa chỉ Firefox khi gõ ở chế độ Preedit (#1108).

## [1.14.5-1] — 02/12/2026

Bản này cải thiện hiệu năng gõ trên nhiều app: Gõ Sen sửa dấu nhanh hơn và đỡ chớp chữ hơn hẳn. Chữ sửa dở nay thường chỉ hiện khoảng 15–30 ms thay vì 40–50 ms trong Firefox, ô chat Messenger và ô bình luận Facebook; VS Code trên GNOME hết chờ khoảng 100 ms; WPS Office chỉ chờ lâu ở lần sửa dấu đầu tiên sau khi copy hay xoá đoạn đã chọn. Google Docs và Lark vẫn chờ 40 ms (#1075, #1081, #1083, #1084, #1088, #1094). Gõ cũng ít sai hơn trong Firefox và các trang Chromium trên GNOME, và trong LibreOffice Writer trên X11 (#1061, #1063, #1065, #1067, #1082, #1093, #1098, #1101). Ngoài ra: extension của Ngó Sen chạy được trên GNOME 51; thanh trên cùng không còn ô trống khi Input Method Panel đặt hiện chữ (#1063, #1103).
Tải ở [ngosen-1.14.5-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.5-1).

### Thay đổi

- Lệnh cài một dòng nay tự bật extension của Ngó Sen trên GNOME 46 đến 51, để Gõ Sen nhận ra cú bấm chuột và
  nhớ chế độ gõ theo app. Trước đây lệnh cài chỉ bật ở GNOME 50.0–50.3 hoặc máy không có
  `xdg-desktop-portal-gnome`. Ai đã tự tắt extension thì lệnh cài để nguyên, trừ GNOME 50.0–50.3, nơi thiếu
  extension là mất phím (#1066).
- Trên GNOME, trong các app đi qua GNOME Shell, khi Gõ Sen gửi Backspace để sửa chữ (chẳng hạn sau khi bấm
  Backspace giữa chữ), chữ đã sửa nay hiện ngay khi app báo đã xoá, thay vì luôn chờ 40 ms. Đo trong Firefox qua
  GNOME Shell, chữ sửa dở hiện khoảng 16 ms thay vì 41 ms. Các trang trong Chromium giữ nguyên (#1075).
- Trong ô chat Messenger và ô bình luận Facebook, khi Gõ Sen sửa dấu, chữ đã sửa nay hiện ngay khi trang xoá xong,
  thay vì chờ thêm 40 ms (60 ms với chữ đầu tin nhắn). Bỏ hai tuỳ chọn ẩn `WaitSurroundingSettleMs` và
  `WaitSurroundingSettleFirstWordMs` (#1083).
- Trên GNOME, chữ đã sửa trên các trang trong Chromium nay hiện ngay khi trang báo đã xoá. Đo trong ô chat
  Messenger, chữ sửa dở hiện khoảng 22 ms thay vì 41 ms; trong ô bình luận Facebook khoảng 29 ms thay vì 41 ms.
  Google Docs và Lark không báo đã xoá nên vẫn chờ 40 ms (#1084).
- Trong Firefox cài bằng snap, khi Gõ Sen gửi Backspace để sửa chữ, chữ đã sửa nay thường hiện sau khoảng 15 ms,
  thay vì chờ tới 50 ms để trang báo đã xoá. Nếu trang quá bận, xử lý Backspace muộn hơn 15 ms và chữ bị lỗi, ô
  đó quay lại chờ 50 ms cho đến khi bấm chuột sang ô khác (#1088).
- Sau khi bấm Backspace giữa chữ, nếu app đã báo xoá, Gõ Sen nay sửa ngay phần còn lại như các chữ khác,
  thay vì gửi thêm Backspace rồi chờ app khiến chữ sửa dở hiện lâu. Nếu gõ nhanh đến mức app chưa kịp
  báo đã xoá, Gõ Sen vẫn sửa theo cách cũ (#1091).
- Trong WPS Office, sau khi copy hoặc xoá một đoạn đã chọn (như Ctrl+A rồi Ctrl+C hay Backspace), Gõ Sen nay chỉ
  chờ khoảng 100 ms ở lần sửa dấu đầu tiên; các lần sau trở lại khoảng 16 ms. Trước đây WPS rời focus rồi quay
  lại hai lần khiến Gõ Sen tưởng ô gõ vẽ lại sau mỗi lần xoá, nên mọi lần sửa dấu đều chờ 100 ms cho đến khi
  chuyển cửa sổ. Đo trên KDE Plasma với WPS 11.1.0.11723, ở những lần WPS rời focus như vậy, câu gõ sau đó trước
  đây có 11/11 lần sửa dấu mất 99–103 ms; nay chỉ lần đầu (#1094).

### Sửa

- Trang cài file `.deb` trong App Center của Ubuntu hiện tên "NgoSen" thay vì "Ng? Sen": App Center không đọc được chữ có dấu trong mô tả gói (#1057).
- Trên GNOME, khi bật extension Input Method Panel mà fcitx5 đặt "Prefer Text Icon", thanh trên cùng hiện chữ
  "vi"/"en" thay vì một ô trống không có icon (#1103).
- Trong Firefox trên GNOME, chế độ Gõ Sen bắt đầu chữ mới ở chỗ con trỏ sau khi bấm chuột sang dòng hoặc ô khác,
  không còn sửa sai chữ ở chỗ mới khi gõ phím dấu (#1061, #1067).
- Trong Firefox trên GNOME, chế độ Gõ Sen không còn thỉnh thoảng để phím dấu ra chữ thô khi đang gõ, như gõ
  "vieetj" ra "viêtj" thay vì "việt", hay "chaamj" ra "châmj" thay vì "chậm" (#1061, #1065).
- Trong Firefox trên GNOME qua GNOME Shell, trên trang đang bận, gõ thêm chữ ngay sau khi sửa dấu không còn
  khiến phím dấu tiếp theo ra chữ thô, như gõ "vieetj" ra "viêtj" thay vì "việt" (#1082).
- Trên GNOME (Wayland), khi extension của Ngó Sen đang bật ở chế độ Gõ Sen, bấm chuột rồi gõ phím dấu không còn
  đôi khi sửa nhầm chữ vừa gõ trước cú bấm: extension báo có nút chuột được bấm để Ngó Sen bắt đầu chữ mới ngay.
  Thông báo chỉ gửi cho fcitx5, không kèm vị trí con trỏ. Extension ngừng canh chuột sau 30 giây kể từ phím cuối
  (#1063).
- Extension của Ngó Sen nay chạy được trên GNOME 51; trước đây GNOME 51 coi nó là lỗi thời nên không nạp (#1063).
- Trong VS Code trên GNOME qua GNOME Shell, khi bật extension của Ngó Sen và dùng Gõ Sen, chữ sửa bằng Backspace
  nay hiện ngay khi app báo đã xoá, thay vì chờ khoảng 100 ms (#1081).
- Trên GNOME, trong các trang Chromium đi qua GNOME Shell, chế độ Gõ Sen không còn thỉnh thoảng mất dấu thanh khi
  gõ nhanh ngay sau khi bấm Backspace giữa chữ, như gõ "qua", Backspace, "a", "s" ra "qua" thay vì "quá". Test trên
  máy ảo: 0/60 câu sai, trước đây 4/60; gõ ở tốc độ bình thường không đổi (#1093).
- Trong LibreOffice (gặp ở Writer trên Linux Mint X11), khi gõ nhanh, Ngó Sen có thể tưởng app bỏ sót một lần
  xoá rồi để nguyên phím thô, như "Tieengs vieetj". Trước đây lỗi này lan sang mọi cửa sổ LibreOffice cho đến
  khi khởi động lại fcitx5. Nay lỗi chỉ xảy ra ở tài liệu đó. Chuyển sang tài liệu khác hoặc rời focus rồi quay
  lại là gõ được tiếng Việt (#1098).
- Trong LibreOffice Writer trên X11 (gặp trên Linux Mint), gõ nhanh ở chế độ Gõ Sen có thể làm chữ cái sai chỗ,
  như "vệtt" thay vì "việt", hoặc khiến tài liệu hiện phím thô như "Tieengs vieetj". Khi Writer chưa kịp hiện chữ
  vừa gõ, Ngó Sen nay chờ Writer trước khi sửa chữ, thường khoảng 130–200 ms và tối đa 700 ms. Test 24 câu trên
  máy ảo Linux Mint 22.1 (X11), nay có 6 câu sai và không câu nào ra phím thô. Trước đây có 16 câu sai, trong đó
  8 câu ra phím thô. Gõ rất nhanh và bấm Backspace nhiều lần vẫn có thể ra sai chữ (#1101).

## [1.14.4-1] — 27/11/2026

Trên KDE Plasma (Wayland), WPS Office gõ được tiếng Việt mà không cần tự đặt `QT_IM_MODULE=fcitx`, kể cả khi cài Ngó Sen từ kho gói hay AUR hoặc cài WPS sau (#1032).
Tải ở [ngosen-1.14.4-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.4-1).

### Sửa

- Trên KDE Plasma (Wayland), WPS Office gõ được tiếng Việt mà không cần tự đặt `QT_IM_MODULE=fcitx`, kể cả khi cài
  Ngó Sen từ kho gói hay AUR hoặc cài WPS sau: mỗi lần đăng nhập, Ngó Sen tự cho lối tắt WPS (và bản Flatpak) chạy
  với fcitx5 (#1032).

## [1.14.3-1] — 26/11/2026

Gõ Sen trong ô soạn thảo của Chrome trên GNOME (như ô viết bài voz.vn): chữ vừa sửa dấu không còn thỉnh thoảng mất ("người" ra "ời") khi ô quay lại focus chỉ trong chốc lát (#1025). Trong WPS Office 12 qua IBus, thêm dấu không còn giữ lại chữ cũ ("tiếng" ra "tieêngếng") và trong bảng tính dấu vừa thêm không còn hay mất (#1027).
Tải ở [ngosen-1.14.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.3-1).

### Sửa

- Gõ Sen trong ô soạn thảo của Chrome trên GNOME (như ô viết bài voz): chữ vừa sửa dấu không còn thỉnh thoảng mất
  ("người" ra "ời"). Ô này rời focus vài lần sau mỗi lần xoá và có lúc quay lại chỉ vài ms; chữ gửi đúng lúc đó tới
  nơi khi ô đã rời đi. Bộ gõ nay chờ ô ở yên rồi mới gửi (#1025).
- Gõ Sen trong WPS Office 12 qua IBus: chữ cũ không còn bị giữ lại khi thêm dấu ("tiếng" ra "tieêngếng"). WPS 12
  gộp mọi app vào một cửa sổ mang tên khác nên bộ gõ không nhận ra; nay nhận theo tên cửa sổ. Trong bảng tính, dấu
  vừa thêm cũng không còn hay mất ("thử" ra "thu") (#1027).

## [1.14.2-1] — 26/11/2026

Gõ Sen trong editor của Antigravity, ô soạn bài voz.vn, ô soạn thảo của Chrome trên GNOME, trên Sway và Hyprland không còn mất chữ, dính chữ cũ hay ra phím thô khi sửa dấu, và ở voz.vn cùng các ô soạn thảo trên web chữ có dấu hiện sớm hơn (#987, #990, #995, #996, #997, #998, #999, #1004). Trên KDE, kiểm tra máy báo khi bàn phím ảo của KDE bị tắt và có nút bật lại, chạy lại lệnh cài cũng bật lại nó (#982, #1001). Có thêm lệnh `ngosen-check --settings` in mọi cài đặt đang dùng (#984). Thư viện gõ bamboo-core lên 0.6.1: gõ `tieesng` hiện "tiế" ngay thay vì thoáng hiện "tíê", `cuow` ra "cươ" (#1009).
Tải ở [ngosen-1.14.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.2-1).

### Thêm

- Thêm `ngosen-check --settings` để in mọi cài đặt như trong cửa sổ cài đặt, chế độ gõ và các công tắc emoji,
  Teencode, Vim mode đã đặt cho từng app; gõ tắt và từ điển chỉ in số lượng, không in nội dung. Lệnh không sửa
  gì, giúp AI hay người báo lỗi biết máy đang bật gì mà không phải mở file cấu hình (#984).

### Thay đổi

- Hai trang hướng dẫn cho AI (`docs/ai-guide.md`, `docs/ai-help.md`) bổ sung cách đổi kiểu gõ, bảng mã,
  khác biệt của bản IBus và cách xử lý thêm các lỗi gõ thường gặp, giúp AI trả lời cách dùng và tìm lỗi
  từ các trang này mà không cần đọc mã nguồn (#991).
- Nâng thư viện gõ Rust bamboo-core từ 0.6.0 lên 0.6.1. Với kiểu bỏ dấu mặc định, gõ `tieesng` không còn thoáng
  hiện "tíê" trước khi ra "tiến" mà hiện "tiế" ngay, nên mỗi từ như vậy bớt một lần sửa chữ trong app; `cuow` ra
  "cươ" thay vì "cuơ"; `ruowifo` ra "ruồi" thay vì để nguyên phím đã gõ (#1009).
- Gỡ hai tài liệu làm việc (`NGHIEN-CUU-BO-GO-KHAC.md`, `PRODUCT.md`) khỏi kho mã; việc gõ và cài đặt không đổi gì
  (#1003).

### Sửa

- Gõ Sen trong editor của Antigravity: phím sửa chữ không còn khựng khoảng 0,2 giây khi máy đang bận, và chữ
  có một chữ cái đứng đầu từ không còn bị để nguyên phím thô ("ddaay" ra "đây", "dduowcj" ra "được") (#987).
- Gõ Sen trong editor của Antigravity trên GNOME: khi máy đang bận, chữ không còn bị dính cả phần cũ lẫn phần
  mới ("tiêngếng", "viêtệt", "đuoược") (#990).
- Trang "Có gì mới & mẹo" trong cửa sổ cài đặt nay hướng dẫn đúng như version 1.14.1: emoji tắt sẵn, bấm `` ` ``
  rồi `w` để bật cho từng app, bấm Tab trước rồi mới chọn bằng số; ví dụ gõ kéo dài `afaaa` ra `àaaa` thay vì
  `àààà` (#992).
- Kiểm tra máy trên KDE Wayland nay báo khi bàn phím ảo của KDE bị tắt (vd. bằng công tắc bàn phím trên màn hình
  của WildOS), thay vì khuyên chạy `fcitx5 -d`, và có nút bật lại; bật lại thì gõ được ngay, kể cả khi đang
  không gõ được chữ nào (#982).
- Chạy lại lệnh cài trên KDE nay bật lại bàn phím ảo của KDE nếu nó đang tắt (vd. bằng Win+Ctrl+O trên WildOS),
  nên cài lại là có tiếng Việt trở lại; trước đây lệnh cài báo xong mà fcitx5 vẫn không chạy (#1001).
- Gõ Sen trong ô soạn thảo có định dạng của Chrome trên GNOME (như ô viết bài voz): gõ "toan", dấu cách, xoá dấu
  cách rồi gõ "s" nay ra "toán" thay vì "toans". Ô soạn thảo đổi dấu cách thành dấu cách không ngắt và Chrome
  lấy lại focus ngay sau đó, làm bộ gõ quên từ vừa gõ (#1004).
- Gõ Sen nhanh trong ô viết bài voz trên Chrome qua IBus của GNOME không còn mất chữ hay ra "trươngf", "vieetj":
  ô này rời focus một lúc sau mỗi lần xoá và xoá từng ký tự rất chậm, nên chữ bộ gõ gửi trước khi ô xoá xong
  hoặc trước khi ô quay lại bị mất. Bộ gõ nay chờ ô quay lại và chờ ô xoá xong rồi mới gửi (#1004).
- Gõ Sen trên Hyprland, trong ô tự lấy lại focus sau mỗi lần sửa (ô soạn bài của voz.vn): sau khi bấm Backspace,
  chữ đầu tiên có dấu không còn bị dính chữ cũ ("dd" ra "dđ") (#996).
- Gõ Sen trong ô soạn bài của voz.vn: chữ có dấu hiện sớm hơn khoảng 40 ms mỗi lần sửa (60 ms ở từ đầu tiên).
  Ô này trước đây bị nhận là ô chat Messenger nên chờ thêm khoảng dành cho Messenger; nay ô nào tự lấy lại focus
  trong lúc xoá thì gửi chữ ngay khi báo xoá xong (#995).
- Gõ Sen trong các ô soạn thảo trên web (ô bình luận, ô soạn bài): chữ có dấu đầu tiên gõ vào ô trống hiện sớm hơn
  khoảng 60 ms. Ô trống nào cũng từng bị chờ thêm khoảng dành cho ô chat Messenger; nay chỉ ô có dáng Messenger mới
  chờ (#999).
- Gõ Sen trên Sway trong VS Code và các trang web không gửi lại chữ cho bộ gõ: chữ có dấu không còn thỉnh thoảng
  biến mất ("đây l", "đư không"). Đổi lại, mỗi lần sửa dấu ở các ô này hiện chậm hơn khoảng 25 ms (#997).
- Gõ Sen trên Sway trong ô nhập của Chromium: chữ có dấu đầu tiên gõ vào ô trống không còn thỉnh thoảng biến mất
  ("đây" ra "ây") (#998).

## [1.14.1-1] — 24/11/2026

Trên voz.vn với Brave, KDE Wayland, gõ nhanh và sửa dấu không còn làm chữ chen giữa từ, mất chữ hoặc xoá lố; gõ đè chữ bôi đen không còn ra phím thô, và phím gõ lúc ô vừa xoá trống không còn chạy lên trước (#964, #967, #971, #972, #977). Firefox không còn mất chữ khi gõ ngay trước một link; bản Flatpak trên GNOME Wayland không còn mất dấu thanh khi gõ nhanh sau một lần sửa (#970, #975). Với bảng mã Unicode tổ hợp, terminal bash/fish không còn mất chữ trước dấu thanh như "nhiều" thành "nhều" (#952). Telex gõ "booots" ra đúng "boots"; gõ kéo dài nay chỉ giữ dấu ở chữ đầu, như "afaaa" ra "àaaa" thay vì "àààà", giống UniKey (#976, #852, #980). Emoji nay tắt sẵn ở mọi app, bật từng app bằng `` ` `` rồi `w`; cửa sổ cài đặt có danh sách "App đã bật emoji" (#969). Danh sách emoji tự ẩn sau 4 giây để yên, và số gõ khi danh sách vừa hiện được nhập như thường, phải bấm Tab trước mới chọn bằng số (#973, #968). "Lưu nhật ký gõ" nay giữ khoảng nửa phút gõ gần nhất trong trình duyệt thay vì 7 giây, giúp giữ đủ log khi báo lỗi (#953). Có thêm trang hướng dẫn để hỏi AI cách dùng Ngó Sen, từ menu phím `` ` `` đến các tính năng và cài đặt (#983).
Tải ở [ngosen-1.14.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.1-1).

### Thêm

- Gõ Sen: khi sửa từ bằng Backspace, kiểm tra app đã hiện từ mới chưa và ghi vào log (Lưu nhật ký gõ),
  giúp báo lỗi chỉ ra chỗ mất chữ; không đổi cách gõ (#962).
- Thêm trang hướng dẫn để hỏi AI cách dùng Ngó Sen, từ menu phím `` ` `` đến các tính năng và cài đặt;
  trang tìm lỗi gõ cũng dặn AI không đọc mã nguồn để tìm cách sửa và có link sang hướng dẫn mới (#983).

### Thay đổi

- Gợi ý emoji nay tắt sẵn ở mọi app; bấm `` ` `` rồi `w` để bật cho từng app muốn dùng, như Teencode. Danh
  sách app đã tắt emoji trước đây không còn dùng; trong cửa sổ cài đặt, mục Emoji nay liệt kê "App đã bật
  emoji" (#969).
- Danh sách gợi ý emoji tự ẩn khi để yên 4 giây không bấm phím nào (#973).
- Gõ kéo dài chữ nay chỉ giữ dấu ở chữ đầu, các chữ lặp sau để trơn cho dễ đọc: `afaaa` ra `àaaa` thay vì
  `àààà`, như UniKey (#852, #980).

### Sửa

- Telex: phím dấu gõ ngay sau một phím lặp để bỏ dấu không còn làm hiện lại chữ đã bỏ ("booots" ra "boots" thay
  vì "booots", "roooms" ra "rooms") (#976).
- "Lưu nhật ký gõ" nay giữ khoảng nửa phút gõ gần nhất trong trình duyệt thay vì 7 giây, để lỗi vẫn còn trong
  nhật ký gõ khi lưu ngay sau đó (#953).
- Gõ Sen: chữ đầu tiên có gợi ý emoji sau khi bật máy không còn sai trong terminal VS Code chạy X11 ("chào" ra
  "chaà"); bảng xem trước emoji nay hiện sau khi chữ đã vào app (#960).
- Gõ Sen trên voz.vn (Brave, KDE Wayland): chữ gõ nhanh ngay sau phím dấu không còn chen vào giữa từ ("ngyà" ra
  "ngày", "ngfươi" ra "người") (#964).
- Gõ Sen trên voz.vn (Brave, KDE Wayland): gõ đè lên chữ đang bôi đen (Ctrl+A rồi gõ) không còn ra phím thô
  ("nguowfi" ra "người") (#967).
- Gõ Sen trên voz.vn (Brave, KDE Wayland): từ đầu bài mà sửa dấu phải xoá hết chữ trong ô không còn mất chữ
  ("đồng" ra "òng") (#971).
- Gõ Sen trên voz.vn (Brave, KDE Wayland): phím bấm đúng lúc ô vừa bị xoá trống không còn chạy lên trước chữ
  ("đồng" ra "ođòng") (#972).
- Gõ Sen trên voz.vn (Brave, KDE Wayland): khi trang làm rơi một chữ gõ lúc phím trước chưa nhả, lần sửa dấu
  sau không còn xoá lố thêm một chữ ("đi đâu" ra "đi âu", "học" ra "ọc") (#977).
- Gõ Sen trong Antigravity khi máy bận (màn hình 4K, CPU nặng): từ đang gõ không còn bị bắt đầu lại giữa chừng
  ("tiếng" ra "tieengs") (#974).
- Gõ Sen trong Gnumeric (KDE Wayland): bỏ dấu cho chữ đầu tiên của ô không còn sai ("oo" ra "oô" hoặc "o",
  "ee" ra "eê") và ít phải chờ hơn (#978).
- Gõ Sen với bảng mã "Unicode tổ hợp": gõ trong terminal chạy bash hay fish không còn mất chữ trước dấu thanh
  ("nhiều" ra "nhều"). Trong terminal, từ đang gõ hiện ở dạng dựng sẵn, gõ xong từ mới đổi sang dạng tổ hợp;
  trình soạn thảo vẫn giữ dạng tổ hợp như trước (#952).
- Gợi ý emoji: số gõ ngay sau khi danh sách emoji hiện ra nay được gõ ra như thường; bấm Tab trước rồi mới chọn
  emoji bằng số, như sau một từ (#968).
- Bấm Ctrl+Shift chậm vẫn đổi được Anh/Việt: giữ tới một giây vẫn tính. Trước đây trên fcitx5 bản mới, nhả
  phím sau quá 1/4 giây là Ctrl+Shift không có tác dụng (#966).
- Gõ Sen trong Firefox: gõ ngay trước một đường link (như link file đính kèm khi sửa comment trên GitHub) không
  còn mất chữ trước dấu ("Gõ" ra "õ", "tiếng" ra "tếng") (#970).
- Gõ Sen trong Firefox Flatpak trên GNOME Wayland: gõ nhanh không còn mất dấu thanh ngay sau một lần sửa chữ
  ("được" ra "đưc") (#975).

### Test

- Test cài đặt trên Kali không còn báo sai "apt không lấy gói từ repo Ngó Sen" khi Kali có sẵn gói
  `fcitx5-ngosen` của riêng nó (#963).

## [1.14.0-1] — 22/11/2026

Khay có thể hiện chữ `vi` / `en` hoặc ảnh tự chọn thay cho biểu tượng (#908, #911). Gõ Preedit: bôi đen một từ đã gõ rồi gõ phím dấu thì đổi được dấu, như Gõ Sen (#921). Nhờ AI tìm lỗi gõ nay có trang hướng dẫn riêng cho AI và lệnh `ngosen-check` (#931, #933). Bỏ ô "Kiểm tra chính tả" (#925), và cài lần đầu trên KDE không còn đổi bàn phím về English (#942). Gợi ý emoji không còn bật lên khi gõ chữ cái đơn, con số hay chữ tắt như `t`, `ng`, `vs` (#945).
Tải ở [ngosen-1.14.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.14.0-1).

### Thêm

- Khay có thể hiện chữ `vi` / `en` thay cho biểu tượng, theo màu đã chọn trong "Màu biểu tượng". Chọn ở mục
  "Khay hiện", mục này thay cho ô "Sử dụng biểu tượng trạng thái Ngó Sen"; chữ `V` / `E` một màu cũ nay là
  lựa chọn "V / E", chữ `E` có thêm một lỗ ngó. Ai đã tắt ô đó thì chọn lại "V / E" sau khi cập nhật (#908).
- Khay có thể hiện ảnh tự chọn, một ảnh khi gõ tiếng Việt và một ảnh khi gõ tiếng Anh: chọn "Ảnh tự chọn"
  ở mục "Khay hiện" rồi chọn ảnh SVG hoặc PNG. Ngôn ngữ chưa có ảnh vẫn hiện biểu tượng màu. Các mức của
  "Màu biểu tượng" nay ghi rõ "Hợp panel sáng" và "Hợp panel tối" (#911, #912, #917).
- Gõ Preedit: bôi đen một từ đã gõ rồi gõ phím dấu thì từ hiện lại trong chữ tạm với dấu mới (bôi đen "tiềng",
  gõ `s` ra "tiếng"), như Gõ Sen đã làm. Gõ lại phím dấu đó để giữ phím như đã gõ. Chạy ở app GTK 4 và
  Chromium; app khác vẫn thay từ bằng phím như trước (#921).
- Trang hướng dẫn cho AI (`docs/ai-help.md`): nhờ AI tìm lỗi gõ thì gửi nó trang này. AI làm theo trang Kiểm tra
  máy và nhật ký gõ, để bạn tự bấm nút sửa, và nhắc bạn đọc kỹ trước khi dán thông tin máy (#931).
- Lệnh `ngosen-check` in kết quả Kiểm tra máy ra terminal, kèm cách sửa từng bước, để AI chạy lệnh được đọc. Lệnh
  không đổi gì trên máy, không ghi tên app (trừ khi thêm `--include-apps`) và không ghi chữ đã gõ (#933).

### Bỏ

- Bỏ ô "Kiểm tra chính tả" khỏi cửa sổ cài đặt và menu khay, vì nó chỉ có tác dụng khi "Tự khôi phục từ gõ sai"
  đang bật: nay Tự khôi phục luôn so với từ điển. Ai từng tắt ô này để giữ dấu cho chữ kiểu chat như `zậy`,
  `kạ`, hãy bật chế độ Teencode cho app đó (phím `` ` ``), hoặc thêm chữ muốn giữ vào Từ điển tuỳ chỉnh (#112, #925).

### Sửa

- Bật Vim mode trong một cửa sổ không báo tên app rồi đóng nó thì cửa sổ mở sau không còn có thể bị bật Vim mode
  theo (#949).
- Trên KDE, chữ `vi` / `en` và `V` / `E` ở khay được vẽ lại theo đúng lưới điểm ảnh của khay: nét mảnh và
  sắc như các biểu tượng bên cạnh, thay vì đậm và nhoè (#946).
- Cài lần đầu trên KDE không còn đổi bàn phím về English sau mỗi lần khởi động lại: lệnh cài giữ layout đang đặt
  trong System Settings (như bàn phím Nhật), hoặc layout của hệ thống nếu chưa đặt (#942).
- Gợi ý emoji: chữ cái đơn, con số và chữ tắt khi chat không còn gợi ý emoji theo từ khoá tiếng Anh, như gõ `t`
  không còn hiện 🦖, `2` không còn hiện 2️⃣, `ng`, `vs` không còn hiện 🆖, 🆚 (#945).

## [1.13.2-1] — 22/11/2026

Trên GNOME với fcitx5 từ 5.1.22 (Fedora 44, 45, Arch, Debian testing), Firefox không còn khựng khi sửa dấu, máy bận ít mất phần chữ vừa sửa hơn hẳn, và một lần sửa sai không còn làm cả app chuyển sang xoá bằng Backspace (#920, #922). Firefox bản snap không còn xoá mất chữ khi bấm chuột về một từ đã gõ rồi gõ phím dấu (#919). Terminal của Orca IDE không còn lặp chữ (#927); terminal trong các app khác chưa có tên trong danh sách (như các IDE mới) được tự nhận ra sau vài từ đầu và nhớ cả sau khi khởi động lại (#930), còn quay lại terminal của VS Code hay các app đó từ cửa sổ khác không còn ra chữ sai (#936). Chuyển mã trong ô như VS Code không còn lấy chữ đang bôi đen ở app khác (#916); trang Emoji sửa vài lỗi với từ tiếng Anh trùng chữ Việt (#915).
Tải ở [ngosen-1.13.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.13.2-1).

### Thay đổi

- Lệnh cài và README không còn giới thiệu bản IBus là bản chỉ cho GNOME: hai bản dùng chung lõi gõ nên tính năng
  như nhau, chọn bản nào là tuỳ thích; tính năng mới đến bản IBus chậm hơn một chút (#926, #929).
- Gõ Sen tự nhận ra terminal xterm.js trong app chưa có tên trong danh sách (như các IDE mới, trừ trình duyệt): lần
  đầu có thể sai vài từ, từ đó về sau gõ đúng ngay cả sau khi khởi động lại, và ô chat cùng cửa sổ không bị ảnh
  hưởng. Danh sách app đã nhận ra nằm trong `~/.config/fcitx5/conf/ngosen-web-terminal-apps.conf`; xoá tệp này để
  Ngó Sen học lại (#928, #930, #938).

### Sửa

- Bản IBus trên X11: gõ trong xterm và app XIM khác không còn thừa chữ (như "tiiisng") khi app trả lại phím Backspace
  mà bộ gõ vừa gửi để xoá (#923).
- Chuyển mã: ở ô không báo chữ quanh con trỏ (như VS Code), phím chuyển mã không còn lấy chữ đang bôi đen ở app
  khác rồi gõ vào ô (#916).
- Trang Emoji: từ tiếng Anh trùng chữ Việt như `can`, `me`, `pho` nay hiện tắt, đúng như khi gõ, và bật lên thì
  gợi ý được. Từ khoá chỉ khác chữ hoa, chữ thường không còn bị gộp làm một. Tệp từ emoji hỏng không còn làm đóng cửa
  sổ cài đặt. Ví dụ cách dùng nay theo lúc gợi ý đang chọn: cuối câu hay sau mỗi từ (#915).
- Gõ Sen: trong Firefox bản snap, bấm chuột về một từ đã gõ rồi gõ phím dấu không còn xoá mất chữ ở chỗ bấm; phím
  được giữ nguyên như đã gõ (#919).
- Gõ Sen trên GNOME với fcitx5 từ 5.1.22 (Fedora 44, 45, Arch, Debian testing): Firefox không còn khựng khi sửa
  dấu hai lần trong một chữ, và khi máy bận, Chrome cùng các app khác ít bị mất phần chữ vừa sửa hơn hẳn (kiểu
  `người` thành `ngưi`) (#920).
- Gõ Sen trên GNOME với fcitx5 từ 5.1.22: một lần sửa sai lúc máy bận không còn làm cả app chuyển sang xoá bằng
  Backspace tới khi đăng xuất; chỉ ô đang gõ bị ảnh hưởng, như trước đây (#922).
- Gõ Sen trong terminal của Orca IDE không còn lặp chữ (kiểu `ddaay laf` ra "đđây lđây là"), không cần chuyển app
  sang Preedit nữa (#927).
- Gõ Sen trong terminal của VS Code, Cursor, Antigravity và các IDE Electron khác: chuyển sang cửa sổ khác rồi quay
  lại terminal, gõ nhanh không còn ra chữ sai (kiểu `tieengs` ra "tià ếng") (#936).

## [1.13.1-1] — 20/11/2026

Trên KDE Plasma Wayland, WPS Office gõ được tiếng Việt (#897). Bấm Backspace khi đang gõ dở chữ kéo dài hay chữ teencode không còn mất dấu (#898, #902, #906). Nhập từ gợi ý emoji không còn hỏng cả tệp vì một từ có ký tự lạ (#899, #903).
Tải ở [ngosen-1.13.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.13.1-1).

### Sửa

- KDE Plasma (Wayland): WPS Office gõ được tiếng Việt. Lệnh cài đặt `QT_IM_MODULE=fcitx` riêng cho WPS, cả
  bản Flatpak lẫn bản cài từ package; các app khác giữ nguyên. Ai đã cài thì chạy lại lệnh cài rồi mở lại WPS (#897).
- Bấm Backspace khi đang gõ dở chữ kéo dài có dấu gõ sau cùng, như `chaiiif` ra `chàiii`, nay chỉ xoá một chữ i, không
  còn mất luôn dấu thành `chaiii`. Chữ teencode cũng vậy: `fải` xoá còn `fả` (#898, #902, #906).
- Nhập tệp từ gợi ý emoji có một từ chứa ký tự NUL nay bỏ qua từ đó, không còn hỏng cả lần nhập (#899, #903).

## [1.13.0-1] — 20/11/2026

Phím chuyển Anh/Việt nay chuyển mọi app cùng lúc như UniKey, cài mới bật sẵn tiếng Việt (#825). Gợi ý emoji mặc định hiện ở cuối câu, bấm số để chọn khi gõ Telex, hiện ngay trong ô trên GNOME không có extension Input Method Panel, nhận cả từ tiếng Anh, và trang Emoji xuất, nhập được từ gợi ý (#110, #821, #827, #830, #832, #834, #845, #848, #849, #851, #854, #859, #862, #863). Gõ kéo dài chữ: `afaaa` ra `àààà` (#852, #871). Teencode bật riêng cho từng app (#701, #829, #833, #843, #844). Lệnh `ngosen-toggle` để gán phím tắt của desktop (#828). Cài được từ AUR (#873). Bản IBus không còn ra chữ đôi trong terminal dùng xterm.js (#878); Gõ Sen không còn nuốt chữ khi gõ nhanh trong terminal xterm.js của các trình soạn code Electron (#867, #880). Kiểm tra máy báo thêm bảng mã không phải Unicode và bàn phím đứng trước Ngó Sen (#839, #872, #875).
Tải ở [ngosen-1.13.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.13.0-1).

### Thêm

- Gõ kéo dài chữ: giữ phím chữ cái cuối của một từ có dấu thì chữ đó lặp lại cùng dấu, `afaaa` ra `àààà`,
  `ooiiii` ra `ôiiii`, `ddusngggg` ra `đúngggg`, thay vì hiện lại các phím đã gõ. Gõ dấu sau cùng cũng được:
  `aaaaf` ra `àààà`, `chaooof` ra `chàooo`. Từ tiếng Anh gõ kéo dài như `besttt` hay `thereee` vẫn giữ nguyên
  (#852, #871).
- Gợi ý emoji cuối câu nay hiện suốt lúc gõ trên ô nổi của fcitx5, từ từ khoá đầu tiên tới hết câu, thay vì chỉ
  loé lên lúc dừng tay. Dừng tay hoặc gõ `. ! ?` thì bấm Tab để chọn như trước; Esc ẩn emoji tới hết câu;
  xoá hết câu đó rồi gõ câu mới thì emoji hiện lại (#849, #854, #859, #862, #863).
- Gõ Telex: khi bảng emoji cuối câu chọn được, bảng đánh số `1.😂 2.🤣` và bấm số là chèn luôn, không cần Tab. Kiểu gõ
  dùng phím số để bỏ dấu (VNI, Telex + VNI) vẫn bấm Tab trước. `giá 3.5` hay `bước 1.` không còn bị coi là hết câu (#851).
- Lệnh `ngosen-toggle` để gán cho phím tắt của desktop: chuyển Anh/Việt như Ctrl + Shift, kể cả khi không có
  ô nhập nào đang focus. Nếu ô đang focus dùng bộ gõ fcitx5 khác thì chuyển sang Ngó Sen; lỗi thì hiện thông báo
  desktop. Chưa tự gán phím tắt; bản sau sẽ cho thiết lập trong cửa sổ cài đặt (#828).
- Trên GNOME không có extension Input Method Panel, Chrome và các app GNOME chuyển phím hộ trước đây không hiện
  gợi ý emoji. Nay dừng gõ chừng nửa giây là gợi ý hiện ngay trong ô, gạch chân, lấy emoji của mọi từ trong câu
  (`con mèo cười quá` → `Tab: 😂 🤣 😄 🐈 🐱`); Tab rồi số để chọn, emoji thêm vào chỗ con trỏ (#110, #821).
- Khi danh sách emoji đã đánh số, phím mũi tên dời ô đang chọn và Enter, Space hoặc Tab lấy emoji đang chọn. Ô nổi
  của fcitx5 mặc định vẽ chữ to hơn (Sans 13 thay Sans 10) cho dễ nhìn emoji; ai đã tự đặt font thì giữ nguyên (#110, #827).
- Gợi ý emoji nhận cả từ tiếng Anh theo danh sách của Unicode: `cat` 🐈, `star` ⭐, `thumbs up` 👍. Từ quá chung
  (`man`, `hand`, `face`) và từ trùng chữ Việt như `can`, `me` thì không gợi ý. Trang Emoji hiện từ tiếng Anh cạnh
  từ tiếng Việt; tuỳ chọn "Từ khoá tiếng Anh" mặc định bật, tắt đi là gỡ hết (#110, #830).
- Trang Emoji có nút "Xuất…" và "Nhập…" để chia sẻ từ gợi ý emoji: Xuất lưu các từ mình đã bật ra một file nhỏ,
  Nhập thêm từ của file vào mà giữ nguyên từ của mình (từ mình đã tắt vẫn tắt). "Khôi phục bản sao lưu" không nhận
  file này để khỏi xoá mất từ đang có (#110, #832).
- Gợi ý emoji nay mặc định hiện "Ở cuối câu", vì lúc đang gõ nhanh ít ai nhìn lên danh sách; muốn như trước thì
  chọn "Sau mỗi từ" ở tuỳ chọn "Gợi ý emoji". Ở cuối câu, gõ `.` `!` `?` hay dừng tay một
  chút thì danh sách hiện emoji của mọi từ khoá trong câu, emoji chọn được thêm sau dấu câu (`vui quá! 😂`). Gợi ý
  trong ô gõ nay cũng nhận từ đứng trước dấu chấm (`con mèo.` gợi ý 🐈) (#110, #834, #845).
- Teencode, bật riêng cho từng app bằng phím `t` trong menu `` ` ``, mặc định tắt: chữ viết kiểu teencode như `zậy`,
  `fải`, `đag`, `nhưg` giữ dấu thay vì trả về phím đã gõ; gõ thanh sau `g`, `k`, `h` vẫn được (`nhuwgx` ra
  `nhữg`). Từ tiếng Anh phần lớn vẫn giữ nguyên (#701, #829, #843).
- Teencode giữ thêm chữ kéo dài (`nhaaa`, `chàiii` gõ `chaiiif`) và viết tắt ghép (`cgái`, `bthường`,
  `đthoại`) (#701, #833).
- Trang Gõ trong cửa sổ cài đặt có mục Teencode: cách bật và danh sách app đang bật, mỗi app có nút tắt. Bản sao
  lưu cài đặt nay giữ cả danh sách này (#701, #844).
- Arch và các distro dựa trên Arch cài được từ AUR: `yay -S fcitx5-ngosen`, bản IBus `yay -S ibus-ngosen`.
  Mỗi version mới tự lên AUR khi phát hành ([#873](https://github.com/ngosen/ngosen/pull/873)).

### Thay đổi

- "Lưu nhật ký gõ" nay ghi thêm mỗi lần sửa chữ đi đường nào và vì sao, chờ app bao lâu, và trên GNOME có gửi
  xoá cùng chữ mới một lần hay không, để báo lỗi gõ chậm hoặc sai chỉ cần gửi nhật ký gõ (#883).
- Nâng thư viện gõ Rust bamboo-core từ 0.5.2 lên 0.6.0. Cách gõ không đổi; đổi thiết lập giữa lúc đang gõ một
  từ thì phím kế tiếp gõ lại cả từ theo thiết lập mới. Gói do distro đóng gói vẫn build được với bamboo-core
  0.5.2 trở lên (#876).
- Kiểm tra máy trên GNOME nói rõ thiếu extension Input Method Panel thì bảng emoji có thể che chữ đang gõ
  (app Wayland như Firefox); README hướng dẫn cài nó cả khi cài từ package (#866).
- Cài mới bật sẵn tiếng Việt; người dùng cũ giữ trạng thái đang dùng. Phím chuyển Anh/Việt nay mặc định
  chuyển mọi app cùng lúc như UniKey, kể cả khi cập nhật. App đặt Tắt trong menu `` ` `` vẫn gõ tiếng Anh;
  bấm phím chuyển tại đó mở menu để chọn Gõ Sen hoặc Gạch chân. Muốn mỗi app nhớ riêng như trước, chọn
  “Từng app” ở “Phím chuyển áp dụng cho”, ngay dưới phím chuyển trên trang Phím tắt (#825).
- Trang Kiểm tra máy nhắc khi Bảng mã không phải Unicode, kèm cách đổi lại; bản báo lỗi copy ra cũng ghi bảng mã. Lời
  giải thích dưới Bảng mã nói rõ "Unicode tổ hợp" gửi dấu thanh tách khỏi chữ, nên terminal và nhiều app gõ sai (#839).

### Sửa

- Bấm chuột sang chỗ khác trong ô gõ thì danh sách emoji của từ cũ đóng lại, không còn bấm vào nó mà chèn emoji (hay thay
  chữ) ở chỗ con trỏ mới (#848).
- Trang Kiểm tra máy nay báo khi danh sách bộ gõ của fcitx5 còn một bàn phím khác đứng trước Ngó Sen. Khi đó
  cửa sổ mới mở ra ở bàn phím kia nên Ctrl+Shift không đổi Anh/Việt. Nút "Xoá" bỏ bàn phím thừa và có thể hoàn
  tác. Kết quả kiểm tra gửi kèm báo lỗi nay cũng liệt kê các bộ gõ trong danh sách (#872, #875).
- Bản IBus: trong terminal dùng xterm.js, app reset ô đúng lúc vừa gõ một chữ không còn làm chữ đó ra đôi (`dd` ra
  `đđ`) (#878).
- Trong terminal dùng xterm.js của các trình soạn code Electron (như Antigravity, VS Code, Cursor), chế độ Gõ Sen không
  còn khựng chờ hay nuốt chữ khi gõ nhanh (`xin chaof nhieefu` ra `xin chào nhiều` thay vì `xin chàoiều`), và khung chat
  hay ô soạn code cùng cửa sổ không còn nháy preedit ở cuối từ; mới thử trên Antigravity ở KDE Wayland (#867, #880).

## [1.12.2-1] — 18/11/2026

Gõ lại dấu thanh sau phụ âm cuối nay ra đúng chữ, một số từ tiếng Anh như `aface` không còn bị cắt (#835). Trên GNOME, gõ nhanh ngay sau khi mở Firefox, xoá bằng Backspace rồi gõ tiếp không còn lộn chữ (#831). Brave trên Fedora GNOME không còn mất dấu hay lộn chữ (#842). Gõ Sen trong terminal dùng xterm.js nay đúng từ đầu sau khi fcitx5 khởi động, kể cả VaultID trên GNOME; trên KDE, hai phím đầu quá nhanh vẫn có thể làm mất chữ đầu (#846, #853, #864). Menu chọn chế độ gõ đóng ngay khi click ra ngoài, kể cả click vào ô đang gõ trên KDE; nơi click không đóng được menu vẫn tự tắt sau 5 giây (#836, #840, #850).
Tải ở [ngosen-1.12.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.12.2-1).

### Sửa

- Gõ lại dấu thanh sau phụ âm cuối nay ra đúng chữ: `mooxtj` ra `một`, `toorts` ra `tốt`, `ddacxs` ra `đác`, thay vì
  `mỗ`, `tổ`, `đac` như từ bản 1.11.0. Một số từ tiếng Anh ít gặp như `aface` cũng không còn bị cắt thành `ầ` (#835).
- Trên GNOME, gõ nhanh ngay sau khi mở Firefox, xoá vài chữ bằng Backspace rồi gõ tiếp không còn thỉnh thoảng ra chữ lộn (`nam tiếig` thay vì `nam tiếng`) (#831).
- Menu chọn chế độ gõ (mở bằng `` ` ``) nay đóng ngay khi click chuột ra ngoài, thay vì chờ tới phím kế tiếp. Click lên một mục trong menu vẫn chọn mục đó. (#836).
- Trên Fedora GNOME, gõ trong Brave (như ô bình luận voz) không còn mất dấu hay lộn chữ: `oonr` ra `ổn` thay vì `ônr`, `thuwowngf` ra `thường` thay vì `thươngf` (#842).
- Trong terminal dùng xterm.js, chế độ Gõ Sen gõ `ddaay laf tieengs vieetj` → `đây là tiếng việt` đúng từ từ đầu sau khi fcitx5 khởi động; đã test trên Firefox và Epiphany ở GNOME, VaultID ở Fedora 45 GNOME 51, Firefox ở KDE Wayland khi gõ bình thường. Trên KDE, gõ hai phím đầu quá nhanh (cách nhau khoảng 50 ms, như `dd`) vẫn có thể mất chữ đầu của từ đầu tiên (#816, #846, #853, #864).
- Trên KDE, click vào ô đang gõ trong Firefox, gnome-text-editor hay Dolphin nay cũng đóng menu chọn chế độ gõ, thay vì menu đứng yên tới phím kế tiếp. (#840). Ở nơi click không đóng được menu, như Konsole, menu để yên vẫn tự tắt sau 5 giây như trước (#850).

## [1.12.1-1] — 17/11/2026

Trong Firefox, gõ mã Yahoo như `:)`, `=))` nay hiện gợi ý emoji (#819). Trên GNOME, hai lần Backspace liền ngay sau khi mở Firefox không còn mất một lần (#815), và với fcitx5 5.1.23 chỉ còn hỏng chữ đầu tiên của phiên thay vì chữ đầu sau mỗi lần bấm sang ô khác (#816, #818). Menu chọn chế độ gõ đóng lại khi bấm phím không có trong menu hoặc sau 5 giây (#814, #817). Trong Firefox, Backspace ngay sau Space đã sửa `nhưg` thành `nhưng` trả lại `nhưg` (#813). Khôi phục tệp sao lưu sửa tay không còn bỏ qua giá trị `true`, `false` hay số (#805).
Tải ở [ngosen-1.12.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.12.1-1).

### Sửa

- Trong Firefox, gõ mặt cười kiểu Yahoo như `:)`, `:))`, `=))`, `:x` nay hiện gợi ý emoji như khi gõ chữ, thay vì không ra gì (#819).
- Trên GNOME, gõ nhanh ngay sau khi mở Firefox, nhấn Backspace hai lần liền không còn mất một lần (`nam tieesng`, xoá `ng` rồi gõ lại ra `nam tiiếng`) (#815).
- Khi menu chọn chế độ gõ (mở bằng `` ` ``) đang hiện, bấm một phím không có trong menu nay đóng menu và gõ ra phím đó, thay vì menu đứng yên và phím bị nuốt. Không bấm gì thì menu tự tắt sau 5 giây (#814, #817).
- Trên GNOME với fcitx5 5.1.23, Ngó Sen nay nhớ cách xoá bằng BackSpace tới hết phiên, nên chỉ hỏng chữ đầu tiên thay vì hỏng chữ đầu sau mỗi lần bấm chuột sang ô khác trong app như VaultID (#816, #818).
- Trong Firefox trên GNOME, gõ `nhưg` rồi Space ra `nhưng`, nhấn Backspace ngay sau đó nay trả lại đúng `nhưg` thay vì chỉ xoá dấu cách (#813).
- Khôi phục từ tệp sao lưu sửa tay có giá trị viết `true`, `false` hay số không còn báo xong mà bỏ qua các mục đó: nay các giá trị này được khôi phục, còn giá trị là danh sách thì cửa sổ báo tệp hỏng trước khi ghi gì. Tệp do Ngó Sen tự xuất vẫn khôi phục như trước. Chỉ thử bằng unit test, chưa thử với fcitx5 thật (#805).

## [1.12.0-1] — 16/11/2026

Gợi ý emoji khi gõ: gõ xong `cười`, `con mèo`, `haha` hay mã Yahoo Messenger như `=))` là emoji hiện cạnh con trỏ, bấm Tab để chọn; trang Emoji mới trong cửa sổ cài đặt liệt kê mọi emoji kèm từ gợi ý, và chế độ Chọn Emoji cũ được thay bằng tính năng này (#788, #791, #792, #793, #795). Cửa sổ cài đặt tự mở trang Kiểm tra máy khi còn bước làm không gõ được tiếng Việt, khi đã đăng nhập lại mà thiết lập vẫn chưa có tác dụng, và sau lần cài đầu bằng lệnh cài một dòng (#798, #801, #802, #806).
Tải ở [ngosen-1.12.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.12.0-1).

### Thêm

- Gợi ý emoji khi gõ: gõ xong `cười`, `con mèo`, `cảm ơn`, `haha` hay `:)` là hiện `Tab: 😂 …` cạnh con
  trỏ. Bấm Tab để đánh số (kèm dòng nhắc phím), rồi 1–5 chọn một emoji; Tab, Space hoặc Enter lấy emoji đầu, Esc giữ nguyên
  chữ. Chữ thường giữ lại và emoji thêm vào sau; `haha` và `:)` được thay bằng emoji. Gõ không dấu như
  `cuoi` vẫn ra, còn `cho`, `meo` thì không, vì đó đã là chữ tiếng Việt. Cờ hiện khi tên nước viết hoa
  (`Việt Nam`, `Pháp`). Hiện với giao diện fcitx5 mặc định và extension Input Method Panel trên GNOME;
  không hiện ở ô mật khẩu, terminal, thanh địa chỉ. Tuỳ chọn "Gợi ý emoji khi gõ" nằm trong nhóm Gõ nhanh, mặc định bật (#110, #788).
- Phím `w` trong menu `` ` `` nay bật/tắt gợi ý emoji cho app đang dùng, giống Vim mode; chế độ gõ của app
  giữ nguyên (#110, #791).
- Gợi ý emoji thêm khoảng 460 từ lấy theo tên emoji, như `máy bay` ✈️, `xe máy` 🏍️, `cơm` 🍚, `bóng đá` ⚽, và 86 mã
  Yahoo Messenger như `=))`, `:x`, `:">`, `@};-`, bấm Tab là mã thành emoji. Tuỳ chọn "Mã emoji Yahoo Messenger"
  mặc định bật (#110, #792).
- Tuỳ chọn "Khi chọn emoji": "Đặt sau từ" (`cười 😂`, như trước) hoặc "Thay luôn từ" (`😂`); `máy bay` được thay
  cả hai chữ. `haha` và `:)` thì luôn được thay (#110, #793).
- Trang Emoji mới trong cửa sổ cài đặt: các tuỳ chọn emoji, danh sách app đã tắt emoji kèm nút bật lại, và bảng
  mọi emoji kèm từ gợi ý. Bấm một từ để tắt hay bật, thêm từ của riêng mình, "Như cũ" để trả về từ có sẵn; tìm
  theo từ, lọc theo nhóm (#110, #795).
- Cửa sổ cài đặt mở thẳng trang Kiểm tra máy lần đầu mở, và khi còn bước làm không gõ được tiếng Việt (fcitx5
  không chạy, chưa thêm Ngó Sen, fcitx5 chạy từ trước lúc cài Ngó Sen, app chưa nhận bộ gõ…): báo ngay lần phát
  hiện, rồi nhắc lại sau 3, 6, 12… lần mở cho tới khi sửa xong. Cảnh báo vàng khác thì không tự mở (#798).
- Trang Kiểm tra máy báo đỏ "Đã đăng nhập lại nhưng thiết lập vẫn chưa có tác dụng" khi bước chờ đăng nhập lại vẫn
  còn sau khi đã đăng xuất rồi đăng nhập lại (hoặc khởi động lại máy), và tự mở trang để nhắc gửi kết quả cho Ngó Sen (#801).
- Lần cài đầu bằng lệnh cài một dòng, cửa sổ cài đặt tự mở trang Kiểm tra máy để xem còn bước nào chưa xong:
  mở ngay nếu fcitx5 đang chạy, không thì mở một lần ở lần đăng nhập sau. Cập nhật thì không mở (#802).

### Thay đổi

- Bỏ nhãn "(thử nghiệm)" sau ba tuỳ chọn "Tự viết hoa đầu câu", "Hai dấu cách thành dấu chấm" và "Tự viết hoa chữ đầu văn bản và đầu dòng" trên trang Gõ chữ trong cửa sổ cài đặt; mặc định giữ nguyên (#796).

### Bỏ

- Chế độ Chọn Emoji (gõ tên tiếng Anh rồi chọn emoji) được thay bằng gợi ý emoji khi gõ. Ai đang dùng chế độ
  này, chung hay riêng cho một app, được chuyển sang Gõ Sen. Ngó Sen không còn cần addon emoji của fcitx5
  (#110, #791).

## [1.11.2-1] — 16/11/2026

Chữ không phải tiếng Việt mà vẫn đúng luật đánh vần, như `rose`, `Sose`, nay hiện đúng phím đã gõ ngay lúc gõ; BackSpace sau chữ như vậy chỉ xoá phím cuối, và nhấn Ctrl đổi chữ qua lại giữa phím đã gõ và chữ có dấu (#764, #799, #800). Trong Firefox trên Linux Mint, chữ gõ ngay sau khi mở Firefox không còn thỉnh thoảng mất chữ `n` tự thêm (#804). Trên GNOME dùng IBus, nhấn Backspace trong lúc chờ app báo chữ không còn làm mất dấu hay đặt dấu nhầm từ (#785, #787), ô chat Lark không còn ra `Viĩnh` khi gõ `Vinxh` (#790), và trên GNOME 50.0–50.3 phím Backspace gõ sau khi GNOME làm mất Backspace của Ngó Sen không còn tới thẳng Firefox (#789).
Tải ở [ngosen-1.11.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.11.2-1).

### Sửa

- Trong Firefox trên Linux Mint, chữ đầu tiên gõ ngay sau khi mở Firefox không còn thỉnh thoảng mất chữ `n` tự thêm, như `cuxg` ra `cũg` thay vì `cũng`; nhấn Ctrl hai lần sau `tunx` nay cũng trở lại `tunx` như trên Ubuntu. Đã thử trên máy ảo Linux Mint 22.1: 10 lần mở Firefox rồi gõ `cuxg khoog`, cả 10 lần ra `cũng không` (bản trước 1/10 ra `cũg`), và `tunx` Ctrl Ctrl đúng 2/2 (#804).
- Trong Firefox, nhấn Ctrl hai lần sau chữ đang hiện đúng phím đã gõ, như `tunx`, nay đổi thành `tũn` rồi trở lại `tunx` như trong Chrome, thay vì giữ `tũn`. Đã thử Firefox trên máy ảo Ubuntu 24.04 và Linux Mint 22.1, mỗi máy 2/2 (#800).
- Trên fcitx5 của Ubuntu, Mint và Fedora, nhấn Ctrl sau chữ đang hiện đúng phím đã gõ, như `tunx`, nay đổi ngay thành `tũn`; trước đây thường không đổi, và nhấn Ctrl lần hai có khi bỏ luôn lần đổi đầu. Các việc bộ gõ hẹn làm ngay, như đổi dấu sau Enter, cũng không còn trễ tới 250 ms. Đã thử Firefox và Chrome/Chromium trên máy ảo Ubuntu 24.04 và Linux Mint 22.1: nhấn Ctrl một lần và hai lần, đúng 16/16 (#799).
- Trên GNOME dùng IBus, trong app báo chữ chậm (copy wait), sau khi kết thúc từ bằng cách di chuyển con trỏ, gõ `dd` thành `đ` rồi nhấn nhanh Backspace xoá hết từ trong lúc chờ, phím dấu gõ tiếp ngay sau từ trước nay đặt dấu lên từ đó: `ca` rồi `s` thành `cá`, không còn thành `cas`. Chỉ thử với app giả trong unit test, chưa thử app thật (#785).
- Trên GNOME dùng IBus, trong ô chat của Lark mở bằng Helium, gõ `Vinxh` không còn ra `Viĩnh`: ô này chỉ xoá một trong hai chữ bộ gõ xin xoá qua surrounding text, nay bộ gõ thấy chữ còn sót, xoá lại bằng BackSpace và gõ lại cho đúng `Vĩnh`. Chỉ thử với app giả trong unit test, chưa thử lại trong Lark (#790).
- Trên GNOME dùng IBus, trong app báo chữ chậm, nhấn Backspace trong lúc chờ để xoá phím thừa sau từ (như `thuwcx` rồi Backspace) nay khôi phục từ có dấu như khi không phải chờ: gõ tiếp `j` ra `thực`, không còn thành `thuực`. Chỉ thử với app giả trong unit test, chưa thử app thật (#787).
- Trên GNOME 50.0–50.3, khi GNOME làm mất các phím Backspace Ngó Sen gửi, phím Backspace gõ sau đó không còn bị extension chuyển thẳng tới app mà Ngó Sen không biết: trong Firefox, `thuwcx` rồi Backspace, `j` không còn ra `tực`. Đã thử Firefox trên Ubuntu 26.04 GNOME 50.1 (#789).
- Gõ chữ không phải tiếng Việt mà vẫn đúng luật đánh vần, như `rose`, `case`, `Sose`, nay hiện đúng phím đã gõ ngay khi không còn từ nào trong từ điển bắt đầu như vậy, thay vì hiện `roé`, `caé`, `Soé` tới khi nhấn Space; gõ `roses`, `cases` không còn mất chữ `s` thứ hai. BackSpace sau chữ như vậy chỉ xoá phím cuối (`Sose` rồi BackSpace ra `Sos`), và gõ tắt vẫn chạy khi phím dấu lặp lại trả về đúng từ khoá. 16 từ tiếng Anh thông dụng nay ra đúng, như `moses`, `pierre`, `poisson`. Muốn giữ dấu cho chữ đang hiện đúng phím, như `tunx` thành `tũn`, thì nhấn Ctrl; nhấn tiếp thì đổi qua lại giữa phím đã gõ và chữ có dấu (#764).

## [1.11.1-1] — 15/11/2026

Nhấn Space sau từ kéo dài khi chat nay giữ nguyên chữ đang hiện, như `ừaaa`, `ờaaa`, `khônggg` (#768). Sửa lỗi mất chữ kéo dài sau khi máy bận và giảm mất chữ khi máy rất bận trên GNOME trong app như ô chat Antigravity (#767, #773); sửa lỗi chữ mới đến trước BackSpace trong Firefox trên Linux Mint bằng cách xoá qua surrounding text (#766). Sửa lỗi gõ sai ngay khi mở Firefox bản snap trên Ubuntu bằng cách chờ chữ đã gửi hiện lên rồi xoá qua surrounding text, đồng thời không để một lần kiểm tra sai làm các window mở sau chuyển sang xoá bằng BackSpace (#778, #780, #781). Trong Chromium trên X11, lệnh hoặc đường dẫn bắt đầu bằng `/` không còn bị đổi dấu sau khi xoá hết ô bằng Ctrl+A rồi BackSpace (#775). Trong Luckysheet trên Chrome ở GNOME, chuyển cell rồi gõ từ mới không còn bị giữ nguyên phím Telex vì bộ gõ tưởng vẫn đang gõ tiếp từ cũ (#782). Trang Kiểm tra máy không còn báo gói do distro đóng gói là “không nhận version mới” (#774); lệnh cài trên Debian và distro dựa trên Debian báo trước khi thay gói của distro bằng gói Ngó Sen, README hướng dẫn quay lại gói của distro và link cập nhật mở đúng mục (#776). Trang cài đặt Qt và GTK nay báo cần khởi động lại fcitx5 khi Ngó Sen đang chạy là bản cũ hơn cửa sổ cài đặt (#777).
Tải ở [ngosen-1.11.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.11.1-1).

### Thay đổi

- Lệnh cài một dòng trên Debian và distro dựa trên Debian nay báo trước khi thay gói `fcitx5-ngosen` của distro bằng gói Ngó Sen: từ đó apt chỉ lấy version mới từ Ngó Sen. README có thêm mục "Gói của distro" chỉ cách quay lại gói của distro, và link "cập nhật bằng trình quản lý gói" trong lệnh cài và trang Kiểm tra nay mở đúng mục trong README thay vì đầu trang (#776).

### Sửa

- Trên GNOME, sau vài giây máy bận, gõ trong app như ô chat Antigravity không còn mất chữ mãi tới khi bấm sang chỗ khác hoặc khởi động lại fcitx5: bộ gõ nay chờ app như cũ khi app theo kịp, và không đánh dấu app là hỏng vì chính phím BackSpace của mình tới muộn (#362, #767).
- Trên GNOME khi máy rất bận, gõ trong app như ô chat Antigravity ít mất chữ hơn: bộ gõ chờ app gửi lại nội dung ô lâu hơn (tới 0,7 giây, chỉ với app đã từng gửi kịp, kể cả sau khi chuyển window), thay vì xoá bằng BackSpace dễ tới sau chữ mới; thử trên máy ảo bị dồn vào một lõi, chữ sai giảm từ 62/255 xuống 5/255 (#362, #773).
- Trong ô soạn thảo rich text (contenteditable) trên Firefox ở Linux Mint 22.1 (Cinnamon, X11), dùng fcitx5 GTK module, Gõ Sen không còn làm hỏng từ cuối do chữ mới đến trước các phím BackSpace xoá chữ cũ: gõ `tienf nguyenx luanj ` giờ ra `tiền nguyễn luận`, không còn thành `tiền nguyễn luạnậ`; Ngó Sen tiếp tục xoá qua surrounding text thay vì BackSpace. Thử trên Mint 22.1 với Firefox 157, mỗi bản 40 lần: lỗi này xảy ra 2/40 lần ở version 1.10.1 và 0/40 lần sau khi sửa; một lần khác vẫn mất dấu thanh do Firefox báo sai vị trí con trỏ (#766).
- Trong Chromium trên X11, Gõ Sen không còn đổi `/cost` thành `/cót` khi gõ sau khi xoá hết ô bằng Ctrl+A rồi BackSpace: lệnh hoặc đường dẫn bắt đầu bằng `/` giờ giữ nguyên phím đã gõ. Trước đây lần đầu sau khi mở trang vẫn đúng, từ lần xoá thứ hai thì sai. Thử trên Linux Mint 22.1 Cinnamon với Chromium 154, mỗi bản 10 lần: trước sai 9/10, nay đúng 10/10 (#775, sửa tiếp #718).
- Nhấn Space sau từ kéo dài khi chat nay giữ nguyên chữ đang hiện: Telex `uwfaaa` giữ `ừaaa` thay vì thành `ừa â`, `owfaaa` giữ `ờaaa`, `muwaaaa` giữ `mưaaaa`, `khoonggg` giữ `khônggg`; sửa lỗi từ version 1.11.0-1 (#757), áp dụng cả với VNI `u72aaa`. Chỉ giữ khi phần gõ thêm có ít nhất hai chữ cái giống nhau và từ đang hiện kết thúc bằng ít nhất ba chữ cái ấy; `đượcd`, `đượcc` vẫn thành `được`, còn `cáioo` vẫn tách thành `cái ô` (#768).
- Gói Ngó Sen do distro đóng gói (như gói trong kho Debian) không còn bị trang Kiểm tra máy báo "không nhận version mới" và chỉ cách thêm repo Ngó Sen: distro tự đưa version mới qua cập nhật hệ thống. Người đóng gói bật cờ `NGOSEN_DISTRO_PACKAGE` khi build (#774).
- Cập nhật package có cài đặt mới mà chưa khởi động lại fcitx5 thì trang cài đặt trong cửa sổ Qt và GTK (như trang Chuyển mã của 1.11.0) chỉ hiện tiêu đề, không nói vì sao; nay trang báo Ngó Sen đang chạy là bản cũ hơn cửa sổ cài đặt và cần khởi động lại fcitx5 (#777).
- Trong Firefox bản snap trên Ubuntu 24.04 (GNOME), dùng fcitx4 GTK module đi kèm snap, Gõ Sen không còn gõ sai ngay sau khi mở Firefox do chữ mới đến trước BackSpace xoá chữ cũ: gõ `sose2026` giờ ra `sose2026`, không còn thành `soése026` hay `sóse2026`; Ngó Sen xoá qua surrounding text, kể cả khi Firefox chưa kịp báo lần sửa trước. Thử trên Ubuntu 24.04 với Firefox 159, mỗi lần mở Firefox mới rồi gõ `sose2026 tooi2 `: version 1.11.0-1 sai 3/10, sau khi sửa đúng 20/20 trong một đợt thử, nhưng đo lại trên gói 1.11.1 vẫn sai 4/10; phần còn lại sửa ở #780 (#778).
- Trong Firefox bản snap trên Ubuntu (dùng fcitx4 GTK module đi kèm), Gõ Sen không còn xoá nhầm chữ khi gõ ngay sau khi mở Firefox, lúc Firefox còn bận và áp dụng lệnh xoá qua surrounding text trước cả chữ đã gửi trước đó: Gõ Sen nay chờ tới 0,7 giây cho Firefox hiện phần đã gửi rồi mới xoá. Thử trên Ubuntu 24.04 với Firefox snap 159, 20 lần mở Firefox mới gõ `sose2026 tooi2 `: riêng bản sửa này vẫn sai 4/20, 3 lần trong đó do lỗi sửa ở #781 (#770, #780).
- Trong Firefox bản snap, sau một lần kiểm tra sai ngay khi mở, Gõ Sen không còn chuyển sang xoá bằng BackSpace tới hết phiên fcitx5: BackSpace ở đó có thể tới sau chữ mới, khiến các window mở sau gõ `sose2026` thành `sóse2026` hoặc `soése026` (3/14 lần sau khi chuyển). Nay việc chuyển chỉ áp dụng cho window đó, và Firefox trả lời chậm lúc còn bận không còn gây chuyển. Thử cả hai bản sửa trên Ubuntu 24.04 với Firefox snap 159, 20 lần mở Firefox mới: đúng 20/20, nhưng đợt này Firefox không khởi động chậm lần nào (#770, #781).
- Trong Luckysheet trên Chrome ở GNOME, gõ `tieengs` trong một cell, click sang cell khác rồi gõ `vieetj`, Gõ Sen không còn ra `vieetj` thay vì `việt`: Luckysheet dùng chung một ô soạn thảo cho mọi cell, nên Gõ Sen tưởng vẫn đang gõ tiếp từ cũ; nay Gõ Sen bắt đầu từ mới trong cell mới. Thử trên Ubuntu 24.04 với Chrome 156, 5 lần: trước đúng 0/5, nay 5/5. Chưa che: nếu gõ phím dấu trước khi trang kịp báo cell mới, từ vẫn giữ nguyên như đã gõ (#782).

## [1.11.0-1] — 14/11/2026

Chuyển mã chữ bôi đen bằng phím tắt tự đặt trong trang Chuyển mã mới (#748, #750, #751). Gõ thêm phím thừa vẫn giữ dấu (#756); nhấn Space tách `côngty` thành `công ty` hoặc bỏ phím thừa ở `đượcd` (#757), đổi `nhưg`, `khôg`, `đúg` thành `nhưng`, `không`, `đúng` (#760). Menu khay có mục Tiếng Việt luôn hiện ở đầu, nhớ lựa chọn cho từng app (#749); fcitx5 dùng ít RAM hơn khoảng 3 MB (#754). Sửa lỗi sót dấu thanh và chữ đầu khi chuyển cell trong bảng tính web (#732, #735, #755), mất chữ hoặc đảo chữ trong Firefox trên GNOME (#739, #741, #745), chữ cũ chớp khi thêm dấu (#747), lỗi giữ nguyên phím Telex sau Alt+Tab chuyển window (#743, #759, #761), và đặt dấu thanh sau phụ âm cuối ngoài quy tắc khi từ có trong từ điển, như `peks` thành `pék` khi nhấn Space, dấu câu hoặc Enter (#753).
Tải ở [ngosen-1.11.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.11.0-1).

### Thêm

- Chuyển mã chữ bôi đen bằng phím tắt: bôi đen đoạn chữ gõ bằng TCVN3, VNI… rồi bấm phím, chữ được đổi sang bảng mã đã chọn, có thể đổi chữ hoa, chữ thường hoặc bỏ dấu. Phím tắt chưa đặt sẵn, đặt ở trang Chuyển mã mới trong cửa sổ cài đặt; trang này còn có hai ô để dán chữ vào và chuyển ngay tại chỗ. Bấm phím khi chưa bôi đen gì thì chỉ hiện thông báo, không chèn chữ (#748, #750, #751).

### Thay đổi

- Trang Kiểm tra máy và cửa sổ cài đặt gọi extension GNOME bằng đúng tên trong app Extensions (Ngó Sen GNOME fixes), không còn lúc gọi "bản sửa" lúc gọi "extension GNOME"; ô gõ thử ghi "Gõ thử ở đây" thay cho "Test gõ ngay tại đây", và định dạng ngày ghi "$DATE trong gõ tắt" như định dạng giờ (#744).
- Thêm mục “✔ Tiếng Việt” / “✖ Tiếng Việt” luôn hiện ở đầu menu khay fcitx5 để chuyển ngôn ngữ khi không dùng được `Ctrl + Shift`, ghi nhớ lựa chọn cho từng app qua các lần khởi động lại (#749).
- Danh sách từ tiếng Anh và từ điển tiếng Việt của Ngó Sen nay cất gọn hơn, giúp fcitx5 dùng ít RAM hơn khoảng 3 MB (danh sách tiếng Anh từ 2,8 MB xuống 1,1 MB, từ điển tiếng Việt từ 1,4 MB xuống 0,2 MB), cách gõ không đổi (#754).
- Gõ thêm phím không ghép được vào từ tiếng Việt nay giữ dấu: Telex `dduowjcd` hoặc VNI `d9u7o7c5d` ra `đượcd` thay vì trả về phím thô; Backspace xoá `d`, còn `được`. Phím còn là đầu từ tiếng Anh hoặc từ quen dùng như axit, photoshop, lastname vẫn hiện như gõ; không áp dụng cho từ viết toàn chữ hoa (#756).
- Nhấn Space sau từ có phím thừa nay tách thành hai từ nếu phần thừa là từ tiếng Việt (`côngty` → `công ty`), hoặc bỏ phần thừa (`đượcd` → `được`); nhấn Backspace ngay sau đó khôi phục đúng nội dung đã gõ. Telex giữ chữ số phía sau (`đượcd2`), còn VNI bỏ cả chữ số vì đó là phím gõ. Các từ thường viết liền như `lênin`, `mômen` vẫn giữ nguyên. Chỉ áp dụng khi nhấn Space, không áp dụng với Enter, dấu câu, ô mật khẩu, bảng mã không phải Unicode hoặc Preedit khi app không cung cấp văn bản quanh con trỏ (#757).
- Gõ tắt `ng` bằng `g` sau phần từ đã có dấu như `nhưg`, `khôg`, `đúg` (Telex `nhuwg`, `khoog`, `ddugs`), nhấn Space nay ra `nhưng`, `không`, `đúng` thay vì mất `g` như từ #757 (`nhưg` thành `như`); Backspace ngay sau đó khôi phục đúng nội dung đã gõ. Chỉ áp dụng trong các trường hợp xử lý Space của #757; nếu chưa có dấu lúc gõ `g`, như `cũg` gõ bằng `cugx`, vẫn giữ nguyên (#760).

### Sửa

- Trong bảng tính web Univer trên Chrome ở GNOME, Gõ Sen không còn bỏ sót phím dấu thanh gõ sau trong từ: gõ `tieengs`, `vieetj`, `laf` giờ ra `tiếng`, `việt`, `là`, không còn thành `tiêngs`, `viêtj`, `laf` (#732).
- Trong Firefox trên GNOME, Gõ Sen không còn xoá mất chữ cái trước từ khi gõ nhanh rồi bấm BackSpace ngay sau một chữ: gõ `tieesng`, hai BackSpace, `ng` giờ ra `tiếng`, không còn thành `ieesnng` (#739).
- Trong các bảng tính web Handsontable và AG Grid trên Firefox ở KDE Plasma, Gõ Sen không còn bỏ sót phím đầu sau khi chuyển cell bằng Enter: gõ `ddaay` trong cell mới giờ ra `đây`, không còn thành `ddây` (#735, sửa tiếp #730).
- Trong Firefox trên GNOME, Gõ Sen không còn đảo thứ tự chữ khi gõ nhanh với hai BackSpace liền nhau: gõ `tieesng`, hai BackSpace, `ng` giờ ra `tiếng`, không còn thành `tieesgn` hay `tiees ng` (#741).
- Trong Firefox trên GNOME khi tắt extension Ngó Sen, Gõ Sen không còn xoá mất chữ cái sau từ khi đổi dấu thanh hai lần liền trên trang web đang bận: gõ `nguwxs` giữa `xin chào` trước có thể thành `xin ngữứ hào` rồi ô ngừng gõ tiếng Việt tới khi khởi động lại fcitx5; nay khi nhận ra con trỏ bị lệch, Gõ Sen giữ nguyên phím vừa gõ, thành `ngữs` để người dùng thấy và sửa, ô vẫn gõ được tiếng Việt và các lần sửa tiếp trong ô chờ lâu hơn để tránh lặp lại lỗi (#745).
- Trong Firefox trên GNOME khi tắt extension Ngó Sen, Gõ Sen nay đo tốc độ trang web hiện chữ để điều chỉnh khoảng chờ giữa xoá chữ cũ và gõ chữ mới khi thêm dấu thanh: khoảng 15 ms trên trang nhàn nên chữ cũ gần như không còn chớp, tăng tới khoảng 75 ms trên trang bận để chữ mới không đến trước khi xoá xong. Trước đây, khoảng chờ cố định 30 ms khiến chữ cũ chớp trên trang nhàn và vẫn có thể gõ sai dấu trên trang bận; nay thử trên trang bận ra đúng dấu 20/20 lần, so với 16/20 lần ở version 1.10.1 (#747).
- Trong Firefox ở GNOME, Gõ Sen giảm lỗi giữ nguyên phím Telex khi gõ ngay sau Alt+Tab chuyển window: gõ `nguwx` giờ ra `ngữ`, không còn thành `nguwx`, nhưng lỗi vẫn có thể xảy ra nếu nhấn và thả phím đầu quá nhanh (#743).
- Trong Gõ Sen và Preedit, khi gõ Telex với phím dấu thanh sau phụ âm cuối ở từ có vần ngoài quy tắc tiếng Việt thông thường, Ngó Sen nay đặt dấu lên nguyên âm nếu từ có trong từ điển: gõ `peks`, `tehr` rồi Space, dấu câu hoặc Enter giờ ra `pék`, `tẻh`, không còn thành `peks`, `tehr`; trong lúc gõ vẫn hiện nguyên phím đã gõ (#753).
- Trong các bảng tính web Handsontable, jspreadsheet và AG Grid trên Chromium ở X11, Gõ Sen không còn bỏ sót chữ đầu sau khi chuyển cell bằng Enter, Tab hoặc phím mũi tên: gõ `ddaay` trong cell mới giờ ra `đây`, không còn thành `ddây` (#755).
- Trong Firefox trên GNOME, Gõ Sen sửa tiếp lỗi giữ nguyên phím Telex khi gõ ngay sau Alt+Tab chuyển window: gõ `nguwx` vào giữa `xin chào` giờ ra `ngữ`; thử trên máy ảo Ubuntu 24.04 GNOME 46 và Ubuntu 26.04 GNOME 50 dùng IBus qua GNOME Shell, tắt extension Ngó Sen, đều đúng 20/20 lần, so với 0/20 lần trước khi sửa (#759, #761, sửa tiếp #743).

## [1.10.1-1] — 12/11/2026

Trên GNOME, Gõ Sen không còn làm từ đang gõ chớp ở dạng chưa đổi dấu hoặc chữ trong các app ngoài nhóm Firefox (#720), preedit trong ô tìm kiếm Dolphin trên KDE Plasma Wayland không còn mất chữ khi app làm mới ô tìm kiếm (#722, sửa #717), bảng tính web như Handsontable, jspreadsheet và AG Grid trên Chrome và Firefox ở GNOME không còn bỏ sót phím đầu sau khi chuyển cell (#730), Lark Base trên Chrome ở GNOME không còn lưu mất dấu (#728), cửa sổ cài đặt Qt trên Fedora 44 và các distro có PyQt6 6.11 không còn crash khi đóng (#731, sửa #729).
Tải ở [ngosen-1.10.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.10.1-1).

### Sửa

- Trên GNOME, Gõ Sen không còn làm từ đang gõ chớp ở dạng chưa đổi dấu hoặc chữ khoảng 30 ms mỗi lần sửa từ (từ version 1.8): thay đổi hiện ngay trong Chromium, Chrome, VS Code, Thunderbird, GNOME Text Editor, LibreOffice Writer và các app khác. Firefox và các trình duyệt dựa trên Firefox (Zen, LibreWolf…) vẫn giữ khoảng chờ ngắn để tránh lệch con trỏ, làm hỏng từ (#720).
- Ở chế độ Preedit trên KDE Plasma Wayland, chữ đang gạch chân trong ô tìm kiếm của Dolphin (Ctrl+F) không còn bị mất khi app làm mới ô tìm kiếm: gõ chậm `tôi là ai` ra đủ `tôi là ai`, không còn ra `tôi à i` (#722, sửa #717).
- Trong các bảng tính web mở trình sửa cell ngay từ phím đầu như Handsontable, jspreadsheet và AG Grid trên Chrome và Firefox ở GNOME, Gõ Sen không còn bỏ sót phím đầu sau khi chuyển cell bằng Enter, Tab hoặc Down: gõ `ddaay` trong cell mới giờ ra `đây`, không còn thành `ddây` (#730).
- Trong Lark Base trên Chrome ở GNOME, Gõ Sen không còn làm ô lưu mất dấu dù lúc gõ chữ trông vẫn đúng: gõ `tieengs`, `ddaay`, `laf` rồi Enter hoặc click sang ô khác giờ lưu `tiếng`, `đây`, `là`, không còn thành `tiêng`, `đay`, `la` (#728).
- Cửa sổ cài đặt Ngó Sen giao diện Qt trên Fedora 44 và các distro có PyQt6 6.11 nay thoát bình thường khi đóng, không còn crash khiến hệ thống báo lỗi core dump dù cài đặt đã được lưu (#731, sửa #729).

## [1.10.0-1] — 12/11/2026

Vim mode cho từng app trong menu chế độ, để lệnh Vim đi qua nguyên vẹn và từ đầu tiên sau khi vào insert mode có dấu ngay (#302, #587). Từ bắt đầu bằng `/` giữ nguyên như gõ, cho lệnh chat và đường dẫn trong terminal, kể cả trong Firefox (#312, #716, #718, #719, #721). Gõ Telex quên mũ hoặc móc như `tienf`, `Nguyenx` vẫn ra tiền, Nguyễn (#696); các tên như plông, Mnông, Đakrông gõ ra đúng chữ (#706, #708). Terminal hỏi password ẩn chữ thì tự ngừng gõ tiếng Việt (#106, #645). Icon khay có cỡ Lớn và icon kiểu trơn cao bằng ô (#675, #671). Lệnh cài tự thêm repo APT (#654), repo có thêm gói `wl-ngosen` (#702, #703), trang Kiểm tra máy hiện version và trạng thái repo (#657). Bảng tính Lark trên Chrome không còn quên chữ đầu sau khi chuyển ô (#704); BackSpace sau chữ `d` thừa không còn mất nét của `đ` (#712).
Tải ở [ngosen-1.10.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.10.0-1).

### Thêm

- Tuỳ chọn "Cỡ biểu tượng khay" ở trang Giao diện: chọn Lớn thì biểu tượng ngó sen to hơn trong ô của
  nó trên khay, ví dụ trên KDE cao 20 px thay vì 16 px. Trên GNOME không đổi, vì biểu tượng đã đầy ô.
  Chỉ áp dụng khi bật "Sử dụng biểu tượng trạng thái Ngó Sen" (#675).
- Gõ nguyên từng phím cho từ bắt đầu bằng `/` ở đầu dòng hoặc ngay sau dấu cách trong cả Gõ Sen và
  Preedit, để gõ lệnh chat (Claude Code, Slack, Discord) và đường dẫn trong terminal: `/cost` không còn
  thành `/cót`, `cd /usr/share` không còn thành `cd /ủ/share`, kể cả trong Firefox. Tuỳ chọn "Gõ thô sau
  dấu / đầu từ (lệnh, đường dẫn)" nằm trong nhóm Gõ nhanh ở trang Gõ chữ, mặc định bật (#312, #716, #718, #719, #721).
- Trang Kiểm tra máy hiện version Ngó Sen đang chạy và trạng thái bật repo: đã bật thì nhận version mới khi cập nhật hệ thống; chưa bật thì báo không nhận version mới, lỗi có thể đã được sửa và có link “Cách nhận version mới”. Văn bản báo lỗi cũng ghi trạng thái repo (#657).
- Tự ngừng gõ tiếng Việt khi terminal hỏi password ẩn chữ: giữ nguyên phím, không ghi nhật ký gõ; xong tự bật lại, không cần cài đặt. Riêng sudo trên Linux Mint hiện dấu * chưa nhận ra, cần dùng phím chuyển Anh/Việt để chuyển sang tiếng Anh (#106, #645)
- Thêm Vim mode cho từng app trong menu `, dùng phím tắt `v`, hiện `[v] Vim mode: bật` / `[v] Vim mode: tắt`.
  Ngó Sen nhớ bật/tắt riêng cho từng app; có thể ẩn mục này hoặc đổi phím ở trang Phím tắt, nhóm Đổi chế độ.
  Dùng được với cả Gõ Sen và Preedit, cho các app dùng phím Vim: nvim/vim trong terminal, Claude Code,
  Antigravity, plugin Vim của Obsidian và plugin Vim của JetBrains IDE. Khi bật, sau Esc hoặc Ctrl+[,
  Ngó Sen cho các lệnh Vim đi qua nguyên vẹn; từ đầu tiên gõ sau lệnh vào insert mode (`i`, `a`, `o`, `ciw`…)
  có dấu ngay. Trước đây, từ này còn nguyên như `tieengs`; trong Preedit, phím lệnh còn bị giữ lại hoặc
  biến thành chữ, như `dd` thành `đ`. Trong terminal, dù tắt Vim mode, Ngó Sen vẫn nhận ra khi gõ `vim`
  hay `nvim` ở shell rồi nhấn Enter, kể cả khi thêm `sudo`, để từ đầu tiên gõ trong file cũng có dấu.
  Thoát Vim bằng `:q`, `:wq`, `ZZ` thì gõ lại bình thường. Chưa xử lý phím Esc được đổi thành chữ như `jk`.
  Nếu mở Vim từ lịch sử shell bằng mũi tên lên, qua alias hoặc `git commit`, hãy bật Vim mode cho terminal (#302, #587).
- Lệnh cài một dòng nay tự thêm repo APT trên Debian, Ubuntu và các distro dựa trên chúng để nhận version mới khi cập nhật hệ thống. Máy đã cài bằng lệnh này trước đây có thể chạy lại để thêm repo. (#654)
- Gõ Telex quên mũ hoặc móc ở những vần luôn có chúng nay vẫn ra chữ đúng khi chốt bằng dấu cách, dấu câu
  hoặc Enter: `tienf` ra tiền, `viecj` ra việc, `Nguyenx` ra Nguyễn, `luanj` ra luận, `ruouj` ra rượu, thay vì
  trả về phím đã gõ. Áp dụng cho 25 vần như iên, uyên, ênh, uân, ưu, ươp, chỉ khi chữ có dấu thanh gõ bằng
  s/f/r/x/j, các nguyên âm gõ liền nhau và chữ có trong từ điển. Tám từ tiếng Anh gõ giống chữ thiếu mũ vẫn
  giữ nguyên, như `hues`, `yens`, `techs`, nên huế và yến vẫn phải gõ đủ (`huees`, `yeens`). VNI và VIQR
  chưa có, vì ở đó dấu thanh là chữ số và dấu câu (#696).
- Repo APT, pacman, zypper chung của Ngó Sen có thêm gói `wl-ngosen`, bản chạy thẳng trên Wayland cho niri, Sway,
  Hyprland; cài bằng cùng lệnh, chỉ đổi tên gói (#702).

### Thay đổi

- Tên riêng có trong từ điển nhưng mở đầu bằng phụ âm ghép tiếng Việt không có, như plông, drăng, xtiêng,
  Hrê, Brâu, nay gõ được thay vì bị trả về phím đã gõ. Từ tiếng Anh thông dụng vẫn được ưu tiên: khi phím
  đã gõ còn là đầu một từ tiếng Anh thì vẫn hiện nguyên như gõ, nên `draw` vẫn là draw, gõ tiếp `drawng`
  mới thành drăng, và `broom` vẫn ra broom chứ không ra brôm. Cần bật kiểm tra chính tả bằng từ điển (mặc
  định bật) (#706).
- Từ điển có thêm 44 âm tiết trong tên xã, phường và dân tộc, như Đakrông, Mnông, kmăl, knốp, khươl, nên
  các tên này nay gõ ra đúng chữ thay vì bị trả về phím đã gõ (#708).
- Icon khay kiểu trơn (V, E, mặt cười, khi tắt "Sử dụng biểu tượng trạng thái Ngó Sen") nay cao bằng ô ngó sen, trước chỉ khoảng hai phần ba. Trên GNOME cần đăng xuất rồi đăng nhập lại mới thấy (#671).

### Sửa

- Gỡ bằng lệnh cài mà máy còn gói `wl-ngosen` thì giữ repo Ngó Sen, để `wl-ngosen` tiếp tục nhận version mới, như
  với `ibus-ngosen` (#703).
- Bảng tính Lark trên Chrome: chữ đầu tiên gõ ngay sau khi chuyển ô không còn bị quên: gõ `caau` ra `câu`, không còn giữ nguyên `caau` (#704).
- Gõ thừa chữ `d` sau một chữ có `đ` (kiểu `dduowjcd`) rồi bấm BackSpace không còn mất nét của `đ`: ra `được`, không còn ra `dược` (#712).

## [1.9.3-1] — 11/11/2026

Bảng tính Lark trên Brave/Chrome không còn mất chữ khi chuyển ô nhanh (#681) và không còn lặp chữ đầu trên GNOME Wayland và KDE Plasma Wayland (#686, #697), lệnh cài nhận ra niri (#689, #700), gói cài kéo theo thư viện SVG của Qt và libxcb-xfixes (#695), chữ Telex sai chính tả như `moot` giữ nguyên phím đã gõ (#693), và bản IBus đổi dấu, bung gõ tắt khi bấm Enter sau chữ đang gạch chân (#692).
Tải ở [ngosen-1.9.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.9.3-1).

### Sửa

- Bảng tính Lark trên Brave/Chrome (X11): gõ Gõ Sen rồi chuyển ô nhanh bằng mũi tên hoặc Tab không còn mất chữ, kiểu gõ `laf` chỉ còn `l` và các ô sau trống (#681).
- Bảng tính Lark trên Brave/Chrome (GNOME Wayland): chữ đầu tiên gõ bằng Gõ Sen trong bảng không còn bị lặp, kiểu `tieengs` ra `tieêngếng` (#686).
- Bảng tính Lark trên Chromium/Chrome (KDE Plasma Wayland): chữ đầu tiên gõ bằng Gõ Sen trong bảng không còn bị lặp như trên GNOME (#697).
- Lệnh cài nhận ra niri như Sway và Hyprland: thêm Ngó Sen, bật fcitx5 và in dòng để fcitx5 tự chạy khi đăng nhập (#689, #700).
- Gõ Telex các chữ sai chính tả như `moot`, `tienr` rồi bấm cách giữ nguyên phím đã gõ, không còn ra `môt`, `tiẻn` (#693).
- Bản IBus (ibus-ngosen): bấm Enter ngay sau chữ đang gạch chân nay ra đúng chữ như bấm dấu cách, có đổi dấu sau phụ âm cuối (`mootxj` ra "một") và bung gõ tắt; bản fcitx5 không đổi (#692).
- Gói cài (.deb, .rpm, Arch) tự kéo theo thư viện SVG của Qt, nên cửa sổ cài đặt bản Qt hiện đủ logo và biểu tượng; gói .deb và openSUSE còn kéo theo libxcb-xfixes, nên Cứu dấu trên chữ bôi đen trong app X11 không còn tự tắt (#695).

## [1.9.2-1] — 11/11/2026

Xfce nay mặc định mở cửa sổ cài đặt GTK (#670), icon khay kiểu trơn chuyển sang màu đen khi panel sáng trên GNOME 51 và deepin (#672, #673), icon Ngó Sen hiện trong swaybar (#674); tệp giấy phép từ điển thêm link bản lưu của hai trang nguồn để phục vụ việc đưa Ngó Sen vào kho Debian, nội dung từ điển giữ nguyên (#680).
Tải ở [ngosen-1.9.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.9.2-1).

### Thay đổi

- Xfce nay mặc định mở cửa sổ cài đặt GTK và cài thư viện GTK như GNOME và Cinnamon; lựa chọn Qt hoặc GTK đã lưu vẫn được giữ nguyên (#670).

### Sửa

- Tệp giấy phép từ điển thêm link bản lưu trên web.archive.org cho hai trang nguồn không còn truy cập được: từ điển Hồ Ngọc Đức và danh sách viết tắt của Ngô Quốc Hưng. Nội dung từ điển giữ nguyên; các link này cần cho việc đưa Ngó Sen vào kho Debian (#680).
- deepin: khi dùng giao diện sáng, icon khay kiểu trơn nay màu đen cho hợp thanh dock sáng, không còn trắng khó thấy. Giao diện tự động vẫn dùng icon trắng (#673).
- Sway: icon Ngó Sen nay hiện trong swaybar, trước đây swaybar vẽ hình "không tìm thấy icon" (#674).
- GNOME 51 không dùng theme riêng: khi chọn giao diện sáng, thanh trên cùng sáng nên icon khay kiểu trơn nay đổi sang màu đen, không còn trắng gần như không thấy (#672).

## [1.9.1-1] — 10/11/2026

Lệnh cài nay cho chọn bản fcitx5 hay bản IBus (#653), menu chế độ bỏ dòng "Chế độ gõ mặc định" (#659), chữ đầu tin nhắn có dấu trong Messenger trên Chromium không còn sai hoặc mất chữ (#663); gõ từ không phải tiếng Việt liền chữ số và dùng BackSpace lùi vào phần đã gõ nay giữ đúng chữ, không còn làm rối chữ hay mất dấu (#643, #646, #651, #661), Cứu dấu chạy lại trong cửa sổ ẩn danh của Chrome, Chromium (#647), và sửa thêm ô tìm kiếm GNOME, bản IBus và cửa sổ cài đặt (#644, #648, #649, #652, #656).
Tải ở [ngosen-1.9.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.9.1-1).

### Thêm

- Lệnh cài lần đầu trên GNOME, hoặc Xfce, Cinnamon, MATE dùng X11 trên Debian, Ubuntu, Linux Mint, nay hỏi chọn bản fcitx5 đầy đủ tính năng (bấm Enter để chọn) hay bản IBus dùng IBus có sẵn, đơn giản hơn nhưng ít tính năng hơn một chút; chỉ hỏi khi có gói cho bản IBus. Dùng `--ibus` hoặc `--fcitx5` để chọn mà không cần hỏi; chạy lại để cập nhật thì giữ nguyên bản đang có. Khi đổi bản, gói của bản cũ được gỡ trong cùng lần cài, và mọi thay đổi được liệt kê trước một câu hỏi "Tiếp tục?" duy nhất (#653).

### Thay đổi

- Menu chế độ mở bằng phím ` không còn dòng "Chế độ gõ mặc định"; cửa sổ cài đặt cũng bỏ ô "Hiển thị chế độ gõ mặc định" và phím tắt của nó. Muốn app trở lại theo cài đặt chung và phím chuyển Anh/Việt, chọn lại chế độ vốn có của app (thường là Gõ Sen, vài app như deepin-editor là Gạch chân), kể cả khi dùng phím đổi vòng chế độ; chọn Tắt vẫn được nhớ riêng cho app đó (#659).

### Sửa

- Ở Gõ Sen, gõ chữ đầu tin nhắn có dấu trong Messenger trên Chromium không còn bị sai hoặc mất chữ (#663).
- Trên GNOME tắt extension, đóng một cửa sổ ngay trong màn tổng quan không còn làm ô tìm kiếm mang chế độ gõ và cài đặt riêng của app phía sau (#644).
- Gõ từ không phải tiếng Việt liền chữ số khi bật gõ tắt (mặc định) nay trả lại đúng phím đã gõ ngay khi tới chữ số, không còn hiện "Soé2" rồi chờ dấu cách mới thành "Sose2026"; kết thúc chữ bằng Tab, Esc hay các phím giữ chữ như đang hiện cũng giữ "Sose2026" thay vì "Soé2026". Ở Gõ Sen, gõ "Sose2026", dấu cách rồi BackSpace hai lần không còn làm rối chữ thành "Sosse202"; từ tiếng Việt liền số như "tôi2" vẫn giữ nguyên (#613, #643).
- Trong cửa sổ ẩn danh của Chrome, Chromium và các trình duyệt cùng nhân trên KDE và các desktop Wayland khác (GNOME không bị), Cứu dấu, Cứu chữ và viết hoa đầu dòng chạy lại như ở cửa sổ thường; chữ gõ trong đó vẫn không ghi vào nhật ký gõ (#647).
- Ở Gõ Sen, gõ phần đầu không phải tiếng Việt liền chữ số rồi phần tiếng Việt như "thuwcx2tooi2", sau đó BackSpace lùi vào phần đầu nay giữ đúng chữ đang hiện, không còn làm rối chữ (#646).
- Ở Preedit, gõ chữ tiếng Việt liền chữ số như "tôi2", nhấn dấu cách rồi BackSpace hai lần nay giữ đúng "tôi", không còn mất dấu thành "toi" (#661).
- Khôi phục một bản sao lưu của Ngó Sen cho GNOME (bản IBus) không còn xoá các app đã chọn riêng tiếng Việt hay tiếng
  Anh trong máy; bản sao lưu cũ của bản fcitx5 vẫn khôi phục như trước (#648).
- Máy đang có bản IBus (`ibus-ngosen`) thì lệnh cài nói rõ trước khi hỏi: gỡ gói là gỡ cho mọi tài khoản, cài đặt của bản IBus không tự chép sang. Trên Debian, Ubuntu và Fedora, gói cũ được thay trong cùng lần cài nên cài lỗi thì bản IBus vẫn còn (trước đây Fedora báo lỗi xung đột và không cài); trên openSUSE và Arch, lệnh in lệnh gỡ rồi dừng. Cài xong, nguồn nhập "Tiếng Việt (Ngó Sen)" của bản IBus được bỏ khỏi tài khoản chạy lệnh (#649).
- Sửa lỗi hiển thị trong cài đặt: Qt và GTK trên KDE Plasma chỉ còn một logo Ngó Sen ở góc trên trái; các nút ở trang "Có gì mới & mẹo" của GTK bớt xuống dòng; Qt hết khoảng trống lớn dưới danh sách chế độ ở trang Phím khi kéo cao hoặc phóng to cửa sổ, các bước và dòng "Test một app" ở trang "Kiểm tra máy" thẳng hàng với tiêu đề, số đỏ ở thanh bên không còn che tên trang khi dùng tiếng Anh; công tắc "Tự khôi phục từ gõ sai" trong menu khay giữ nguyên tên sau khi bấm (#652).
- Ở Gõ Sen, BackSpace khi từ đang hiện nguyên phím gõ vì chưa thành tiếng Việt nay chuyển phần còn lại thành tiếng Việt, không còn làm rối chữ gõ tiếp: "dduoxwc" lùi thành "đưỡ"; "thuwcx", BackSpace rồi "j" thành "thực". Ngó Sen kèm danh sách khoảng 88.000 từ tiếng Anh để giữ nguyên phím gõ nếu đó là đầu một từ tiếng Anh, như "perl", "are" (BackSpace ở "are" còn "ar", không thành "ả"); BackSpace ở Preedit cũng giữ nguyên phím của những từ đó (#651).
- Trên GNOME dùng bản IBus mà vẫn cài fcitx5, extension Ngó Sen không còn tự bật fcitx5 lúc đăng nhập, làm mất nguồn nhập "Tiếng Việt (Ngó Sen)" và gõ ra chữ không dấu. Bản fcitx5 vẫn nhận tên app như trước, kể cả cửa sổ không có file .desktop và sau khi mở khoá màn hình (#656).

## [1.9.0-1] — 08/11/2026

GNOME tắt extension vẫn giữ chế độ gõ và cài đặt riêng theo từng app, và lệnh cài không còn tự bật extension khi portal báo được tên app (#621, #629). Gõ Sen hiện dấu ngay trong terminal và bớt khựng trong Firefox trên Hyprland, Sway (#607, #620, #623, #630); gõ -- trong terminal và ô địa chỉ giữ nguyên (#625); nhận ra thêm các bản Firefox trên GNOME (#634).
Tải ở [ngosen-1.9.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.9.0-1).

### Thêm

- Trên GNOME Wayland với fcitx5 version cũ hơn 5.1.22, chế độ gõ và cài đặt riêng theo từng app nay hoạt động khi tắt extension; app không có tệp `.desktop` vẫn cần extension. Ô tìm kiếm trong màn tổng quan GNOME được nhận ra ở mọi version fcitx5, kể cả khi tắt extension (#621).
- Trên GNOME 46 đến 49 và từ 50.4 trở đi, với fcitx5 version cũ hơn 5.1.22, lệnh cài không còn tự bật extension Ngó Sen khi máy có gói `xdg-desktop-portal-gnome`. Lệnh cài vẫn tự bật extension trên GNOME 50.0 đến 50.3 hoặc khi máy không có gói này. Máy đã bật thì để nguyên. Trang "Kiểm tra máy" báo khi portal chưa cho Ngó Sen biết tên app và gợi ý bật extension (#629).

### Sửa

- Bớt những lúc gõ Sen nhanh bị khựng trong Firefox trên Hyprland, Sway và KDE Plasma: quay lại chờ bản chữ của Firefox khi app phản hồi kịp trở lại, thay vì xoá bằng Backspace (#607).
- Gõ Sen hiện chữ ngay khi thêm dấu trong kitty, Ptyxis, GNOME Terminal, foot và Ghostty trên Hyprland, cùng xterm; riêng xterm không còn phụ thuộc vào thứ tự nhận phím Backspace (#620).
- Bớt khựng khi gõ Sen nhanh trong Firefox trên Hyprland và Sway: khi app báo chữ chậm, phím thêm dấu sửa luôn phần chữ chưa gửi, không phải gửi chữ cũ rồi xoá bằng Backspace và chờ gõ lại (#623).
- Gõ Sen hiện chữ ngay khi thêm dấu trong Ptyxis, GNOME Console và GNOME Terminal trên GNOME, cả khi bật hay tắt extension Ngó Sen (#630).
- Nhận ra Firefox cài từ gói Fedora, Mullvad Browser cài từ gói và các bản Flatpak của Firefox và trình duyệt dựa trên Firefox trên GNOME, để chữ gõ trong thanh địa chỉ không lẫn với autofill (#634).
- Bật "Hai gạch nối thành gạch dài" thì gõ -- trong terminal hay ô địa chỉ vẫn giữ nguyên, nên "git push --force" không còn thành "git push —force"; ô địa chỉ của Firefox và terminal không tự báo mình là terminal (như terminal trong VS Code) chưa nhận ra được (#625).

## [1.8.3-1] — 08/11/2026

Gõ từ không phải tiếng Việt liền chữ số khi bật gõ tắt hết bị thêm dấu (#614), và đổi dấu sau phụ âm cuối vẫn ra đúng chữ tiếng Việt khi chốt từ (#622).
Tải ở [ngosen-1.8.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.8.3-1).

### Sửa

- Gõ từ không phải tiếng Việt liền chữ số khi bật gõ tắt không còn bị thêm dấu (gõ "Sose2026" thành "Sóe2026"); trả lại đúng phím đã gõ, từ tiếng Việt liền số như "tôi2" vẫn giữ nguyên (#614).
- Đổi dấu sau phụ âm cuối không còn làm chữ trả về phím đã gõ: Telex "dduoxwcj" hay VNI "d9uo37c5" nay thành "được" khi gõ dấu cách, dấu câu hoặc Enter, ở cả Gõ Sen lẫn Preedit (lúc đang gõ vẫn hiện nguyên phím); từ tiếng Anh như "parts", "texts" vẫn giữ nguyên, muốn giữ phím đã gõ thì nhấp phím chốt chữ (mặc định Ctrl) trước dấu cách (#622).

## [1.8.2-1] — 07/11/2026

Cứu chữ hết xoá nhầm chữ khi bấm chuột sang chỗ khác ngay sau phím chuyển Anh/Việt (#605), gõ tắt khi đang tiếng Anh hết thành "vnviệt nam" ở ô không cho đọc chữ (#604), và kho APT, pacman, zypper của Ngó Sen phát lại gói `ibus-ngosen` (#598).
Tải ở [ngosen-1.8.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.8.2-1).

### Sửa

- Cứu chữ không còn xoá nhầm chữ khi bấm chuột sang chỗ khác ngay sau phím chuyển Anh/Việt: bấm Enter hay Esc lúc đó giữ nguyên chữ trong ô, và lời mời gõ lại bị bỏ khi app báo con trỏ đã dời đi (#605).
- Gõ tắt khi đang tiếng Anh không còn chèn cụm chữ đầy đủ sau chữ tắt (thành "vnviệt nam") ở ô không cho đọc chữ quanh con trỏ; chữ tắt được giữ nguyên (#604).

### Thêm

- Kho APT, pacman và zypper của Ngó Sen phát lại gói `ibus-ngosen` (Ngó Sen cho GNOME); `pacman -Syu`, `apt upgrade` và `zypper up` lấy bản `ibus-ngosen` mới sau khi kho được làm mới; gói tải về được đối chiếu SHA256SUMS của release trước khi ký (#598).

## [1.8.1-1] — 07/11/2026

Gõ Sen hết nuốt hoặc đảo thứ tự phím điều hướng và phím tắt Ctrl bấm ngay sau một chữ; riêng app Wayland trên GNOME vẫn nhận Ctrl+phím thành chữ (#591).
Tải ở [ngosen-1.8.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.8.1-1).

### Sửa

- Gõ Sen hết nuốt hoặc đảo thứ tự phím mũi tên, Home, End, Delete, Esc và phím tắt Ctrl bấm ngay sau một chữ; riêng app Wayland trên GNOME vẫn nhận Ctrl+phím thành chữ (#591).

### Tài liệu

- README hướng dẫn báo lỗi qua trang “Kiểm tra máy” thay cho hộp “Kiểm tra máy tôi…” đã bỏ ở version 1.8.0 (#590).

## [1.8.0-1] — 07/11/2026

Trang Kiểm tra máy hướng dẫn thiết lập, có nút sửa từng việc, ô gõ thử và gửi kết quả (#463, #563). GNOME tắt extension: Firefox ít sai chữ khi gõ nhanh, thanh địa chỉ Chrome gõ đúng, một app lỗi không còn làm mọi app ra chữ thô (#541, #543, #586). GNOME bật extension hết mất chữ khi gõ nhanh và xoá nhầm khi Backspace (#581, #584). Firefox trên KDE hết mất dấu khi chèn chữ giữa câu; trên Hyprland, Sway hết mất chữ khi gõ nhanh (#582, #583). install.sh hỗ trợ Fedora 45, bật fcitx5 ngay và thiết lập app Qt 5 trên Sway, Hyprland (#556, #557, #566). Cửa sổ cài đặt chia nhóm rõ hơn, giải thích ô bị khoá và không đổi giá trị khi lăn chuột (#519, #521, #522).
Tải ở [ngosen-1.8.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.8.0-1).

### Thêm

- Trang "Kiểm tra máy" nay kiểm tra fcitx5 có tự chạy khi đăng nhập hay không, kèm các nút đặt tự chạy, đặt biến môi trường, chọn Fcitx 5 làm Virtual Keyboard trên KDE và chạy im-config trên X11. Người cài từ repo hoặc package tải về có thể bấm nút, hoặc làm theo hướng dẫn từng bước và nút chép lệnh để tự thiết lập (#563).
- Lệnh cài trên Sway và Hyprland nay bật fcitx5 để gõ ngay và in dòng config cho lần đăng nhập sau (#557).
- Người đóng gói distro có thể dùng thư viện Rust của distro, còn package hiện có vẫn mặc định dùng bản kèm trong source (#550).
- Trang "Kiểm tra máy" trên GNOME: báo khi thiếu extension Input Method Panel và có nút Cài, vì thiếu nó thì menu chế độ `` ` `` không hiện trong ô tìm kiếm của GNOME (#507, #508)
- Cửa sổ cài đặt Qt và GTK có trang "Kiểm tra máy": hiện các bước cài đặt, số việc còn cần sửa và nút sửa
  từng việc hoặc "Sửa cả N việc". Ô gõ thử, test app kèm nhật ký gõ, danh sách app kết nối với fcitx5 và gửi
  kết quả qua Facebook, GitHub hoặc chép kết quả nằm cùng trang, thay hộp "Kiểm tra máy tôi…" và nút
  "Báo lỗi" ở trang Giới thiệu (#463)
- GNOME 46–50 với fcitx5 cũ hơn 5.1.22 (Ubuntu 24.04, 26.04): extension `forward-keys@ngosen.github.io` đi kèm gói nay báo tên app qua GNOME Shell cho Ngó Sen, để mỗi app nhớ riêng chế độ gõ và Anh/Việt; app dùng module fcitx vốn đã có tên. `install.sh` tự bật extension; nâng gói bằng apt, dnf thì chưa tự bật, trang Kiểm tra máy nay gợi ý và có nút bật, sau đó cần đăng xuất, đăng nhập lại; không bật vẫn gõ bình thường. Ai đã bật extension chỉ cần đăng nhập lại sau khi nâng gói (#510)

### Thay đổi

- Trang Kiểm tra máy không còn yêu cầu chạy install.sh, vì lệnh đó tải package GitHub đè lên package từ kho distro, và giờ nói thẳng việc cần làm (#551).
- Chữ “Ngó Sen” cạnh logo và chữ gõ mẫu trong cài đặt Qt/GTK dùng font hệ thống thay cho Xanh Mono trên mọi distro (#548).
- Cửa sổ cài đặt: trang Gõ chữ chia lại nhóm theo công dụng, giữ nguyên cài đặt đã lưu (#519).
- Cửa sổ cài đặt: bản Qt và GTK làm mờ nhưng giữ giá trị các ô vô tác dụng, tìm kiếm chuyển tới ô bật chúng, còn bảng gõ tắt vẫn sửa được khi tắt Bật gõ tắt (#520).
- Cửa sổ cài đặt: Qt và GTK nay giải thích tuỳ chọn đang chặn Từ điển, Keymap, Gõ tắt và Cứu dấu; GTK gợi ý khi Custom chưa có phím; thông báo và công tắc cập nhật sau khi đổi ở menu khay (#521).
- Cửa sổ cài đặt: trang Gõ tắt bản Qt hiển thị định dạng giờ/ngày dễ đọc mà không đổi giá trị đã lưu, dùng nhãn Từ viết tắt/Từ đầy đủ, giải thích các công tắc và cuộn được khi cửa sổ nhỏ (#522).
- Cửa sổ cài đặt: lăn chuột trên ô chọn không còn đổi và tự lưu giá trị (#522).
- Cửa sổ cài đặt: thông báo đã lưu nổi ở đáy trang, không còn đẩy nội dung, tự tắt sau 5 giây và có nút đóng; thông báo sau Mặc định, Khôi phục và nút sửa ở Kiểm tra máy giữ tới khi đóng; trang Keymap, Từ điển cuộn được khi cửa sổ nhỏ (#524).
- Cửa sổ cài đặt: bản Qt đổi nút “Mặc định” thành “Đưa về mặc định…” và ẩn thanh nút dưới cùng ở Có gì mới, Kiểm tra máy và Giới thiệu (#525).
- Cửa sổ cài đặt: bản Qt và GTK giải thích chế độ đang chọn (#526).
- Cửa sổ cài đặt: bản GTK đặt ví dụ gõ cạnh Kiểu gõ và ghi chú fcitx5 trong mô tả Phím chuyển Anh/Việt, tránh trông như tuỳ chọn bấm được (#529).
- Cửa sổ cài đặt: ở bản GTK, trang Có gì mới & mẹo hiển thị ví dụ gõ cùng dòng với tính năng, còn nút Đề xuất tính năng ở trang Giới thiệu chỉ rộng vừa chữ (#530).
- Cửa sổ cài đặt: bản Qt và GTK hiển thị “Chưa đặt” cho phím tắt chưa gán, dùng “Test”, thống nhất “xoá” và không còn gọi bản Qt là “cũ” (#532).
- Ô tìm kiếm của GNOME: không còn Cứu chữ và Cứu dấu, vì GNOME nhận Tab và Esc trước Ngó Sen nên không trả lại được chữ đã đổi. Trình duyệt và app soạn thảo vẫn có cả hai. Cần fcitx5 5.1.22 trở lên hoặc extension của Ngó Sen báo tên app (#513).

### Bỏ

- Cửa sổ cài đặt: bỏ nút “Tắt” khỏi Chế độ gõ trên Qt và GTK; máy từng chọn “Tắt” nay hiện Gõ Sen, dùng phím chuyển Anh/Việt để gõ tiếng Anh (#528).

### Sửa

- Gõ Sen trên GNOME khi tắt extension: một app làm rơi lệnh xoá một lần, như gợi ý tự điền của thanh địa chỉ Chrome, không còn khiến mọi app gõ ra chữ thô như "vieetj" tới khi fcitx5 khởi động lại; nay chỉ ô đó bị ảnh hưởng, tới khi đổi focus (#586).
- Gõ Sen trên GNOME khi bật extension: gõ nhanh tới mức hai phím đè nhau không còn mất chữ trong Antigravity và các app khác đi qua IBus, như "người" ra "ời" (#362, #581).
- Gõ Sen trên GNOME khi bật extension: bấm Backspace ngay sau khi gõ dấu không còn xoá nhầm chữ trong các app đi qua IBus (#362, #584).
- Gõ Sen trong Firefox trên KDE không còn mất dấu khi chèn chữ vào giữa câu trong web editor như Slate, CKEditor (#580, #582).
- Gõ Sen trong Firefox trên Hyprland và Sway không còn mất chữ vừa gõ khi gõ nhanh lúc Firefox phản hồi chậm (#583).
- Gõ Sen trên thanh địa chỉ Chrome ở GNOME nay ra đúng tiếng Việt khi tắt extension và có gợi ý tự điền (#543).
- Gõ Sen trong Firefox trên KDE ít sai chữ hơn hẳn khi gõ nhanh (#543).
- Gõ Sen trong Firefox trên GNOME khi tắt extension ít sai chữ hơn hẳn khi gõ nhanh; VS Code hết sai chữ đầu (#541).
- Gõ Sen trên GNOME: trong app không báo lại chữ cho bộ gõ, như terminal của Zed, bấm Enter hay Backspace ngay sau phím dấu không còn vượt chữ: `loox` rồi Enter không còn ra `l`, xuống dòng, `ỗb`, Backspace xoá đúng chữ vừa gõ (#578).
- Gõ Sen trên GNOME: gõ nhanh trong app không báo lại chữ cho bộ gõ, như terminal của Zed, không còn đảo chữ: `looxi` ra `liỗ`, `ddi` ra `iđ`. Phím gõ trong lúc chờ thêm dấu nay đi cùng chữ có dấu (#571).
- Gõ Sen trong WPS Office trên GNOME Wayland gõ đúng dấu khi cài package thiếu biến môi trường install.sh (#570).
- Sửa lỗi chữ đầu tiên có thể thành “tieengs” ngay sau khi Firefox mở trang trên Hyprland (#564).
- Đóng hẳn menu `` ` `` khi cửa sổ mất focus hoặc bị đóng, tránh nuốt chữ và để phím e tắt tiếng Việt của app cũ; gõ ra `` ` `` khi app đi qua GNOME Shell mà thiếu extension kimpanel; sửa nhãn menu để nói rõ cài đặt dùng chung cho mọi app chưa có tên (#565).
- Cài được Ngó Sen bằng lệnh một dòng trên Fedora 45; release có thêm gói cho x86_64 và aarch64 (#556).
- Lệnh cài một dòng trên Fedora hỗ trợ bản mới ngay khi release có gói; nếu chưa có gói dựng sẵn, báo rõ và hướng dẫn cài từ mã nguồn (#558).
- Khi bật tự khôi phục (mặc định), gõ issue, sorry, coffee không còn mất chữ thành isue, sory, cofee; tests không còn ra tets. Gõ đúp để bỏ dấu vẫn như cũ: tesst ra test, iss ra is, off ra of (#534).
- Gõ Sen trên GNOME: gõ chậm trong Firefox không còn khiến Ngó Sen chuyển hẳn sang xoá bằng BackSpace sau vài từ đầu, làm mỗi từ gõ lâu hơn dù chữ vẫn đúng. Ngó Sen nay chờ app báo lại lần xoá tới 1 giây, không bỏ surrounding text chỉ vì app im lặng; app bỏ lệnh xoá hoặc xoá sai thì vẫn chuyển sang BackSpace (#515).
- Lệnh cài nay đặt biến để app Qt 5 gõ được tiếng Việt trên Sway và Hyprland từ lần đăng nhập sau, nếu vào desktop từ màn hình đăng nhập; trên Hyprland cũng hết cảnh app Qt 5 mất chữ khi mở ngay sau khi đóng Konsole (#566).
- Lệnh cài trên Sway và Hyprland nay chỉ đúng phím Ctrl+Space để bật bộ gõ khi máy có bộ gõ khác như Unikey, và in lệnh chuyển sang Ngó Sen nếu bộ gõ mặc định là bộ khác (#566).
- Sửa thông tin giấy phép của từ điển trong package Debian thành GPLv3, với phần dữ liệu từ Wiktionary theo CC-BY-SA (#552).
- Cửa sổ cài đặt: bản GTK tiếng Anh không còn bị cắt bên phải khi thu hẹp cửa sổ hết cỡ (#537).
- Cửa sổ cài đặt: bản GTK không còn cắt phần bên phải khi thu hẹp cửa sổ ở tiếng Việt (#531).

### Tài liệu

- README sửa phím chuyển Anh/Việt khi cài từ repo hoặc package từ Ctrl+Space thành Ctrl+Shift, đúng với bản cài mới (#562).
- README hướng dẫn thiết lập KDE Wayland khi cài từ repo hoặc package (#560).
- README hướng dẫn thiết lập GNOME khi cài từ repo hoặc package: tự chạy fcitx5 khi đăng nhập, biến môi trường và extension (#559).
- Sửa README để nói rõ từ version 0.5.0, Ngó Sen không còn dùng uinput (#554).
- README ghi rõ app hỗ trợ Cứu dấu trên X11 và giới hạn trong OnlyOffice (#553).
- README bỏ ghi chú và mục lỗi về Firefox snap, ghi chú chưa test NixOS và câu không cam kết hỗ trợ ở phần tiếng Anh (#549).

## [1.7.6-1] — 02/11/2026

Google Docs, Slides trên Chrome, Edge, Brave, Opera, Vivaldi ở X11 hết lặp chữ khi thêm dấu (#523, #527). GNOME hết mất dấu khi gõ nhanh ở ô chỉ xoá qua surrounding text (#501). Cứu dấu đổi được dấu chữ bôi đen trong WPS Office ở X11 (#505). Trên GNOME, lệnh cài luôn thêm extension Input Method Panel để menu `` ` `` hiện trong ô tìm kiếm, Kiểm tra máy báo khi thiếu (#506, #507). Cửa sổ cài đặt hết vỡ icon, cắt chữ (#514), lưu đúng từ điển, gõ tắt đổi từ khay (#517). Không còn gửi phần xoá và chữ mới sang app khác khi focus đổi lúc đang chờ trên GNOME (#535). Bỏ --ibus và gói ibus-ngosen (#509, #511).
Tải ở [ngosen-1.7.6-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.6-1).

### Bỏ

- Lệnh cài không còn tuỳ chọn `--ibus` và không còn giới thiệu bản IBus khi cài trên GNOME. Máy đã bị ẩn tự chạy fcitx5 thì lệnh cài vẫn bật lại (#509).
- Kho APT, pacman và zypper của Ngó Sen không còn phát gói `ibus-ngosen`. Máy đã cài vẫn giữ gói đó (#511).

### Sửa

- Gõ Sen trên GNOME: không còn gửi phần xoá và chữ mới sang app khác khi focus đổi trong lúc chờ surrounding text tối đa 100 ms (#535).
- Gõ Sen trong Google Docs và Google Slides trên Chrome, Edge, Brave, Opera, Vivaldi trên X11: thêm dấu không còn ra chữ lặp như "trenên" thay vì "trên", "dauâuấu" thay vì "dấu" (#523, #527).
- Cửa sổ cài đặt: giữ lựa chọn từ điển, gõ tắt đổi ở menu khay khi lưu trang đó (#517).
- Cửa sổ cài đặt: bản Qt nói rõ nút Mặc định xoá dữ liệu đã lưu và có thể hoàn tác ngay (#517).
- Cửa sổ cài đặt: bản GTK trên GNOME không còn hiện icon ảnh vỡ ở các bước Kiểm tra máy đã đạt; bản Qt không còn cắt cụt dòng Mẹo khi vẫn còn chỗ; "Không phải đầu từ" đổi thành "Trong từ" và "Phím tắt cho Chế độ gõ mặc định" thành "Phím tắt cho Mặc định" để không bị cắt chữ (#514).
- Kiểm tra máy trên GNOME: nay báo khi thiếu hoặc chưa bật extension Input Method Panel, vì thiếu nó thì menu chế độ `` ` `` và gợi ý Cứu chữ, Cứu dấu không hiện trong ô tìm kiếm của GNOME (#507).
- GNOME: lệnh cài nay luôn thêm extension Input Method Panel, kể cả khi đã có khay như Ubuntu, để menu chế độ `` ` `` hiện được trong ô tìm kiếm của GNOME và fcitx5 không còn nhắc cài extension mỗi lần đăng nhập. Menu khay ghi rõ "Kiểu gõ (Telex)", "Bảng mã (Unicode)" và đánh dấu ✔ lựa chọn đang dùng; menu chế độ ghi "App: cửa sổ này" thay cho mã nội bộ khi GNOME không cho biết tên app (#506).
- Gõ Sen trên GNOME: trong ô chỉ cho Ngó Sen xoá qua surrounding text, gõ nhanh hơn app phản hồi (như khi máy bận) không còn làm mất lần thêm dấu, như "vieetj" ra "vieêệt" thay vì "việt". Ngó Sen nay chờ app theo kịp, tối đa 100 ms, rồi mới xoá (#501).
- Cứu dấu trong WPS Office trên X11: bôi đen "chuyển" rồi gõ j nay ra "chuyện" thay vì bị thay bằng "j"; giữ lại dấu cách sau chữ nếu bấm đúp chọn kèm. Cách bấm chuột ngay sau chữ rồi gõ phím dấu vẫn chưa dùng được trong WPS (#505).

## [1.7.5-1] — 01/11/2026

Phím chuyển Anh/Việt nay chỉ đổi app đang gõ, mỗi app nhớ riêng lựa chọn (#469). Enter nay bung gõ tắt trong Preedit và Gõ Sen (#476); Gõ Sen không còn mất Enter, Shift+Enter, Tab bấm ngay lúc đang thêm dấu (#487, #488, #489). Gõ Sen xoá qua surrounding text ở thêm nhiều app trên KDE, Sway và X11 (#477), và ít mất dấu hơn trên GNOME (#481, #490).
Tải ở [ngosen-1.7.5-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.5-1).

### Thay đổi

- Phím chuyển Anh/Việt (Ctrl+Shift) nay chỉ đổi app đang gõ, và mỗi app nhớ riêng Anh hay Việt qua lần đăng xuất. App chưa bấm lần nào theo lần bấm gần nhất. Nút "Mặc định", sao lưu và hoàn tác trong cửa sổ cài đặt bao luôn phần nhớ này (#469).
- Chế độ Gõ Sen trên KDE (Wayland), Sway, Hyprland và app X11 dùng mô-đun fcitx5 (GTK3, Qt) nay nhờ app xoá thẳng chữ cũ trong ô khi thêm dấu, như trên GNOME, để xoá rồi thêm chữ đúng thứ tự, tránh BackSpace tới muộn xoá mất chữ mới khi app chậm. Ô chưa cho biết chữ bên trong, thanh địa chỉ và khi lệnh xoá làm ô trống trên Wayland vẫn dùng BackSpace như trước (#477).

### Sửa

- `install.sh` trên Fedora Silverblue, Kinoite, Bazzite: thay vì hỏng giữa chừng ở bước dnf, nay in sẵn lệnh `rpm-ostree` để cài tay, kèm link issue #492 cho ai muốn được hỗ trợ chính thức (#494).
- `install.sh` nay cài được trên Ultramarine Linux và các bản dựng từ Fedora 43, 44 khác, thay vì báo "chưa có gói dựng sẵn" (#491).
- Cửa sổ cài đặt, trang Giao diện: ba mục menu Bảng mã, Gõ tắt chữ hoa và Tự viết hoa nay có icon trên GNOME, Ubuntu và các theme không có sẵn icon đó, cả trong cửa sổ cài đặt lẫn menu ở khay hệ thống (#484, #486).
- Preedit và Gõ Sen: bấm Enter ngay sau từ gõ tắt nay bung từ trước khi Enter tới app, ví dụ gõ "dc" rồi Enter trong ô chat sẽ gửi "được" (#476).
- App đã chọn Preedit qua menu `` ` `` không còn chuyển sang Gõ Sen sau khi bấm phím chuyển Anh/Việt hai lần (#469).
- Ngó Sen cho GNOME, khi bật Gõ Sen: chữ đầu tiên trong ô còn trống của app GTK, Firefox và LibreOffice không còn bị gạch chân mà gõ thẳng vào ô như các chữ sau (#473).
- Gõ Sen trên GNOME: khi Ngó Sen phải xoá bằng BackSpace, như ở Google Docs và Firefox, dấu vừa gõ không còn lâu lâu bị mất hay chen vào giữa chữ ("chư", "dâuấ"). Ngó Sen nay chờ ít nhất 40 ms thay vì 15 ms sau BackSpace rồi mới gửi chữ mới (#481).
- Gõ Sen trong Google Docs trên Firefox, GNOME: bấm Enter ngay sau từ vừa thêm dấu (như "nhes" → "nhé") không còn bị mất xuống dòng; Enter nay tới app bằng phím bấm thật sau từ vừa gõ (#487).
- Gõ Sen: bấm Shift+Enter ngay sau từ đang được thêm dấu nay không còn mất xuống dòng. Trong app GTK, Qt kết nối trực tiếp với fcitx5, Enter bấm nhanh lúc đó nay tới sau cả từ, không còn chen giữa chữ và dấu như "nhes" + Enter ra "nh", xuống dòng rồi mới tới "é" (#488).
- Gõ Sen: bấm phím ngay sau từ đang được thêm dấu, Shift+Enter nay xuống dòng được cả trong Google Docs; Tab và Shift+Tab không còn bị mất mà chuyển sang ô kế tiếp hoặc ô trước như thường. Sau Shift+Tab, gõ chữ tiếp theo không còn làm mất dấu của từ trước (như "nhes", Shift+Tab, "a" ra "nhesa") (#489).
- Gõ Sen trên GNOME: gõ hai phím dấu sát nhau (như w và f trong "nguowfi") không còn làm mất lần thêm dấu đầu và ra "ngời". Ngó Sen nay chờ app hiện xong lần sửa trước, tối đa 20 ms, rồi mới gửi lần sau (#490).
- Gõ Sen trên Debian 12 và các bản dựa trên nó (fcitx5 cũ hơn 5.1.7): gõ nhanh trong app mà Ngó Sen xoá chữ bằng BackSpace, như Google Docs và Firefox, không còn có thể làm fcitx5 crash khi phím gõ trong lúc chờ app được gửi lại và bắt đầu lần thêm dấu kế tiếp (#493).

## [1.7.4-1] — 31/10/2026

Sửa Preedit trên GNOME mất Enter khi giữ phím (#465), mất chữ đang gõ khi click trong Alacritty và app XIM khác trên X11 (#466). Trên GNOME 50.0–50.3 không có extension chuyển phím, sửa Gõ Sen ra chữ lặp trong kitty và Preedit mất Enter (#467).
Tải ở [ngosen-1.7.4-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.4-1).

### Sửa

- Preedit trên GNOME: bấm Enter sau chữ đang gạch chân không còn bị mất Enter khi giữ phím lâu một chút như gõ bình thường; Enter nay đi lúc nhả phím (#465).
- Ở chế độ gạch chân (Preedit), click trong Alacritty và app XIM khác không còn làm mất chữ đang gõ dở (#466).
- GNOME 50.0–50.3 khi không có extension chuyển phím: Gõ Sen trong kitty không còn ra chữ lặp kiểu "tieêngếng" mà chuyển sang gạch chân; Enter sau chữ gạch chân ở Preedit không còn bị mất (#467).

## [1.7.3-1] — 30/10/2026

Sửa lõi gõ dùng chung để Ngó Sen cho GNOME (bản IBus) chuẩn bị gõ thẳng trong app X11 (#458). Trên X11,
Ngó Sen nhận ra Firefox (kể cả bản snap), Chrome và LibreOffice khi chúng nối qua mô-đun IBus GTK, và phần nhận cú
bấm chuột trên X11 nay nằm trong lõi dùng chung.
Tải ở [ngosen-1.7.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.3-1).

### Sửa

- Trên X11, Firefox (kể cả bản snap), Chrome và LibreOffice khi kết nối qua mô-đun IBus GTK được Ngó Sen nhận
  đúng tên app và xử lý như khi kết nối trực tiếp với fcitx5 (#458).

## [1.7.2-1] — 30/10/2026

Sửa Gõ Sen quên chữ đang gõ trong VS Code trên GNOME (#453). Sửa Gõ Sen ra “tiêsng” khi gõ “tieesng” trong app Qt
trên GNOME, chỉ áp dụng cho bản IBus (#452).
Tải ở [ngosen-1.7.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.2-1).

### Sửa

- Ngó Sen cho GNOME (bản IBus, lõi gõ dùng chung): Gõ Sen trong app Qt không còn ra "tiêsng" khi gõ "tieesng"
  (#452).
- Gõ Sen trong VS Code trên GNOME không còn quên chữ đang gõ ("xin vieetj" thay vì "xin việt") khi VS Code báo con
  trỏ nhảy về đầu dòng rồi quay lại cuối chữ mà chữ không đổi (#453).

## [1.7.1-1] — 30/10/2026

Trên GNOME, Gõ Sen xoá chữ qua surrounding text khi app báo đúng chữ đang gõ, để Backspace tới muộn không còn
làm hỏng chữ; app bỏ qua lệnh xoá thì Ngó Sen tự quay về Backspace tới hết phiên (#443, #446). Sửa hỏng chữ khi
app báo chữ chậm hơn phím gõ (#441) và bỏ khoảng dừng sau mỗi lần xoá (#438). Kiểm tra máy cảnh báo GNOME
50.0–50.3 thiếu bản sửa `forward-keys` (#440) và thôi báo nhầm IBus chạy song song (#442). Chế độ chọn ở menu `,`
trên fcitx5 cũ không còn bị lưu mãi (#444); nhật ký gõ giữ mỗi sự kiện trên một dòng (#445).
Tải ở [ngosen-1.7.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.1-1).

### Thêm

- Kiểm tra máy cảnh báo khi GNOME 50.0–50.3 chạy mà không bật bản sửa `forward-keys` (Enter sau chữ Preedit và
  BackSpace của Gõ Sen bị mất), kèm lệnh bật lại; báo lỗi có thêm version GNOME Shell và trạng thái bản sửa (#440).

### Thay đổi

- Gõ Sen không còn dừng vài mili giây sau mỗi lần xoá và commit trong app xoá chữ qua surrounding text như
  LibreOffice và ô GTK4 (#438).
- Trên GNOME, Gõ Sen dùng surrounding text khi app báo đúng chữ đang gõ, tránh Backspace tới muộn làm hỏng chữ.
  Nếu app bỏ qua lệnh xoá, Ngó Sen sửa chữ thừa bằng Backspace và dùng Backspace tới hết phiên; nếu không có
  cách xoá khác thì gõ thô để lỗi không chồng lên nhau. KDE và các desktop Wayland khác chưa đổi (#443, #446).

### Sửa

- Kiểm tra máy không còn báo "IBus đang chạy song song" khi IBus đó chỉ phục vụ chương trình khác (như IBus
  xpra tự bật); chỉ báo khi IBus thật sự giành bộ gõ của phiên đang dùng (#442).
- Nhật ký gõ lưu ra file không còn bị gãy dòng ở phím Enter hay khi app báo chữ có xuống dòng: mỗi sự kiện
  nằm trên đúng một dòng (#445).
- Trên GNOME với fcitx5 cũ (Ubuntu 26.04, Debian), chọn chế độ gõ ở menu `,` hay bằng phím đổi chế độ không còn
  được lưu lại: nó áp cho mọi app tới khi đăng xuất, đăng nhập lại thì về chế độ mặc định trong cửa sổ cài đặt.
  Trước đây lựa chọn đó bị lưu mãi và đè lên chế độ mặc định; luật cũ còn trong máy được bỏ qua (#444).
- Sửa Gõ Sen làm hỏng chữ như "tiíiếng" khi app dùng surrounding text báo chữ chậm hơn phím gõ
  (LibreOffice, ô GTK4) (#441).

### Tài liệu

- README có thêm ảnh cửa sổ cài đặt bản GTK trên GNOME, ở giao diện sáng và tối, bên cạnh ảnh bản Qt (#435).

### Test

- App giả trong test xoá qua surrounding text giữ chữ sau con trỏ; thêm app báo sai hoặc không báo chữ,
  kiểm cả đường xoá qua surrounding text hay Backspace (#437).

## [1.7.0-1] — 29/10/2026

Cửa sổ cài đặt có thêm bản GTK giống app GNOME, mở mặc định trên GNOME và Cinnamon, đổi qua lại với bản Qt
bằng một nút (#386, #393, #396, #407); trang "Có gì mới & mẹo" và thông báo một lần sau khi cập nhật lên version
có tính năng mới (#331, #409). Ngó Sen cho GNOME (IBus) có gói openSUSE và tự cài trên Xfce, Cinnamon, MATE
(#389, #341). Sửa WPS Office trên deepin (#430), KDE Wayland nhớ chế độ từng app sau khi cập nhật (#428) và
nhiều lỗi của install.sh và cửa sổ cài đặt. Không còn gói cho Ubuntu 22.04 (#332).
Tải ở [ngosen-1.7.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.7.0-1).

### Thêm

- openSUSE Tumbleweed có Ngó Sen cho GNOME (bản IBus): `install.sh --ibus` cài được, và repo zypper có thêm gói
  `ibus-ngosen` từ version đầu tiên có package openSUSE (#389).
- Sau khi cập nhật lên version có tính năng mới (1.7.0 trở đi), một thông báo ở góc màn hình hiện một lần,
  bấm "Xem" thì mở cửa sổ cài đặt ở trang "Có gì mới & mẹo". Version chỉ sửa lỗi và cài mới không báo (#331).
  Thông báo của 1.7.0 giới thiệu cửa sổ cài đặt bản GTK, Cứu chữ, Cứu dấu và phím chuyển Anh/Việt (#433).
- Cửa sổ cài đặt có trang "Có gì mới & mẹo": Cứu chữ, Cứu dấu, phím chuyển Anh/Việt với nút "Mở cài đặt"
  dẫn tới đúng ô, và 12 mẹo gõ. Trang Gõ chữ hiện một mẹo ngẫu nhiên mỗi lần mở cửa sổ (#331, #409).
- `install.sh --ibus` trên Xfce, Cinnamon, MATE (X11, có im-config như Ubuntu, Debian, Linux Mint) tự đặt
  IBus làm bộ gõ, thêm Ngó Sen và phím chuyển Ctrl+Space, không còn phải làm tay. Cài bản fcitx5 khi tài
  khoản đang dùng bản IBus thì lệnh hỏi lại rồi gỡ bản IBus (#341).
- Ở chế độ gạch chân, Backspace ngay sau khi gõ xong một chữ sẽ mở lại chữ đó để sửa dấu (`việt ` + Backspace +
  `s` → `viết`), như Gõ Sen. Cần app báo surrounding text; terminal thì Backspace như cũ (#344).
- Lõi gõ được Gõ Sen ở app không nhận phím do bộ gõ gửi tới (bản IBus trên GNOME): xoá chữ bằng surrounding
  text, terminal thì bằng DEL, field không có cả hai thì chữ đó gõ bằng gạch chân. Bản fcitx5 không đổi (#353).
- Cửa sổ cài đặt, hộp "Kiểm tra máy tôi…": nút mới "Nhắn qua Facebook…" chép sẵn thông tin máy và mở khung chat
  với trang Facebook Ngó Sen. Dán thông tin vào tin nhắn để báo lỗi, không cần tài khoản GitHub (#374).
- Cửa sổ cài đặt có thêm bản GTK giống app GNOME, dùng libadwaita 1.5 trở lên, bên cạnh bản Qt như cũ.
  GNOME và Cinnamon (Linux Mint) mở GTK nếu đủ libadwaita; desktop khác mở Qt. Chỉ có thư viện bản nào thì mở bản đó.
  Muốn chọn hẳn một bản, đặt "Cửa sổ cài đặt" thành Qt hoặc GTK trong công cụ cài đặt của fcitx5 (#386, #396).
- Cửa sổ cài đặt bản Qt: trang "Có gì mới & mẹo" thêm nút "Xem giao diện GTK", mở trang web Ngó Sen có ảnh
  giao diện GTK để xem trước khi đổi (#422).
- Cửa sổ cài đặt, trang Giao diện: bản Qt có nút "Đổi sang bản GTK…", bản GTK có nút "Đổi sang bản Qt…".
  Có sẵn bản kia thì cửa sổ mở lại ngay bằng bản đó. Chưa có thì báo cần cài gói nào, tải về khoảng bao nhiêu,
  rồi cho chọn cài ngay (hỏi mật khẩu) hoặc chép lệnh để tự chạy (#393, #407).

### Thay đổi

- Cài bản fcitx5 trên GNOME, install.sh nay nói rõ trước câu "Tiếp tục?" sẽ đổi gì cho tài khoản và cách
  trả lại bằng `--uninstall`, rồi giới thiệu bản Ngó Sen cho GNOME chạy trên IBus kèm lệnh cài. Máy chưa có
  gói bản IBus (như Debian 12) hoặc đang dùng sẵn bản IBus thì không giới thiệu (#400, #410).
- install.sh đổi "Tiếp tục? [c/K]" (c = có, K = không) thành "Tiếp tục? [y/N]" như đa số lệnh Linux.
  Gõ y, yes hoặc c để đồng ý; bấm Enter không gõ gì vẫn là không (#398).
- Cửa sổ cài đặt dùng xanh men của Ngó Sen cho ô đã đánh dấu, trang đang chọn ở thanh bên, focus và
  vùng chọn, thay cho màu nhấn desktop (KDE/GNOME); trước đây chỉ nút chế độ gõ đang chọn và thông báo “Đã lưu”
  dùng xanh men. Màu này dùng cho cả giao diện sáng và tối; sắc xanh ở giao diện tối đậm hơn trước một chút để
  chữ dễ đọc hơn (#352).
- `install.sh` trên GNOME và Cinnamon (Linux Mint) ở Debian, Ubuntu, Linux Mint, Fedora và openSUSE cài thư viện cửa sổ cài đặt GTK,
  không tải Qt (khoảng 20 MB trên Ubuntu 24.04 GNOME và Mint 22.1). Debian 12 (libadwaita quá cũ), KDE và desktop khác vẫn dùng Qt.
  Arch/CachyOS vẫn cài Qt vì gói Arch không cho chọn GTK hay Qt. Máy đã cài Ngó Sen vẫn giữ bộ Qt, không bị gỡ (#387).

### Sửa

- deepin-editor: mặc định dùng chế độ gạch chân để gõ nhanh không còn đảo chữ, mất hoặc lặp dấu như khi
  dùng Gõ Sen; vẫn giữ chế độ đã chọn cho app qua menu `, không đổi các app khác (#421).
- Cửa sổ cài đặt: bấm "Mặc định" nay báo trước phím chuyển Anh/Việt sẽ về Ctrl+Shift nếu đang dùng phím khác,
  kể cả phím vừa đổi, trong cả cửa sổ Qt và GTK (#414).
- Cửa sổ cài đặt: lưu từ điển riêng không còn xoá chữ bắt đầu bằng dấu # khỏi file; bộ gõ vẫn luôn dùng được
  những chữ này. Khi lưu từ điển hoặc bảng phím (Keymap) bị lỗi giữa chừng, công tắc bật/tắt không còn
  bị lưu lệch với những gì cửa sổ hiện (#367).
- Cửa sổ cài đặt: bấm "Khôi phục…" với file sao lưu bị hỏng nay báo lỗi và không thay đổi gì; trước đây có thể
  làm trống file từ điển riêng và ghi một phần cài đặt (#382).
- Cửa sổ cài đặt mở được khi file `ngosen.conf` có byte không phải UTF-8; trước đây cửa sổ không hiện, mở từ khay
  thì không báo gì (#415).
- Chuyển từ bản fcitx5 sang bản GNOME (IBus) bằng `install.sh --ibus`: Firefox không còn gõ ra chữ thô sau khi
  đăng nhập lại. Trước đây máy có thể vẫn giữ biến bộ gõ của fcitx5 tới lần khởi động lại (#425).
- Trang Giới thiệu và kết quả "Kiểm tra máy tôi" không còn ghi "(Stable)" sau số version, kể cả trên bản thử (#416).
- Hộp thoại hỏi "Khôi phục mặc định" và "Thay thế" bảng phím giờ có nút cùng ngôn ngữ với cửa sổ cài đặt, không còn Yes/No theo ngôn ngữ desktop (#417).
- Người cài gói rồi tự thêm Ngó Sen trong Fcitx5 Configuration không còn bị mất bàn phím tiếng Anh và đổi sang Ctrl+Space sau lần khởi động fcitx5 kế tiếp; máy mới giữ Ctrl+Shift (#419).
- Chuyển từ bản fcitx5 sang bản GNOME (IBus) bằng `install.sh --ibus`: đăng nhập lại là đang ở Ngó Sen, chữ đầu tiên không còn ra không dấu (#420).
- install.sh trên Kali và các bản cập nhật liên tục không còn kéo theo nâng cấp dở các gói Qt: chỉ cài module GTK/Qt của fcitx5 còn thiếu, gói đã có để nguyên (#418).
- Cài bằng `install.sh` không còn in hướng dẫn của gói ("khởi động lại fcitx5", "thêm bộ gõ trong Fcitx5
  Configuration") ngay trước dòng báo đã xong. Chạy lại khi đã đúng bản thì không cài lại gói (Arch, CachyOS không
  còn tạo ảnh snapper) và không khởi động lại fcitx5 (#426).
- Gỡ bằng `install.sh --uninstall` trên máy có im-config 1.1 (Debian testing, Kali, Ubuntu 26.10) bỏ được
  lựa chọn fcitx5 của im-config, không còn ghi `run_im REMOVE` vào `~/.xinputrc`. Khi im-config vẫn chọn fcitx5,
  dòng cuối báo fcitx5 còn chạy và đưa lệnh bỏ đúng với version im-config, không còn hứa "GNOME dùng lại IBus" (#424).
- KDE Wayland: cài hoặc nâng cấp xong thì fcitx5 được KDE bật lại như lúc đăng nhập, nên Ngó Sen vẫn biết đang gõ trong app nào (nhớ chế độ riêng từng app) mà không cần đăng nhập lại (#428).
- WPS Office trên deepin: Gõ Sen không còn để lại chữ cũ khi WPS kết nối với fcitx5 theo đường D-Bus ("thucws" ra "thucưcức" thay vì "thức") (#430).

### Bỏ

- Trang Giới thiệu trong cửa sổ cài đặt không còn dòng "Dựa trên mã của fcitx5-lotus và VMK"; phần ghi công
  hai dự án này vẫn có trong README (#373).
- Không còn gói cho Ubuntu 22.04 (và Linux Mint 21 dựa trên nó); cần Ubuntu 24.04 hoặc Linux Mint 22 trở lên.
  Bản cuối cho Ubuntu 22.04 là 1.6.4. Lệnh cài một dòng báo rõ điều này; máy đã thêm repo APT của Ngó Sen
  thì nên gỡ dòng repo đó, vì `apt update` sẽ báo lỗi thiếu `jammy` (#332).

### Tài liệu

- README ghi rõ Cứu dấu không chạy trong Firefox bản snap cài sẵn trên Ubuntu, và cách cài Firefox từ kho của
  Mozilla (#423).

## [1.6.4-1] — 28/10/2026

Sửa lỗi mất dấu hoặc chữ trong chat và editor của Antigravity trên GNOME (#362, #395); sửa Cứu dấu trong Gõ Sen trên Chrome, Chromium và Brave ở X11 (#360, #390); sửa phím tắt Super khi dùng Gạch chân (#391, #392); sửa lỗi mở cửa sổ cài đặt và Hoàn tác (#376, #383); sửa install.sh khi desktop dùng tiếng Việt hoặc có nguồn apt lỗi, cài được trên deepin, LMDE, Devuan, Parrot, Artix và bỏ phụ thuộc python3-qtpy của .deb (#388, #399, #397, #403, #408).
Tải ở [ngosen-1.6.4-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.6.4-1).

### Sửa

- Cửa sổ cài đặt không còn lỗi không mở được khi file từ điển riêng có chữ không phải UTF-8.
  Trang Từ điển báo không đọc trọn được file (#376).
- Cửa sổ cài đặt: "Hoàn tác" chỉ trả lại đúng thay đổi vừa lưu, không còn làm mất kiểu gõ đã nhớ cho app
  khi chọn từ menu Ngó Sen trong lúc cửa sổ đang mở (#383).
- Sửa lỗi Cứu dấu trên Chrome, Chromium và Brave ở phiên X11: bôi đen `nhanh` (bấm đúp hoặc
  Shift+mũi tên) rồi gõ `s` ra `nhánh`. Chỉ ở Gõ Sen; Tab hoặc Esc vẫn trả lại phím đã gõ
  (#360, #390).
- `install.sh` trên máy để tiếng Việt từng bỏ sót im-config và module gõ fcitx5 cho app GTK, Qt trên Debian, Ubuntu, Mint, MX.
  Nay cài đủ ở mọi ngôn ngữ, tránh thiếu gói khi cài lại hoặc trên MX không cài gói đề xuất (#388).
- Antigravity trên GNOME: Gõ Sen không còn mất dấu khi gõ nhanh trong vùng soạn thảo, nhờ chờ app
  xoá xong chữ cũ lâu hơn khi app chậm (#362, #395).
- Gạch chân: phím tắt Super + chữ (như Super+Q chuyển workspace) không còn bị gõ thành `q`, `ư`; nay đi
  thẳng tới desktop và app như Ctrl, Alt, giữ lại chữ đang gõ dở (#391, #392).
- `install.sh` không còn dừng giữa chừng khi máy có một nguồn apt khác đang lỗi (như Zorin OS có nguồn
  `github.io` hỏng); nay báo nguồn lỗi rồi vẫn cài tiếp (#399).
- `install.sh` cài được trên deepin 23 và 25 (trước đây báo không hỗ trợ). Gói `.deb` không còn đòi
  `python3-qtpy`, gói deepin không có; cửa sổ cài đặt chạy thẳng với PyQt6 (#397).
- `install.sh` cài được trên LMDE, Devuan, Parrot và Artix (trước đây báo không hỗ trợ dù gói Debian, Arch
  dùng được) (#403).
- `install.sh` không còn dừng với lỗi "im-config không đặt được fcitx5" trên deepin và Kali mới cài: nay cài
  kèm `whiptail`, thứ im-config 1.1 cần mà không tự kéo về (#408).

### Test

- Test cài trên LMDE không còn báo lỗi nhầm ở bước máy để tiếng Việt: ảnh LMDE đặt sẵn `LC_ALL` tiếng Anh, đè
  lên ngôn ngữ test đặt (#405).

## [1.6.3-1] — 27/10/2026

Sửa lỗi gõ chữ trong editor và ô chat của Antigravity trên GNOME (#362, #365); sửa lỗi Cứu dấu ở Gõ Sen khi backspace về cuối chữ trước hoặc bấm chuột vào giữa chữ (#358, #370).
Tải ở [ngosen-1.6.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.6.3-1).

### Sửa

- Antigravity trên GNOME: gõ trong vùng soạn thảo không còn để nguyên chữ thô (`vieetj`), và ô chat
  không còn mất hay rối chữ khi gõ nhanh (#362, #365).
- Sửa lỗi Cứu dấu khi backspace về chữ trước (`sưa oke|` → backspace 4 lần → `sưa|` + `s` → `sứa`) hoặc
  bấm chuột vào giữa chữ (`nh|anh` + `s` → `nhánh`). Chỉ ở Gõ Sen; Tab hoặc Esc vẫn trả lại phím đã gõ
  (#358, #370).

## [1.6.2-1] — 27/10/2026

Cứu dấu sau khi bấm chuột ngay sau chữ, chỉ ở Gõ Sen (#327); `install.sh --ibus` cài
[Ngó Sen cho GNOME](https://github.com/ngosen/ibus-ngosen) (#330); repo APT và pacman có thêm gói
`ibus-ngosen` (#333); lệnh gỡ chỉ tắt những gì lệnh cài đã bật (#328).
Tải ở [ngosen-1.6.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.6.2-1).

### Thêm

- Cứu dấu không cần bôi đen: bấm chuột ngay sau chữ đã gõ rồi gõ phím dấu là chữ đổi dấu (`nhanh|` + `s` →
  `nhánh`); Tab hoặc Esc trả lại chữ đã gõ. Bấm vào giữa chữ thì phím gõ như thường. Chỉ ở Gõ Sen (#118, #327).
- `install.sh --ibus` cài Ngó Sen cho GNOME (bản IBus) và thêm vào nguồn nhập của GNOME. Tài khoản đang
  dùng bản fcitx5 thì lệnh hỏi lại trước khi chuyển; `--ibus --uninstall` gỡ bản IBus mà không đụng bản
  fcitx5 (#330, #334).
- Repo APT và pacman của Ngó Sen có thêm gói `ibus-ngosen` (Ngó Sen cho GNOME), cùng key và cùng dòng
  repo (#333).

### Sửa

- `install.sh --uninstall` chỉ tắt những gì lệnh cài đã bật: extension Input Method Panel, extension sửa lỗi
  gõ của GNOME 50 và im-config mà người dùng tự bật từ trước được giữ nguyên (#328).
- Ghi chú dưới ô Cứu dấu trong cửa sổ cài đặt nói rõ chỉ đổi dấu thanh (sắc, huyền, hỏi, ngã, nặng):
  bôi đen `nguoi` rồi gõ phím dấu không ra `người` được (#329).

## [1.6.1-1] — 26/10/2026

Sửa gợi ý Cứu chữ / Cứu dấu để theo ngôn ngữ giao diện của Ngó Sen, mặc định tiếng Việt (#322);
Ngó Sen tự có trong danh sách bộ gõ khi fcitx5 chạy lần đầu sau khi cài bằng package trên desktop
tiếng Việt (#300, #316); chữ trong ô mật khẩu không còn bị ghi vào log gỡ lỗi (#321).
Tải ở [ngosen-1.6.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.6.1-1).

### Sửa

- Khi bật log để gỡ lỗi, chữ gõ trong ô mật khẩu không còn bị ghi vào log; log chỉ ghi "(hidden)" (#321).
- Cài Ngó Sen bằng package (apt, package tải về) trên máy để ngôn ngữ tiếng Việt: lần đầu fcitx5 chạy, Ngó Sen
  tự có trong danh sách bộ gõ, không phải thêm tay. Máy để tiếng Anh vẫn cần thêm tay hoặc dùng lệnh cài một dòng (#300, #316).
- Dòng gợi ý cạnh con trỏ của Cứu chữ và Cứu dấu theo "Ngôn ngữ giao diện" của Ngó Sen như menu tray: mặc định
  tiếng Việt, kể cả khi desktop dùng tiếng Anh (#322).

### Tài liệu

- README thêm mục "Tính năng chính": Cứu chữ, Cứu dấu, phím chuyển Anh/Việt, phím chốt chữ, gõ tắt,
  menu tray và cửa sổ cài đặt, mỗi tính năng kèm ví dụ (#319).

## [1.6.0-1] — 26/10/2026

Cứu chữ đổi chữ gõ khi quên bật tiếng Việt thành chữ có dấu khi bật lại (#82, #232, #239, #243, #290);
Cứu dấu cho bôi đen chữ rồi gõ phím dấu để đổi dấu (#272, #290).
Có phím riêng chuyển Anh/Việt: cài mới dùng Ctrl+Shift như UniKey, đã cài giữ phím cũ (#234).
Cửa sổ cài đặt thêm giải thích (#281), menu tray thêm mục chuyển Telex/VNI (#274); cập nhật bằng
install.sh tự nạp lại fcitx5, không cần đăng xuất, trừ KDE Wayland (#230).
Tải ở [ngosen-1.6.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.6.0-1).

### Thêm

- Phím riêng chuyển tiếng Anh/Việt; ở tiếng Anh, gõ như không có bộ gõ. Nhớ chế độ qua lần đăng xuất.
  Cài mới bắt đầu ở tiếng Anh, dùng Ctrl+Shift như UniKey; đã cài từ trước giữ Ctrl+Space.
  App có chế độ riêng thì phím chuyển đổi riêng app đó. Menu ` chỉ mở ở tiếng Việt; tiếng Anh gõ dấu ` (#234)
- Thêm ô "Phím chuyển Anh/Việt" ở đầu trang Phím tắt trong cửa sổ cài đặt, gợi ý dùng Ctrl+Shift
  như UniKey nếu đang dùng phím khác; nhắc phím chuyển của fcitx5 vẫn đưa sang bộ gõ khác còn trong nhóm. (#242)
- Ghi được phím tắt chỉ gồm Ctrl+Shift hoặc Shift phải khi thả phím trong cửa sổ cài đặt.
  Phím chuyển Anh/Việt nhận Ctrl+Shift như nhau dù dùng bên trái, bên phải hay bấm phím nào trước. (#244)
- Cứu chữ: quên bật tiếng Việt mà đã gõ `tieengs vieetj`, bấm phím Anh/Việt của Ngó Sen hay chuyển sang
  Ngó Sen thì chữ đổi ngay thành `tiếng việt`, cạnh con trỏ hiện "Cứu chữ: Tab hoặc Esc để trả lại chữ
  đã gõ" (#82, #232, #239, #243, #290).
- Cứu chữ không tự đổi khi trong đoạn có chữ gõ lại vẫn y nguyên (như `abc` trong `abc tieengs`), vì
  thường đó là tiếng Anh gõ có chủ ý. Khi đó chỉ hiện gợi ý `abc tieengs → abc tiếng` kèm dòng
  "Cứu chữ: Enter để đổi, Tab hoặc Esc để giữ nguyên": Enter gõ lại có dấu (Enter lần nữa mới tới app,
  Tab hoặc Esc trả lại như cũ); khi chưa nhận, Tab, Esc hoặc phím khác thì bỏ qua (#80, #290).
- Cứu chữ không ghi nhớ gì trong ô mật khẩu, quên đoạn đã gõ khi bấm chuột, Enter, phím mũi tên hay chuyển
  ô, và không hiện ở app không cho bộ gõ xoá chữ (#71). Gợi ý đang hiện cũng mất khi bấm chuột sang chỗ
  khác, nên Enter không xoá nhầm chữ ở chỗ mới (#269).
- Cứu dấu: bôi đen chữ đã gõ xong rồi gõ phím dấu là chữ đổi dấu ngay (`nhanh` + `s` → `nhánh`).
  Gõ tiếp chữ cái thì Ngó Sen hiểu là đang gõ chữ mới đè lên, nên trả lại phím vừa gõ (`nhanh` + `sách`
  vẫn ra `sách`); gõ phím dấu khác thì đổi dấu tiếp (`nhánh` + `f` → `nhành`). Tab, Esc hoặc gõ lại
  đúng phím dấu đó thì trả lại phím đã gõ, như gõ `2` hai lần ở VNI để được số `2`. Thêm, đổi, bỏ dấu
  thanh ở app hỗ trợ surrounding text; bật sẵn trong Gõ chữ → Gõ nhanh (#272, #290).
- Ô "Cứu chữ: gõ lại có dấu khi quên bật tiếng Việt" ở trang Gõ chữ, nhóm Gõ nhanh, bật sẵn, kể cả khi
  nâng cấp từ version cũ đã lưu cài đặt. Tắt ô thì Ngó Sen không ghi nhớ phím gõ lúc chưa bật tiếng Việt
  (#122, #315).
- Khi icon hoặc menu tray bị mất hay treo, chạy `ngosen-save-log` trong terminal để lưu nhật ký gõ của Ngó Sen.
  Lệnh in đường dẫn file đã lưu, ví dụ `~/.local/state/ngosen/typing-<ngày giờ>.log`; chỉ tài khoản của bạn
  đọc được file này (#197).
- Khi bật "Gõ tắt chữ hoa", gõ macro chỉ viết hoa chữ đầu sẽ viết hoa chữ đầu nội dung, tiện dùng ở đầu câu:
  với `ko` → `không`, gõ `Ko` ra `Không` thay vì `không`. Nội dung đã có chữ hoa vẫn giữ nguyên: với
  `ip` → `iPhone`, gõ `Ip` vẫn ra `iPhone` (#203).
- "Phím chốt chữ" ở trang Gõ chữ, nhóm Cách bỏ dấu (mặc định Ctrl): bấm rồi thả riêng phím để giữ nguyên từ,
  không thêm dấu, tự khôi phục hay bung macro; phím tiếp theo bắt đầu từ mới. Gõ `tunx`, Ctrl rồi Space
  giữ `tũn`. Thay tuỳ chọn bỏ qua gõ tắt; ai đã chọn Shift, Ctrl hoặc Alt vẫn giữ phím đó (#219).
- Menu tray có thêm mục "Tự viết hoa" để bật, tắt nhanh từng kiểu viết hoa, ví dụ tắt khi gõ lệnh trong
  terminal (#240, #241).
- Menu tray có thêm mục "Kiểu gõ" để chuyển nhanh giữa Telex và VNI, có dấu chọn ở kiểu đang dùng và lưu
  ngay như khi chọn trong cửa sổ cài đặt. Các kiểu khác vẫn chọn ở trang Gõ chữ; khi dùng các kiểu đó,
  cả Telex và VNI đều không có dấu chọn (#274).
- Thêm nhóm "Hiện trong menu khay" ở trang Giao diện để bỏ chọn các mục muốn ẩn khỏi menu tray.
  Mỗi ô chọn có cùng biểu tượng với mục trong menu. Mặc định hiện tất cả như trước; "Cài đặt" và
  "Lưu nhật ký gõ" luôn có trong menu (#275).
- Tách Giao diện và Giới thiệu thành hai trang riêng ở thanh bên cửa sổ cài đặt, bỏ trang Khác.
  Trang Giao diện thêm dòng "Trên khay:" để xem trước biểu tượng tray cho tiếng Việt và tiếng Anh,
  cập nhật ngay khi bật/tắt "Sử dụng biểu tượng trạng thái Ngó Sen" hoặc đổi "Màu biểu tượng" (#276).
- Menu tray, menu chế độ và cửa sổ cài đặt của Ngó Sen mặc định dùng tiếng Việt, kể cả khi
  desktop dùng tiếng Anh. Đổi sang tiếng Anh bằng "Ngôn ngữ giao diện" ở đầu trang Giao diện: menu tray đổi
  ngay, cửa sổ cài đặt đổi khi mở lại. Các mục cuối menu tray (Restart, Input Method Settings, Exit) thuộc
  fcitx5 nên vẫn theo ngôn ngữ desktop (#277).
- Thêm giải thích ngắn dưới mỗi tuỳ chọn trong cửa sổ cài đặt, ở trang Gõ chữ, Phím tắt và Giao diện,
  thường kèm ví dụ; ghi rõ các phím 1, q, w, e, r chỉ dùng khi menu chế độ đang mở. Cách gõ không thay
  đổi (#281).
- Tuỳ chọn "Tự viết hoa chữ đầu văn bản và đầu dòng" (thử nghiệm, mặc định tắt) ở trang Gõ chữ, nhóm Gõ nhanh:
  gõ `xin` vào ô trống hoặc đầu dòng mới ra `Xin`. Không áp dụng ở thanh địa chỉ, ô mật khẩu và app không cho
  bộ gõ đọc chữ trong ô. Dùng được cả trên GNOME, kể cả Chrome (đã test trên GNOME 46 và GNOME 50).
  Trên GNOME 50, Chrome và các app tương tự chưa viết hoa chữ đầu ô trống, nhưng đã viết hoa đầu dòng mới
  sau Enter. App GTK chạy qua Wayland (đã test trên Plasma) vẫn chưa viết hoa đầu dòng mới sau Enter
  (#238, #241, #283).

### Thay đổi

- Ngó Sen tự chuyển Anh/Việt; cập nhật bỏ bàn phím (như keyboard-us) khỏi fcitx5 một lần, giữ phím chuyển cũ.
  Không bỏ nếu có từ hai bàn phím hoặc bộ gõ khác; bàn phím thêm lại vẫn được giữ.
  Cài mới bằng install.sh: danh sách chỉ có Ngó Sen (#237, #248)
- Gói Debian 12 dùng lõi gõ Rust như các gói khác; cách gõ không đổi. Ngó Sen bỏ lõi Go.
  Debian 12 đã có Rust 1.96 trong security updates (`rustc-web`, `cargo-web`).
  Build từ source cần Rust 1.88+ và cargo, không cần Go (#223).
- Plugin Ngó Sen nhỏ đi khoảng một phần ba (2,1 MB còn 1,4 MB trên Fedora 44) nhờ bỏ phần code không dùng
  khi build; cách gõ không đổi (#224).
- Cập nhật Ngó Sen bằng `install.sh` thì fcitx5 tự nạp bản mới, gõ được ngay mà không cần đăng xuất; các app đang
  mở vẫn gõ tiếp được. Riêng KDE Wayland vẫn cần đăng xuất rồi đăng nhập lại (#230).
- Khi tắt tiếng Việt, icon tray đổi từ V xám sang lát củ sen tròn bảy lỗ trên ô xám, cùng cỡ icon V.
  Trên GNOME dùng extension "Input Method Panel" (kimpanel), thanh trên hiện icon Ngó Sen thay chữ "vi"
  như KDE, Xfce, Cinnamon. Popup cạnh con trỏ khi chuyển bộ gõ trong fcitx5 hiện "Ngó Sen (Telex)" hoặc
  "Ngó Sen (Tắt)" thay "vi" (#233).
- Gói .deb, .rpm và Arch không còn dọn uinput server của version trước 0.5.0 khi cài hoặc nâng cấp, vì
  fcitx5-lotus bản gốc vẫn dùng service và tài khoản `uinput_proxy` đó; gói .deb bỏ dependency `passwd`.
  Ai tự build version cũ vẫn có các bước dọn trong TU-DUNG.md (#257).
- Nâng thư viện gõ Rust bamboo-core từ 0.4.1 lên 0.5.2 để dùng được version phf mà Debian cung cấp,
  một bước để đóng gói Ngó Sen vào kho Debian chính thức. Cách gõ không đổi.
  Build từ source vẫn cần Rust 1.88+ (#298).

### Sửa

- Gỡ bằng `install.sh --uninstall` trên GNOME không còn xoá file `~/.config/environment.d/90-ngosen.conf`
  khi người dùng đã sửa nó sau khi cài; chỉ xoá khi file còn đúng như lúc cài (#317).
- Sửa biểu tượng Ngó Sen trên thanh trên cùng GNOME nhỏ hơn biểu tượng mạng, loa. (#245, #246)
- Cứu chữ không hiện khi phím chuyển là Ctrl+Space (phím mặc định của fcitx5) hay một phím tắt khác đặt trong
  fcitx5, và không chạy trong kitty (#83).
- App GTK3 đi qua GNOME Shell không còn mất dấu khi gõ: `trơi`, `ban`, `viêt` thay vì `trời`, `bạn`, `việt`.
  Ngó Sen chờ app báo đã xoá chữ rồi mới commit chữ có dấu; terminal không báo vẫn dùng thời gian chờ
  cố định (#231).

### Tài liệu

- Lộ trình thêm thông báo "Có gì mới" và mẹo dùng Ngó Sen trong cửa sổ cài đặt (#148). "Có gì mới" chưa
  có trong 1.6.0, đã dời sang 1.7.0.

### Test

- Test mới: bấm rồi thả Shift hay Ctrl giữa từ không chốt từ đang gõ (`vieet`, Shift, `j` vẫn ra `việt`); người
  dùng không thấy khác gì (#155).
- Thêm `misc/editor-test`: trang test cho 15 web editor (Lexical, TinyMCE, CKEditor, Monaco, xterm.js…)
  và script gõ Telex rồi kiểm tra kết quả trong Firefox hoặc Chromium trên X11. Dùng để tìm lỗi gõ nhanh
  đã sửa ở #289; người dùng không thấy khác gì (#291).
- Test cài đặt trên CI không còn đỏ ngẫu nhiên ở Kali: container dọn tiến trình fcitx5 đã thoát như máy
  thật; người dùng không thấy khác gì (#313).
- Thêm nhãn `test-build` để tự động build version thử riêng cho pull request, có gói cho mọi bản phân phối
  (.deb, .rpm, Arch), phát hành dưới dạng pre-release `pr-<số PR>-build` và đặt link trong pull request.
  Cài bằng cùng lệnh cài một dòng như version thử `next-build`, chỉ khác link. Mỗi push mới vào pull request
  thay thế các gói; đóng pull request hoặc gỡ nhãn sẽ xóa version thử. Người báo lỗi có thể test phần sửa lỗi
  trước khi merge (#311).

## [1.5.8-1] — 26/10/2026

Sửa lỗi cửa sổ cài đặt không lưu được thay đổi trên version 1.5.7 dù fcitx5 đang chạy (#303, #305);
người dùng version 1.5.7 nên cập nhật. README bổ sung mục “Thiết lập sau khi cài package” cho máy cài
từ repo hoặc package tải về, vì cách cài này không thêm Ngó Sen vào danh sách bộ gõ và không chuyển
IBus sang fcitx5 (#301).
Tải ở [ngosen-1.5.8-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.8-1).

### Sửa

- Cửa sổ cài đặt của 1.5.7 không lưu được gì và báo “Không lưu được”, dù fcitx5 vẫn chạy (#303, #305).

### Tài liệu

- README: thêm mục “Thiết lập sau khi cài package” cho máy cài Ngó Sen từ repo hoặc package tải về, vì
  cách cài này chưa thêm Ngó Sen vào danh sách bộ gõ và không đổi IBus sang fcitx5 (#301).

## [1.5.7-1] — 24/10/2026

Sửa lỗi mở cài đặt trên KDE Plasma Wayland (#278), lưu cài đặt sau khi fcitx5 khởi động lại (#279),
thêm dấu trong trình soạn thảo rich text trên Firefox (#285), thứ tự phím trên Firefox X11 (#289)
và thêm dấu sau Backspace trong terminal dùng xterm.js trên Firefox X11 (#292) với Gõ Sen;
sửa lỗi phải nhấn Enter hai lần để gửi trên gemini.google.com với Preedit (#286).
Giảm phần phụ thuộc của package .deb (#280) và thêm liên kết Facebook Page của Ngó Sen vào README (#284).
Tải ở [ngosen-1.5.7-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.7-1).

### Sửa

- KDE Plasma Wayland: chọn "Cài đặt" trong menu tray thì cửa sổ cài đặt đóng ngay, không hiện ra, khi
  máy có PyQt5 do gói khác cài vào (gặp trên CachyOS). Giờ cửa sổ mở được (#278).
- Nếu cửa sổ cài đặt đang mở lúc fcitx5 khởi động lại (ví dụ sau khi cài version mới), đổi cài đặt hiện
  "Đã lưu" nhưng không lưu gì. Giờ thay đổi được lưu (#279).
- Gói .deb (Debian, Ubuntu, Linux Mint…) không còn cài cả bộ PyQt6 kèm engine trình duyệt mà cửa sổ
  cài đặt không dùng. Trên Ubuntu 26.04 sạch, dung lượng thêm ngoài fcitx5 giảm từ khoảng 456 MB xuống 22 MB.
  Ngó Sen và cửa sổ cài đặt vẫn hoạt động như cũ. Các package đã cài vẫn giữ lại; dùng `sudo apt autoremove`
  để gỡ nếu không còn package nào khác cần chúng (#280).
- Trong ô soạn thảo có định dạng của Firefox (ví dụ ô viết bài trên voz) ở chế độ Gõ Sen, gõ "toan", dấu
  cách, xoá dấu cách rồi gõ "s" thì ra "toans" thay vì "toán". Giờ gõ đúng thành "toán" (#285).
- Sửa lỗi trong chế độ Preedit (từ đang gõ có gạch chân) trên gemini.google.com: nhấn Enter một lần để gửi,
  không còn xuống dòng rồi phải nhấn lần hai. Ngó Sen hoàn tất từ trước, rồi gửi Enter sau một chút để Gemini
  nhận phím. Đã test trên Ubuntu 26.04 với Firefox (#286).
- Gõ Sen trên Firefox X11: khi gõ nhanh, dấu cách hoặc chữ ngay sau từ vừa thêm dấu có thể chen vào giữa từ,
  như "tiếng việt" thành "ti ếngvi ệt", trong cả ô văn bản thường và TinyMCE, Lexical. Giờ các phím giữ đúng
  thứ tự đã gõ (#289).
- Gõ Sen trong terminal trên web dùng xterm.js (VS Code for the web, Jupyter, web SSH): gõ "toan", dấu
  cách, BackSpace xoá dấu cách rồi gõ "s" thì ra "toans" thay vì "toán" trên Firefox X11. Giờ gõ đúng thành
  "toán". Đã test trên Firefox X11 (Linux Mint); Chromium X11 đã gõ đúng từ trước (#292).

### Tài liệu

- README thêm link trang Facebook của Ngó Sen, nơi đăng tin version mới và bài blog; hỏi đáp và báo lỗi vẫn ở
  GitHub (#284).

## [1.5.6-1] — 23/10/2026

Sửa lỗi Gõ Sen trong Google Sheets trên X11 với browser dựa trên Chromium (#258, #261), trong app GLFW
qua XWayland như Minecraft Java (#247) và lỗi lệnh cài trên KDE Plasma Wayland (#251).
Tải ở [ngosen-1.5.6-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.6-1).

### Sửa

- Sửa mô tả ở trang Giới thiệu trong cửa sổ cài đặt cho khớp với README (#249).
- KDE Plasma Wayland: app X11 chạy qua XWayland, như Minecraft 26.2 trở về trước hay xterm, không gõ được tiếng
  Việt mà chỉ ra chữ Telex thô, vì lệnh cài chưa đặt biến `XMODIFIERS`. Giờ lệnh cài đặt biến này; đăng xuất rồi
  đăng nhập lại để áp dụng (#251).
- Sửa trang Gõ chữ trong cửa sổ cài đặt bị cắt chữ và hiện thanh cuộn ngang khi dùng font hệ thống lớn (#250).
- Trên GNOME khi chưa cài Qt theme, thanh cuộn trong cửa sổ cài đặt nay mảnh, bo tròn, không có nút mũi tên
  và theo theme sáng/tối (#252).
- Trên GNOME, cửa sổ cài đặt đổi sáng/tối theo GNOME khi mở và khi chuyển chế độ. Trước đây chuyển sang tối
  thì cửa sổ vẫn sáng và ô tick mất viền. Cần Qt 6.8 trở lên; Qt cũ hơn vẫn dùng giao diện sáng như trước (#253).
- Gõ Sen trong app dùng GLFW chạy qua XWayland, như Minecraft Java: sau khi bấm Backspace một lần, chữ cũ không
  còn bị xoá khi thêm dấu (`tieengs` ra `tieêngếng`). Nguyên nhân là GLFW bỏ qua phím Backspace có thời điểm
  không mới hơn lần bấm trước, mà Ngó Sen gửi phím với thời điểm 0 (#247).
- Sau khi update gói Ngó Sen, fcitx5 vẫn dùng version cũ để gõ cho đến khi đăng xuất hoặc fcitx5 khởi động lại,
  nhưng trang Giới thiệu trong cửa sổ cài đặt đã hiện số version mới, dễ khiến người dùng báo lỗi nhầm version.
  Giờ trang này hiện dòng đỏ dưới số version khi fcitx5 còn chạy Ngó Sen từ trước update, nhắc đăng xuất rồi
  đăng nhập lại; "Kiểm tra máy tôi…" cũng liệt kê tình trạng này là cảnh báo (#212).
- Log gõ lưu từ menu khay giữ được đoạn gõ dài hơn: browser như Edge và Chrome báo cùng nội dung ô nhiều lần
  mỗi phím, khiến phần lớn 400 event cuối là các dòng lặp, chỉ còn khoảng 12 giây gõ; từ gõ sai trước đó
  một chút đã mất khỏi log. Giờ nội dung báo giống hệt lần ngay trước không được lưu lại. Với một log thực
  tế từ Edge, 401 dòng còn 118 dòng, nên log giữ được đoạn gõ dài gấp khoảng ba lần (#213).
- Sửa lỗi nhảy, mất chữ khi dùng Gõ Sen trên X11 trong Google Sheets ở trình duyệt dựa trên Chromium (#258, #261).

### Tài liệu

- Trang "How Vietnamese people type" chuyển Firefox Bugzilla 2080478 từ lỗi người khác báo sang lỗi Ngó Sen xác nhận:
  Firefox trên Wayland báo surrounding text trễ một edit, nên input method xoá theo surrounding text sẽ gõ sai chữ.
  Test KDE Plasma, Firefox 157 vẫn sai dù cách phím 1,5 s; protocol log đã đính kèm bug Firefox (#211)
- Trang "How Vietnamese people type" (`docs/typing-without-preedit.md`) thêm lỗi Firefox do Ngó Sen báo:
  address bar trên Linux không báo input purpose là URL cho input method (Bugzilla 2084459, theo dõi ở #215).
  Trang cũng giải thích Firefox báo input purpose là URL trên Windows và Android, nhưng không báo trên Linux (#216).
- "How Vietnamese people type" sửa nhận định GNOME Shell báo surrounding text trễ hàng chục ms, chậm một edit:
  GNOME 51/IBus báo trong vài ms. GTK 3/4 app thường xử lý commit trước Backspace input method vừa forward,
  khiến Backspace xóa chữ mới; trang giải thích và dẫn lỗi Ngó Sen báo (GTK issue 8431). Cũng liệt kê lỗi
  đã xác nhận trước đó: Chromium GTK IM không báo surrounding text (Chromium issue 40146869, theo dõi ở #220) (#221)
- "How Vietnamese people type" thêm GTK issue 3465 vào lỗi người khác báo, được xác nhận ở đây: GTK IM module
  của input method không chuyển được Backspace đã forward đến ô nhập GTK 4. Test GNOME 51, GTK 4.24.1 qua
  GTK 4 module của IBus: mất 19/19 Backspace đã forward (theo dõi ở #225) (#226)
- "How Vietnamese people type" thêm hai lỗi LibreOffice người khác báo, test Ngó Sen xác nhận (theo dõi ở #227):
  LibreOffice bug 139807: Backspace chạy như shortcut bất đồng bộ, commit ngay sau lại đến trước (Writer 26.8.1: 17/19 edit).
  LibreOffice bug 173064: Calc dùng giao diện Qt và KDE (mặc định trên KDE Plasma) không báo input method khi click
  cell khác; trang nói rõ lỗi ở giao diện Qt và KDE, không phải Wayland nói chung (#228)
- README thêm hướng dẫn tránh mất chữ đang gõ dở khi bấm chuột ở chế độ Preedit trên GNOME Wayland trong Chrome
  và app dựa trên Chromium chạy thẳng trên Wayland. Lỗi do fcitx5 5.1.19 trở về trước, version 5.1.20 đã sửa;
  dùng Gõ Sen hoặc gõ xong chữ bằng phím cách rồi mới bấm chuột (#266).

## [1.5.5-1] — 21/10/2026

Sửa lỗi gõ dấu trên thanh địa chỉ Firefox Flatpak khi autofill và lỗi macro có chữ viết tắt viết hoa.
Tải ở [ngosen-1.5.5-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.5-1).

### Sửa

- Gõ dấu trên thanh địa chỉ Firefox cài từ Flatpak khi đang autofill URL (phần địa chỉ tự điền
  sau con trỏ được bôi đen) không còn làm rối từ: `ee` ra `ê` thay vì `eê`, `es` ra `é` thay vì
  `eé`, `dduowcj` ra `được` thay vì `dđược`. Trước đây app Flatpak báo app ID `org.mozilla.firefox`
  thay cho `firefox` nên Ngó Sen không nhận ra. Giờ Ngó Sen nhận ra app cài từ Flatpak theo tên
  thường của app; log gõ ghi cả hai tên, như `firefox (org.mozilla.firefox)` (#200, #204).
- Macro có chữ viết tắt lưu bằng chữ hoa, như `VN` → `Việt Nam`, giờ mở rộng được; trước đây không bao giờ
  khớp. Nếu cùng chữ viết tắt được lưu với nhiều cách viết hoa, Ngó Sen dùng bản viết thường, nếu không có
  thì dùng bản lưu đầu tiên. Trình sửa macro trong cửa sổ cài đặt coi `VN` và `vn` là cùng chữ viết tắt,
  đề nghị cập nhật thay vì thêm bản thứ hai (#194).
- Test tự động phát hiện Gõ Sen có thể dựng lại sai macro kết thúc bằng dấu ngoặc kép hoặc dấu ba chấm
  khi backspace về từ vừa gõ (`q` → `“quá”`, rồi backspace và `s` ra `“qua”s`), hoặc từ dùng charset
  VNI Windows (ra `ñöä`). Bản trước không gặp lỗi này khi test trên Ubuntu GNOME và Linux Mint trong ô GTK,
  LibreOffice Writer, xterm, nên thay đổi chỉ để phòng lỗi. Từ thường vẫn mở lại được trong VNI Windows /
  TCVN3: `ban`, Space, backspace, `f` ra `bàn` (#199).
- Trên thanh địa chỉ Firefox, khi Firefox autofill địa chỉ (gõ `g` điền thành `google.com/`), gõ chữ trùng với
  chữ tiếp theo của địa chỉ bị hiểu nhầm là bấm chuột, làm mất từ đang gõ: `gox` ra `gox`, `daaus` ra `daáu`.
  Giờ `gox` ra `gõ` và `daaus` ra `dấu`. Đã test với Firefox cài từ Flatpak trên Ubuntu GNOME (#209).

## [1.5.4-3] — 20/10/2026

Chỉ tăng lần đóng gói để đưa các form GitHub mới (#190) lên nhánh mặc định của GitHub, code chương trình giữ nguyên như 1.5.4-1 và 1.5.4-2.
Tải ở [ngosen-1.5.4-3](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.4-3).

### Tài liệu

- Viết lại form yêu cầu tính năng ngắn hơn, thêm form báo lỗi cài đặt hoặc cập nhật; issue mới phải đi qua
  một form, không còn mở issue trống; câu hỏi chuyển sang mục Hỏi đáp ở Discussions. (#190)

## [1.5.4-2] — 20/10/2026

Chỉ tăng lần đóng gói để đưa mẫu báo lỗi mới (#188) lên nhánh mặc định của GitHub, code chương trình giữ nguyên như 1.5.4-1.
Tải ở [ngosen-1.5.4-2](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.4-2).

### Tài liệu

- Viết lại mẫu báo lỗi cho Ngó Sen: ưu tiên “Kiểm tra máy tôi…” để tự điền báo cáo, yêu cầu nhật ký từ
  “Lưu nhật ký gõ”, chế độ gõ (Gõ Sen, Gạch chân, Chọn Emoji), app và Wayland hay X11; hướng dẫn lấy log
  fcitx5 hoặc backtrace khi fcitx5 bị treo. (#188)
- `docs/typing-without-preedit.md` nói rõ nhận định về surrounding text của Chromium chỉ áp dụng cho GTK IM (#184).
- `docs/typing-without-preedit.md` liệt kê các báo lỗi upstream do người khác gửi (#186).

## [1.5.4-1] — 20/10/2026

Version sửa lỗi: Gõ Sen trong Chrome/Chromium trên Wayland ghép dấu đúng hơn ở TikTok và Draft.js;
sửa lỗi macro mất dấu cách.
Tải ở [ngosen-1.5.4-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.4-1).

### Sửa

- Gõ Sen trong Chrome/Chromium trên Wayland không còn để nguyên `ddungs rooif` thay vì `đúng rồi` trong bình
  luận TikTok hay không ghép dấu ở từ đầu ô Draft.js khi chữ gợi ý biến mất. Chrome trên GNOME cũng sửa lỗi mất
  chữ trong bình luận TikTok và ô Draft.js thường: `xin chào` thành `xin ch`, `đẹp` thành `ẹp`. Ngó Sen giữ từ
  khi ô mất focus rồi có lại ngay, chờ trang vẽ lại ô mới commit. Tuy vậy, trong Chrome trên GNOME, từ đầu có
  dấu thanh gõ ngay sau khi bấm vào ô Draft.js đôi lúc vẫn mất chữ; các từ sau bình thường (#176, #180).
- Macro có nội dung bắt đầu bằng chữ viết tắt, như `e` → `em`, không còn mất dấu cách khi nhấn Space:
  gõ `e ko` cho ra `em không` thay vì `emkhông` (#179).

### Tài liệu

- README hướng dẫn thêm repo để update bằng dnf, apt, pacman hoặc zypper (#174).
- Thêm `docs/typing-without-preedit.md` (tiếng Anh): kiểu gõ không preedit cần gì ở app, Ngó Sen đang xoá chữ
  bằng những cách nào, và app nào sửa gì thì bỏ được cách vòng; làm nguồn cho trang kêu gọi hỗ trợ trên website (#181).
  Trang đổi tên thành "How Vietnamese people type" / "Cách người Việt gõ" (#183).

## [1.5.3-2] — 20/10/2026

Chỉ tăng lần đóng gói để sửa lỗi build Fedora COPR (#169), code chương trình giữ nguyên như 1.5.3-1.
Tải ở [ngosen-1.5.3-2](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.3-2).

### Sửa

- Sửa lỗi build Fedora COPR khiến `dnf upgrade` từ kho nguyenphi/ngosen không nhận được version 1.5.3 (#169).

## [1.5.3-1] — 19/10/2026

Sửa lỗi Gõ Sen khi backspace, trong gnome-text-editor, thanh địa chỉ Firefox ESR và các browser dựa trên Firefox, XIM trên X11 và Wine trên Wayland; thêm kho cài đặt và gói Ubuntu 26.10.
Tải ở [ngosen-1.5.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.3-1).

### Thêm

- Mỗi version phát hành được tự dựng trên kho COPR `nguyenphi/ngosen`, để người dùng Fedora lên version mới bằng
  `dnf upgrade`: bật kho bằng `sudo dnf copr enable nguyenphi/ngosen` (#133, #134).
- Kho APT có chữ ký cho Debian, Ubuntu và các bản dựa trên chúng, để lên version mới bằng `apt upgrade` (#135).
- Kho pacman có chữ ký cho Arch, CachyOS và EndeavourOS, để lên version mới bằng `pacman -Syu` (#137).
- Kho openSUSE Tumbleweed có chữ ký, để lên version mới bằng `zypper up` (#140).
- Có gói cho Ubuntu 26.10: lệnh cài một dòng và kho APT nhận Ubuntu 26.10 trên máy x86_64 và ARM 64-bit (#150).

### Thay đổi

- Test X11 của bản Nix tắt Xvfb khi xong, không còn treo khi chạy ngoài sandbox; người dùng không thấy
  khác gì (#147).

### Sửa

- Gõ Sen trong WordCraft và các app dùng XIM trên phiên X11 không còn rối chữ (như `dââấ` thay vì `dấu`): Ngó
  Sen xoá chữ bằng phím thật qua XTEST thay vì gửi backspace qua XIM (#156).
- Gõ Sen trong Wine 11 (phần mềm Windows) trên phiên Wayland không còn rối chữ (như `tiêến` thay vì `tiếng`):
  Ngó Sen gửi phím xoá thẳng vào cửa sổ app, không hiện hộp hỏi quyền điều khiển (#158).
- Gõ trên thanh địa chỉ Firefox ESR (bản Firefox mặc định của Debian) khi Firefox đang tự điền địa chỉ không còn
  ra chữ thừa (như `coờ` thay vì `cờ`) (#162).
- Gõ trên thanh địa chỉ của các trình duyệt dựa trên Firefox (Zen, LibreWolf, Waterfox, Floorp, Mullvad Browser,
  GNU IceCat) khi đang tự điền địa chỉ không còn ra chữ thừa (như `moờ` thay vì `mờ`) (#164).
- Nhật ký gõ ghi đúng app đang gõ khi chuyển qua lại giữa các cửa sổ. Trước đây quay về một ô đã gõ trước đó
  thì phím gõ ở đó bị ghi dưới tên app vừa rời (#143).
- Nút "Mặc định" trong cửa sổ cài đặt sáng ngay khi đã có gõ tắt, keymap riêng hay từ thêm vào từ điển, không
  cần mở trang đó trước (#132).
- Gõ Sen: xoá lùi từ sau dấu cách vào lại từ vừa gõ rồi gõ tiếp thì Ngó Sen sửa tiếp chính từ đó. Trước đây
  gõ `duyeet`, dấu cách, xoá còn `du` rồi gõ `yeejt` ra `duyeejt` thay vì `duyệt`, ở mọi app kể cả kitty (#142).
- Gõ Sen trong gnome-text-editor: xoá lùi giữa từ rồi gõ tiếp không còn mất chữ. Trước đây gõ `toan`, xoá một
  chữ rồi gõ `nf` ra `toòn` thay vì `toàn` (#149).

### Tài liệu

- README nói rõ cách ghi nguồn khi lấy mã hay ý tưởng của Ngó Sen, kể cả khi nhờ AI viết lại (#167).
- README viết lại cho gọn: chọn chế độ trước, rồi cài, lỗi thường gặp, gỡ; giữ nguyên mọi lệnh và link (#167).

## [1.5.2-1] — 18/10/2026

Sửa lỗi cửa sổ cài đặt: nút phím ở trang Phím › Phím tắt bị cắt mép hoặc mất khi phóng to cửa sổ.
Tải ở [ngosen-1.5.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.2-1).

### Sửa

- Ở trang Phím › Phím tắt, nút phím ở cuối mỗi hàng chế độ không còn bị cắt mép, và không biến mất khi phóng to
  cửa sổ (#128).

### Tài liệu

- README ghi đúng gói nào dùng lõi Rust (mọi gói trừ Debian 12); lộ trình bỏ mục 1.5.0 vì đã có trong 1.5.1
  (#129).

## [1.5.1-1] — 18/10/2026

Version mới: nút "Kiểm tra máy tôi…" trong cửa sổ cài đặt, và lõi gõ Rust cho cả Debian 13 và Ubuntu 22.04.
1.5.0 không được phát hành; 1.5.1 là 1.5.0 thêm bản sửa #117.
Tải ở [ngosen-1.5.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.5.1-1).

### Thêm

- Nút "Kiểm tra máy tôi…" ở trang Giới thiệu của cửa sổ cài đặt: xem fcitx5 có chạy không, Ngó Sen có trong
  danh sách bộ gõ không, các biến `GTK_IM_MODULE`, `QT_IM_MODULE`, `XMODIFIERS`, IBus có chạy song song không, và
  trên KDE Wayland thì fcitx5 có được chọn làm bàn phím ảo không. Mỗi lỗi kèm cách sửa; nút "Báo cáo lỗi…" mở
  trang báo lỗi trên GitHub đã điền sẵn kết quả, không tự gửi gì (#88).
- "Kiểm tra máy tôi" thêm mục test một app: gõ `Tieengs Vieetj cos daaus` trong app, chọn "Lưu nhật ký gõ" ở
  menu Ngó Sen, rồi bấm "Đọc nhật ký gõ". Nếu app có báo chữ cho bộ gõ, "Kiểm tra máy tôi" tự biết gõ đúng hay sai;
  app không báo thì bạn tự chọn. Kết quả, cùng cách app nhận chữ và cách bộ gõ xoá chữ, được đưa vào báo lỗi (#90).

### Thay đổi

- Gói cho Debian 13 và Ubuntu 22.04 chuyển sang lõi gõ Rust như các gói khác; chỉ gói Debian 12 còn dùng lõi Go (#91).
- README ghi công tác giả hai lõi gõ: @nguyen10t2 (lõi Rust) và @t1ld3x (lõi Go) (#89).
- Dữ liệu test của cửa sổ cài đặt dùng đường dẫn addon `ngosen` thay cho tên cũ `lotus`; người dùng không
  thấy khác gì (#79).
- Test tự động của lệnh cài chạy thêm trên Fedora 44 với KDE; người dùng không thấy khác gì (#70).
- Sửa một test của lõi gõ thỉnh thoảng báo sai khi máy bận; người dùng không thấy khác gì (#116).
- Đổi tên vài hàm và test còn mang tên chế độ cũ (Uinput, Super Smooth) theo tên Gõ Sen; người dùng không
  thấy khác gì (#69).

### Sửa

- Chọn kiểu gõ Custom khi chưa bật "Keymap tuỳ chỉnh" hay chưa có phím nào thì gõ không ra dấu mà cửa sổ cài đặt
  không nói gì. Giờ dưới hàng Kiểu gõ có dòng nhắc bật Keymap tuỳ chỉnh và thêm phím ở Phím › Keymap (#123).
- Ở trang Phím › Phím tắt, khi hai chế độ trùng phím, dòng cảnh báo không còn đè lên tên chế độ và nút phím không
  còn bị co lại; hàng giãn ra cho đủ chỗ (#124).
- "Tự viết hoa đầu câu" viết hoa cả chữ đầu dòng sau Enter trong app GTK như xed, đúng như tên tiếng Anh của mục
  ghi; trước đây app báo reset lúc xuống dòng làm bộ gõ quên mất (#117).

### Tài liệu

- Trang của version thử không còn ngắt dòng giữa câu trên điện thoại (#109).
- README nói rõ vì sao Ngó Sen chỉ làm cho fcitx5, và gọi thống nhất file, repo, build, release (#73).
- CHANGELOG và README viết "version 1.2" thay cho "bản 1.2"; CHANGELOG dùng file, repo, build, uinput server, forward key như README (#103).
- Hướng dẫn đóng góp có thêm nhánh `patch`: PR sửa lỗi của version đang phát hành gửi vào đó, tính năng vẫn gửi
  vào `next` (#101).
- Trang [lộ trình](https://github.com/ngosen/ngosen/blob/ngosen-1.5.1-1/ROADMAP.md): những gì Ngó Sen định làm ở các version tới (#120, #121).

## [1.4.3-1] — 17/10/2026

Version sửa lỗi: bỏ chọn "Từ điển tuỳ chỉnh" thì quay về từ điển gốc trên Ubuntu 22.04, 24.04 và Debian 12, 13.
Tải ở [ngosen-1.4.3-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.4.3-1).

### Sửa

- Bỏ chọn "Từ điển tuỳ chỉnh" thì Ngó Sen quay về từ điển gốc trên distro có fcitx5 cũ hơn 5.1.13: Ubuntu 22.04, 24.04 (cả Mint 22), Debian 12, 13 (cả MX 25). Trước đây từ thêm vào từ điển tuỳ chỉnh vẫn được giữ dấu sau khi bỏ chọn (#111).

### Tài liệu

- Trang release viết lại cho dễ đọc trên điện thoại: version này sửa gì, lệnh cài, chọn file theo distro, và
  chỉ ghi những gì đã test trên version này (#108).
- README trên trang chính khớp version 1.4.2: nói rõ vì sao Ngó Sen chỉ làm cho fcitx5, ghi công tác giả hai lõi gõ,
  và dùng version, file, repo, build, release như CHANGELOG (#104).
- Trang tải mỗi version không còn đoạn giải thích cách đánh số từ `0.5.0` (vẫn có ở đầu nhật ký thay đổi), và viết "version", file, distro, build như README (#102).

## [1.4.2-1] — 16/10/2026

Version sửa lỗi: Gõ Sen hết mất chữ trên Sway và ở ô trống trên Wayland, hết chữ lặp trong Ptyxis và GNOME Console;
thêm gói cho máy ARM và lệnh cài cho Kali.
Tải ở [ngosen-1.4.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.4.2-1).

### Thêm

- Gói cài cho máy ARM 64-bit (aarch64): Debian, Ubuntu, Kali và Fedora 43/44; lệnh cài nhanh tự chọn gói theo máy (#86).
- Lệnh cài nhanh chạy được trên Kali Linux: nó lấy gói build cho Debian testing, distro mà Kali dựa trên (#85).

### Thay đổi

- Lệnh cài không đổi phím bật/tắt tiếng Việt nữa: dùng phím mặc định của fcitx5 là Ctrl+Space, muốn
  đổi thì vào cài đặt của fcitx5. Máy đã được đặt Ctrl+Shift vẫn giữ nguyên (#76).

### Sửa

- Gõ Sen làm mất chữ khi gõ `dd`, `ow`… làm chữ đầu tiên trong ô trống trên Wayland, như ô hỏi của Gemini
  trên Chromium hay Zed: ô bị xoá trống thì mất focus một lúc, chữ gửi lúc đó bị bỏ. Giờ Ngó Sen chờ ô có focus lại rồi mới gửi (#94).
- Bật kiểm chính tả bằng từ điển thì vài chữ đúng bị trả về phím đã gõ khi kiểu đặt dấu khác cách từ điển ghi:
  `chói loas` thay cho `chói lóa` (kiểu cũ), `nhoes` thay cho `nhoé` (kiểu mới). Từ điển giờ khớp cả hai kiểu.
  Sửa ở lõi Rust; gói Debian 12, Debian 13 và Ubuntu 22.04 còn dùng lõi Go nên chưa có (#92).
- Trên Sway, chữ có dấu trong app GTK và Firefox bị mất khi gõ Gõ Sen (gõ `đường` ra `ường`) (#87).
- Lệnh cài nhanh dừng với "im-config không đặt được fcitx5" trên máy X11 dùng im-config 1.1 (Debian testing, Kali),
  và lệnh gỡ không trả lại bộ gõ cũ ở đó (#85).
- Lệnh cài nhanh báo không tìm thấy fcitx5 trên máy chưa từng chạy `apt update`, như máy ảo Kali build sẵn (#85).
- Gõ Sen trong GNOME Console trên GNOME ra chữ lặp (`ddwowngf` thành `ddduuwwoowwnnggff`) rồi đứng, giống
  lỗi Ptyxis ở #74. Ptyxis trên phiên X11 (như KDE Plasma X11) khi máy có cài IBus cũng sai dấu như vậy. Giờ
  cả hai gõ đúng dấu (#81).
- Lõi gõ Rust lên bamboo-core 0.4.1: gõ từ dài hơn 16 phím khi đang bật tiếng Việt (như tên biến
  `getUserNameByIdentifier`) không còn bị cắt hay mất phím; `tuowf` ra `tườ` thay vì `từơ`. Gói dùng lõi Go
  không đổi (#78).
- Trên COSMIC, biểu tượng Ngó Sen ở khay hiện đúng chữ V có màu thay vì một ô vuông trắng (#75).
- Gõ Sen trong Ptyxis (terminal mặc định của Ubuntu 26.04 và Fedora) ra chữ lặp (`tieengs` thành
  `tieeenngss`) rồi đứng. Giờ gõ đúng dấu như ở app khác (#74).
- Lời nhắc sau khi cài hoặc cập nhật gói chỉ nói tới KDE Wayland khi máy đang chạy KDE Wayland. Trên KDE
  Wayland, lời nhắc cập nhật bảo đăng xuất rồi đăng nhập lại thay vì chạy `fcitx5 -rd`, vì fcitx5 bật
  bằng lệnh đó không gõ được trong app Qt như Kate, Dolphin (#68).

## [1.4.1-1] — 14/10/2026

Trên KDE Plasma (Wayland), lệnh cài tự chọn fcitx5 làm bàn phím ảo để app Qt như Kate, Dolphin gõ được tiếng
Việt; lệnh cài có test tự động. Bộ gõ không đổi so với 1.4.0.
Tải ở [ngosen-1.4.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.4.1-1).

### Thay đổi

- Thêm test tự động cho lệnh cài trên Debian, Ubuntu, Fedora; người dùng không thấy khác gì (#65).
- Trên KDE Plasma (Wayland), lệnh cài chọn fcitx5 làm bàn phím ảo của KDE (System Settings → Virtual
  Keyboard), thêm Ngó Sen và đặt phím Ctrl+Shift như trên GNOME. Trước đây fcitx5 vẫn tự chạy nhưng app Qt
  như Kate, Dolphin không gõ được tiếng Việt cho tới khi tự chọn mục đó. Lệnh gỡ để nguyên lựa chọn này,
  vì fcitx5 có thể đang dùng cho bộ gõ khác (#64).

## [1.4.0-1] — 14/10/2026

Lệnh cài một dòng tự đặt fcitx5 làm bộ gõ trên GNOME và các desktop X11 như Xfce, Cinnamon, có thêm lệnh gỡ;
ẩn các tuỳ chọn thử nghiệm và bỏ code không dùng.
Tải ở [ngosen-1.4.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.4.0-1).

### Thay đổi

- Trên desktop X11 dùng im-config như Xfce, Cinnamon, MATE (MX Linux, Linux Mint), lệnh cài đặt fcitx5
  làm bộ gõ cho tài khoản (app dùng fcitx5, fcitx5 tự chạy khi đăng nhập), thêm Ngó Sen và đặt phím
  Ctrl+Shift như trên GNOME. Trên Debian/Ubuntu, lệnh cài luôn kéo theo `im-config` và các gói giúp app
  GTK, Qt gõ được qua fcitx5, kể cả trên máy tắt cài gói đi kèm như MX. `--uninstall` trả bộ gõ về
  mặc định của máy; fcitx5 vẫn còn cài nên có thể vẫn tự chạy, gỡ hẳn bằng `sudo apt remove fcitx5` (#61).
- Bỏ mục "Đọc chữ quanh con trỏ" (`useSurroundingTextIfPossible`) ở trang Gõ chữ. Mục này mặc định tắt,
  là cách chữa tạm lỗi gõ trên Messenger từ trước khi Ngó Sen có cách sửa riêng. Ai từng bật nó thì giờ
  gõ như mọi người khác; LibreOffice vẫn xoá chữ theo cách riêng của nó như trước (#59).
- Gom các hàm xử lý đường dẫn và chuỗi bị chép ba nơi (đọc giao diện GNOME, KDE và tìm biểu tượng) về
  một chỗ; cửa sổ cài đặt thôi tự đổi tên chế độ cũ vì bộ gõ đã làm việc đó. Người dùng không thấy khác
  gì (#58).
- Bỏ code không còn dùng, người dùng không thấy khác gì: đường "Shift+Space trả lại phím gõ" trong
  hai lõi (không chỗ nào bật), công cụ so lõi `misc/core-compare`, script `translate.sh` (chạy nhầm sẽ
  ghi đè bản dịch), vài hàm và nhánh không ai gọi trong bộ gõ và cửa sổ cài đặt (#57).
- Cửa sổ cấu hình chung của fcitx5 không còn hiện 10 mục "Experiment" (thời gian chờ khi xoá chữ, gõ
  đè trong ô chat Messenger). Giá trị vẫn giữ nguyên và vẫn chỉnh được trong `ngosen.conf` khi cần dò
  lỗi (#56).
- Lệnh cài có thêm `--uninstall`: gỡ gói Ngó Sen và trả lại những gì lệnh cài đã đổi trên GNOME, để
  lần đăng nhập sau GNOME dùng lại IBus. Trên GNOME, lệnh cài đặt phím bật/tắt tiếng Việt là Ctrl+Shift
  thay cho Ctrl+Space, vì Ctrl+Space là phím gợi ý code của VS Code; ai đã tự chọn phím thì giữ nguyên.
  Cài xong, lệnh nhắc tài khoản khác trên máy phải tự chạy lại lệnh cài (#55).
- Trên GNOME không có khay hệ thống (như Fedora), lệnh cài thêm extension Input Method Panel từ
  extensions.gnome.org, để biểu tượng và menu của bộ gõ hiện trên thanh trên cùng. Ubuntu đã có khay nên
  không cài thêm (#54).
- Trên GNOME, lệnh cài một dòng tự đặt fcitx5 làm bộ gõ thay IBus (tự chạy khi đăng nhập, đặt biến
  môi trường cho app), thêm Ngó Sen vào danh sách bộ gõ, ẩn các biểu tượng fcitx5 thừa trong danh sách
  app và bật extension sửa lỗi gõ trên GNOME 50.0 đến 50.3. Cài xong chỉ cần đăng xuất rồi đăng nhập lại.
  Thêm `--no-setup` để chỉ cài gói như trước (#52).

### Sửa

- Gỡ rồi cài lại trên GNOME không còn làm mất Ngó Sen khỏi danh sách bộ gõ. Nếu fcitx5 đang chạy mà
  không có Ngó Sen, nó ghi đè danh sách khi tắt; lệnh cài giờ tắt fcitx5 trước khi đọc danh sách (#60).
- Build gói lại được: repo `LotusInputMethod/bamboo-core` (lõi Go) đã bị xoá nên mọi lần build đều lỗi
  ngay bước tải code. Lõi Go giờ lấy từ bản sao
  [ngosen/bamboo-go-core](https://github.com/ngosen/bamboo-go-core), đúng code như trước. Lõi Rust vẫn
  lấy từ `nguyen10t2/bamboo_core` (#53).

## [1.3.0-1] — 13/10/2026

Thêm tuỳ chọn Backspace chỉ xoá dấu thanh, icon mới hai cọng ngó sen và sửa icon khay trên panel tối.
Tải ở [ngosen-1.3.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.3.0-1).

### Thêm

- Tuỳ chọn "Backspace xóa dấu thanh" (trang Gõ chữ, nhóm Cách bỏ dấu, mặc định tắt): bấm Backspace lúc đang
  gõ chữ `tiếng` thì ra `tiêng`; chữ không có dấu thanh thì Backspace xoá như thường. Khi tắt, phím `z`
  (Telex) hay `0` (VNI) vẫn xoá dấu thanh như trước. Đề xuất ở #34 (#37).
- [Version thử](https://github.com/ngosen/ngosen/releases/tag/next-build) build tự động mỗi khi nhánh `next` thay
  đổi, cài bằng một lệnh trong README. Số version có thêm ngày giờ và mã commit, nên cài đè lên version chính
  thức được, và version chính thức sau đó vẫn tự nâng lên (#38, #41, #49).

### Thay đổi

- Icon mới: hai cọng ngó sen chụm thành chữ V, thay cho lát củ sen 7 lỗ. Cửa sổ cài đặt dùng bản đầy
  đủ có đổ bóng; icon trên khay (khi bật "Sử dụng biểu tượng trạng thái Ngó Sen") dùng bản giản lược,
  màu xám khi tắt tiếng Việt (#43).
- Khay mặc định hiện icon Ngó Sen có nền màu, rõ trên panel sáng lẫn tối. Máy đã lưu cài đặt Ngó Sen
  thì giữ lựa chọn cũ; muốn đổi thì bật "Sử dụng biểu tượng trạng thái Ngó Sen" trong cài đặt (#45).

### Sửa

- Dòng gợi ý dưới tuỳ chọn trong cửa sổ cài đặt tự xuống dòng khi không đủ chỗ, thay vì bị cắt và bắt cuộn
  ngang (#39).
- Lời nhắc sau khi cài hoặc cập nhật nói thêm: trên KDE Wayland phải đăng xuất rồi đăng nhập lại, vì
  `fcitx5 -rd` không thay được fcitx5 do KDE mở, nên cửa sổ cài đặt chưa hiện tuỳ chọn mới (#42).
- Chữ V trên khay không còn màu đen chìm trên panel tối của Linux Mint, MX Linux và các desktop khác
  có panel tối. Ngó Sen đọc màu panel của Cinnamon như đã làm với KDE và GNOME; ở desktop khác, icon
  mặc định màu trắng. Panel sáng thì chọn "Màu biểu tượng: Sáng" trong cài đặt (#44).
- Icon trên khay nhỏ lại cho cân với các icon bên cạnh, và hết mờ trên panel Xfce. Chữ V trắng (khi tắt
  "Sử dụng biểu tượng trạng thái Ngó Sen") giờ cũng là hai cọng ngó như logo (#46).
- Cập nhật từ version trước 1.1.0 rồi chạy `fcitx5 -rd` như lời nhắc sau khi cài không còn làm mất Ngó Sen
  khỏi danh sách bộ gõ (#47).

## [1.2.2-1] — 11/10/2026

Version vá nhỏ: chữ `vi` thay hình bông sen cạnh con trỏ, và hết lỗi mất dấu khi gõ trên thanh địa chỉ Edge.
Tải ở [ngosen-1.2.2-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.2.2-1).

### Thay đổi

- Khi bật Ngó Sen, ô nhỏ cạnh con trỏ hiện `vi` thay cho hình bông sen 🪷, giống bàn phím tiếng Anh hiện
  `us` (#28).
- Gõ trên thanh địa chỉ Edge khi đang có gợi ý tự điền không còn mất dấu: trước đây gõ `ngos` có lúc ra
  `ngos` thay vì `ngó`, vì Ngó Sen tưởng con trỏ nhích theo gợi ý là một cú bấm chuột (#29).

## [1.2.1-1] — 11/10/2026

Version vá nhỏ: cửa sổ cài đặt bỏ trang Ứng dụng, còn 4 trang. Bộ gõ không đổi. Tải ở
[ngosen-1.2.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.2.1-1).

### Thay đổi

- Cửa sổ cài đặt bỏ trang Ứng dụng, còn 4 trang. Chọn chế độ trong menu chế độ khi đang ở một app thì Ngó
  Sen vẫn nhớ cho app đó; chọn "Chế độ gõ mặc định" trong menu đó để app quay về chế độ chung. Nút Mặc
  định vẫn xoá mọi chế độ đã nhớ (#26).

## [1.2.0-1] — 11/10/2026

Version 1.2: cửa sổ cài đặt mới theo giao diện máy, lưu ngay khi đổi và có Hoàn tác; hết lỗi đảo chữ khi gõ
nhanh trong gnome-terminal. Tải ở [ngosen-1.2.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.2.0-1).

### Thay đổi

- README và mô tả gói bỏ các câu kể Ngó Sen tách từ đâu; mục Nguồn gốc còn một dòng ghi công. Trang
  Giới thiệu trong phần cài đặt ghi người phát triển, bên dưới là một dòng ghi công thay cho danh sách
  tác giả fcitx5-lotus. Mẫu báo lỗi và hướng dẫn đóng góp trỏ về repo của Ngó Sen (#10).
- Cửa sổ cài đặt nhanh hơn: tìm trong từ điển riêng không còn khựng mỗi phím khi có vài nghìn từ, đổi chế
  độ gõ cho một app không còn đọc lại toàn bộ danh sách app đã cài (#13).
- Cửa sổ cài đặt lưu ngay khi đổi, không còn nút OK, Áp dụng, Huỷ. Mỗi lần lưu hiện dòng "Đã lưu" kèm nút
  Hoàn tác để khôi phục đúng cài đặt trước đó, kể cả luật app, gõ tắt và từ điển riêng. Khi fcitx5 không chạy,
  cửa sổ báo ngay là thay đổi sẽ không được lưu (#14).
- Trang Gõ chữ gộp trang Tổng quan: Chế độ gõ, Kiểu gõ, Bảng mã nằm trên cùng, các tuỳ chọn chia nhóm Cách
  bỏ dấu và Gõ nhanh, tên ngắn hơn, có dòng gợi ý ngay dưới tuỳ chọn thay cho dấu hỏi, và ô Gõ thử ở cuối.
  Cửa sổ hẹp thì tên tuỳ chọn nằm trên ô chỉnh (#15).
- Cửa sổ cài đặt còn 5 trang: Gõ chữ, Ứng dụng, Gõ tắt & Từ điển, Phím, Khác. Sao lưu và Khôi phục thành
  hai nút ở thanh dưới; khôi phục áp dụng ngay và có Hoàn tác (#16).
- Ô tìm cài đặt ở đầu thanh bên: gõ không dấu cũng tìm được ("chinh ta" ra "Kiểm tra chính tả"), chọn kết
  quả thì mở đúng trang, đúng tab và đưa con trỏ tới tuỳ chọn đó (#17).
- Cửa sổ cài đặt mang dấu hiệu Ngó Sen: biểu tượng và chữ "Ngó Sen" đầu thanh bên, chế độ gõ là một hàng
  nút với nút đang chọn màu xanh men, chữ ví dụ (`vieetj → việt`) và ô Gõ thử dùng phông Xanh Mono đi kèm
  gói (giấy phép OFL) (#18).
- Cửa sổ cài đặt dùng giao diện của hệ thống (KDE, GNOME, sáng hay tối) thay cho màu và viền tự vẽ: danh
  sách, bảng, thẻ chế độ của app và trang Giới thiệu theo theme đang dùng. Trang nằm trong tab không còn
  lặp lại tên tab làm tiêu đề (#19).
- Cửa sổ cài đặt dùng bàn phím dễ hơn: Ctrl+F đưa con trỏ vào ô tìm, phím Tab đi qua nội dung trang trước
  rồi mới tới các nút dưới cùng. Trên GNOME, mục Khác ở thanh bên có biểu tượng.
  Dòng gợi ý dưới tuỳ chọn không còn khoảng trống thừa phía trên. Với theme biểu tượng có sẵn biểu tượng
  fcitx (Papirus, Colloid), cửa sổ hiện đúng logo Ngó Sen thay vì logo fcitx (#20).
- README chỉ đúng chỗ chọn chế độ Gõ Sen trong cửa sổ cài đặt mới (#21).

### Sửa

- Gõ nhanh trong gnome-terminal và các app GTK3 khác, bấm chồng hai phím có lúc làm đảo chữ: "rồi" ra
  "riồ", "ngày" ra "ngyà". Phím bấm trong lúc Ngó Sen đang thay chữ giờ được gửi chung với chữ đó (#11).
- Cửa sổ cài đặt: nút Reset đưa mọi trang về mặc định, kể cả trang chưa mở, luật cho từng app và từ điển
  riêng; trước đây nó gần như không đổi gì. Sửa từ điển riêng có tác dụng ngay, không phải khởi động lại
  fcitx5. Đặt phím mở menu chế độ không còn xoá các phím khác đã đặt. Chế độ gõ mặc định chỉ còn chỉnh ở
  trang Chung, không còn hai chỗ ghi đè nhau (#12).
- Cửa sổ cài đặt: mở trang Gõ tắt & Từ điển rồi đổi một cài đặt khác không còn tắt từ điển riêng và ghi lại
  danh sách từ. Đổi sáng/tối khi cửa sổ đang mở thì dòng gợi ý và hàng nút chế độ đổi màu theo, không còn
  chữ tối trên nền tối (#22).
- Cửa sổ cài đặt: chế độ đang chọn cho một app có màu xanh men giống trang Gõ chữ. Khi fcitx5 không nhận
  thay đổi, cửa sổ hiện lại cài đặt fcitx5 đang giữ thay vì giá trị chưa lưu. Khi fcitx5 không chạy chỉ
  còn một dòng báo. Dòng mô tả ở trang Giới thiệu nằm trên một hàng (#23).

## [1.1.0-1] — 10/10/2026

Version 1.1: file cài vào máy mang tên `ngosen`, cấu hình cũ tự chuyển sang; icon khay mới; thêm nhật ký gõ
để gửi kèm khi báo lỗi. Tải ở [ngosen-1.1.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.1.0-1).

### Thêm

- Nhật ký gõ: vừa gõ ra chữ sai thì chọn "Lưu nhật ký gõ" trong menu fcitx5 ở khay hệ thống. Ngó Sen lưu
  vài trăm phím gần nhất, những gì bộ gõ gửi cho app và những gì app báo lại vào một file trong
  `~/.local/state/ngosen/`, để gửi kèm khi báo lỗi. Nhật ký chỉ nằm trong bộ nhớ cho tới lúc lưu, và
  không ghi gì gõ trong ô mật khẩu ([#93](https://github.com/ngosen/ngosen-fork-archive/pull/93)). Gõ
  lâu trong một app thì file vẫn ghi app đó và cách nó nối với bộ gõ, để chạy lại được các phím (#4).

### Thay đổi

- Mọi file Ngó Sen cài vào máy đều mang tên riêng (`ngosen` thay cho `lotus`), nên gói cài chung được với
  `fcitx5-lotus`. Lần đầu fcitx5 chạy sau khi cập nhật, Ngó Sen tự chép cấu hình `lotus*.conf` sang
  `ngosen*.conf` và đổi tên trong danh sách bộ gõ, nên không phải thêm lại bộ gõ. Log bật bằng
  `fcitx5 --verbose ngosen=4` (#7).
- Icon trên khay hệ thống được vẽ mới: lát cắt ngó sen trên nền xanh, xám đi khi tắt gõ tiếng Việt, mặt cười
  ở chế độ emoji. Kiểu icon chữ (V, E) giữ nguyên (#8).
- Lõi gõ Rust, lõi mà mọi gói cài đặt đang dùng, lấy bamboo_core 0.3.26 thẳng từ tác giả gốc: version đã gộp
  mọi bản sửa của Ngó Sen và nhanh hơn ở Backspace cùng vài chữ có dấu. Chữ gõ ra giống hệt version trước ([#97](https://github.com/ngosen/ngosen-fork-archive/pull/97)).

### Test

- Test gõ ngẫu nhiên kiểu Gõ Sen vào các app giả có tật như app thật: báo chữ chậm, báo chữ cũ, không báo,
  nhận phím chậm. Chữ cuối cùng trong app phải giống hệt chữ Telex của các phím đã gõ. `core_replay` chạy
  lại một file nhật ký gõ trên app giả để tìm lỗi người dùng gửi về ([#94](https://github.com/ngosen/ngosen-fork-archive/pull/94)).
- Test gõ ngẫu nhiên kiểu Gõ Sen xen lẫn click chuột vào giữa chữ cũ, Alt+Tab và click sang app khác, trên
  app X11, Wayland và XIM. Chữ gõ sau mỗi cú click phải giống như gõ thong thả tại đúng chỗ đó ([#95](https://github.com/ngosen/ngosen-fork-archive/pull/95)).
- Phần quyết định giữ hay bỏ chữ đang gõ khi rời ô gõ rồi quay lại được chuyển vào lõi bộ gõ, để test trên
  app giả chạy đúng đoạn code fcitx5 chạy. Gõ không thay đổi gì ([#96](https://github.com/ngosen/ngosen-fork-archive/pull/96)).

### Tài liệu

- Repo được tạo lại ngoài mạng fork của fcitx5-lotus, giữ nguyên lịch sử commit và các release.
  Pull request và issue đến số 98 nằm ở repo lưu trữ
  [ngosen/ngosen-fork-archive](https://github.com/ngosen/ngosen-fork-archive); các link PR cũ trong file
  này trỏ về đó (#1).
- Câu giới thiệu trong README nay là "Bộ gõ tiếng Việt cho fcitx5 trên Linux." thay cho "tối ưu cho
  Linux", và điểm đầu tiên nay là "Không cần quyền đặc biệt" (#3).
- README sửa chữ ở đầu trang: Gõ Sen dùng được cho "hầu hết app" thay cho "mọi app", ghi rõ Sway và
  Hyprland vẫn gõ được qua fcitx5, và dùng "test", "so hash" như trang web (#6).

## [1.0.0-1] — 09/10/2026

Version 1.0: Ngó Sen chỉ làm cho fcitx5. Click sang ô khác rồi gõ giờ đã ra đúng chữ trong LibreOffice Calc, WPS Office
và Google Sheets. Tải ở [ngosen-1.0.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-1.0.0-1).

### Thêm

- Gói Nix cho NixOS, build từ code của Ngó Sen (gói Nix cũ tải mã bản gốc nên đã gỡ ở [#21](https://github.com/ngosen/ngosen-fork-archive/pull/21)). Cách cài nằm
  trong README. CI build gói, chạy test và nạp nó vào fcitx5 trên màn hình X ảo ([#82](https://github.com/ngosen/ngosen-fork-archive/pull/82)).
- Hướng dẫn tự build trên NixOS trong `TU-DUNG.md`, và `nix develop` mở shell có đủ công cụ build ([#83](https://github.com/ngosen/ngosen-fork-archive/pull/83)).

### Sửa

- Google Sheets trên Wayland: click chuột sang ô khác rồi gõ, sau vài ô thì chữ ra lẫn chữ của ô trước và
  không thành tiếng Việt (vd. `afoc`, `ieengs`). Nay mỗi ô mới bắt đầu một chữ mới ([#86](https://github.com/ngosen/ngosen-fork-archive/pull/86)).
- LibreOffice Calc trên Wayland: click chuột sang ô khác rồi gõ, sau chữ có dấu thì bộ gõ xoá nhầm và mở
  hộp thoại "Delete Contents", từ đó không gõ được tiếng Việt nữa. Nay phím đầu ở ô mới bắt đầu một chữ
  mới ([#87](https://github.com/ngosen/ngosen-fork-archive/pull/87)).
- LibreOffice Calc mở thẳng trên Wayland (không qua module Qt của fcitx): click sang ô khác rồi gõ thì chữ
  ra lẫn chữ của ô trước hoặc hộp thoại "Delete Contents" mở ra. Nay bộ gõ hỏi Calc đang ở ô nào trước khi
  sửa chữ, nên mỗi ô mới bắt đầu một chữ mới ([#90](https://github.com/ngosen/ngosen-fork-archive/pull/90)).
- WPS Office: gõ hai phím giống nhau liền nhau (`dd`, `ee`, `oo`, `aa`, `ww`) thì phím thứ hai bị mất, nên
  `dd` không ra `đ` và `oo` không ra `ô`. Nay chỉ app gõ qua XIM mới bị coi là "gửi trả phím" ([#90](https://github.com/ngosen/ngosen-fork-archive/pull/90)).
- App X11 chạy trên phiên Wayland (WPS Office qua Xwayland): click chuột sang ô khác rồi gõ thì chữ ra lẫn
  chữ của ô trước. Nay bộ gõ nghe cú click trên cửa sổ Xwayland như trên phiên X11 ([#90](https://github.com/ngosen/ngosen-fork-archive/pull/90)).

### Thay đổi

- Phần xử lý gõ được tách khỏi fcitx5 và sắp xếp lại. Người dùng không thấy gì khác; phần này giờ có test
  riêng, chạy được trên máy không cài fcitx5 ([#77](https://github.com/ngosen/ngosen-fork-archive/pull/77), [#78](https://github.com/ngosen/ngosen-fork-archive/pull/78), [#79](https://github.com/ngosen/ngosen-fork-archive/pull/79)).

### Tài liệu

- Thêm `RELEASING.md`: những chỗ cần cập nhật sau mỗi PR và mỗi lần ra version mới; mẫu PR nay đúng với
  fork (nhánh `main`, `ctest`, dòng CHANGELOG) ([#80](https://github.com/ngosen/ngosen-fork-archive/pull/80)).
- README không còn gọi Hyprland là compositor wlroots: Hyprland đã bỏ wlroots từ version 0.42, nhưng vẫn
  có giao thức input-method-v2 mà Ngó Sen cần ([#81](https://github.com/ngosen/ngosen-fork-archive/pull/81)).
- README bỏ câu "không chạy ngầm với quyền root": uinput server của version cũ chạy bằng tài khoản
  `uinput_proxy`, không phải root. Điểm đầu tiên nay chỉ ghi "Bỏ hẳn uinput server" ([#85](https://github.com/ngosen/ngosen-fork-archive/pull/85)).
- README bỏ điểm "Chuyển từ fcitx5-lotus không mất gì" khỏi danh sách đầu trang; mục Cài vẫn ghi gói tự
  thay version cũ và giữ cấu hình ([#88](https://github.com/ngosen/ngosen-fork-archive/pull/88)).
- README bỏ roadmap bản IBus và bản chạy thẳng trên Sway, Hyprland: Ngó Sen chỉ làm cho fcitx5. Nhánh
  `feat/ibus-engine` giữ lại, không cập nhật nữa ([#89](https://github.com/ngosen/ngosen-fork-archive/pull/89)).

## [0.5.1-1] — 09/10/2026

Sửa lỗi Gõ Sen trên Sway và Hyprland, và cài mới thì dùng Gõ Sen luôn. Tải ở
[ngosen-0.5.1-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-0.5.1-1).

### Thay đổi

- Cài mới thì chế độ mặc định là Gõ Sen thay cho Preedit, khớp với cửa sổ cài đặt. Ai đã chọn chế độ thì
  giữ nguyên ([#74](https://github.com/ngosen/ngosen-fork-archive/pull/74)).

### Sửa

- Chế độ Gõ Sen gõ được trên Sway, Hyprland và các compositor dùng input-method-v2. Trước đây chữ đầu tiên cần
  thêm dấu làm bộ gõ kẹt, mọi phím sau đó không ra chữ ([#73](https://github.com/ngosen/ngosen-fork-archive/pull/73)).

### Tài liệu

- README mở đầu bằng những điểm chính của Ngó Sen và roadmap tới bản IBus và bản cho wlroots không cần
  fcitx5 ([#75](https://github.com/ngosen/ngosen-fork-archive/pull/75)). README gọi server cũ là uinput server, như trên website ([#76](https://github.com/ngosen/ngosen-fork-archive/pull/76)).

## [0.5.0-1] — 08/10/2026

Version đầu tiên đánh số riêng; số `0.5` ứng với khoảng nửa chặng đường tới version 1.0 có bản IBus cho GNOME. Tải ở
[ngosen-0.5.0-1](https://github.com/ngosen/ngosen/releases/tag/ngosen-0.5.0-1).

### Thêm

- README có mục cho VS Code trên Ubuntu: nên cài bằng gói `.deb` hoặc Flatpak; bản snap cần sửa lối tắt
  để gõ được tiếng Việt qua XIM ([#56](https://github.com/ngosen/ngosen-fork-archive/pull/56), [#62](https://github.com/ngosen/ngosen-fork-archive/pull/62)).
- README có mục "Gỡ": tắt uinput server trước, lệnh gỡ gói cho từng distro, lệnh gỡ khi tự build,
  và hai thứ còn lại trên máy sau khi gỡ là file cấu hình và tài khoản `uinput_proxy` ([#27](https://github.com/ngosen/ngosen-fork-archive/pull/27)).
- Trang Giới thiệu trong cửa sổ cài đặt có lại hai nút "Báo cáo lỗi" và "Đề xuất tính năng"; chúng mở
  mẫu tương ứng ở mục Issues của repo `ngosen/ngosen` ([#31](https://github.com/ngosen/ngosen-fork-archive/pull/31)).
- Công cụ `misc/core-compare` gõ cùng một bộ phím vào lõi ghép dấu hiện tại (Go) và bản Rust
  `bamboo-core`, rồi chỉ ra chỗ hai bên ra chữ khác nhau. Chỉ dùng khi phát triển, không đi kèm bộ gõ
  ([#68](https://github.com/ngosen/ngosen-fork-archive/pull/68)).

### Thay đổi

- Phần mã gửi chữ, phím và lệnh xoá ra app đi qua một lớp trung gian riêng, bước đầu để sau này chạy
  được trên IBus. Người dùng không thấy gì khác ([#47](https://github.com/ngosen/ngosen-fork-archive/pull/47)).
- Phần mã đọc chữ quanh con trỏ, loại ô nhập và tên app cũng đi qua lớp trung gian đó; các chỗ nhận
  diện app riêng (LibreOffice, Firefox, Chromium, SDL, GTK4) gom về một file. Người dùng không thấy gì
  khác ([#48](https://github.com/ngosen/ngosen-fork-archive/pull/48)).
- Chữ tạm (chế độ Preedit và Emoji) và việc làm mới bảng gợi ý cũng đi qua lớp trung gian. Người dùng
  không thấy gì khác ([#49](https://github.com/ngosen/ngosen-fork-archive/pull/49)).
- Bảng chọn emoji cũng đi qua lớp trung gian, kèm test cho các phím của bảng chọn (số, Space, Tab,
  mũi tên, lật trang, Enter, Esc). Người dùng không thấy gì khác ([#50](https://github.com/ngosen/ngosen-fork-archive/pull/50)).
- Phần gõ đọc cài đặt từ một bản sao riêng, cập nhật mỗi khi đổi cài đặt (cửa sổ cài đặt, nút bật/tắt
  trên menu, menu bảng mã). Người dùng không thấy gì khác ([#51](https://github.com/ngosen/ngosen-fork-archive/pull/51)).
- Hẹn giờ và việc nghe app báo chữ quanh con trỏ cũng đi qua lớp trung gian. Người dùng không thấy gì
  khác ([#52](https://github.com/ngosen/ngosen-fork-archive/pull/52)).
- Phần gõ có hàm riêng để đọc chữ UTF-8, xem giờ và ghi log, không dùng hàm của fcitx5 nữa. Người dùng
  không thấy gì khác, kể cả dòng log ([#53](https://github.com/ngosen/ngosen-fork-archive/pull/53)).
- Phím bấm tới phần gõ qua lớp trung gian, không còn là sự kiện phím của fcitx5; kèm test cho việc
  đọc và đổi phím (phím bổ trợ, Shift, tên phím, tự viết hoa). Người dùng không thấy gì khác ([#54](https://github.com/ngosen/ngosen-fork-archive/pull/54)).
- Phần gõ lấy từ điển, bảng gõ tắt, bảng phím tự đặt và danh sách emoji qua lớp trung gian thay vì đọc
  thẳng từ engine fcitx5; kèm test cho bảng phím tự đặt. Người dùng không thấy gì khác ([#55](https://github.com/ngosen/ngosen-fork-archive/pull/55)).
- Phần gõ dùng tên phím riêng thay cho tên phím của fcitx5; lúc build, máy tự so từng phím với số của
  fcitx5. Người dùng không thấy gì khác ([#63](https://github.com/ngosen/ngosen-fork-archive/pull/63)).
- Phần gõ của mỗi ô nhập không còn là một kiểu dữ liệu của fcitx5; fcitx5 chỉ giữ nó trong một lớp vỏ
  mỏng. Người dùng không thấy gì khác ([#64](https://github.com/ngosen/ngosen-fork-archive/pull/64)).
- Phần gõ nay build được mà không cần file nào của fcitx5: danh sách chế độ gõ, các cờ dùng chung và các
  hàm xử lý chữ đã dời sang file riêng; dòng "Trang 1/2" của bảng emoji nhờ lớp trung gian dịch. Người
  dùng không thấy gì khác ([#65](https://github.com/ngosen/ngosen-fork-archive/pull/65)).
- Phần gõ dời vào thư mục `src/core/` và được build thành thư viện riêng không nối với fcitx5; lỡ dùng
  file của fcitx5 ở đó thì build báo lỗi ngay. Người dùng không thấy gì khác ([#66](https://github.com/ngosen/ngosen-fork-archive/pull/66)).
- File phần gõ (khoảng 1.800 dòng) được chia thành năm file theo việc: nhận phím, emoji, chờ app, sửa
  chữ cũ, gõ tắt. Thân các hàm giữ nguyên. Người dùng không thấy gì khác ([#67](https://github.com/ngosen/ngosen-fork-archive/pull/67)).
- Thêm lõi ghép dấu viết bằng Rust (thư viện `bamboo-core`), chưa bật: build vẫn dùng lõi Go. Muốn
  thử thì build với `-DNGOSEN_RUST_CORE=ON` (cần Rust 1.88+, không cần mạng vì thư viện phụ thuộc nằm sẵn
  trong `bamboo-rs/vendor`). Người dùng không thấy gì khác
  ([#69](https://github.com/ngosen/ngosen-fork-archive/pull/69)).
- Gói cho Arch, Fedora và openSUSE dùng lõi ghép dấu Rust, không cần Go để build nữa. Gói Debian và
  Ubuntu vẫn dùng lõi Go vì Rust có sẵn ở đó còn cũ. Gõ chữ không khác gì ([#70](https://github.com/ngosen/ngosen-fork-archive/pull/70)).
- Gói `.deb` cho Ubuntu 24.04, 25.10, 26.04 và Debian testing/unstable cũng dùng lõi Rust. Debian 12, 13
  và Ubuntu 22.04 vẫn dùng lõi Go ([#71](https://github.com/ngosen/ngosen-fork-archive/pull/71)).
- Chế độ `Uinput` đổi tên thành **Gõ Sen** (`Mode=Sen` trong `lotus.conf`). Cấu hình cũ, thứ tự chế độ,
  phím tắt và tuỳ chọn ẩn/hiện của chế độ cũ tự chuyển sang tên mới ([#43](https://github.com/ngosen/ngosen-fork-archive/pull/43)).
- Nhánh chính đổi tên từ `ban-dung` thành `main`. Đường dẫn cũ trên GitHub tự chuyển sang tên mới. Ai
  đã tải mã về máy thì chạy `git branch -m ban-dung main && git fetch origin && git branch -u origin/main main` ([#36](https://github.com/ngosen/ngosen-fork-archive/pull/36)).
- Mục Issues của repo được bật để nhận báo lỗi. Mẫu báo lỗi hỏi version và cách cài của Ngó Sen thay
  cho các cách cài của bản gốc; README chỉ tới mục Issues ([#30](https://github.com/ngosen/ngosen-fork-archive/pull/30)).
- Trên phiên X11 thật (Xfce, Cinnamon, MATE…), app nối với bộ gõ qua XIM cũng xoá chữ bằng forward key,
  không cần uinput server; trước đây chỉ làm vậy dưới XWayland ([#35](https://github.com/ngosen/ngosen-fork-archive/pull/35)).
- App cài bằng snap (Firefox, Chromium…) nối với bộ gõ qua module fcitx đời cũ có sẵn trong gói snap;
  giờ chúng cũng xoá chữ bằng forward key, không cần uinput server. Game dùng SDL 2.0.12 trở về trước
  nói cùng giao thức đó vẫn đi server ([#35](https://github.com/ngosen/ngosen-fork-archive/pull/35)).

### Bỏ

- Uinput server `fcitx5-lotus-server`. Bộ gõ xoá chữ cũ bằng forward key qua fcitx5, hoặc bấm phím qua
  XTEST trên phiên X11, nên không còn chương trình chạy ngầm, tài khoản `uinput_proxy` hay quyền thiết
  bị. Cập nhật từ version cũ thì gói tự tắt service cũ và xoá tài khoản đó. Game dùng SDL ngoài X11 không
  nhận forward key nên gõ ra chữ không dấu ([#43](https://github.com/ngosen/ngosen-fork-archive/pull/43)).
- Chế độ Surrounding Text, gộp vào Gõ Sen: Gõ Sen đã tự xoá chữ qua surrounding text ở app cần cách
  đó. Cấu hình cũ đặt Surrounding Text (`Mode=Surrounding Text`, số `4` trong luật theo app) tự đọc
  thành Gõ Sen. Còn lại các chế độ Gõ Sen, Preedit, Emoji và OFF ([#43](https://github.com/ngosen/ngosen-fork-archive/pull/43)).
- Chế độ Minecraft. Đặt nhầm chế độ này cho app thường thì app còn sót một chữ cũ. Cấu hình cũ đặt
  Minecraft (`Mode=Minecraft`, số `8` trong luật theo app) tự đọc thành `Uinput`; chế độ này cũng biến
  khỏi bảng chọn chế độ và cửa sổ cài đặt ([#29](https://github.com/ngosen/ngosen-fork-archive/pull/29)).

### Sửa

- VS Code bản Flatpak, và bản `.deb` chạy Wayland, gõ được tiếng Việt: bộ gõ không còn coi việc VS Code
  nhích con trỏ ngay sau mỗi phím là một cú bấm chuột ([#58](https://github.com/ngosen/ngosen-fork-archive/pull/58)).
- VS Code bản snap (gõ qua XIM) ít gõ sai hơn, như "nười", "đôồn": bộ gõ không đếm hai lần một phím mà
  VS Code gửi lại ([#60](https://github.com/ngosen/ngosen-fork-archive/pull/60), [#61](https://github.com/ngosen/ngosen-fork-archive/pull/61), [#62](https://github.com/ngosen/ngosen-fork-archive/pull/62)).
- Cửa sổ không báo tên app: chế độ gõ chọn riêng cho cửa sổ đó giờ được xoá khi đóng cửa sổ, nên cửa
  sổ mở sau không còn có thể nhận nhầm chế độ ấy, và danh sách quy tắc không dài thêm suốt phiên ([#59](https://github.com/ngosen/ngosen-fork-archive/pull/59)).
- Trên Wayland, bấm chuột sang chỗ khác trong ô rồi gõ tiếp giờ bắt đầu từ mới ngay cả khi server
  nền không chạy: bộ gõ nhận ra cú bấm qua việc con trỏ đổi chỗ mà chữ không đổi ([#40](https://github.com/ngosen/ngosen-fork-archive/pull/40)).
- Lark (Messenger web) trên Firefox gõ đúng dấu trở lại ("về" thay cho "vêf", "nấu" thay cho "nâú").
  Ô soạn tin này báo con trỏ đã tiến qua chữ vừa gõ trước khi báo chữ đó, và bộ gõ tưởng là một cú
  bấm chuột nên bỏ dở từ đang gõ ([#45](https://github.com/ngosen/ngosen-fork-archive/pull/45)).
- Trên X11, gõ trong terminal (gnome-terminal, xfce4-terminal…) không còn ra chữ rác như "ngayDDày".
  Cách bôi đen chữ cũ rồi gõ đè dành cho thanh địa chỉ Chrome ([#38](https://github.com/ngosen/ngosen-fork-archive/pull/38)) nay chỉ áp dụng cho trình duyệt họ
  Chromium; terminal in Shift+Mũi tên trái ra thành ký tự thay vì bôi đen ([#46](https://github.com/ngosen/ngosen-fork-archive/pull/46)).
- Ubuntu 26.04 (GNOME 50.0 tới 50.3): gói kèm extension `forward-keys@ngosen.github.io` sửa lỗi GNOME làm
  rơi phím xoá bộ gõ gửi qua GNOME Shell, khiến Chrome, Edge và app Electron chạy Wayland gõ ra
  `tieêngếng`. Bật bằng `gnome-extensions enable forward-keys@ngosen.github.io` ([#41](https://github.com/ngosen/ngosen-fork-archive/pull/41)).
- Trên KDE Plasma (Wayland), bộ gõ tự gửi phím xoá cho app thay vì nhờ uinput server, rồi chờ app
  báo đã xoá xong mới gõ chữ mới. App X11 chạy qua XWayland không còn bị kẹt, nuốt hết phím
  sau một lần thay chữ. Ô soạn tin Facebook trên KDE xoá rồi gõ lại như ô thường, không bôi đen rồi gõ
  đè nữa ([#33](https://github.com/ngosen/ngosen-fork-archive/pull/33)).
- Trên GNOME, gõ nhanh trong Firefox không còn mất chữ ("viet" ra "v"), ô soạn tin Facebook trên Edge
  không còn ra "i" thay cho "đi", và chuyển từ app khác sang terminal không còn làm rơi chữ. Luật theo
  app nhận cả tên GNOME báo kèm đuôi `.desktop` (như `firefox.desktop`) ([#33](https://github.com/ngosen/ngosen-fork-archive/pull/33)).
- App nối với bộ gõ qua IBus hoặc qua module fcitx5 (`GTK_IM_MODULE=ibus`/`fcitx`, ví dụ Zalo và các
  app Electron chạy X11), và mọi app trên GNOME, gõ được mà không cần uinput server. App GTK4 xoá chữ
  bằng surrounding text vì module GTK4 bỏ qua forward key. Game dùng SDL vẫn đi server vì SDL chỉ
  nhận chữ ghi và chữ gạch chân ([#34](https://github.com/ngosen/ngosen-fork-archive/pull/34)).
- Trên X11, thanh địa chỉ Chrome, Edge và Chromium không còn giữ dấu cũ khi gõ một địa chỉ đã từng vào
  ("tiêng" thay cho "tiếng"). Trình duyệt tự gợi ý phần đuôi và bôi đen nó, nên phím xoá đầu chỉ xoá phần
  gợi ý. Ngó Sen nay bôi đen cả chữ cũ bằng Shift+Mũi tên trái qua XTEST rồi gõ đè. Các app khác trên X11
  cũng xoá qua XTEST khi không forward key được, không cần uinput server. Gói nay kéo theo thư viện
  `libxcb-xtest`, vì Linux Mint không cài sẵn nó ([#38](https://github.com/ngosen/ngosen-fork-archive/pull/38)).
- Trên X11, bấm chuột sang chỗ khác giữa lúc gõ không còn làm từ mới dính vào từ cũ khi uinput server
  không chạy: Ngó Sen nghe cú bấm chuột qua XInput2 của X server. Gói kéo theo thư viện `libxcb-xinput` ([#39](https://github.com/ngosen/ngosen-fork-archive/pull/39)).

### Tài liệu

- README viết lại cho người dùng: lộ trình Ngó Sen 1.0 ở đầu, rồi cách chọn chế độ, cài và gỡ. Chi tiết
  từng vá không còn trong repo; hướng dẫn tự build từ mã chuyển sang `TU-DUNG.md` ([#42](https://github.com/ngosen/ngosen-fork-archive/pull/42)).
- README: mục lộ trình đổi tên thành "Roadmap", ghi rõ lõi ghép dấu là bamboo-core; phần nguồn gốc
  (vibecode, tách từ fcitx5-lotus) chuyển xuống cuối; ghi thêm các máy ảo dùng để thử ([#44](https://github.com/ngosen/ngosen-fork-archive/pull/44)).
- Tên mới trong mã (file, hàm, lớp, hằng, biến môi trường) không còn chữ "lotus"; tên cũ giữ nguyên
  tới khi cần sửa chỗ đó. CI kiểm tra mỗi lần đẩy mã ([#37](https://github.com/ngosen/ngosen-fork-archive/pull/37)).
- Nhật ký thay đổi có mục riêng cho version `3.5.10-4`; những gì gộp sau version đó nằm dưới "Chưa phát hành"
  ([#28](https://github.com/ngosen/ngosen-fork-archive/pull/28)).

### Test

- Bốn test khoảng chờ của Messenger không còn lỗi khi máy chạy test bị khựng vài chục ms: khoảng chờ
  trong test nới từ 40 lên 500 ms, và vòng lặp sự kiện của test chạy nốt việc đã tới hạn trước khi
  kiểm. Không đổi gì ở bộ gõ ([#32](https://github.com/ngosen/ngosen-fork-archive/pull/32)).

## [3.5.10-4] — 04/10/2026

Release đầu tiên có gói build sẵn:
[ngosen-3.5.10-4](https://github.com/ngosen/ngosen/releases/tag/ngosen-3.5.10-4).

### Thêm

- Script cài một dòng `install.sh`: nhận ra distro, tải gói build sẵn từ release mới
  nhất, đối chiếu hash, hỏi lại rồi cài và bật uinput server. Thay được gói `fcitx5-lotus` đang có,
  kể cả bản gốc số cao hơn, và ghi đè được gói build từ source trên Arch. README hướng dẫn cài theo cách
  này; hướng dẫn cập nhật khi tự build được bổ sung các lệnh nạp lại luật quyền ([#26](https://github.com/ngosen/ngosen-fork-archive/pull/26)).

### Thay đổi

- Trang Giới thiệu trong cửa sổ cài đặt trỏ về repo `ngosen/ngosen` và ghi "Dựa trên fcitx5-lotus của"
  kèm tên các tác giả gốc. Bỏ hai nút "Báo cáo lỗi" và "Đề xuất tính năng", vì chúng mở trang báo lỗi
  của bản gốc ([#20](https://github.com/ngosen/ngosen-fork-archive/pull/20)).
- Bộ gõ đổi tên hiển thị thành **Ngó Sen**: tên trong danh sách bộ gõ và addon của fcitx5, nhãn "Ngó
  Sen - Tắt", cửa sổ và mục menu "Cài đặt Ngó Sen", trang Giới thiệu. File cấu hình và tên bên trong
  giữ nguyên, nên cấu hình cũ dùng tiếp được ([#15](https://github.com/ngosen/ngosen-fork-archive/pull/15)).
- Gói Fedora đổi tên thành `fcitx5-ngosen`. Cài gói này thì gói `fcitx5-lotus` cũ của fork được thay
  tự động; gói này và `fcitx5-lotus` của bản gốc không cài chung được ([#16](https://github.com/ngosen/ngosen-fork-archive/pull/16)).
- Gói Debian/Ubuntu đổi tên thành `fcitx5-ngosen` và thay gói `fcitx5-lotus` khi cài. Khi cài hoặc
  cập nhật, gói tự gỡ tài khoản `uinput_proxy` khỏi nhóm `input` và áp luật quyền cho chuột, bàn chạm
  đang cắm, giống gói Fedora ([#23](https://github.com/ngosen/ngosen-fork-archive/pull/23)).
- Gói openSUSE đổi tên thành `fcitx5-ngosen`, có cùng các bước sau cài như gói Fedora. Thêm công thức
  gói Arch (`packaging/arch/PKGBUILD`) cho ra gói pacman `fcitx5-ngosen`; CI build thử trên
  GitHub nay build gói này thay cho file nén thô ([#24](https://github.com/ngosen/ngosen-fork-archive/pull/24)).
- Quy trình release viết lại: gắn tag `ngosen-<version>` thì GitHub kiểm số version trong các
  file đóng gói, build gói cho Fedora, Debian, Ubuntu, openSUSE và Arch, rồi tạo release nháp kèm
  `SHA256SUMS`. Bỏ repo gói có chữ ký và chìa khoá công khai của bản gốc. Các gói lên `3.5.10-4` ([#25](https://github.com/ngosen/ngosen-fork-archive/pull/25)).
- Repo chuyển về địa chỉ `github.com/ngosen/ngosen` (link cũ tự chuyển). Trang giới thiệu viết lại theo
  tên Ngó Sen và nằm ở `README.md`; README của bản gốc không còn trong repo, xem ở repo fcitx5-lotus
  ([#17](https://github.com/ngosen/ngosen-fork-archive/pull/17)).
- Cập nhật bamboo-core (lõi bộ gõ Telex/VNI) theo bản gốc ([#11](https://github.com/ngosen/ngosen-fork-archive/pull/11)).

### Bỏ

- Gói Nix (`flake.nix`, thư mục `nix/`) và hai quy trình kiểm Nix. Công thức này tải code của bản gốc
  về build chứ không build code của Ngó Sen, nên chưa bao giờ cho ra đúng Ngó Sen ([#21](https://github.com/ngosen/ngosen-fork-archive/pull/21)).
- Biến môi trường `LOTUS_SERVER_PATH`: module không còn kiểm đường dẫn của uinput server ([#9](https://github.com/ngosen/ngosen-fork-archive/pull/9)).
- Giao diện cài đặt: bỏ dòng và lời giải thích còn sót của tuỳ chọn `FixUinputWithAck` đã gỡ. Giao
  diện vốn không hiện tuỳ chọn này, vì addon không còn khai báo nó ([#14](https://github.com/ngosen/ngosen-fork-archive/pull/14)).

### Sửa

- Gói Fedora: khi cập nhật, tài khoản `uinput_proxy` tự được gỡ khỏi nhóm `input`, và luật quyền cho
  chuột, bàn chạm được áp ngay cho thiết bị đang cắm, không phải khởi động lại máy hay cắm lại ([#19](https://github.com/ngosen/ngosen-fork-archive/pull/19)).
- Uinput server giữ tối đa 1024 phím xoá trong hàng chờ và bỏ hàng chờ khi bộ gõ ngắt kết nối. Trước đây
  một chương trình gửi dồn dập có thể khiến server tiếp tục xoá chữ rất lâu sau khi nó đã dừng ([#18](https://github.com/ngosen/ngosen-fork-archive/pull/18)).
- Khi bộ gõ khởi động lại và nối lại với uinput server đúng lúc kết nối cũ vừa đứt, server không còn
  ngắt nhầm kết nối mới, và không gõ tiếp các phím xoá còn dở của kết nối cũ ([#22](https://github.com/ngosen/ngosen-fork-archive/pull/22)).
- Luật udev không còn cấp `/dev/uinput` và mọi thiết bị nhập cho cả nhóm `input`, khớp bản gốc
  (LotusInputMethod/fcitx5-lotus#525) ([#10](https://github.com/ngosen/ngosen-fork-archive/pull/10)).
- Uinput server và module bộ gõ nhận nhau theo tài khoản (uid) của tiến trình bên kia, thay cho đường
  dẫn chương trình. Server không còn giữ quyền `CAP_SYS_PTRACE`. Module nay kiểm cả socket phím
  xoá, nên chương trình chiếm tên socket trước không đọc được độ dài từng từ ([#9](https://github.com/ngosen/ngosen-fork-archive/pull/9)).
- Uinput server chỉ mở chuột, bàn chạm và núm trỏ, ở chế độ chỉ đọc; không mở bàn phím nữa, và tài
  khoản `uinput_proxy` ra khỏi nhóm `input`. Chuột kiêm bàn phím mất tính năng bấm chuột để ngắt từ.
  Máy đã cài từ trước cần chạy một lần `sudo gpasswd -d uinput_proxy input` ([#8](https://github.com/ngosen/ngosen-fork-archive/pull/8)).
- Uinput server chỉ nhận số phím từ 1 tới 1024 (backspace) hoặc từ -1 tới -1024 (bôi đen); số khác bị
  bỏ qua và ghi log. Trước đây một số âm rất lớn làm server chết, bàn phím chết theo ([#7](https://github.com/ngosen/ngosen-fork-archive/pull/7)).
- Chế độ Uinput, app nhận chữ qua dbus (fcitx5-gtk): chữ thay thế được commit ngay sau khi phím xoá
  xử lý xong thay vì trong lúc xử lý, để Ghostty và foot không làm rơi chữ. Lấy từ bản gốc
  (LotusInputMethod/fcitx5-lotus#510), chưa tái hiện được lỗi trên máy thử ([#12](https://github.com/ngosen/ngosen-fork-archive/pull/12)).
- Chế độ Preedit: bấm phím mở menu chế độ khi đang gõ dở một chữ thì chữ đó được commit và bộ gõ về
  trạng thái đầu. Lấy từ bản gốc ([#11](https://github.com/ngosen/ngosen-fork-archive/pull/11)).
- Chế độ Preedit: xử lý phím theo độ dài chữ đang soạn thay vì độ dài phím vừa bấm, và chặn lỗi ở
  macro Tab. Lấy từ bản gốc ([#11](https://github.com/ngosen/ngosen-fork-archive/pull/11)).

## Mốc khởi đầu của fork — 26/09/2026

`ban-dung` ở commit `b121f3c`, dựa trên nhánh `dev` của bản gốc tại `79d5706` (15/09/2026), cộng
các commit lấy thêm từ bản gốc ngày 24/09/2026. Mọi mục dưới đây là chỗ fork khác bản gốc đó.

### Thay đổi

- Gộp ba chế độ uinput (Slow, Smooth, Super Smooth) thành một chế độ **Uinput**. Cấu hình cũ, luật
  theo app (chế độ 1–3) và thứ tự chế độ tự chuyển sang; menu chế độ chỉ hiện nó một lần ([#6](https://github.com/ngosen/ngosen-fork-archive/pull/6)).
- Ở chế độ Uinput, sau khi gửi backspace, bộ gõ chờ app báo surrounding text đã đổi (bằng timer)
  thay vì ngủ một khoảng cố định (`WaitSurroundingEvent`, bật sẵn).
- App không báo surrounding text (terminal, Chromium) bỏ qua bước chờ thử lại.
- Server gửi backspace liền nhau; `LOTUS_BACKSPACE_GAP_MS` (0–50) để chèn khoảng nghỉ.
- Các bản sửa cho Messenger và ô soạn bài Facebook bật sẵn ([#5](https://github.com/ngosen/ngosen-fork-archive/pull/5)).
- Tên biến, comment và log trong mã riêng của fork viết tiếng Anh, theo [AGENTS.md](AGENTS.md) ([#4](https://github.com/ngosen/ngosen-fork-archive/pull/4)).

### Thêm

- Messenger và ô soạn bài Facebook: bôi đen chữ cũ bằng Shift phải + mũi tên trái rồi gõ đè, thay
  vì xoá trước, nên ô không bao giờ bị trống (`MessengerSelectOvertype`). Phím gõ trong lúc bôi đen
  bị quá giờ được gõ lại.
- Messenger: không commit khi surrounding text mới cập nhật một nửa, và chờ thêm một chút sau khi đã
  xoá xong (`WaitSurroundingSettleMs` 40 ms, chữ đầu tiên của tin nhắn 60 ms).
- LibreOffice: chế độ Uinput xoá qua surrounding text thay vì gửi phím backspace.
- Icon khay đổi màu theo thanh trên cùng của GNOME Shell. Khôi phục cách tìm đường dẫn icon (bản gốc
  đã bỏ) cho panel của KDE Plasma.
- Unit systemd của server được siết quyền.
- Server nhận `LOTUS_SOCKET_NAMESPACE` như addon; `LOTUS_SERVER_PATH` chỉ định server mà monitor chờ
  (lấy từ CMake thay vì ghi cứng `/usr/bin`).
- Test: kiểm bất biến trên chuỗi phím ngẫu nhiên, giữ phím ở Smooth
  (LotusInputMethod/fcitx5-lotus#472), icon trên panel KDE (LotusInputMethod/fcitx5-lotus#374), và
  kiểm chính tả bằng từ điển trong mã nguồn thay vì từ điển cài trên máy.

### Bỏ

- `FixUinputWithAck` và cách lách gợi ý của Chromium.

### Sửa

- Server xử lý hết hàng sự kiện libinput ở mỗi vòng lặp, không để sự kiện nằm chờ
  (LotusInputMethod/fcitx5-lotus#507).
- Cách chặn lặp chữ do gợi ý tự điền chỉ bật ở thanh địa chỉ trình duyệt.

### Tài liệu

- File `KHAC-GI-SO-VOI-BAN-GOC.md`: từng miếng vá, vì sao có, đã gửi lên bản gốc chưa (không còn trong repo từ
  [#42](https://github.com/ngosen/ngosen-fork-archive/pull/42)).
- [AGENTS.md](AGENTS.md): quy định khi sửa fork và khi gửi vá lên bản gốc ([#3](https://github.com/ngosen/ngosen-fork-archive/pull/3)).
- README: cài sang máy khác, chế độ Uinput duy nhất, khởi động lại server sau khi cập nhật.
