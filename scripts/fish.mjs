#!/usr/bin/env node
// Bảng cá của góc câu cá: hình pixel (cá thường dựng theo thông số, tôm, ba ba và rác vẽ tay từng ô), hạng, cỡ, bóng
// dưới nước và điều kiện ra cá. Overlay (Rust) và Cài đặt (React) cùng đọc packages/core/src/fish/: `rates.json` và
// mỗi nhóm loài một file, ghép theo thứ tự trong GROUPS.
//
//   node scripts/fish.mjs                      ghi packages/core/src/fish/
//   node scripts/fish.mjs --check              báo lỗi nếu packages/core/src/fish/ chưa khớp script
//   node scripts/fish.mjs --preview <file.png> ảnh xem thử mọi loài, kèm biến thể màu
//                                              (--only=a,b chỉ vài loài; --variants=moon,snow chọn biến thể)
//
// Loài nằm ở scripts/fish/<nhóm>.mjs, cách vẽ ở scripts/fish/draw.mjs. Một loài:
// - `id`, `tier` (common, rare, epic, legend, junk).
// - `size`: cỡ thật (cm), bóng dưới nước to nhỏ theo cỡ của từng con.
// - `only`: chỉ ra khi đúng điều kiện; `more`: mỗi điều kiện đúng thì dễ ra gấp `RATES.boost` lần. Điều kiện: `time`
//   (dawn 5–7 giờ, day 7–17, dusk 17–19, night 19–5), `weather` (thời tiết của ao, native/src/sim/pond_weather.rs),
//   `mutation` (đột biến của ao, tức thời tiết kỳ ảo, native/src/sim/mutation.rs: mist, rainbow, meteor, aurora,
//   bubbles, gold), `pond` (kiểu hồ đang dùng, native/src/pond/looks.rs).
// - Hình: `art` (thông số cho `fish()`; `art.seed` cố định chỗ đốm, không có thì lấy theo `id`) hoặc `hand` (hình vẽ
//   sẵn bằng `hand()`/`shapes()`).
// Tên và gợi ý của loài ở `fish.names` và `fish.hints` trong packages/core/src/i18n/*.json.

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { fish, refine, variant } from "./fish/draw.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "packages/core/src/fish");

/**
 * Các nhóm loài, theo thứ tự trong sổ cá. native/src/sim/fishing.rs và packages/core/src/fish.ts nhúng từng file theo
 * đúng thứ tự này (`--check` soát).
 */
const GROUPS = ["common", "rare", "epic", "legend", "seasons", "ponds", "junk"];

/**
 * Tỉ lệ mỗi lần cá cắn: `junk` trước, rồi chọn hạng theo trọng số, rồi chọn loài trong hạng (ao có đột biến thì cá
 * đột biến ra ngang cá huyền thoại, `mutation_odds` trong native/src/sim/fishing.rs). Biến thể (đột biến màu): vàng,
 * bạch tạng lúc nào cũng có thể ra; `weather` là tỉ lệ ra biến thể của thời tiết ao lúc đó (mỗi kiểu thời tiết một
 * biến thể, `weather_variant`; mưa vàng là vàng kim), mỗi con một biến thể. `ramps`: dải màu [tối, giữa, sáng] của
 * từng biến thể, `eyes`: màu mắt riêng (không có thì giữ mắt).
 */
