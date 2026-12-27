# 06. Lịch tự quét

Quét nền mỗi ngày vào các giờ người dùng chọn, kể cả khi app đang đóng. Có lịch thì màn Thay đổi mới có đủ dữ liệu để so sánh.

## Cài đặt

Trong `settings.json`:

```json
{
  "version": 1,
  "places": ["C:\\Users\\Corny-YM", "D:\\"],
  "schedule": {
    "enabled": true,
    "hours": [9, 21],
    "places": ["C:\\Users\\Corny-YM"],
    "skip_on_battery": true
  }
}
```

Ghi vào file tạm rồi đổi tên, để mất điện giữa chừng không làm hỏng. File hỏng thì đổi tên thành `settings.bad.json`, dùng mặc định và báo cho người dùng.

## Tác vụ

Một tác vụ duy nhất cho mỗi người dùng, tên `DiskUsage-<tên người dùng>`. Tên có tên người dùng vì các tài khoản trên máy dùng chung không gian tên.

| Thuộc tính | Giá trị |
|---|---|
| Trigger | Một `CalendarTrigger` hằng ngày cho mỗi giờ đã chọn |
| Principal | Người dùng hiện tại, `InteractiveToken`, `LeastPrivilege` |
| Action | Đường dẫn đầy đủ của `DiskUsage.exe`, tham số `--background-scan` |
| `StartWhenAvailable` | `true`, để quét bù khi máy tắt hoặc ngủ đúng giờ |
| `DisallowStartIfOnBatteries`, `StopIfGoingOnBatteries` | Theo `skip_on_battery` |
| `MultipleInstancesPolicy` | `IgnoreNew` |
| `ExecutionTimeLimit` | `PT1H` |
| `Priority` | `7` |
| `StartBoundary` | Lần kế tiếp của giờ đó. Không đặt vào lúc đã qua, để Windows khỏi coi là lỡ giờ và quét ngay khi vừa lưu |

`InteractiveToken` nghĩa là chỉ chạy khi người dùng đang đăng nhập, đổi lại không cần mật khẩu hay quyền quản trị.

## Cách đăng ký

Sinh XML rồi gọi `schtasks /Create /TN <tên> /XML <file> /F`. Cách này test được phần sinh XML mà không cần chạm vào Windows.

- File XML ghi UTF-16 LE có BOM.
- Chạy `schtasks` với `CREATE_NO_WINDOW`.
- Escape đường dẫn và tên người dùng khi đưa vào XML.
- Không đọc chữ `schtasks` in ra để suy trạng thái, vì chữ đổi theo ngôn ngữ của Windows. Dùng mã thoát và `/Query /TN <tên> /XML`.
- Tắt lịch thì `schtasks /Delete /TN <tên> /F`.

Mỗi lần app mở, so tác vụ với `settings.json` và đường dẫn `.exe` hiện tại. Lệch thì sửa lại, ví dụ khi người dùng chuyển app sang chỗ khác. `schtasks` in XML bằng bảng mã cũ nên chữ tiếng Việt bị mất; phần còn lại của đường dẫn phải khớp.

Khi có `DISKUSAGE_DATA_DIR` thì tác vụ mang tên khác, `DiskUsage-<tên người dùng>-thu`, và nhận thêm `--data-dir "<thư mục>"`. Nhờ vậy chạy thử không đụng tới lịch thật.

## `--background-scan`

- Kiểm tra tham số này trước khi khởi tạo gpui. Không tạo cửa sổ nào.
- Lấy mutex quét; đang có lần quét khác thì ghi log và thoát với mã 0.
- Quét lần lượt từng nơi trong `schedule.places` với `trigger = 'schedule'`.
- Nơi không tồn tại, như ổ rời đã rút, thì ghi log và bỏ qua.
- Ghi kết quả vào `scan.log`.
- Không gửi gì, không xoá gì.

Màn hình "Lần gần nhất" đọc từ `history.db`, không đọc từ Task Scheduler.

## Test

- XML đúng với 0, 1 và 24 giờ; có dấu `&` và chữ tiếng Việt trong đường dẫn
- Đọc và ghi lại `settings.json`, file hỏng, file từ phiên bản mới hơn
- Một tác vụ thử đăng ký thật với Windows, đọc lại, đổi giờ rồi xoá
- `--background-scan` không khởi tạo giao diện
