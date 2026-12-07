// Ghép ảnh góc câu đã render (website/img/fishing/*.webp, từ `pnpm render:ponds`) thành một tấm PNG phóng to, nền
// trời, để soát bằng mắt: từng kiểu hồ ngày/đêm, hoặc từng kiểu cần trên một hồ.
//
//   node .claude/skills/pond-art/sheet.mjs <out.png> pond <hồ...>        hồ, kèm bản đêm nếu có
//   node .claude/skills/pond-art/sheet.mjs <out.png> rod <cần...>        cần trên hồ lotus (POND=<hồ> để đổi)
//   node .claude/skills/pond-art/sheet.mjs <out.png> pond all            mọi hồ
//
// Biến môi trường: FRAME (khung số mấy, mặc định 0), SCALE (phóng, mặc định 2), COLS (số cột, mặc định 2).
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const ROOT = process.cwd();
const sharp = createRequire(join(ROOT, "scripts/x.js"))("sharp");
const DIR = join(ROOT, "website/img/fishing");
const info = JSON.parse(readFileSync(join(DIR, "fishing.json"), "utf8"));
const [out, kind, ...wanted] = process.argv.slice(2);
if (!out || !["pond", "rod"].includes(kind)) {
  console.error("Cách dùng: node .claude/skills/pond-art/sheet.mjs <out.png> pond|rod <id...|all>");
  process.exit(1);
}
const { width: W, height: H } = info;
const S = Number(process.env.SCALE ?? 2);
const COLS = Number(process.env.COLS ?? 2);
const frame = Number(process.env.FRAME ?? 0);
const ids = (all) => (wanted[0] === "all" || wanted.length === 0 ? all : wanted);
const pondIds = (info.ponds ?? []).map((p) => p.id ?? p);
const rodIds = (info.rods ?? []).map((r) => r.id ?? r);
const has = (file) => {
  try {
    readFileSync(join(DIR, `${file}.webp`));
    return true;
  } catch {
    return false;
  }
};

// Mỗi ô: [nhãn, các lớp ảnh chồng lên nhau, đêm hay ngày].
const cells = [];
if (kind === "pond") {
  for (const id of ids(pondIds)) {
    cells.push([id, [`pond-${id}`], false]);
    if (has(`pond-${id}-night`)) cells.push([`${id} (đêm)`, [`pond-${id}-night`], true]);
  }
} else {
  const pond = process.env.POND ?? "lotus";
  for (const id of ids(rodIds)) {
    cells.push([id, [`pond-${pond}`, `rod-${id}`], false]);
    if (has(`rod-${id}-night`)) cells.push([`${id} (đêm)`, [`pond-${pond}-night`, `rod-${id}-night`], true]);
  }
}

const label = 20;
const layers = [];
for (const [i, [name, files, night]] of cells.entries()) {
  const left = (i % COLS) * W * S;
  const top = Math.floor(i / COLS) * (H * S + label);
  layers.push({
    input: await sharp({ create: { width: W * S, height: H * S, channels: 4, background: night ? "#0e1430" : "#5a96d8" } }).png().toBuffer(),
    left,
    top: top + label,
  });
  for (const file of files) {
    if (!has(file)) continue;
    const img = await sharp(join(DIR, `${file}.webp`), { page: frame }).resize(W * S, H * S, { kernel: "nearest" }).png().toBuffer();
    layers.push({ input: img, left, top: top + label });
  }
  const text = `<svg xmlns="http://www.w3.org/2000/svg" width="${W * S}" height="${label}"><text x="4" y="15" font-size="14" fill="#222" font-family="Segoe UI, Arial">${name}</text></svg>`;
  layers.push({ input: Buffer.from(text), left, top });
}
const rows = Math.ceil(cells.length / COLS);
await sharp({ create: { width: COLS * W * S, height: rows * (H * S + label), channels: 4, background: "#f2efe6" } })
  .composite(layers)
  .png()
  .toFile(out);
console.log(`Đã ghi ${out} (${cells.length} ô)`);
