// Nhập pet từ nguồn ngoài (Petdex, hoặc thư mục pet cùng định dạng: pet.json + spritesheet) thành sprite pack
// TinyWorld đóng gói sẵn trong app. Chỉ dùng ảnh có sẵn của nguồn: chọn frame cho từng trạng thái, chỉnh cỡ, lật, xoay
// và thêm chuyển động bằng code; không có AI vẽ thêm. Xem assets/pet-imports/README.md.
//
//   node scripts/import-pet.mjs add petdex:<slug> [--id=p-<slug>] [--name="Tên — Loài"] [--height=132]
//   node scripts/import-pet.mjs add folder:<thư mục> --id=<pack> [--name=...] [--height=...] [--author=...]
//   node scripts/import-pet.mjs build [<pack>...]
//   node scripts/import-pet.mjs --check
//
// Mỗi pet nhập có một thư mục assets/pet-imports/<pack>/ chỉ gồm import.json: nguồn, tác giả, cỡ, và cách chọn frame.
// Ảnh gốc của nguồn không lưu trong repo: `build` tải về .cache/pets/ và so sha256 ghi trong import.json.
//
// Cách đổi (chọn frame, làm sạch, chuyển động, đặt chân) nằm ở packages/core/src/petImport.ts, dùng chung với cửa sổ
// Nhập pet của app; script chỉ đọc, ghi file và đổi cỡ bằng sharp.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { boundsOf, writeGallery, writeText } from "./prepare-sprites.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const IMPORTS = join(ROOT, "assets/pet-imports");
const PACKS = join(ROOT, "assets/sprites");
const CACHE = join(ROOT, ".cache/pets");
const MANIFEST_URL = "https://petdex.dev/api/manifest";

// Nạp file TypeScript của packages/core (chỉ import kiểu, nên dịch riêng từng file được).
async function importTs(path) {
  const ts = (await import("typescript")).default;
  const code = ts.transpileModule(readFileSync(join(ROOT, path), "utf8"), {
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  return import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
}

const {
  ATLAS_FILE, DEFAULT_PET_HEIGHT, IMPORT_STATES, PET_BASELINE, PET_FRAME, REVIEW_STATES,
  buildStates, cleanRows, cropImage, packAtlas, petManifest, resizeRows, sheetRows, sizeHints, solidBounds,
} = await importTs("packages/core/src/petImport.ts");

const loadSharp = () => import("sharp").then((module) => module.default);
const sha256 = (data) => createHash("sha256").update(data).digest("hex");
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const option = (name) => process.argv.find((arg) => arg.startsWith(`--${name}=`))?.slice(name.length + 3);
const bufferOf = (pixels) => Buffer.from(pixels.buffer, pixels.byteOffset, pixels.byteLength);

async function decode(data) {
  const sharp = await loadSharp();
  const { data: pixels, info } = await sharp(data).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  return { width: info.width, height: info.height, pixels };
}

// Atlas: WebP lossy chất lượng 92, alpha giữ nguyên (lossless bằng 2,3 lần dung lượng mà ở cỡ 96 px nhìn như nhau).
async function encodeWebp(image) {
  const sharp = await loadSharp();
  return sharp(bufferOf(image.pixels), { raw: { width: image.width, height: image.height, channels: 4 } })
    .webp({ quality: 92, alphaQuality: 100, effort: 6 }).toBuffer();
}

// Đổi cỡ cho `petImport.ts`: Lanczos3 của sharp (pack đóng gói sẵn được tạo và duyệt với cách này).
async function scale(image, factor) {
  const sharp = await loadSharp();
  const width = Math.max(1, Math.round(image.width * factor)), height = Math.max(1, Math.round(image.height * factor));
  const { data, info } = await sharp(bufferOf(image.pixels), { raw: { width: image.width, height: image.height, channels: 4 } })
    .resize(width, height, { kernel: "lanczos3", fit: "fill" }).raw().toBuffer({ resolveWithObject: true });
  return { width: info.width, height: info.height, pixels: data };
}

// --- Nguồn ---------------------------------------------------------------------------------------------------

async function loadSource(pet) {
  const rows = cleanRows(sheetRows(await decode(await readSource(pet))));
  return resizeRows(rows, pet.sizes, scale);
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
    return data;
  }
  if (source.type === "folder") {
    const data = readFileSync(resolve(ROOT, source.dir, source.sheet));
    assert.equal(sha256(data), source.sha256, `${pet.id}: sheet nguồn đã đổi so với lúc nhập`);
    return data;
  }
  throw new Error(`${pet.id}: không biết nguồn ${source.type}`);
}

async function download(url) {
  const response = await fetch(url);
  assert.ok(response.ok, `${url}: HTTP ${response.status}`);
  return Buffer.from(await response.arrayBuffer());
}

// --- build ---------------------------------------------------------------------------------------------------

function importIds() {
  if (!existsSync(IMPORTS)) return [];
  return readdirSync(IMPORTS, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(IMPORTS, entry.name, "import.json")))
    .map((entry) => entry.name).sort();
}

