---
name: quy-tac-don-dep
description: Thêm, sửa hoặc rà soát quy tắc gợi ý dọn dẹp và danh sách dữ liệu được bảo vệ. Dùng khi việc chạm vào cleanup, hoặc người dùng hỏi "xoá X có an toàn không", "thêm cache của Y".
---

Sai ở đây làm người dùng mất dữ liệu. Thiếu một gợi ý thì không sao; gợi ý nhầm thì có.

Danh mục chuẩn: `docs/specs/04-don-dep.md`.

## Thêm một quy tắc

1. **Tìm nguồn.** Tài liệu chính thức của công cụ nói đường dẫn này là gì và có tạo lại được không. Không có nguồn thì xem trên máy thật. Không có cả hai thì không thêm.
2. **Hỏi bốn câu:**
   - Xoá xong thì mất gì?
   - Lấy lại bằng lệnh nào, có cần mạng không?
   - Có ai lưu thứ tự làm ở đây không?
   - Công cụ có lệnh dọn riêng không? Có thì nên nhắc lệnh đó.
3. **Chọn mức.** Phân vân thì chọn mức thận trọng hơn. Có khả năng chứa dữ liệu người dùng thì ít nhất là `Review`.
4. **Viết quy tắc hẹp nhất.** `Local\npm-cache` chứ không phải "mọi thư mục có chữ cache".
5. **Viết lý do** cho người dùng, dưới 60 ký tự, nói cách lấy lại hoặc điều sẽ mất.
6. **Viết test:** khớp, gần giống nhưng không khớp, và không đè lên mục được bảo vệ.
7. **Cập nhật bảng** trong spec.

## Thêm dữ liệu được bảo vệ

Chỉ cần nghi ngờ hợp lý là đủ. Test đủ ba chiều: chính nó, mục con, thư mục cha. Thử thêm chữ hoa thường, junction và tên giống một phần (`Google` và `Googled`).

Không bao giờ gỡ hoặc thu hẹp một mục được bảo vệ khi người dùng chưa đồng ý rõ ràng.

## Rà soát

Khi xem lại mã trong `cleanup` hoặc `platform::recycle`, tìm:

- so đường dẫn bằng tiền tố chuỗi thay vì theo từng thành phần
- so sánh phân biệt hoa thường
- lỗi bị bỏ qua dẫn tới "coi như không được bảo vệ"
- đường đi tới Thùng rác mà không qua `protection`
- khoảng hở giữa lúc kiểm tra và lúc chuyển
