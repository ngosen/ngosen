# Ngó Sen cho macOS Intel (`x86_64-apple-darwin`)

Lớp bọc C-ABI bằng Rust quanh `ngosen-bamboo` kết hợp với vỏ tối giản bằng Swift `InputMethodKit` để chạy Ngó Sen trên macOS Intel.

## Cấu trúc

- `macos/ngosen-macos-core/`: Crate Rust (`staticlib` + `cdylib`) bọc `bamboo-rs` (`ngosen-bamboo`) và xuất C header `include/ngosen_macos.h`.
- `macos/NgoSenIMK/`: Ứng dụng `InputMethodKit` (`NgoSenInputController`, `IMKServer`, `Info.plist`, `build.sh`).

## Tính năng hiện có

- Gõ tiếng Việt Telex qua `ngosen-bamboo` (hỗ trợ `w` → `ư` với `w2u: 2`).
- Tự động bỏ qua xử lý tiếng Việt khi `IsSecureEventInputEnabled()` bật (ví dụ khi nhập mật khẩu `sudo` trong Terminal).
- Cho phép phím tắt `Cmd` / `Ctrl` đi thẳng tới ứng dụng.
- Tự động commit `currentPreedit` khi nhấn `Enter` / `Shift+Enter` hoặc chuyển focus.

## Các vấn đề đã phát sinh và đã giải quyết

1. **`NewEngine` trả về `0` khi `table_handle == 0`:** Tạo `NewMacroTable(ptr::null_mut())` rỗng khi khởi tạo engine.
2. **Không hiện chữ khi gõ (`setMarkedText`):** Truyền `NSRange(location: NSNotFound, length: NSNotFound)` cho `replacementRange` thay vì `NSRange(location: 0, length: ...)`.
3. **Gõ `w` không ra `ư`:** Đặt `w2u: 2` (`W2uMode::Everywhere`) trong `EngineOption`.
4. **Mất chữ cuối khi nhấn `Enter` và phải nhấn `Enter` 2 lần trong Terminal:** Commit `currentPreedit + "\n"` và trả về `true` khi nhấn `Enter` lúc đang có preedit.
5. **Sai mật khẩu khi gõ `sudo` trong Terminal:** Kiểm tra `IsSecureEventInputEnabled()` từ `Carbon` để reset và nhả phím thô cho Terminal.
6. **Không nhận phím sau khi cập nhật `.app`:** Ký ad-hoc (`codesign --force --deep --sign -`) và chuyển sang bộ gõ khác rồi chuyển lại Ngó Sen để làm mới kết nối XPC.

## Cách build và sử dụng (macOS Intel)

### Yêu cầu
- Xcode Command Line Tools (`swiftc`, `codesign`)
- Rust toolchain (`x86_64-apple-darwin`)

### Build & Chạy test
```bash
cargo test --manifest-path macos/ngosen-macos-core/Cargo.toml
./macos/NgoSenIMK/build.sh
```

### Cài đặt
```bash
sudo rm -rf "/Library/Input Methods/NgoSen.app"
sudo cp -R macos/NgoSenIMK/build/NgoSen.app "/Library/Input Methods/"
killall NgoSen
```

Sau đó vào **System Settings → Keyboard → Input Sources** để thêm **Ngó Sen**. Nếu vừa cập nhật bản build mới, hãy chuyển sang bộ gõ khác (ví dụ ABC/U.S.) rồi chuyển lại Ngó Sen (hoặc đăng xuất/đăng nhập lại).
