---
name: pond-art
description: Vẽ và sửa hình pixel của góc câu cá TinyWorld (hồ, bờ, cây cối, đồ trang trí, cần, phao, hiệu ứng, chuyển động, cỡ góc câu theo cỡ pet), thêm kiểu hồ, kiểu cần mới cho Cửa hàng, và hình cá trong bảng cá. Dùng khi thêm hay sửa kiểu hồ, kiểu cần, cây, cảnh ban đêm, ánh sáng, hiệu ứng đột biến, cỡ góc câu, hoặc thêm hay sửa loài cá, biến thể cá.
---

# Vẽ góc câu cá và cá

Góc câu vẽ bằng Direct2D trong overlay (Rust), không dùng ảnh: mọi hình là code. Cá là chữ trong bảng cá (JSON), sinh
bằng script. Đọc phần liên quan trước khi sửa; cuối file là các lỗi chủ repo đã bắt, đừng lặp lại.

Chủ repo duyệt bằng mắt ở **cỡ thật**. Không bao giờ báo "ổn", "rõ" khi mới xem ảnh phóng to.

## Chỗ nào ở đâu

- `native/src/pond.rs`: `Scene` (khung, lớp vẽ, phao, dây, cá treo, cá văng lên bờ, cầu vồng và hiệu ứng đột biến),
  các hằng cỡ (`LEFT`, `RIGHT`, `ABOVE`, `ROD_*`, `FISH_CELL`, `RAINBOW_HEIGHT`...), `fish_art`.
- `native/src/pond/mask.rs`: `Mask`, lưới ô nguyên điểm ảnh cho hình tròn, elip (bóng cá, vòng sóng, `pixel_ring`).
- `native/src/pond/looks.rs`: enum `Style` (kiểu hồ), `Rod` (kiểu cần), bảng màu; vẽ hồ (`backdrop`, `banks`,
  `underwater`, `floating`, `ambient`), cần, phao, ánh sáng đêm (`rod_at_night`, `halo`, `bobber_glow`).
- `native/src/pond/looks/ponds_more.rs`, `rods_more.rs`: các hồ, cần thêm sau. Mỗi `match` trong `looks.rs` kết thúc
  bằng `_ => self.<tên>_more(...)`; hồ, cần mới vẽ ở hai file này.
- `native/src/pond/trees.rs`: cây cối theo lưới ô `Pixels`.
- `native/src/pond/frames.rs` + `examples/pond-frames`: dựng ảnh cho trang giới thiệu và Cửa hàng; test bỏ qua
  `ve_goc_cau_theo_co_pet` vẽ góc câu ở 5 cỡ pet để soát.
- `native/src/sim/fishing.rs`: ao (`Pond`, `layout`), bóng cá (`SHADOW_*`), mọi số đo px của mô phỏng.
- `scripts/fish.mjs` (CLI), `scripts/fish/draw.mjs` (cách vẽ cá), `scripts/fish/<nhóm>.mjs` (thông số từng loài) →
  `packages/core/src/fish/*.json`. Giá cần, hồ ở `packages/core/src/tackle.json`; tên, mô tả ở
  `packages/core/src/i18n/vi.json` và `en.json` (luôn sửa cả hai).
- Cài đặt: `desktop/src/settings/Fishing.tsx` (Giỏ cá, Cửa hàng), `FishBook.tsx` (Sổ cá, `FishSprite`), `settings.css`.

## Cỡ chuẩn (pet 100%, màn 100%)

Đồ vật mới phải cân với các số này. So bằng ảnh có pet đứng cạnh (`real.mjs`), không ước lượng.

