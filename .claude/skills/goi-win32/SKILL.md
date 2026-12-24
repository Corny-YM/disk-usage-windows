---
name: goi-win32
description: Viết hoặc sửa mã gọi Windows API từ Rust, gồm Win32, COM, Known Folder, liệt kê thư mục NTFS, Thùng rác, Restart Manager, Task Scheduler, registry. Dùng khi việc chạm vào crates/core/src/platform.
---

Mọi lời gọi Windows nằm trong `crates/core/src/platform/`. Bên ngoài chỉ thấy kiểu Rust thường.

## Cách làm

1. Đọc trang Microsoft Learn của hàm đó: giá trị trả về khi lỗi, ai giải phóng bộ nhớ, yêu cầu canh lề.
2. Dùng crate `windows`, chỉ bật đúng các feature cần.
3. Viết hàm bọc an toàn, nhỏ, trả về `Result`.
4. Viết test chạy trên file thật trong thư mục tạm.

## Quy tắc

- **Handle:** dùng `std::os::windows::io::OwnedHandle` hoặc kiểu có `Drop`. Không gọi `CloseHandle` rải rác. `CreateFileW` lỗi thì trả về `INVALID_HANDLE_VALUE`, không phải null.
- **Lỗi:** lấy `GetLastError` ngay sau lời gọi. `ERROR_NO_MORE_FILES` khi liệt kê là kết thúc bình thường.
- **Chuỗi:** `OsStrExt::encode_wide` rồi thêm số 0 ở cuối. Đọc về bằng `OsString::from_wide`. Không đi vòng qua `String`, vì tên file có thể không phải UTF-16 hợp lệ.
- **Đường dẫn:** thêm `\\?\` cho đường dẫn tuyệt đối; UNC thành `\\?\UNC\server\share`. Sau tiền tố này Windows không đổi `/` thành `\` và không xử lý `..`. Shell API thì ngược lại, thường không nhận `\\?\`.
- **Bộ đệm bản ghi:** `FILE_ID_BOTH_DIR_INFO` cần canh lề 8 byte. Cấp phát bằng `Vec<u64>`, không phải `Vec<u8>`. Đọc tên theo `FileNameLength` (tính bằng byte), không tìm số 0.
- **COM:** mỗi luồng tự `CoInitializeEx` và chỉ gọi `CoUninitialize` khi lần khởi tạo của mình thành công. Shell API dùng STA, trên luồng nền.
- **Bộ nhớ từ Shell:** chuỗi từ `SHGetKnownFolderPath` phải trả bằng `CoTaskMemFree`.
- **Tiến trình con:** thêm `CREATE_NO_WINDOW` qua `CommandExt::creation_flags`, nếu không sẽ nháy cửa sổ đen. Truyền tham số bằng `.arg()`, không ghép chuỗi rồi đưa cho `cmd`.
- **Chữ do Windows in ra** đổi theo ngôn ngữ máy. Dựa vào mã lỗi, không dựa vào chữ.

Mỗi khối `unsafe` có comment `// SAFETY:` nói rõ điều kiện nào được bảo đảm và nhờ đâu. Clippy đã bật kiểm tra này.

## Không làm

- Không mở file để đọc nội dung khi quét
- Không dùng `IFileOperation::DeleteItem`, `SHFileOperation` hay `DeleteFile` trên đường dẫn của người dùng
- Không yêu cầu quyền quản trị
- Không gọi API không có tài liệu khi chưa ghi vào `docs/quyet-dinh.md`
