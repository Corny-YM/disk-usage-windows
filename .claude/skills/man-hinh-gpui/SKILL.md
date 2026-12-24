---
name: man-hinh-gpui
description: Dựng hoặc sửa màn hình, thành phần, màu, phím tắt của app bằng gpui-kit. Dùng khi việc chạm vào crates/app hoặc nhắc tới giao diện, bố cục, sáng tối, hộp thoại, bảng, biểu đồ.
---

## Trước khi viết

1. Xem ảnh màn đó trong `docs/design/`, đọc phần tương ứng của `docs/specs/07-giao-dien.md` và `docs/design/tokens.md`.
2. Tìm thành phần có sẵn trong gpui-kit trước khi tự viết. Mã nguồn đúng phiên bản nằm ở:
   - `~/.cargo/registry/src/*/gpui-component-0.13.0/src/` (input, checkbox, switch, table, dialog, menu, tooltip, chart, plot, sidebar, virtual_list…)
   - `~/.cargo/registry/src/*/gpui-pre-0.3.16/src/` (lõi gpui)
3. Đọc chữ ký hàm trong đó. Ví dụ trên mạng thường của phiên bản khác.

## Những điều đã biết về gpui-kit 0.13

- `gpui_kit::open_window` trả về `Task`, kết thúc bằng `.detach_and_log_err(cx)`, không `.expect()` được.
- `gpui_kit::init(cx)` phải chạy trước khi dùng thành phần nào.
- `.with_assets(gpui_kit::assets::Assets)` cần có, nếu không icon sẽ trống.
- Cửa sổ có `TitleBar` thì dựng từ `..TitleBar::window_options()`.
- Đổi màu theme qua `Theme::update`, không qua `Theme::global_mut`, vì cách sau không cập nhật các màu suy ra.
- Macro `actions!` lấy từ `gpui_kit`.
- Nền Mica có trong `WindowBackgroundAppearance::MicaBackdrop`, chỉ trên Windows 11. Thiết kế không cần tới nó.
- Viền (`border`) được vẽ đè lên phần tử con. Cần vẽ đè lên viền thì đặt làm anh em, không đặt làm con.
- Phím tắt chỉ tới được `on_action` nằm trên đường tiêu điểm. Phần tử đang giữ tiêu điểm biến mất thì phím tắt chết theo, nên đổi màn hay đóng thứ gì cũng phải đặt lại tiêu điểm (`DiskUsage::go`).
- `.test_support()` đổi kiểu phần tử thành `ObservedElement<…>` khi bật feature test. Khai kiểu trả về bằng bí danh `ui::Press`.
- `ElementSnapshot::focused()` chỉ dùng được với phần tử có `track_focus`. Nút dùng `tab_index` thì test hỏi qua `ui::HEARD`.
- `svg().data(...)` chỉ tô một màu. Cần chuyển màu thì vẽ bằng `canvas` và `ui::outline`.
- Chụp từng màn ở bản debug: `DISKUSAGE_DEV_SCREEN` (`browse:AppData/Local#0#2`, `changes:week`, `scan`, `add`) và `DISKUSAGE_DEV_THEME` (`light`, `dark`). Dữ liệu mẫu: `cargo run -p diskusage-core --example sample_history -- <thư mục dữ liệu> <nơi quét>`.

Gặp thêm điều bất ngờ thì ghi vào danh sách này.

## Cách tổ chức

- Mỗi màn một file trong `crates/app/src/`, thành phần dùng chung trong `ui.rs`.
- Trạng thái nằm ở view chính; màn hình chỉ vẽ từ trạng thái và gọi hành động.
- Màu qua `theme::palette(cx)`. Cần màu mới thì thêm vào `Palette`, đủ cả sáng và tối.
- Việc lâu chạy bằng `cx.background_spawn` hoặc luồng riêng, xong mới cập nhật view. Không đọc đĩa hay SQLite trong `render`.
- Danh sách có thể dài thì dùng danh sách ảo.
- Phần tính toán để hiển thị (phần trăm, cắt danh sách, câu chữ) tách thành hàm thường để test được.

## Mỗi màn cần đủ

- Trạng thái thường, rỗng, đang tải, lỗi
- Sáng và tối
- Dùng được bằng bàn phím, thấy rõ tiêu điểm
- Cửa sổ nhỏ nhất 880 × 600 không vỡ
- Tên dài được cắt bằng dấu ba chấm, có tooltip hiện đủ

Kiểm tra bằng skill `kiem-tra`. Test giao diện tự động: gpui-kit có feature `test-support`, xem `TESTING.md` trong gói `gpui-kit-0.13.0`.
