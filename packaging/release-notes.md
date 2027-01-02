Version 1.23.7 phát hành ngày 02/01/2027. Trong Chrome trên GNOME, chữ đang gõ không còn mất dấu trong các ô tự vẽ lại sau mỗi phím.

- Cuối trang **Theo từng app** có lại ba công tắc **Hiển thị Teencode**, **Hiển thị Vim mode** và **Hiển thị Ký hiệu LaTeX**. Các công tắc mặc định tắt. Bật công tắc nào thì menu `` ` `` có thêm mục đó trong mọi app. (#1831)
- Với **Gõ Sen** trong Chrome trên GNOME, gõ ngay vào ô có sẵn con trỏ sau khi mở trang từ thanh địa chỉ, như Claude, không còn làm chữ nháy ở mỗi lần bỏ dấu. Ô tự vẽ lại cũng không còn làm `tieengs` ra `tiêngs`. (#1827, #1828)
- Với **Gõ Sen** trong Firefox trên GNOME, nếu bạn cài gói bằng tay và chưa thiết lập sau khi cài, bỏ dấu không còn làm chữ nháy và gõ nhanh giữa câu không còn sai chữ. (#1822)
- Với **Gõ Sen** trong Konsole và kitty trên GNOME, bỏ dấu không còn làm chữ nháy. Bấm Backspace ngay sau khi Ngó Sen sửa một chữ để lấy lại chữ đã gõ. (#1823)
- Bản IBus (từ version 1.16.1), khi bật **Đoán dấu** hoặc **Sửa lỗi gõ**, sửa được dấu gõ trễ sau dấu cách, như `nguoif wddi` ra `người đi`. Bấm Backspace ngay sau khi Ngó Sen đổi một chữ để lấy lại chữ đã gõ. (#1830)
- Khi bật **Đoán dấu** hoặc **Sửa lỗi gõ**, gõ nhanh trong Firefox vẫn được sửa chữ và Backspace vẫn lấy lại chữ đã gõ. Bản IBus trong LibreOffice Writer sửa được dấu gõ trễ sau dấu cách cả ở chế độ gạch chân, và Backspace không còn để thừa dấu cách. (#1833)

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

Test gói 1.23.7-1 bằng cách gõ tự động ở chế độ Gõ Sen trên Ubuntu 26.04 (GNOME 50.1, Wayland, bật extension).

**Đúng**

- Mỗi nơi 21 câu Telex ở nhịp thường và nhịp rất nhanh: Firefox, thanh địa chỉ Firefox, Chrome, GNOME Text Editor, LibreOffice Writer, Ptyxis và Konsole.
- Khi bật **Đoán dấu** và **Sửa lỗi gõ**, sửa chữ rồi bấm Backspace để lấy lại chữ đã gõ, trong Kate và thanh địa chỉ của Firefox, Chrome: 47/48 câu. Một câu trong Kate gõ ở nhịp nhanh không được sửa và giữ nguyên chữ đã gõ.

**Lỗi còn lại**

- Trong ô soạn thảo Froala (loại ô viết bài của voz.vn) trên Chrome, gõ rất nhanh (khoảng 45 phím mỗi giây) thì nhiều câu bị sai chữ: 22/30 câu, bằng với 1.23.6. Gõ ở nhịp thường đúng 10/10.
- Nếu tự bật **Vim mode** cho terminal, rồi tắt và bật lại tiếng Việt ngay trong Vim, lệnh gõ sau đó có thể bị ghép dấu cho tới khi bấm Esc.
- Khi xem `git log`, menu có thể ghi tên `git` thay vì `less`. Chương trình chạy qua SSH thì Ngó Sen không nhận ra.
- Ở chế độ Preedit, nếu đã tắt tiếng Việt cho một chương trình, chữ đầu tiên sau khi chuyển tab terminal có thể không có dấu.
- Trên GNOME, nếu vừa gõ ở app khác rồi sang kitty và gõ rất nhanh (khoảng 16 phím mỗi giây), xoá lùi về chữ trước để sửa dấu có thể ra `bàns`.
- Khi vừa mở cửa sổ kitty trên KDE, có thể chưa sửa tiếp được chữ đầu tiên.
- Thanh địa chỉ Chrome và Brave trên GNOME đôi lúc thiếu chữ khoảng 0,1–0,2 giây, như ở version trước.
- Trong Nautilus, nếu gõ dấu khi thanh địa chỉ đang hiện gợi ý, có thể bị thừa chữ, như gõ `ar` ra `aả`. Lỗi này có từ version trước.

Các lỗi trên, trừ Froala, là từ version trước và chưa gõ lại ở version này. Chưa gõ thử gói này trên Facebook, kitty, X11, KDE, niri, GNOME 50.4 trở lên, các distro khác và máy ARM.
