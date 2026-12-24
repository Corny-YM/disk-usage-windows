# Disk Usage cho Windows

Xem thư mục nào chiếm ổ đĩa, thư mục nào đang phình ra và dọn những thứ an toàn. Dành cho Windows 10 22H2 và Windows 11 (x64).

> **Lấy ý tưởng từ [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage) của [@hudy9x](https://github.com/hudy9x).**
> App gốc chỉ hỗ trợ macOS. Repo này làm một app tương tự cho Windows, viết mới chứ không phải fork. Dùng Mac thì hãy tải app gốc. Chi tiết ở phần [Nguồn tham khảo](#nguồn-tham-khảo).

App đang được phát triển: các màn hình chính đã có và đang dùng thử, chưa có bản phát hành. Tiến độ nằm ở [docs/ke-hoach.md](docs/ke-hoach.md).

![Màn Ổ đĩa: còn trống bao nhiêu và thư mục nào chiếm nhiều nhất](docs/images/o-dia.png)

**Muốn dùng thử ngay?** Làm theo [Chạy từ mã nguồn](#chạy-từ-mã-nguồn).

## Tính năng

- **Ổ đĩa:** còn trống bao nhiêu, thư mục nào chiếm nhiều chỗ nhất.
- **Duyệt:** đi từng cấp thư mục, mở trong Explorer hoặc chuyển vào Thùng rác.
- **Thay đổi:** so sánh các lần quét để thấy thư mục nào tăng, giảm.
- **Dọn dẹp:** gợi ý thứ dọn được. App chỉ chuyển vào Thùng rác. Xoá hẳn chỉ xảy ra khi bạn bấm "Dọn sạch Thùng rác" và xác nhận.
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

Khi có bản phát hành, hai gói này sẽ có sẵn ở trang [Releases](https://github.com/Corny-YM/disk-usage-windows/releases), không cần build nữa.

## Cài bằng bộ cài

Mở file `setup.exe` rồi đi qua bốn màn:

| 1. Chọn nơi cài, thường cứ để nguyên | 2. Tích nếu muốn có lối tắt ngoài Desktop |
|---|---|
| ![Bộ cài hỏi vị trí cài đặt](docs/images/cai-dat-1.png) | ![Bộ cài hỏi có tạo lối tắt trên Desktop không](docs/images/cai-dat-2.png) |
| **3. Bấm Cài đặt** | **4. Bấm Hoàn tất để mở app** |
| ![Bộ cài tóm tắt trước khi cài](docs/images/cai-dat-3.png) | ![Bộ cài báo đã xong](docs/images/cai-dat-4.png) |

**Windows có thể cảnh báo.** App chưa có chữ ký số nên SmartScreen có thể hiện "Windows protected your PC". Trước khi chạy file tải từ trang Releases, hãy kiểm tra nó đúng là file đã phát hành. Mở PowerShell trong thư mục tải về:

```powershell
Get-FileHash .\DiskUsage-0.1.0-setup.exe
```

So dòng `Hash` với nội dung file `.sha256` cùng tên trên trang Releases, không phân biệt chữ hoa chữ thường. Khác nhau thì đừng chạy, tải lại từ trang Releases. Không cần tắt SmartScreen hay phần mềm diệt virus.

## Lần đầu dùng

1. App hỏi bạn muốn xem nơi nào. Chọn ổ đĩa hoặc thư mục có sẵn, hay bấm **Chọn thư mục khác…**. Muốn thêm nơi khác về sau thì bấm **Thêm nơi quét** ở cột trái.
2. Bấm **Bắt đầu quét** và chờ. SSD thường chưa tới một phút. Ổ cứng quay (HDD) chậm hơn nhiều, ổ có hàng triệu tệp có thể mất hàng chục phút hoặc hơn một giờ.
3. Xem kết quả ở **Ổ đĩa** và **Duyệt**. Màn **Thay đổi** cần ít nhất hai lần quét để so sánh.

**Dữ liệu của app** nằm ở `%LOCALAPPDATA%\DiskUsage`, gồm lịch sử quét và cài đặt. App không lưu nội dung tệp của bạn.

## Gỡ

- **Đã cài bằng bộ cài:** vào Settings > Apps > Installed apps, chọn Disk Usage. Bộ gỡ xoá cả lịch tự quét, và hỏi bạn có muốn xoá lịch sử quét không.
- **Chạy từ mã nguồn hoặc bản zip:** tắt lịch tự quét trong app trước, rồi mới xoá thư mục.

## Có gì trong này

| Chỗ | Nội dung |
|---|---|
| `CLAUDE.md` | Luật và quy ước Claude Code luôn đọc |
| `docs/ke-hoach.md` | Các mốc M0 đến M5, việc cần làm và điều kiện xong |
| `docs/specs/` | Đặc tả từng phần |
| `docs/quyet-dinh.md` | Những điều đã chốt, lý do, và điều còn mở |
| `docs/design/` | Ảnh 10 màn hình, màu, cỡ chữ, mã nguồn thiết kế |
| `docs/images/` | Ảnh dùng trong README |
| `.claude/skills/` | 7 skill cho Claude Code |
| `crates/` | Mã nguồn: lõi, bản dòng lệnh và giao diện |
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

## Nguồn tham khảo

Dự án này bắt nguồn từ [hudy9x/disk-usage](https://github.com/hudy9x/disk-usage) của [@hudy9x](https://github.com/hudy9x), giấy phép MIT. Cảm ơn tác giả đã chia sẻ mã nguồn.

| | App gốc | Repo này |
|---|---|---|
| Hệ điều hành | macOS | Windows |
| Tác giả | [@hudy9x](https://github.com/hudy9x) | [@Corny-YM](https://github.com/Corny-YM) |

- **Học theo app gốc:** cách chia mức an toàn khi dọn dẹp, cách lưu lịch sử quét, cách so sánh các lần quét và hình thư mục trong thiết kế.
- **Làm riêng cho Windows:** phần quét ổ đĩa, Thùng rác, lịch qua Task Scheduler, quy tắc dọn dẹp và danh sách dữ liệu được bảo vệ.

Đây không phải bản chính thức của tác giả app gốc. Thông báo giấy phép đầy đủ ở [THIRD_PARTY.md](THIRD_PARTY.md).
