<div align="center">

<img src="data/icons/hicolor/scalable/apps/io.github.ngosen.NgoSen.Settings.svg" alt="Logo Ngó Sen" width="128">

# Ngó Sen

**Bộ gõ tiếng Việt cho Linux — mượt mà, tự nhiên như UniKey trên Windows.**

[![Release](https://img.shields.io/github/v/release/ngosen/ngosen?label=version&color=1f6e5c)](https://github.com/ngosen/ngosen/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-1f6e5c)](LICENSE)
[![fcitx5](https://img.shields.io/badge/fcitx5-GNOME%20%C2%B7%20KDE%20%C2%B7%20Xfce%20%C2%B7%20Sway%20%C2%B7%20Hyprland%20%C2%B7%20niri-c9a96e)](#cai-dat)
[![Stars](https://img.shields.io/github/stars/ngosen/ngosen?style=flat&label=stars&color=c9a96e)](#luot-sao)

[Cài đặt](#cai-dat) · [Tính năng](#tinh-nang) · [Khắc phục sự cố](#khac-phuc-su-co) · [Windows](https://github.com/ngosen/wingosen) · [Android](#android) · [CHANGELOG](CHANGELOG.md) · [Báo lỗi](https://github.com/ngosen/ngosen/issues)

</div>

---

Ngó Sen có hai phiên bản dùng chung lõi gõ (tính năng gần như giống hệt nhau):

- **fcitx5 (khuyên dùng):** Chạy tốt trên GNOME, KDE Plasma, Xfce, Sway, Hyprland và niri; nhẹ RAM và luôn nhận tính năng mới sớm nhất.
- **IBus ([ibus-ngosen](https://github.com/ngosen/ibus-ngosen)):** Tích hợp thẳng vào bộ gõ có sẵn của GNOME (và Cinnamon, Xfce, KDE khi dùng IBus). Tính năng mới đến chậm hơn một chút.

> Dùng Windows? Xem bản dành cho Windows tại [wingosen](https://github.com/ngosen/wingosen). Cần bàn phím cho điện thoại? Xem [Ngó Sen cho Android](#android).

Cửa sổ cài đặt tự đổi theo giao diện máy (**GTK** trên GNOME/Cinnamon/Xfce, **Qt** trên KDE và các desktop khác), hỗ trợ sáng/tối, lưu ngay và có nút Hoàn tác.

<table>
  <tr>
    <th>Bản GTK trên GNOME</th>
    <th>Bản Qt trên KDE Plasma</th>
  </tr>
  <tr>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-gtk-dark.png">
        <img alt="Cửa sổ cài đặt Ngó Sen bản GTK, trang Gõ chữ, trên GNOME" src="docs/screenshots/settings-gtk-light.png">
      </picture>
    </td>
    <td>
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/settings-dark.png">
        <img alt="Cửa sổ cài đặt Ngó Sen bản Qt, trang Gõ chữ, trên KDE Plasma" src="docs/screenshots/settings-light.png">
      </picture>
    </td>
  </tr>
</table>

## Mục lục

- [✨ Tính năng nổi bật](#tinh-nang)
- [💡 Nên chọn chế độ gõ nào?](#che-do-go)
- [📦 Cài đặt](#cai-dat)
- [🛠️ Thiết lập sau khi cài](#thiet-lap)
- [🔍 Khắc phục sự cố](#khac-phuc-su-co)
- [🗑️ Gỡ cài đặt](#go-cai-dat)
- [📱 Ngó Sen cho Android](#android)
- [🏛️ Nguồn gốc & ghi công](#nguon-goc)
- [English](#english)
- [⭐ Lượt sao](#luot-sao)

<a id="tinh-nang"></a>

## ✨ Tính năng nổi bật

### 1. Gõ tự nhiên & ít phải sửa lỗi
- **Gõ thẳng không gạch chân (Gõ Sen):** Chữ đi thẳng vào app ngay khi gõ; thanh địa chỉ và ô tìm kiếm hiện gợi ý tức thì.
- **Nhận diện tiếng Anh & lệnh:** Từ không thể thành tiếng Việt hoặc đường dẫn bắt đầu bằng `/` (`/cost`, `cd /usr/share`) sẽ giữ nguyên phím đã gõ (độ chính xác trên 9.974 từ tiếng Anh phổ biến: **94,1%** ngay khi gõ, **97,5%** sau phím Space). Từ tiếng Anh trùng phím với chữ Việt mặc định ra chữ Việt (`is` → `í`, `of` → `ò`), trừ khi đứng sau một từ tiếng Anh (`he is`, `right now`). Muốn ưu tiên tiếng Anh thì bật **Ưu tiên từ tiếng Anh trùng phím** trong **Nâng cao**. Những từ như `door`, `virus` luôn giữ nguyên. Ngay sau một từ tiếng Anh, từ như `this`, `has`, `last` cũng giữ nguyên (`I think this`). Tên viết hoa ở giữa câu như `Mary`, `Luis` cũng giữ nguyên. Muốn giữ từ trùng cách gõ Việt khác thì gõ đúp dấu (`thiss` → `this`, `noww` → `now`).
- **Gõ thừa phím vẫn giữ dấu:** `dduowjcd` + Space → `được`, `coongty` + Space → `công ty`, `nhuwg` + Space → `nhưng`. Bấm `Backspace` ngay sau đó để lấy lại chữ gốc.
- **Phím chuyển Anh/Việt (`Ctrl + Shift`):** Cài mới bật sẵn tiếng Việt, đổi toàn hệ thống cùng lúc. Muốn nhớ riêng từng app, vào **Theo từng app → Phím chuyển áp dụng cho** và chọn **Từng app**.
- **Phím chốt chữ (`Ctrl`):** Bấm rồi thả `Ctrl` để giữ nguyên từ đang gõ, không tự sửa hay bung gõ tắt. Bấm tiếp ở chế độ Gõ Sen để đổi qua lại giữa chữ có dấu và phím gốc (`tieengs` ↔ `tiếng`). Với từ tiếng Anh được giữ nguyên, nhấp một lần là ra chữ Việt cùng phím Telex: `virus` → `víu`.

### 2. Cứu chữ, cứu dấu & chuyển mã
- **Cứu chữ:** Quên bật tiếng Việt và lỡ gõ `tieengs vieetj`? Bấm phím chuyển sang tiếng Việt, chữ tự đổi thành `tiếng việt` (`Tab`/`Esc` để hoàn tác). Không ghi nhớ gì trong ô mật khẩu.
- **Cứu dấu:** Bôi đen từ rồi bấm phím dấu để đổi dấu (`nhanh` + `s` → `nhánh`). Ở chế độ Gõ Sen, chỉ cần bấm chuột ngay sau từ (`nhanh|` + `s`).
- **Chuyển mã nhanh:** Bôi đen chữ bảng mã cũ (TCVN3, VNI…) rồi bấm phím tắt để đổi sang Unicode (hỗ trợ đổi hoa/thường, bỏ dấu). Cấu hình tại trang **Chuyển mã**.

### 3. Thông minh & tiện lợi khi chat, làm việc
- **Menu riêng cho từng app (phím `` ` ``):** Mở ngay cạnh con trỏ để chọn nhanh **Gõ Sen (1)**, **Gạch chân (q)**, **Tắt (e)**, bật **Teencode (t)**, **Vim mode (v)** (cho nvim, Claude Code) hoặc **Ký hiệu LaTeX (l)**. Ba mục bật thêm này ẩn sẵn; muốn dùng thì bật cho app ở trang **Theo từng app**, hoặc chọn mục cần hiện trong menu ở cuối trang đó. Trang này cũng cho phép chọn riêng **Kiểu gõ** và **Bảng mã** cho từng app. Đang gõ trong app nào, chọn **Chỉnh riêng cho app này…** ở menu khay để mở thẳng phần của app đó.
- **Tắt tiếng Việt cho một chương trình trong terminal:** Trong `nvim`, gõ vài phím rồi bấm `` ` `` và chọn **Tắt tiếng Việt trong nvim (p)**. Từ đó `nvim` nhận phím đúng như bạn gõ, còn dấu nhắc lệnh và chương trình khác trong cùng cửa sổ vẫn gõ tiếng Việt. Muốn bật lại, ở `nvim` bấm phím chuyển Anh/Việt rồi chọn **Gõ lại tiếng Việt trong nvim**. Chương trình chạy qua SSH thì Ngó Sen không nhận ra.
- **Chữ viết tắt khi chat (tắt sẵn):** Ở trang **Gõ nhanh**, bấm **Viết tắt chat có sẵn…** để xem từng chữ, bỏ tích chữ không muốn rồi bật, sau đó gõ `ko`, `dc`, `cviec` tự ra `không`, `được`, `công việc`. Không bung trong terminal, ô mật khẩu hay ô địa chỉ. Tắt từng chữ hoặc thêm/nhập file gõ tắt (từ UniKey, EVKey, ibus-bamboo) ở cùng trang.
- **Gõ tắt cả khi đổi sang tiếng Anh:** Đổi sang tiếng Anh bằng phím đổi Anh/Việt thì gõ tắt của bạn vẫn bung (`ko` → `không`), trừ trong terminal và app đặt **Tắt** ở menu `` ` ``. Trình soạn code như VS Code cũng không bung, vì không phân biệt được ô soạn với terminal bên trong nó. Ai đã dùng Ngó Sen từ trước giữ nguyên như cũ.
- **Chọn khi nào gõ tắt bung:** Ở trang **Gõ nhanh**, mỗi từ gõ tắt có mục **Dùng khi** với ba lựa chọn: **Cả hai**, **Gõ tiếng Việt**, **Gõ tiếng Anh**. Đặt `usa` → `United States` thành **Gõ tiếng Anh** để chỉ bung khi tắt tiếng Việt bằng phím đổi Anh/Việt; chữ viết tắt chat có sẵn trùng phím vẫn bung khi gõ tiếng Việt.
- **Kiểu gõ BiAn (Linux):** Gõ ít hơn Telex khoảng một phần ba số phím, nhưng phải học cách gõ mới (`vvtj` → `việt`): xem [bài học từ đầu](https://ngosen.github.io/bian/). Chọn BiAn ở **Gõ chữ → Kiểu gõ** hoặc menu khay, hoặc đặt riêng ở trang **Theo từng app**. Gõ tắt, **Gõ ngắn**, **Đoán dấu**, **Cứu dấu** và sửa lỗi gõ chưa chạy với BiAn. BiAn giữ nguyên các từ tiếng Anh hay gặp khi bấm Space; nếu ra nhầm thì chạm Ctrl ngay sau đó để đổi. Ở dấu nhắc lệnh của bash, zsh và fish, BiAn giữ nguyên lệnh như gõ; muốn gõ tiếng Việt ở đó, chẳng hạn trong `git commit -m`, thì chạm Ctrl rồi gõ tới khi bấm Enter.
- **Gõ ngắn (tắt sẵn, Telex và VNI):** Bật ở trang **Gõ nhanh** để bớt phím: `khoog` → `không`, `zuowcj` → `được`. Gõ đủ chữ vẫn ra đúng; vài từ tiếng Anh đổi theo, như `log` → `long`.
- **Sửa lỗi trượt phím (tắt sẵn khi cài mới, bật ở Gõ chữ → Sửa lỗi gõ):** Tự sửa các lỗi trượt phím (`xem phmi` → `xem phim`, `tôi gõ phmis` → `tôi gõ phím`, `retne` → `trên`). Bấm `Backspace` ngay sau Space để hoàn tác nếu sửa nhầm.
- **Đoán dấu (tắt sẵn):** Bật trong **Nâng cao → Sửa chữ** để gõ không dấu vẫn ra dấu (`toi di hoc` → `toi đi học`). Hỗ trợ danh sách 15.170 tên riêng (Wikidata).
- **Trang "Kiểm tra máy":** Tự rà soát lỗi thiết lập của desktop và có nút sửa nhanh từng lỗi.

<a id="doan-chu-hoc-gi"></a>

<details>
<summary><b>🔒 Chi tiết về việc "Ngó Sen học gì" và quyền riêng tư</b></summary>

Ngó Sen học cục bộ trên máy bạn để đoán dấu/sửa lỗi sát cách viết hơn (bật sẵn, tắt được ở **Gõ chữ → Học**). **Không gửi bất kỳ dữ liệu nào đi đâu.**

- **Học gì:** Các cụm 1–3 từ bạn tự gõ có dấu, chữ bạn bấm Backspace trả lại 2 lần sau khi máy đoán sai, và (khi bật **Sửa lỗi trượt phím**) tên riêng/từ không dấu Ngó Sen chưa biết (hoặc chữ hiếm gặp không ghép thành một âm tiết, như `phuongnam`) mà bạn gõ rồi để yên 2 lần, chỉ chữ dài 2–10 chữ cái a–z. Không học gõ tắt.
- **Không học:** Ô mật khẩu, ô riêng tư, hoặc terminal (trừ khi bạn đã bật **Đoán cả trong terminal** ở version trước). Riêng chữ bạn gõ đè để sửa thì vẫn được học trong terminal khi bật **Cả trong terminal, kèm sửa phím gõ nhầm** ở trang **Gõ nhanh**. Với BiAn, từ bạn nhấp Ctrl để trả lại như gõ cũng được nhớ trong terminal.
- **Nơi lưu:** Dạng văn bản thường (chỉ bạn đọc được) tại `~/.local/share/ngosen/` (`learned-diacritics`, `.recent`, `.corrections`, `.bian-keys`, `my-words`, `kept-chat-shorthand`).
- **Tự phai dần:** Từ không có trong từ điển chuẩn sẽ giảm điểm và tự biến mất nếu bạn lâu không dùng nữa.
- **Toàn quyền kiểm soát:** Trong **Gõ chữ → Học**, bạn có thể xem danh sách, **Quên** từng chữ không có hoặc hiếm gặp trong từ điển chuẩn, **Quên hết…**, thêm **Chữ của tôi** (không bao giờ phai), hoặc sao lưu/khôi phục ra tệp.

</details>

Chi tiết từng phiên bản xem tại [CHANGELOG.md](CHANGELOG.md).

<a id="che-do-go"></a>

## 💡 Nên chọn chế độ gõ nào?

1. **Gõ Sen (khuyên dùng):** Gõ thẳng không gạch chân, tự thích ứng với trình duyệt, terminal, Zalo, LibreOffice.
2. **Gạch chân (Preedit):** Giữ từ đang gõ trong vùng gạch chân trước khi chốt vào app.

> [!TIP]
> Vào cài đặt Ngó Sen → **Nâng cao → Chế độ và bảng mã** → chọn **Gõ Sen**. Kiểu gõ **Telex** được dùng và test hằng ngày (VNI và các kiểu khác vẫn hỗ trợ).

<a id="cai-dat"></a>
<a id="cài"></a>

## 📦 Cài đặt

<a id="cai-tu-dong"></a>

### 1. Cài đặt tự động (khuyên dùng)

Hỗ trợ Fedora, Ubuntu (24.04+), Debian (12+), Kali, deepin, LMDE, Devuan, Parrot, Arch, Artix, CachyOS và openSUSE Tumbleweed (`x86_64`; có thêm `aarch64` cho Fedora, Ubuntu, Debian, Kali).

```bash
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash
```

Lệnh này tự tải gói đúng distro từ [release mới nhất](https://github.com/ngosen/ngosen/releases/latest), kiểm tra mã SHA-256, hỏi xác nhận rồi thiết lập theo desktop bạn đang dùng. **Chạy lại lệnh này để cập nhật** (giữ nguyên cấu hình cũ); riêng gói `-bin` từ AUR thì cập nhật bằng công cụ AUR, ví dụ `yay -Syu`.

> **Mẹo:**
> - Máy không cần cửa sổ cài đặt (headless, Sway, i3…): thêm `-s -- --no-settings-window` vào cuối lệnh.
> - Tự thiết lập desktop: thêm `-s -- --no-setup`.
> - Dùng bản thử từ nhánh `next`: xem tại [Releases (next-build)](https://github.com/ngosen/ngosen/releases/tag/next-build).

<details>
<summary>Lệnh cài tự động làm gì trên từng desktop?</summary>

- **GNOME:** Đặt fcitx5 thay IBus, bật extension sửa lỗi gõ và thêm [Input Method Panel](https://extensions.gnome.org/extension/261/) (để menu hiện đúng chỗ và có icon khay).
- **KDE Plasma (Wayland):** Chọn fcitx5 tại *System Settings → Virtual Keyboard* (tự đặt `QT_IM_MODULE=fcitx` riêng cho WPS Office nếu có).
- **Xfce, Cinnamon, MATE (X11, Debian/Ubuntu):** Dùng `im-config` đặt fcitx5 làm bộ gõ.
- **Sway, Hyprland, niri:** Chạy lệnh từ terminal trong phiên desktop để dùng ngay không cần đăng xuất; lệnh sẽ in ra dòng cần dán vào config để tự chạy ở lần đăng nhập sau.

</details>

<a id="chon-ban"></a>

### 2. Chọn bản fcitx5 hoặc IBus

Khi cài lần đầu trên GNOME (hoặc Xfce, Cinnamon, MATE dùng X11 ở Debian/Ubuntu/Mint), lệnh cài sẽ hỏi chọn bản nào. Muốn chọn thẳng:

```bash
# Bản fcitx5 (khuyên dùng)
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --fcitx5

# Bản IBus
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --ibus
```

<details>
<summary>Khác biệt giữa bản IBus và cách chuyển bản</summary>

- **Khác biệt:** Hai điểm nhỏ chỉ bản fcitx5 có là **Cứu dấu chữ bôi đen ở mọi app** (bản IBus chỉ hỗ trợ app X11) và **Chuyển mã trong LibreOffice**.
- **Chuyển bản:** Hai gói không cài song song được. Khi chuyển từ fcitx5 → IBus, cấu hình gõ tắt/từ điển tự chép sang ở lần chạy đầu. Ngược lại (IBus → fcitx5), hãy sao lưu trong cài đặt IBus trước rồi khôi phục trong fcitx5.
- Xem chi tiết tại [README của ibus-ngosen](https://github.com/ngosen/ibus-ngosen#readme).

</details>

<a id="trinh-quan-ly-goi"></a>
<a id="cập-nhật-bằng-trình-quản-lý-gói"></a>

### 3. Cài qua trình quản lý gói

Mọi repo đều được ký bằng khóa GPG fingerprint: `6D4A 2075 F985 3BE8 F6B6 FE7E 7550 1858 158B 36CD` (Fedora COPR dùng khóa của COPR). Thay `fcitx5-ngosen` bằng `ibus-ngosen` hoặc [`wl-ngosen`](https://github.com/ngosen/wl-ngosen) nếu bạn dùng bản IBus/Wayland.

**Fedora (COPR):**
```bash
sudo dnf copr enable nguyenphi/ngosen
sudo dnf install fcitx5-ngosen
```

**Debian, Ubuntu, Linux Mint, MX (APT):**
```bash
sudo curl -fsSL -o /usr/share/keyrings/ngosen.gpg https://ngosen.github.io/ngosen/apt/ngosen.gpg
echo "deb [signed-by=/usr/share/keyrings/ngosen.gpg] https://ngosen.github.io/ngosen/apt $(. /etc/os-release && echo ${UBUNTU_CODENAME:-$VERSION_CODENAME}) main" | sudo tee /etc/apt/sources.list.d/ngosen.list
sudo apt update && sudo apt install fcitx5-ngosen
```
*(Kali thay phần `$(...)` bằng `forky`; deepin 23/25 bằng `bookworm`; LMDE/Devuan/Parrot bằng `bookworm` hoặc `trixie` tuỳ `/etc/debian_version`.)*

**Arch, CachyOS, EndeavourOS (pacman / AUR):**
```bash
curl -fsSL https://ngosen.github.io/ngosen/arch/ngosen.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key 6D4A2075F9853BE8F6B6FE7E75501858158B36CD
printf '\n[ngosen]\nServer = https://ngosen.github.io/ngosen/arch/$arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu fcitx5-ngosen
```
*(Hoặc qua AUR: `yay -S fcitx5-ngosen-bin` / `yay -S ibus-ngosen-bin` tải gói dựng sẵn; bỏ `-bin` để tự build trên máy. `fcitx5-ngosen-git` / `ibus-ngosen-git` build mã mới nhất trên nhánh `next`, có thể còn lỗi; cập nhật bằng `yay -Syu --devel`.)*

**openSUSE Tumbleweed (zypper):**
```bash
sudo zypper addrepo https://ngosen.github.io/ngosen/opensuse/ngosen.repo
sudo zypper refresh && sudo zypper install fcitx5-ngosen
```

<a id="goi-cua-distro"></a>

<details>
<summary>Dùng gói <code>fcitx5-ngosen</code> riêng của Debian</summary>

Debian có gói `fcitx5-ngosen` riêng (`+ds`). Nếu đang dùng repo Ngó Sen và muốn chuyển về theo gói Debian:
```bash
printf '%s\n' 'Package: fcitx5-ngosen' 'Pin: version /\+ds/' 'Pin-Priority: 1001' | sudo tee /etc/apt/preferences.d/ngosen-fcitx5
sudo apt update && sudo apt install --allow-downgrades fcitx5-ngosen
```
Xoá file `/etc/apt/preferences.d/ngosen-fcitx5` rồi `sudo apt upgrade` nếu muốn quay lại repo Ngó Sen.

</details>

<a id="nixos"></a>
<a id="cai-bang-tay"></a>

### 4. NixOS & Tự build

**NixOS (flake):**
```nix
# flake.nix
inputs.ngosen.url = "github:ngosen/ngosen";

# configuration.nix, nhận inputs qua specialArgs
i18n.inputMethod = {
  enable = true;
  type = "fcitx5";
  fcitx5.addons = [ inputs.ngosen.packages.${pkgs.stdenv.hostPlatform.system}.default ];
};
```

Để máy tải bản build sẵn thay vì tự build mỗi lần cập nhật, thêm vào `configuration.nix`:
```nix
nix.settings = {
  substituters = [ "https://ngosen.cachix.org" ];
  trusted-public-keys = [ "ngosen.cachix.org-1:Jw9PFe+fgcd9L3cXu4CiaN1Vk0ifrrApj+1pXcl/AzU=" ];
};
```
Chạy `sudo nixos-rebuild switch` một lần với phần này trước, rồi mới thêm hoặc cập nhật Ngó Sen. Đừng đặt `inputs.ngosen.inputs.nixpkgs.follows`, vì khi đó máy vẫn phải tự build.

Hướng dẫn tự biên dịch từ mã nguồn (và NixOS local clone) xem tại [TU-DUNG.md](TU-DUNG.md).

<a id="thiet-lap"></a>
<a id="thiết-lập-sau-khi-cài-package"></a>
<a id="khong-cua-so-cai-dat"></a>
<a id="them-bang-tay"></a>

## 🛠️ Thiết lập sau khi cài

*(Chỉ cần làm nếu bạn cài qua trình quản lý gói, tải file rời, hoặc dùng `--no-setup`.)*

1. **Thêm bộ gõ:** Mở `fcitx5-configtool` → tab bộ gõ → thêm **Ngó Sen**. (Không có GUI? Chỉnh file `~/.config/fcitx5/profile` theo [hướng dẫn thêm bằng tay](TU-DUNG.md#them-bang-tay) hoặc chạy `ngosen-check`).
2. **Thiết lập theo desktop:**
   - **GNOME:** Cài [Input Method Panel](https://extensions.gnome.org/extension/261/), chạy khối lệnh dưới rồi đăng xuất/đăng nhập lại và bật extension sửa lỗi gõ (`gnome-extensions enable forward-keys@ngosen.github.io`):
     ```sh
     mkdir -p ~/.config/autostart ~/.config/environment.d
     [ -e /etc/xdg/autostart/org.fcitx.Fcitx5.desktop ] || cp /usr/share/applications/org.fcitx.Fcitx5.desktop ~/.config/autostart/
     printf 'GTK_IM_MODULE=fcitx\nQT_IM_MODULE=fcitx\nXMODIFIERS=@im=fcitx\nSDL_IM_MODULE=fcitx\n' > ~/.config/environment.d/90-ngosen.conf
     systemctl --user set-environment GTK_IM_MODULE=fcitx QT_IM_MODULE=fcitx XMODIFIERS=@im=fcitx SDL_IM_MODULE=fcitx
     ```
   - **KDE Plasma (Wayland):** *System Settings → Virtual Keyboard → Fcitx 5*, rồi đăng xuất/đăng nhập lại. (Nếu cần gõ app XWayland cũ, thêm `echo 'XMODIFIERS=@im=fcitx' > ~/.config/environment.d/90-ngosen.conf`).
   - **Xfce, Cinnamon, MATE (Debian/Ubuntu/Mint):** Chạy `im-config -n fcitx5` rồi đăng xuất/đăng nhập lại.
3. **Khởi động lại bộ gõ:** Chạy `fcitx5 -rd` (trên KDE Wayland hãy đăng xuất/đăng nhập lại).
4. **Kiểm tra:** Mở `fcitx5-ngosen-settings` (trang **Kiểm tra máy**) hoặc chạy `ngosen-check`.

<details>
<summary>Đổi Anh/Việt khi không có ô gõ</summary>

Từ version 1.13, bạn có thể gán một phím tắt của desktop cho lệnh `ngosen-toggle` để đổi Anh/Việt ngay cả khi đang chơi game trên web hoặc ở màn hình nền.

Trong trang **Gõ chữ**, bấm **Tìm hiểu thêm** dưới **Phím chuyển Anh/Việt** để xem cách làm cho desktop đang dùng và chép sẵn dòng cần dán. Phím gợi ý là `Alt+Z`. Tránh `Ctrl+Shift+…` và `Ctrl+…` vì Ngó Sen dùng các tổ hợp này cho phím chuyển và phím chốt chữ.

| Desktop | Dòng cần dán |
| :--- | :--- |
| niri (trong `binds { }` của `config.kdl`) | `Alt+Z repeat=false { spawn "ngosen-toggle"; }` |
| Hyprland (`hyprland.lua`) | `hl.bind("ALT + Z", hl.dsp.exec_cmd("ngosen-toggle"))` |
| Hyprland cũ (`hyprland.conf`) | `bind = ALT, Z, exec, ngosen-toggle` |
| Sway (rồi chạy `swaymsg reload`) | `bindsym --no-repeat Mod1+z exec ngosen-toggle` |

Trên KDE, GNOME, Cinnamon, Xfce và các desktop khác, thêm lệnh `ngosen-toggle` trong phần phím tắt bàn phím. Game toàn màn hình có thể giữ hết phím tắt của desktop.

Khi **Phím chuyển áp dụng cho** đặt là **Từng app** và không có ô gõ, lệnh chỉ đổi cho app chưa có lựa chọn riêng. App mà bạn từng bấm phím chuyển hoặc chọn chế độ trong menu `` ` `` giữ nguyên. Muốn đổi cả các app đó, chọn **Mọi app**; app đặt **Tắt** trong menu vẫn gõ tiếng Anh.

</details>

<a id="khac-phuc-su-co"></a>
<a id="lỗi-thường-gặp"></a>
<a id="gnome-extension"></a>
<a id="gnome-extension-sửa-lỗi-gõ"></a>
<a id="ubuntu-2604-extension-sửa-lỗi-gõ"></a>
<a id="gnome-mất-phím-hoặc-không-nhớ-chế-độ-gõ-theo-app"></a>

## 🔍 Khắc phục sự cố

| Vấn đề | Cách khắc phục |
| :--- | :--- |
| **GNOME mất phím / không nhớ chế độ theo app** | Bật extension đi kèm: `gnome-extensions enable forward-keys@ngosen.github.io` (bắt buộc trên GNOME 50.0–50.3). |
| **Gạch chân mất chữ khi bấm chuột** (Chromium/Electron trên GNOME Wayland, app GTK qua ibus X11) | Do lỗi fcitx5 ≤ 5.1.19. Chuyển sang chế độ **Gõ Sen** hoặc gõ xong từ bằng phím cách trước khi bấm chuột. |
| **Firefox không gợi ý URL khi đang gõ Gạch chân** | Dùng **Gõ Sen**, hoặc mở `about:config` đặt `browser.urlbar.keepPanelOpenDuringImeComposition = true`. |
| **LibreOffice trên KDE Wayland lặp chữ khi bấm chuột** | Dùng **Gõ Sen**, hoặc ép LibreOffice chạy qua module Qt (`QT_IM_MODULE=fcitx`, cần gói `fcitx5-frontend-qt6` / `fcitx5-qt6`). |
| **VS Code trên Ubuntu gõ ra Telex thô** | Gỡ bản Snap, cài bản `.deb` từ Microsoft hoặc Flatpak. (Nếu buộc dùng Snap, đặt `GTK_IM_MODULE=xim XMODIFIERS=@im=fcitx` trong file `.desktop`.) |

**Gặp lỗi khác?** Báo tại [Issues](https://github.com/ngosen/ngosen/issues) hoặc nhắn trang [Facebook](https://www.facebook.com/profile.php?id=61595753582618) (bấm *Nhắn qua Facebook…* ở trang **Kiểm tra máy** để chép sẵn thông tin máy).

<details>
<summary>Dùng AI để chẩn đoán lỗi hoặc hỏi cách dùng</summary>

- **Sửa lỗi:** *"Đọc `https://github.com/ngosen/ngosen/blob/main/docs/ai-help.md` rồi giúp tôi sửa lỗi gõ Ngó Sen."*
- **Hỏi cách dùng:** *"Đọc `https://github.com/ngosen/ngosen/blob/main/docs/ai-guide.md`."*

</details>

<a id="go-cai-dat"></a>

## 🗑️ Gỡ cài đặt

Gỡ tự động (hỏi xác nhận và khôi phục thiết lập desktop):
```bash
curl -fsSL https://raw.githubusercontent.com/ngosen/ngosen/main/install.sh | bash -s -- --uninstall
```

Hoặc gỡ thủ công bằng trình quản lý gói (`sudo apt remove fcitx5-ngosen`, `sudo dnf remove fcitx5-ngosen`, `sudo pacman -R fcitx5-ngosen` hoặc `fcitx5-ngosen-bin` nếu cài gói đó từ AUR, `sudo zypper remove fcitx5-ngosen`) rồi chạy `fcitx5 -rd`. Cấu hình được giữ lại ở `~/.config/fcitx5/conf/ngosen*.conf`.

<a id="android"></a>

## 📱 Ngó Sen cho Android

Ngó Sen có bàn phím tiếng Việt cho Android 8 trở lên, dùng chung lõi gõ với bản Linux. Xem [kho GitHub](https://github.com/ngosen/angosen) hoặc [báo lỗi bản Android](https://github.com/ngosen/angosen/issues).

- Telex, VNI, gợi ý chữ, sửa lỗi gõ (`xem phmi` → `xem phim`) và gõ tắt.
- Gõ vuốt (tắt sẵn, chưa dùng được khi chia đôi), bàn phím một tay, bàn phím nổi và chia đôi.
- App không xin quyền `INTERNET`. Chữ đã học lưu trên máy, trừ khi bạn sao lưu.
- Nền sáng, nền tối và ảnh nền riêng.

Tải [APK trên GitHub](https://github.com/ngosen/angosen/releases/latest) và làm theo [hướng dẫn cài](https://github.com/ngosen/angosen#tai-va-cai-dat). App chưa có trên Google Play và không tự cập nhật. Bạn dùng miễn phí, kể cả trong công việc; mã nguồn theo giấy phép [PolyForm Noncommercial](https://github.com/ngosen/angosen/blob/main/LICENSE) kèm [quyền dùng thêm](https://github.com/ngosen/angosen/blob/main/NOTICE.md), khác với bản Linux.

<a id="nguon-goc"></a>

## 🏛️ Nguồn gốc & ghi công

- Dựa trên mã nguồn của [fcitx5-lotus](https://github.com/LotusInputMethod/fcitx5-lotus) và [VMK](https://github.com/thanhpy2009/VMK) (giấy phép **GPL-3.0-or-later**).
- Lõi chuyển đổi Telex/VNI là bản Rust [bamboo-core](https://github.com/bamboo-vi/bamboo-core) của [@nguyen10t2](https://github.com/nguyen10t2), port từ bản Go [bamboo-core](https://github.com/BambooEngine/bamboo-core) của [@t1ld3x](https://github.com/t1ld3x) (giấy phép **MIT**).
- Danh sách từ tiếng Anh do Ngó Sen lập từ [Moby Words](https://en.wikipedia.org/wiki/Moby_Project) (Grady Ward, phạm vi công cộng), chọn theo số đếm từ Wikipedia, Wikiquote, Wikivoyage và Wikibooks tiếng Anh (CC BY-SA 4.0). Bảng đếm cụm từ Đoán dấu từ [Tim Sen](https://github.com/ngosen/timsen).
- Danh sách chính tả tiếng Việt do Ngó Sen lập, dựa trên số đếm và quy tắc chính tả.
- Các nguồn dữ liệu dùng để đếm: [DATA-CREDITS.md](DATA-CREDITS.md).
- Issue/PR trước 10/10/2026 lưu tại [ngosen/ngosen-fork-archive](https://github.com/ngosen/ngosen-fork-archive).

> **Khi tái sử dụng mã hoặc ý tưởng:** Mọi bản sao/chỉnh sửa mã nguồn (kể cả khi nhờ AI đọc rồi viết lại) phải giữ giấy phép **GPL-3.0-or-later** và ghi rõ nguồn. Nếu áp dụng cách làm/ý tưởng của Ngó Sen sang bộ gõ khác, vui lòng ghi nguồn kèm liên kết tới repo này.

<a id="english"></a>

## English

Ngó Sen is a Vietnamese input method for Linux (`fcitx5` and [IBus](https://github.com/ngosen/ibus-ngosen)), licensed under **GPL-3.0-or-later**. There is also [a keyboard for Android](https://github.com/ngosen/angosen).

It features two typing modes—**Gõ Sen** (direct typing without preedit) and **Preedit**—powered by the Rust [bamboo-core](https://github.com/bamboo-vi/bamboo-core) (MIT) by [@nguyen10t2](https://github.com/nguyen10t2), ported from Go [bamboo-core](https://github.com/BambooEngine/bamboo-core) by [@t1ld3x](https://github.com/t1ld3x). The English word lists are Ngó Sen's own, made from [Moby Words](https://en.wikipedia.org/wiki/Moby_Project) (public domain) and counts from English Wikipedia and its sister projects (CC BY-SA 4.0), and the diacritic prediction counts are generated by [Tim Sen](https://github.com/ngosen/timsen) (CC BY-SA 4.0).

If you reuse Ngó Sen's code, keep the GPL license and notices (including when rewritten by AI). If you port its approaches to another input method, credit this repository with a link. The full documentation above is in Vietnamese.

<a id="luot-sao"></a>

## ⭐ Lượt sao

<a href="https://www.star-history.com/#ngosen/ngosen&amp;Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=ngosen/ngosen&amp;type=Date&amp;theme=dark">
    <img alt="Biểu đồ lượt sao GitHub của Ngó Sen theo thời gian" src="https://api.star-history.com/svg?repos=ngosen/ngosen&amp;type=Date" width="600">
  </picture>
</a>
