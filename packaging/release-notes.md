Version 1.23.0 phát hành ngày 27/12/2026. Bạn có thể lưu mẫu tin nhắn nhiều dòng trong gõ tắt, và gõ riêng `is` nay ra `í`.

- Trong **Gõ nhanh**, bấm **Soạn mẫu nhiều dòng…** hoặc dán cả đoạn vào ô **Thay bằng** để lưu mẫu tối đa 2.000 ký tự (#1675, #1677).
- Từ gõ tắt nay bắt đầu được bằng `#` hoặc `;`, như `#dc`, `;tk`, kể cả khi nhập từ tệp hoặc khôi phục bản sao lưu (#1698).
- Với Telex, gõ riêng `is`, `if` nay ra `í`, `ì`, kể cả khi cập nhật từ bản trước; sau từ tiếng Anh như `he is` thì giữ nguyên. Muốn ra tiếng Anh trước như cũ, bật **Ưu tiên từ tiếng Anh trùng phím** trong **Nâng cao** (#1686, #1689, #1694, #1695, #1696).
- Trong terminal, từ gõ tắt có nội dung nhiều dòng giữ nguyên chữ đã gõ, để terminal không chạy từng dòng như lệnh (#1673).
- Chuyển mã hoặc gõ tắt đoạn quá dài không còn làm Chrome trên Wayland tắt đột ngột hay mất chữ (#1671, #1683, #1685, #1688).
- Gõ `didn't`, `isn't`, `off` nay giữ đúng chữ đã gõ (#1672).
- Trên NixOS, máy có thể tải bản build sẵn từ `ngosen.cachix.org` thay vì tự build; cách bật nằm trong [README](https://github.com/ngosen/ngosen#readme), mục NixOS (#1700).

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

Version 1.23.0-1 được test ngày 27/12/2026 bằng các gói do CI build từ PR phát hành #1699. Gói của lần đẩy `4057aaa9` được gõ ở mọi app dưới đây, trừ Konsole và kitty trên Wayland. Hai app đó, phím chuyển mã, nâng cấp và nút ưu tiên tiếng Anh được thử trên gói `b048d4b3`, trước khi sửa lỗi `NAT is enabled` ra `NAT í enabled`. Phần cho NixOS (#1700, #1701) thêm vào sau đó và không đổi cách gõ, nên các gói không được gõ lại.

Test Gõ Sen với Telex bằng cách bấm phím thật cách nhau 70 mili giây, mỗi vòng 20 đến 28 dòng có từ nhiều dấu, từ tiếng Anh trùng phím, gõ tắt nhiều dòng, từ gõ tắt bắt đầu bằng `#` và `;`, và thao tác xoá lùi rồi gõ tiếp.

- Ubuntu 26.04 (GNOME 50 Wayland, fcitx5 5.1.19, gói deb `resolute`): GNOME Text Editor, Firefox, LibreOffice Writer và Ptyxis.
- CachyOS (KDE Plasma 6.7, fcitx5 5.1.23, gói Arch): KWrite, Firefox, kitty và Konsole trên Wayland, cùng KWrite, Firefox và kitty trên X11.
- Khi bật **Ưu tiên từ tiếng Anh trùng phím** (KWrite): `is`, `of`, `if` giữ nguyên.
- Phím chuyển mã trong GNOME Text Editor: chuyển đúng cả đoạn 8.400 ký tự sau Ctrl+A.
- Nâng cấp từ 1.22.0-1: cả hai máy đều giữ nguyên cài đặt, gõ tắt và luật theo app.

Kết quả: từ tiếng Anh trùng phím, `didn't`, `off` và mẫu nhiều dòng ra đúng ở các app trên. Trong terminal, mẫu nhiều dòng và từ gõ tắt có ký hiệu như `;tk` giữ nguyên chữ đã gõ.

Mới ở version này: sau tên người là chữ tiếng Việt đủ dấu, như `Lan is here`, `is` ra `í`. Hay gõ tiếng Anh thì bật **Ưu tiên từ tiếng Anh trùng phím**.

Lỗi còn lại, đều có từ 1.22.0:

- `of` sau một từ tiếng Việt vẫn ra `of`; chỉ ra `ò` khi đứng đầu câu.
- Trong Writer, chữ đầu câu được Writer tự viết hoa thì xoá dấu cách rồi gõ tiếp có lúc không sửa được (`coongj`, xoá lùi, `ws` ra `Cộngws`).
- Trong Firefox trên KDE Wayland, `chổ` đã trả lại bằng Backspace đôi lúc vẫn bị sửa thành `chỗ`.

Chưa test: máy NixOS thật, các desktop khác, Chrome, và đoạn dài trên 4.000 byte trong Chrome với gói này.
