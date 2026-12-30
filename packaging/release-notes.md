Version 1.23.4 phát hành ngày 31/12/2026. Bản này sửa lỗi gõ, nhất là trên GNOME và trong terminal.

- **Gõ Sen** trong thanh địa chỉ Chrome, Brave trên GNOME: bỏ dấu nay phần lớn hiện ngay. Trước đây lần nào chữ cũng bị thiếu một thoáng (#1792).
- Trong terminal và các app không báo chữ cho bộ gõ, quay lại từ bằng Backspace rồi gõ số nay giữ nguyên dấu: từ `việt` gõ tiếp `2026` ra `việt2026` (#1784, #1788).
- Trên GNOME, gõ nhầm dấu rồi bấm Backspace trong kitty, Konsole không còn thừa chữ như `duơcfđược`. Sublime Text cài bằng Snap hoặc Flatpak nay sửa tiếp được chữ trước sau khi xoá lùi (#1783, #1779).
- Telex: gõ đúp phím dấu trong từ tiếng Anh ra đúng từ thường dùng, như `casse` ra `case` (#1775).
- Phím chuyển `Ctrl+Shift`: giữ Ctrl rồi bấm Shift nhiều lần để chuyển Anh/Việt qua lại (#1791).
- Tắt được việc tự bỏ phím thừa và thêm space ở **Nâng cao → Sửa chữ → Tự bỏ phím thừa và thêm space** (#1777).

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

Version 1.23.4-1 được test bằng cách gõ tự động ở chế độ Gõ Sen trên Ubuntu 26.04 (GNOME 50.1, Wayland, bật extension).

**Đúng**

- Chrome: thanh địa chỉ và ô nhập trong trang web, giữ Ctrl bấm Shift nhiều lần, bật và tắt **Tự bỏ phím thừa và thêm space**.
- Brave: thanh địa chỉ.
- GNOME Terminal: gõ số sau khi quay lại từ, bằng Telex và VNI.
- kitty, Konsole: gõ nhầm dấu rồi bấm Backspace.

**Lỗi còn lại**

- Thanh địa chỉ Chrome, Brave trên GNOME vẫn có lúc thiếu chữ khoảng 0,1–0,2 giây: khi địa chỉ web gợi ý hiện ngay từ chữ đầu, ngay sau khi bấm Backspace, hoặc khi gõ rất nhanh.
- kitty trên KDE: vừa mở cửa sổ, chữ đầu tiên có thể chưa sửa tiếp được.
- Trong Nautilus, gõ dấu lúc thanh địa chỉ đang gợi ý có thể thừa chữ, như `ar` ra `aả`. Lỗi này có từ bản trước.

Version này chưa gõ thử trên X11, KDE, niri, GNOME 50.4 trở lên, các distro khác và máy ARM.
