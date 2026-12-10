# Assets

Thư mục này chứa **file gốc** của logo và hình nhân vật. Không sửa trực tiếp icon hay sprite đã tạo
ra; thay file gốc ở đây rồi chạy lại lệnh tạo.

| File | Dùng cho |
|---|---|
| `icon.png` | Logo TinyWorld nền trong suốt: pet màu kem ôm hành tinh xanh, có mầm cây; dùng cho app, tray, setup và portable |
| `branding/logo-prompt.txt` | Prompt gốc để tạo logo bằng imagegen |
| `sprites/<pack>/` | Sprite pack chạy trong app: `pet.json` + ảnh WebP, do `scripts/prepare-sprites.mjs` tạo ra |
| `sprite-sources/` | Bốn sheet tư thế, prompt của Boggo và trang xem animation ([README](sprite-sources/README.md)) |
| `pet-imports/` | Cách nhập pet từ Petdex vào bản cài; hiện không kèm pet nhập nào ([README](pet-imports/README.md)) |

## Sprite pack

Mỗi pack là một thư mục trong `sprites/`, có file `pet.json` mô tả các animation. Người dùng chọn
nhân vật trong tray → **Cài đặt…** → **Nhân vật** (lưu tên thư mục vào `settings.json`). Chưa chọn,
hoặc pack đã chọn không còn, thì dùng nhân vật **mặc định Boggo** (`c-boggo`, hằng `DEFAULT_PACK` trong
`native/src/sprites.rs` và `desktop/src/sprites/sprites.ts`); thiếu cả pack này thì dùng pack đầu tiên
theo tên thư mục. Pack có
`pet.json` lỗi không hiện trong danh sách; chưa có pack nào (hoặc pack lỗi khi nạp) thì dùng pet tạm
(cục blob 16×16 vẽ bằng code) và in lý do lỗi ra console (tray → **Mở DevTools** khi chạy dev).

```
assets/sprites/c-boggo/
├── pet.json
├── idle.webp
├── walk.webp
└── ...              # đủ 12 animation (cả climb, perch, jump), mỗi file một dải 4 frame
```

Pack Boggo (`c-boggo`) do script tạo từ các sheet trong `sprite-sources/`: mỗi animation 4 frame
**192×192**, alpha 0 hoặc 255, viền tối vẽ sẵn trong ảnh, chân cùng hàng y=179, quay sang phải.
`scale: 0.5` cho khung 96×96 CSS pixel ở cỡ 100%; ở cỡ 200% một pixel ảnh là một CSS pixel.

Pet nhập từ Petdex (pack `p-*` qua script, hay `u-*` người dùng nhập trong app; [pet-imports/README.md](pet-imports/README.md)): cùng khung 192×192, chân ở
y=179, nhưng vẽ mượt (`pixelArt: false`, alpha mềm ở mép), mỗi animation 1–8 frame, cả 12 animation nằm chung một
`atlas.webp` (WebP lossy chất lượng 92, alpha giữ nguyên) và dùng `row` trong manifest; trạng thái dùng chung
frame (như `walk` và `run`) trỏ chung một hàng.

## Thêm nhân vật

- **Nhập từ nguồn ngoài**: người dùng tự nhập trong app; muốn kèm vào bản cài thì đổi pet Petdex hoặc thư mục pet cùng định dạng bằng
  `scripts/import-pet.mjs`, chỉ dùng ảnh có sẵn của nguồn. Chi tiết: [pet-imports/README.md](pet-imports/README.md).
- **Vẽ theo bốn sheet tư thế** như Boggo: đặt bốn sheet 4 cột vào `sprite-sources/<tên>/`, khai báo trong `PETS` của
  `scripts/prepare-sprites.mjs` rồi chạy script. Chi tiết: [sprite-sources/README.md](sprite-sources/README.md).
- **Pack tự làm**: tạo `sprites/<tên-pack>/` gồm các ảnh PNG hoặc WebP và `pet.json` (xem bên dưới). Pack này
  không qua script nên `--check` không kiểm tra. App vẽ nguyên ảnh, không thêm viền, nên nhân vật
  màu sáng cần có viền tối vẽ sẵn để không chìm vào nền sáng.

Vite gom pack vào bản build, nên thêm hoặc sửa pack chỉ cần chạy lại `pnpm dev:desktop`.

## `pet.json`

Ví dụ rút gọn (theo kiểu `c-boggo`), mỗi animation một file WebP dải ngang:

```json
{
  "name": "Boggo — Coder Frog",
  "frameWidth": 192,
  "frameHeight": 192,
  "scale": 0.5,
  "anchor": { "x": 96, "y": 180 },
  "animations": {
    "idle": { "image": "idle.webp", "frames": 4, "fps": 5 },
    "walk": { "image": "walk.webp", "frames": 4, "fps": 8 },
    "react": { "image": "react.webp", "frames": 4, "fps": 8, "loop": false },
    "dizzy": { "image": "dizzy.webp", "frames": 1, "fps": 1 }
  }
}
```

Nhiều animation chung một sheet thì dùng `row` (như pet nhập):

```json
"walk": { "image": "atlas.webp", "row": 1, "frames": 4, "fps": 8 }
```

