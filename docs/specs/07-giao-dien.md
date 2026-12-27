# 07. Giao diện

Ảnh từng màn ở `docs/design/*.png`, màu và kích thước ở `docs/design/tokens.md`. Ảnh dùng dữ liệu ví dụ và font Inter; app thật dùng Segoe UI nên chữ rộng hẹp khác một chút.

Ảnh là chuẩn về bố cục. File này là chuẩn về hành vi và những trạng thái ảnh không vẽ.

## Cửa sổ

- Mặc định 1120 × 720, nhỏ nhất 880 × 600. Nhớ kích thước và vị trí lần trước; vị trí nằm ngoài màn hình thì đưa về giữa.
- Tự vẽ thanh tiêu đề bằng `TitleBar`, nút cửa sổ kiểu Windows, hỗ trợ Snap.
- Sáng hoặc tối theo Windows, đổi ngay khi người dùng đổi.
- Thanh bên rộng 232. Nội dung cuộn riêng, thanh bên đứng yên.

## Thanh bên

Nút quét, bốn màn (Ổ đĩa, Duyệt, Thay đổi, Dọn dẹp), danh sách nơi quét kèm thanh dung lượng, "Thêm nơi quét", và Lịch tự quét ở dưới cùng.

- Nút quét ghi nơi đang chọn: "Quét C:", hoặc "Quét <tên thư mục>".
- Chọn nơi khác thì mọi màn đổi theo nơi đó.
- Thanh dung lượng: xanh khi dùng dưới 80%, cam từ 80%, đỏ từ 95%.
- Ổ đang không có mặt thì hiện mờ, vẫn xem được lịch sử.

## Các màn

### Ổ đĩa (`01-o-dia.png`, `10-o-dia-toi.png`)

Phần trăm đã dùng, dung lượng trống, mức tăng trong 7 ngày, thanh chia theo thư mục cấp một, lối vào Dọn dẹp.

- Thanh chia: tối đa 4 thư mục lớn nhất, "Thư mục người dùng khác", phần còn lại của ổ, rồi phần trống. Bấm vào một phần để mở Duyệt tại đó.
- Phần còn lại của ổ = đã dùng trừ tổng đã quét. Ra số âm thì ẩn phần này.
- Chưa có mốc 7 ngày thì ẩn viên "Tăng…". Giảm thì dùng màu xanh và chữ "Giảm".

### Duyệt (`02-duyet.png`)

Bảng thư mục và file, lớn nhất trước.

- Bấm đúp hoặc Enter để vào thư mục. Alt+↑, Backspace hoặc nút mũi tên để lên. Đường dẫn bấm được.
- Bấm để chọn, Ctrl+bấm chọn thêm, Shift+bấm chọn dải, Ctrl+A chọn hết. Mục gộp không chọn được. Chọn trúng mục được bảo vệ thì nút chuyển vào Thùng rác tắt và nói lý do.
- Bảng dùng danh sách ảo, chịu được 10.000 dòng.
- Dữ liệu từ lần quét trước chỉ có thư mục lớn. Ở mức thấp nhất hiện "Quét lại để xem chi tiết" kèm nút quét.
- Chuột phải: Mở trong Explorer, Sao chép đường dẫn, Chuyển vào Thùng rác.

### Thay đổi (`03-thay-doi.png`)

Tổng thay đổi, biểu đồ, thư mục tăng và giảm nhiều nhất. Cách tính ở `03-lich-su.md`.

- Mới có một lần quét: "Quét thêm một lần nữa để so sánh", kèm nút bật lịch.
- Không có gì đáng kể: "Không có thay đổi nào trên 10 MB".

### Dọn dẹp (`04-don-dep.png`)

Bốn thẻ thư mục theo mức an toàn, danh sách của thẻ đang mở, thanh tổng ở dưới.

- Mở màn thì chọn sẵn nhóm An toàn và không chọn gì ở hai nhóm kia. Ảnh vẽ cảnh người dùng đã chọn thêm.
- Lựa chọn giữ nguyên khi chuyển thẻ. Thanh tổng cộng mọi thẻ.
- Thẻ Được bảo vệ chỉ để xem, không có ô chọn.
- Bàn phím trong danh sách: ↑ ↓ để đi, Space để chọn, Enter để mở mục đó ở màn Duyệt, Ctrl+A chọn cả nhóm.
- Bấm vào dòng đường dẫn thì mở thư mục đó trong Explorer, không tích chọn. Bấm chỗ khác trên dòng thì tích chọn. Thẻ Được bảo vệ cũng vậy.
- Dưới dung lượng ghi ngày thay đổi gần nhất của các file bên trong: "Đổi hôm nay", "Đổi ngày 17/12". Rê chuột để xem giờ chính xác.
- Góc trên có "Dọn sạch Thùng rác" kèm dung lượng khi Thùng rác có đồ.
- Không có gợi ý: "Không có gì cần dọn".
- Dữ liệu không phải từ lần quét trong phiên này thì yêu cầu quét lại trước khi dọn.

