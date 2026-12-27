# 05. Xoá an toàn

App chỉ có một cách bỏ đi một thứ: chuyển vào Thùng rác. Không vào được thì mục đó ở nguyên chỗ cũ. Xoá hẳn chỉ có hai chỗ, đều phải xác nhận riêng: mục Thùng rác không đủ chỗ, và nút "Dọn sạch Thùng rác".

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
    InUse(Vec<String>), // programs that can be closed, may be empty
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
| Quá lớn cho Thùng rác | Giữ nguyên. Với Docker thì hiện lệnh `docker system prune`; mục khác thì có nút mở trong Explorer và nút "Xoá hẳn" |
| Thùng rác sắp đầy | Giữ nguyên. Khi đầy, Windows tự xoá hẳn đồ cũ trong Thùng rác, nên app không chuyển thêm mà mời người dùng dọn Thùng rác trước, hoặc xoá hẳn mục này |
| Đang được dùng | Giữ nguyên, nêu tối đa 3 chương trình đóng được, có nút "Thử lại". Không nêu Explorer, dịch vụ, tiến trình của Windows hay chính app này |
| Cache đổ bóng có file đang mở | Chuyển các file còn lại, nói đã chuyển bao nhiêu và còn bao nhiêu. Không coi là lỗi, không có "Thử lại" |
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

### Chuyển từng file

`Item::piecemeal` chỉ bật cho cache đổ bóng. Từng file đi qua `cleanup::protection` rồi `platform::recycle`; các thư mục ở lại. `Moved` cho biết phần đã chuyển (`size`) và phần còn lại (`left`, `left_files`). Không chuyển được file nào thì trả về lỗi của file đầu tiên.

## Xoá hẳn khi Thùng rác không đủ chỗ

Chỉ mời khi lỗi là `TooLarge` hoặc `BinFull`, và mục không có lệnh dọn riêng. Còn mục khác chuyển được thì chuyển trước, hộp kết quả mới mời xoá hẳn phần còn lại.

1. Nút "Xoá hẳn 8,8 GB…" chỉ mở hộp hỏi, không xoá.
2. Hộp hỏi liệt kê từng mục, nói không khôi phục được. "Huỷ" giữ tiêu điểm nên bấm Enter hai lần liền không xoá gì.
3. `cleanup::erase` kiểm tra lại như khi chuyển: còn đúng loại, không được bảo vệ, mục Temp đủ 24 giờ. Lỗi khác ngoài thiếu chỗ thì không xoá.
4. Thư mục được đổi tên sang `.disk-usage-dang-xoa-<pid>` cạnh đó rồi mới xoá. Windows không cho đổi tên khi có file đang mở bên trong, nên biết ngay là đang được dùng mà chưa mất gì. Còn sót thì đổi lại tên cũ.
5. Cache đổ bóng xoá từng file như khi chuyển, thư mục ở lại.
6. Liên kết thì chỉ xoá chính liên kết, không đụng nơi nó trỏ tới.

## Dọn sạch Thùng rác

Nút ở góc màn Dọn dẹp, chỉ hiện khi Thùng rác có đồ, và ở hộp kết quả sau khi chuyển.

1. Bấm nút thì app đọc lại Thùng rác bằng `SHQueryRecycleBin` cho mọi ổ.
2. Hộp hỏi lại nêu số mục, dung lượng, nói rõ gồm cả thứ xoá ngoài app và không khôi phục được. Có đường mở Thùng rác để xem trước. Nút "Huỷ" giữ tiêu điểm.
3. Xác nhận thì gọi `SHEmptyRecycleBin`, hiện tiến trình trong lúc chờ (xem `07-giao-dien.md`), rồi đọc lại Thùng rác và dung lượng trống của mọi nơi quét.
4. Còn sót thì nói còn bao nhiêu. Không đọc được Thùng rác thì không cho xoá.

## Test

- Test không bao giờ dọn Thùng rác thật: `emptying::Bin::REAL` trong bản test không gọi Windows

- Test tự động chỉ chuyển file do chính test tạo trong thư mục tạm
- `RecycleError` cho mục không tồn tại và mục được bảo vệ
- Một mục lỗi giữa danh sách không làm hỏng các mục khác
- `erase`: file chỉ đọc, thư mục đang dùng thì còn nguyên cả thư mục, không theo junction, không đụng thứ được bảo vệ
- File đang mở bởi chính test trả về `InUse` hoặc lỗi rõ ràng, và file còn nguyên