const loadPet = (id) => ({ id, ...readJson(join(IMPORTS, id, "import.json")) });

async function build(pet) {
  const rows = await loadSource(pet);
  const states = await buildStates(pet, rows, scale);
  const { atlas, animations } = packAtlas(states);
  const data = await encodeWebp(atlas);
  const dir = join(PACKS, pet.id);
  const manifestPath = join(dir, "pet.json");
  // Giữ kiểu xuống dòng của pet.json cũ (`writeText`), nên đọc trước khi xoá thư mục.
  const crlf = existsSync(manifestPath) && readFileSync(manifestPath, "utf8").includes("\r\n");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, ATLAS_FILE), data);
  const manifest = JSON.stringify(petManifest(pet.name, animations, { mouthY: pet.mouthY, facing: pet.facing }), null, 2) + "\n";
  writeFileSync(manifestPath, crlf ? manifest.replace(/\n/g, "\r\n") : manifest);
  const defaults = REVIEW_STATES.filter((name) => !pet.pick?.[name]);
  console.log(`${pet.id}: ${states.reduce((n, s) => n + s.frames.length, 0)} frame, ${Math.round(data.length / 1024)} KB` +
    (defaults.length ? `; chưa chọn frame cho ${defaults.join(", ")} (đang lấy mặc định, soát lại)` : ""));
  const turned = states.filter((s) => s.flipped && pet.pick?.[s.name]?.flip === undefined).map((s) => s.name);
  if (turned.length) {
    console.log(`${pet.id}: tự lật cho nhìn cùng phía với frame đi (soát lại, sai thì ghi \`flip\` trong pick): ${turned.join(", ")}`);
  }
  const hints = sizeHints(rows, pet.measure ?? "idle", pet.sizes);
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
  const path = join(IMPORTS, "README.md");
  const text = readFileSync(path, "utf8");
  const start = text.indexOf("<!-- credits -->"), end = text.indexOf("<!-- /credits -->");
  assert.ok(start >= 0 && end > start, "assets/pet-imports/README.md thiếu mốc <!-- credits -->");
  const table = ["| Pack | Tên | Nguồn | Người vẽ |", "|---|---|---|---|", ...rows].join("\n");
  writeText(path, `${text.slice(0, start)}<!-- credits -->\n${table}\n${text.slice(end)}`);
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
      height: Number(option("height") ?? DEFAULT_PET_HEIGHT),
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
      id, name: option("name") ?? info.displayName ?? id, height: Number(option("height") ?? DEFAULT_PET_HEIGHT),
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
  const { ANIMATION_NAMES, parseSpriteManifest, frameRects } = await importTs("packages/core/src/sprite.ts");
  const ids = importIds();
  for (const id of ids) {
    const pet = loadPet(id);
    assert.ok(pet.name && pet.source?.type, `${id}: import.json thiếu name/source`);
    if (pet.source.type === "petdex") assert.ok(pet.source.author && pet.source.page, `${id}: thiếu tác giả/nguồn Petdex`);
    assert.deepEqual(readdirSync(join(IMPORTS, id)), ["import.json"], `${id}: thư mục nhập chỉ gồm import.json`);
    for (const name of Object.keys(pet.pick ?? {})) assert.ok(IMPORT_STATES.some((s) => s.name === name), `${id}: pick có trạng thái lạ ${name}`);
    const dir = join(PACKS, id);
    const manifest = parseSpriteManifest(readJson(join(dir, "pet.json")));
    assert.deepEqual(Object.keys(manifest.animations).sort(), [...ANIMATION_NAMES].sort(), `${id}: thiếu animation`);
    assert.deepEqual(readdirSync(dir).sort(), [ATLAS_FILE, "pet.json"], `${id}: pack chỉ gồm pet.json và ${ATLAS_FILE}`);
    assert.equal(manifest.frameWidth, PET_FRAME);
    assert.equal(manifest.frameHeight, PET_FRAME);
    assert.equal(manifest.facing, pet.facing ?? "right", `${id}: facing của pet.json khác import.json; chạy build`);
    assert.equal(manifest.animations.jump.frames, 4, `${id}: jump cần đúng 4 frame`);
    assert.equal(manifest.animations.dizzy.frames, 1, `${id}: dizzy chỉ 1 frame`);
    const atlas = await decode(readFileSync(join(dir, ATLAS_FILE)));
    for (const [name, spec] of Object.entries(manifest.animations)) {
      for (const [i, rect] of frameRects(spec, PET_FRAME, PET_FRAME, atlas.width, atlas.height).entries()) {
        const frame = cropImage(atlas, rect.x, rect.y, PET_FRAME, PET_FRAME);
        const box = solidBounds(frame);
        assert.ok(box, `${id}: ${name} frame ${i} trống`);
        assert.equal(box.bottom, PET_BASELINE, `${id}: ${name} frame ${i} chân không ở y=${PET_BASELINE}`);
        const any = boundsOf(frame);
        assert.ok(any.left >= 1 && any.right <= PET_FRAME - 2 && any.top >= 1, `${id}: ${name} frame ${i} chạm mép khung`);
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

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