| Trường | Bắt buộc | Mặc định | Ý nghĩa |
|---|---|---|---|
| `frameWidth`, `frameHeight` | có | | Kích thước một frame (pixel của ảnh gốc) |
| `name` | | `"pet"` | Tên hiển thị |
| `scale` | | `2` | Tỉ lệ vẽ ở cỡ 100%: frame 192×192 với scale 0.5 thành 96×96 CSS pixel |
| `pixelArt` | | `true` | Phóng to kiểu pixel art, không làm mờ. Hình vẽ mượt thì đặt `false` |
| `facing` | | `"right"` | Hướng nhân vật nhìn trong ảnh gốc; đi ngược hướng thì app tự lật |
| `anchor` | | giữa mép dưới frame | Điểm chân nhân vật trong frame. Frame có khoảng trống dưới chân thì giảm `y` cho pet chạm đất |
| `mouthY` | | tự đoán | Hàng pixel của miệng ở frame đầu của `idle`: lúc trời lạnh pet thở ra khói từ mép mặt ở hàng này. Không ghi thì app lấy chỗ nhô ra trước nhất của phần mặt, dễ nhầm với tay, mũ, tai nghe |
| `animations` | có | | Mỗi animation của engine ứng với một ảnh |

Mỗi animation:

| Trường | Bắt buộc | Mặc định | Ý nghĩa |
|---|---|---|---|
| `image` | có | | File ảnh (PNG/WebP), đường dẫn tương đối so với `pet.json`. Không phân biệt hoa thường |
| `fps` | có | | Tốc độ animation (0.5–60) |
| `frames` | | hết ảnh | Số frame. Bỏ trống thì lấy hết các frame từ `start` tới cuối ảnh |
| `start` | | `0` | Frame bắt đầu, đếm từ trái sang phải rồi xuống hàng |
| `row` | | `0` | Hàng bắt đầu, khi nhiều animation nằm chung một sheet |
| `loop` | | `true` | `false`: chạy một lần rồi dừng ở frame cuối |

Tên animation engine dùng: `idle` (bắt buộc), `walk`, `run`, `sleep`, `dragged` (bị nhấc lên),
`fall`, `land` (vừa tiếp đất), `react` (bị click), `dizzy` (choáng khi rơi từ cao), `climb` (leo cạnh
cửa sổ, mặt quay vào tường, tay chạm mép frame phía trước), `perch` (ngồi ở mép cửa sổ), `jump` (nhảy
giữa cửa sổ: đúng 4 frame lấy đà, bay, chạm chân, đứng dậy; app tự chọn frame theo cú nhảy nên `fps`
không dùng tới). Pack thiếu animation vẫn chạy được, animation thiếu được thay như sau:

| Thiếu | Dùng thay |
|---|---|
| `walk` / `run` | cái còn lại trong hai cái, không có thì `idle` |
| `dragged` / `fall` | cái còn lại trong hai cái, không có thì `idle` |
| `climb` | `dragged`, không có thì `idle` |
| `jump` | `react` |
| `sleep`, `dizzy` | đứng yên ở frame đầu của `idle` |
| khác | `idle` |

Lúc leo, app đặt pet cách tường đúng khoảng từ điểm chân tới pixel xa nhất về phía trước trong
`climb`, nên tay nhân vật chạm vào cạnh cửa sổ.

Lúc choáng app tự cho pet lảo đảo và vẽ sao bay vòng quanh đầu, nên `dizzy` chỉ cần mặt choáng
(pack có sẵn dùng đúng một frame). Frame này được giữ suốt 2,5 giây nên cần mảng màu phẳng: vân lấm
tấm (hai màu gần nhau xen kẽ từng pixel) trông như nhiễu khi pet lảo đảo. Lúc ngủ app không vẽ thêm gì: `sleep` tự thể hiện (nhắm mắt,
cuộn người).

## Thay logo

1. Thay `assets/icon.png` bằng PNG vuông, nền trong suốt, tối thiểu 1024×1024.
2. Tạo lại icon từ thư mục gốc repo (PowerShell):
   ```powershell
   pnpm icons:desktop
   ```
   Script dùng Tauri CLI, cập nhật `icon.ico` và các PNG trong `desktop/src-tauri/icons/`.
   Icon macOS, Microsoft Store, Android/iOS chỉ nằm trong `target/`, không đưa vào repo (app chỉ chạy Windows).
   Sau đó [`scripts/small-icons.mjs`](../scripts/small-icons.mjs) vẽ lại cỡ **16, 24, 32 px** theo lưới
   pixel và dựng lại `icon.ico`: thu nhỏ logo lớn xuống các cỡ này thì mắt, miệng nhoè hết, mà tray và
   thanh tiêu đề lại dùng đúng các cỡ đó. Đổi hẳn hình logo thì sửa luôn hình vẽ trong script này
   (`node scripts/small-icons.mjs --preview xem.png` để xem thử).
3. Build lại app bằng `pnpm build:desktop`. Setup và uninstaller dùng `icons/icon.ico`;
   executable và tray dùng bộ icon cùng nguồn. Workflow Build và Release tự tạo lại icon trước khi build.
   Khi đang chạy dev, sửa `icon.ico` không tự nhúng lại vào exe: chạm vào `desktop/src-tauri/build.rs`
   (hoặc chạy lại `pnpm dev:desktop` sau `cargo clean`) để build script chạy lại.
