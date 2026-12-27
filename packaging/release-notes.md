Version 1.23.0 phát hành ngày 27/12/2026. Bạn có thể lưu mẫu tin nhắn nhiều dòng trong gõ tắt, và gõ riêng `is` nay ra `í`.

- Trong **Gõ nhanh**, bấm **Soạn mẫu nhiều dòng…** hoặc dán cả đoạn vào ô **Thay bằng** để lưu mẫu tối đa 2.000 ký tự (#1675, #1677).
- Từ gõ tắt nay bắt đầu được bằng `#` hoặc `;`, như `#dc`, `;tk`, kể cả khi nhập từ tệp hoặc khôi phục bản sao lưu (#1698).
- Với Telex, gõ riêng `is`, `of`, `if` nay ra `í`, `ò`, `ì`, kể cả khi cập nhật từ bản trước; sau từ tiếng Anh như `he is` thì giữ nguyên. Muốn ra tiếng Anh trước như cũ, bật **Ưu tiên từ tiếng Anh trùng phím** trong **Nâng cao** (#1686, #1689, #1694, #1695, #1696).
- Trong terminal, từ gõ tắt có nội dung nhiều dòng giữ nguyên chữ đã gõ, để terminal không chạy từng dòng như lệnh (#1673).
- Chuyển mã hoặc gõ tắt đoạn quá dài không còn làm Chrome trên Wayland tắt đột ngột hay mất chữ. Sau Ctrl+A trong app như Text Editor, phím chuyển mã hỏi lại, bấm lần nữa là chuyển (#1671, #1683, #1685, #1688, #1697).
- Gõ `didn't`, `isn't`, `off` nay giữ đúng chữ đã gõ (#1672).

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

Version 1.23.0-1 đang được test, kết quả sẽ ghi ở đây trước khi phát hành.
