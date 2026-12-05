# Pet nhập từ nguồn ngoài

Các pet ở đây lấy từ cộng đồng (hiện là [Petdex](https://petdex.dev)), không vẽ theo bốn sheet của
[sprite-sources](../sprite-sources/README.md). [`scripts/import-pet.mjs`](../../scripts/import-pet.mjs) đổi chúng sang
sprite pack của app (`../sprites/<pack>/`: `pet.json` + `atlas.webp`).

**Chỉ dùng ảnh có sẵn của nguồn, không cho AI vẽ thêm.** Sheet Petdex không có dáng leo, ngủ, choáng, rơi hay bị
xách riêng. Với mỗi trạng thái đó, người nhập chọn frame gốc gần nhất (nhắm mắt để ngủ, giơ tay để leo...), rồi code
lật, chỉnh cỡ và thêm chuyển động: đung đưa, chao nghiêng, thở. Trước đây đã thử cho Codex vẽ bù các dáng này nhưng
bỏ, vì AI vẽ sai giải phẫu, mất mắt, bóp méo thân và đổi cỡ nhân vật.

Cách đổi nằm ở [`packages/core/src/petImport.ts`](../../packages/core/src/petImport.ts), dùng chung cho script và cửa
sổ **Nhập pet** trong app (Cài đặt → Nhân vật → Nhập pet). Trong app, người dùng lấy pet từ link Petdex, file zip tải từ
Petdex hay thư mục pet, rồi chọn frame trên màn xem trước; pet lưu ở thư mục dữ liệu (`pets/u-<tên>/`: `pet.json`,
`atlas.webp`, ảnh gốc và `import.json` cùng định dạng dưới đây, nguồn có thể là `"type": "file"`), không vào repo.
Script đổi cỡ bằng sharp, app bằng Lanczos3 viết tay (`resample`), nên ảnh hai bên không giống nhau từng byte. Sửa
`petImport.ts` thì chạy `node scripts/import-pet.mjs build` và soát diff: các pack `p-*` phải ra y như cũ, trừ khi đổi
có chủ ý.

## Một thư mục nhập

Mỗi pet là một thư mục `<pack>/` chỉ gồm `import.json`:

| Trường | Nội dung |
|---|---|
| `name` | Tên hiện trong Cài đặt |
| `facing` | Hướng nhân vật nhìn trong frame đi: `"right"` (mặc định) hoặc `"left"`. Ghi vào `pet.json`, overlay lật theo đó; frame giữ như ảnh gốc |
| `height` | Chiều cao dáng đứng trong khung 192 (mặc định 132, pet hiện cao khoảng 66 px ở cỡ 100%) |
| `source` | Nguồn: trang, người vẽ, link ảnh, sha256. Ảnh gốc không lưu trong repo; `build` tải về `.cache/pets/<pack>/` (đã bỏ khỏi git) và báo lỗi nếu sha256 khác lúc nhập |
| `measure` | Hàng dùng để đo `height` khi `idle` của nguồn không phải dáng đứng (Snorlax: `"waving"`) |
| `sizes` | Chỉnh cỡ hàng vẽ to/nhỏ khác thường, xem dưới |
| `pick` | Chọn frame cho từng trạng thái, xem dưới |

## Cách đổi

Sheet Petdex (định dạng pet của Codex) là lưới 8 cột, ô 192×208, các hàng `idle`, `running-right`, `running-left`,
`waving`, `jumping`, `failed`, `waiting`, `running`, `review` (bản v2 thêm hai hàng, không dùng). Mỗi frame được làm
sạch (xem dưới), thu về cỡ `height`, đặt chân ở y=179; các frame của một trạng thái canh giữa chung nhưng giữ độ lệch
giữa các frame.

| Trạng thái | Mặc định lấy | Thường chọn lại thành |
|---|---|---|
| `idle`, `perch` | `idle` | |
| `walk`, `run` | `running-right` (run nhanh hơn) | |
| `react` | `waving` | |
| `jump` | `jumping`: ngồi thụp, bay, chạm đất, đứng dậy | khi hàng `jumping` vẽ khác kiểu các hàng kia (Aurelion Sol): đúng 4 frame theo thứ tự đó, lấy ở hàng khác, không thêm `motion`. Frame bay hiện suốt lúc pet bay lên mép cửa sổ |
| `land` | `jumping`, từ lúc chạm đất tới lúc đứng | vài frame từ lúc chạm đất tới lúc đứng; chọn nhiều hơn 4 thì fps tăng cho chạy hết trong 0,25 giây |
| `sleep` | `waiting` | một frame nhắm mắt (thường ở `waiting`, `idle`, `review` hay một dáng nằm ở `failed`) + `"motion": "breathe"` |
| `dizzy` | frame đầu của `failed` | frame mắt xoáy hay mặt ngơ ngác; app tự thêm lảo đảo và sao bay |
| `climb` | `waving` | hai frame giơ tay về phía tường (phía nhân vật nhìn: bên phải, hay bên trái nếu `facing` là `left`); nhân vật đối xứng thì thêm hai frame đó lật ngang để giơ tay luân phiên |
| `fall` | frame bay của `jumping` + `"motion": "tilt"` | vài frame dang tay của `jumping` + `tilt` |
| `dragged` | frame bay của `jumping` + `"motion": "swing"` | một frame dang hay giơ tay + `swing` |

### `pick`

```json
"pick": {
  "sleep": { "row": "waiting", "frames": [1], "motion": "breathe" },
  "climb": { "frames": ["waving:2", "waving:1", "waving:2:flip", "waving:1:flip"] },
  "walk": { "frames": ["running-left:0:flip", "running-left:1:flip"] },
  "idle": { "row": "waiting" }
}
```

- `row`: hàng lấy frame. Chỉ có `row` thì lấy cả hàng.
- `frames`: số thứ tự frame trong `row`, hoặc `"hàng:số"`. Thêm `:flip` để lật ngang (giơ tay bên kia, hay dùng hàng đi
  sang trái thay hàng đi sang phải).
- `motion`: chuyển động code thêm vào, các frame đã chọn được dùng lần lượt:
  - `swing`: đung đưa quanh đỉnh đầu, như bị xách gáy (8 frame).
  - `tilt`: chao nghiêng quanh giữa thân (8 frame).
  - `breathe`: thở chậm, thân hạ xuống và bè ra chút, chân giữ trên đất (6 frame).
  - `false` tắt chuyển động mặc định.
- `angle`: xoay cả nhóm frame một góc cố định quanh chân (độ, dương là theo chiều kim đồng hồ).
- `flip`: `true` lật ngang cả trạng thái, `false` giữ như ảnh gốc. Không ghi thì tự lật, xem dưới.

### Tự lật cho cùng hướng với frame đi

App lật cả pack theo hướng pet đang đi, nên mọi trạng thái phải nhìn cùng phía với frame đi. Nhiều sheet vẽ các hàng
khác nhìn ngược phía (Boba, Momonga: đuôi bên phải ở mọi hàng trừ hàng chạy), pet đi sang phải rồi dừng lại thì quay
đầu. Lúc đổi, mỗi trạng thái (trừ `walk` và `climb`) được so với frame đi: các frame và bản lật của chúng, thu về một
lưới màu phủ khung bao, cái nào giống frame đi hơn. Lệch về phía ngược quá 0,10 thì lật cả trạng thái (cả nhóm, không
lật lẻ từng frame). Nhân vật nhìn thẳng ra điểm gần 0 nên giữ nguyên. `build` in ra trạng thái nào đã tự lật; sai thì
ghi `flip` trong `pick`. Leo không tự lật vì cần tay giơ về phía tường chứ không theo hướng thân (Momonga giơ tay về
phía đuôi); trong cửa sổ Nhập pet, ô Leo có vạch tường đúng chỗ overlay áp tường để soát.

### `sizes`

Có nguồn vẽ vài hàng to hay nhỏ hơn dáng đứng (Duo: hàng `jumping` nhỏ 14% để cánh giơ lên vẫn vừa ô; Usagi: hàng
`idle` to hơn các hàng khác 15%), làm pet đổi cỡ khi đổi trạng thái. `sizes` phóng hay thu các hàng đó cho bằng: một
số cho cả hàng, hoặc mảng theo từng frame:

```json
"sizes": { "jumping": 1.16, "waving": [1, 1.09, 1.14, 1.1] }
```

`build` in gợi ý những hàng có vẻ vẽ khác cỡ (ước theo diện tích thân). Gợi ý có thể sai, vì dáng dang tay hay dáng
nằm cũng làm diện tích khác đi. Đo chắc hơn theo một chi tiết không đổi giữa các dáng: khoảng cách hai mắt, bề ngang
đầu, mảng tóc, mũ.

### Làm sạch

Sheet tách nền chưa sạch để lại chấm xám lấm tấm quanh viền và dưới chân (Snorlax). Chấm dưới chân còn làm lệch vạch
chân. Script bỏ mọi mảng rời thân có dưới 16 pixel đặc (ô 192×208), cùng pixel gần trong suốt lơ lửng. Phần vẽ thật
đứng rời thân, như bong bóng ngủ, đốm lấp lánh, vệt run, quả táo rơi, đều từ 37 pixel đặc trở lên nên được giữ.

## Lệnh

```powershell
node scripts/import-pet.mjs add petdex:boba          # tải, ghi import.json, tạo pack p-boba
node scripts/import-pet.mjs add folder:<thư mục> --id=p-ten --author="Người vẽ"   # thư mục pet.json + spritesheet
node scripts/import-pet.mjs build                    # tạo lại mọi pack nhập (sau khi sửa import.json)
node scripts/import-pet.mjs build p-boba p-duo       # tạo lại vài pack
node scripts/import-pet.mjs --check                  # kiểm tra (chạy trong pnpm test:sprites)
```

`build` còn ghi lại bảng ghi công dưới đây và dữ liệu trang xem trước
([sprite-sources/index.html](../sprite-sources/index.html)).

## Nhập một pet mới

1. Gửi danh sách ứng viên (tên, mô tả, link Petdex) cho chủ repo duyệt trước khi tải.
2. `add petdex:<slug> --id=p-<tên> --name="Tên — Loài"`.
3. Mở ảnh nguồn `.cache/pets/<pack>/source.*` cùng `pet.json` của Petdex, xem từng hàng. Chọn `pick` cho `sleep`,
   `dizzy`, `climb`, `fall`, `dragged`; sửa `idle`, `walk` nếu hàng nguồn mang nghĩa khác tên hoặc vẽ khác cỡ. `build`
   nhắc những trạng thái còn lấy mặc định.
4. So cỡ đầu và mắt giữa các trạng thái; lệch thì thêm `sizes`.
5. `build`, rồi xem animation trong [trang xem trước](../sprite-sources/index.html). Soát từng trạng thái: đủ mắt, không
   đổi cỡ, dáng đúng trạng thái, không còn rác quanh viền.
6. Thêm câu giới thiệu nhân vật (persona) vào `packages/core/src/i18n/vi.json` và `en.json`.
7. `pnpm test:sprites`.

Lỗi hay gặp ở sheet ngoài, đã gặp trong lượt đầu:

- Hàng đi vẽ ngược hướng: Aurelion Sol (`aurelion-sol-2`) vẽ cả `running-right` lẫn `running-left` nhìn sang trái,
  nên pet đi lùi. Đặt `"facing": "left"`. Cửa sổ Nhập pet có dải cho pet đi qua lại để thấy lỗi này ngay.
- Hàng mang nghĩa khác tên: `idle` của Snorlax là nằm ngủ, nên đổi `idle`/`perch` sang `waiting` và `sleep` sang `idle`.
- Hàng vẽ khác cỡ: Duo, Hachiware, Boba, Usagi, Snorlax. Riêng `running-right` của Pikachu nhỏ còn 0,71, nên dùng
  `running-left` lật ngang.
- Nhân vật không đối xứng (đuôi, cốc, táo): đừng lật qua lại trong cùng một trạng thái, đuôi sẽ nhảy bên.
- Hàng `failed` hay có dáng khóc, nằm gục. Hàng `failed` của Usagi là một bộ đồ hoá trang khác hẳn, không dùng được.

## Ghi công

<!-- credits -->
| Pack | Tên | Nguồn | Người vẽ |
|---|---|---|---|
| `p-boba` | Boba — Otter | [Petdex](https://petdex.dev/pets/boba) | railly |
| `p-chiikawa` | Chiikawa | [Petdex](https://petdex.dev/pets/chiikawa-buchiguoshu) | guos120 |
| `p-duo` | Duo — Owl | [Petdex](https://petdex.dev/pets/duo) | railly |
| `p-hachiware` | Hachiware | [Petdex](https://petdex.dev/pets/hachiware) | rui l. |
| `p-momonga` | Momonga | [Petdex](https://petdex.dev/pets/momonga) | 1sh1ro |
| `p-pikachu` | Pikachu | [Petdex](https://petdex.dev/pets/capvolt) | zlss g. |
| `p-snorlax` | Snorlax | [Petdex](https://petdex.dev/pets/kabi) | tfeng9669 |
| `p-usagi` | Usagi | [Petdex](https://petdex.dev/pets/usagi-9) | immagurl |
<!-- /credits -->
