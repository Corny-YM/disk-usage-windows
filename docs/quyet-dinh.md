# Quyết định

Mỗi mục là một điều đã chốt. Muốn đổi thì hỏi người dùng, rồi sửa mục đó và ghi ngày.

## Đã chốt (24/12/2026)

**Rust + gpui-kit.** Người dùng chọn. Một file `.exe`, không cần cài runtime. gpui-kit 0.13 có phần dành cho Windows nhưng chưa được thử trên máy thật, nên mốc M0 làm việc đó trước tiên.

**Repo mới, không fork.** hudy9x/disk-usage chỉ để học hỏi. Không cần chạy được trên Mac.

**Rust 1.100.1 trở lên.** gpui-kit 0.13 dùng `str::trim_prefix` và `DropGuard`, chỉ ổn định từ Rust 1.100.

**gpui-kit ghim đúng 0.13.0.** Thư viện thay đổi nhanh. Nâng cấp là một việc riêng, có kiểm tra lại giao diện.

**Mặc định quét thư mục người dùng.** Nơi hay phình ra nhất và không cần quyền quản trị. Ổ khác và thư mục khác là tuỳ chọn.

**Dung lượng tính hệ 1024, nhãn GB.** Khớp số trong File Explorer.

**Chỉ dùng Thùng rác.** Mục nào Windows không cho vào Thùng rác thì ở nguyên chỗ cũ.

**Lịch dùng Task Scheduler, chạy `DiskUsage.exe --background-scan`.** Gọi bản CLI sẽ làm bật cửa sổ console.

**Bản dòng lệnh tên `diskusage-cli.exe`.** Windows không phân biệt hoa thường, nên đặt `diskusage.exe` sẽ ghi đè `DiskUsage.exe` trong `target`.

**Font Segoe UI.** Có sẵn trên Windows 10 và 11, đủ chữ tiếng Việt.

**Manifest dùng bản gpui nhúng sẵn.** Đã có DPI theo từng màn hình và Common Controls 6. Tự nhúng thêm có thể trùng tài nguyên. Bản này không có `longPathAware`, nên đường dẫn dài dựa vào tiền tố `\\?\`.

## Còn mở

| Câu hỏi | Chốt lúc nào |
|---|---|
| gpui có đủ tốt trên Windows không? Nếu không, thay giao diện bằng WinUI 3 và giữ lõi Rust | Cuối M0 |
| Có cần quét bằng MFT không? Cần quyền quản trị, chỉ chạy trên NTFS | Sau khi đo ở M1 |
| Giấy phép của dự án này | Trước khi công khai |
| Có mua chứng chỉ ký mã không | Trước khi phát hành rộng |

## Thư viện thêm vào

Ghi tên, phiên bản và lý do mỗi khi thêm. Dự kiến: `rayon` (quét song song), `rusqlite` với `bundled` (lịch sử), `windows` (Win32), `trash` từ 5.4.2 (Thùng rác), `chrono` (giờ địa phương), `serde` và `serde_json` (cài đặt).

`trash` phải từ 5.4.2: mã nguồn bản này dùng `ITransferSource::RecycleItem`, từ chối mục không vào được Thùng rác. Cách làm thông thường qua `IFileOperation::DeleteItem` có thể xoá vĩnh viễn. Trước khi nâng cấp, đọc lại `src/windows.rs` để chắc hành vi này còn nguyên.