| Thứ | Cỡ |
|---|---|
| Pet (Boggo) | rộng thân ~60 px, cao ~45–64 px; ngồi ở `spot` |
| Cả cảnh | 338×150 px: lề trái `LEFT` 38, lề phải `RIGHT` 40, trên mặt đất `ABOVE` 150 |
| Ao | `POND_WIDTH` 220 × `POND_DEPTH` 28 px |
| Ụ bờ phải | từ `right − 3` tới khoảng `right + 11`; đồ đứng ở độ cao mặt bờ phải nằm trọn trên đó |
| Cây bên phải | gốc ở `right + TREE_GAP` (16) trên `floor`, tán không vượt mép phải khung |
| Đồ trên bờ | cao tới khoảng 35–45 px trên mặt bờ (khung giếng 34 px + bờ gạch) |
| Cần | gốc lùi `ROD_BACK` 24 sau mép ao, ngọn ra `ROD_REACH` 84 và cao `ROD_HEIGHT` 96 (khoảng 100 px trên đất) |
| Cầu vồng | đỉnh `RAINBOW_HEIGHT` 60 px trên mặt nước, thấp hơn ngọn cần; 6 dải, mỗi dải dày đều 2 px |
| Bóng cá | dài 7–41 px theo bóng 1–7 (`SHADOW_LENGTH`), tối đa 50 px |
| Cá treo, cá văng | ô `FISH_CELL` 2 px (ô mịn 1 px), rộng tối đa 80 px (loài rộng nhất khoảng 40 cột) |

Hiệu ứng trên trời (cầu vồng, mây, trăng) không cao vượt ngọn cần, trừ cực quang và sao băng (vốn ở trên cao). Không
tăng các hằng trên để có thêm chỗ vẽ: chủ repo không muốn góc câu to ra chiếm chỗ làm việc. Muốn nét hơn thì vẽ chi
tiết hơn ở cùng cỡ.

## Cỡ theo cỡ pet (50%–200%)

Cả góc câu to nhỏ theo cỡ pet trong Cài đặt (`settings.size`, 0.5–2), đúng tỉ lệ như ở 100%.

- Mô phỏng: `Pond::scale` là cỡ pet (`World::set_pond_scale`, app gọi sau khi pet đổi cỡ xong). `layout` và mọi số đo
  px trong `fishing.rs` (`POND_WIDTH`, `POND_DEPTH`, `SPOT_MARGIN`, `POND_GAP`, `BOBBER_MARGIN`, độ dài bóng, tốc độ
  bơi, `APPROACH_*`, `FLEE_SPEED`) nhân `pond.scale`. Thêm hằng px mới thì cũng nhân. `relayout` co giãn phao, bóng cá
  khi đổi cỡ giữa buổi câu.
- Vẽ: code vẽ luôn tính theo **cỡ gốc** (pet 100%). `Pond::update` đặt `canvas.transform(scale(px · k))`,
  `Scene::x`/`y` đổi toạ độ overlay về cỡ gốc. Số đo lấy thẳng từ mô phỏng (như `shadow.length`) phải chia
  `self.scale`. Lề lớp vẽ (`LEFT`, `RIGHT`, `ABOVE`) nhân `k`.
- `pixel_art(true)` luôn bật, **kể cả khi thu nhỏ**: mỗi điểm ảnh lấy màu một px của cảnh, hình sắc. Đừng bật làm mịn
  cho pet dưới 100% (cả cảnh nhoè, chủ repo đã bắt). Đừng giữ đồ trang trí ở cỡ gốc khi thu nhỏ (cây to hơn pet, chủ repo
  đã bắt).
- Nét 1 px có thể rơi mất khi thu nhỏ: nét mảnh quan trọng (dây câu) dùng `self.hairline(w)` (không mảnh hơn một điểm
  ảnh thật). Chi tiết quan trọng nên dày từ 2 px.
- Cá: `fish_art` làm tròn ô theo điểm ảnh thật (ít nhất 1); ô mịn dưới 3/4 điểm ảnh thì vẽ hình thường `rows`.

## Luật vẽ pixel

1. **Nét sắc.** Mọi toạ độ, cỡ là số nguyên px của cảnh; làm tròn vị trí chuyển động (`.round()`) để hình không nhoè,
   không rung nửa ô. Quầng sáng (`halo`, `fill_circle`) được phép mềm vì quầng sáng vốn mờ.
