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

Ba cache đổ bóng được chuyển từng file, xem `05-xoa-an-toan.md`. Chỉ áp dụng cho cache mà mỗi file đứng riêng được. `CrashDumps` và mọi mục khác vẫn đi nguyên cả thư mục, vì thiếu một phần là hỏng.

Với `Local\Temp`: xét thời điểm ghi **hoặc tạo**, lấy cái muộn hơn, của mọi thứ bên trong mục, không chỉ của chính thư mục đó. File giải nén hay chép vào có thể mang giờ ghi cũ dù vừa xuất hiện. Kiểm tra lại ngay trước khi chuyển.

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
| `Local\ms-playwright\<tên>-<số>` | Trình duyệt của Playwright | playwright install tải lại |

Chỉ lấy các thư mục trình duyệt như `chromium-1255`. `ms-playwright\daemon` cất phiên đăng nhập nên không đụng tới.

Cache có thể đã được dời bằng biến môi trường:

- Biến trỏ thẳng vào thư mục cache (`NUGET_PACKAGES`, `npm_config_cache`, `YARN_CACHE_FOLDER`, `PIP_CACHE_DIR`, `UV_CACHE_DIR`, `GOCACHE`, `GOMODCACHE`): gợi ý ở mức `Review`, vì không chắc trong đó chỉ có cache. Nơi mặc định vẫn ở mức `Rebuildable`.
- Biến trỏ vào nhà của công cụ (`CARGO_HOME`, `GRADLE_USER_HOME`, `PNPM_HOME`, `GOPATH`, `HF_HOME`, `HF_HUB_CACHE`, `OLLAMA_MODELS`, `ANDROID_USER_HOME`, `ANDROID_AVD_HOME`): giữ nguyên mức, chỉ lấy đúng thư mục con chứa cache.

### Rebuildable, theo dự án

Chỉ gợi ý khi file đánh dấu nằm ngay cạnh thư mục đó. Bỏ qua AppData, thư mục hệ thống và mọi thư mục tên bắt đầu bằng dấu chấm: ứng dụng và tiện ích đã cài cũng mang theo `node_modules` có `package.json`, xoá đi là hỏng.

| Thư mục | File đánh dấu | Tên hiển thị |
|---|---|---|
| `bin`, `obj` | `*.csproj`, `*.fsproj`, `*.vbproj` | bin và obj của .NET |
| `node_modules` | `package.json`, và có file khoá (`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`...) hoặc `.git` ở đó hay thư mục trên, không tính thư mục người dùng và gốc ổ | node_modules |
| `target` | `Cargo.toml` | target của Rust |
| `target` | `pom.xml` | target của Maven |
| `build`, `.gradle` | `build.gradle`, `build.gradle.kts` | Thư mục build của Gradle |
| `.venv`, `venv` có `pyvenv.cfg` bên trong | `pyproject.toml`, `requirements.txt` | Môi trường ảo Python |
| `.next`, `.turbo`, `.nuxt` | `package.json` | Cache build web |

Không tìm tiếp bên trong thư mục đã khớp. Một `node_modules` không được sinh thêm hàng trăm gợi ý con.

### Review

| Đường dẫn | Tên hiển thị | Lý do hiển thị |
|---|---|---|
| `Local\Docker\wsl` | Ổ đĩa ảo Docker | Mất mọi image và container; nên dùng docker system prune |
| `~\.ollama\models` | Mô hình Ollama | Tải lại rất lâu |
| `~\.lmstudio\models`, `~\.cache\lm-studio\models` | Mô hình LM Studio | Tải lại rất lâu |
| `~\.cache\huggingface\hub` (mã đăng nhập `token` nằm ngay cạnh nên không lấy cả thư mục) | Mô hình Hugging Face | Tải lại rất lâu |
| `~\.android\avd` | Máy ảo Android | Mất app và dữ liệu trong máy ảo |
| `Roaming\Apple Computer\MobileSync\Backup`, `~\Apple\MobileSync\Backup` | Bản sao lưu iPhone, iPad | Kiểm tra đã có bản sao lưu khác chưa |
| File `.exe .msi .msix .iso .zip .7z .rar` ngay trong Downloads | Tên file | Thường không cần nữa sau khi đã cài hoặc giải nén |

## Được bảo vệ

Không gợi ý và không cho chuyển vào Thùng rác, ở **mọi** màn hình.

| Loại | Nhận biết |
|---|---|
| Hồ sơ trình duyệt | `Local\Google\Chrome`, `Local\Microsoft\Edge`, `Local\BraveSoftware`, `Local\Vivaldi`, `Roaming\Opera Software`, `Local\Opera Software`, `Roaming\Mozilla`, `Local\Mozilla`, `Local\Chromium`, `Local\CocCoc`, các gói Arc trong `Local\Packages`; thư mục có `cookies.sqlite` hoặc `key4.db` kiểu Firefox |
| Dữ liệu web nhúng | Mọi thư mục `EBWebView`; thư mục có `Local Storage` hoặc `Network\Cookies` kiểu Chromium |
| Ổ ảo WSL | Mọi `ext4.vhdx`, trừ trong `Local\Docker` |
| Khoá và đăng nhập | `~\.ssh`, `~\.gnupg`, `~\.aws`, `~\.azure`, `~\.kube`, `~\.docker`, `~\.config\gcloud`; `Credentials`, `Protect`, `Vault` trong cả `Local\Microsoft` và `Roaming\Microsoft` |
| Hồ sơ Windows | `NTUSER.DAT*` ở mọi nơi, `Local\Microsoft\Windows`, thư mục của người dùng khác |
| Hệ thống | `Windows`, `Program Files`, `Program Files (x86)`, `ProgramData`, `System Volume Information`, `$Recycle.Bin`, `pagefile.sys`, `hiberfil.sys`, `swapfile.sys`, `Recovery`, `$WinREAgent`, `$SysReset`, `Boot`, `EFI`, `bootmgr`, `Config.Msi` ở gốc ổ |
| Gốc | Gốc ổ đĩa, thư mục người dùng, `AppData`, `Local`, `Roaming`, `LocalLow`, Desktop, Documents, Pictures, Music, Videos, Downloads, OneDrive (chính thư mục đó) |
| Không rõ bên trong | Junction, liên kết và thư mục chỉ có trên mây |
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

Đã kiểm tra bằng tài liệu của từng công cụ hoặc trên máy thật (24/12/2026); nguồn ghi trong comment ở `cleanup/rules.rs`. Riêng đường dẫn của LM Studio chỉ thấy trong hướng dẫn của bên thứ ba. Thêm quy tắc mới thì cũng làm như vậy.
