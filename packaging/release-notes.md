Version 1.23.5 phát hành ngày 31/12/2026, sửa hai lỗi gõ.

- Với Telex, gõ `barre.com` trong thanh địa chỉ hoặc tên tệp như `barre.txt` trong terminal nay giữ nguyên cả hai chữ `r`. Bản 1.23.4 làm mất một chữ `r` (#1794).
- Với **Gõ Sen** trên GNOME, sau khi gõ trong app khác như Chrome rồi sang terminal, bạn có thể xoá lùi về chữ trước để sửa tiếp. Gõ `banf b`, xoá hai lần rồi gõ `s` nay ra `bán` (trước đây ra `bàns`) (#1796).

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

Test gói 1.23.5-1 bằng cách gõ tự động ở chế độ Gõ Sen trên Ubuntu 26.04 (GNOME 50.1, Wayland, bật extension).

**Đúng**

- Trong Chrome, gõ `barre.com` ở thanh địa chỉ, gõ câu tiếng Việt ở thanh địa chỉ và ô nhập trên trang, giữ Ctrl rồi bấm Shift nhiều lần. Sau khi gõ trong Chrome, chuyển sang Ptyxis, GNOME Terminal hoặc kitty rồi xoá lùi về chữ trước để sửa dấu. Trong GNOME Terminal, gõ `barre.txt` và gõ số sau khi quay lại từ. Trong kitty và Konsole, gõ nhầm dấu rồi bấm Backspace.

**Lỗi còn lại**

- Trên GNOME, nếu vừa gõ ở app khác rồi sang kitty và gõ rất nhanh (khoảng 16 phím mỗi giây), xoá lùi về chữ trước để sửa dấu vẫn có thể ra `bàns`. Gõ ở nhịp thường (khoảng 11 phím mỗi giây) thì ra đúng.
- Thanh địa chỉ Chrome và Brave trên GNOME đôi lúc thiếu chữ khoảng 0,1–0,2 giây. Có thể gặp khi gợi ý địa chỉ web hiện ngay từ chữ đầu, ngay sau khi bấm Backspace hoặc khi gõ rất nhanh.
- Khi vừa mở cửa sổ kitty trên KDE, có thể chưa sửa tiếp được chữ đầu tiên.
- Trong Nautilus, nếu gõ dấu khi thanh địa chỉ đang hiện gợi ý, có thể bị thừa chữ, như gõ `ar` ra `aả`. Lỗi này có từ version trước.

Chưa gõ thử version này trên X11, KDE, niri, GNOME 50.4 trở lên, các distro khác và máy ARM. Cũng chưa gõ thử trong Brave với version này.
