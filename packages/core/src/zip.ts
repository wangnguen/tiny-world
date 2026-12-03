/**
 * Đọc file zip cho cửa sổ Nhập pet (Petdex cho tải pet dạng zip: `pet.json` + spritesheet) mà không cần thư viện: chỉ
 * nhận cách nén "stored" và "deflate" (giải nén bằng `DecompressionStream`), không nhận zip có mật khẩu hay ZIP64.
 * Giới hạn số file và cỡ mỗi file để zip lạ không ngốn hết RAM.
 */

export interface ZipEntry {
  /** Đường dẫn trong zip, dùng "/". */
  name: string;
  /** Cỡ sau khi giải nén (theo mục lục zip). */
  size: number;
  read(): Promise<Uint8Array<ArrayBuffer>>;
}

export class ZipError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ZipError";
  }
}

const MAX_ENTRIES = 2000;
/** Mỗi file trong zip giải nén ra tối đa chừng này byte. */
export const MAX_ZIP_ENTRY_BYTES = 32 << 20;
const END = 0x06054b50;
const CENTRAL = 0x02014b50;
const LOCAL = 0x04034b50;

/** Các file trong zip `bytes` (bỏ thư mục). Zip hỏng hay không đọc được thì `ZipError`. */
export function readZip(bytes: Uint8Array): ZipEntry[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  // Mục cuối (22 byte + chú thích tối đa 65535 byte) tìm từ cuối file.
  let end = -1;
  for (let i = bytes.length - 22; i >= Math.max(0, bytes.length - 22 - 0xffff); i--) {
    if (view.getUint32(i, true) === END) {
      end = i;
      break;
    }
  }
  if (end < 0) throw new ZipError("không phải file zip");
  const count = view.getUint16(end + 10, true);
  let at = view.getUint32(end + 16, true);
  if (count > MAX_ENTRIES) throw new ZipError(`zip có quá ${MAX_ENTRIES} file`);
  const decoder = new TextDecoder();
  const entries: ZipEntry[] = [];
  for (let i = 0; i < count; i++) {
    if (at + 46 > bytes.length || view.getUint32(at, true) !== CENTRAL) throw new ZipError("mục lục zip hỏng");
    const flags = view.getUint16(at + 8, true);
    const method = view.getUint16(at + 10, true);
    const compressed = view.getUint32(at + 20, true);
    const size = view.getUint32(at + 24, true);
    const nameLength = view.getUint16(at + 28, true);
    const extraLength = view.getUint16(at + 30, true);
    const commentLength = view.getUint16(at + 32, true);
    const local = view.getUint32(at + 42, true);
    const name = decoder.decode(bytes.subarray(at + 46, at + 46 + nameLength)).replaceAll("\\", "/");
    at += 46 + nameLength + extraLength + commentLength;
    if (name.endsWith("/")) continue;
    entries.push({
      name,
      size,
      read: () => readEntry(bytes, view, { name, flags, method, compressed, size, local }),
    });
  }
  return entries;
}

interface Header {
  name: string;
  flags: number;
  method: number;
  compressed: number;
  size: number;
  local: number;
}

async function readEntry(bytes: Uint8Array, view: DataView, entry: Header): Promise<Uint8Array<ArrayBuffer>> {
  const { name, flags, method, compressed, size, local } = entry;
  if (flags & 1) throw new ZipError(`${name}: zip có mật khẩu`);
  if (size > MAX_ZIP_ENTRY_BYTES || compressed === 0xffffffff) throw new ZipError(`${name}: file quá lớn`);
  if (local + 30 > bytes.length || view.getUint32(local, true) !== LOCAL) throw new ZipError(`${name}: zip hỏng`);
  const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
  if (start + compressed > bytes.length) throw new ZipError(`${name}: zip bị cắt cụt`);
  const data = new Uint8Array(bytes.subarray(start, start + compressed));
  if (method === 0) return data;
  if (method !== 8) throw new ZipError(`${name}: cách nén ${method} chưa hỗ trợ`);
  return inflate(name, data, size);
}

/** Giải nén deflate, dừng ngay khi ra quá `size` byte (zip ghi cỡ sai để ngốn RAM). */
async function inflate(name: string, data: Uint8Array<ArrayBuffer>, size: number): Promise<Uint8Array<ArrayBuffer>> {
  const reader = new Blob([data]).stream().pipeThrough(new DecompressionStream("deflate-raw")).getReader();
  const out = new Uint8Array(size);
  let length = 0;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (length + value.length > size) {
        await reader.cancel();
        throw new ZipError(`${name}: giải nén ra lớn hơn mục lục ghi`);
      }
      out.set(value, length);
      length += value.length;
    }
  } catch (error) {
    if (error instanceof ZipError) throw error;
    throw new ZipError(`${name}: dữ liệu nén hỏng`);
  }
  if (length !== size) throw new ZipError(`${name}: giải nén ra thiếu dữ liệu`);
  return out;
}

const SHEET = /\.(webp|png)$/i;

/** Trong danh sách file (zip, thư mục), `pet.json` nằm nông nhất (gần gốc nhất). */
export function findPetJson(names: readonly string[]): string | undefined {
  const depth = (name: string) => name.split("/").length;
  return names
    .filter((name) => name.split("/").pop()?.toLowerCase() === "pet.json")
    .sort((a, b) => depth(a) - depth(b) || a.localeCompare(b))[0];
}

/**
 * Spritesheet của pet: `spritesheetPath` của pet.json (tính từ thư mục chứa pet.json) nếu có, không thì ảnh WebP/PNG
 * cùng thư mục với pet.json, rồi ảnh WebP/PNG nằm nông nhất.
 */
export function findSheet(names: readonly string[], petJson?: string, spritesheetPath?: string): string | undefined {
  const dir = petJson ? petJson.slice(0, petJson.lastIndexOf("/") + 1) : "";
  const lower = (name: string) => name.toLowerCase();
  if (spritesheetPath) {
    const wanted = lower(dir + spritesheetPath.replaceAll("\\", "/").replace(/^\.\//, ""));
    const found = names.find((name) => lower(name) === wanted);
    if (found) return found;
  }
  const images = names.filter((name) => SHEET.test(name));
  const depth = (name: string) => name.split("/").length;
  const near = images.filter((name) => name.startsWith(dir) && !name.slice(dir.length).includes("/"));
  return (near.length ? near : images).sort((a, b) => depth(a) - depth(b) || a.localeCompare(b))[0];
}
