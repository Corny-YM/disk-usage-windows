# Môi trường trên máy này

Cài ngày 24/12/2026. Máy: Windows 11 Home 23H2 (build 22631), x64, 4 nhân 8 luồng, 16 GB RAM.

Tài liệu nào trong dự án ghi `~/.cargo` thì ở máy này là `E:\Rust\cargo` (`CARGO_HOME`).

`E:\Rust` là bộ công cụ Rust. `E:\code\Rust` là nơi để mã nguồn. Đừng nhầm hai chỗ này.

## Đã cài

### Ổ E:

| Thứ | Phiên bản | Chỗ | Dung lượng sau khi cài |
|---|---|---|---|
| rustup | 1.29.4 | `E:\Rust\rustup` | 0,6 GB, gồm cả Rust 1.100.1, rustfmt, clippy |
| Cargo và gói tải về | 1.100.1 | `E:\Rust\cargo` | 0,8 GB, sẽ tăng dần |
| Bộ cài rustup | | `E:\Rust\installer` | 13 MB |
| Visual Studio Build Tools 2026, phần C++ | 18.13.2, MSVC 14.52 | `E:\VSBuildTools\BuildTools` | 3,5 GB |
| File cài của Build Tools | | `E:\VSBuildTools\cache` | 1,2 GB |
| Bộ cài Build Tools | | `E:\VSBuildTools\installer` | 6 MB |
| Inno Setup | 7.1.1 | `E:\InnoSetup\app` | 58 MB |
| Bộ cài Inno Setup | | `E:\InnoSetup\installer` | 14 MB |

### Ổ C:

Các phần này Microsoft bắt buộc đặt ở ổ hệ thống.

| Thứ | Chỗ | Dung lượng |
|---|---|---|
| Windows 11 SDK 10.0.26100 | `C:\Program Files (x86)\Windows Kits\10` | 1,7 GB |
| Visual Studio Installer | `C:\Program Files (x86)\Microsoft Visual Studio\Installer` | 0,2 GB |
| Phần dùng chung | `C:\Program Files (x86)\Microsoft Visual Studio\Shared` | 14 file, gần 0 GB |
| Dữ liệu quản lý | `C:\ProgramData\Microsoft\VisualStudio` | 30 MB |
| Visual C++ Runtime 14.52 (x86 và x64) | Thư mục Windows | Chưa đo |

`E:\VSBuildTools\shared` không được tạo. Máy từng có Visual Studio nên registry đã nhớ sẵn đường dẫn ở ổ C:, và bộ cài giữ đường dẫn đó dù đã truyền `--path shared=...`.

### Có sẵn từ trước, không đụng tới

Git 2.35.1 ở `C:\Program Files\Git`.

## Biến môi trường (cấp người dùng)

| Biến | Giá trị |
|---|---|
| `RUSTUP_HOME` | `E:\Rust\rustup` |
| `CARGO_HOME` | `E:\Rust\cargo` |
| `Path` | Thêm `E:\Rust\cargo\bin` vào cuối, phần cũ giữ nguyên |

PATH của người dùng trước khi sửa được lưu ở `E:\Rust\installer\user-path-truoc-khi-cai.txt`.

Terminal hoặc VS Code mở từ trước khi cài sẽ chưa thấy các biến này. Đóng hẳn rồi mở lại.

## Nguồn và kiểm tra

| File | Nguồn | Kiểm tra |
|---|---|---|
| `rustup-init.exe` | static.rust-lang.org | Không có chữ ký số; SHA-256 khớp mã công bố trên cùng trang: `0dc87b5146cae6cc2f7dd73ba0c44d5937cdbb50b3937d6a5bb3b9a8f303876b` |
| `vs_BuildTools.exe` | aka.ms/vs/stable | Chữ ký Microsoft Corporation hợp lệ |
| `innosetup-7.1.1-x64.exe` | github.com/jrsoftware/issrc | Chữ ký Pyrsys B.V. hợp lệ, SHA-256 khớp trang phát hành |

Bộ cài Build Tools kết thúc với mã 3010: cài thành công, Windows khuyên khởi động lại máy khi tiện.

Lệnh đã dùng:

```
vs_BuildTools.exe --passive --wait --norestart --installPath E:\VSBuildTools\BuildTools --path shared=E:\VSBuildTools\shared --path cache=E:\VSBuildTools\cache --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended
```

## Cách gỡ

**Rust**

1. Chạy `rustup self uninstall`. Lệnh này xoá bộ Rust và cả thư mục `E:\Rust\cargo`, gồm mọi gói đã tải và công cụ cài bằng `cargo install`.
2. Mở "Edit environment variables for your account", xoá `RUSTUP_HOME`, `CARGO_HOME` và dòng `E:\Rust\cargo\bin` trong Path.
3. Xoá phần còn lại của `E:\Rust`.

**Build Tools**

1. Settings > Apps > Installed apps, gỡ "Visual Studio Build Tools 2026".
2. Kiểm tra Windows SDK còn trong danh sách không; còn mà không dùng nữa thì gỡ riêng.
3. Gỡ "Microsoft Visual Studio Installer" nếu không còn bản Visual Studio nào.
4. Xoá phần còn lại của `E:\VSBuildTools`.

Nên giữ Visual C++ Runtime, vì nhiều chương trình khác cần nó.

**Inno Setup:** Settings > Apps > Installed apps, gỡ "Inno Setup 7.1.1", rồi xoá phần còn lại của `E:\InnoSetup`. Cài cho riêng tài khoản này, không cần quyền quản trị.

**Kết quả build của dự án:** `cargo clean` xoá thư mục `target` trong dự án.
