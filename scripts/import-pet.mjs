// Nhập pet từ nguồn ngoài (Petdex, hoặc thư mục pet cùng định dạng: pet.json + spritesheet) thành sprite pack
// TinyWorld. Chỉ dùng ảnh có sẵn của nguồn: chọn frame cho từng trạng thái, chỉnh cỡ, lật, xoay và thêm chuyển động bằng
// code; không có AI vẽ thêm. Xem assets/pet-imports/README.md.
//
//   node scripts/import-pet.mjs add petdex:<slug> [--id=p-<slug>] [--name="Tên — Loài"] [--height=132]
//   node scripts/import-pet.mjs add folder:<thư mục> --id=<pack> [--name=...] [--height=...] [--author=...]
//   node scripts/import-pet.mjs build [<pack>...]
//   node scripts/import-pet.mjs --check
//
// Mỗi pet nhập có một thư mục assets/pet-imports/<pack>/ chỉ gồm import.json: nguồn, tác giả, cỡ, và cách chọn frame.
// Ảnh gốc của nguồn không lưu trong repo: `build` tải về .cache/pets/ và so sha256 ghi trong import.json.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { boundsOf, emptyImage, writeGallery } from "./prepare-sprites.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const IMPORTS = join(ROOT, "assets/pet-imports");
const PACKS = join(ROOT, "assets/sprites");
const CACHE = join(ROOT, ".cache/pets");
const MANIFEST_URL = "https://petdex.dev/api/manifest";

// Khung giống pack vẽ sẵn: 192×192, chân ở y=179, hiện 96 CSS px ở cỡ 100%.
const SIZE = 192;
const BASELINE = 179;
const MAX_WIDTH = SIZE - 6;
const MAX_HEIGHT = BASELINE - 2;
const DEFAULT_HEIGHT = 132;
const SOLID = 128;

// Sheet pet Petdex (định dạng pet của Codex): lưới 8 cột, ô 192×208, các hàng theo thứ tự dưới. Bản v2 thêm hai hàng
// cuối, không dùng.
const SHEET = { columns: 8, cell: { width: 192, height: 208 } };
const SHEET_ROWS = ["idle", "running-right", "running-left", "waving", "jumping", "failed", "waiting", "running", "review"];

// 12 trạng thái của engine theo thứ tự hàng trong atlas, và chỗ lấy frame khi import.json không chọn khác (`pick`).
// Nguồn không có dáng leo, ngủ, choáng, rơi hay bị xách riêng, nên mặc định lấy dáng gần nhất; pet nào có frame hợp hơn
// (nhắm mắt để ngủ, mắt xoáy để choáng) thì chọn trong `pick`.
const STATES = [
  { name: "idle", fps: 6, from: { row: "idle" } },
  { name: "walk", fps: 10, from: { row: "running-right" } },
  { name: "run", fps: 16, from: { row: "running-right" } },
  { name: "sleep", fps: 3, from: { row: "waiting" } },
  // react chạy trong 0,5 giây (state của engine), nên fps đủ để hết frame trong khoảng đó.
  { name: "react", fps: 8, loop: false, within: 0.5, from: { row: "waving" } },
  // Frame bay của cú nhảy, code cho chao nghiêng (rơi) hoặc đung đưa quanh đỉnh đầu (bị xách), xem `MOTIONS`.
  { name: "fall", fps: 8, from: { row: "jumping", pick: "air", motion: "tilt" } },
  { name: "dragged", fps: 6, from: { row: "jumping", pick: "air", motion: "swing" } },
  // land chạy trong 0,25 giây ở 16 fps: đúng 4 frame.
  { name: "land", fps: 16, loop: false, count: 4, from: { row: "jumping", pick: "land" } },
  // Engine chỉ hiện frame đầu của dizzy (tự thêm lảo đảo và sao).
  { name: "dizzy", fps: 1, count: 1, from: { row: "failed" } },
  // Leo: dáng giơ tay về phía tường; app áp mép phải của frame vào cạnh cửa sổ.
  { name: "climb", fps: 8, from: { row: "waving" } },
  { name: "perch", fps: 4, from: { row: "idle" } },
  // Engine chọn frame jump theo 4 pha (ngồi thụp, bay, chạm đất, đứng dậy), fps không dùng tới.
  { name: "jump", fps: 10, loop: false, count: 4, from: { row: "jumping", pick: "jump" } },
];

