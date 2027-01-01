Version 1.23.6 phát hành ngày 01/01/2027. Khi bỏ dấu trên Facebook bằng Chrome trên GNOME, chữ không còn nháy liên tục. Bạn cũng có thể tắt tiếng Việt riêng cho từng chương trình trong terminal.

- Khi dùng **Gõ Sen** trong ô nhập chữ trên các trang như Facebook, mở bằng Chrome trên GNOME, chữ chỉ có thể nháy ở lần bỏ dấu đầu tiên trong ô. (#1798)
- Trong terminal, mở menu `` ` `` rồi bấm `p` để chọn **Tắt tiếng Việt trong nvim**. Tên mục đổi theo chương trình bạn đang gõ. Bạn vẫn gõ được tiếng Việt ở dấu nhắc lệnh và trong các chương trình khác ở cùng cửa sổ. (#1811, #1812, #1816)
- Khi bật **Cả trong terminal, kèm sửa phím gõ nhầm**, tên tệp như `foo.ko` nay giữ nguyên. Trước đây, bộ gõ đổi thành `foo.không`. (#1806)
- Với cùng tuỳ chọn, kiểu gõ VNI nay sửa được lỗi gõ đảo hai chữ cái trong từ có dấu. Gõ `kha1ch hnag2` sẽ ra `khách hàng`. (#1808)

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

Test gói 1.23.6-1 bằng cách gõ tự động ở chế độ Gõ Sen trên Ubuntu 26.04 (GNOME 50.1, Wayland, bật extension).

**Đúng**

- Trong Chrome, viết câu tiếng Việt ở ô tạo bài viết của Facebook: 42/44 lần bỏ dấu không nháy, hai lần còn lại là lần đầu của mỗi lượt gõ. Trong GNOME Terminal, Konsole, kitty và Ptyxis, gõ Telex và VNI khi bật **Cả trong terminal, kèm sửa phím gõ nhầm**. Tắt rồi bật lại tiếng Việt trong Neovim ở bốn terminal đó.

**Lỗi còn lại**

- Nếu tự bật **Vim mode** cho terminal, rồi tắt và bật lại tiếng Việt ngay trong Vim, lệnh gõ sau đó có thể bị ghép dấu cho tới khi bấm Esc.
- Khi xem `git log`, menu có thể ghi tên `git` thay vì `less`. Chương trình chạy qua SSH thì Ngó Sen không nhận ra.
- Ở chế độ Preedit, nếu đã tắt tiếng Việt cho một chương trình, chữ đầu tiên sau khi chuyển tab terminal có thể không có dấu.
- Trên GNOME, nếu vừa gõ ở app khác rồi sang kitty và gõ rất nhanh (khoảng 16 phím mỗi giây), xoá lùi về chữ trước để sửa dấu vẫn có thể ra `bàns`. Gõ ở nhịp thường (khoảng 11 phím mỗi giây) thì ra đúng.
- Khi vừa mở cửa sổ kitty trên KDE, có thể chưa sửa tiếp được chữ đầu tiên.
- Thanh địa chỉ Chrome và Brave trên GNOME đôi lúc thiếu chữ khoảng 0,1–0,2 giây, như ở version trước.
- Trong Nautilus, nếu gõ dấu khi thanh địa chỉ đang hiện gợi ý, có thể bị thừa chữ, như gõ `ar` ra `aả`. Lỗi này có từ version trước.

Chưa gõ thử gói này trên X11, KDE, niri, GNOME 50.4 trở lên, các distro khác và máy ARM.
