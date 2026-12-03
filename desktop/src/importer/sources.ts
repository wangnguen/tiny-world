// Chỗ lấy sheet cho cửa sổ Nhập pet: Petdex (qua overlay, desktop/backend/src/petdex.rs), file người dùng chọn (zip tải
// từ Petdex, thư mục pet, hay ảnh sheet) và pet đã nhập (mở lại để sửa).
import { MAX_ZIP_ENTRY_BYTES, findPetJson, findSheet, readZip, type PetImportInfo, type PetSource } from "@tinyworld/core";
import { api } from "../api";
import { decodeImage, encodeImage, fromBase64, imageExt } from "./images";

/** Sheet đã lấy được, chưa dựng. */
export interface LoadedSheet {
  /** Tên đề xuất (tên trên Petdex, `displayName` của pet.json, tên file). */
  name: string;
  /** Gợi ý để overlay tạo mã cho pet mới. */
  hint: string;
  source: PetSource;
  /** Sheet WebP hay PNG, lưu kèm pet để mở lại sửa. */
  sheet: Uint8Array<ArrayBuffer>;
  ext: "webp" | "png";
}

/** Pet đã nhập mở lại để sửa: sheet gốc và cách đổi đã lưu. */
export interface EditedSheet extends LoadedSheet {
  pet: string;
  info: PetImportInfo | null;
}

/** Lỗi đọc nguồn; `code` là khoá trong `importer.errors`. */
export class SourceError extends Error {
  readonly code: "zip" | "noSheet" | "image" | "tooBig";

  constructor(code: SourceError["code"], message: string = code) {
    super(message);
    this.name = "SourceError";
    this.code = code;
  }
}

/** Overlay nhận sheet tối đa 16 MB (`user_pets.rs`). */
const MAX_SHEET_BYTES = 16 << 20;
/** File chọn trên máy (zip hay ảnh) to hơn thì không đọc. */
const MAX_FILE_BYTES = 64 << 20;
const MAX_JSON_BYTES = 64 << 10;

export async function fromPetdex(query: string): Promise<LoadedSheet> {
  const pet = await api.fetchPetdex(query);
  return {
    name: pet.name,
    hint: pet.slug,
    source: {
      type: "petdex",
      slug: pet.slug,
      page: pet.page,
      author: pet.author,
      ...(pet.description ? { description: pet.description } : {}),
      image: pet.image,
    },
    sheet: fromBase64(pet.sheet),
    ext: pet.ext,
  };
}

export async function fromUserPet(pet: string): Promise<EditedSheet> {
  const { data, ext, info } = await api.getUserPet(pet);
  return {
    pet,
    info,
    name: info?.name ?? pet,
    hint: pet,
    source: info?.source ?? { type: "file", file: "" },
    sheet: fromBase64(data),
    ext,
  };
}

/** Một file chọn trên máy, với đường dẫn tương đối khi chọn cả thư mục. */
interface Picked {
  path: string;
  file: File;
}

/**
 * Pet từ file người dùng chọn: một file zip (tải từ Petdex), cả thư mục pet, hay pet.json kèm ảnh sheet. Có pet.json
 * thì lấy tên và ảnh theo đó (`spritesheetPath`), không thì ảnh WebP/PNG nằm nông nhất.
 */
export async function fromFiles(files: readonly File[]): Promise<LoadedSheet> {
  const picked: Picked[] = files.map((file) => ({ path: file.webkitRelativePath || file.name, file }));
  if (picked.some(({ file }) => file.size > MAX_FILE_BYTES)) throw new SourceError("tooBig");
  if (picked.length === 1 && (await isZip(picked[0].file))) return fromZip(picked[0].file);

  const names = picked.map(({ path }) => path.replaceAll("\\", "/"));
  const read = async (name: string) => {
    const entry = picked[names.indexOf(name)];
    return new Uint8Array(await entry.file.arrayBuffer());
  };
  // Một ảnh thì dùng luôn, dù không phải đuôi .webp/.png.
  if (picked.length === 1 && !/\.json$/i.test(names[0])) {
    return sheetOf(await read(names[0]), stem(names[0]), { type: "file", file: names[0] });
  }
  return fromNamed(names, read, folderOf(names));
}