// Chuyển động code thêm vào frame gốc (chọn bằng `motion` trong `pick`), không vẽ lại gì: mỗi frame ra là một frame
// đã chọn (lần lượt quay vòng) xoay hoặc co giãn quanh một điểm chung của cả nhóm. `t` chạy từ 0 tới trước 1.
const MOTIONS = {
  // Bị xách: đung đưa như con lắc quanh đỉnh đầu, chỗ bị nắm.
  swing: { frames: 8, fps: 10, at: (box, t) => ({ angle: 7 * Math.sin(2 * Math.PI * t), pivot: { x: box.left + box.width / 2, y: box.top } }) },
  // Rơi: chao nghiêng qua lại quanh giữa thân.
  tilt: { frames: 8, fps: 10, at: (box, t) => ({ angle: 9 * Math.sin(2 * Math.PI * t), pivot: { x: box.left + box.width / 2, y: box.top + box.height / 2 } }) },
  // Ngủ: thở chậm, thân hạ thấp và bè ra chút rồi về, chân giữ trên đất.
  breathe: {
    frames: 6, fps: 3, at: (box, t) => {
      const depth = (1 - Math.cos(2 * Math.PI * t)) / 2;
      return { sx: 1 + 0.012 * depth, sy: 1 - 0.03 * depth, pivot: { x: box.left + box.width / 2, y: box.bottom + 1 } };
    },
  },
};

const loadSharp = () => import("sharp").then((module) => module.default);
const sha256 = (data) => createHash("sha256").update(data).digest("hex");
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const option = (name) => process.argv.find((arg) => arg.startsWith(`--${name}=`))?.slice(name.length + 3);
const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

async function decode(data) {
  const sharp = await loadSharp();
  const { data: pixels, info } = await sharp(data).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  return { width: info.width, height: info.height, pixels };
}

// Atlas: WebP lossy chất lượng 92, alpha giữ nguyên (lossless bằng 2,3 lần dung lượng mà ở cỡ 96 px nhìn như nhau).
async function encodeWebp(image) {
  const sharp = await loadSharp();
  return sharp(image.pixels, { raw: { width: image.width, height: image.height, channels: 4 } }).webp({ quality: 92, alphaQuality: 100, effort: 6 }).toBuffer();
}

function crop(image, left, top, width, height) {
  const out = emptyImage(width, height);
  for (let y = 0; y < height; y++) {
    const from = ((top + y) * image.width + left) * 4;
    image.pixels.copy(out.pixels, y * width * 4, from, from + width * 4);
  }
  return out;
}

// Khung bao phần đặc (alpha ≥ 128) của ảnh, như phần app coi là thân pet.
function solidBounds(image, threshold = SOLID) {
  let left = image.width, top = image.height, right = -1, bottom = -1;
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      if (image.pixels[(y * image.width + x) * 4 + 3] < threshold) continue;
      left = Math.min(left, x); right = Math.max(right, x);
      top = Math.min(top, y); bottom = Math.max(bottom, y);
    }
  }
  return right < 0 ? null : { left, top, right, bottom, width: right - left + 1, height: bottom - top + 1 };
}

function solidPixels(image) {
  let count = 0;
  for (let p = 3; p < image.pixels.length; p += 4) if (image.pixels[p] >= SOLID) count++;
  return count;
}

// --- Nguồn ---------------------------------------------------------------------------------------------------

// Sheet Petdex thành các hàng frame. Số frame của một hàng là số ô có hình liền nhau từ bên trái.
function sheetRows(sheet) {
  const { columns, cell } = SHEET;
  assert.equal(sheet.width, columns * cell.width, `sheet pet phải rộng ${columns * cell.width}px (8 cột ô ${cell.width}×${cell.height})`);
  assert.ok(sheet.height >= SHEET_ROWS.length * cell.height, `sheet pet phải có ít nhất ${SHEET_ROWS.length} hàng`);
  const rows = {};
  SHEET_ROWS.forEach((name, row) => {
    const frames = [];
    for (let col = 0; col < columns; col++) {
      const frame = crop(sheet, col * cell.width, row * cell.height, cell.width, cell.height);
      if (!solidBounds(frame) || solidPixels(frame) < 200) break;
      frames.push(frame);
    }
    // Có sheet vẽ lẫn vài frame chỉ bằng nửa cỡ (Charmander): bỏ frame thấp dưới 60% trung vị của hàng, không thì pet
    // lúc to lúc nhỏ. Ngồi thụp trong `jumping` vẫn trên 70%, không bị bỏ.
    const tallest = median(frames.map((frame) => solidBounds(frame).height));
    rows[name] = frames.filter((frame) => solidBounds(frame).height >= tallest * 0.6);
  });
  return rows;
}

async function loadSource(pet) {
  const rows = await readSource(pet);
  for (const name of Object.keys(rows)) rows[name] = rows[name].map(clean);
  return resizeRows(rows, pet.sizes);
}

