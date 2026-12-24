# Disk Usage cho Windows

Xem thư mục nào chiếm ổ đĩa, thư mục nào đang phình ra và dọn những thứ an toàn.

Hiện mới là bộ khởi tạo: có specs, thiết kế, kế hoạch và một cửa sổ kiểm tra nền tảng. Chưa có tính năng nào.

## Chuẩn bị máy Windows

1. Cài [Rust qua rustup](https://rustup.rs). Phiên bản 1.100.1 được ghim trong `rust-toolchain.toml` và rustup tự tải.
2. Cài Visual Studio Build Tools, chọn mục **Desktop development with C++** (có kèm Windows SDK).
3. Cài [Git](https://git-scm.com/download/win) và Claude Code.

## Bắt đầu

Giải nén, mở terminal trong thư mục này:

```
git init
git add .
git commit -m "Khởi tạo dự án"
cargo run -p diskusage-app
```

Lần build đầu lâu vì phải biên dịch gpui. Khi cửa sổ "Kiểm tra nền tảng" hiện lên, thử:

- Gõ tiếng Việt bằng Unikey hoặc bộ gõ có sẵn, xem dòng "App nhận được" có đúng không.
- Đổi tỉ lệ màn hình sang 125% và 150%, xem chữ có rõ không.
- Thu nhỏ, phóng to, kéo và ghép cửa sổ vào cạnh màn hình.

Sau đó mở Claude Code tại thư mục này và gõ:

```
/lam-moc M0
```

Claude đọc kế hoạch, làm các việc của mốc, tự kiểm tra rồi báo những gì bạn cần thử tay. Khi ổn, chuyển sang `/lam-moc M1`, cứ thế tới M5.

## Có gì trong này

| Chỗ | Nội dung |
|---|---|
| `CLAUDE.md` | Luật và quy ước Claude Code luôn đọc |
| `docs/ke-hoach.md` | Các mốc M0 đến M5, việc cần làm và điều kiện xong |
| `docs/specs/` | Đặc tả từng phần |
| `docs/quyet-dinh.md` | Những điều đã chốt, lý do, và điều còn mở |
| `docs/design/` | Ảnh 10 màn hình, màu, cỡ chữ, mã nguồn thiết kế |
| `.claude/skills/` | 6 skill riêng của dự án |
| `crates/` | Khung code biên dịch được |

## Skill

| Skill | Dùng khi |
|---|---|
| `/lam-moc M1` | Làm trọn một mốc. Chỉ chạy khi bạn gõ |
| `man-hinh-gpui` | Dựng hoặc sửa màn hình |
| `goi-win32` | Viết mã gọi Windows API |
| `quy-tac-don-dep` | Thêm hoặc sửa quy tắc dọn dẹp, dữ liệu được bảo vệ |
| `kiem-tra` | Trước khi báo xong việc |
| `tham-khao-repo-goc` | Muốn xem bản Mac giải quyết thế nào |

Trừ `lam-moc`, Claude tự dùng các skill khi gặp đúng việc.

## Nguồn tham khảo

Ý tưởng và một phần hình vẽ thiết kế dựa trên [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage), giấy phép MIT. Xem `THIRD_PARTY.md`.
