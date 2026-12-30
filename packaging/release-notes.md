Version 1.23.3 phát hành ngày 29/12/2026. Bản này sửa lỗi gõ tiếng Việt.

- **Gõ Sen** trong terminal, ở dấu nhắc lệnh và khung chat của Claude Code, Codex, nay sửa tiếp được chữ trước sau khi lỡ gõ thêm rồi xoá lùi. Gõ `banf b`, xoá hai lần, gõ `s` ra `bán`. Có trên X11, GNOME Wayland và KDE Plasma 6 Wayland. Trên GNOME 50.0–50.3 và Ubuntu 24.04 cần bật extension. Trên KDE cần đăng nhập lại sau khi cập nhật, và máy có màn hình cảm ứng hoặc bút vẽ thì chưa có. Trong Vim vẫn như cũ (#1754, #1760, #1763).
- Trên GNOME Wayland, **Gõ Sen** trong Sublime Text và VS Code cũng sửa tiếp được chữ trước sau khi xoá lùi (#1746, #1749).
- Khi tắt **Cứu dấu**, xoá lùi về chữ trước rồi gõ phím dấu nay vẫn đổi được dấu. Cảm ơn os-hoanghv đã gửi bản vá (#1766).
- Với Telex và VNI, bấm Backspace ngay sau dấu cách để sửa dấu mà lỡ bỏ nhầm thì nay sửa lại được. Trước đây `được` có thể thành `duơcfj` (#1764, #1767).
- Gõ mật khẩu trong GNOME Terminal trên GNOME Wayland, như khi chạy `sudo`, nay giữ nguyên phím bạn gõ (#1754).
- Khung `Ngó Sen (Telex)` không còn nằm lại trên màn hình. Trên GNOME Wayland có màn hình cảm ứng, chạm sang chỗ khác rồi gõ tiếp không còn sửa nhầm chữ; cần đăng nhập lại sau khi cập nhật (#1757, #1759).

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

Version 1.23.3-1 được test bằng cách gõ tự động ở chế độ Gõ Sen, bằng Telex và VNI.

**Đúng**

- Linux Mint 22 (Cinnamon, X11): GNOME Terminal, VS Code, Teams, và Sublime Text khi tắt **Sửa chữ gõ sai**.
- Ubuntu 26.04 (GNOME, Wayland): GNOME Terminal, Ptyxis, VS Code, và ô mật khẩu trong GNOME Terminal.
- CachyOS (KDE Plasma 6, Wayland): Konsole. Bấm chuột sang chỗ khác rồi xoá lùi cũng không sửa nhầm chữ.

**Lỗi còn lại**

- kitty: vừa mở cửa sổ, chữ đầu tiên có thể chưa sửa tiếp được. Trên GNOME Wayland, gõ nhầm dấu rồi bấm Backspace thật nhanh có thể thừa chữ, như `duơcfđược`; version trước cũng vậy.
- Khi bật **Sửa chữ gõ sai**, chữ bị bỏ nhầm dấu tự về như cũ lúc bấm dấu cách. Nếu xoá lùi rồi bỏ lại dấu lần nữa thì có thể ra `duocfj`. Đã gặp trong Sublime Text.
- Trong Nautilus, gõ dấu lúc thanh địa chỉ đang gợi ý có thể thừa chữ, như `ar` ra `aả`. Lỗi này có từ bản trước.

Chưa test màn hình cảm ứng thật, Sublime Text trên GNOME Wayland với gói của version này, các distro khác và máy ARM.
