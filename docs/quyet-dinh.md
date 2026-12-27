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

**Giữ gpui (24/12/2026, cuối M0).** Chạy tốt trên Windows 11 23H2: người dùng xác nhận gõ Unikey đúng, chữ rõ ở 100%, 125%, 150%, thu nhỏ, phóng to, kéo và ghép cửa sổ đều ổn. Bản release không bật cửa sổ đen. Bộ gõ tiếng Việt của Windows chưa thử vì người dùng không dùng.

**Không quét bằng MFT (24/12/2026, sau khi đo ở M1).** Liệt kê theo lô đã đủ nhanh. Thư mục người dùng, 1.191.548 file, 173.069 thư mục, 76,6 GB trên SSD, máy 4 nhân 8 luồng: lần đầu 16,6 giây, lần hai 3,8 giây, bộ nhớ cao nhất 92 MB. Mục tiêu trong `00-san-pham.md` là dưới 30 giây cho 500.000 file.

**Khử hard link sau khi quét, theo thứ tự tên.** Khử ngay lúc quét song song thì phần dung lượng nhảy từ thư mục này sang thư mục khác giữa hai lần quét, và màn Thay đổi báo tăng giảm không có thật.

**`gpui-fast*` ghim ở 0.1.22 trong `Cargo.lock` (24/12/2026, M3).** Feature `test-support` của gpui-kit 0.13.0 đòi `gpui-fast` có feature `windows-manifest-provided-by-host`, nhưng bản 0.1.23 trở lên đã bỏ nó nên không chọn được phiên bản. App không dùng `gpui-fast`; ghim chỉ để chạy được test giao diện. Đừng `cargo update` nhóm này; nâng gpui-kit thì thử bỏ ghim.

**Bản dev không có thông tin gỡ lỗi của thư viện ngoài (24/12/2026, M3).** File `.pdb` trước đó nặng hơn 500 MB và mỗi lần liên kết mất hơn một phút. Mã của dự án vẫn gỡ lỗi được như thường.

**Quy tắc dọn dẹp hẹp hơn dự kiến ban đầu (24/12/2026, M4).** Khi đối chiếu tài liệu, vài thư mục hoá ra chứa cả đăng nhập (`ms-playwright\daemon`, `huggingface\token`), và ứng dụng đã cài cũng mang `node_modules`. Quy tắc chỉ lấy phần chắc chắn là cache; chi tiết trong `04-don-dep.md`. Danh sách được bảo vệ chỉ thêm, không bớt.

**Không chuyển thêm khi Thùng rác sắp đầy (24/12/2026, M4).** Windows xoá hẳn đồ cũ nhất để lấy chỗ, tức là app gián tiếp xoá vĩnh viễn. Mục như vậy ở nguyên chỗ cũ.

**Mở lịch sử có thử lại trong 5 giây (24/12/2026, M4).** Lần chuyển SQLite sang WAL không theo `busy_timeout`, nên app và lần quét nền mở cùng lúc có thể gặp "database is locked".

**Ổ cứng quay quét theo cách riêng (24/12/2026, người dùng báo khi dùng thử M4).** Ổ D: 2,9 triệu file trên HDD mất 77 phút, trong khi E: 1,8 triệu file trên SSD chưa tới một phút. Đọc theo vị trí trong MFT với 32 luồng nhanh gấp khoảng ba lần cách cũ trên cùng ổ. Vẫn không đọc thẳng MFT vì cần quyền quản trị. Chi tiết và số đo trong `02-bo-quet.md`.

**Khoá quét tính theo thư mục dữ liệu (24/12/2026).** Một khoá chung cho cả máy làm test phải chờ app thật quét xong.

**Inno Setup 7.1.1 (24/12/2026, M5).** Bản ổn định mới nhất lúc làm bộ cài. Workflow phát hành tải đúng bản này và đối chiếu SHA-256.

