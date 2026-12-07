#!/usr/bin/env node
// Bảng cá của góc câu cá: hình pixel (cá thường dựng theo thông số, tôm, ba ba và rác vẽ tay từng ô), hạng, cỡ, bóng
// dưới nước và điều kiện ra cá. Overlay (Rust) và Cài đặt (React) cùng đọc packages/core/src/fish/: `rates.json` và
// mỗi nhóm loài một file, ghép theo thứ tự trong GROUPS.
//
//   node scripts/fish.mjs                      ghi packages/core/src/fish/
//   node scripts/fish.mjs --check              báo lỗi nếu packages/core/src/fish/ chưa khớp script
//   node scripts/fish.mjs --preview <file.png> ảnh xem thử mọi loài, kèm hai biến thể màu
//
// Loài nằm ở scripts/fish/<nhóm>.mjs, cách vẽ ở scripts/fish/draw.mjs. Một loài:
// - `id`, `tier` (common, rare, epic, legend, junk).
// - `size`: cỡ thật (cm), bóng dưới nước to nhỏ theo cỡ của từng con.
// - `only`: chỉ ra khi đúng điều kiện; `more`: mỗi điều kiện đúng thì dễ ra gấp `RATES.boost` lần. Điều kiện: `time`
//   (dawn 5–7 giờ, day 7–17, dusk 17–19, night 19–5), `sky` (như Sky), `lunar` ([tháng, ngày] từ, tới; tính cả hai
//   đầu), `mutation` (đột biến của ao, native/src/sim/mutation.rs: mist, rainbow, meteor, aurora, bubbles, gold),
//   `pond` (kiểu hồ đang dùng, native/src/pond/looks.rs).
// - Hình: `art` (thông số cho `fish()`; `art.seed` cố định chỗ đốm, không có thì lấy theo `id`) hoặc `hand` (hình vẽ
//   sẵn bằng `hand()`/`shapes()`).
// Tên và gợi ý của loài ở `fish.names` và `fish.hints` trong packages/core/src/i18n/*.json.

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { fish, variant } from "./fish/draw.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "packages/core/src/fish");

/**
 * Các nhóm loài, theo thứ tự trong sổ cá. native/src/sim/fishing.rs và packages/core/src/fish.ts nhúng từng file theo
 * đúng thứ tự này (`--check` soát).
 */
const GROUPS = ["common", "rare", "epic", "legend", "seasons", "ponds", "junk"];

/** Tỉ lệ mỗi lần cá cắn: `junk` trước, rồi chọn hạng theo trọng số, rồi chọn loài trong hạng. */
const RATES = {
  junk: 0.08,
  tiers: { common: 58, rare: 27, epic: 9.5, legend: 5.5 },
  boost: 3,
  variants: { albino: 0.015, gold: 0.005 },
  /** Cỡ từ chừng này phần của khoảng cỡ trở lên là cỡ khủng. */
  record: 0.9,
};

/** Hạt đốm của loài không ghi `art.seed`: băm từ `id`, để thêm loài ở đâu cũng không đổi hình loài khác. */
function idSeed(id) {
  let h = 2166136261;
  for (const ch of id) h = Math.imul(h ^ ch.codePointAt(0), 16777619);
  return 1000 + ((h >>> 0) % 100000);
}

function entry(s) {
  const art = s.hand ?? fish(s.art, s.art.seed ?? idSeed(s.id));
  const out = { id: s.id, tier: s.tier };
  if (s.size) out.size = s.size;
  if (s.only) out.only = s.only;
  if (s.more) out.more = s.more;
  out.rows = art.rows;
  out.palette = art.palette;
  if (s.tier !== "junk") out.variants = { albino: variant(art.palette, "albino"), gold: variant(art.palette, "gold") };
  return out;
}

async function build() {
  const groups = {};
  const seen = new Set();
  for (const g of GROUPS) {
    const { default: species } = await import(`./fish/${g}.mjs`);
    groups[g] = species.map((s) => {
      if (seen.has(s.id)) throw new Error(`Trùng mã loài: ${s.id}`);
      seen.add(s.id);
      return entry(s);
    });
  }
  return { rates: RATES, groups };
}

/** JSON gọn: mỗi loài một khối, hàng ảnh mỗi hàng một dòng. */
function format(data) {
  return JSON.stringify(data, null, 2).replace(/\[\n\s+(\d+|"[^"]*"),\n\s+(\d+|"[^"]*")\n\s+\]/g, "[$1, $2]") + "\n";
}

