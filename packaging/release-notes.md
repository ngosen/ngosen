Version 1.21.0 phát hành ngày 24/12/2026. Version này sửa lỗi gõ nhầm dấu hỏi và dấu ngã, giữ nguyên từ và tên tiếng Anh thường gặp, và sắp lại cửa sổ cài đặt.

- Gõ `chổ` rồi bấm dấu cách sẽ ra `chỗ`, bạn có thể bấm Backspace ngay sau đó để lấy lại chữ đã gõ (#1602).
- Các từ tiếng Anh thường gặp như `is`, `now`, `virus` và tên viết hoa giữa câu như `Mary` được giữ nguyên khi bạn gõ (#1573, #1622).
- Trang **Theo từng app** chuyển sang cột trái, nơi bạn có thể chọn app đang mở để chỉnh riêng Kiểu gõ và Bảng mã (#1589, #1597).
- Cửa sổ cài đặt có chú thích ngắn hơn và có trang **Chữ đã học** riêng để bạn xem, quên, lưu và nhập chữ đã học (#1599, #1610).
- Gõ Sen gõ đúng từ nhiều dấu như `đồng` trong game chạy qua Wine hoặc Proton (#1584).
- Bạn có thể gõ tiếng Việt trong kitty trên X11 (#1608).

Nếu dùng kitty trên X11, bạn cần đăng xuất rồi đăng nhập lại sau khi cập nhật.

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

Version 1.21.0-1 được test ngày 24/12/2026 bằng các gói do CI build từ lần đẩy `b370345d` của PR phát hành #1625, còn lần đẩy sau chỉ thêm ghi chú test này và rút gọn một ví dụ ở trang Có gì mới.

Test Gõ Sen với Telex bằng cách bấm phím thật cách nhau 70 mili giây, mỗi vòng 14 dòng có từ nhiều dấu, chữ nhầm hỏi/ngã, từ và tên tiếng Anh, và thao tác bấm Backspace rồi gõ tiếp.

- Ubuntu 26.04 (GNOME 50 Wayland, fcitx5 5.1.19, gói deb `resolute`): GNOME Text Editor, Firefox, LibreOffice Writer và Ptyxis.
- CachyOS (KDE Plasma, fcitx5 5.1.23, gói Arch): KWrite, Firefox, kitty và Konsole trên Wayland, cùng KWrite, Firefox và kitty trên X11.
- Nâng cấp từ 1.20.2-1: cả hai máy đều giữ nguyên cài đặt, gõ tắt và luật theo app.

Kết quả: không app nào mất chữ hay rối chữ, và kitty trên X11 gõ được tiếng Việt sau khi đăng nhập lại.

Lỗi còn lại:

- Firefox trên KDE Wayland đôi lúc không trả lại chữ đã gõ khi bấm Backspace sau khi sửa hỏi/ngã (6/18 lần khi gõ lặp `ddi choor`, dấu cách, Backspace) và có một lần không sửa `Choor`.
- Phần lớn app chưa sửa chữ nhầm hỏi/ngã ngay trước Enter (`mowf sawnr` rồi Enter ra `mờ sẳn`).
- `this` ở đầu dòng ra `thí` vì `thí` cũng là từ tiếng Việt.

Chưa test với gói này: game chạy qua Wine hoặc Proton, voz.vn, Helium, Naver Whale, Yandex Browser, VNI, version IBus và `install.sh`.

Người giữ dự án dùng Ngó Sen hằng ngày trên Kubuntu 26.04 (KDE Plasma Wayland). Kali và Debian 12 đã được gõ thử ở các version trước (Debian 12 với 1.8.1-1). Fedora 45, Fedora 43 và openSUSE chỉ được build và qua test lúc build, chưa ai gõ thử trên máy thật.

Mọi gói, kể cả Debian 12, nay dùng lõi gõ Rust; lõi Go đã bỏ.
