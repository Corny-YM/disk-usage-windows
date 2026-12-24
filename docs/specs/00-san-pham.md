# 00. Sản phẩm

## App trả lời ba câu hỏi

1. Ổ đĩa còn bao nhiêu, và cái gì đang chiếm?
2. Tuần này cái gì phình ra?
3. Xoá được gì mà không mất thứ quan trọng?

## Người dùng

Người dùng Windows biết dùng File Explorer. Nhiều người là lập trình viên, máy có Docker, WSL, `node_modules`, gói NuGet và mô hình AI. Họ không nhớ AppData chứa gì và sợ xoá nhầm.

## Nguyên tắc

- **App chỉ gợi ý.** Người dùng chọn, xác nhận, rồi mục đó mới vào Thùng rác.
- **Nói rõ hậu quả** trước khi xoá: mất gì, lấy lại bằng cách nào.
- **Số phải kiểm chứng được**, so với File Explorer thì khớp.
- **Dữ liệu ở lại máy.** Không tài khoản, không mạng.

## Phạm vi v1

Có: quét thư mục người dùng, ổ khác hoặc thư mục tự chọn; duyệt; so sánh theo thời gian; gợi ý dọn dẹp; tự quét theo lịch; giao diện sáng và tối; tiếng Việt.

Không có trong v1:

- Đọc thẳng MFT hoặc chạy với quyền quản trị
- Dọn file hệ thống như `Windows.old` hay bản cập nhật cũ; phần đó để Storage Sense của Windows
- Tìm file trùng lặp
- Biểu tượng ở khay hệ thống, thông báo
- Tự cập nhật
- ARM64, ngôn ngữ khác

## Mức hiệu năng cần đạt

Đây là mục tiêu ban đầu, chưa đo. Đo ở M1 rồi chỉnh lại theo số thật.

| Việc | Mục tiêu |
|---|---|
| Quét 500.000 file trên SSD, lần thứ hai | Dưới 30 giây |
| Mở app tới lúc thấy số của lần quét trước | Dưới 1 giây |
| Cuộn và chuyển màn khi đang quét | Không giật |
| Bộ nhớ khi giữ cây 1 triệu file | Dưới 300 MB |
