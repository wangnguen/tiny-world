---
name: pond-art
description: Vẽ và sửa hình pixel của góc câu cá TinyWorld (hồ, bờ, cây cối, đồ trang trí, cần, phao, hiệu ứng, chuyển động) và hình cá trong bảng cá. Dùng khi thêm hay sửa kiểu hồ, kiểu cần, cây, cảnh ban đêm, ánh sáng, hoặc thêm hay sửa loài cá, biến thể cá.
---

# Vẽ góc câu cá và cá

Góc câu vẽ bằng Direct2D trong overlay (Rust), không dùng ảnh: mọi hình là code. Cá là chữ trong bảng cá (JSON), sinh
bằng script. Đọc phần liên quan trước khi sửa; cuối file là các lỗi đã gặp, đừng lặp lại.

## Chỗ nào ở đâu

- `native/src/pond.rs`: `Scene` (khung, lớp vẽ, phao, dây, cá treo, cá văng lên bờ), các hằng cỡ (`LEFT`, `RIGHT`,
  `ABOVE`, `FISH_CELL`...).
- `native/src/pond/looks.rs`: kiểu hồ (`backdrop`, `banks`, hiệu ứng trên mặt ao), kiểu cần, ánh sáng cần ban đêm
  (`rod_at_night`, `halo`, `bobber_glow`).
- `native/src/pond/trees.rs`: cây cối theo lưới ô `Pixels`.
- `native/src/pond/frames.rs` + `examples/pond-frames`: dựng khung hình cho trang giới thiệu.
- `scripts/fish.mjs` (CLI), `scripts/fish/draw.mjs` (cách vẽ cá), `scripts/fish/<nhóm>.mjs` (thông số từng loài) →
  `packages/core/src/fish/*.json`. Giá cần, hồ ở `packages/core/src/tackle.json`; tên, mô tả ở `packages/core/src/i18n/`.

## Luật vẽ pixel

1. **Nét sắc.** `Scene::draw` bật `canvas.pixel_art(true)` (khử răng cưa tắt) quanh `paint()` rồi trả lại. Mọi toạ độ,
   cỡ là số nguyên px của cảnh; làm tròn vị trí chuyển động (`.round()`) để hình không nhoè, không rung nửa ô. Hình
   tròn mềm (`fill_circle` cho quầng sáng) vẫn được, vì quầng sáng vốn mờ.
2. **Cùng cỡ, thêm chi tiết.** Người dùng không muốn góc câu to ra chiếm chỗ làm việc. Muốn nét hơn thì vẽ chi tiết
   hơn ở cùng cỡ (thêm tông màu, viền mảnh, hình mịn), không tăng `LEFT`/`RIGHT`/`ABOVE` hay `FISH_CELL`.
3. **Bốn tông + viền.** Mỗi khối: viền (tối nhất), tối, giữa, sáng. Ánh sáng từ trên bên trái: mép trái, mép trên
   sáng; mép phải, mép dưới tối. Màu dịu, không bão hoà gắt.
4. **Hình hữu cơ (cây, đá lớn) vẽ qua `Pixels`.** Đặt ô (`set`, ô sau đè ô trước), dựng thân, cành, tán bằng `trunk`,
   `bough`, `limb`, `blob`, rồi `wood_pass` tô vỏ (viền, mép sáng trái, mép tối phải, vân), cuối cùng `draw` gộp ô liền
   nhau trên một hàng thành một dải, mỗi màu một cọ. Nhẹ máy dù vài nghìn ô. Đừng vẽ cây bằng `fill_ellipse` chồng
   nhau: trông giả, lệch, mép nhoè.
5. **Ngẫu nhiên cố định.** Chỗ đốm, lá, vân dùng `hash(seed...)`, không dùng số ngẫu nhiên mỗi khung (hình sẽ nhấp nháy).
6. **Chuyển động** theo thời gian `self.now`/`t`: lá đung đưa lệch nguyên ô (`trees::sway`), mỗi chùm một nhịp; vật bay
   (dơi, cánh hoa) đi theo `(t * tốc độ + i) % 1`; nháy sáng bằng `sin` của thời gian. Biên độ nhỏ (1–2 ô).

## Ban đêm

- Cảnh đêm phải đọc được trên **nền tối** (trời đêm, màn hình đen). Màu gần đen như `0x1a1420` biến mất: cành khô,
  dơi, bóng cây đều đã từng bị như vậy.
- Cây: `Pixels::draw(scene, light)` pha mọi màu về `NIGHT` theo `0.55·(1 − light)` rồi thêm viền ánh trăng `MOON` ở mép
  trên, mép trái. Vật nhỏ không có viền thì đổi màu khi `self.night` sang tông sáng như được trăng soi (dơi
  `0x8a82b0`).
- Đồ phát sáng (đèn lồng, bí ngô, cần xịn) ban đêm có quầng: `halo`, `bobber_glow`.

## Lớp và vùng cắt

- Mặt nước cắt bằng `push_clip`. **Quầng sáng, tia sáng của phao, đèn vẽ trước/ngoài vùng cắt** (như `bobber_glow` gọi
  trước clip), nếu không quầng bị cắt thẳng ở mặt nước.
