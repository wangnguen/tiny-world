// Ghép ảnh góc câu ở các cỡ pet (50%–200%) do test `ve_goc_cau_theo_co_pet` vẽ, kèm Boggo đứng đúng chỗ ngồi, đúng cỡ.
// Ảnh ra ở cỡ thật (1 px ảnh = 1 điểm ảnh màn 100%): soát ở đúng cỡ này, đừng chỉ soát bản phóng to.
//
//   $env:SOAT_DIR = "<thư mục>"; cargo test -p tinyworld-native --lib ve_goc_cau_theo_co_pet -- --ignored
//   node .claude/skills/pond-art/pet-sizes.mjs <thư mục> <out.png>
//
// SOAT_POND=<hồ>, SOAT_ROD=<cần> khi chạy test để đổi hồ, cần (mặc định sen, cần gỗ; luôn có cầu vồng).
import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const ROOT = process.cwd();
const sharp = createRequire(join(ROOT, "scripts/x.js"))("sharp");
const [dir, out] = process.argv.slice(2);
if (!dir || !out) {
  console.error("Cách dùng: node .claude/skills/pond-art/pet-sizes.mjs <thư mục SOAT_DIR> <out.png>");
  process.exit(1);
}
const files = readdirSync(dir)
  .map((name) => ({ name, m: name.match(/^co-([\d.]+)-(\d+)x(\d+)-([\d.]+)\.rgba$/) }))
  .filter((f) => f.m)
  .sort((a, b) => Number(a.m[1]) - Number(b.m[1]));
// Boggo: frame 192 px, hiện ở 0.5 lần cỡ pet; neo chân ở (96, 180) của frame.
const PET = join(ROOT, "assets/sprites/c-boggo/idle.webp");
const tiles = [];
let top = 0;
let width = 0;
for (const { name, m } of files) {
  const [k, w, h, spot] = [Number(m[1]), Number(m[2]), Number(m[3]), Number(m[4])];
  const raw = readFileSync(join(dir, name)).subarray(0, w * h * 4);
  const size = Math.round(96 * k);
  const pet = await sharp(PET).extract({ left: 0, top: 0, width: 192, height: 192 }).resize(size, size, { kernel: "nearest" }).png().toBuffer();
  const tile = await sharp({ create: { width: w, height: h, channels: 4, background: "#20283a" } })
    .composite([
      { input: raw, raw: { width: w, height: h, channels: 4 } },
      { input: pet, left: Math.round(spot - size / 2), top: Math.round(h - (180 / 192) * size) },
    ])
    .png()
    .toBuffer();
  tiles.push({ input: tile, left: 0, top });
  top += h + 8;
  width = Math.max(width, w);
}
if (tiles.length === 0) {
  console.error(`Không thấy co-*.rgba trong ${dir}: chạy test ve_goc_cau_theo_co_pet trước.`);
  process.exit(1);
}
await sharp({ create: { width, height: top, channels: 4, background: "#ffffff" } }).composite(tiles).png().toFile(out);
console.log(`Đã ghi ${out} (${tiles.length} cỡ)`);