2. **Hình tròn, elip, vòng dùng `Mask`.** Bóng cá, vòng sóng, bọt: `Mask::ellipse` rồi `draw` (lõi + viền 1 ô),
   `pixel_ring` cho vòng 1 px. Không dùng `stroke_ellipse` mảnh hay chồng `fill_ellipse` mờ: ở chế độ pixel nét đứt,
   trông như vòng lỗi.
3. **Bốn tông + viền.** Mỗi khối: viền (tối nhất), tối, giữa, sáng. Ánh sáng từ trên bên trái: mép trái, mép trên
   sáng; mép phải, mép dưới tối. Màu dịu, không bão hoà gắt.
4. **Hình hữu cơ (cây, đá lớn) vẽ qua `Pixels`.** Đặt ô (`set`, ô sau đè ô trước), dựng thân, cành, tán bằng `trunk`,
   `bough`, `limb`, `blob`, rồi `wood_pass` tô vỏ, cuối cùng `draw` gộp ô liền nhau trên một hàng thành một dải. Lá
   dừa: sống lá liền nét, lá chét rủ theo nhóm (`frond`), tàu sau vẽ trước. Đừng vẽ cây bằng `fill_ellipse` chồng nhau.
5. **Ngẫu nhiên cố định.** Chỗ đốm, lá, vân dùng `hash(seed...)`, không dùng số ngẫu nhiên mỗi khung (hình nhấp nháy).
6. **Chuyển động** theo `self.now`/`t`: lá đung đưa lệch nguyên ô (`trees::sway`), mỗi chùm một nhịp; vật bay đi theo
   `(t * tốc độ + i) % 1`; nháy sáng bằng `sin` của thời gian. Biên độ nhỏ (1–2 ô).
7. **Rác không quẫy như cá.** Hình rác treo, văng lên giữ thẳng.

## Ban đêm

- Cảnh đêm phải đọc được trên **nền tối** (trời đêm, màn hình đen). Màu gần đen như `0x1a1420` biến mất.
- Cây: `Pixels::draw(scene, light)` pha màu về `NIGHT` theo `0.55·(1 − light)` rồi thêm viền ánh trăng `MOON` ở mép
  trên, mép trái. Vật nhỏ không có viền thì đổi sang tông sáng khi `self.night` (dơi `0x8a82b0`).
- Đồ phát sáng (đèn, nấm, cần xịn) ban đêm có quầng `halo`; phao cần xịn có `bobber_glow`.

## Lớp và vùng cắt

- Mặt nước cắt bằng `push_clip`. **Quầng sáng, tia sáng của phao, đèn vẽ trước/ngoài vùng cắt** (như `bobber_glow`),
  nếu không quầng bị cắt thẳng ở mặt nước.
- Cây, đồ bên phải nằm trong lề `RIGHT`; tán, cành không vượt mép phải khung.
- Đồ trên bờ đứng trên ụ bờ (`mound`, đá, gạch); đồ xa mép hơn ụ bờ thì cắm xuống tận `floor` như cây. Không để chân,
  đế lơ lửng giữa không trung.
- Đồ đặt cạnh nhau không chồng lên nhau, không dính vào thân cây.

## Thêm kiểu hồ, kiểu cần

1. `looks.rs`: thêm biến thể vào `Style`/`Rod`, vào `ALL` (sửa độ dài mảng), `key`, bảng màu (`palette`, màu cần).
   Vẽ ở `ponds_more.rs`/`rods_more.rs` qua các nhánh `_ =>` có sẵn: hồ có `backdrop_more`, `underwater_more`,
   `floating_more`, `banks_more`, `ambient_more`; cần có `rod_more`, `rod_more_night`, `bobber_more`,
   `bobber_more_glow`.
2. `packages/core/src/tackle.json`: thêm giá, xếp theo giá tăng dần. Hạng theo giá (`lookTier` trong `fish.ts`):
   Thường ≤ 500, Đẹp ≤ 1500, Quý < 4000, Huyền thoại ≥ 4000. Càng đắt càng nhiều chi tiết, chuyển động: hạng Huyền thoại
   có hiệu ứng lúc cá cắn và lúc giật (cần: sáng chạy dọc thân, toé sáng; hồ: vòng sóng sáng quanh phao).
