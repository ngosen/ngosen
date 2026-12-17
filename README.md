<div align="center">

<img src="data/icons/hicolor/scalable/apps/io.github.ngosen.NgoSen.Settings.svg" alt="Logo Ngó Sen" width="128">

# Ngó Sen

**Bộ gõ tiếng Việt cho Linux, gõ tự nhiên và mượt mà như UniKey trên Windows.**

[![Release](https://img.shields.io/github/v/release/ngosen/ngosen?label=version&color=1f6e5c)](https://github.com/ngosen/ngosen/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-1f6e5c)](LICENSE)
[![fcitx5](https://img.shields.io/badge/fcitx5-GNOME%20%C2%B7%20KDE%20%C2%B7%20Xfce%20%C2%B7%20Sway%20%C2%B7%20Hyprland%20%C2%B7%20niri-c9a96e)](#cai-dat)

[Cài đặt](#cai-dat) · [Tính năng](#tinh-nang) · [Khắc phục sự cố](#khac-phuc-su-co) · [Windows](https://github.com/ngosen/wingosen) · [CHANGELOG](CHANGELOG.md) · [Báo lỗi](https://github.com/ngosen/ngosen/issues)

</div>

---

Ngó Sen có hai bản, dùng chung lõi gõ nên gần như mọi tính năng có ở cả hai; hai điểm nhỏ chỉ bản fcitx5 có
được ghi ở mục cài bản IBus. Chọn bản nào là tuỳ thích:

- **fcitx5**: chạy trên GNOME, KDE Plasma, Xfce, Sway, Hyprland và niri, nhẹ RAM. Tính năng mới có ở bản này
  trước.
- **IBus** ([ibus-ngosen](https://github.com/ngosen/ibus-ngosen)): chạy trên IBus, bộ gõ có sẵn của GNOME, và
  trên Cinnamon, Xfce, KDE Plasma khi dùng IBus. Tính năng mới đến bản IBus chậm hơn một chút.

> Dùng Windows? Xem bản dành cho Windows tại [wingosen](https://github.com/ngosen/wingosen).

Cửa sổ cài đặt có hai giao diện: **GTK** (tự mở trên GNOME, Linux Mint Cinnamon và Xfce) và **Qt** (mở
trên KDE Plasma và các desktop khác). Cửa sổ theo giao diện sáng/tối của máy, lưu thay đổi ngay và có nút
Hoàn tác.

<table>
  <tr>
    <th>Bản GTK trên GNOME</th>
    <th>Bản Qt trên KDE Plasma</th>
  </tr>
  <tr>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-gtk-dark.png">
        <img alt="Cửa sổ cài đặt Ngó Sen bản GTK, trang Gõ chữ, trên GNOME" src="docs/screenshots/settings-gtk-light.png">
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-dark.png">
        <img alt="Cửa sổ cài đặt Ngó Sen bản Qt, trang Gõ chữ, trên KDE Plasma" src="docs/screenshots/settings-light.png">
      </picture>
    </td>
  </tr>
</table>

## Mục lục

- [✨ Tính năng nổi bật](#tinh-nang)
- [💡 Lựa chọn chế độ gõ](#che-do-go)
- [📦 Cài đặt](#cai-dat)
  - [Cài đặt tự động](#cai-tu-dong)
  - [Chọn bản fcitx5 hoặc IBus](#chon-ban)
  - [Cài qua trình quản lý gói](#trinh-quan-ly-goi)
  - [Cài trên NixOS](#nixos)
  - [Cài bằng tay, tự build, bản thử](#cai-bang-tay)
- [🛠️ Thiết lập sau khi cài đặt](#thiet-lap)
  - [Không cài cửa sổ cài đặt (headless)](#khong-cua-so-cai-dat)
- [🔍 Khắc phục sự cố thường gặp](#khac-phuc-su-co)
- [🗑️ Gỡ cài đặt](#go-cai-dat)
- [🏛️ Nguồn gốc & ghi công](#nguon-goc)
- [English](#english)
- [⭐ Lượt sao](#luot-sao)

<a id="tinh-nang"></a>

## ✨ Tính năng nổi bật

- **Cứu chữ:** quên bật tiếng Việt và gõ nhầm `tieengs vieetj`? Chỉ cần bấm phím chuyển sang tiếng Việt,
  chữ sẽ đổi thành `tiếng việt`. Nhấn `Tab` hoặc `Esc` để lấy lại chữ đã gõ. Cứu chữ không ghi nhớ gì
  trong ô mật khẩu.
- **Cứu dấu:** bôi đen chữ rồi bấm phím dấu thanh để thêm, đổi hoặc bỏ dấu (`nhanh` + `s` → `nhánh`). Ở
  chế độ Gõ Sen, chỉ cần bấm chuột ngay sau từ (`nhanh|` + `s`) là sửa được dấu mà không cần bôi đen.
  - Ở chế độ Gõ Sen, Cứu dấu cả câu bằng cách bôi đen hai từ trở lên trên cùng một dòng rồi bấm `w` (Telex)
    hoặc `7` hay `8` (VNI), ví dụ `toi go phim` → `tôi gõ phím`. Nếu khung gợi ý hiện cạnh con trỏ, bấm `←` hoặc `→` để đổi
    cách viết của từng từ Ngó Sen chưa chắc, bấm `Enter` để giữ và sang từ tiếp theo, hoặc bấm vào gợi ý muốn chọn.
- **Chuyển mã:** bôi đen đoạn chữ gõ bằng bảng mã cũ (TCVN3, VNI…) rồi bấm phím chuyển mã, chữ được đổi
  sang bảng mã đã chọn (mặc định Unicode); có thể đổi chữ hoa, chữ thường hoặc bỏ dấu cùng lúc. Đặt phím và bảng mã ở tab
  **Chuyển mã** của trang **Phím** trong cửa sổ cài đặt; tab này còn có ô để dán chữ vào và chuyển ngay. Đã thử trên GNOME
  với Firefox, Chromium, LibreOffice Writer và GNOME Text Editor; không dùng được trong terminal.
- **Menu chế độ riêng cho từng app:** nhấn phím `` ` `` để mở menu cạnh con trỏ, chọn **Gõ Sen (1)**,
  **Gạch chân (q)** hoặc **Tắt (e)**, bật **Gợi ý emoji (w)** hay **Gợi ý chữ (g)** cho app muốn dùng, và bật **Vim mode (v)** cho
  app dùng phím Vim như nvim hay Claude Code. Ngó Sen nhớ lựa chọn riêng cho từng app.
- **Gõ thẳng không gạch chân (Gõ Sen):** chữ vào app ngay khi gõ; gợi ý ở thanh địa chỉ hay ô tìm kiếm
  hiện theo từng phím.
- **Nhận ra tiếng Anh:** chữ không thể thành tiếng Việt thì hiện lại đúng phím đã gõ. Đo bằng Telex, cài
  đặt mặc định, trên 9.884 từ tiếng Anh thông dụng: 92,9% đúng ngay khi gõ, 96,9% đúng sau khi bấm Space.
  Muốn giữ từ tiếng Anh trùng cách gõ tiếng Việt thì gõ đúp phím dấu (`thiss` → `this`).
- **Lệnh và đường dẫn:** từ bắt đầu bằng `/` giữ nguyên như gõ (`/cost`, `cd /usr/share`).
- **Gõ thừa phím vẫn giữ dấu:** `dduowjcd` + Space ra `được`, `coongty` + Space ra `công ty`, `nhuwg` + Space
  ra `nhưng`; bấm Backspace ngay sau đó thì trả lại chữ như lúc chưa bấm Space (`đượcd`, `côngty`).
- **Gợi ý emoji khi gõ:** tắt sẵn; bật cho từng app bằng **Gợi ý emoji (w)** trong menu `` ` ``. Khi bật, gõ xong
  `cười`, `con mèo` hay `haha` là hiện emoji hợp với chữ đó cạnh con trỏ (`cười` ra `; 😂 Tab 🤣 1. 😄 …`);
  bấm phím của emoji nào là chèn emoji đó, Backspace ngay sau thì lấy lại, Esc giữ nguyên chữ. Để yên 4 giây
  thì danh sách tự ẩn. Cài mới thì từ khoá có sẵn đang tắt: bật từng từ, hoặc **Bật hết** cho một emoji, ở trang
  Emoji.
- **Gợi ý chữ khi gõ:** cần bật Đoán dấu, Sửa chữ gõ sai hoặc Học từ chữ bạn gõ; tắt sẵn, bật cho từng app bằng **Gợi ý chữ (g)** trong menu `` ` ``.
  Đang gõ một chữ thì khung nhỏ dưới con trỏ hiện một hàng có tối đa năm gợi ý cho chữ đó, dựa vào các chữ đứng
  trước. Chữ đầu câu gõ không dấu thì Đoán dấu để nguyên, nên khung mời luôn bản có dấu của nó (`viet` ra
  `Việt`, `toi` ra `tôi`), kèm cả tên riêng nó mở đầu khi chữ sau gần như chắc (`viet` ra `Việt Nam`); chọn thì
  Ngó Sen nhớ. Sau một chữ viết hoa, chữ gợi ý ghép với nó thành tên riêng cũng được viết hoa (`Việt` rồi `Nam`).
  Khi tắt Đoán dấu, khung vẫn hiểu các chữ phía trước gõ không dấu như có dấu, nên gợi ý không kém đi
  (`toi di` rồi `h` gợi `học`), còn chữ đã gõ trên màn hình giữ nguyên.
  Vừa gõ xong một chữ và dấu cách (hoặc vừa chọn một chữ), nếu chữ
  hay đi sau khá chắc thì khung hiện luôn những chữ đó trước khi gõ chữ cái nào: `;` hoặc Tab lấy, Esc ẩn, gõ tiếp
  thì khung đổi theo chữ đang gõ. Sau dấu chấm không có khung này. `;` lấy chữ đầu đang được tô sáng, Tab lấy chữ thứ hai, `1` `2` `3` lấy chữ thứ ba, tư, năm. Phím số
  chỉ chọn khi đã gõ ít nhất hai chữ cái, nên `x2` và `t5` vẫn gõ ra số. Phím nào kiểu gõ dùng
  để bỏ dấu (như phím số với VNI) thì không chọn chữ. Bấm chuột vào chữ cũng lấy được. Muốn gõ số liền sau chữ
  khi khung đang hiện thì nhấp phím chốt chữ (mặc định là `Ctrl`) rồi gõ số. Lỡ chọn bằng số thì Backspace
  trả lại chữ đã gõ, và phím số gõ ra số cho tới hết chữ đó. Ở trang **Đoán chữ** trong cửa sổ cài đặt, mục **Gợi ý cụm chữ**
  (bật sẵn) cho khung đưa thêm tối đa bốn cụm ngay sau ô đầu (ô đầu vẫn là chữ đơn) (Tab lấy cụm đầu; không có chữ nào khác thì
  cụm đứng ô đầu): chữ đang gõ kèm chữ hay đi sau nó
  (`cong` gợi `công ty`, `cộng hoà`; `troi` gợi `trời ơi`, `trời đất`). Cụm không hiện khi chữ đang gõ là chữ tắt của bạn (Tab vẫn bung chữ tắt), chỉ hiện từ chữ cái thứ hai, và ở đầu câu gõ không dấu thì chữ đầu
  không được tính làm ngữ cảnh. Chữ chọn có
  sẵn dấu cách: gõ `.` `,` `!` `?` `)` ngay sau thì dấu câu thế chỗ dấu cách, bấm Space ngay sau thì không thêm
  dấu cách thứ hai. Backspace ngay sau khi chọn trả lại đúng chữ đã gõ; Esc đóng khung tới hết chữ. Khung không
  hiện trong terminal, ô mật khẩu và thanh địa chỉ. Trên GNOME Wayland, khung cũng không hiện ở app gõ qua IBus
  của GNOME Shell, vì các app này báo chữ trong ô quá trễ để chọn chữ an toàn. Firefox trên KDE Wayland không
  báo lại chữ sau khi chọn, nên ở đó Backspace ngay sau khi chọn chỉ xoá dấu cách. Với chữ trong bảng đoán dấu, dù có dấu hay không, khung
  chỉ hiện chữ có trong danh sách từ tiếng Việt của Ngó Sen (`vietnamese.cm.dict`) hoặc danh sách bổ sung gồm
  từ tiếng Anh thông dụng, tên thương hiệu, tên riêng và từ mượn (ví dụ `team`, `iphone`, `phan`, `café`,
  `lênin`). Chữ không dấu Ngó Sen đã học vẫn có thể hiện, còn chữ có dấu Ngó Sen học sau ba lần bạn tự gõ vẫn
  có thể hiện nếu có trong các danh sách này hoặc nếu có thể là một âm tiết tiếng Việt, như `zậy`.
- **Phím chuyển Anh/Việt riêng:** cài mới dùng `Ctrl + Shift` như UniKey và bật sẵn tiếng Việt;
  người dùng cũ giữ phím chuyển và trạng thái đang dùng. Mặc định, phím chuyển đổi mọi app cùng lúc.
  Muốn mỗi app nhớ riêng như trước, chọn “Từng app” ở “Phím chuyển áp dụng cho” trên trang Phím tắt.
  App đặt Tắt trong menu `` ` `` vẫn gõ tiếng Anh.
- **Phím chốt chữ (Ctrl):** bấm rồi thả `Ctrl` để giữ nguyên từ đang gõ, không tự khôi phục hay bung gõ tắt.
  Chữ đang hiện đúng phím đã gõ như `tunx` thì bấm `Ctrl` để thêm dấu thành `tũn`.
  Ở chế độ Gõ Sen, bấm tiếp thì từ đổi qua lại giữa chữ có dấu và đúng phím đã gõ: `tieengs` + `Ctrl` `Ctrl`
  ra `tieengs`. Từ tiếng Anh lỡ bị thêm dấu cũng lấy lại được như vậy.
- **Đoán dấu** tắt sẵn vì có thể đổi cả chữ bạn cố ý gõ không dấu (`mac` thành `mạc` hay `mắc`). Bật **Thêm
  dấu cho chữ gõ không dấu (Đoán dấu)** ở trang **Đoán chữ** trong cửa sổ cài đặt. Khi cập nhật, Ngó Sen tắt
  Đoán dấu trong cài đặt đã lưu, kể cả khi bạn đã bật trước đó. Khi bật, gõ `toi di hoc` thì ra `toi đi học`,
  `tôi khong biet` ra `tôi không biết`. Chữ đầu câu giữ dấu như bạn gõ, vì chưa có chữ nào trước nó để biết
  cần dấu gì. Câu đã có chữ bạn tự gõ dấu thì chữ không dấu mà vẫn là một chữ đúng được giữ nguyên:
  `tôi thay pin` vẫn là `thay`, vì người gõ dấu để chữ không dấu là có ý.
  Tên người và nơi chốn từ hai chữ trở lên, gõ viết hoa từng chữ ở
  giữa câu, lấy dấu theo một danh sách 15.170 tên (từ Wikidata), kể cả tên ít gặp mà Đoán dấu đoán sai.
  Bật thêm **Biết ca dao, tục ngữ và thơ xưa** thì ca dao, tục ngữ và câu thơ cũ gõ không dấu lấy dấu theo
  một danh sách khoảng 43.000 câu khi khớp từ bốn chữ liền nhau (`ai ai cung tuong bau hien` ra `ai ai cũng
  tưởng bậu hiền`); công tắc này tắt sẵn vì tốn thêm khoảng 8 MB bộ nhớ.
  Khi bật cả **Gợi ý chữ (g)**, gõ xong bốn chữ liền nhau của một câu thì ô gợi ý đưa luôn phần còn lại,
  (`mot con sau lam` gợi `rầu nồi canh`). Câu có dị bản thì ô đưa đủ các bản, tối đa ba (`cong cha nhu nui`
  gợi `thái sơn` và `ngất trời`); bốn chữ đi tiếp nhiều cách hơn thế thì không đưa gì. Sau vài cụm văn thường hay
  dùng như `có thể thay đổi`, ô chờ bạn gõ thêm một chữ của câu rồi mới đưa.
  Công tắc ca dao vẫn dùng được khi tắt Đoán dấu, miễn là bật Sửa chữ gõ sai hoặc Học từ chữ bạn gõ: khi đó câu
  giữ đúng dấu bạn gõ, còn ô gợi ý vẫn đưa phần còn lại của câu gõ có dấu (`một con sâu làm` gợi `rầu nồi canh`).
  Cứu chữ gợi ý dấu cho chữ gõ không dấu (`di hoc` → `đi học`) cả khi tắt Đoán dấu, miễn là bật một trong hai
  mục ấy; đó chỉ là lời mời, bấm `Tab` hoặc `Esc` thì giữ chữ đã gõ.
- **Sửa chữ gõ sai** bật sẵn. Công tắc nằm trong nhóm **Sửa lỗi gõ** ở trang **Đoán chữ**; chỉ có bật hoặc tắt,
  và khi bật thì sửa ở mức mạnh nhất: cả chữ thừa một phím cạnh bên (`chweir` ra `chửi`) và, với Telex, chữ gõ
  lệch hai ba phím như trên bàn phím điện thoại (`rhyws` ra `thứ`). Thỉnh thoảng nó đổi cả chữ đã đúng (`env`
  thành `ven`); ở đa số app, bấm Backspace ngay sau dấu cách để lấy lại. Nếu bạn đã tắt Đoán dấu trước khi cập nhật, công
  tắc mới cũng tắt.
  Khi chỉ bật Sửa chữ gõ sai, Ngó Sen sửa chữ gõ trượt phím và giữ đúng dấu bạn gõ. Ví dụ, `xem phmi` ra
  `xem phim`, `tôi gõ phmis` ra `tôi gõ phím`, `mọi mguoifw` ra `mọi người` và `retne` ra `trên`. Chữ đầu câu gõ trượt phím cũng được sửa.
  Bật thêm Đoán dấu thì chữ được sửa cũng được thêm dấu như trước (`bàn phmi` ra `bàn phím`).
  Không muốn chữ bị đổi (`xem phmi` ra `xem phim`) thì bấm Backspace ngay
  sau dấu cách để lấy lại chữ đã gõ. Từ gõ trượt mà chưa đủ chắc thì được xét lại khi bạn gõ xong từ kế tiếp;
  Backspace ngay sau đó trả lại đúng chữ đã gõ. Chạm `Ctrl` ngay sau dấu cách thì các chữ Ngó Sen đã đổi trong
  câu trở về như lúc gõ, chạm lần nữa thì lấy lại chữ máy đổi. Câu gõ toàn không dấu thì chỉ chữ bị sửa mới
  trở về, hoặc dấu máy thêm khi không có chữ nào bị sửa (`kho ca dao`). Để dùng Đoán dấu hoặc Sửa chữ gõ sai
  trong terminal và app X11 cũ qua XIM, bật thêm **Đoán cả trong terminal**. Ở đó Ngó Sen không sửa lại được
  chữ trước nên đoán sai nhiều hơn. Cả hai tính năng học từ chữ bạn gõ để đoán sát cách bạn viết. Xem
  [Đoán chữ học gì](#doan-chu-hoc-gi).
- **Gõ tắt (macro):** tự theo chữ hoa: `ko` → `không` thì gõ `Ko` sẽ ra `Không`; gõ chữ thường giữ chữ hoa bạn viết
  (`blackpink` → `BLACKPINK`). Ở trang **Gõ tắt**, **Thêm từ tệp…** (cửa sổ GTK: **Thêm…**) nhập từ Unikey,
  EVKey hoặc ibus-bamboo (`ukmacro.txt`, `evkmacro.txt`). **Lưu ra tệp…** (**Lưu…**) lưu danh sách thành tệp mà cả
  ba bộ gõ đều mở được.
- **Chữ viết tắt khi chat:** gõ `ko`, `dc`, `cviec` rồi dấu cách hay dấu câu là ra `không`, `được`,
  `công việc`, không cần tự khai gõ tắt. Bật sẵn, và lần đầu bung Ngó Sen báo một lần bằng thông báo của
  desktop. Bung nhầm thì bấm Backspace ngay sau dấu cách để lấy lại chữ đã gõ, chỉ lần đó; lần sau chữ ấy vẫn
  bung. Muốn chữ nào luôn để nguyên như gõ thì tắt **Bung** ở chữ đó trong bảng của trang **Gõ tắt**: bảng có
  cả chữ viết tắt có sẵn lẫn gõ tắt của bạn, và bộ lọc **Đang tắt** cho xem những chữ bạn đã tắt. Khi gõ tắt đang bật, chữ trùng
  với một gõ tắt của bạn thì ô **Bung** bị mờ, vì gõ tắt của bạn được dùng; muốn đổi thì xoá hoặc đổi tên gõ
  tắt ấy trước. Công tắc
  **Bung chữ viết tắt khi chat** ở cùng trang tắt hẳn tính năng. Không bung
  trong terminal, ô mật khẩu, ô địa chỉ (Firefox không báo đâu là ô địa chỉ, nên ở đó thường vẫn bung), và
  ở kiểu gõ gạch chân trong app không báo chữ cho bộ gõ, vì ở đó Backspace không lấy lại được. Trong
  VS Code và các trình soạn code cùng họ, chữ viết tắt bung ở ô soạn thảo; terminal gắn sẵn thì Ngó Sen
  nhận ra từ chữ thứ hai gõ vào đó ở kiểu Gõ Sen, còn ở kiểu gõ gạch chân thì chưa nhận ra được. Ai chat
  trong app terminal thì bật **Cả trong terminal, kèm sửa phím gõ nhầm** ở cùng trang. Công
  tắc này còn sửa chữ gõ đảo hai phím, lệch một phím hai chỗ hay thừa một phím khi bảng chắc chắn (`xin hcaof` thành `xin chào`),
  với bảng mã Unicode (không phải Unicode tổ hợp), chỉ thêm dấu đã gõ và không bỏ phím gõ đôi; Backspace ngay sau dấu cách cũng lấy lại được. Gõ lại 30.935
  dòng lệnh của tldr-pages, không chữ lệnh nào bị sửa nhầm. Nếu bật công tắc học cùng với Đoán dấu hoặc Sửa chữ
  gõ sai, chữ bạn gõ lại thành một chữ có dấu (Backspace rồi gõ `cais` đè lên `cvaif`) cũng được học như ở app
  chat. Gõ lại không dấu (`mian` thành `main`) thì không học, vì đó thường là lệnh. Trong terminal, chữ viết
  tắt chỉ bung khi gõ dấu cách, không bung trước dấu chấm, `/`, `|` hay Enter, và không đổi những chữ trùng
  tên lệnh như `dc`, `vd`, `ns`; dù vậy lệnh gõ ra vẫn có thể bị bung (`cd ko ` thành `cd không `). Công tắc này chỉ có tác dụng ở kiểu Gõ Sen và ở các terminal mà Ngó Sen
  nhận ra lúc hỏi mật khẩu (Konsole, kitty, GNOME Terminal, xfce4-terminal, Alacritty, Ghostty…), để mật
  khẩu gõ ở `sudo` không bị đổi; terminal trong VS Code hay trong trình duyệt thì vẫn không bung.
- **Trang "Kiểm tra máy":** tìm lỗi thiết lập của desktop, cho biết còn mấy việc cần sửa và sửa từng việc
  bằng một nút bấm.

Chi tiết từng version ở [CHANGELOG.md](CHANGELOG.md).

<a id="doan-chu-hoc-gi"></a>

### Đoán chữ học gì

Ngó Sen học từ chữ bạn gõ, kể cả khi tắt cả Đoán dấu lẫn Sửa chữ gõ sai; khi đó nó không đổi chữ nào, chỉ học
để đoán sát hơn lúc bạn bật lại. Việc học bật sẵn; lần đầu học, Ngó Sen báo một lần bằng thông báo của desktop.

- **Học gì:** chữ có dấu mà Ngó Sen đã đưa vào ô, gồm chữ bạn tự gõ có dấu và chữ bạn bấm Backspace trả lại
  như đã gõ hai lần sau khi đoán sai (số lần chỉ đếm trong bộ nhớ), và chữ bạn chọn từ khung **Gợi ý chữ**,
  có dấu hay không, trừ khi bấm Backspace ngay sau khi chọn. Chữ máy tự thêm dấu chỉ được học khi bạn để nguyên tới hết đợt
  gõ kế tiếp. Không học chữ bung ra từ gõ tắt.
- **Chữ không dấu gõ cố ý:** chữ không dấu mà Ngó Sen chưa biết, như tên riêng `gemini`, được học sau ba
  lần bạn gõ nó rồi gõ tiếp, để phần sửa âm tiết gõ sai không đổi nó nữa; từ đó, mỗi lần bạn gõ nó rồi gõ
  tiếp lại được tính thêm. Gõ tới lần thứ năm thì khung **Gợi ý chữ** có thể đưa nó ra. Chỉ chữ dài 2 đến 10
  chữ cái, và không học trong terminal hay ô có thể là dòng
  lệnh. Trước khi chữ được học, số đếm chỉ nằm trong bộ nhớ; khởi động lại fcitx5 thì đếm lại từ đầu.
- **Phai dần:** chữ không có trong bảng đoán dấu, như tên riêng `gemini`, có dấu hay không, sẽ phai dần.
  Khi tổng số đếm hiện có của các chữ này vượt 260, số đếm của chúng, và của các cụm 2 hoặc 3 chữ có chứa
  chúng, giảm một nửa, nhiều lần nếu cần; chữ về 0 thì bị quên, và Ngó Sen có thể sửa nó trở lại. Chữ bạn
  vẫn hay gõ thì được học lại nên còn lâu hơn chữ gõ nhầm rồi bỏ đó. Chữ có trong bảng và cụm chỉ gồm chữ
  trong bảng không bao giờ phai.
- **Lưu gì:** các cụm 1, 2 và 3 chữ liền nhau kèm số lần gặp, cả chỗ bắt đầu và kết thúc một đoạn gõ.
  Ghép các cụm lại có thể đọc ra những câu ngắn bạn đã gõ.
- **Khi nào:** khi một đoạn gõ kết thúc: rời ô, bấm chuột, nhấn Enter, hoặc gõ đủ 200 âm tiết. Chữ gõ rồi
  xoá bằng Backspace vẫn có thể đã được học.
- **Không học:** trong ô mật khẩu hay ô báo là riêng tư. Trong terminal chỉ học khi bật **Đoán cả trong
  terminal**, và khi đó vẫn không học lúc Ngó Sen nhận ra terminal đang giấu chữ (đoán theo dấu hiệu nên
  có thể sót). Chữ gõ lại để thay (xem dưới) thì trong terminal học theo công tắc sửa phím gõ nhầm ở trang
  **Gõ tắt**. Không học ở chế độ Off hoặc khi tắt học.
- **Lưu ở đâu:** `~/.local/share/ngosen/learned-diacritics`, dạng văn bản thường, chỉ bạn đọc được. Ghi 5
  phút một lần khi có gì mới, và khi fcitx5 thoát. Không gửi đi đâu.
- **Chữ dùng gần đây:** để khung gợi ý đưa chữ bạn mới dùng lên trước, Ngó Sen ghi thêm mỗi chữ đã học
  được học lần cuối khi nào, tính theo số chữ học sau đó chứ không theo giờ, ở
  `~/.local/share/ngosen/learned-diacritics.recent`. Tệp giữ tối đa 10.000 chữ, chữ lâu không dùng nhất
  bị bỏ trước, chữ đã phai khỏi tệp trên cũng bị bỏ, và được ghi cùng lúc, xoá cùng lúc với tệp trên.
- **Chữ bạn xoá rồi gõ lại:** Backspace ngay sau một chữ sai (máy sửa sai, hay bạn gõ nhầm như `cvais`),
  xoá rồi gõ chữ đúng (`cái`) hai lần liền theo cùng một cách thì từ lần sau gõ `cvais` rồi dấu cách ra
  luôn `cái` với dấu như lần bạn gõ lại. Chỉ học khi chữ cũ không phải chữ tiếng Việt, chữ tiếng Anh, chữ
  viết tắt khi chat hay chữ viết hoa cả, chữ mới có trong danh sách chính tả, và bỏ dấu đi thì hai chữ
  khác nhau một hai chữ cái (chỉ khác dấu thì để Đoán dấu lo). Xoá hết một chữ gõ trượt trước khi bấm dấu cách
  (`chweir`) rồi gõ chữ đúng (`chửi`) cũng được học như thế, khi chữ cũ cách chữ đúng một lần trượt phím, hay
  hai lần với chữ từ bốn phím trở lên (không áp dụng trong terminal). Backspace ngay sau lần thay thì trả lại chữ
  đã gõ và thôi thay. Chỉ ở ô có Đoán dấu hoặc Sửa chữ gõ sai đang chạy, xuất Unicode, và là chữ viết cho
  người đọc: không ở ô địa chỉ, ô mật khẩu, cũng như chữ viết tắt khi chat; trong terminal chỉ khi bật
  công tắc sửa phím gõ nhầm ở trang **Gõ tắt**, và chỉ thay bằng chữ có dấu. Danh sách chữ thay
  lưu ở `~/.local/share/ngosen/learned-diacritics.corrections`, ghi và xoá cùng lúc với tệp chữ đã học; tắt
  học thì thôi thay nhưng vẫn giữ danh sách. Trang **Đoán chữ** có nút **Xem chữ được thay** để xem danh sách
  và **Thôi thay** từng chữ.
- **Xem, quên, tắt:** trang **Đoán chữ** có nút **Xem**, nút **Quên hết** và công tắc **Học từ chữ bạn
  gõ**. "Khôi phục mặc định" không xoá những gì đã học và giữ nguyên công tắc học.
- **Quên từng chữ, Chữ của tôi, lưu ra tệp:** mục **Chữ mới đã học** liệt kê những chữ bảng chữ không có
  (tên riêng, chữ nước ngoài, và cả chữ gõ trượt bị học nhầm), có ô tìm và nút **Quên** cho từng chữ; quên
  một chữ thì quên luôn mọi cụm có nó, nhưng bạn còn gõ chữ đó thì nó được học lại. Mục **Chữ của tôi** cho
  bạn tự thêm chữ hoặc cụm chữ (tối đa 6 chữ): Đoán dấu và gợi ý chữ biết ngay, chữ không bao giờ phai, và
  **Quên hết** không xoá. Danh sách lưu ở `~/.local/share/ngosen/my-words`. Nút **Lưu ra tệp…** ghi chữ đã
  học và Chữ của tôi ra một tệp chỉ bạn đọc được; **Thêm từ tệp…** gộp tệp ấy vào, mỗi cụm lấy số lần lớn hơn
  nên thêm cùng một tệp hai lần cũng như một lần. **Xuất sao lưu** cũng có ô **Kèm chữ Đoán dấu đã học**,
  bỏ trống sẵn vì chữ đã học có thể cho thấy câu bạn từng gõ; khôi phục tệp có phần này thì chữ được gộp vào
  và **Hoàn tác** không gỡ ra. Cần chạy fcitx5 và bật Đoán dấu hoặc Sửa chữ gõ sai.
- **Chữ viết tắt khi chat:** Ngó Sen không học chữ nào phải để nguyên; Backspace chỉ lấy lại chữ đã gõ lần
  đó. Chữ bạn tắt **Bung** trong bảng của trang **Gõ tắt** được ghi tên ở
  `~/.local/share/ngosen/kept-chat-shorthand`, không ghi chữ nào khác bạn gõ, và **Quên hết** không xoá
  phần này.

<a id="che-do-go"></a>

## 💡 Lựa chọn chế độ gõ

1. **Gõ Sen (khuyên dùng):** đưa chữ thẳng vào app, không gạch chân. Ngó Sen tự nhận ra cách trình duyệt,
   terminal, Zalo, LibreOffice nhận chữ để xử lý cho đúng, không cần đổi chế độ.
2. **Preedit (Gạch chân):** giữ từ đang gõ trong vùng gạch chân rồi mới đưa vào app.

> [!TIP]
> Mở cài đặt Ngó Sen → trang **Gõ chữ** → chọn **Gõ Sen** ở hàng Chế độ gõ. Kiểu gõ **Telex** được dùng và
> test hằng ngày; VNI và các kiểu khác dùng được nhưng chưa test kỹ.

<a id="cai-dat"></a>
<a id="cài"></a>

## 📦 Cài đặt

<a id="cai-tu-dong"></a>

### 1. Cài đặt tự động (khuyên dùng)

Hỗ trợ Fedora, Ubuntu (từ 24.04), Debian (từ 12), Kali, deepin, LMDE, Devuan, Parrot, Arch, Artix, CachyOS
và openSUSE Tumbleweed trên `x86_64`. Fedora, Ubuntu, Debian và Kali có thêm gói `aarch64`.

```bash
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash
```

Lệnh tải gói đúng distro từ [release mới nhất](https://github.com/ngosen/ngosen/releases/latest), kiểm tra
SHA-256, hỏi lại trước khi cài và tự thiết lập theo desktop đang dùng. Chạy lại lệnh này để cập nhật version
mới; cấu hình cũ giữ nguyên. Thiết lập chỉ áp dụng cho tài khoản chạy lệnh.

Không cần cửa sổ cài đặt (headless, Sway, i3, máy chỉnh bằng file)? Với bản fcitx5, thêm `--no-settings-window` để không
cài Qt, GTK cho nó; xem [Không cài cửa sổ cài đặt](#khong-cua-so-cai-dat).

Cài mới bật sẵn tiếng Việt. Nhấn rồi thả `Ctrl + Shift` để chuyển giữa tiếng Anh và tiếng Việt; biểu
tượng khay hiện hai mầm ngó sen hình chữ V khi đang gõ tiếng Việt. Bạn cũng có thể bấm “✔ Tiếng Việt” / “✖ Tiếng Việt”,
mục luôn hiện ở đầu menu khay fcitx5, để chuyển ngôn ngữ như phím chuyển và giữ lựa chọn sau khi
khởi động lại. Mặc định, cả hai cách chuyển mọi app cùng lúc; chọn “Từng app” ở “Phím chuyển áp dụng
cho” trên trang Phím tắt để mỗi app nhớ riêng. App đặt Tắt trong menu `` ` `` vẫn gõ tiếng Anh; bấm
phím chuyển trong app đó mở menu để chọn Gõ Sen hoặc Gạch chân và gõ tiếng Việt trở lại.

<details>
<summary>Lệnh cài làm gì trên từng desktop</summary>

- **GNOME:** đặt fcitx5 thay IBus, bật extension sửa lỗi gõ, thêm extension
  [Input Method Panel](https://extensions.gnome.org/extension/261/) để bảng emoji nằm dưới dòng chữ
  (không có nó, app Wayland như Firefox thấy bảng che lên chữ đang gõ) và icon, menu bộ gõ hiện trên
  thanh trên cùng.
- **KDE Plasma (Wayland):** chọn fcitx5 ở System Settings → Virtual Keyboard để app Qt như Kate, Dolphin
  cũng gõ được. Máy có WPS Office thì đặt `QT_IM_MODULE=fcitx` riêng cho WPS.
- **Xfce, Cinnamon, MATE** (X11, Debian và Ubuntu): dùng im-config đặt fcitx5 làm bộ gõ.
- **Sway, Hyprland, niri:** chạy lệnh từ terminal trong phiên desktop để thêm Ngó Sen và bật fcitx5, không
  cần đăng xuất. Lệnh không sửa file config của desktop; để fcitx5 tự chạy ở lần đăng nhập sau, dán dòng lệnh được in ra.

Desktop khác: cài xong thì đăng xuất rồi đăng nhập lại.

Lần cài đầu, lệnh mở trang **Kiểm tra máy** trong cửa sổ cài đặt để xem còn bước nào chưa xong: mở ngay nếu
fcitx5 đang chạy, không thì mở một lần ở lần đăng nhập sau.

</details>

<a id="chon-ban"></a>

### 2. Chọn bản fcitx5 hoặc IBus

Khi cài lần đầu trên GNOME, hoặc Xfce, Cinnamon, MATE dùng X11 ở Debian, Ubuntu, Linux Mint, lệnh cài hỏi
chọn bản nào. Nhấn Enter là chọn bản fcitx5. Muốn chọn thẳng:

```bash
# Bản fcitx5
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --fcitx5

# Bản IBus
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --ibus
```

<details>
<summary>Bản IBus khác gì, và khi chuyển bản thì sao</summary>

Bản IBus có đủ tính năng của bản fcitx5: Gõ Sen, gợi ý emoji, Teencode, Vim mode, Cứu chữ, Chuyển mã, gõ tắt,
từ điển riêng, bảng phím tùy chỉnh và chế độ gõ riêng cho từng app (phím `` ` ``). Tính năng mới đến bản IBus
chậm hơn một chút. Hai điểm nhỏ chỉ bản fcitx5 có: Cứu dấu trên chữ đang bôi đen ở mọi app (bản IBus chỉ ở app
X11) và Chuyển mã trong LibreOffice.

Chạy lại lệnh cài để cập nhật thì giữ bản đang có, không hỏi lại. Muốn chuyển sang bản kia, chạy lệnh với
`--ibus` hoặc `--fcitx5`. Dùng `--yes` thì lệnh không hỏi và cài bản fcitx5.

Hai package không cài cùng nhau được; chuyển bản sẽ gỡ package của bản kia cho mọi tài khoản trên máy. Trên
Debian, Ubuntu và Fedora, package cũ được gỡ trong cùng lần cài, nên cài lỗi thì bản cũ vẫn còn. Trên openSUSE
và Arch, lệnh dừng và in lệnh gỡ package kia; gỡ xong thì chạy lại lệnh cài.

Từ fcitx5 sang IBus: bản IBus chép kiểu gõ, gõ tắt, bảng phím và từ điển tùy chỉnh ở lần chạy đầu, lệnh cài
thêm “Tiếng Việt (Ngó Sen)” vào nguồn nhập của GNOME. Từ IBus sang fcitx5: cài đặt không tự chép sang, hãy sao
lưu trong cửa sổ cài đặt của bản IBus rồi khôi phục trong bản fcitx5. Sau khi chuyển, đăng xuất rồi đăng nhập
lại.

Xem thêm ở [README của bản IBus](https://github.com/ngosen/ibus-ngosen#readme).

</details>

<a id="trinh-quan-ly-goi"></a>
<a id="cập-nhật-bằng-trình-quản-lý-gói"></a>

### 3. Cài qua trình quản lý gói

Mỗi release đều có trên repo có chữ ký, nên version mới đến qua update của hệ thống (`dnf upgrade`,
`apt upgrade`, `pacman -Syu`, `zypper up`). Repo APT, pacman và zypper dùng chung key có fingerprint
`6D4A 2075 F985 3BE8 F6B6 FE7E 7550 1858 158B 36CD`. COPR trên Fedora dùng key của COPR.

Trên Debian, Ubuntu và các distro dựa trên chúng, lệnh cài một dòng nay tự thêm repo APT sau khi cài.
Nếu đã cài bằng lệnh này trước đây, chạy lại để thêm repo. Fedora, Arch và openSUSE vẫn thêm repo theo
hướng dẫn dưới đây.

Đã cài bằng lệnh một dòng thì chỉ cần thêm repo. Máy chưa có Ngó Sen thì cài gói xong làm theo mục
[Thiết lập sau khi cài đặt](#thiet-lap).

**Fedora (COPR, x86_64 và aarch64):**

```bash
sudo dnf copr enable nguyenphi/ngosen
sudo dnf install fcitx5-ngosen
```

**Debian, Ubuntu, Linux Mint, MX (APT, x86_64 và arm64):**

```bash
sudo curl -fsSL -o /usr/share/keyrings/ngosen.gpg https://ngosen.github.io/ngosen/apt/ngosen.gpg
echo "deb [signed-by=/usr/share/keyrings/ngosen.gpg] https://ngosen.github.io/ngosen/apt $(. /etc/os-release && echo ${UBUNTU_CODENAME:-$VERSION_CODENAME}) main" | sudo tee /etc/apt/sources.list.d/ngosen.list
sudo apt update
sudo apt install fcitx5-ngosen
```

> [!NOTE]
> Kali: thay phần `$(. /etc/os-release && echo ${UBUNTU_CODENAME:-$VERSION_CODENAME})` bằng `forky`. deepin 23
> và 25: thay bằng `bookworm`. LMDE, Devuan, Parrot: thay bằng bản Debian gốc, `bookworm` hoặc `trixie` (xem
> `/etc/debian_version`: 12 là `bookworm`, 13 là `trixie`).

**Arch, CachyOS, EndeavourOS (pacman, x86_64):**

```bash
curl -fsSL https://ngosen.github.io/ngosen/arch/ngosen.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key 6D4A2075F9853BE8F6B6FE7E75501858158B36CD
printf '\n[ngosen]\nServer = https://ngosen.github.io/ngosen/arch/$arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu fcitx5-ngosen
```

Hoặc cài từ AUR, tự build trên máy: `yay -S fcitx5-ngosen` (bản IBus: `yay -S ibus-ngosen`).

**openSUSE Tumbleweed (zypper, x86_64):**

```bash
sudo zypper addrepo https://ngosen.github.io/ngosen/opensuse/ngosen.repo
sudo zypper refresh
sudo zypper install fcitx5-ngosen
```

zypper hỏi một lần có tin cậy key không; đối chiếu fingerprint rồi chọn tin cậy.

Bản IBus và bản Wayland (cho niri, Sway, Hyprland) cũng có trong repo APT, pacman và zypper: thay `fcitx5-ngosen` bằng
`ibus-ngosen` hoặc [`wl-ngosen`](https://github.com/ngosen/wl-ngosen) trong lệnh cài.

<a id="goi-cua-distro"></a>

**Gói của distro:** Debian có gói `fcitx5-ngosen` riêng, do Debian build và đưa version mới tới qua
`apt upgrade`; các distro lấy gói từ Debian cũng vậy. apt luôn coi gói của Ngó Sen là mới hơn gói của
distro, kể cả khi số version nhỏ hơn, nên mỗi máy chỉ nên theo một bên:

- Muốn dùng gói của distro: `sudo apt install fcitx5-ngosen`, không thêm repo Ngó Sen và không chạy lệnh
  cài một dòng. Lệnh cài một dòng thay gói của distro bằng gói Ngó Sen (lệnh báo trước rồi mới hỏi).
- Đang dùng gói Ngó Sen, muốn quay về gói của distro: báo apt ưu tiên gói `fcitx5-ngosen` của distro
  (version có `+ds`) rồi cài lại. Từ đó apt theo version của distro. Repo vẫn giữ, nên `ibus-ngosen`
  và `wl-ngosen` vẫn nhận version mới. apt gọi việc này là hạ version vì cách đánh số, dù version của
  distro có thể mới hơn.

```bash
printf '%s\n' 'Package: fcitx5-ngosen' 'Pin: version /\+ds/' 'Pin-Priority: 1001' | sudo tee /etc/apt/preferences.d/ngosen-fcitx5
sudo apt update
sudo apt install --allow-downgrades fcitx5-ngosen
```

Muốn dùng lại gói Ngó Sen thì xoá `/etc/apt/preferences.d/ngosen-fcitx5` rồi chạy `sudo apt upgrade`.

<a id="nixos"></a>

### 4. Cài trên NixOS

Thêm flake vào cấu hình; Nix build từ source trong repo:

```nix
# flake.nix
inputs.ngosen.url = "github:ngosen/ngosen";

# configuration.nix, với inputs truyền qua specialArgs
i18n.inputMethod = {
  enable = true;
  type = "fcitx5";
  fcitx5.addons = [ inputs.ngosen.packages.${pkgs.stdenv.hostPlatform.system}.default ];
};
```

Muốn build từ bản clone trên máy, xem mục NixOS trong [TU-DUNG.md](TU-DUNG.md#nixos).

<a id="cai-bang-tay"></a>

### 5. Cài bằng tay, tự build, bản thử

- Tự thiết lập desktop: thêm `--no-setup` vào lệnh cài
  (`... | bash -s -- --no-setup`).
- Không muốn chạy lệnh tải từ mạng: tải gói ở [Releases](https://github.com/ngosen/ngosen/releases) và cài
  bằng tay.
- Tự build từ source: xem [TU-DUNG.md](TU-DUNG.md).
- Test tính năng chưa có trong release: cài [version thử](https://github.com/ngosen/ngosen/releases/tag/next-build),
  build từ nhánh `next` khi có tính năng cần test:

  ```bash
  curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/next-build/install.sh | NGOSEN_RELEASE_URL=https://github.com/ngosen/ngosen/releases/download/next-build bash
  ```

<a id="thiet-lap"></a>
<a id="thiết-lập-sau-khi-cài-package"></a>

## 🛠️ Thiết lập sau khi cài đặt

Cài từ repo, từ package tải về hoặc dùng `--no-setup` thì chưa thêm Ngó Sen vào danh sách bộ gõ. Làm các
bước sau (hoặc chạy lệnh cài một dòng ở trên để nó làm giúp):

- **Thêm Ngó Sen vào danh sách bộ gõ:** mở “Cấu hình Fcitx 5” (`fcitx5-configtool`), tab bộ gõ, thêm
  “Ngó Sen”. Máy để ngôn ngữ tiếng Việt thì fcitx5 tự thêm ở lần chạy đầu, trừ khi fcitx5 đã có sẵn danh
  sách bộ gõ tiếng Việt của riêng nó (Arch từ fcitx5 5.1.25), hoặc cài gói RPM (Fedora, openSUSE): khi đó vẫn phải
  thêm tay. Nếu thiếu `fcitx5-configtool` hoặc lệnh này không mở được cửa sổ chọn bộ gõ, bạn
  [thêm bằng tay](#them-bang-tay).
- **Khởi động lại bộ gõ** sau mỗi lần cài hoặc cập nhật: chạy `fcitx5 -rd`. Trên KDE Wayland, đăng xuất rồi
  đăng nhập lại thay cho lệnh này.
- **GNOME:** đặt fcitx5 tự chạy khi đăng nhập và nạp biến môi trường, rồi đăng xuất và đăng nhập lại:

  ```sh
  mkdir -p ~/.config/autostart ~/.config/environment.d
  [ -e /etc/xdg/autostart/org.fcitx.Fcitx5.desktop ] || cp /usr/share/applications/org.fcitx.Fcitx5.desktop ~/.config/autostart/
  printf 'GTK_IM_MODULE=fcitx\nQT_IM_MODULE=fcitx\nXMODIFIERS=@im=fcitx\nSDL_IM_MODULE=fcitx\n' > ~/.config/environment.d/90-ngosen.conf
  systemctl --user set-environment GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx SDL_IM_MODULE=fcitx
  ```

  Cài thêm extension [Input Method Panel](https://extensions.gnome.org/extension/261/) rồi đăng xuất,
  đăng nhập lại: không có nó, bảng emoji che lên chữ đang gõ trong app Wayland như Firefox, và thanh
  trên cùng có thể không có icon bộ gõ. Sau khi đăng nhập lại, chạy một lần
  `gnome-extensions enable forward-keys@ngosen.github.io` để bật
  [extension sửa lỗi gõ](#gnome-extension).
- **KDE Plasma (Wayland):** chọn **Fcitx 5** ở *System Settings → Virtual Keyboard*, rồi đăng xuất và đăng
  nhập lại. App X11 chạy qua XWayland (như Minecraft bản cũ) cần thêm
  `echo 'XMODIFIERS=@im=fcitx' > ~/.config/environment.d/90-ngosen.conf` trước khi đăng xuất. WPS Office
  (cả bản Flatpak) thì Ngó Sen tự cho chạy với `QT_IM_MODULE=fcitx` mỗi lần đăng nhập; cài WPS sau Ngó Sen
  thì đăng xuất, đăng nhập lại là gõ được.
- **Xfce, Cinnamon, MATE** (Debian, Ubuntu, Mint): chạy `im-config -n fcitx5`, rồi đăng xuất và đăng nhập lại.
- **Sway, Hyprland, niri:** chạy lệnh cài một dòng từ terminal trong phiên desktop để được thiết lập sẵn.
- **Kiểm tra lại:** sau khi đăng nhập lại, mở cửa sổ cài đặt Ngó Sen (`fcitx5-ngosen-settings`). Lần mở đầu
  tiên nó vào trang **Kiểm tra máy**, nơi liệt kê bước nào còn thiếu và có nút sửa cho nhiều bước.
  Máy không có cửa sổ cài đặt thì chạy `ngosen-check`.

<a id="khong-cua-so-cai-dat"></a>

### Không cài cửa sổ cài đặt (headless, Sway, i3...)

Cửa sổ cài đặt cần Qt hoặc GTK. Không muốn cài chúng thì thêm `--no-settings-window` vào lệnh cài một dòng:

```bash
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --no-settings-window
```

Lệnh vẫn cài các gói giúp app GTK, Qt gõ qua fcitx5, nên máy vẫn có thư viện Qt, GTK; thứ được bỏ là cửa sổ
cài đặt và công cụ cấu hình của fcitx5. Cài từ repo hay AUR mà bỏ các gói gợi ý hay tuỳ chọn thì các bước
thiết lập ở trên thiếu `fcitx5-configtool` (và `im-config` trên Debian, Ubuntu X11); chạy lệnh cài một dòng
với `--no-settings-window` một lần để nó làm các bước đó.

Cài đặt nằm trong `~/.config/fcitx5/conf/ngosen.conf`, gõ tắt trong `ngosen-macro-table.conf` cạnh đó.
[docs/ngosen.conf.example](docs/ngosen.conf.example) liệt kê mọi khoá kèm giá trị mặc định.
`ngosen-check --settings` in từng mục kèm tên trong file và giá trị đang dùng. Sửa file xong thì chạy lệnh
dưới để Ngó Sen đọc lại; không thì lần bật tắt tiếng Việt sau sẽ ghi đè chỗ vừa sửa:

```bash
dbus-send --session --type=method_call --dest=org.fcitx.Fcitx5 /controller org.fcitx.Fcitx.Controller1.ReloadAddonConfig string:ngosen
```

<a id="them-bang-tay"></a>

#### Thêm Ngó Sen vào danh sách bộ gõ bằng tay

Bạn sửa profile bằng tay nếu máy thiếu `fcitx5-configtool` hoặc lệnh này không mở được cửa sổ chọn bộ gõ.
Gói `fcitx5` có sẵn lệnh này. Để mở cửa sổ, lệnh cần một trình chỉnh như `fcitx5-config-qt` hoặc
`kde-config-fcitx5` trên KDE.

Mở `~/.config/fcitx5/profile` (hoặc `$XDG_CONFIG_HOME/fcitx5/profile` nếu phiên đăng nhập đặt biến đó). fcitx5
ghi lại profile khi thoát, nên bạn chạy các lệnh sau và đợi fcitx5 thoát hẳn rồi mới sửa.

```sh
pkill -x fcitx5
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/fcitx5"
```

Nếu chưa có profile hoặc profile chỉ có một bàn phím (`Name=keyboard-us` chẳng hạn) và không có bộ gõ khác,
dùng mẫu sau cho cả tệp. Điền layout bạn đang dùng vào `Default Layout` (`keyboard-fr` thì điền `fr`), nếu
không fcitx5 sẽ đổi layout của máy.

Ngó Sen tự chuyển Anh/Việt. Nếu bạn thêm Ngó Sen cạnh bàn phím sẵn có, Ngó Sen sẽ coi máy là bản nâng cấp và
có thể đổi phím chuyển Anh/Việt.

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

Nếu profile có bộ gõ khác như Mozc hoặc có hai bàn phím, lấy tên đầu tiên trong `[GroupOrder]`. Tìm
`[Groups/G]` có `Name=` trùng tên đó (thường là `[Groups/0]`). Nếu group đó chưa có `Name=ngosen`, thêm
`[Groups/G/Items/N]` với `Name=ngosen` và để trống `Layout=`. `N` là số mục kế tiếp trong group.
Đặt `DefaultIM=ngosen` trong chính `[Groups/G]` đó.
Nếu `ngosen` đã đứng đầu group, bạn giữ nguyên `DefaultIM` vì fcitx5 dành mục đầu cho lúc tắt bộ gõ.

Bật lại bằng `fcitx5 -d`. Trên KDE Wayland, đăng xuất rồi đăng nhập lại. Nếu bạn vừa thêm Ngó Sen vào group
có sẵn, fcitx5 khởi động ở bộ gõ đầu group.

Bấm vào một terminal dùng fcitx5 rồi chạy `fcitx5-remote -n`. Lệnh in tên bộ gõ đang dùng (`ngosen` là
Ngó Sen). Cách này dùng được cả khi bạn không có khay để xem biểu tượng bộ gõ.

Nếu tên bộ gõ chưa là `ngosen`, bấm phím bật của fcitx5 (mặc định `Ctrl+Space`). fcitx5 sẽ chuyển sang
Ngó Sen vì bạn đã đặt `DefaultIM=ngosen`. Nếu đang là `ngosen` thì đừng bấm, vì phím đó sẽ chuyển về bàn phím.

Chạy `ngosen-check --settings` để xem phím chuyển Anh/Việt ở khoá `ToggleKey`. Cài mới dùng `Ctrl+Shift`.

Nếu chưa gõ ra tiếng Việt, chạy `ngosen-check`. Lệnh này báo bước thiết lập còn thiếu, chẳng hạn app chưa được
đặt biến môi trường để dùng fcitx5. Rồi bấm thử phím chuyển Anh/Việt vì Ngó Sen có thể đang ở tiếng Anh.
Nếu `Name=ngosen` biến mất khỏi profile sau khi fcitx5 thoát hoặc log báo lỗi nạp `ngosen`, fcitx5 không nạp
được addon. Chạy `fcitx5 -r` trong terminal để xem log. Trên KDE Wayland, xem log phiên đăng nhập, chẳng hạn
bằng `journalctl --user -b`. Lỗi thường do cài vào prefix khác `/usr` hoặc sai thư mục lib. Xem bước dựng
trong [TU-DUNG.md](TU-DUNG.md).

<a id="khac-phuc-su-co"></a>
<a id="lỗi-thường-gặp"></a>

## 🔍 Khắc phục sự cố thường gặp

<a id="gnome-extension"></a>
<a id="gnome-extension-sửa-lỗi-gõ"></a>
<a id="ubuntu-2604-extension-sửa-lỗi-gõ"></a>
<a id="gnome-mất-phím-hoặc-không-nhớ-chế-độ-gõ-theo-app"></a>

### GNOME: extension sửa lỗi gõ

Gói có kèm extension `forward-keys@ngosen.github.io` cho GNOME 46 đến 51. Trong lúc đang gõ, extension báo cho
Ngó Sen biết khi có nút chuột được bấm, vì app trên Wayland không báo cú bấm cho bộ gõ. Nhờ vậy chế độ Gõ Sen bắt
đầu chữ mới ngay sau cú bấm, không sửa nhầm chữ trước đó. Extension còn báo tên app đang dùng để Ngó Sen nhớ chế
độ gõ theo từng app, kể cả app không có tệp `.desktop`. Trên GNOME 50.0–50.3, extension đưa tới app những phím
mà GNOME làm mất ([báo lỗi trên Launchpad](https://bugs.launchpad.net/ubuntu/+source/mutter/+bug/2169784)).

Không bật extension thì vẫn gõ được. Khi tắt, Ngó Sen lấy tên app từ gói `xdg-desktop-portal-gnome` nếu máy có,
trừ app không có tệp `.desktop`. Trang "Kiểm tra máy" báo khi portal chưa cho Ngó Sen biết tên app và gợi ý
bật extension. Trên GNOME 46 đến 51 (Wayland), trang này cũng gợi ý bật extension khi nó đang tắt, để Gõ Sen
biết lúc bấm chuột. Trong lúc extension tắt, Firefox và các bản dựa trên Firefox mặc định gõ kiểu Gạch chân
thay vì Gõ Sen, vì Firefox báo cú bấm chuột quá muộn; chọn lại Gõ Sen trong menu chế độ thì Ngó Sen nhớ lựa chọn
đó cho Firefox.

Lệnh cài một dòng tự bật extension trên GNOME 46 đến 51. Ai đã tự tắt extension thì lệnh cài để nguyên, trừ
GNOME 50.0–50.3, nơi thiếu extension là mất phím. Cài từ repo hay package tải về thì đăng xuất, đăng nhập lại
rồi chạy một lần

```bash
gnome-extensions enable forward-keys@ngosen.github.io
```

### Preedit mất chữ khi bấm chuột

Ở chế độ Preedit, chữ đang gõ dở (còn gạch chân) mất khi bấm chuột, ở những app nối với fcitx5 qua IBus:
Chrome, Chromium và app Electron trên GNOME Wayland, và app GTK dùng module ibus trên X11 (ví dụ xed và GNOME
Text Editor trên Linux Mint 22). Lỗi ở fcitx5 5.1.19 trở về trước, đã sửa ở 5.1.20
([báo lỗi trên Launchpad](https://bugs.launchpad.net/ubuntu/+source/fcitx5/+bug/2172006)). Trong lúc distro
chưa có bản mới, dùng chế độ **Gõ Sen**, hoặc gõ xong chữ bằng phím cách rồi mới bấm chuột.

### Thanh địa chỉ Firefox không gợi ý khi chữ còn gạch chân

Mặc định, ở chế độ Preedit, thanh địa chỉ Firefox chỉ hiện gợi ý khi chữ đã hết gạch chân, chẳng hạn sau phím cách.
Muốn gợi ý hiện ngay lúc đang gõ, mở `about:config`, tìm `browser.urlbar.keepPanelOpenDuringImeComposition` và đặt thành
`true`. Chế độ **Gõ Sen** đưa chữ thẳng vào ô nên không cần đổi. Ngó Sen đã
[đề nghị Mozilla bật sẵn](https://bugzilla.mozilla.org/show_bug.cgi?id=1680801#c1) cho bản Firefox tiếng Việt.

### LibreOffice trên KDE Wayland lặp chữ khi bấm chuột

Ở chế độ Preedit trên KDE Plasma Wayland, đang có chữ gạch chân mà bấm chuột trong LibreOffice Writer hay Calc
thì chữ đó hiện hai lần (gõ "tiếng", bấm chuột, gõ `a` ra "tiếngtiếnga"). LibreOffice tự đưa chữ gạch chân vào
văn bản mà không báo cho bộ gõ; bộ gõ tiếng Trung cũng bị. Dùng chế độ **Gõ Sen**, gõ xong chữ bằng phím cách
rồi mới bấm chuột, hoặc cho LibreOffice nối với fcitx5 qua module Qt (cần gói fcitx5 cho Qt 6, như
`fcitx5-frontend-qt6` trên Debian/Ubuntu hay `fcitx5-qt6` trên Fedora):

```bash
for app in writer calc; do
  cp /usr/share/applications/libreoffice-$app.desktop ~/.local/share/applications/
  sed -i 's|^Exec=libreoffice|Exec=env QT_IM_MODULE=fcitx libreoffice|' \
    ~/.local/share/applications/libreoffice-$app.desktop
done
```

Tắt hẳn LibreOffice rồi mở lại từ menu. Các cửa sổ LibreOffice dùng chung một tiến trình, nên app mở đầu tiên
quyết định cho cả phiên; Impress chưa được thử. Muốn bỏ cách này thì xoá hai file
`~/.local/share/applications/libreoffice-writer.desktop` và `libreoffice-calc.desktop` cùng thư mục.

### VS Code trên Ubuntu

Nên dùng gói `.deb` từ [trang của Microsoft](https://code.visualstudio.com/download) hoặc
[Flatpak](https://flathub.org/apps/com.visualstudio.code), gõ được ngay. Bản snap gõ ra Telex thô (`tieengs`);
nếu buộc phải dùng snap, cho nó đi qua XIM:

```bash
cp /var/lib/snapd/desktop/applications/code_code.desktop ~/.local/share/applications/
sed -i 's|^Exec=/snap/bin/code|Exec=env GTK_IM_MODULE=xim XMODIFIERS=@im=fcitx /snap/bin/code|' \
  ~/.local/share/applications/code_code.desktop
```

Tắt hẳn VS Code rồi mở lại từ menu. Qua XIM, khoảng một câu trong mười có một chữ sai dấu. Muốn bỏ cách này
thì xoá file `~/.local/share/applications/code_code.desktop`.

### Gặp lỗi khác

Báo ở [Issues](https://github.com/ngosen/ngosen/issues). Không có tài khoản GitHub thì nhắn trang
[Facebook](https://www.facebook.com/profile.php?id=61595753582618): trong cửa sổ cài đặt, vào trang
“Kiểm tra máy”, bấm “Nhắn qua Facebook…” để chép sẵn thông tin máy rồi dán vào tin nhắn.

Nhờ AI tìm lỗi thì gửi nó câu này kèm mô tả lỗi: “Đọc https://github.com/ngosen/ngosen/blob/main/docs/ai-help.md
rồi giúp tôi sửa lỗi gõ Ngó Sen”. Trang đó dặn AI chỉ chẩn đoán, để bạn tự bấm nút sửa, và nhắc bạn đọc kỹ thông
tin trước khi dán cho AI. Muốn hỏi AI cách dùng Ngó Sen, chẳng hạn menu phím `` ` ``, hãy đưa nó link
https://github.com/ngosen/ngosen/blob/main/docs/ai-guide.md.

<a id="go-cai-dat"></a>

## 🗑️ Gỡ cài đặt

Lệnh hỏi lại rồi mới gỡ, và trả lại thiết lập desktop mà lệnh cài đã đổi:

```bash
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --uninstall
```

Hoặc gỡ bằng trình quản lý gói rồi chạy `fcitx5 -rd`:

```bash
sudo dnf remove fcitx5-ngosen       # Fedora
sudo apt remove fcitx5-ngosen       # Ubuntu, Debian
sudo pacman -R fcitx5-ngosen        # Arch, CachyOS
sudo zypper remove fcitx5-ngosen    # openSUSE
```

Cấu hình được giữ lại để lần cài sau dùng tiếp: các file `ngosen*.conf` trong `~/.config/fcitx5/conf/` (và
`lotus*.conf` nếu từng dùng version trước 1.1.0). Muốn dọn sạch thì xoá các file đó.

<details>
<summary>Gỡ trên từng desktop</summary>

- **GNOME:** fcitx5 thôi tự chạy khi đăng nhập, app dùng lại IBus, tắt extension sửa lỗi gõ và gỡ Input Method
  Panel nếu lệnh cài đã thêm. Đăng xuất rồi đăng nhập lại. fcitx5 vẫn còn; muốn gỡ luôn thì chạy
  `sudo apt autoremove` (Ubuntu, Debian).
- **Xfce, Cinnamon, MATE:** trả bộ gõ về mặc định của máy; gỡ hẳn fcitx5 bằng `sudo apt remove fcitx5`.
- **KDE:** giữ fcitx5 làm bàn phím ảo vì có thể đang dùng cho bộ gõ khác; muốn bỏ thì chọn None ở System
  Settings → Virtual Keyboard.
- **Sway, Hyprland, niri:** bỏ dòng đã dán vào config, rồi đăng xuất và đăng nhập lại.

</details>

<a id="nguon-goc"></a>

## 🏛️ Nguồn gốc & ghi công

- Dựa trên mã của [fcitx5-lotus](https://github.com/LotusInputMethod/fcitx5-lotus) và
  [VMK](https://github.com/thanhpy2009/VMK), giấy phép **GPL-3.0-or-later**.
- Lõi biến `tieengs` thành `tiếng` là bản Rust [bamboo-core](https://github.com/bamboo-vi/bamboo-core) của
  [@nguyen10t2](https://github.com/nguyen10t2), port từ bản Go
  [bamboo-core](https://github.com/BambooEngine/bamboo-core) của [@t1ld3x](https://github.com/t1ld3x)
  (giấy phép **MIT**). Mọi gói Ngó Sen, kể cả Debian 12, đều dùng bản Rust.
- Danh sách từ tiếng Anh trong lõi lấy từ [SCOWL](https://wordlist.aspell.net) của Kevin Atkinson.
- Bảng của Đoán dấu là số đếm cụm chữ (không chứa câu nào) do [Tim Sen](https://github.com/ngosen/timsen)
  đếm trên Wikipedia tiếng Việt (CC BY-SA 4.0) và FineWeb-2 (ODC-By 1.0); bảng theo giấy phép **CC BY-SA 4.0**.
- Issue và pull request trước ngày 10/10/2026 nằm ở repo lưu trữ
  [ngosen/ngosen-fork-archive](https://github.com/ngosen/ngosen-fork-archive).

### Lấy mã hay ý tưởng từ Ngó Sen

- Chép hay sửa mã của Ngó Sen thì giữ giấy phép **GPL-3.0-or-later** và ghi nguồn, kể cả khi nhờ AI đọc mã
  rồi viết lại.
- Đưa cách làm của Ngó Sen sang bộ gõ khác (cách xoá chữ trong từng loại app, cách nhận ra ô địa chỉ trình
  duyệt…), kể cả khi chỉ lấy ý tưởng, thì ghi nguồn kèm link tới repo này trong README hoặc ghi chú phát hành.

<a id="english"></a>

## English

Ngó Sen is a Vietnamese input method for fcitx5. The maintainer only **vibecodes** this project: an AI coding
agent writes the code, then the maintainer measures and uses it daily. It is licensed under GPL-3.0-or-later.

Ngó Sen has two typing modes, Gõ Sen (for fast typing, browsers and Electron apps) and Preedit, and uses the
Rust [bamboo-core](https://github.com/bamboo-vi/bamboo-core) by [@nguyen10t2](https://github.com/nguyen10t2),
ported from the original Go [bamboo-core](https://github.com/BambooEngine/bamboo-core) by
[@t1ld3x](https://github.com/t1ld3x). Both projects are MIT licensed. The core's English word list comes from
[SCOWL](https://wordlist.aspell.net) by Kevin Atkinson. The table behind Đoán dấu holds word-sequence counts
made by [Tim Sen](https://github.com/ngosen/timsen) from Vietnamese Wikipedia and FineWeb-2, licensed CC BY-SA 4.0.

It includes Cứu chữ to retype what was typed before switching to Vietnamese, and Cứu dấu to change the tone
mark of a selected word. A convert hotkey turns selected TCVN3 or VNI text into the chosen charset, Unicode by default.
[The IBus version](https://github.com/ngosen/ibus-ngosen) shares the same typing core and has almost
all the same features; new features reach it a little later. If you reuse Ngó Sen's code, keep the GPL and its notices, including when
an AI tool rewrites it. If you port its approaches to another input method, credit this repository with a link.
The rest of this page is in Vietnamese.

<a id="luot-sao"></a>

## ⭐ Lượt sao

<a href="https://www.star-history.com/#ngosen/ngosen&amp;Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=ngosen/ngosen&amp;type=Date&amp;theme=dark">
    <img alt="Biểu đồ lượt sao GitHub của Ngó Sen theo thời gian" src="https://api.star-history.com/svg?repos=ngosen/ngosen&amp;type=Date" width="600">
  </picture>
</a>
