// Một hồ + một cần + Boggo ở cỡ thật (pet 100%, màn 100%), từ ảnh `pnpm render:ponds`: để so tỉ lệ đồ vật với pet.
// Ảnh ra ở cỡ thật; SCALE=<n> thêm bản phóng to nguyên lần bên cạnh để nhìn chi tiết (soát chính vẫn ở 1:1).
//
//   node .claude/skills/pond-art/real.mjs <out.png> [hồ] [cần]        mặc định lotus, wood; NIGHT=1 bản đêm
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const ROOT = process.cwd();
const sharp = createRequire(join(ROOT, "scripts/x.js"))("sharp");
const DIR = join(ROOT, "website/img/fishing");
const [out, pond = "lotus", rod = "wood"] = process.argv.slice(2);
if (!out) {
  console.error("Cách dùng: node .claude/skills/pond-art/real.mjs <out.png> [hồ] [cần]");
  process.exit(1);
}
const info = JSON.parse(readFileSync(join(DIR, "fishing.json"), "utf8"));
const { width: W, height: H, spot, floor } = info;
const night = process.env.NIGHT === "1";
const frame = Number(process.env.FRAME ?? 0);
const layer = async (name) => {
  for (const file of night ? [`${name}-night`, name] : [name]) {
    try {
      return await sharp(join(DIR, `${file}.webp`), { page: frame, pages: 1 }).png().toBuffer();
    } catch {}
  }
  throw new Error(`thiếu ${name}.webp: chạy pnpm render:ponds`);
};
const pet = await sharp(join(ROOT, "assets/sprites/c-boggo/idle.webp"))
  .extract({ left: 0, top: 0, width: 192, height: 192 })
  .resize(96, 96, { kernel: "nearest" })
  .png()
  .toBuffer();
const real = await sharp({ create: { width: W, height: H, channels: 4, background: night ? "#0e1430" : "#5a96d8" } })
  .composite([
    { input: await layer(`pond-${pond}`) },
    { input: await layer(`rod-${rod}`) },
    { input: pet, left: spot - 48, top: floor - 90 },
  ])
  .png()
  .toBuffer();
const S = Number(process.env.SCALE ?? 0);
if (S > 1) {
  const big = await sharp(real).resize(W * S, H * S, { kernel: "nearest" }).png().toBuffer();
  await sharp({ create: { width: W + 8 + W * S, height: H * S, channels: 4, background: "#ffffff" } })
    .composite([{ input: real, left: 0, top: 0 }, { input: big, left: W + 8, top: 0 }])
    .png()
    .toFile(out);
} else {
  await sharp(real).toFile(out);
}
console.log(`Đã ghi ${out}`);
