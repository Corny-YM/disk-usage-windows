# Phát triển

Trang này dành cho người muốn sửa hoặc tự build app. Chỉ muốn dùng thì [tải bản cài sẵn](../README.md#tải-về-và-cài).

Tiến độ: [ke-hoach.md](ke-hoach.md).

## Chạy từ mã nguồn

Cần Windows 10 22H2 hoặc Windows 11 bản x64, và khoảng 15 GB trống. Ổ C: cần ít nhất vài GB trong số đó, vì Windows SDK luôn nằm ở đấy.

### Bước 1. Cài công cụ

Mở PowerShell rồi chạy lần lượt từng lệnh. Thứ nào máy đã có thì bỏ qua. Windows có thể hỏi quyền quản trị khi cài Git và Build Tools.

```powershell
winget install --id Git.Git -e
winget install --id Microsoft.VisualStudio.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id Rustlang.Rustup -e
```

Không có `winget` thì tải và cài bằng tay:

| Công cụ | Tải ở đâu | Lưu ý |
|---|---|---|
| Git | [git-scm.com](https://git-scm.com/download/win) | Giữ các lựa chọn mặc định |
| Visual Studio Build Tools | [visualstudio.microsoft.com](https://visualstudio.microsoft.com/visual-cpp-build-tools/) | Tích mục **Desktop development with C++**, giữ các mục được chọn sẵn bên phải |
| Rust | [rustup.rs](https://rustup.rs) | Cài sau Build Tools |

Máy đã có Visual Studio thì không cần Build Tools. Mở Visual Studio Installer, chọn **Modify** và thêm **Desktop development with C++**.

### Bước 2. Mở lại terminal và kiểm tra

Đóng PowerShell rồi mở cửa sổ mới để nhận các lệnh vừa cài. Cả hai lệnh này phải in ra số phiên bản:

```powershell
git --version
cargo --version
```

### Bước 3. Tải mã nguồn và chạy

```powershell
git clone https://github.com/Corny-YM/disk-usage-windows.git
cd disk-usage-windows
cargo run --release -p diskusage-app
```

Lệnh cuối tự tải Rust 1.100.1 và các thư viện, build, rồi mở app. Lần đầu mất khoảng 7 phút trên máy 4 nhân, chưa tính thời gian tải. Các lần sau nhanh hơn nhiều.

### Bước 4. Mở lại lần sau

Bấm đúp `target\release\DiskUsage.exe`, không cần terminal. Muốn có trong Start Menu thì [tạo bộ cài](#tạo-bộ-cài).

### Gặp lỗi

| Thấy gì | Làm gì |
|---|---|
| `cargo` hoặc `git` không được nhận ra (`not recognized`, `command not found`) | Đóng hết cửa sổ terminal, kể cả VS Code, rồi mở lại |
| `linker 'link.exe' not found` | Build Tools thiếu phần C++. Mở Visual Studio Installer, chọn **Modify**, tích **Desktop development with C++** |
| `cannot open input file 'kernel32.lib'` hoặc báo thiếu `rc.exe` | Thiếu Windows SDK. Cũng ở Visual Studio Installer, thêm mục **Windows 11 SDK** |
| `failed to remove file ... DiskUsage.exe`, `Access is denied` | App đang mở. Đóng app rồi chạy lại lệnh |
| `no space left on device` hoặc `os error 112` | Ổ đầy. Bản build chiếm khoảng 5 GB trong thư mục `target` |

## Tạo bộ cài

Bước này không bắt buộc. Làm khi bạn muốn cài app như phần mềm bình thường, hoặc chép sang máy khác không có Rust.

```powershell
winget install --id JRSoftware.InnoSetup.7 -e
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

Không có `winget` thì tải [Inno Setup 7](https://jrsoftware.org/isdl.php). Kết quả nằm trong thư mục `dist`:

| Gói | Dành cho |
|---|---|
| `DiskUsage-0.1.0-setup.exe` | Hầu hết mọi người. Cài cho riêng tài khoản của bạn, không hỏi quyền quản trị |
| `DiskUsage-0.1.0-x64.zip` | Chạy ngay không cần cài. Giải nén rồi mở `DiskUsage.exe` |

Bản phát hành sẵn ở [trang Releases](https://github.com/Corny-YM/disk-usage-windows/releases) cũng tạo bằng cách này.

## Phát hành bản mới

Dành cho người giữ repo. Ví dụ lên 0.2.0:

1. Sửa `version` trong `Cargo.toml` thành `0.2.0`, rồi chạy `cargo check` để `Cargo.lock` đổi theo.
2. Thêm mục `## 0.2.0` ở đầu `CHANGELOG.md`, ghi có gì mới.
3. Commit rồi đẩy lên `main`.
4. Mở [Actions > Release](https://github.com/Corny-YM/disk-usage-windows/actions/workflows/release.yml), bấm **Run workflow**, tích **Phát hành cho mọi người tải**, rồi bấm nút xanh **Run workflow**.

Khoảng 10 phút sau bản mới có trên trang Releases. GitHub chạy test, đóng gói và cài thử trước, hỏng ở đâu thì dừng ở đó. Link tải ở đầu README tự trỏ sang bản mới. Không tích ô thì chỉ đóng gói thử.

Quen dùng Git thì gắn tag `v0.2.0` rồi đẩy tag lên cũng được kết quả như vậy.

## Có gì trong này

| Chỗ | Nội dung |
|---|---|
| `CLAUDE.md` | Luật và quy ước Claude Code luôn đọc |
| `docs/ke-hoach.md` | Các mốc M0 đến M5, việc cần làm và điều kiện xong |
| `docs/specs/` | Đặc tả từng phần |
| `docs/quyet-dinh.md` | Những điều đã chốt, lý do, và điều còn mở |
| `docs/design/` | Ảnh 10 màn hình, màu, cỡ chữ, mã nguồn thiết kế |
| `docs/images/` | Ảnh dùng trong README |
| `docs/phat-trien.md` | Trang này |
| `.claude/skills/` | 7 skill cho Claude Code |
| `crates/` | Mã nguồn: lõi, bản dòng lệnh và giao diện |
| `CHANGELOG.md` | Có gì mới ở từng phiên bản |
| `installer/` | Bộ cài Inno Setup và script đóng gói |

## Skill

| Skill | Dùng khi |
|---|---|
| `/lam-moc M1` | Làm trọn một mốc. Chỉ chạy khi bạn gõ |
| `man-hinh-gpui` | Dựng hoặc sửa màn hình |
| `goi-win32` | Viết mã gọi Windows API |
| `quy-tac-don-dep` | Thêm hoặc sửa quy tắc dọn dẹp, dữ liệu được bảo vệ |
| `kiem-tra` | Trước khi báo xong việc |
| `tham-khao-repo-goc` | Muốn xem bản Mac giải quyết thế nào |
| `git-workflow` | Commit, push, tạo nhánh hoặc mở PR |

Trừ `lam-moc`, Claude tự dùng các skill khi gặp đúng việc.