3. i18n (`vi.json`, `en.json`): `fish.rods.<key>` hay `fish.pondStyles.<key>` với `name`, `desc`.
4. Hồ mới cần **bốn loài riêng** (thường, hiếm, sử thi, huyền thoại) trong `scripts/fish/ponds.mjs` (`...atPond(key)`),
   thêm `fish.names`, `fish.hints` cho từng loài, rồi `node scripts/fish.mjs`. Test
   `kieu_ho_nao_cung_co_bon_loai_rieng_moi_hang_mot_loai`, `bang_gia_khop_kieu_can_kieu_ho` canh việc này.
5. `pnpm render:ponds` rồi `pnpm prepare:website`. Cửa hàng tự lấy ảnh `website/img/fishing/pond-<key>.webp`,
   `rod-<key>.webp` (338×150, hiện 1:1).

## Cá

- Mỗi loài: `art` (thông số cho `fish()`: `len`, `depth`, đuôi, vây, hoa văn, râu, màu) hoặc `hand` (vẽ tay từng hàng
  chữ), `shapes()`, `turtle()`. Sửa ở `scripts/fish/<nhóm>.mjs`, không sửa JSON. Trường `beak` không có tác dụng trong
  `draw.mjs`: muốn sừng, ngà thì dùng `barbels` (dài, chĩa ra trước) đổi màu.
- Bảng ghi `rows` (hình thường) và `fine` (hình mịn gấp đôi điểm ảnh, overlay vẽ ô nửa cỡ). `refine()` dùng Scale2x giữ
  cỡ và dáng, chép màu thân, vây, hoa văn từ bản dựng mịn, **giữ viền dày 2 ô mịn**, thêm chấm sáng mắt. Đừng làm mảnh
  viền, đừng dùng thẳng bản dựng mịn làm `fine`. Rác không có `fine`.
- Hoa văn đơn giản, đọc được ở cỡ nhỏ: một mảng loang rõ hơn nhiều nét vụn (rêu vẽ vụn trông như nét nguệch ngoạc).
- Cài đặt vẽ cá theo **ô cố định**, không co cho vừa khung: `FishSprite` với `cell` = số px CSS mỗi ô mịn (ô Sổ cá,
  Giỏ cá `cell={1}`, thẻ chi tiết `cell={2}`), phóng nguyên lần, `image-rendering: pixelated`.
- Biến thể màu (vàng, bạch tạng, trăng, tuyết, cực quang, sấm, nắng nóng, sương, gió) **tính lúc chạy** từ `ramps`,
  `eyes` trong `rates.json`, cùng thuật toán ở `draw.mjs` (`variant`), Rust (`fishing::recolor`), TS
  (`variantPalette`). Sửa thì sửa cả ba và test `doi_mau_bien_the_giong_het_script`.
- Lệnh:

```powershell
node scripts/fish.mjs                                  # ghi lại packages/core/src/fish/*.json
node scripts/fish.mjs --check                          # bảng khớp script, Rust và TS nhúng đủ nhóm
node scripts/fish.mjs --preview <out.png> --only=diec,chep --variants=moon,snow
```

## Cài đặt: Cửa hàng, Sổ cá, Giỏ cá

- Cửa hàng: băng thẻ vuốt ngang theo hạng (kéo, lăn chuột, ←/→, nút ‹ ›, chấm vị trí). Ảnh thẻ 338×150 hiện 1:1,
  `pixelated`. Dãy chấm phải nằm một dòng với ô đếm (32 cần: chấm 6 px, cách 4 px).
- Sổ cá, Giỏ cá không được nhảy khi đổi bộ lọc, đổi trang: lưới, danh sách giữ chiều cao một trang đầy, chừa sẵn chỗ
  thanh trang.