async function fromZip(file: File): Promise<LoadedSheet> {
  let entries;
  try {
    entries = readZip(new Uint8Array(await file.arrayBuffer()));
  } catch (error) {
    throw new SourceError("zip", String(error));
  }
  const names = entries.map((entry) => entry.name);
  const read = async (name: string) => {
    const entry = entries[names.indexOf(name)];
    if (entry.size > MAX_ZIP_ENTRY_BYTES) throw new SourceError("tooBig");
    try {
      return await entry.read();
    } catch (error) {
      throw new SourceError("zip", String(error));
    }
  };
  return fromNamed(names, read, file.name);
}

/** pet.json (nếu có) và sheet trong một danh sách file (zip hay thư mục). */
async function fromNamed(
  names: string[],
  read: (name: string) => Promise<Uint8Array<ArrayBuffer>>,
  file: string,
): Promise<LoadedSheet> {
  const petJson = findPetJson(names);
  const meta = petJson ? await readMeta(await read(petJson)) : {};
  const sheetName = findSheet(names, petJson, meta.spritesheetPath);
  if (!sheetName) throw new SourceError("noSheet");
  const name = meta.displayName || meta.name || stem(file);
  const source: PetSource = {
    type: "file",
    file: stripZip(file),
    ...(meta.author ? { author: meta.author } : {}),
    ...(meta.description ? { description: meta.description } : {}),
  };
  return sheetOf(await read(sheetName), name, source, meta.id);
}

interface PetMeta {
  id?: string;
  name?: string;
  displayName?: string;
  description?: string;
  author?: string;
  spritesheetPath?: string;
}

/** Vài trường của pet.json (định dạng pet Codex); hỏng thì bỏ qua, vẫn tìm ảnh. */
async function readMeta(bytes: Uint8Array): Promise<PetMeta> {
  if (bytes.length > MAX_JSON_BYTES) return {};
  try {
    const json: unknown = JSON.parse(new TextDecoder().decode(bytes));
    if (!json || typeof json !== "object") return {};
    const text = (key: string) => {
      const value = (json as Record<string, unknown>)[key];
      return typeof value === "string" && value.trim() ? value.trim() : undefined;
    };
    const author = (json as Record<string, unknown>).author;
    return {
      id: text("id"),
      name: text("name"),
      displayName: text("displayName"),
      description: text("description"),
      author:
        typeof author === "string"
          ? author.trim() || undefined
          : author && typeof author === "object" && typeof (author as { name?: unknown }).name === "string"
            ? (author as { name: string }).name.trim() || undefined
            : undefined,
      spritesheetPath: text("spritesheetPath"),
    };
  } catch {
    return {};
  }
}

/** Sheet WebP/PNG giữ nguyên; ảnh loại khác (GIF, JPEG...) đổi sang PNG. */
async function sheetOf(
  bytes: Uint8Array<ArrayBuffer>,
  name: string,
  source: PetSource,
  hint?: string,
): Promise<LoadedSheet> {
  let sheet = bytes;
  let ext = imageExt(bytes);
  if (!ext) {
    try {
      sheet = await encodeImage(await decodeImage(bytes), "image/png");
    } catch (error) {
      throw new SourceError("image", String(error));
    }
    ext = "png";
  }
  if (sheet.length > MAX_SHEET_BYTES) throw new SourceError("tooBig");
  return { name: name.slice(0, 40), hint: hint || name, source, sheet, ext };
}

async function isZip(file: File): Promise<boolean> {
  if (/\.zip$/i.test(file.name)) return true;
  const head = new Uint8Array(await file.slice(0, 4).arrayBuffer());
  return head[0] === 0x50 && head[1] === 0x4b && head[2] === 0x03 && head[3] === 0x04;
}

/** Thư mục gốc khi chọn cả thư mục ("boba/pet.json" -> "boba"), không thì tên file đầu. */
function folderOf(names: string[]): string {
  const first = names[0] ?? "";
  return first.includes("/") ? first.slice(0, first.indexOf("/")) : first;
}

/** "boba.zip", "a/b/sheet.webp" -> "boba", "sheet". */
function stem(path: string): string {
  const base = path.split("/").pop() ?? path;
  return base.replace(/\.[^.]+$/, "") || base;
}

function stripZip(name: string): string {
  return name.split(/[\\/]/).pop() ?? name;
}
