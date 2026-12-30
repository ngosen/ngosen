Version 1.23.4 phát hành ngày 31/12/2026. Sửa lỗi gõ, nhất là trên GNOME và trong terminal.

- Khi dùng **Gõ Sen** trong thanh địa chỉ Chrome và Brave trên GNOME, phần lớn chữ có dấu nay hiện ngay. Trước đây lần bỏ dấu nào cũng bị thiếu chữ trong chốc lát (#1792).
- Trong terminal và các app không báo chữ cho bộ gõ, bấm Backspace để quay lại từ rồi gõ số nay vẫn giữ dấu. Ví dụ, quay lại `việt` rồi gõ `2026` sẽ ra `việt2026` (#1784, #1788).
- Trên GNOME, nếu gõ nhầm dấu trong kitty hoặc Konsole, bấm Backspace không còn làm thừa chữ như `duơcfđược`. Trong Sublime Text cài bằng Snap hoặc Flatpak, nay có thể xoá lùi về chữ trước rồi sửa tiếp (#1783, #1779).
- Với Telex, gõ đúp phím dấu trong từ tiếng Anh nay ra đúng từ thường dùng, như gõ `casse` ra `case` (#1775).
- Với phím chuyển `Ctrl+Shift`, bạn có thể giữ Ctrl rồi bấm Shift nhiều lần để chuyển qua lại giữa tiếng Anh và tiếng Việt (#1791).
- Bạn có thể tắt **Tự bỏ phím thừa và thêm space** trong **Nâng cao → Sửa chữ** (#1777).

Danh sách đầy đủ và các version trước nằm trong [CHANGELOG](https://github.com/ngosen/ngosen/blob/main/CHANGELOG.md).

## Cài đặt

Một lệnh cho mọi distro. Lệnh tự chọn đúng gói và hỏi lại trước khi cài:

```
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash
```

Cài lần đầu thì đăng xuất rồi đăng nhập lại, sau đó nhấn rồi thả Ctrl+Shift để chuyển giữa tiếng Anh và tiếng Việt. Đã cài từ trước thì vẫn dùng phím chuyển cũ, thường là Ctrl+Space.

Cập nhật thì chạy lại đúng lệnh đó: fcitx5 tự nạp version mới, gõ được ngay. Trên KDE Wayland thì đăng xuất rồi đăng nhập lại.

Cài lần đầu trên GNOME, hoặc Xfce, Cinnamon, MATE (X11), lệnh hỏi chọn bản fcitx5 (nhấn Enter) hay bản IBus chạy trên IBus có sẵn; hai bản dùng chung lõi gõ nên tính năng như nhau, tính năng mới đến bản IBus chậm hơn một chút. Muốn chọn thẳng bản IBus thì thêm `--ibus`: `curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --ibus`. Xem [README của bản IBus](https://github.com/ngosen/ibus-ngosen#readme).

## Tải gói bằng tay

Chọn file theo distro:

- Fedora 45, 44, 43: `fcitx5-ngosen-*.fc45.x86_64.rpm`, `fcitx5-ngosen-*.fc44.x86_64.rpm`, `fcitx5-ngosen-*.fc43.x86_64.rpm`
- Arch, CachyOS: `fcitx5-ngosen-*-x86_64.pkg.tar.zst`
- openSUSE Tumbleweed: `fcitx5-ngosen-*.opensuse-tumbleweed.x86_64.rpm`
- Ubuntu 26.10, 26.04, 24.04: `…_stonking_amd64.deb`, `…_resolute_amd64.deb`, `…_noble_amd64.deb`
- Debian 13, 12: `…_trixie_amd64.deb`, `…_bookworm_amd64.deb`
- Kali Rolling: `…_forky_amd64.deb`
- Máy ARM 64-bit: file cùng tên với đuôi `_arm64.deb`, hoặc `.aarch64.rpm` cho Fedora

Cài gói bằng tay trên Ubuntu 26.04 thì bật thêm [extension sửa lỗi gõ](https://github.com/ngosen/ngosen#ubuntu-2604-extension-sửa-lỗi-gõ).

Đối chiếu file tải về với `SHA256SUMS`: `sha256sum -c SHA256SUMS --ignore-missing`.

## Đã test những gì

Test version 1.23.4-1 bằng cách gõ tự động ở chế độ Gõ Sen trên Ubuntu 26.04 (GNOME 50.1, Wayland, bật extension).

**Đúng**

- Trong Chrome, test thanh địa chỉ và ô nhập trên trang web, giữ Ctrl rồi bấm Shift nhiều lần, bật và tắt **Tự bỏ phím thừa và thêm space**.
- Thanh địa chỉ Brave.
- Gõ số sau khi quay lại từ trong GNOME Terminal, với cả Telex và VNI.
- Gõ nhầm dấu rồi bấm Backspace trong kitty và Konsole.

**Lỗi còn lại**

- Thanh địa chỉ Chrome và Brave trên GNOME đôi lúc thiếu chữ khoảng 0,1–0,2 giây. Có thể gặp khi gợi ý địa chỉ web hiện ngay từ chữ đầu, ngay sau khi bấm Backspace hoặc khi gõ rất nhanh.
- Khi vừa mở cửa sổ kitty trên KDE, có thể chưa sửa tiếp được chữ đầu tiên.
- Trong Nautilus, nếu gõ dấu khi thanh địa chỉ đang hiện gợi ý, có thể bị thừa chữ, như gõ `ar` ra `aả`. Lỗi này có từ version trước.

Chưa gõ thử version này trên X11, KDE, niri, GNOME 50.4 trở lên, các distro khác và máy ARM.
