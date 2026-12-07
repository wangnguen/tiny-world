// Ảnh động góc câu cá cho demo trên trang giới thiệu, vẽ bằng đúng code của overlay (native/src/pond/frames.rs):
// - website/img/fishing/pond-<kiểu hồ>.webp: ao, bờ, cảnh quanh ao (chưa có cần); bản -night là ban đêm
// - website/img/fishing/rod-<kiểu cần>.webp: cần, dây, phao trên nền trong suốt, cùng cỡ để chồng lên ảnh hồ; bản
//   -night chỉ có ở cần nào ban đêm trông khác (ghi trong nightRods)
// - website/img/fishing/fishing.json: cỡ ảnh, chỗ pet ngồi, mặt đất, thứ tự hồ và cần (như Cửa hàng, theo giá)
// Chạy lại sau khi sửa cách vẽ ao, cần (native/src/pond*) hay thêm kiểu mới: pnpm render:ponds (cần Rust MSVC), rồi
// pnpm prepare:website. Khung hình thô nằm tạm ở .cache/ponds/.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const RAW = join(ROOT, ".cache/ponds");
const OUT = join(ROOT, "website/img/fishing");

rmSync(RAW, { recursive: true, force: true });
execFileSync("cargo", ["run", "-q", "-p", "tinyworld-native", "--example", "pond-frames", "--", RAW], {
  cwd: ROOT,
  stdio: "inherit",
});
const info = JSON.parse(readFileSync(join(RAW, "frames.json"), "utf8"));
const { width, height, frames, fps } = info;

// Thứ tự trong Cửa hàng (theo giá), giống Cài đặt.
const prices = JSON.parse(readFileSync(join(ROOT, "packages/core/src/tackle.json"), "utf8"));
const order = (list, drawn) => {
  const ids = list.map((item) => item.id);
  const missing = drawn.filter((id) => !ids.includes(id));
  if (missing.length) throw new Error(`tackle.json thiếu ${missing.join(", ")}`);
  return ids;
};

rmSync(OUT, { recursive: true, force: true });
mkdirSync(OUT, { recursive: true });
const delay = Math.round(1000 / fps);
let bytes = 0;
const nightRods = [];
const names = [...info.ponds.map((id) => `pond-${id}`), ...info.rods.map((id) => `rod-${id}`)];
for (const name of names.flatMap((name) => [name, `${name}-night`])) {
  const raw = readFileSync(join(RAW, `${name}.rgba`));
  // Cần ban đêm giống hệt ban ngày thì trang dùng luôn ảnh ban ngày.
  if (name.startsWith("rod-") && name.endsWith("-night")) {
    if (raw.equals(readFileSync(join(RAW, `${name.slice(0, -6)}.rgba`)))) continue;
    nightRods.push(name.slice(4, -6));
  }
  const out = join(OUT, `${name}.webp`);
  await sharp(raw, { raw: { width, height: height * frames, channels: 4, pageHeight: height } })
    .webp({ lossless: true, effort: 6, loop: 0, delay: Array(frames).fill(delay) })
    .toFile(out);
  bytes += readFileSync(out).length;
}
const manifest = {
  width,
  height,
  spot: info.spot,
  floor: info.floor,
  ponds: order(prices.ponds, info.ponds),
  rods: order(prices.rods, info.rods),
  nightRods,
};
writeFileSync(join(OUT, "fishing.json"), `${JSON.stringify(manifest, null, 1)}\n`);
console.log(
  `Đã vẽ ${info.ponds.length} kiểu hồ, ${info.rods.length} kiểu cần (${frames} khung, ${width}×${height}) vào website/img/fishing/, ${Math.round(bytes / 1024)} KB.`,
);
