# 02. Bộ quét

Đo dung lượng **đã cấp phát trên đĩa** của mỗi thư mục, tương ứng "Size on disk" trong Explorer.

## Cách liệt kê

Mở thư mục bằng `CreateFileW`:

- quyền `FILE_LIST_DIRECTORY`
- chia sẻ đọc, ghi và xoá, để không cản chương trình khác
- cờ `FILE_FLAG_BACKUP_SEMANTICS`

Rồi gọi `GetFileInformationByHandleEx` với `FileIdBothDirectoryRestartInfo` lần đầu và `FileIdBothDirectoryInfo` các lần sau, bộ đệm 64 KB, tới khi gặp `ERROR_NO_MORE_FILES`. Mỗi bản ghi có sẵn tên, thuộc tính, `AllocationSize`, `EndOfFile`, `LastWriteTime` và `FileId`, nên không phải mở từng file.

Bộ đệm phải canh lề 8 byte. Bỏ qua `.` và `..`. Bản ghi kế tiếp nằm ở `NextEntryOffset`; bằng 0 là hết.

Thư mục con chạy song song bằng rayon, mỗi bộ xử lý một luồng, gặp đâu đọc đó. Ổ cứng quay thì khác, xem dưới đây.

## Ổ cứng quay

Đọc mỗi thư mục là một hai lần đọc 4 KB rải rác. SSD không ngại, còn ổ quay phải chờ đầu đọc nên thứ tự đọc quyết định tốc độ.

Nhận biết bằng `IOCTL_STORAGE_QUERY_PROPERTY` với `StorageDeviceSeekPenaltyProperty`, mở ổ với quyền truy cập 0 nên không cần quản trị. Ổ không trả lời (nhiều hộp USB) thì coi như SSD. Với ổ quay:

- **Đọc theo vị trí.** Hàng chờ xếp theo 48 bit thấp của `FileId`, tức chỗ của thư mục trong bảng MFT. Đọc một chiều từ đầu tới cuối, hết thì quay lại từ đầu. Vì vậy các thư mục gần gốc thường xong muộn, và màn Đang quét hiện thư mục đã xong chậm hơn so với SSD.
- **32 luồng**, bằng số lệnh ổ SATA xếp hàng được.
- **Không để Windows ghi giờ truy cập.** Khi tính năng này đang bật, liệt kê thư mục nào là Windows ghi lại giờ truy cập của thư mục đó. Mở thêm quyền `FILE_WRITE_ATTRIBUTES` rồi gọi `SetFileTime` với giờ truy cập `0xFFFFFFFF` hai nửa là cách Microsoft mô tả để tắt việc ghi cho riêng handle đó. Không được cấp quyền thì mở như thường. Không dùng cho SSD: lợi ít, mà xin quyền ghi có thể làm tính năng chống mã độc tống tiền của Windows chú ý.

Đo ngày 24/12/2026 trên ST1000LM035 (1 TB, 5400 vòng/phút), bốn cách thay phiên nhau mỗi 2 giây trên cùng một hàng chờ, 9 lượt, tính theo thư mục mỗi giây:

| Cách | Trung vị | Thấp nhất |
|---|---|---|
| Gặp đâu đọc đó, 8 luồng (cũ) | 83 | 15 |
| Theo vị trí, 8 luồng | 89 | 24 |
| Theo vị trí, 16 luồng | 181 | 36 |
| Theo vị trí, 32 luồng | 248 | 163 |

Số liệu dao động mạnh vì bản thân ổ này lúc nhanh lúc chậm, có lúc một lần đọc mất gần 1 giây dù không ai quét.

## Trường hợp đặc biệt

