# 04. Quy tắc dọn dẹp

## Ba mức an toàn

| Mức | Nghĩa | Chữ trong app |
|---|---|---|
| `Safe` | Chủ của nó tự tạo lại, không mất gì | Tự tạo lại khi cần, không mất dữ liệu |
| `Rebuildable` | Lấy lại được, tốn thời gian | Lấy lại được, nhưng mất thời gian build hoặc tải lại |
| `Review` | Có thể còn thứ cần giữ | Có thể còn thứ bạn cần, xem kỹ trước khi xoá |

Phân vân giữa hai mức thì chọn mức thận trọng hơn. Mục dưới 10 MB không hiện.

## Danh mục

`Local` là LocalAppData, `Roaming` là RoamingAppData, `~` là thư mục người dùng. Lấy các gốc này từ Known Folder API, vì người dùng hay dời Downloads sang ổ D:.

### Safe

| Đường dẫn | Tên hiển thị | Lý do hiển thị |
|---|---|---|
| Từng mục trong `Local\Temp` | Tệp tạm | Chỉ gồm mục không đổi trong 24 giờ qua |
| `Local\CrashDumps` | Bản ghi lỗi ứng dụng | Chỉ dùng để chẩn đoán lỗi |
| `Local\D3DSCache` | Cache đổ bóng DirectX | Ứng dụng và game tự tạo lại |
| `Local\NVIDIA\DXCache`, `Local\NVIDIA\GLCache` | Cache đổ bóng NVIDIA | Ứng dụng và game tự tạo lại |

Với `Local\Temp`: xét `LastWriteTime` mới nhất của mọi thứ bên trong mục, không chỉ của chính thư mục đó. Kiểm tra lại ngay trước khi chuyển.

### Rebuildable, đường dẫn cố định

| Đường dẫn | Tên hiển thị | Lý do hiển thị |
|---|---|---|
| `~\.nuget\packages` | Gói NuGet | dotnet restore tải lại |
| `Local\npm-cache` | Cache npm | npm tải lại khi cần |
| `Local\pnpm\store`, `Local\pnpm-cache` | Kho pnpm | pnpm install tải lại |
| `Local\Yarn\Cache` | Cache Yarn | yarn install tải lại |
| `Local\pip\Cache` | Cache pip | pip tải lại khi cần |
| `Local\uv\cache` | Cache uv | uv tải lại khi cần |
| `~\.cargo\registry` | Gói Cargo | cargo tải lại khi cần |
| `~\.gradle\caches` | Cache Gradle | Gradle tải lại khi build |
| `~\.m2\repository` | Kho Maven | Maven tải lại; gói tự cài bằng mvn install sẽ mất |
| `~\go\pkg\mod`, `Local\go-build` | Cache Go | go tải và build lại |
| `Local\ms-playwright` | Trình duyệt của Playwright | playwright install tải lại |

### Rebuildable, theo dự án

Chỉ gợi ý khi file đánh dấu nằm ngay cạnh thư mục đó.

| Thư mục | File đánh dấu | Tên hiển thị |
|---|---|---|
| `bin`, `obj` | `*.csproj`, `*.fsproj`, `*.vbproj` | bin và obj của .NET |
| `node_modules` | `package.json` | node_modules |
| `target` | `Cargo.toml` | target của Rust |
| `target` | `pom.xml` | target của Maven |
| `build`, `.gradle` | `build.gradle`, `build.gradle.kts` | Thư mục build của Gradle |
| `.venv`, `venv` | `pyproject.toml`, `requirements.txt` | Môi trường ảo Python |
| `.next`, `.turbo`, `.nuxt` | `package.json` | Cache build web |

Không tìm tiếp bên trong thư mục đã khớp. Một `node_modules` không được sinh thêm hàng trăm gợi ý con.

### Review