/** Các file cần có trong packages/core/src/fish/, tên file → nội dung. */
async function files() {
  const { rates, groups } = await build();
  const out = { "rates.json": format(rates) };
  for (const g of GROUPS) out[`${g}.json`] = format(groups[g]);
  return out;
}

// Ảnh xem thử.

async function preview(file, { cell = 6, only = null } = {}) {
  const { default: sharp } = await import("sharp");
  const text = JSON.parse(readFileSync(join(ROOT, "packages/core/src/i18n/vi.json"), "utf8")).fish;
  const names = text?.names ?? {};
  const tiers = text?.tiers ?? {};
  const { groups } = await build();
  let all = GROUPS.flatMap((g) => groups[g]);
  if (only) all = only.map((id) => all.find((f) => f.id === id)).filter(Boolean);
  const widest = Math.max(...all.map((f) => f.rows[0].length));
  const colWidth = 40 + 3 * (widest * cell + 40);
  const tierColor = { common: "#8a8f96", rare: "#3f7fbf", epic: "#9b59b6", legend: "#d4a017", junk: "#7a6a5a" };
  let y = 20;
  const parts = [];
  for (const f of all) {
    const w = f.rows[0].length;
    const h = f.rows.length;
    parts.push(
      `<text x="20" y="${y + 18}" font-family="Segoe UI, Arial" font-size="20" fill="${tierColor[f.tier]}">` +
        `${names[f.id] ?? f.id} · ${tiers[f.tier] ?? f.tier}${f.size ? ` · ${f.size[0]}–${f.size[1]} cm` : ""}</text>`,
    );
    const palettes = [f.palette, ...(f.variants ? [f.variants.albino, f.variants.gold] : [])];
    palettes.forEach((palette, k) => {
      const ox = 20 + k * (w * cell + 40);
      const oy = y + 30;
      f.rows.forEach((row, r) => {
        [...row].forEach((ch, c) => {
          if (ch !== ".") parts.push(`<rect x="${ox + c * cell}" y="${oy + r * cell}" width="${cell}" height="${cell}" fill="${palette[ch]}"/>`);
        });
      });
    });
    y += 30 + h * cell + 24;
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${colWidth}" height="${y}"><rect width="100%" height="100%" fill="#f6f3ea"/>${parts.join("")}</svg>`;
  await sharp(Buffer.from(svg)).png().toFile(file);
  console.log(`Đã ghi ${file}`);
}

/** Overlay và Cài đặt phải nhúng đủ các nhóm, đúng thứ tự GROUPS. */
function checkReaders() {
  const errors = [];
  for (const file of ["native/src/sim/fishing.rs", "packages/core/src/fish.ts"]) {
    const text = readFileSync(join(ROOT, file), "utf8");
    const at = GROUPS.map((g) => text.indexOf(`fish/${g}.json`));
    if (at.some((i) => i < 0)) errors.push(`${file} chưa nhúng đủ: ${GROUPS.filter((_, k) => at[k] < 0).join(", ")}`);
    else if (at.some((i, k) => k > 0 && i < at[k - 1])) errors.push(`${file} nhúng sai thứ tự, phải là ${GROUPS.join(", ")}`);
  }
  return errors;
}

const args = process.argv.slice(2);
if (args[0] === "--preview") {
  const opt = (name) => args.find((a) => a.startsWith(`--${name}=`))?.split("=")[1];
  await preview(args[1] ?? "fish-preview.png", {
    cell: Number(opt("cell") ?? 6),
    only: opt("only")?.split(",") ?? null,
  });
} else if (args[0] === "--check") {
  const want = await files();
  const errors = checkReaders();
  for (const [name, text] of Object.entries(want)) {
    let have = "";
    try {
      have = readFileSync(join(OUT, name), "utf8").replace(/\r\n/g, "\n");
    } catch {}
    if (have !== text) errors.push(`packages/core/src/fish/${name} chưa khớp scripts/fish.mjs: chạy node scripts/fish.mjs`);
  }
  const extra = existsSync(OUT) ? readdirSync(OUT).filter((f) => !(f in want)) : [];
  for (const f of extra) errors.push(`packages/core/src/fish/${f} thừa (không có trong GROUPS)`);
  if (errors.length) {
    for (const e of errors) console.error(e);
    process.exit(1);
  }
  console.log("Bảng cá khớp.");
} else {
  mkdirSync(OUT, { recursive: true });
  for (const [name, text] of Object.entries(await files())) writeFileSync(join(OUT, name), text);
  console.log(`Đã ghi ${OUT}`);
}