async function readSource(pet) {
  const { source } = pet;
  if (source.type === "petdex") {
    const file = join(CACHE, pet.id, `source${source.image.match(/\.(\w+)(?:\?|$)/)?.[0] ?? ".webp"}`);
    if (!existsSync(file)) {
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, await download(source.image));
    }
    const data = readFileSync(file);
    assert.equal(sha256(data), source.sha256, `${pet.id}: ảnh nguồn đã đổi so với lúc nhập (${source.image}); chạy lại add`);
    return sheetRows(await decode(data));
  }
  if (source.type === "folder") {
    const data = readFileSync(resolve(ROOT, source.dir, source.sheet));
    assert.equal(sha256(data), source.sha256, `${pet.id}: sheet nguồn đã đổi so với lúc nhập`);
    return sheetRows(await decode(data));
  }
  throw new Error(`${pet.id}: không biết nguồn ${source.type}`);
}

async function download(url) {
  const response = await fetch(url);
  assert.ok(response.ok, `${url}: HTTP ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}

// Sheet tách nền chưa sạch (Snorlax) để lại chấm xám lấm tấm quanh viền và dưới chân: đi theo pet là thấy bẩn, chấm
// dưới chân còn làm lệch vạch chân. Chấm rác chỉ có vài pixel đặc (đo trên 8 pet đầu: tối đa 12 ở ô 192×208), còn
// phần vẽ thật đứng rời thân như bong bóng ngủ, đốm lấp lánh, vệt run có từ 37 pixel đặc trở lên. Bỏ mọi mảng rời
// (nối 8 hướng qua pixel alpha ≥ 32) có dưới `MIN_PART` pixel đặc, và pixel gần trong suốt không sát phần giữ lại.
const MIN_PART = 16 / (192 * 208);
const FAINT = 32;
function clean(image) {
  const { width, height, pixels } = image;
  const label = new Int32Array(width * height).fill(-1);
  const keep = new Uint8Array(width * height);
  const minSolid = Math.max(4, Math.round(MIN_PART * width * height));
  for (let start = 0; start < width * height; start++) {
    if (label[start] >= 0 || pixels[start * 4 + 3] < FAINT) continue;
    const part = [start];
    label[start] = start;
    let solid = 0;
    for (let k = 0; k < part.length; k++) {
      const p = part[k], x = p % width, y = (p - x) / width;
      if (pixels[p * 4 + 3] >= SOLID) solid++;
      for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
          const nx = x + dx, ny = y + dy, q = ny * width + nx;
          if (nx < 0 || ny < 0 || nx >= width || ny >= height || label[q] >= 0 || pixels[q * 4 + 3] < FAINT) continue;
          label[q] = start;
          part.push(q);
        }
      }
    }
    if (solid >= minSolid) for (const p of part) keep[p] = 1;
  }
  const out = emptyImage(width, height);
  for (let p = 0; p < width * height; p++) {
    let kept = keep[p] === 1;
    if (!kept && pixels[p * 4 + 3] > 0 && pixels[p * 4 + 3] < FAINT) {
      // Viền mờ của nét thật thì giữ, mờ lơ lửng thì bỏ.
      const x = p % width, y = (p - x) / width;
      for (let dy = -1; dy <= 1 && !kept; dy++) {
        for (let dx = -1; dx <= 1 && !kept; dx++) {
          const nx = x + dx, ny = y + dy;
          kept = nx >= 0 && ny >= 0 && nx < width && ny < height && keep[ny * width + nx] === 1;
        }
      }
    }
    if (kept) pixels.copy(out.pixels, p * 4, p * 4, p * 4 + 4);
  }
  return out;
}

// Có sheet vẽ vài hàng to hay nhỏ hơn dáng đứng (Duo: mắt ở hàng `jumping` chỉ bằng 0,86 lần để cánh giơ lên vẫn vừa
// ô; Usagi: hàng `idle` to hơn các hàng khác 15%), nên pet đổi cỡ khi đổi trạng thái. `sizes` trong import.json phóng
// hay thu các hàng đó cho bằng: một số cho cả hàng, hoặc mảng theo từng frame. Frame đổi cỡ quanh điểm giữa đáy ô; mọi
// frame đặt vào chung một khung để độ lệch giữa các frame (kể cả khác hàng) vẫn đúng.
async function resizeRows(rows, sizes) {
  if (!sizes) return rows;
  const factorOf = (row, i) => (Array.isArray(sizes[row]) ? sizes[row][i] ?? 1 : sizes[row] ?? 1);
  for (const row of Object.keys(sizes)) assert.ok(rows[row], `sizes: nguồn không có hàng ${row}`);
  const most = Math.max(1, ...Object.keys(sizes).flatMap((row) => rows[row].map((_, i) => factorOf(row, i))));
  const { width, height } = SHEET.cell;
  const canvas = { width: Math.ceil(width * most), height: Math.ceil(height * most) };
  const out = {};
  for (const [row, frames] of Object.entries(rows)) {
    out[row] = await Promise.all(frames.map(async (frame, i) => {
      const factor = factorOf(row, i);
      const scaled = await scale(frame, factor);
      return paste(scaled, emptyImage(canvas.width, canvas.height), Math.round(canvas.width / 2 - width * factor / 2), canvas.height - scaled.height);
    }));
  }
  return out;
}

// Ước cỡ vẽ của từng hàng so với hàng đo cỡ, theo căn bậc hai tỉ lệ diện tích thân (trung vị của hàng). Chỉ là gợi ý
// để soát: dáng dang tay hay nằm cũng làm diện tích khác đi. Bỏ hàng `failed` (nhiều dáng nằm, gục).
function sizeHints(rows, measure, sizes = {}) {
  const base = median(rows[measure].map(solidPixels));
  return SHEET_ROWS.filter((row) => row !== "failed" && row !== measure && rows[row]?.length && !(row in sizes))
    .map((row) => [row, Math.sqrt(median(rows[row].map(solidPixels)) / base)])
    .filter(([, ratio]) => Math.abs(ratio - 1) > 0.12);
}

// --- Chọn frame ----------------------------------------------------------------------------------------------

// Pha của cú nhảy trong hàng `jumping`: bay là frame có chân cao nhất trong ô; ngồi thụp và chạm đất là frame thấp
// nhất trước và sau đó; đứng dậy là frame cuối. `land` là đoạn từ lúc chạm đất tới lúc đứng, lấy đủ 4 frame.
function jumpPhases(frames) {
  const boxes = frames.map((image) => solidBounds(image));
  const n = frames.length;
  let air = 0;
  boxes.forEach((box, i) => { if (box.bottom < boxes[air].bottom) air = i; });
  if (air === 0 || air === n - 1) {
    const at = (t) => Math.min(n - 1, Math.round(t * (n - 1)));
    return { crouch: 0, air: at(1 / 3), touchdown: at(2 / 3), stand: n - 1 };
  }
  const lowest = (from, to) => {
    let best = from;
    for (let i = from; i < to; i++) if (boxes[i].height < boxes[best].height) best = i;
    return best;
  };
  const touchdown = air + 1 < n - 1 ? lowest(air + 1, n - 1) : n - 1;
  return { crouch: lowest(0, air), air, touchdown, stand: n - 1 };
}

// Một frame trong `pick.frames`: số thứ tự trong hàng `row`, hoặc "hàng:số", thêm ":flip" để lật ngang (ví dụ
// "waving:2:flip" là giơ tay bên kia).
function frameRef(ref, rows, rowName, state) {
  const [row, index, flag] = typeof ref === "number" ? [rowName, ref] : ref.split(":");
  const frame = rows[row]?.[Number(index)];
  assert.ok(frame, `${state.name}: không có frame ${index} trong ${row}`);
  assert.ok(flag === undefined || flag === "flip", `${state.name}: "${ref}" chỉ thêm được ":flip"`);
  return flag === "flip" ? mirror(frame) : frame;
}

function pickFrames(state, rows, override) {
  const rowName = override?.row ?? state.from.row;
  if (override?.frames) return override.frames.map((ref) => frameRef(ref, rows, rowName, state));
  const frames = rows[rowName];
  assert.ok(frames?.length, `nguồn không có hàng ${rowName} cho ${state.name}`);
  const phases = rowName === "jumping" ? jumpPhases(frames) : null;
  if (state.from.pick === "air") return [frames[phases.air]];
  if (state.from.pick === "jump") return [phases.crouch, phases.air, phases.touchdown, phases.stand].map((i) => frames[i]);
  if (state.from.pick === "land") {
    const tail = frames.slice(phases.touchdown);
    return Array.from({ length: 4 }, (_, i) => tail[Math.min(tail.length - 1, Math.round(i * (tail.length - 1) / 3))]);
  }
  return state.count ? frames.slice(0, state.count) : frames;
}

// --- Biến đổi frame ------------------------------------------------------------------------------------------

async function scale(image, factor) {
  if (Math.abs(factor - 1) < 1e-6) return image;
  const sharp = await loadSharp();
  const width = Math.max(1, Math.round(image.width * factor)), height = Math.max(1, Math.round(image.height * factor));
  const { data, info } = await sharp(image.pixels, { raw: { width: image.width, height: image.height, channels: 4 } })
    .resize(width, height, { kernel: "lanczos3", fit: "fill" }).raw().toBuffer({ resolveWithObject: true });
  return { width: info.width, height: info.height, pixels: data };
}

// Đặt `image` vào ảnh `canvas` (cỡ khác) ở vị trí `left`, `top`; phần ra ngoài bị cắt.
function paste(image, canvas, left, top) {
  for (let y = 0; y < image.height; y++) {
    const ty = y + top;
    if (ty < 0 || ty >= canvas.height) continue;
    for (let x = 0; x < image.width; x++) {
      const tx = x + left;
      if (tx >= 0 && tx < canvas.width) image.pixels.copy(canvas.pixels, (ty * canvas.width + tx) * 4, (y * image.width + x) * 4, (y * image.width + x) * 4 + 4);
    }
  }
  return canvas;
}

function mirror(image) {
  const out = emptyImage(image.width, image.height);
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      image.pixels.copy(out.pixels, (y * image.width + image.width - 1 - x) * 4, (y * image.width + x) * 4, (y * image.width + x) * 4 + 4);
    }
  }
  return out;
}

// Xoay `angle` độ (dương: theo chiều kim đồng hồ trên màn hình) và co giãn `sx`, `sy` quanh `pivot`, lấy mẫu song
// tuyến trên màu đã nhân alpha (viền không bị quầng tối). Ảnh ra thêm `pad` pixel mỗi bên để không mất góc nào; các
// frame của một trạng thái dùng chung `pad` và `pivot` nên độ lệch giữa chúng vẫn đúng.
function transform(image, { angle = 0, sx = 1, sy = 1, pivot }, pad) {
  const width = image.width + pad * 2, height = image.height + pad * 2;
  const out = emptyImage(width, height);
  const cos = Math.cos(angle * Math.PI / 180), sin = Math.sin(angle * Math.PI / 180);
  const src = image.pixels;
  const at = (x, y, c) => (x < 0 || y < 0 || x >= image.width || y >= image.height ? 0 : src[(y * image.width + x) * 4 + c]);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const dx = x + 0.5 - pad - pivot.x, dy = y + 0.5 - pad - pivot.y;
      const u = (cos * dx + sin * dy) / sx + pivot.x - 0.5, v = (-sin * dx + cos * dy) / sy + pivot.y - 0.5;
      const x0 = Math.floor(u), y0 = Math.floor(v), fx = u - x0, fy = v - y0;
      let alpha = 0;
      const color = [0, 0, 0];
      for (const [px, py, weight] of [[x0, y0, (1 - fx) * (1 - fy)], [x0 + 1, y0, fx * (1 - fy)], [x0, y0 + 1, (1 - fx) * fy], [x0 + 1, y0 + 1, fx * fy]]) {
        const a = at(px, py, 3) * weight;
        if (!a) continue;
        alpha += a;
        for (let c = 0; c < 3; c++) color[c] += at(px, py, c) * a;
      }
      if (alpha < 0.5) continue;
      const to = (y * width + x) * 4;
      for (let c = 0; c < 3; c++) out.pixels[to + c] = Math.round(color[c] / alpha);
      out.pixels[to + 3] = Math.min(255, Math.round(alpha));
    }
  }
  return out;
}

// Khung bao phần đặc chung của cả nhóm frame, và lề đủ để xoay hay giãn không mất góc.
function groupBox(frames) {
  const boxes = frames.map((frame) => solidBounds(frame));
  const left = Math.min(...boxes.map((b) => b.left)), top = Math.min(...boxes.map((b) => b.top));
  const right = Math.max(...boxes.map((b) => b.right)), bottom = Math.max(...boxes.map((b) => b.bottom));
  return { left, top, right, bottom, width: right - left + 1, height: bottom - top + 1 };
}
const padFor = (frames) => Math.ceil(Math.max(frames[0].width, frames[0].height) * 0.35);

// Các frame đã chọn thành chuyển động `name` của `MOTIONS`, quanh khung bao chung của cả nhóm.
function animate(frames, name) {
  const motion = MOTIONS[name];
  assert.ok(motion, `không có chuyển động "${name}" (${Object.keys(MOTIONS).join(", ")})`);
  const box = groupBox(frames), pad = padFor(frames);
  return Array.from({ length: motion.frames }, (_, i) => transform(frames[i % frames.length], motion.at(box, i / motion.frames), pad));
}

// Xoay cả nhóm một góc cố định quanh giữa chân (`angle` trong `pick`).
function lean(frames, angle) {
  const box = groupBox(frames), pad = padFor(frames);
  return frames.map((frame) => transform(frame, { angle, pivot: { x: box.left + box.width / 2, y: box.bottom + 1 } }, pad));
}

// Đặt các frame của một trạng thái vào khung 192: chân (pixel đặc thấp nhất) ở y=179, cả nhóm frame canh giữa theo
// chiều ngang nhưng giữ độ lệch giữa các frame (dáng đi không bị giật qua lại). Alpha gần 0 bị bỏ, dưới chân xoá sạch.
function place(images) {
  const boxes = images.map((image) => solidBounds(image));
  const left = Math.min(...boxes.map((b) => b.left)), right = Math.max(...boxes.map((b) => b.right));
  const dx = Math.round((SIZE - (right - left + 1)) / 2) - left;
  return images.map((image, i) => {
    const frame = emptyImage(SIZE, SIZE), dy = BASELINE - boxes[i].bottom;
    for (let y = 0; y < image.height; y++) {
      const ty = y + dy;
      if (ty < 0 || ty > BASELINE + 1) continue;
      for (let x = 0; x < image.width; x++) {
        const tx = x + dx, from = (y * image.width + x) * 4;
        if (tx < 0 || tx >= SIZE || image.pixels[from + 3] < 8) continue;
        image.pixels.copy(frame.pixels, (ty * SIZE + tx) * 4, from, from + 4);
      }
    }
    return frame;
  });
}

// --- build ---------------------------------------------------------------------------------------------------

function importIds() {
  if (!existsSync(IMPORTS)) return [];
  return readdirSync(IMPORTS, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(IMPORTS, entry.name, "import.json")))
    .map((entry) => entry.name).sort();
}

const loadPet = (id) => ({ id, ...readJson(join(IMPORTS, id, "import.json")) });

async function buildFrames(pet) {
  const rows = await loadSource(pet);
  // Cỡ pet đo ở tư thế đứng: hàng `idle`, hoặc `measure` khi idle của nguồn không đứng (Snorlax nằm ngủ).
  const measure = pet.measure ?? "idle";
  const factor = (pet.height ?? DEFAULT_HEIGHT) / median(rows[measure].map((frame) => solidBounds(frame).height));
  const chosen = STATES.map((state) => {
    const override = pet.pick?.[state.name];
    const picked = pickFrames(state, rows, override);
    const frames = override?.angle ? lean(picked, override.angle) : picked;
    // `motion: false` trong pick tắt chuyển động mặc định của trạng thái.
    const motion = override?.motion ?? state.from.motion;
    return motion ? { state, frames: animate(frames, motion), fps: MOTIONS[motion].fps } : { state, frames };
  });
  // Pose nào sau khi thu vẫn quá khung thì thu cả pack thêm, để pet giữ một cỡ ở mọi trạng thái. Đo cả mép mờ
  // (alpha ≥ 8, phần `place` còn giữ), không thì frame rộng nhất chạm mép khung.
  let fit = 1;
  for (const { frames } of chosen) {
    const boxes = frames.map((frame) => solidBounds(frame, 8));
    const width = Math.max(...boxes.map((b) => b.right)) - Math.min(...boxes.map((b) => b.left)) + 1;
    const height = Math.max(...boxes.map((b) => b.height));
    fit = Math.min(fit, MAX_WIDTH / (width * factor), MAX_HEIGHT / (height * factor));
  }
  const states = [];
  for (const { state, frames, fps } of chosen) {
    states.push({ state, fps, frames: place(await Promise.all(frames.map((frame) => scale(frame, factor * fit)))) });
  }
  return { states, hints: sizeHints(rows, measure, pet.sizes) };
}

async function build(pet) {
  const { states, hints } = await buildFrames(pet);
  // Trạng thái dùng đúng các frame của trạng thái trước (run như walk) thì trỏ chung một hàng.
  const keys = states.map(({ frames }) => sha256(Buffer.concat(frames.map((frame) => frame.pixels))));
  const rowOf = [];
  const unique = [];
  keys.forEach((key, i) => {
    const same = keys.findIndex((other, j) => j < i && other === key && states[j].frames.length === states[i].frames.length);
    rowOf.push(same >= 0 ? rowOf[same] : unique.push(i) - 1);
  });
  const columns = Math.max(...states.map((s) => s.frames.length));
  const atlas = emptyImage(SIZE * columns, SIZE * unique.length);
  unique.forEach((index, row) => {
    states[index].frames.forEach((frame, col) => {
      for (let y = 0; y < SIZE; y++) frame.pixels.copy(atlas.pixels, ((row * SIZE + y) * atlas.width + col * SIZE) * 4, y * SIZE * 4, (y + 1) * SIZE * 4);
    });
  });
  const animations = {};
  states.forEach(({ state, frames, fps: motionFps }, i) => {
    const base = motionFps ?? state.fps;
    const fps = state.within ? Math.max(base, Math.ceil(frames.length / state.within)) : base;
    animations[state.name] = { image: "atlas.webp", row: rowOf[i], frames: frames.length, fps, loop: state.loop ?? true };
  });
  const data = await encodeWebp(atlas);
  const dir = join(PACKS, pet.id);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "atlas.webp"), data);
  const manifest = {
    name: pet.name, frameWidth: SIZE, frameHeight: SIZE, scale: 0.5, pixelArt: false, facing: "right",
    anchor: { x: SIZE / 2, y: BASELINE + 1 }, ...(pet.mouthY ? { mouthY: pet.mouthY } : {}), animations,
  };
  writeFileSync(join(dir, "pet.json"), JSON.stringify(manifest, null, 2) + "\n");
  const defaults = STATES.filter((state) => !pet.pick?.[state.name] && ["sleep", "dizzy", "climb"].includes(state.name)).map((state) => state.name);
  console.log(`${pet.id}: ${states.reduce((n, s) => n + s.frames.length, 0)} frame, ${Math.round(data.length / 1024)} KB` +
    (defaults.length ? `; chưa chọn frame cho ${defaults.join(", ")} (đang lấy mặc định, soát lại)` : ""));
  if (hints.length) {
    console.log(`${pet.id}: hàng có vẻ vẽ khác cỡ so với ${pet.measure ?? "idle"} (ước theo diện tích, soát lại và chỉnh \`sizes\` nếu đúng): ` +
      hints.map(([row, ratio]) => `${row} ${ratio.toFixed(2)}`).join(", "));
  }
}