| Đường dẫn | Tên hiển thị | Lý do hiển thị |
|---|---|---|
| `Local\Docker\wsl` | Ổ đĩa ảo Docker | Mất mọi image và container; nên dùng docker system prune |
| `~\.ollama\models` | Mô hình Ollama | Tải lại rất lâu |
| `~\.lmstudio\models`, `~\.cache\lm-studio` | Mô hình LM Studio | Tải lại rất lâu |
| `~\.cache\huggingface` | Mô hình Hugging Face | Tải lại rất lâu |
| `~\.android\avd` | Máy ảo Android | Mất app và dữ liệu trong máy ảo |
| `Roaming\Apple Computer\MobileSync\Backup`, `~\Apple\MobileSync\Backup` | Bản sao lưu iPhone, iPad | Kiểm tra đã có bản sao lưu khác chưa |
| File `.exe .msi .msix .iso .zip .7z .rar` ngay trong Downloads | Tên file | Thường không cần nữa sau khi đã cài hoặc giải nén |

## Được bảo vệ

Không gợi ý và không cho chuyển vào Thùng rác, ở **mọi** màn hình.

| Loại | Nhận biết |
|---|---|
| Hồ sơ trình duyệt | `Local\Google\Chrome`, `Local\Microsoft\Edge`, `Local\BraveSoftware`, `Local\Vivaldi`, `Roaming\Opera Software`, `Local\Opera Software`, `Roaming\Mozilla`, `Local\Mozilla`, các gói Arc trong `Local\Packages` |
| Dữ liệu web nhúng | Mọi thư mục `EBWebView`; thư mục có `Local Storage` hoặc `Network\Cookies` kiểu Chromium |
| Ổ ảo WSL | `ext4.vhdx` trong `Local\Packages` hoặc `Local\wsl` |
| Khoá và đăng nhập | `~\.ssh`, `~\.gnupg`, `~\.aws`, `~\.azure`, `~\.kube`, `Roaming\Microsoft\Credentials`, `Roaming\Microsoft\Protect`, `Local\Microsoft\Credentials`, `Local\Microsoft\Vault` |
| Hồ sơ Windows | `NTUSER.DAT*`, `Local\Microsoft\Windows` |
| Hệ thống | `Windows`, `Program Files`, `Program Files (x86)`, `ProgramData`, `System Volume Information`, `$Recycle.Bin`, `pagefile.sys`, `hiberfil.sys`, `swapfile.sys` ở gốc ổ |
| Gốc | Gốc ổ đĩa, thư mục người dùng, `AppData`, `Local`, `Roaming`, `LocalLow`, Desktop, Documents, Pictures, Downloads (chính thư mục đó) |
| Dữ liệu của app này | `Local\DiskUsage` |

Quy tắc áp dụng cho đường dẫn P:

1. P là mục được bảo vệ, thì chặn.
2. P nằm trong mục được bảo vệ, thì chặn. Riêng loại **Gốc** chỉ chặn chính nó, vì mọi thứ khác đều nằm bên trong.
3. P chứa mục được bảo vệ, thì chặn. Ví dụ `Local\Google` chứa hồ sơ Chrome.

Bước 3 dựa vào cây vừa quét và kiểm tra lại trên đĩa. Không đọc được bên trong P thì chặn.

So sánh trên đường dẫn đã chuẩn hoá: giải junction, bỏ `\\?\`, mở rộng tên ngắn kiểu `PROGRA~1`, không phân biệt hoa thường, so theo từng thành phần chứ không theo tiền tố chuỗi (`Local\Googled` không phải `Local\Google`).

Bảo vệ thắng mọi quy tắc gợi ý.

## Test bắt buộc

- Mỗi dòng ở bảng gợi ý: một trường hợp khớp và một trường hợp gần giống nhưng không khớp
- Mỗi loại được bảo vệ: chính nó, mục con và thư mục cha đều bị chặn
- Viết hoa thường khác nhau, đi vòng qua junction, tên ngắn 8.3
- `bin` không có `.csproj` bên cạnh thì không gợi ý
- Mục trong Temp vừa ghi 1 giờ trước thì không gợi ý

## Nguồn của các đường dẫn

Danh sách này soạn từ kiến thức chung về từng công cụ. Trước khi viết mỗi quy tắc, kiểm tra lại bằng tài liệu của công cụ đó hoặc trên máy thật, và ghi nguồn trong comment.