- Thang độ hiếm (`rarityOf`, `gradeOf` trong `packages/core/src/fish.ts`), thấp tới cao, nền ô, viền, chữ nút lọc và
  nhãn hạng cùng một màu: Thường trắng, Hiếm xanh lá, Quý xanh dương, Huyền thoại tím, Thần thoại vàng cam (huyền thoại
  chỉ ra vào ngày âm lịch đặc biệt hay theo trời), Bảy sắc cầu vồng, cao nhất (chỉ ra khi ao có đột biến). Rác xám.
  Hai hạng trên cùng tính từ điều kiện `only` của loài, không đổi bảng cá hay tỉ lệ ra cá.
- Cá biến thể (vàng kim, bạch tạng, trăng, tuyết, cực quang, sấm, nắng nóng, sương, gió) **không xếp chung** với ô loài
  thường: Sổ cá có khu riêng (lọc "Biến thể"), mỗi ô một cặp loài × biến thể đã câu, khung `variant-frame--<biến thể>`
  nền tối, viền phát sáng theo màu biến thể, vệt sáng chạy qua, đốm sao nháy: khác hẳn khung độ hiếm (nền sáng).
- Mỗi biến thể một hiệu ứng động riêng trên hình cá (`fish-sprite--<biến thể>`): vàng kim loé sáng, bạch tạng phập
  phồng hồng trắng, trăng sáng dần tối dần, tuyết lấp lánh, cực quang đổi màu, sấm chớp, nắng nóng rung như hơi nóng,
  sương mờ tỏ, gió lắc. Thêm biến thể mới thì thêm cả khung lẫn hiệu ứng riêng.
- Giỏ cá là một danh sách (không chia nhóm). Dòng cao cố định 59 px: tên không bị cắt, dài thì xuống tối đa hai dòng; nhãn
  biến thể, sao cỡ khủng nằm ở cột phải dưới giá; dòng phụ ngắn "cm · dd/mm hh:mm", đủ câu khi rê chuột.

## Soát bằng mắt (bắt buộc)

Test không chứng minh hình đẹp. Sau mỗi lần sửa cách vẽ:

1. `pnpm render:ponds` (build Rust, vài phút: chạy nền), ra `website/img/fishing/*.webp`.
2. Ảnh soát (ghi vào scratchpad rồi mở xem):
   - `node .claude/skills/pond-art/sheet.mjs <out.png> pond all` (mọi hồ, ngày và đêm) hoặc `... rod <cần...>` (cần
     trên hồ lotus, `POND=<hồ>` để đổi); `FRAME=<n>` xem khung khác. Ảnh phóng 2 lần: chỉ để tìm chỗ lỗi.
   - `node .claude/skills/pond-art/real.mjs <out.png> <hồ> <cần>`: hồ + cần + Boggo **ở cỡ thật** (`NIGHT=1` bản
     đêm, `SCALE=3` thêm bản phóng bên cạnh). Soát tỉ lệ và độ nét ở bản 1:1.
   - Sửa gì liên quan tới cỡ (hằng cỡ, `Pond::scale`, nét mảnh, đồ trang trí mới): chạy test
     `ve_goc_cau_theo_co_pet` rồi ghép bằng `pet-sizes.mjs`, soát cả 5 cỡ pet ở 1:1:

```powershell
$env:SOAT_DIR = "<scratchpad>\co"; $env:SOAT_POND = "oasis"   # SOAT_ROD=<cần> nếu cần
cargo test -p tinyworld-native --lib ve_goc_cau_theo_co_pet -- --ignored
node .claude/skills/pond-art/pet-sizes.mjs <scratchpad>\co <out.png>
```

3. Soát: mép phải không cắt cây; đồ không chồng nhau, không lơ lửng; ban đêm mọi thứ còn thấy rõ; quầng sáng không bị
   cắt; nét sắc, không nhoè ở mọi cỡ pet; đồ vật cân với pet (bảng Cỡ chuẩn).
