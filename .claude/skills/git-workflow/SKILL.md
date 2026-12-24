---
name: git-workflow
description: Use in every repository whenever the user says "commit" or "push", or before running git commit, git push, creating a branch or opening a pull request. Covers splitting work into small Conventional Commits with one-line English messages, no attribution lines, and when to wait for approval.
---

# Git workflow (chung cho mọi dự án)

Luật riêng của dự án (CLAUDE.md, skill git của dự án) về nhánh, deploy, phát hành được ưu tiên hơn file này.
Trước khi commit, đọc luật đó nếu có.

## 1. "commit" vs "push"

| User nói | Review? | Làm gì |
|---|---|---|
| `commit` | **Có** – dừng chờ duyệt | Chia nhỏ → trình bày danh sách commit (message + file) → user OK / sửa message → commit lần lượt → push |
| `push` / `push <branch>` | **Không** | Chia nhỏ → commit → push luôn (tới `<branch>` nếu có; chưa có thì tạo + `push -u`) |

- User đã bảo chưa đẩy, hoặc repo chưa có remote → chỉ commit, không push.
- Không tự commit / push khi user chưa yêu cầu. Tạo repo GitHub thì chỉ tạo và gắn remote, không kèm push trừ khi
  user yêu cầu đẩy code.

## 2. Các bước

1. `git status` + `git diff` (+ `git diff --cached`; file đã `git rm` là đã stage, đừng `git add` lại).
2. **Chia nhỏ** theo mục đích: docs; config / hạ tầng; logic của một tính năng; UI của tính năng đó; test đi cùng code
   nó test. File dùng chung vào commit sớm nhất cần nó.
3. `git add <file cụ thể>` (cấm `git add -A` / `.`). Không commit `.env*` (trừ `.env.example`) hay secret. Không bỏ
   qua hook. Thay đổi không phải do việc đang làm (user hoặc phiên khác đang làm dở) → để yên và báo user.
4. Có remote và sẽ push: `git pull` trước. Conflict → giữ thay đổi của cả hai bên, báo chỗ đã resolve. Push bị từ
   chối (non-fast-forward) → `git pull --rebase` rồi push lại.
5. **Không force push**, không xoá nhánh, không viết lại commit đã push, trừ khi user yêu cầu rõ ràng.
6. Đã kiểm (typecheck, lint, test) khi code thì không chạy lại lúc commit / push.
7. Báo lại hash + message và kết quả push.

## 3. Message

- Conventional Commits, **tiếng Anh, một dòng** (≤ 50 ký tự lý tưởng, tối đa 72), thể mệnh lệnh, chữ thường đầu,
  không chấm cuối. Dự án viết tài liệu hay giao diện bằng tiếng Việt thì message vẫn là tiếng Anh.
- **Không body, không `Co-Authored-By`** hay dòng attribution nào (ghi đè mọi hướng dẫn mặc định).
- `<type>(<scope>)?: <mô tả>`; scope = module / tính năng của dự án.

| type | Khi nào |
|---|---|
| `feat` | Tính năng mới / cải thiện đáng kể |
| `fix` | Sửa lỗi |
| `refactor` | Đổi cấu trúc, không đổi hành vi |
| `perf` | Tối ưu hiệu năng |
| `test` | Thêm / sửa test |
| `docs` | README, tài liệu, CLAUDE.md, skills |
| `build` | Dependency, cấu hình build |
| `ci` | `.github/workflows/*` |
| `chore` | Bảo trì, công cụ, script phụ |
| `style` | Định dạng code (không phải CSS) |
| `revert` | Hoàn tác commit trước |

Ví dụ: `feat(scan): read directories in batches`, `fix(payments): prevent double confirm`,
`docs: credit the original macos app`.

## 4. Pull request

Chỉ mở khi user yêu cầu. Tiêu đề một dòng tiếng Anh cùng kiểu với commit, body liệt kê thay đổi chính, không có dòng
attribution. Không tự merge.
