# 01. Kiến trúc

```
crates/app (DiskUsage.exe)      crates/cli (diskusage-cli.exe)
            \                      /
             \                    /
                 crates/core
   scan  tree  store  history  cleanup  settings  format  paths
                      |
                 core::platform
                      |
        Win32, Shell COM, Task Scheduler
```

## Module trong core

| Module | Việc | Mốc |
|---|---|---|
| `format` | Dung lượng, thời gian thành chữ tiếng Việt | Có sẵn phần dung lượng |
| `paths` | Thư mục dữ liệu của app | Có sẵn |
| `platform` | Mọi lời gọi Windows | M1 |
| `tree` | Cây dung lượng trong bộ nhớ | M1 |
| `scan` | Quét song song, tiến độ, dừng | M1 |
| `settings` | Đọc và ghi `settings.json` | M2 |
| `store` | SQLite | M2 |
| `history` | So sánh các lần quét | M2 |
| `cleanup` | Quy tắc và danh sách bảo vệ | M4 |

## Lớp platform

Các hàm công khai, chữ ký có thể chỉnh khi làm:

```rust
pub fn known_folders() -> Result<KnownFolders>; // profile, local, roaming, downloads
pub fn volumes() -> Result<Vec<Volume>>;        // letter, label, total, free, kind, file system
pub fn list_dir(path: &Path, each: impl FnMut(Entry)) -> io::Result<()>;
pub fn reveal(paths: &[PathBuf]) -> Result<()>; // select in Explorer
pub fn recycle(path: &Path) -> Result<(), RecycleError>;
pub fn who_locks(path: &Path) -> Vec<String>;   // program names
pub mod schedule;                               // install, remove, status
```

Mã nằm ngoài `platform` không được `use windows::*`. Nhờ vậy phần còn lại test được bằng dữ liệu giả.

## Kiểu dữ liệu chính

```rust
pub enum NodeKind { Dir, File, Other } // Other: small items folded together

pub struct Node {
    pub name: String,
    pub kind: NodeKind,
    pub size: u64,           // allocated bytes, descendants included
    pub files: u64,
    pub children: Vec<Node>, // largest first
}
```

File dưới 1 MB trong một thư mục gộp thành một nút `Other`. Nếu không, cây của thư mục người dùng có hàng trăm nghìn nút.

Tên file Windows có thể chứa UTF-16 không hợp lệ. Cây lưu tên để hiển thị; khi cần đường dẫn thật mà tên không chuyển đổi được trọn vẹn thì coi mục đó là chỉ xem.

## Luồng của một lần quét

1. Người dùng bấm Quét, hoặc Task Scheduler gọi `--background-scan`.
2. `scan` chạy ở luồng nền, cập nhật bộ đếm atomic; giao diện đọc bộ đếm theo từng khung hình.
3. `store` lưu một bản chụp rút gọn.
4. `cleanup` so cây với quy tắc.
5. Giao diện nhận cây đầy đủ qua `cx.spawn`. Lần quét nền thoát sau bước 3.

Mở app thì dựng lại cây rút gọn từ SQLite để hiện ngay. Muốn đi sâu hơn mức đã lưu thì quét lại.

## Hai tiến trình cùng lúc

App đang mở và lần quét nền có thể chạy đồng thời. Dùng named mutex `Local\DiskUsage.Scan.<mã của thư mục dữ liệu>`, nên lần chạy thử với `DISKUSAGE_DATA_DIR` riêng không phải chờ app thật: lần quét nền thấy đang có quét thì thoát, app thấy đang có quét nền thì báo và chờ. SQLite mở WAL với `busy_timeout`.

## File của app

Trong `%LOCALAPPDATA%\DiskUsage`:

| File | Nội dung |
|---|---|
| `history.db` | Lịch sử quét |
| `settings.json` | Nơi quét, lịch |
| `scan.log` | Kết quả các lần quét nền, giữ tối đa 1 MB |

Biến môi trường `DISKUSAGE_DATA_DIR` đổi chỗ này, dùng cho test.
