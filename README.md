# Disk Usage cho Windows

Xem thư mục nào chiếm ổ đĩa, thư mục nào đang phình ra và dọn những thứ an toàn. Dành cho Windows 10 22H2 và Windows 11 (x64).

> **Lấy ý tưởng từ [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage) của [@hudy9x](https://github.com/hudy9x).**
> App gốc chỉ hỗ trợ macOS. Repo này làm một app tương tự cho Windows, viết mới chứ không phải fork. Dùng Mac thì hãy tải app gốc. Chi tiết ở phần [Nguồn tham khảo](#nguồn-tham-khảo).

App đang được phát triển: các màn hình chính đã có và đang dùng thử, chưa có bản phát hành. Tiến độ nằm ở [docs/ke-hoach.md](docs/ke-hoach.md).

## Tính năng

- **Ổ đĩa:** còn trống bao nhiêu, thư mục nào chiếm nhiều chỗ nhất.
- **Duyệt:** đi từng cấp thư mục, mở trong Explorer hoặc chuyển vào Thùng rác.
- **Thay đổi:** so sánh các lần quét để thấy thư mục nào tăng, giảm.
- **Dọn dẹp:** gợi ý thứ dọn được. App chỉ chuyển vào Thùng rác, không xoá vĩnh viễn.
- **Lịch tự quét:** quét theo giờ đã đặt, kể cả khi app đang đóng.

App không cần quyền quản trị và không gửi gì ra mạng.

## Cài và gỡ

Khi có bản phát hành, trang [Releases](https://github.com/Corny-YM/disk-usage-windows/releases) sẽ có hai gói. Chọn một:

| Gói | Dành cho |
|---|---|
| `DiskUsage-<phiên bản>-setup.exe` | Hầu hết mọi người. Cài cho riêng tài khoản của bạn, không hỏi quyền quản trị |
| `DiskUsage-<phiên bản>-x64.zip` | Chạy ngay không cần cài. Giải nén rồi mở `DiskUsage.exe` |

**Windows có thể cảnh báo.** App chưa có chữ ký số nên SmartScreen có thể hiện "Windows protected your PC". Trước khi chạy, hãy kiểm tra file tải về đúng là file đã phát hành. Mở PowerShell trong thư mục tải về:

```
Get-FileHash .\DiskUsage-0.1.0-setup.exe
```

So dòng `Hash` với nội dung file `.sha256` cùng tên trên trang Releases, không phân biệt chữ hoa chữ thường. Khác nhau thì đừng chạy, tải lại từ trang Releases. Không cần tắt SmartScreen hay phần mềm diệt virus.

**Lần quét đầu** trên SSD thường chưa tới một phút. Ổ cứng quay (HDD) chậm hơn nhiều, ổ có hàng triệu tệp có thể mất hàng chục phút.

**Gỡ:** vào Settings > Apps > Installed apps, chọn Disk Usage. Bộ gỡ xoá cả lịch tự quét, và hỏi bạn có muốn xoá lịch sử quét không. Dùng bản zip thì tắt lịch trong app trước rồi mới xoá thư mục.

**Dữ liệu của app** nằm ở `%LOCALAPPDATA%\DiskUsage`, gồm lịch sử quét và cài đặt. App không lưu nội dung tệp của bạn.

## Chuẩn bị máy Windows

1. Cài [Rust qua rustup](https://rustup.rs). Phiên bản 1.100.1 được ghim trong `rust-toolchain.toml` và rustup tự tải.
2. Cài Visual Studio Build Tools, chọn mục **Desktop development with C++** (có kèm Windows SDK).
3. Cài [Git](https://git-scm.com/download/win).

## Chạy từ mã nguồn

```
git clone https://github.com/Corny-YM/disk-usage-windows.git
cd disk-usage-windows
cargo run --release -p diskusage-app
```

Lần build đầu lâu vì phải biên dịch gpui.

Tạo bộ cài và bản zip (cần thêm [Inno Setup 7](https://jrsoftware.org/isdl.php)), kết quả nằm trong `dist`:

```
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

## Có gì trong này

| Chỗ | Nội dung |
|---|---|
| `CLAUDE.md` | Luật và quy ước Claude Code luôn đọc |
| `docs/ke-hoach.md` | Các mốc M0 đến M5, việc cần làm và điều kiện xong |
| `docs/specs/` | Đặc tả từng phần |
| `docs/quyet-dinh.md` | Những điều đã chốt, lý do, và điều còn mở |
| `docs/design/` | Ảnh 10 màn hình, màu, cỡ chữ, mã nguồn thiết kế |
| `.claude/skills/` | 6 skill riêng của dự án |
| `crates/` | Mã nguồn: lõi, bản dòng lệnh và giao diện |
| `installer/` | Bộ cài Inno Setup và script đóng gói |

## Skill

| Skill | Dùng khi |
|---|---|
| `/lam-moc M1` | Làm trọn một mốc. Chỉ chạy khi bạn gõ |
| `man-hinh-gpui` | Dựng hoặc sửa màn hình |
| `goi-win32` | Viết mã gọi Windows API |
| `quy-tac-don-dep` | Thêm hoặc sửa quy tắc dọn dẹp, dữ liệu được bảo vệ |
| `kiem-tra` | Trước khi báo xong việc |
| `tham-khao-repo-goc` | Muốn xem bản Mac giải quyết thế nào |

Trừ `lam-moc`, Claude tự dùng các skill khi gặp đúng việc.

## Nguồn tham khảo

Dự án này bắt nguồn từ [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage) của [@hudy9x](https://github.com/hudy9x), giấy phép MIT. Cảm ơn tác giả đã chia sẻ mã nguồn.

| | App gốc | Repo này |
|---|---|---|
| Hệ điều hành | macOS | Windows |
| Tác giả | [@hudy9x](https://github.com/hudy9x) | [@Corny-YM](https://github.com/Corny-YM) |

- **Học theo app gốc:** cách chia mức an toàn khi dọn dẹp, cách lưu lịch sử quét, cách so sánh các lần quét và hình thư mục trong thiết kế.
- **Làm riêng cho Windows:** phần quét ổ đĩa, Thùng rác, lịch qua Task Scheduler, quy tắc dọn dẹp và danh sách dữ liệu được bảo vệ.

Đây không phải bản chính thức của tác giả app gốc. Thông báo giấy phép đầy đủ ở [THIRD_PARTY.md](THIRD_PARTY.md).