| Trường hợp | Nhận biết | Xử lý |
|---|---|---|
| Junction, symlink, ổ gắn vào thư mục | `FILE_ATTRIBUTE_REPARSE_POINT` và tag có bit `0x20000000` (name surrogate) | Không đi vào, tính 0 |
| Thư mục OneDrive | Có reparse tag nhưng không phải name surrogate | Đi vào bình thường |
| File chỉ có trên mây | `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` | Chỉ dùng số có sẵn trong bản ghi, tuyệt đối không mở |
| Thư mục chưa đồng bộ về máy | `FILE_ATTRIBUTE_RECALL_ON_OPEN` | Không đi vào, tính 0 |
| Hard link | `FileId` đã gặp trên cùng ổ | Tính cho đường dẫn đứng trước theo thứ tự tên, các chỗ khác tính 0. Xét sau khi quét xong, vì xét ngay lúc quét song song thì mỗi lần tính cho một thư mục khác nhau và màn Thay đổi báo sai |
| File rất nhỏ nằm trong MFT | `AllocationSize` không chia hết cho 512 | Tính 0, giống Explorer |
| Thư mục lồng quá 512 tầng | | Không đi vào, đếm vào `errors` |
| File nén NTFS hoặc file thưa | `FILE_ATTRIBUTE_COMPRESSED`, `FILE_ATTRIBUTE_SPARSE_FILE` | Lấy số từ `GetCompressedFileSizeW` |
| Đường dẫn dài hơn 260 ký tự | | Mọi lời gọi dùng tiền tố `\\?\` và dấu `\` |
| Không có quyền đọc | `ERROR_ACCESS_DENIED` | Đếm vào `errors`, đi tiếp |
| File biến mất giữa chừng | Lỗi không tìm thấy | Bỏ qua |
| exFAT, FAT32, ổ mạng | Tên hệ thống file, loại ổ | Dùng `std::fs`, làm tròn theo cluster, không khử hard link |
| ReFS | Tên hệ thống file | Liệt kê theo lô, không khử hard link vì `FileId` 64 bit có thể trùng |
| Ổ mạng | `DRIVE_REMOTE` | Không gợi ý sẵn; người dùng vẫn chọn được |

Theo tài liệu Microsoft, khi mục là reparse point thì trường `EaSize` của bản ghi chứa reparse tag. Xác nhận bằng test với junction thật.

Đã xác nhận trên máy thật ngày 24/12/2026 (Windows 11 build 22631, NTFS):

- [x] Reparse tag nằm trong `EaSize`: test với junction thật
- [x] Liệt kê thư mục OneDrive không làm đổi trạng thái file từ "trên mây" sang "trên máy". Mẫu nhỏ: 3 file, trong đó 1 file chỉ có trên mây, thuộc tính giữ nguyên `0x401620`
- [x] `AllocationSize` của file thường khớp "Size on disk", so với hộp Properties của Explorer
- [x] Quét 1,19 triệu file dùng tối đa 92 MB bộ nhớ, đã gồm `FileId`, nên nhớ mọi file, không cần ngưỡng 64 KB

Chưa thử trên ổ exFAT hay ổ mạng thật; đường dự phòng mới chỉ được so với đường chính trên NTFS.

## Tiến độ

```rust
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
    pub cancel: AtomicBool,
    // plus the most recently finished folder, at most 3 levels deep
}
```

- Phần trăm = `bytes` chia cho tổng của lần quét trước cùng nơi. Chưa có lần nào thì chia cho dung lượng đã dùng của ổ. Tối đa 99% cho tới khi xong hẳn.
- `cancel` được kiểm tra ở mỗi thư mục. Bấm dừng thì app phản hồi trong 200 ms và không lưu gì.

## Test

Tạo cây trong thư mục tạm, không dùng dữ liệu thật:

- hard link không bị tính hai lần
- junction trỏ ngược lên thư mục cha không gây lặp (`cmd /c mklink /J`, không cần quyền quản trị)
- đường dẫn dài hơn 300 ký tự
- file thưa tạo bằng `fsutil sparse setflag`
- tên tiếng Việt, dấu cách và emoji
- dừng giữa chừng trả về đúng trạng thái
- tổng của cha bằng tổng của con cộng phần riêng

## Hiệu năng

Đo bằng bản release, chạy hai lần và ghi lần thứ hai. Defender quét lần đầu nên lần đầu luôn chậm hơn. Chỉ tối ưu sau khi có số đo.