### Lần mở đầu (`05-lan-mo-dau.png`)

Hiện khi chưa có nơi quét nào. Chọn sẵn thư mục người dùng. Mỗi ổ cố định khác một dòng. Chưa chọn gì thì nút "Bắt đầu quét" bị tắt.

"Thêm nơi quét" mở cùng màn này, có nút quay lại.

### Đang quét (`06-dang-quet.png`)

Vòng tiến độ, số file, số thư mục, thời gian đã chạy và còn lại, số thư mục không đọc được, nút dừng, các thư mục vừa quét xong trôi lên.

- Chuyển sang màn khác khi đang quét được. Nút quét trên thanh bên thành "Đang quét C:" và bấm vào để quay lại.
- Không có thư mục nào bị chặn thì ẩn dòng đó.
- Dừng: quay về màn trước, giữ dữ liệu cũ.
- Lỗi cả lần quét: nêu lý do, có nút thử lại.

### Lịch tự quét (`07-lich-tu-quet.png`)

Bật tắt, 24 nút giờ, nơi quét, tuỳ chọn pin, câu tóm tắt, nút lưu.

- Nút Lưu chỉ bật khi có thay đổi.
- Bật mà không chọn giờ hoặc nơi nào thì không lưu được và nói rõ thiếu gì.
- Lưu lỗi thì giữ nguyên lựa chọn và nêu lý do.

### Xác nhận và kết quả (`08-xac-nhan-xoa.png`, `09-muc-dang-duoc-dung.png`)

Hành vi ở `05-xoa-an-toan.md`. Mở hộp thoại thì tiêu điểm nằm ở "Huỷ", không phải ở nút đỏ. Esc để huỷ.

## Phím tắt

| Phím | Việc |
|---|---|
| Ctrl+R, F5 | Quét nơi đang chọn |
| Ctrl+1 đến Ctrl+4 | Ổ đĩa, Duyệt, Thay đổi, Dọn dẹp |
| Alt+↑, Backspace | Lên thư mục cha |
| Enter | Mở mục đang chọn |
| Delete | Mở hộp xác nhận chuyển vào Thùng rác |
| Esc | Bỏ chọn, đóng hộp thoại |
| Ctrl+Q | Thoát |

## Chữ trong app

- Gọi người dùng là "bạn". Câu ngắn, động từ trước: "Chuyển vào Thùng rác", "Dừng quét".
- Nút ghi đúng việc sẽ làm, kèm số khi có: "Chuyển 5 mục, 20,0 GB".
- Lỗi nói chuyện gì xảy ra và làm gì tiếp. Không hiện mã lỗi trần.
- Không dùng "xoá" khi thật ra là chuyển vào Thùng rác.

## Tiếp cận

- Mọi thứ bấm được thì tới được bằng Tab, có viền tiêu điểm rõ.
- Chữ có độ tương phản từ 4,5:1.
- Màu không phải dấu hiệu duy nhất: mức an toàn luôn kèm chữ.
- Windows tắt hiệu ứng động (`SPI_GETCLIENTAREAANIMATION`) thì bỏ chuyển động ở màn quét.
- Chữ to 150% không bị cắt.

## Khi phải đợi

Áp dụng cho mọi việc có thể quá nửa giây, kể cả tính năng thêm sau này.

| Biết tổng khối lượng | Hiện gì |
|---|---|
| Có | Phần trăm, "3,9 GB trên 9,0 GB", thanh tiến trình, "Đã chạy 0:11", "Còn khoảng 15 giây" |
| Không | Thanh chạy qua lại và "Đã chạy 0:11". Nửa giây đầu chưa hiện để khỏi nháy |

- Thời gian còn lại do `core::pace::Pace` tính, chủ yếu theo tốc độ 30 giây gần nhất. 3 giây đầu, hoặc đứng yên từ 10 giây, thì ghi "Đang ước tính thời gian còn lại".
- Phần trăm không lùi và dừng ở 99% cho tới khi xong thật.
- Không dừng giữa chừng được thì nói trước. Dừng được thì có nút.
- Phần vẽ dùng chung: `dialog::progress`, `ui::progress_bar`, `ui::waiting`. Gọi `Dialog::begin` và `keep_time` khi bắt đầu đợi.

| Việc | Tiến trình tính theo |
|---|---|
| Quét | Tổng của lần quét trước, hoặc dung lượng đã dùng của ổ. Quét một thư mục lần đầu thì không có gì để đoán nên nói thẳng là chưa ước tính được |
| Chuyển vào Thùng rác, xoá hẳn | Dung lượng các mục đã xong |
| Dọn sạch Thùng rác | Windows không báo tiến trình. Lấy số lớn hơn giữa dung lượng trống tăng thêm và phần Thùng rác đã vơi |
| Kiểm tra trước khi chuyển, xem Thùng rác, tìm thứ dọn được | Không biết tổng |
