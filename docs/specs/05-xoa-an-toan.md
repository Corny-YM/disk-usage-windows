# 05. Xoá an toàn

App chỉ có một cách bỏ đi một thứ: chuyển vào Thùng rác. Không vào được thì mục đó ở nguyên chỗ cũ.

## Trình tự

1. Người dùng chọn mục và bấm "Chuyển vào Thùng rác".
2. Hộp xác nhận chia mục theo mức an toàn, ghi rõ dung lượng và những mục sẽ được giữ nguyên.
3. Người dùng xác nhận.
4. Với từng mục, ngay trước khi chuyển:
   - còn tồn tại, và vẫn là cùng loại (file hay thư mục) như lúc quét
   - qua `cleanup::protection` một lần nữa
   - nếu là mục trong `Local\Temp`, vẫn không đổi trong 24 giờ
5. Chuyển từng mục một. Một mục lỗi không dừng các mục sau.
6. Hộp kết quả nói bao nhiêu mục đã chuyển, mục nào không và vì sao.
7. Bớt dung lượng các mục đã chuyển khỏi cây đang hiện.

Dung lượng trống của ổ **chưa tăng** cho tới khi dọn sạch Thùng rác. Hộp xác nhận và hộp kết quả đều phải nói điều này.

## Thực hiện

Dùng `trash::delete` từ 5.4.2, bọc trong `platform::recycle`. Lý do chọn phiên bản này nằm trong `docs/quyet-dinh.md`.

```rust
pub enum RecycleError {
    TooLarge,           // does not fit the Recycle Bin of that drive
    BinFull,            // fits only if Windows drops older things for good
    InUse(Vec<String>), // program names, may be empty
    NoRecycleBin,       // network share, some removable drives
    Gone,               // missing or changed since the scan
    Fresh,              // in Temp and changed in the last 24 hours
    Protected(Shield),  // says what is protected, and whether inside
    Denied,
    Other(String),
}
```

COM chạy trên luồng nền riêng, không phải luồng giao diện.

## Từng tình huống

| Tình huống | App làm gì |
|---|---|
| Quá lớn cho Thùng rác | Giữ nguyên. Với Docker thì hiện lệnh `docker system prune`; mục khác thì có nút mở trong Explorer |
| Thùng rác sắp đầy | Giữ nguyên. Khi đầy, Windows tự xoá hẳn đồ cũ trong Thùng rác, nên app không chuyển thêm mà mời người dùng dọn Thùng rác trước |
| Đang được dùng | Giữ nguyên, nêu tên chương trình, có nút "Thử lại" |
| Đã đổi hoặc biến mất | Bỏ qua, gợi ý quét lại |
| Ổ không có Thùng rác | Không hiện nút xoá, chỉ có "Mở trong Explorer" |
| Được bảo vệ | Nút bị tắt, có dòng giải thích |

Màn Duyệt và Dọn dẹp chỉ cho chuyển khi cây đang hiện là của lần quét trong phiên này; nếu không thì mời quét lại.

### Đoán trước mục quá lớn

Sức chứa Thùng rác từng ổ nằm trong registry, dưới `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{GUID}`, giá trị `MaxCapacity` tính bằng MB. Đây là chi tiết không được Microsoft cam kết, nên chỉ dùng để **báo trước**. Quyết định cuối vẫn là kết quả của lần chuyển thật. Lượng đang có trong Thùng rác lấy bằng `SHQueryRecycleBin`; đang có cộng thêm mục sắp chuyển vượt `MaxCapacity` thì là `BinFull`.

Cũng ở đó, `NukeOnDelete = 1` nghĩa là người dùng đã tắt Thùng rác cho ổ này. Gặp giá trị này thì coi như ổ không có Thùng rác. App xem giá trị này trước và không gọi `trash` khi nó bật. **Chưa thử trên máy thật:** muốn thử phải đổi cài đặt Thùng rác của người dùng.

Thư mục có file đang mở bên trong trả về `COPYENGINE_E_SHARING_VIOLATION_DEST`, không phải `..._SRC`. Cả hai đều là "đang được dùng".

### Tìm chương trình đang giữ file

Dùng Restart Manager: `RmStartSession`, `RmRegisterResources`, `RmGetList`, `RmEndSession`. API này nhận **file**, không nhận thư mục. Với thư mục, đăng ký tối đa 500 file bên trong, ưu tiên `.exe`, `.dll`, `.db` và file mới ghi. Không tìm ra thì nói "một chương trình đang dùng mục này", không đoán tên. Không bao giờ tự đóng chương trình.

## Test

- Test tự động chỉ chuyển file do chính test tạo trong thư mục tạm
- `RecycleError` cho mục không tồn tại và mục được bảo vệ
- Một mục lỗi giữa danh sách không làm hỏng các mục khác
- File đang mở bởi chính test trả về `InUse` hoặc lỗi rõ ràng, và file còn nguyên
