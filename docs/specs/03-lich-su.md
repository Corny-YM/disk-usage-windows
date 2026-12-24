# 03. Lịch sử và so sánh

## Lưu gì

Mỗi lần quét lưu tổng của những thư mục đáng kể, không lưu từng file. Nhờ vậy database vẫn nhỏ sau nhiều năm quét hằng ngày.

- Luôn lưu thư mục ở độ sâu 0, 1 và 2.
- Sâu hơn chỉ lưu khi từ 50 MB (hệ 1024) trở lên.

## Bảng

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA user_version = 1;

CREATE TABLE snapshots (
    id          INTEGER PRIMARY KEY,
    root        TEXT NOT NULL,     -- normalised: see below
    started_at  INTEGER NOT NULL,  -- unix seconds
    finished_at INTEGER NOT NULL,
    total_bytes INTEGER NOT NULL,
    file_count  INTEGER NOT NULL,
    error_count INTEGER NOT NULL,
    trigger     TEXT NOT NULL      -- 'manual' | 'schedule' | 'cli'
);

CREATE TABLE dir_sizes (
    snapshot_id INTEGER NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,     -- relative to root, '/' separated, '' is the root
    depth       INTEGER NOT NULL,
    bytes       INTEGER NOT NULL,
    files       INTEGER NOT NULL,
    PRIMARY KEY (snapshot_id, path)
) WITHOUT ROWID;

CREATE INDEX dir_sizes_path ON dir_sizes(path, snapshot_id);
```

`root` lưu theo đúng chữ hoa thường của ổ đĩa, bỏ tiền tố `\\?\`, bỏ `\` ở cuối trừ gốc ổ (`D:\`). Hai cách viết của cùng một nơi phải ra cùng một chuỗi.

Đổi cấu trúc bảng thì tăng `user_version` và viết bước nâng cấp. Không xoá dữ liệu cũ.

## So sánh

Mốc so sánh: lần trước, 24 giờ, 7 ngày, 30 ngày.

- Lấy lần quét cùng `root` gần nhất nhưng không muộn hơn mốc đó.
- Không có lần nào đủ cũ thì lấy lần cũ nhất, và giao diện ghi đúng ngày của lần đó.
- Chỉ có một lần quét thì chưa có gì để so.

Một thư mục không có trong bản chụp nghĩa là nó dưới 50 MB hoặc chưa tồn tại. Tính là 0 nhưng giao diện ghi "mới vượt 50 MB" thay vì con số tăng chính xác.

## Thu gọn kết quả

Khi `source/scanner/target` tăng 3 GB thì `source/scanner` và `source` cũng tăng 3 GB. Chỉ hiện thư mục gây ra thay đổi:

- Bỏ thay đổi dưới 10 MB.
- Bỏ thư mục cha nếu các con cùng chiều đã giải thích từ 80% thay đổi của nó.
- Hiện tối đa 5 mục tăng và 5 mục giảm, sắp theo độ lớn.

## Biểu đồ

Một điểm cho mỗi lần quét trong khoảng đang xem. Trên 60 điểm thì giữ lần quét cuối của mỗi ngày. Trục dung lượng không cần bắt đầu từ 0, nhưng nhãn trục phải ghi rõ số.

## Test

- Lưu rồi đọc lại ra đúng cây rút gọn
- Chọn đúng mốc khi có, khi thiếu và khi chỉ có một lần
- Thu gọn đúng: một con giải thích hết, nhiều con chia đều, thư mục biến mất
- Hai cách viết khác nhau của cùng một nơi dùng chung lịch sử