const RATES = {
  junk: 0.08,
  tiers: { common: 58, rare: 27, epic: 9.5, legend: 5.5 },
  boost: 3,
  variants: { albino: 0.015, gold: 0.005, weather: 0.08 },
  ramps: {
    albino: ["#a8807c", "#e6c3bc", "#fff7f1"],
    gold: ["#6e4108", "#cf9420", "#ffeaa2"],
    moon: ["#26305e", "#8a9ad8", "#f2f4ff"],
    snow: ["#4e6e90", "#bcd8ee", "#ffffff"],
    aurora: ["#173f52", "#36d6a0", "#d8a8ff"],
    thunder: ["#2a1a5a", "#7a68e8", "#fff27a"],
    heat: ["#5a1006", "#e4501a", "#ffd25a"],
    fog: ["#5e5e6e", "#b4b4c2", "#eeeef4"],
    wind: ["#1e5a4e", "#7ccfb6", "#effff8"],
    sun: ["#7a3a1e", "#f4a05a", "#fff2d0"],
    cloud: ["#2c3a56", "#8a9cc0", "#eef3fb"],
    rain: ["#0e2e52", "#3a86c8", "#cfeaff"],
    rainbow: ["#4a2a7a", "#e8607a", "#ffe680"],
    meteor: ["#1a1030", "#9a4ac0", "#ffe6b0"],
    mist: ["#36285a", "#9a7ce0", "#f2ecff"],
    bubbles: ["#0c4452", "#46c4d6", "#e6ffff"],
  },
  eyes: { albino: "#b8322a", thunder: "#fff27a", heat: "#ffe060" },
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
  // Hình mịn gấp đôi điểm ảnh, vẽ cùng cỡ với `rows`: Scale2x giữ dáng, bản dựng mịn làm rõ thân, vây và hoa văn.
  // Rác (đồ vẽ tay góc cạnh, nét nhỏ) không có: Scale2x bo tròn
  // góc, mất nét mảnh.
  if (s.tier === "junk") {
    out.palette = art.palette;
    return out;
  }
  const detail = s.hand ? s.hand.fine : fish(s.art, s.art.seed ?? idSeed(s.id), 2);
  const colors = { ...art.palette, ...detail?.palette, ...art.palette };
  out.fine = refine(art.rows, detail?.rows, "W" in colors);
  out.palette = Object.fromEntries(Object.entries(colors).filter(([k]) => [...out.rows, ...out.fine].some((r) => r.includes(k))));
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

async function preview(file, { cell = 6, only = null, kinds = null } = {}) {
  const { default: sharp } = await import("sharp");
  const text = JSON.parse(readFileSync(join(ROOT, "packages/core/src/i18n/vi.json"), "utf8")).fish;
  const names = text?.names ?? {};
  const tiers = text?.tiers ?? {};
  const { groups } = await build();
  let all = GROUPS.flatMap((g) => groups[g]);
  if (only) all = only.map((id) => all.find((f) => f.id === id)).filter(Boolean);
  // Một ô cũ chia thành hai ô chi tiết theo mỗi trục, mỗi ô phải rộng nguyên pixel.
  const detailCell = Math.max(1, Math.round(cell / 2));
  cell = detailCell * 2;
  const widest = Math.max(...all.map((f) => f.rows[0].length));
  const colWidth = 40 + (1 + (kinds ?? ["albino", "gold"]).length) * (widest * cell + 40);
  const tierColor = { common: "#8a8f96", rare: "#3f7fbf", epic: "#9b59b6", legend: "#d4a017", junk: "#7a6a5a" };
  let y = 20;
  const parts = [];
  for (const f of all) {
    const w = f.rows[0].length;
    const h = f.rows.length;
    const rows = f.fine ?? f.rows;
    const pixel = f.fine ? detailCell : cell;
    parts.push(
      `<text x="20" y="${y + 18}" font-family="Segoe UI, Arial" font-size="20" fill="${tierColor[f.tier]}">` +
        `${names[f.id] ?? f.id} · ${tiers[f.tier] ?? f.tier}${f.size ? ` · ${f.size[0]}–${f.size[1]} cm` : ""}</text>`,
    );
    const tint = (k) => variant(f.palette, RATES.ramps[k], RATES.eyes[k]);
    const palettes = [f.palette, ...(f.tier === "junk" ? [] : (kinds ?? ["albino", "gold"]).map(tint))];
    palettes.forEach((palette, k) => {
      const ox = 20 + k * (w * cell + 40);
      const oy = y + 30;
      rows.forEach((row, r) => {
        [...row].forEach((ch, c) => {
          if (ch !== ".") parts.push(`<rect x="${ox + c * pixel}" y="${oy + r * pixel}" width="${pixel}" height="${pixel}" fill="${palette[ch]}"/>`);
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
    kinds: opt("variants")?.split(",") ?? null,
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
