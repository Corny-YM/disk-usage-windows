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

### Máy đã có app

Bộ cài nhận ra bản cũ qua khoá `Uninstall\{AppId}_is1` trong `HKCU`, rồi hỏi ở màn đầu tiên:

- **Gỡ bản cũ rồi cài bản mới** (chọn sẵn). Chỉ gỡ sau khi người dùng bấm Cài đặt. Bộ gỡ cũ chạy im lặng nên giữ dữ liệu; cài xong thì chạy `DiskUsage.exe --restore-schedule` để đăng ký lại lịch theo `settings.json`. Gỡ không được thì dừng, báo lý do và cho thử lại.
- **Cài đè.**

Cả hai cách phải giữ lịch sử, cài đặt và lịch tự quét. Bản đang có mới hơn thì hỏi lại trước, mặc định là không cài.

Cài im lặng thì cài đè, thêm `/REPLACE=1` thì gỡ trước. Cài im lặng không bao giờ hạ phiên bản. `installer/test.ps1` thử tất cả những điều này trên GitHub, nâng cấp từ bản đã phát hành gần nhất.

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
- [x] Nâng cấp từ bản trước, lịch sử còn nguyên (0.1.0 lên 0.2.0, 27/12/2026, máy của GitHub)
- [x] Gỡ cài đặt, tác vụ biến mất khỏi Task Scheduler (24/12/2026, Windows 11 23H2)
- [ ] Defender không báo
- [x] Bản zip chạy từ thư mục có dấu cách và chữ tiếng Việt (24/12/2026)
- [x] Cài đè, cài đặt còn nguyên; app đang mở thì bộ cài không ghi đè (24/12/2026, cùng một phiên bản)
