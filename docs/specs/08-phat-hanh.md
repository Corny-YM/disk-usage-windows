# 08. Phát hành

## Hai gói

| Gói | Dành cho |
|---|---|
| `DiskUsage-<phiên bản>-setup.exe` | Hầu hết người dùng |
| `DiskUsage-<phiên bản>-x64.zip` | Chạy ngay, không cài |

Mỗi gói kèm file SHA-256.

## Bộ cài

Inno Setup, cài cho người dùng hiện tại:

- `PrivilegesRequired=lowest`, vào `{localappdata}\Programs\DiskUsage`
- Lối tắt trong Start; lối tắt Desktop là tuỳ chọn, mặc định tắt
- Chỉ x64, Windows 10 bản 19045 trở lên
- App đang mở thì yêu cầu đóng, không tự tắt

Gỡ cài đặt:

- Xoá tác vụ đã lên lịch
- Hỏi có xoá lịch sử và cài đặt trong `%LOCALAPPDATA%\DiskUsage` không, mặc định **giữ**

Cài đè lên bản cũ phải giữ lịch sử và cài đặt.

## File .exe

- Icon nhiều cỡ từ 16 tới 256
- Tên sản phẩm và phiên bản trong Properties
- Liên kết CRT tĩnh (`-C target-feature=+crt-static`) để không cần cài Visual C++ Redistributable. Kiểm tra trên máy sạch
- gpui đã nhúng manifest. Thêm icon và phiên bản không được sinh ra manifest thứ hai

## Ký mã

Bản đầu chưa ký, nên SmartScreen sẽ cảnh báo. README phải nói trước điều này và hướng dẫn cách đối chiếu SHA-256. Không hướng dẫn người dùng tắt SmartScreen hay Defender.

## CI

`.github/workflows/ci.yml` có sẵn: fmt, clippy, test và build release trên `windows-latest`. M5 thêm workflow phát hành chạy khi gắn tag `v*`.

## Kiểm tra trước khi phát hành

- [ ] Cài trên Windows 10 và 11 sạch
- [ ] Nâng cấp từ bản trước, lịch sử còn nguyên
- [ ] Gỡ cài đặt, tác vụ biến mất khỏi Task Scheduler
- [ ] Defender không báo
- [ ] Bản zip chạy từ thư mục có dấu cách và chữ tiếng Việt
