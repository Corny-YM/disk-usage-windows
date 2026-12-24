---
name: kiem-tra
description: Kiểm tra thay đổi trước khi báo xong hoặc commit. Dùng sau mỗi lần sửa mã Rust, sửa giao diện, hoặc khi người dùng hỏi "chạy được chưa".
---

Báo xong chỉ khi đã thấy bằng chứng, không suy từ việc đọc mã.

## Luôn chạy

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Sửa nguyên nhân, không thêm `#[allow]` để cho qua. Nếu thật sự cần `allow` thì ghi lý do ngay cạnh.

## Theo loại thay đổi

**Bộ quét:** chạy `cargo run --release -p diskusage-cli -- scan <thư mục thử>` và so với một nguồn độc lập. Dùng thư mục thử có kích thước biết trước, hoặc nhờ người dùng xem "Size on disk" trong Properties.

**Dọn dẹp, Thùng rác:** soát lại từng dòng thay đổi với câu hỏi "đường dẫn nào có thể lọt qua đây?". Chỉ chuyển thử file do chính bạn tạo trong thư mục tạm. Tìm `remove_file`, `remove_dir`, `DeleteFile` trong mã và chắc chắn mỗi chỗ đều hợp lệ theo CLAUDE.md.

**Giao diện:** mở app bằng `cargo run -p diskusage-app` và xem màn vừa sửa, ở cả sáng lẫn tối. Chụp màn hình được thì chụp và so với `docs/design/`. Không chụp được thì nói rõ là chưa nhìn thấy, và liệt kê điều người dùng cần xem.

**Lịch:** sau khi thử, xoá tác vụ đã tạo.

Dùng `DISKUSAGE_DATA_DIR` trỏ tới thư mục tạm khi thử, để không lẫn vào lịch sử thật.

## Khi báo cáo

Nói đã chạy gì và kết quả ra sao. Điều gì chưa kiểm tra được thì nói thẳng.
