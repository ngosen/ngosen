# Tự dựng Ngó Sen từ mã

Cách nhanh hơn là cài gói dựng sẵn, xem mục [Cài](README.md#cài) trong README. Tệp này dành cho ai muốn
tự dựng, hoặc dùng bản phân phối chưa có gói.

Các bước dưới đây cho Arch và CachyOS. Bản phân phối khác thì cài các gói tương ứng, các bước còn lại
giống hệt.

**1. Máy từng tự dựng Ngó Sen 1.0.0 trở về trước:** xoá các tệp mang tên `lotus` mà bản đó cài, vì
`cmake --install` chỉ thêm tệp chứ không xoá. Nếu `pacman -Qo /usr/lib/fcitx5/liblotus.so` báo tệp thuộc
một gói thì bỏ qua bước này, vì các tệp đó của gói đó.

```
sudo rm -f /usr/lib/fcitx5/liblotus.so /usr/share/fcitx5/addon/lotus.conf /usr/share/fcitx5/inputmethod/lotus.conf \
    /usr/bin/fcitx5-lotus-settings
sudo rm -rf /usr/share/fcitx5/lotus /usr/share/fcitx5-lotus
```

Cấu hình cũ trong `~/.config/fcitx5/conf/lotus*.conf` được tự chép sang `ngosen*.conf` ở lần chạy đầu.

**2. Cài công cụ dựng.**

```
sudo pacman -S --needed cmake extra-cmake-modules gcc rust git python make pkgconf fcitx5 hicolor-icon-theme python-dbus librsvg libxcb
```

`python-dbus` cần lúc chạy `ngosen-check`, `ngosen-toggle` và cửa sổ cài đặt.

Build Ngó Sen không cần Qt hay GTK. Khi cài, tệp Python của cửa sổ cài đặt chỉ được chép vào `/usr/share`.
Thiếu thư viện giao diện, bạn vẫn gõ được và vẫn chạy được `ngosen-check`. Lúc đó, `fcitx5-ngosen-settings`
chỉ báo đường dẫn tới file config.

Cửa sổ cài đặt và module để gõ trong app là hai phần riêng. App cần các module `fcitx5-gtk`, `fcitx5-qt`
và biến môi trường tuỳ desktop. Bạn xem mục [Thiết lập sau khi cài đặt](README.md#thiet-lap)
để biết từng desktop cần gì.

Muốn mở cửa sổ cài đặt thì chạy một trong hai lệnh dưới đây.

```bash
# Qt
sudo pacman -S --needed python-qtpy python-pyqt6 qt6-svg

# GTK (mở trên GNOME, Cinnamon và Xfce)
sudo pacman -S --needed python-gobject libadwaita
```

Trên Gentoo, các gói tương ứng là:

```bash
sudo emerge --ask --noreplace dev-build/cmake kde-frameworks/extra-cmake-modules dev-lang/rust dev-vcs/git \
    app-i18n/fcitx app-i18n/fcitx-gtk app-i18n/fcitx-qt \
    x11-themes/hicolor-icon-theme dev-python/dbus-python gnome-base/librsvg x11-libs/libxcb

# Cửa sổ chọn bộ gõ
sudo emerge --ask --noreplace app-i18n/fcitx-configtool

# Qt
sudo emerge --ask --noreplace dev-python/qtpy dev-python/pyqt6 dev-qt/qtsvg:6

# GTK
sudo emerge --ask --noreplace dev-python/pygobject gui-libs/libadwaita
```

Dùng Wayland thì `app-i18n/fcitx` cần USE `wayland`. Profile desktop đã bật sẵn; nếu máy bạn tắt nó,
bật lại trong `package.use` trước khi chạy `emerge`. Ngoài amd64, `fcitx-configtool`, `fcitx-gtk` và
`fcitx-qt` có thể chỉ có bản testing, cần thêm vào `package.accept_keywords`.

**3. Tải mã và dựng.** Phải cài vào `/usr`, vì fcitx5 tìm bộ gõ ở đó.

```
git clone -b main https://github.com/ngosen/ngosen.git
cd ngosen
cmake -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR=/usr/lib
cmake --build build -j8
sudo cmake --install build
```

Trên Fedora và openSUSE dùng `-DCMAKE_INSTALL_LIBDIR=lib64` thay cho `/usr/lib`.
Trên Gentoo dùng `-DCMAKE_INSTALL_LIBDIR="$(pkg-config --variable=libdir Fcitx5Core)"`, tức thư mục
fcitx5 tìm addon (`/usr/lib64` trên amd64).
Trên Debian và Ubuntu, bạn bỏ hẳn `-DCMAKE_INSTALL_LIBDIR=...`.
CMake tự chọn thư mục multiarch như `/usr/lib/x86_64-linux-gnu`, nơi fcitx5 tìm addon.
Nếu bạn đã chạy `cmake` với thư mục `build` này, hãy thêm `-U CMAKE_INSTALL_LIBDIR`
để xoá giá trị cũ CMake đã lưu.

**4. Máy từng chạy máy chủ nền của Ngó Sen bản cũ:** tắt nó và xoá các tệp nó để lại, vì
`cmake --install` chỉ thêm tệp chứ không xoá. Máy chưa từng cài thì bỏ qua bước này.

```
sudo systemctl disable --now fcitx5-lotus-server@$(whoami).service
sudo rm -f /usr/bin/fcitx5-lotus-server /usr/lib/systemd/system/fcitx5-lotus-server@.service \
    /usr/lib/udev/rules.d/99-lotus.rules /usr/lib/sysusers.d/lotus.conf /usr/lib/modules-load.d/fcitx5-lotus.conf
sudo userdel uinput_proxy
sudo systemctl daemon-reload
```

**5. Thêm bộ gõ.** Khởi động lại fcitx5 (hoặc đăng xuất rồi đăng nhập lại), mở "Fcitx5 Configuration"
và thêm Ngó Sen. Trên KDE Wayland: System Settings → Virtual Keyboard → chọn "Fcitx 5".

Nếu máy không có `fcitx5-configtool` hoặc lệnh này không mở được cửa sổ chọn bộ gõ, bạn sửa profile
theo mục [Thêm Ngó Sen vào danh sách bộ gõ bằng tay](README.md#them-bang-tay).
Muốn chỉnh cài đặt Ngó Sen trong file config thì xem mục [Không cài cửa sổ cài đặt](README.md#khong-cua-so-cai-dat).

**Cập nhật bản mới về sau:** trong thư mục `ngosen`, chạy `git pull`, lặp lại
bước 3, rồi khởi động lại fcitx5:

```
fcitx5 -rd
```

KDE Wayland: đăng xuất rồi đăng nhập lại, vì KDE tự mở fcitx5 và lệnh trên không thay được.

Bản dựng cũ có cài tệp `/usr/share/fcitx5/default/vi_VN`, và `cmake --install` không xoá nó. Trên Arch,
fcitx5 từ 5.1.25 mang tệp này của riêng nó, nên lệnh cập nhật máy sẽ báo `exists in filesystem`. Khi đó,
nếu `pacman -Qo /usr/share/fcitx5/default/vi_VN` báo không gói nào sở hữu tệp, xoá nó đi
(`sudo rm /usr/share/fcitx5/default/vi_VN`) rồi cập nhật lại (#1120).

## NixOS

Trên NixOS không cài vào `/usr` được, nên các bước ở trên không dùng được. Hãy dựng bằng flake trong
kho:

```
git clone -b main https://github.com/ngosen/ngosen.git
cd ngosen
nix build              # dựng gói và chạy test, kết quả ở ./result
nix flake check        # thêm bài thử nạp bộ gõ vào fcitx5 trên màn hình X ảo
```

Muốn dùng bản vừa dựng thì trỏ input của cấu hình vào thư mục đó, phần còn lại giống mục Cài trong
README, rồi `sudo nixos-rebuild switch`:

```nix
inputs.ngosen.url = "git+file:///home/ten-ban/ngosen";
```

Flake chỉ thấy các tệp git đang theo dõi, nên tệp mới phải `git add` trước khi dựng. Đang sửa mã mà
muốn dựng lại nhanh thì chạy `nix develop` để mở shell có đủ công cụ, rồi dựng và chạy test như mục
Chạy bộ kiểm bên dưới. Khi chạy `cmake` trong shell đó, thêm `-DNGOSEN_PYTHON="$(command -v python3)"` để
các lệnh như `ngosen-check` chạy bằng Python của shell, nơi có sẵn `dbus` và Qt, thay vì `/usr/bin/python3`.

## Chạy bộ kiểm

Bộ kiểm mặc định tắt, bật bằng `-DBUILD_TESTING=ON`:

```
cmake -B build-test -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=ON
cmake --build build-test -j8
unshare -Urn ctest --test-dir build-test
```
