# TinyWorld: hướng dẫn cho agent

## Tổng quan

TinyWorld là desktop pet cho Windows, viết bằng Rust. Overlay trong suốt vẽ bằng DirectComposition (Direct2D, không WebView2) ở `native/`, mô phỏng hành vi ở `native/src/sim/`. Cửa sổ Cài đặt và Chat là Tauri v2 + React (`desktop/src/`), chạy ở tiến trình riêng `tinyworld.exe --ui` lúc cần và nói chuyện với overlay qua kết nối nội bộ (`native/src/ipc.rs`, `desktop/src-tauri/src/ui.rs`).

## Lệnh chính

```powershell
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm test:sprites
cargo test -p tinyworld-backend -p tinyworld-native
cargo test -p tinyworld
cargo run -p tinyworld-native
pnpm dev:desktop
pnpm build:desktop
```

`pnpm dev:desktop`, `pnpm build:desktop` và `cargo` cần Rust MSVC, Visual Studio Build Tools và WebView2. Test shell Tauri (`-p tinyworld`) chạy riêng: chung một lần build thì exe test của overlay không chạy được. `cargo run -p tinyworld-native` chỉ chạy overlay (build nhanh hơn cả app). Bản dev dùng thư mục dữ liệu `%APPDATA%\com.tinyworld.app.dev` và chạy song song được với bản cài; overlay dev ghi cổng và mã kết nối vào `ipc.json` ở đó để script gọi command (`debug_state`, `debug_pet`). Các kiểm tra TypeScript/sprite chỉ cần Node.js 22+ và pnpm 11+ sau khi cài dependencies.

## Cấu trúc và quy ước

- `packages/core/`: types, protocol và đọc/kiểm tra manifest sprite.
- `packages/core/src/i18n/vi.json`, `en.json`: mọi chữ người dùng thấy (Cài đặt, chat, câu pet nói, menu khay, câu báo lỗi của Rust). Thêm hay sửa câu thì sửa cả hai file; không viết chữ hiện cho người dùng thẳng trong code.
- `native/src/sim/`: FSM, vật lý/movement, terrain, thời tiết, âm lịch, câu pet nói và test; giữ phần này không phụ thuộc Windows hay phần vẽ.
- `native/src/`: vẽ (DirectComposition, Direct2D, DirectWrite), chuột, click-through, khay, nhiều màn hình, vòng lặp; command của Cài đặt/Chat ở `commands.rs`.
- `native/src/pond.rs`, `native/src/pond/looks.rs`: vẽ góc câu cá, kiểu hồ, kiểu cần (giá ở `packages/core/src/tackle.json`). Sửa cách vẽ hay thêm kiểu thì chạy `pnpm render:ponds` rồi `pnpm prepare:website` để ảnh demo câu cá trên trang (`website/img/fishing/`) khớp app.
- `desktop/backend/`: phần Rust không có giao diện (cài đặt, lưu trạng thái, thời tiết, giờ ngồi máy, chat, cập nhật, danh sách cửa sổ). Không thay đổi hành vi Windows mà không kiểm tra trên Windows.
- `desktop/src-tauri/`: `tinyworld.exe`, chạy overlay hoặc (với `--ui`) cửa sổ Cài đặt/Chat; `desktop/src/settings/` và `desktop/src/chat/` là React.
- `packages/sim/`: phần TypeScript dùng chung cho Cài đặt và trang giới thiệu (thời tiết, âm lịch, lịch sự kiện, câu pet nói).
- `assets/sprite-sources/<source>/`: file nguồn của nhân vật, đúng bốn sheet tư thế 4 cột (`idle-walk-run.png`, `sleep-react-fall.png`, `dragged-land-dizzy.png`, `climb-perch-jump.png`), `prompt.txt` và `palette.json`; không lưu bản `-v2`.
- `assets/sprites/<pack>/`: output chạy app (`pet.json` và WebP); không chỉnh trực tiếp vì script sẽ ghi đè.
- `assets/pet-imports/`: cách nhập pet từ nguồn ngoài (Petdex). App không kèm sẵn pet nhập nào (gỡ ngày 2026-12-09), người dùng tự nhập trong app; `scripts/import-pet.mjs` giữ lại để tạo pack `p-*` từ `<pack>/import.json` khi cần. Ảnh gốc tải về `.cache/pets/` (không vào git).
- `packages/core/src/petImport.ts`: cách đổi pet Petdex sang pack, dùng chung cho `scripts/import-pet.mjs` và cửa sổ Nhập pet (`desktop/src/importer/`, dựng trong Web Worker). Có pack `p-*` trong repo thì sửa file này xong chạy `node scripts/import-pet.mjs build` và soát diff của chúng. Pet người dùng nhập trong app nằm ở `pets/u-*` trong thư mục dữ liệu (`desktop/backend/src/user_pets.rs`), overlay kiểm tra pack trước khi nhận.

