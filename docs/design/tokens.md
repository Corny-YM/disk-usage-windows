# Màu, chữ và kích thước

Mã nguồn thiết kế ở `source/`. Cần số chính xác của phần nào thì đọc `style` trong file tương ứng. Các file đó dùng cú pháp mẫu riêng (`{{ }}`, `sc-for`, `dc-import`), chỉ để đọc, không mở được bằng trình duyệt.

## Màu nền tảng

| Tên | Sáng | Tối | Dùng cho |
|---|---|---|---|
| `window_top` | `#ffffff` | `#25272c` | Đầu nền chuyển màu (25%) |
| `window_bottom` | `#ecedf0` | `#17181b` | Cuối nền (100%) |
| `ink` | `#121316` | `#f1f2f5` | Chữ chính |
| `muted` | `#5c6068` | `#a0a4ad` | Chữ phụ |
| `line` | `#e2e4e9` | `#363941` | Đường kẻ |
| `card` | `#ffffff` | `#34373f` | Mục đang chọn ở thanh bên, thanh tổng, hộp thoại |
| `well` | `#dfe1e6` | `#3a3d46` | Rãnh thanh dung lượng, nền nút giờ |
| `solid` / `on_solid` | `#121316` / `#ffffff` | `#f4f5f7` / `#121316` | Nút chính |
| `accent` | `#3f8fe0` | `#3f8fe0` | Thanh, vòng tiến độ, viền tiêu điểm |

Đã có trong `crates/app/src/theme.rs`.

## Màu mang nghĩa

Thêm vào `Palette` khi làm màn cần tới. Ô trống ở cột tối: thiết kế chưa vẽ, chọn màu cùng tông và đo tương phản.

| Việc | Nền sáng | Chữ sáng | Nền tối | Chữ tối |
|---|---|---|---|---|
| Tăng | `#fbe6e8` | `#a3242f` | `#43262a` | `#ff9ba1` |
| Giảm | | `#17604f` | | |
| Nút nguy hiểm | `#c8323e` | `#ffffff` | | |
| Lưu ý | `#fdf0d9` | `#8a5208` | | |
| Dòng đang chọn | `#dbe9f9` | `#121316` | | |
| Lời mời dọn dẹp | `#e0f4ee` | `#33564e` | `#1f3b3a` | `#bfe0d8` |

Thẻ thư mục: An toàn `#cdebe2`, Tái tạo được `#cfe2fa`, Cần xem lại `#fae3ba`, Được bảo vệ `#e1e4ea`. Chữ trên thẻ `#121316`.

## Màu thư mục trên thanh chia

| | Sáng | Tối |
|---|---|---|
| Lớn nhất | `#3f8fe0` | `#3f8fe0` |
| Thứ hai | `#e8739f` | `#d9628f` |
| Thứ ba | `#7c6be0` | `#8576e6` |
| Thứ tư | `#2fa98f` | `#2ba189` |
| Thư mục người dùng khác | `#b9c2d0` | `#59606e` |
| Phần còn lại của ổ | `#8b93a3` | `#7b8392` |
| Trống | `#dfe1e6` | `#383b43` |

Thanh dung lượng ở thanh bên: xanh `#3f8fe0`, cam `#d98a1f` (tối `#d29a45`), đỏ `#c8323e`.

## Chữ

Segoe UI. Cỡ / cao dòng, độ đậm:

| Dùng cho | Kiểu |
|---|---|
| Số lớn (Còn trống, tổng thay đổi) | 44 / 52, đậm |
| Phần trăm trong thư mục | 46 / 50, đậm |
| Tên màn | 26 / 34, đậm |
| Tên thư mục đang duyệt, tên hộp thoại | 22 / 28, đậm |
| Tên nhóm | 15 / 20, vừa |
| Chữ thường | 14 / 20 |
| Chữ phụ | 13 / 20 |
| Nhãn nhỏ nhất | 12 / 17 |

## Kích thước

- Thanh tiêu đề 40, nút cửa sổ rộng 46. `TitleBar` của gpui-kit có số riêng; giữ số của thư viện nếu đổi gây lỗi Snap.
- Thanh bên 232, lề trong nội dung 32.
- Vùng bấm cao từ 40; nút chính 44 đến 48, bo tròn hết cỡ.
- Bo góc: mục thanh bên 12, ô lớn 16 đến 18, hộp thoại 20.
- Bóng nhẹ: `0 1 2` đen 8% cộng `0 5 14` đen 9%. Bóng nổi: `0 2 6` đen 10% cộng `0 14 36` đen 16%.
- Dòng bảng 40, dòng danh sách dọn dẹp 51.
