# Kế hoạch

Làm lần lượt từng mốc. Mốc sau chỉ bắt đầu khi mốc trước đạt mọi mục "Xong khi". Đánh dấu `[x]` ngay khi một việc xong và đã kiểm tra.

**Đang ở:** M5, chờ người dùng thử bộ cài

Mục có chữ **(người dùng)** cần người dùng tự thử trên máy. Claude chuẩn bị, hướng dẫn từng bước rồi chờ kết quả, không tự đánh dấu.

## M0. Thử nền tảng

Trả lời một câu hỏi: gpui có dùng được trên Windows không?

- [x] `cargo build --workspace` chạy trên Windows; sửa lỗi nếu có
- [x] fmt, clippy, test sạch trên Windows
- [x] `diskusage-cli doctor` in đúng thư mục `%LOCALAPPDATA%\DiskUsage`
- [x] CI trên GitHub Actions xanh, từ commit `66285ee` (24/12/2026). Các lần trước đỏ ở hai bài test dọn dẹp, vì thư mục tạm ở đó là tên rút gọn `RUNNER~1`; đã sửa
- [x] (người dùng) Gõ tiếng Việt bằng Unikey, dòng "App nhận được" đúng. Bộ gõ của Windows: người dùng chọn bỏ qua, chưa thử
- [x] (người dùng) Chữ rõ ở 100%, 125%, 150%
- [x] (người dùng) Nút thu nhỏ, phóng to, đóng, kéo cửa sổ và Snap hoạt động
- [x] Bản release không bật cửa sổ console
- [x] Ghi kết luận vào `docs/quyet-dinh.md`

**Xong khi:** người dùng xác nhận gõ và nhìn đều ổn. Nếu không ổn, dừng lại, nêu lỗi cụ thể và các lựa chọn.

## M1. Lõi quét

Spec: `01-kien-truc.md`, `02-bo-quet.md`

- [x] Module `platform` với Known Folder, liệt kê ổ đĩa, dung lượng ổ
- [x] `tree`: cây dung lượng
- [x] `scan`: liệt kê theo lô, song song, dừng được, báo tiến độ
- [x] Junction, hard link, file nén và thưa, đường dẫn dài, thư mục bị chặn
- [x] Đường dự phòng `std::fs` cho ổ không phải NTFS
- [x] CLI: `diskusage-cli volumes`, `diskusage-cli scan <đường dẫn> --top 20`
- [x] Test cho từng trường hợp trong bảng của spec
- [x] Đo thời gian quét thư mục người dùng bằng bản release, ghi vào `docs/quyet-dinh.md`

**Xong khi:** (đã đạt) tổng của một thư mục thử lệch dưới 1% so với "Size on disk" trong Properties của Explorer, và (người dùng, còn chờ) quét OneDrive không làm file nào bị tải về.

## M2. Lịch sử và so sánh

Spec: `03-lich-su.md`

- [x] `settings.json`: nơi quét và lịch
- [x] `store`: SQLite, lưu và đọc lại một lần quét
- [x] `history`: mốc so sánh, thư mục thay đổi, thu gọn về thư mục gây ra thay đổi
- [x] CLI: `history`, `diff`
- [x] Test với dữ liệu tạo sẵn cho 7 và 30 ngày

**Xong khi:** (đã đạt) quét hai lần, giữa hai lần thêm một file lớn, `diff` chỉ đúng thư mục chứa file đó.

## M3. Giao diện

Spec: `07-giao-dien.md`. Làm theo thứ tự, mở app xem sau mỗi màn.

- [x] Khung cửa sổ: thanh tiêu đề, thanh bên, chuyển màn
- [x] Lần mở đầu
- [x] Đang quét
- [x] Ổ đĩa
- [x] Duyệt, gồm chọn nhiều mục và mở trong Explorer (chưa có xoá)
- [x] Thay đổi
- [x] Giao diện tối, đổi theo hệ thống khi app đang mở
- [x] Mọi trạng thái rỗng và lỗi trong spec
- [x] Bỏ màn "Kiểm tra nền tảng"

**Xong khi:** (đã đạt, test `everything_works_without_a_mouse`) dùng hết mọi màn chỉ bằng bàn phím, và (người dùng, còn chờ) so với ảnh trong `docs/design/` thấy đúng, đổi sáng tối trong Cài đặt Windows thì app đổi theo ngay.

## M4. Dọn dẹp và lịch

Spec: `04-don-dep.md`, `05-xoa-an-toan.md`, `06-lich-quet.md`

- [x] `cleanup::protection` cùng test, làm trước mọi thứ khác
- [x] `cleanup::rules` cùng test cho từng quy tắc
- [x] `platform::recycle`, xử lý quá lớn và đang được dùng
- [x] Màn Dọn dẹp, hộp xác nhận, hộp kết quả
- [x] Nút chuyển vào Thùng rác ở màn Duyệt
- [x] `platform::schedule` và `--background-scan`
- [x] Màn Lịch tự quét

Người dùng báo khi dùng thử (24/12/2026):

- [x] Quét ổ D: (HDD, 220.000 thư mục) mất hơn 40 phút. Thật ra hết 77 phút. Đã làm cách quét riêng cho ổ quay, xem `02-bo-quet.md`, mục "Ổ cứng quay"; đo từng đoạn nhanh khoảng 3 lần. Người dùng chọn không đo lại trọn ổ
- [x] Nút thu nhỏ và phóng to phải bấm hai lần, bấm đúp nút thu nhỏ thì cửa sổ lại phóng to; nút đóng cũng vậy. Ba nút nằm trong vùng kéo cửa sổ nên Windows tưởng là bấm vào thanh tiêu đề. Đã tách ra và thử bằng thông điệp chuột thật

Người dùng đã dùng thử và cho sang M5 (24/12/2026).

**Xong khi:** (đã đạt) có test chứng minh từng loại dữ liệu được bảo vệ không thể vào Thùng rác, và (người dùng, còn chờ) đặt lịch vài phút sau, đóng app, thấy lần quét mới trong lịch sử mà không có cửa sổ nào bật lên.

## M5. Phát hành

Spec: `08-phat-hanh.md`

- [x] Icon và thông tin phiên bản trong file `.exe`
- [x] Bộ cài Inno Setup theo từng người dùng, bản zip: `installer\build.ps1`
- [x] Gỡ cài đặt xoá luôn lịch
- [x] CI đóng gói, cài, cài đè rồi gỡ thử (26/12/2026)
- [x] Phát hành bản 0.1.0 (26/12/2026)
- [x] Bộ cài nhận ra bản cũ, cho gỡ rồi cài tiếp
- [x] Phát hành bản 0.2.0 (27/12/2026)
- [ ] (người dùng) Bấm phát hành bản 0.3.0 ở Actions > Release
- [x] README cho người dùng cuối

**Xong khi:** (người dùng) cài, dùng và gỡ sạch trên một máy hoặc máy ảo Windows chưa từng có Rust.