## Thêm hoặc sửa nhân vật

Nhân vật mới được **nhập từ nguồn ngoài** (hiện là Petdex) bằng `scripts/import-pet.mjs`; đọc `assets/pet-imports/README.md` trước. Quy ước của chủ repo:

- Chỉ dùng ảnh có sẵn của nguồn: chọn frame (`pick`), chỉnh cỡ (`sizes`), lật, xoay, thêm chuyển động bằng code. Không cho AI (Codex, imagegen) vẽ hay sửa frame: đã thử, AI làm mất mắt, bóp méo thân, đổi cỡ, vẽ sai dáng.
- Giữ nguyên Boggo (`c-boggo`), nhân vật mặc định, trừ khi chủ repo bảo sửa.
- Repo làm cho vui, không thương mại: pet fan-art của cộng đồng (Pokémon, Chiikawa, meme...) dùng được, không cần hỏi lại về bản quyền. Ghi công người vẽ trong bảng của `assets/pet-imports/README.md` (`build` tự ghi).
- Trước khi tải pet mới, gửi danh sách ứng viên (tên, mô tả, link Petdex) để chủ repo duyệt.
- Chủ repo tự xem ảnh và animation để duyệt. Test và `--check` chỉ chứng minh frame không lệch chân, không chạm mép; không chứng minh ảnh đẹp. Khi đưa duyệt, gửi ảnh động từng trạng thái và soát trước: đủ mắt, không đổi cỡ giữa các trạng thái, thân không bị bóp hay kéo dài, dáng đúng trạng thái, không còn chấm rác quanh viền.

Boggo vẽ theo bốn sheet tư thế (`CREATE_PET.md`, `assets/README.md`). Sửa Boggo: sửa sheet nguồn, khai báo trong `PETS` của `scripts/prepare-sprites.mjs`, sau đó chạy:

```powershell
node scripts/prepare-sprites.mjs --pet=<source>
pnpm test:sprites
```

Sheet được cắt bằng các khoảng alpha giữa các pose, nên pose không được chạm nhau hay chạm mép ảnh. Sinh lại sheet thì soát từng frame xem đủ tay chân trước khi nhận: `--check` không bắt được lỗi giải phẫu. Mỗi pack cần 12 animation theo thứ tự: `idle`, `walk`, `run`, `sleep`, `react`, `fall`, `dragged`, `land`, `dizzy`, `climb`, `perch`, `jump`.

## CI và Git

- Workflow Build chạy khi push vào `main` hoặc `test`, xuất installer và portable `.exe` dưới dạng Actions artifacts.
- Workflow Release chỉ chạy tay và tạo GitHub Release.
- Dùng `test` để kiểm thử artifact trước khi merge vào `main`.
- Trước khi commit thay đổi sprite hoặc script, chạy ít nhất `pnpm test:sprites`; trước thay đổi rộng hơn chạy `pnpm test`, `pnpm typecheck` và hai lệnh `cargo test` ở trên.