4. Có thể thì xem trên app thật (`pnpm dev:desktop`): lệnh debug `debug_pet` (`fish`, `style:<hồ>`, `rod:<cần>`, `day`,
   `night`, `big`), `preview_mutation`, `preview_look`; chụp màn hình ở 1:1. Kiểm tra trước xem chủ repo có đang chạy
   bản dev không (cổng 1420, `tinyworld.exe`): đang chạy thì không bật bản thứ hai, không đổi cài đặt của họ.
5. `pnpm prepare:website` để trang giới thiệu dùng ảnh mới. `render:ponds` có thể đổi đuôi dòng `fishing.json`: trả
   lại CRLF như các file khác trong bản làm việc.
6. Gửi chủ repo ảnh soát ở cỡ thật (ngày và đêm, các cỡ pet nếu có liên quan) để duyệt.

Kiểm tra code: `cargo test -p tinyworld-native`, `cargo clippy -p tinyworld-native --all-targets`, `pnpm test:sprites`
(có kiểm bảng cá khớp script), `pnpm typecheck` nếu sửa Cài đặt.

## Lỗi chủ repo đã bắt

- Cây vẽ bằng elip chồng nhau: lệch, giả, mép nhoè. Đã thay bằng `Pixels`.
- Cây dừa chấm chấm, gãy, ban đêm nát: lá phải có sống liền nét, lá chét theo nhóm.
- Cành cây khô hồ ma và dơi màu gần đen: ban đêm không thấy.
- Quầng phao cần xịn bị cắt phẳng ở mặt nước vì vẽ trong vùng cắt.
- Tán phong, cành cây khô vượt mép phải khung, bị cắt.
- Bia mộ dính vào gốc cây.
- Khung giếng, miếu, cổng đặt quá ụ bờ: chân, đế lơ lửng.
- Bóng cá có quầng elip và vòng sóng nét mảnh: trông như "vòng lỗi" quanh cá. Dùng `Mask`.
- Cầu vồng cao bằng nửa bề ngang ao (~125 px), cao hơn ngọn cần, lấn cả cảnh. Đã hạ còn 60 px.
- Cầu vồng mờ tới mức gần như không thấy (nét 2 px, alpha 0,5): tô kín từng dải, alpha 0,82.
- Góc câu không theo cỡ pet: pet 200% thì hồ bé tí, pet 50% thì hồ quá to.
- Pet dưới 100% vẽ có làm mịn: cả cảnh nhoè ("mờ tịt"). Rồi giữ nét bằng cách không thu nhỏ hình: cây dừa to hơn pet.
  Đúng là thu nhỏ cả cảnh, vẫn tắt làm mịn.
- Nhãn nhiệt độ đè lên cần và bến lúc câu (pet sát mép trái nên nhãn sang trước mặt): lúc câu nhãn lên trên đầu.
- "Gấp đôi điểm ảnh" nghĩa là nét và chi tiết hơn ở cùng cỡ, không phải phóng to.
- Hình cá mịn dựng lại từ thông số: nhỏ hơn và lệch dáng hình gốc. Phải bám hình gốc (Scale2x).
- Làm mảnh viền cá mịn còn 1 ô: phóng to trông gọn nhưng ở cỡ thật cá nhạt, mờ ("càng sửa càng mờ").
- Sổ cá co hình cho vừa khung: cá to thì nhỏ lại, cá nhỏ thì phóng to, mỗi ô một kiểu. Phải ô cố định.
- Sổ cá, Giỏ cá giật lên khi đổi bộ lọc hay đổi trang.
- Viền ô, chữ nút lọc dùng bảng màu khác nền ô (hiếm nền xanh lá mà viền xanh dương...): phải cùng một màu theo hạng.
- Cá biến thể xếp lẫn với ô loài thường. Rồi lại chia nhóm biến thể trong Giỏ cá: chủ repo chỉ muốn khu riêng ở Sổ cá.
- Tên cá trong Giỏ cá bị cắt "…" hoặc xuống dòng tràn khỏi khung (chỉ còn thấy nửa sau của tên).
- Báo "rõ", "ổn" sau khi chỉ xem ảnh phóng to. Luôn kết luận ở ảnh 1:1.
