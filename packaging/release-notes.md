Version 1.23.1 phát hành ngày 27/12/2026. Bản này chủ yếu sửa lỗi gõ tắt trên trang web.

- Mẫu gõ tắt nhiều dòng nay ra đủ dòng sau chữ đã có trong ô chat Messenger và các trang dùng cùng khung soạn (Lexical). Lỗi này vẫn còn trên Chrome chạy X11. Trong ô soạn thảo trên Firefox, mẫu nay xuống dòng đúng (#1706).
- Trong Tiptap và Quill trên Chrome, chữ gõ ngay sau mẫu nhiều dòng nay hiện đúng chỗ (#1706).
- Từ gõ tắt như `#dc` nay bung được ngay đầu ô vừa bấm vào hoặc sau khi xoá hết một từ (#1705).
- Từ gõ tắt như `#dc` nay bung được trong Google Docs trên Chrome chạy Wayland (#1708).
- Với Telex, thêm một `e` để bỏ dấu mũ trong từ tiếng Anh nay cho kết quả đúng. Gõ `keeep` ra `keep`, trước đây ra `kêep` (#1709).
- Trên NixOS, lệnh cài hoặc gỡ nay chỉ tới mục NixOS trong README, nơi có hướng dẫn tải bản build sẵn (#1704).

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

Gói của version 1.23.1-1 đang được gõ thử.