// Bảng ghi công cho mọi pet nhập, đặt cạnh các thư mục nhập.
function writeCredits() {
  const rows = importIds().map(loadPet).map((pet) => {
    const { source } = pet;
    const from = source.type === "petdex" ? `[Petdex](${source.page})` : "thư mục pet";
    return `| \`${pet.id}\` | ${pet.name} | ${from} | ${source.author || "?"} |`;
  });
  const text = readFileSync(join(IMPORTS, "README.md"), "utf8");
  const start = text.indexOf("<!-- credits -->"), end = text.indexOf("<!-- /credits -->");
  assert.ok(start >= 0 && end > start, "assets/pet-imports/README.md thiếu mốc <!-- credits -->");
  const table = ["| Pack | Tên | Nguồn | Người vẽ |", "|---|---|---|---|", ...rows].join("\n");
  writeFileSync(join(IMPORTS, "README.md"), `${text.slice(0, start)}<!-- credits -->\n${table}\n${text.slice(end)}`);
}

// --- add -----------------------------------------------------------------------------------------------------

async function add(spec) {
  const [type, value] = [spec.slice(0, spec.indexOf(":")), spec.slice(spec.indexOf(":") + 1)];
  let pet;
  if (type === "petdex") {
    const response = await fetch(MANIFEST_URL);
    assert.ok(response.ok, `${MANIFEST_URL}: HTTP ${response.status}`);
    const entry = (await response.json()).pets.find((p) => p.slug === value);
    assert.ok(entry, `Petdex không có pet ${value}`);
    const info = JSON.parse((await download(entry.petJsonUrl)).toString("utf8"));
    const image = await download(entry.spritesheetUrl);
    const id = option("id") ?? `p-${value}`;
    mkdirSync(join(CACHE, id), { recursive: true });
    writeFileSync(join(CACHE, id, `source${entry.spritesheetUrl.match(/\.(\w+)(?:\?|$)/)?.[0] ?? ".webp"}`), image);
    pet = {
      id,
      name: option("name") ?? entry.displayName,
      height: Number(option("height") ?? DEFAULT_HEIGHT),
      source: {
        type, slug: value, page: `https://petdex.dev/pets/${value}`, author: entry.submittedBy,
        description: info.description ?? "", image: entry.spritesheetUrl, sha256: sha256(image),
      },
    };
  } else if (type === "folder") {
    const dir = resolve(value);
    const info = readJson(join(dir, "pet.json"));
    const sheet = info.spritesheetPath ?? "spritesheet.webp";
    const id = option("id");
    assert.ok(id, "folder:<thư mục> cần --id=<pack>");
    pet = {
      id, name: option("name") ?? info.displayName ?? id, height: Number(option("height") ?? DEFAULT_HEIGHT),
      source: { type, dir: dir.startsWith(ROOT) ? dir.slice(ROOT.length + 1).replaceAll("\\", "/") : dir, sheet, author: option("author") ?? "", description: info.description ?? "", sha256: sha256(readFileSync(join(dir, sheet))) },
    };
  } else {
    throw new Error(`Không biết nguồn "${type}"; dùng petdex:<slug> hoặc folder:<thư mục>`);
  }
  const dir = join(IMPORTS, pet.id);
  const old = existsSync(join(dir, "import.json")) ? readJson(join(dir, "import.json")) : {};
  mkdirSync(dir, { recursive: true });
  const { id, ...saved } = { ...old, ...pet, sizes: old.sizes, pick: old.pick };
  writeFileSync(join(dir, "import.json"), JSON.stringify(saved, null, 2) + "\n");
  await build(loadPet(id));
  return id;
}

