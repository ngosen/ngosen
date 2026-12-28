Version 1.23.2 phát hành ngày 28/12/2026. Bản này sửa lỗi gõ tiếng Việt và gõ tắt.

- Trên X11, **Gõ Sen** nay sửa tiếp được chữ trước khi lỡ gõ thêm rồi xoá lùi trong các app không cho bộ gõ đọc chữ, như Teams, VS Code và Sublime Text. Gõ `banf b`, xoá hai lần, gõ `s` ra `bán`, trước đây ra `bàns` (#1729).
- Gõ Sen gõ đúng trong Ghostty khi Ghostty nối thẳng với fcitx5 (`GTK_IM_MODULE=fcitx`) (#1719).
- Trên phiên X11, Gõ Sen gõ đúng dấu trong Minecraft Java. Gõ `trowif` ra `trời`, trước đây ra `trơời` (#1736).
- Đường dẫn gõ trong thanh địa chỉ Nautilus nay giữ nguyên. Gõ `/us` ra `/us`, trước đây ra `/uú` (#1732).
- Nếu trước đây bạn đã bật sửa chữ gõ sai cả trong terminal, bấm Backspace ngay sau khi bị sửa nay trả lại chữ đã gõ. Gõ `odc` ra `doc`, bấm Backspace ra lại `odc`. kitty và Konsole trên GNOME Wayland thì chưa có (#1717).
- Gõ tắt: khi tắt **Tự khôi phục từ gõ sai**, từ gõ tắt có phím dấu như `tysm` nay bung ngay. Tên riêng và chữ tiếng Anh trong nội dung gõ tắt nay giữ nguyên khi bung (#1723, #1725).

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

Version 1.23.2-1 được test bằng cách gõ tự động, dùng Telex ở chế độ Gõ Sen.

**Đúng**

- Trên Linux Mint 22 (Cinnamon, X11), VS Code, Teams và Sublime Text đều sửa tiếp được chữ sau khi xoá lùi. Bấm chuột sang chỗ khác rồi xoá cũng không sửa nhầm chữ.
- Trên Ubuntu 26.04 (GNOME, Wayland), Nautilus giữ nguyên `/us` và `/home/anh`. Chrome 159 bung đúng `tysm` khi tắt **Tự khôi phục từ gõ sai**.
- Trong GNOME Terminal (Mint) và Ptyxis (Ubuntu), chữ vừa bị sửa trả lại đúng khi bấm Backspace.

**Lỗi còn lại**

- VS Code và Sublime Text trên GNOME Wayland vẫn chưa sửa tiếp được chữ trước sau khi xoá lùi.
- Trong Nautilus, gõ dấu lúc thanh địa chỉ đang gợi ý có thể thừa chữ, như `ar` ra `aả`. Sau đó Nautilus chỉ hiện ký tự theo phím bấm cho đến khi fcitx5 chạy lại. Lỗi này có từ bản trước.

Minecraft Java mới được test bằng một ô gõ chữ dùng cùng thư viện cửa sổ (GLFW), chưa test trong game thật. Ghostty mới được test trên Sway bằng bản dựng riêng của lần sửa đó, chưa test lại trên version này. Chưa test rusty-teams, KDE, màn hình cảm ứng, các distro khác và máy ARM.