- Cây, đồ bên phải nằm trong lề `RIGHT` (cây đặt ở `right + TREE_GAP`). Tán, cành không được vượt mép phải khung
  (bị cắt): dồn tán sang trái hoặc thu cành. Kiểm tra mép phải trong ảnh render.
- Đồ đặt cạnh nhau không chồng lên nhau (bia mộ hồ ma từng dính vào gốc cây): đặt chân đồ trên mặt đất `floor`, cách
  thân cây.

## Cá

- Mỗi loài: `art` (thông số cho `fish()`: `len`, `depth`, đuôi, vây, hoa văn, màu) hoặc `hand` (`hand()` vẽ tay từng
  hàng chữ, `shapes()` dựng từ elip/đa giác, `turtle()`). Sửa ở `scripts/fish/<nhóm>.mjs`, không sửa JSON.
- Bảng ghi `rows` (hình thường) và `fine` (hình mịn gấp đôi điểm ảnh). Overlay và Cài đặt vẽ `fine` ở ô nửa cỡ khi ô
  thường từ 2 px trở lên: cùng cỡ mà nét hơn. `fine` = `refine()`: `rows` phóng Scale2x (giữ **đúng cỡ, đúng dáng,
  đúng viền** hình gốc, chỉ bo bậc thang chéo), rồi chép chi tiết trong thân (vảy nhỏ, chuyển màu đan bàn cờ) từ bản
  dựng mịn `fish(spec, seed, 2)` / `shapes(spec, 2)`, thêm chấm sáng mắt. Đừng dùng thẳng bản dựng mịn làm `fine`:
  viền mỏng đi làm cá nhỏ lại, vây, đuôi, chân lệch dáng so với hình gốc (chủ repo đã bắt lỗi này). Rác không có
  `fine`: đồ vẽ tay góc cạnh bị Scale2x bo tròn góc, mất nét mảnh (dây khẩu trang).
- Xem thử hình mịn: vẽ mỗi ô **nguyên px** (ô thường 8 px, ô mịn 4 px). Ô lẻ như 2,5 px làm ảnh xem thử có sọc lưới
  giả, trông như lỗi hình.
- Biến thể màu (vàng, bạch tạng, trăng, tuyết, cực quang, sấm, nắng nóng, sương, gió) **tính lúc chạy** từ `ramps`,
  `eyes` trong `rates.json`, cùng một thuật toán ở `draw.mjs` (`variant`), Rust (`fishing::recolor`), TS
  (`variantPalette`). Sửa thuật toán thì sửa cả ba và test `doi_mau_bien_the_giong_het_script`.
- Lệnh:

```powershell
node scripts/fish.mjs                                  # ghi lại packages/core/src/fish/*.json
node scripts/fish.mjs --check                          # bảng khớp script, Rust và TS nhúng đủ nhóm
node scripts/fish.mjs --preview=<out.png> --only=diec,chep --variants=moon,snow
```

## Soát bằng mắt (bắt buộc)

Test không chứng minh hình đẹp. Sau mỗi lần sửa cách vẽ:

1. `pnpm render:ponds` (build Rust, vài phút: chạy nền), ra `website/img/fishing/*.webp`.
2. Ghép ảnh soát: `node .claude/skills/pond-art/sheet.mjs <out.png> pond all` (mọi hồ, ngày và đêm) hoặc
   `... rod <cần...>` (cần trên hồ lotus, `POND=<hồ>` để đổi); `FRAME=<n>` xem khung khác của chuyển động. Ghi ảnh
   vào scratchpad rồi mở xem.
3. Soát: mép phải không cắt cây; đồ không chồng nhau; ban đêm mọi thứ còn thấy rõ; quầng sáng không bị cắt; nét sắc,
   không nhoè; cây cân, không lệch.
4. `pnpm prepare:website` để trang giới thiệu dùng ảnh mới.
5. Gửi chủ repo ảnh soát (ngày và đêm) để duyệt.

Kiểm tra code: `cargo test -p tinyworld-native`, `cargo clippy -p tinyworld-native --all-targets`, `pnpm test:sprites`
(có kiểm bảng cá khớp script).

## Lỗi đã gặp

- Cây vẽ bằng elip chồng nhau: lệch, giả, mép nhoè. Đã thay bằng `Pixels`.
- Cành cây khô hồ ma và dơi màu gần đen: ban đêm không thấy. Thêm viền trăng hoặc đổi màu đêm.
- Quầng phao cần xịn bị cắt phẳng ở mặt nước vì vẽ trong vùng cắt.
- Tán phong, cành cây khô vượt mép phải khung, bị cắt.
- Bia mộ dính vào gốc cây.
- "Gấp đôi điểm ảnh" nghĩa là nét và chi tiết hơn ở cùng cỡ, không phải phóng to.
- Hình cá mịn dựng lại từ thông số: nhỏ hơn và lệch dáng hình gốc. Phải bám hình gốc (Scale2x) rồi mới thêm chi tiết.