// --- check ---------------------------------------------------------------------------------------------------

async function check() {
  const ts = (await import("typescript")).default;
  const code = ts.transpileModule(readFileSync(join(ROOT, "packages/core/src/sprite.ts"), "utf8"), { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } }).outputText;
  const { ANIMATION_NAMES, parseSpriteManifest, frameRects } = await import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
  const ids = importIds();
  for (const id of ids) {
    const pet = loadPet(id);
    assert.ok(pet.name && pet.source?.type, `${id}: import.json thiếu name/source`);
    if (pet.source.type === "petdex") assert.ok(pet.source.author && pet.source.page, `${id}: thiếu tác giả/nguồn Petdex`);
    assert.deepEqual(readdirSync(join(IMPORTS, id)), ["import.json"], `${id}: thư mục nhập chỉ gồm import.json`);
    for (const name of Object.keys(pet.pick ?? {})) assert.ok(STATES.some((s) => s.name === name), `${id}: pick có trạng thái lạ ${name}`);
    const dir = join(PACKS, id);
    const manifest = parseSpriteManifest(readJson(join(dir, "pet.json")));
    assert.deepEqual(Object.keys(manifest.animations).sort(), [...ANIMATION_NAMES].sort(), `${id}: thiếu animation`);
    assert.deepEqual(readdirSync(dir).sort(), ["atlas.webp", "pet.json"], `${id}: pack chỉ gồm pet.json và atlas.webp`);
    assert.equal(manifest.frameWidth, SIZE);
    assert.equal(manifest.frameHeight, SIZE);
    assert.equal(manifest.animations.jump.frames, 4, `${id}: jump cần đúng 4 frame`);
    assert.equal(manifest.animations.dizzy.frames, 1, `${id}: dizzy chỉ 1 frame`);
    const atlas = await decode(readFileSync(join(dir, "atlas.webp")));
    for (const [name, spec] of Object.entries(manifest.animations)) {
      for (const [i, rect] of frameRects(spec, SIZE, SIZE, atlas.width, atlas.height).entries()) {
        const frame = crop(atlas, rect.x, rect.y, SIZE, SIZE);
        const box = solidBounds(frame);
        assert.ok(box, `${id}: ${name} frame ${i} trống`);
        assert.equal(box.bottom, BASELINE, `${id}: ${name} frame ${i} chân không ở y=${BASELINE}`);
        const any = boundsOf(frame);
        assert.ok(any.left >= 1 && any.right <= SIZE - 2 && any.top >= 1, `${id}: ${name} frame ${i} chạm mép khung`);
      }
    }
  }
  if (ids.length) {
    const credits = readFileSync(join(IMPORTS, "README.md"), "utf8");
    for (const id of ids) assert.ok(credits.includes(`| \`${id}\` |`), `${id}: thiếu trong bảng ghi công assets/pet-imports/README.md; chạy build`);
  }
  console.log(`Pet nhập: ${ids.length} pack OK`);
}

async function main() {
  const [command, ...rest] = process.argv.slice(2).filter((arg) => !arg.startsWith("--") || arg === "--check");
  if (command === "--check") return check();
  if (command === "add") {
    assert.ok(rest[0], "add cần nguồn, ví dụ petdex:boba");
    await add(rest[0]);
  } else if (command === "build") {
    for (const id of rest.length ? rest : importIds()) await build(loadPet(id));
  } else {
    throw new Error("Lệnh: add | build | --check (xem đầu file)");
  }
  writeCredits();
  writeGallery();
  await check();
}

export { MOTIONS, SHEET_ROWS, STATES, animate, clean, jumpPhases, pickFrames, place, sheetRows, solidBounds };

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
