# Disk Usage cho Windows

App desktop cho Windows 10 22H2 và 11 (x64), viết bằng Rust + gpui-kit. App cho người dùng thấy thư mục nào chiếm ổ đĩa, thư mục nào đang phình ra và thứ gì dọn được an toàn.

Đây là dự án mới. Repo https://github.com/hudy9x/disk-usage (bản Mac, MIT) chỉ để tham khảo, xem skill `tham-khao-repo-goc`.

## Đọc gì trước khi làm

- `docs/ke-hoach.md`: đang ở mốc nào, việc tiếp theo là gì. Luôn đọc trước.
- `docs/specs/`: hành vi mong muốn. Chỉ đọc file liên quan tới việc đang làm.
- `docs/quyet-dinh.md`: những điều đã chốt và lý do. Không đổi khi chưa hỏi người dùng.
- `docs/design/`: ảnh từng màn và `tokens.md`.

Code và spec mâu thuẫn thì dừng lại hỏi. Spec sai so với thực tế Windows thì đề xuất sửa spec trong cùng thay đổi.

## Lệnh

```
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo run -p diskusage-app
cargo run -p diskusage-cli -- doctor
```

Trước khi báo xong việc: fmt, clippy và test phải sạch. Việc chạm vào giao diện thì phải mở app lên xem. Xem skill `kiem-tra`.

## Cấu trúc

- `crates/core`: toàn bộ logic, không có mã giao diện.
- `crates/core/src/platform/`: nơi duy nhất gọi Win32 (tạo ở mốc M1).
- `crates/cli`: `diskusage-cli.exe`, để phát triển và kiểm tra lõi.
- `crates/app`: `DiskUsage.exe`, giao diện gpui.

## Luật bắt buộc

1. **Không tự ý xoá vĩnh viễn.** Mặc định chỉ chuyển vào Thùng rác qua `platform::recycle`. Chỉ có hai đường xoá hẳn, đều do người dùng bấm nút riêng và xác nhận ở hộp nói rõ là không khôi phục được:
   - `cleanup::erase`: mục mà Thùng rác không đủ chỗ. Chỉ gọi từ `confirm_erase`, và vẫn qua `cleanup::protection`.
   - `platform::empty_recycle_bin`: dọn sạch Thùng rác. Chỉ gọi từ `emptying.rs`, test không bao giờ gọi hàm thật.

   Ngoài `cleanup/erase.rs`, không gọi `fs::remove_*` trên đường dẫn của người dùng. Ngoại lệ: file trong thư mục dữ liệu của app và thư mục tạm do test tự tạo.
2. **Không chạm vào dữ liệu được bảo vệ.** Mọi đường dẫn sắp vào Thùng rác hoặc bị xoá phải qua `cleanup::protection`, kể cả khi người dùng tự chọn ở màn Duyệt.
3. **Quét chỉ đọc thông tin, không mở nội dung file.** Mở file OneDrive chỉ có trên mây sẽ kéo nó về máy.
4. **Test không đụng dữ liệu thật.** Dùng thư mục tạm và đặt `DISKUSAGE_DATA_DIR`. Không thử dọn dẹp trên thư mục người dùng.
5. **App không cần quyền quản trị.** Không thêm `requireAdministrator`.
6. **App không gửi gì ra mạng.** Không thêm telemetry hay kiểm tra cập nhật.

## Quy ước

- Chữ trong giao diện bằng tiếng Việt, câu ngắn, nói rõ hậu quả. Tên hàm, biến và comment trong code bằng tiếng Anh.
- Dung lượng luôn qua `format::bytes` (hệ 1024, dấu phẩy thập phân).
- Đường dẫn tương đối trong bộ nhớ và SQLite dùng `/`; chỉ đổi sang `\` khi hiển thị hoặc gọi Windows.
- So khớp tên file và thư mục không phân biệt hoa thường.
- Màu lấy từ `theme::palette`, không viết mã màu trong màn hình.
- Mỗi khối `unsafe` có comment `// SAFETY:` giải thích vì sao đúng.
- Không `unwrap()` trên dữ liệu từ hệ thống file hoặc Windows; lỗi đọc một mục thì đếm và đi tiếp.
- Việc lâu (quét, SQLite, xoá) chạy ngoài luồng giao diện.
- **Bắt người dùng đợi thì phải cho thấy tiến trình.** Mọi việc có thể quá nửa giây, kể cả tính năng mới, phải hiện: tới đâu rồi (phần trăm và lượng đã xong trên tổng), đã chạy bao lâu, còn khoảng bao lâu. Không biết tổng thì hiện thanh chạy và thời gian đã chạy. Không bịa số. Cách làm ở `docs/specs/07-giao-dien.md`, mục "Khi phải đợi".
- Thêm thư viện mới thì nêu lý do trong `docs/quyet-dinh.md`.
- gpui-kit thay đổi nhanh: đọc mã nguồn đúng phiên bản trong `~/.cargo/registry/src/` thay vì đoán API.
