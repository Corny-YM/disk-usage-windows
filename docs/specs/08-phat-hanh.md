# 08. Phát hành

## Hai gói

| Gói | Dành cho |
|---|---|
| `DiskUsage-<phiên bản>-setup.exe` | Hầu hết người dùng |
| `DiskUsage-<phiên bản>-x64.zip` | Chạy ngay, không cài |

Mỗi gói kèm file SHA-256. Cả hai chứa `DiskUsage.exe`, `THIRD_PARTY.md` và `LICENSES.txt` (giấy phép của các thư viện, tạo lúc đóng gói).

Đóng gói: `powershell -ExecutionPolicy Bypass -File installer\build.ps1`, kết quả trong `dist`.

## Bộ cài

Inno Setup, cài cho người dùng hiện tại:

- `PrivilegesRequired=lowest`, vào `{localappdata}\Programs\DiskUsage`
- Lối tắt trong Start; lối tắt Desktop là tuỳ chọn, mặc định tắt
- Chỉ x64, Windows 10 bản 19045 trở lên
- App đang mở thì yêu cầu đóng, không tự tắt. App giữ mutex `DiskUsage.App` khi chạy, bộ cài nhìn vào đó

Gỡ cài đặt:

- Xoá tác vụ đã lên lịch
- Hỏi có xoá lịch sử và cài đặt trong `%LOCALAPPDATA%\DiskUsage` không, mặc định **giữ**. Gỡ im lặng thì giữ

Bộ gỡ chạy `DiskUsage.exe --uninstall` (thêm `--forget` khi người dùng chọn xoá dữ liệu) trước khi xoá file. App tự gỡ vì chỉ app biết mình đã tạo gì: chỉ xoá tác vụ trỏ tới đúng file `.exe` này, và chỉ xoá những file mang tên app đã ghi. File khác trong thư mục dữ liệu được giữ nguyên.

Cài đè lên bản cũ phải giữ lịch sử và cài đặt.

## File .exe

- Icon nhiều cỡ từ 16 tới 256
- Tên sản phẩm và phiên bản trong Properties
- Liên kết CRT tĩnh (`-C target-feature=+crt-static`) để không cần cài Visual C++ Redistributable. Kiểm tra trên máy sạch
- gpui đã nhúng manifest. Thêm icon và phiên bản không được sinh ra manifest thứ hai

## Ký mã

Bản đầu chưa ký, nên SmartScreen sẽ cảnh báo. README phải nói trước điều này và hướng dẫn cách đối chiếu SHA-256. Không hướng dẫn người dùng tắt SmartScreen hay Defender.

## CI

`.github/workflows/ci.yml` có sẵn: fmt, clippy, test và build release trên `windows-latest`. `release.yml` phát hành khi chạy tay có tích ô phát hành, hoặc khi gắn tag `v*` khớp phiên bản trong `Cargo.toml`: chạy test, đóng gói, cài thử hai lần rồi gỡ, và phát hành luôn. Ghi chú lấy từ mục cùng số trong `CHANGELOG.md`, thiếu thì dừng. Phiên bản đã phát hành rồi thì dừng. Chạy tay mà không tích ô thì làm mọi bước trừ phát hành.

Trên trang Releases hai gói tên là `DiskUsage-setup.exe` và `DiskUsage-x64.zip`, không có số phiên bản. Nhờ vậy link `releases/latest/download/…` trong README luôn trỏ tới bản mới nhất. Không đổi hai tên này.

## Kiểm tra trước khi phát hành

- [ ] Cài trên Windows 10 và 11 sạch
- [ ] Nâng cấp từ bản trước, lịch sử còn nguyên
- [x] Gỡ cài đặt, tác vụ biến mất khỏi Task Scheduler (24/12/2026, Windows 11 23H2)
- [ ] Defender không báo
- [x] Bản zip chạy từ thư mục có dấu cách và chữ tiếng Việt (24/12/2026)
- [x] Cài đè, cài đặt còn nguyên; app đang mở thì bộ cài không ghi đè (24/12/2026, cùng một phiên bản)
