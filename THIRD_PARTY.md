# Ghi nhận nguồn

## hudy9x/disk-usage

https://github.com/hudy9x/disk-usage

Dự án này học theo ý tưởng của bản Mac: cách chia mức an toàn, cách lưu lịch sử quét, cách so sánh các lần quét và hình thư mục trong thiết kế. Các hình thư mục trong `docs/design/` phỏng theo hình trong repo đó.

Nếu chép mã nguồn hoặc hình vẽ từ repo đó, phải giữ thông báo sau và ghi file nào chép từ đâu vào danh sách bên dưới.

```
MIT License

Copyright (c) 2026 hudy9x

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

File chép hoặc phỏng theo:

- `docs/design/`: hình thư mục ở màn Ổ đĩa và Lần mở đầu.
- `crates/app/src/`: các hình thư mục đó khi vẽ trong app.

## Bộ cài

`installer/Vietnamese.isl` là bản dịch tiếng Việt của memecoder, chép nguyên từ [Inno Setup 7.1.1](https://github.com/jrsoftware/issrc/tree/is-7_1_1/Files/Languages/Unofficial).

## Thư viện Rust

Bộ cài và bản zip kèm `LICENSES.txt`, ghi giấy phép của mọi thư viện nằm trong `DiskUsage.exe`. File này do `installer/licenses.ps1` tạo ra khi đóng gói.
