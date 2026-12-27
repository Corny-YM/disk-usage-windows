# Disk Usage cho Windows

Xem thư mục nào chiếm ổ đĩa, thư mục nào đang phình ra và dọn những thứ an toàn. Dành cho Windows 10 22H2 và Windows 11 (x64).

> **Lấy ý tưởng từ [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage) của [@hudy9x](https://github.com/hudy9x).**
> App gốc chỉ hỗ trợ macOS. Repo này làm một app tương tự cho Windows, viết mới chứ không phải fork. Dùng Mac thì hãy tải app gốc. Chi tiết ở phần [Nguồn tham khảo](#nguồn-tham-khảo).

## Tải về và cài

### [⬇ Tải Disk Usage cho Windows](https://github.com/Corny-YM/disk-usage-windows/releases/latest/download/DiskUsage-setup.exe)

1. Bấm link trên để tải `DiskUsage-setup.exe`.
2. Mở file vừa tải và bấm qua các bước. Không cần quyền quản trị, không cần cài thêm gì khác.
3. Mở **Disk Usage** từ Start Menu.

Không muốn cài thì tải [bản zip](https://github.com/Corny-YM/disk-usage-windows/releases/latest/download/DiskUsage-x64.zip), giải nén rồi mở `DiskUsage.exe`. Các phiên bản cũ và thay đổi của từng bản nằm ở [trang Releases](https://github.com/Corny-YM/disk-usage-windows/releases).

![Màn Ổ đĩa: còn trống bao nhiêu và thư mục nào chiếm nhiều nhất](docs/images/o-dia.png)

<details>
<summary>Xem ảnh từng bước cài</summary>

| 1. Chọn nơi cài, thường cứ để nguyên | 2. Tích nếu muốn có lối tắt ngoài Desktop |
|---|---|
| ![Bộ cài hỏi vị trí cài đặt](docs/images/cai-dat-1.png) | ![Bộ cài hỏi có tạo lối tắt trên Desktop không](docs/images/cai-dat-2.png) |
| **3. Bấm Cài đặt** | **4. Bấm Hoàn tất để mở app** |
| ![Bộ cài tóm tắt trước khi cài](docs/images/cai-dat-3.png) | ![Bộ cài báo đã xong](docs/images/cai-dat-4.png) |

</details>

### Windows cảnh báo khi mở file

App chưa có chữ ký số nên SmartScreen có thể hiện "Windows protected your PC". Trước khi chạy file tải từ trang Releases, hãy kiểm tra nó đúng là file đã phát hành. Mở PowerShell trong thư mục tải về:

```powershell
Get-FileHash .\DiskUsage-setup.exe
```

So dòng `Hash` với nội dung file `.sha256` cùng tên trên trang Releases, không phân biệt chữ hoa chữ thường. Giống nhau thì bấm **More info > Run anyway** để mở. Khác nhau thì đừng chạy, tải lại từ trang Releases. Không cần tắt SmartScreen hay phần mềm diệt virus.

## Cập nhật

App không tự kiểm tra bản mới, vì app không kết nối mạng. Khi có bản mới:

- **Đã cài bằng bộ cài:** đóng app, [tải bộ cài mới](https://github.com/Corny-YM/disk-usage-windows/releases/latest/download/DiskUsage-setup.exe) rồi mở. Bộ cài thấy bản cũ và hỏi bạn muốn gỡ nó rồi cài tiếp, hay cài đè. Cứ để nguyên lựa chọn có sẵn. Cách nào cũng giữ lịch sử quét, cài đặt và lịch tự quét.
- **Dùng bản zip:** đóng app, giải nén bản mới đè lên thư mục cũ. Bộ cài không nhận ra bản zip.

Có tài khoản GitHub thì bấm **Watch > Custom > Releases** ở đầu trang repo để được báo khi có bản mới.

## Lần đầu dùng

1. App hỏi bạn muốn xem nơi nào. Chọn ổ đĩa hoặc thư mục có sẵn, hay bấm **Chọn thư mục khác…**. Muốn thêm nơi khác về sau thì bấm **Thêm nơi quét** ở cột trái.
2. Bấm **Bắt đầu quét** và chờ. SSD thường chưa tới một phút. Ổ cứng quay (HDD) chậm hơn nhiều, ổ có hàng triệu tệp có thể mất hàng chục phút hoặc hơn một giờ.
3. Xem kết quả ở **Ổ đĩa** và **Duyệt**. Màn **Thay đổi** cần ít nhất hai lần quét để so sánh.

**Dữ liệu của app** nằm ở `%LOCALAPPDATA%\DiskUsage`, gồm lịch sử quét và cài đặt. App không lưu nội dung tệp của bạn.

## Tính năng

- **Ổ đĩa:** còn trống bao nhiêu, thư mục nào chiếm nhiều chỗ nhất.
- **Duyệt:** đi từng cấp thư mục, mở trong Explorer hoặc chuyển vào Thùng rác.
- **Thay đổi:** so sánh các lần quét để thấy thư mục nào tăng, giảm.
- **Dọn dẹp:** gợi ý thứ dọn được. App chỉ chuyển vào Thùng rác. Xoá hẳn chỉ xảy ra khi bạn dọn sạch Thùng rác, hoặc chọn xoá hẳn thứ mà Thùng rác không đủ chỗ. App luôn hỏi lại trước.
- **Lịch tự quét:** quét theo giờ đã đặt, kể cả khi app đang đóng.

App không cần quyền quản trị và không gửi gì ra mạng.

## Xem trước

Số liệu trong ảnh là dữ liệu mẫu.

| Duyệt | Thay đổi |
|---|---|
| ![Màn Duyệt: danh sách thư mục kèm dung lượng](docs/images/duyet.png) | ![Màn Thay đổi: biểu đồ 7 ngày, thư mục tăng và giảm nhiều nhất](docs/images/thay-doi.png) |
| **Dọn dẹp** | **Lịch tự quét** |
| ![Màn Dọn dẹp: gợi ý chia theo mức an toàn](docs/images/don-dep.png) | ![Màn Lịch tự quét: chọn giờ và nơi quét](docs/images/lich-tu-quet.png) |

App có cả giao diện tối:

![Màn Ổ đĩa ở giao diện tối](docs/images/giao-dien-toi.png)

## Gỡ

- **Đã cài bằng bộ cài:** vào Settings > Apps > Installed apps, chọn Disk Usage. Bộ gỡ xoá cả lịch tự quét, và hỏi bạn có muốn xoá lịch sử quét không.
- **Dùng bản zip:** tắt lịch tự quét trong app trước, rồi mới xoá thư mục.

## Dành cho người phát triển

Chỉ cần đọc khi bạn muốn tự sửa hoặc build app: [docs/phat-trien.md](docs/phat-trien.md).

## Nguồn tham khảo

Dự án này bắt nguồn từ [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage) của [@hudy9x](https://github.com/hudy9x), giấy phép MIT. Cảm ơn tác giả đã chia sẻ mã nguồn.

| | App gốc | Repo này |
|---|---|---|
| Hệ điều hành | macOS | Windows |
| Tác giả | [@hudy9x](https://github.com/hudy9x) | [@Corny-YM](https://github.com/Corny-YM) |

- **Học theo app gốc:** cách chia mức an toàn khi dọn dẹp, cách lưu lịch sử quét, cách so sánh các lần quét và hình thư mục trong thiết kế.
- **Làm riêng cho Windows:** phần quét ổ đĩa, Thùng rác, lịch qua Task Scheduler, quy tắc dọn dẹp và danh sách dữ liệu được bảo vệ.

Đây không phải bản chính thức của tác giả app gốc. Thông báo giấy phép đầy đủ ở [THIRD_PARTY.md](THIRD_PARTY.md).