**Cache đổ bóng được chuyển từng file (25/12/2026, người dùng báo lỗi).** Trình điều khiển đồ hoạ luôn mở vài file cho mọi chương trình đang vẽ, kể cả app này, nên chuyển cả thư mục thì không bao giờ được. File đang mở thì ở lại, và đó là kết quả bình thường.

**Có nút dọn sạch Thùng rác (25/12/2026, người dùng yêu cầu).** Đây là chỗ duy nhất app xoá hẳn. Windows tự xoá bằng `SHEmptyRecycleBin`, app không đưa đường dẫn nào vào. Dọn mọi ổ như lệnh của Windows, và luôn hỏi lại kèm số mục và dung lượng vừa đọc.

**Ngày thay đổi tính theo file (25/12/2026).** Lấy lúc ghi hoặc tạo muộn nhất của các file bên trong, đọc ngay trong lúc quét. Ngày của chính thư mục trong Explorer chỉ đổi khi thêm bớt mục ngay cấp đó nên không nói lên nhiều. Không lưu vào lịch sử, vì màn Dọn dẹp luôn cần quét mới.

**Phát hành thẳng bằng nút trong Actions hoặc bằng tag (26/12/2026, người dùng yêu cầu).** Trước đây chỉ tạo bản nháp. File tải về không mang số phiên bản để link tải không bao giờ phải sửa.

**Bộ cài hỏi gỡ bản cũ rồi mới cài (27/12/2026, người dùng yêu cầu).** Chọn sẵn cách gỡ trước. Lịch tự quét bị bộ gỡ xoá nên app đăng ký lại ngay sau khi cài.

**Bắt người dùng đợi thì phải có tiến trình (27/12/2026, người dùng yêu cầu).** Áp dụng cho mọi tính năng, kể cả sau này. Việc nào Windows không báo tiến trình thì đo gián tiếp, không đo được thì nói thẳng.

**Cho xoá hẳn khi Thùng rác không đủ chỗ (27/12/2026, người dùng yêu cầu).** Thay cho quy định "app không xoá vĩnh viễn". Chỉ mời khi Thùng rác không chứa nổi, và hỏi lại ở hộp riêng. Mục được bảo vệ vẫn không xoá được. Docker vẫn chỉ hiện lệnh, vì xoá file ổ ảo là mất hết container.

**CRT tĩnh đặt trong `.cargo/config.toml` (24/12/2026, M5).** Áp dụng cho mọi bản build, để bản dev và bản phát hành không khác nhau.

## Còn mở

| Câu hỏi | Chốt lúc nào |
|---|---|
| Giấy phép của dự án này | Trước khi công khai |
| Có mua chứng chỉ ký mã không | Trước khi phát hành rộng |

## Thư viện thêm vào

Ghi tên, phiên bản và lý do mỗi khi thêm.

| Thư viện | Lý do |
|---|---|
| `windows` 0.62.2 | Gọi Win32. Cùng phiên bản gpui đang dùng |
| `rayon` 1.12 | Quét song song |
| `rusqlite` 0.44 với `bundled` | Lịch sử quét. SQLite nằm luôn trong file `.exe` |
| `serde` 1, `serde_json` 1 | Đọc ghi `settings.json` |
| `chrono` 0.4, chỉ bật `clock` | Giờ địa phương để hiện ngày và gộp biểu đồ theo ngày |
| `trash` 5.4.2 | Chuyển vào Thùng rác, không bao giờ xoá hẳn |
| `embed-resource` 3.0.12 (chỉ khi build) | Đưa icon và phiên bản vào `DiskUsage.exe`. gpui đã dùng sẵn đúng bản này |
| `tempfile` 3 (chỉ cho test) | Thư mục tạm tự xoá sau mỗi test |

`trash` phải từ 5.4.2: mã nguồn bản này dùng `ITransferSource::RecycleItem`, từ chối mục không vào được Thùng rác. Cách làm thông thường qua `IFileOperation::DeleteItem` có thể xoá vĩnh viễn. Trước khi nâng cấp, đọc lại `src/windows.rs` để chắc hành vi này còn nguyên.
