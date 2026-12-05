/**
 * Đổi pet định dạng Codex (Petdex: `pet.json` + spritesheet lưới 8 cột, ô 192×208) thành sprite pack TinyWorld. Chỉ
 * dùng ảnh có sẵn của nguồn: chọn frame cho từng trạng thái, làm sạch, chỉnh cỡ, lật, xoay và thêm chuyển động bằng
 * code, không vẽ thêm gì. Xem assets/pet-imports/README.md.
 *
 * Dùng chung cho `scripts/import-pet.mjs` (pet đóng gói sẵn, đổi cỡ bằng sharp) và cửa sổ Nhập pet (đổi cỡ bằng
 * `resample`), nên chỉ import kiểu: script nạp file này bằng cách dịch TS sang JS.
 */
import type { AnimationName } from "./sprite";

/** Ảnh RGBA 8 bit, màu chưa nhân alpha. */
export interface PetImage {
  width: number;
  height: number;
  pixels: Uint8Array;
}

/** Khung bao (tính cả hai mép) của phần ảnh đủ đặc. */
export interface PixelBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
}

/** Khung giống pack vẽ sẵn: 192×192, chân ở y=179, hiện 96 CSS px ở cỡ 100%. */
export const PET_FRAME = 192;
export const PET_BASELINE = 179;
const MAX_WIDTH = PET_FRAME - 6;
const MAX_HEIGHT = PET_BASELINE - 2;
/** Chiều cao dáng đứng mặc định trong khung 192 (pet cao khoảng 66 px ở cỡ 100%). */
export const DEFAULT_PET_HEIGHT = 132;
/** Pet nhập cao trong khoảng này (khung 192). */
export const PET_HEIGHT_RANGE = { min: 80, max: 170 } as const;
const SOLID = 128;

/**
 * Sheet pet Codex: lưới 8 cột, ô 192×208, các hàng theo thứ tự `SHEET_ROWS`. Bản v2 thêm hai hàng cuối, không dùng.
 */
export const PET_SHEET = { columns: 8, cell: { width: 192, height: 208 } } as const;
export const SHEET_ROWS = [
  "idle",
  "running-right",
  "running-left",
  "waving",
  "jumping",
  "failed",
  "waiting",
  "running",
  "review",
] as const;
export type SheetRowName = (typeof SHEET_ROWS)[number];
/** Frame của từng hàng sheet, theo tên hàng. */
export type SheetRows = Record<string, PetImage[]>;

export type MotionName = "swing" | "tilt" | "breathe";

/** Chỗ lấy frame mặc định của một trạng thái. */
export interface StateSource {
  row: SheetRowName;
  /** Pha của cú nhảy trong hàng `jumping` (`jumpPhases`). */
  pick?: "air" | "jump" | "land";
  motion?: MotionName;
}

export interface ImportState {
  name: AnimationName;
  fps: number;
  loop?: boolean;
  /** Đủ fps để chạy hết frame trong chừng này giây. */
  within?: number;
  /** Lấy đúng chừng này frame đầu. */
  count?: number;
  from: StateSource;
}

/**
 * 12 trạng thái của engine theo thứ tự hàng trong atlas, và chỗ lấy frame khi không chọn khác (`pick`). Nguồn không có
 * dáng leo, ngủ, choáng, rơi hay bị xách riêng, nên mặc định lấy dáng gần nhất.
 */
export const IMPORT_STATES: readonly ImportState[] = [
  { name: "idle", fps: 6, from: { row: "idle" } },
  { name: "walk", fps: 10, from: { row: "running-right" } },
  { name: "run", fps: 16, from: { row: "running-right" } },
  { name: "sleep", fps: 3, from: { row: "waiting" } },
  // react chạy trong 0,5 giây (state của engine), nên fps đủ để hết frame trong khoảng đó.
  { name: "react", fps: 8, loop: false, within: 0.5, from: { row: "waving" } },
  // Frame bay của cú nhảy, code cho chao nghiêng (rơi) hoặc đung đưa quanh đỉnh đầu (bị xách), xem `MOTIONS`.
  { name: "fall", fps: 8, from: { row: "jumping", pick: "air", motion: "tilt" } },
  { name: "dragged", fps: 6, from: { row: "jumping", pick: "air", motion: "swing" } },
  // land chạy trong 0,25 giây (`LAND_TIME` của engine): mặc định 4 frame ở 16 fps, chọn nhiều hơn thì fps tăng theo.
  { name: "land", fps: 16, loop: false, within: 0.25, count: 4, from: { row: "jumping", pick: "land" } },
  // Engine chỉ hiện frame đầu của dizzy (tự thêm lảo đảo và sao).
  { name: "dizzy", fps: 1, count: 1, from: { row: "failed" } },
  // Leo: dáng giơ tay về phía tường; app áp mép phải của frame vào cạnh cửa sổ.
  { name: "climb", fps: 8, from: { row: "waving" } },
  { name: "perch", fps: 4, from: { row: "idle" } },
  // Engine chọn frame jump theo 4 pha (`JUMP_PHASES`), fps không dùng tới.
  { name: "jump", fps: 10, loop: false, count: 4, from: { row: "jumping", pick: "jump" } },
];

/**
 * Bốn frame của `jump`, theo thứ tự engine hiện (`Pet::pose` trong native/src/sim/pet.rs): ngồi thụp lấy đà, bay (suốt
 * lúc ở trên không), chạm đất, đứng dậy. Chọn lại thì phải đủ đúng 4 frame và không thêm chuyển động.
 */
export const JUMP_PHASES = ["crouch", "air", "touchdown", "stand"] as const;
export type JumpPhaseName = (typeof JUMP_PHASES)[number];

/** Trạng thái nguồn không có dáng riêng: lấy mặc định thì nên soát lại và chọn frame hợp hơn. */
export const REVIEW_STATES: readonly AnimationName[] = ["sleep", "dizzy", "climb", "fall", "dragged"];

interface MotionStep {
  angle?: number;
  sx?: number;
  sy?: number;
  pivot: { x: number; y: number };
}

/**
 * Chuyển động code thêm vào frame gốc (chọn bằng `motion` trong `pick`), không vẽ lại gì: mỗi frame ra là một frame
 * đã chọn (lần lượt quay vòng) xoay hoặc co giãn quanh một điểm chung của cả nhóm. `t` chạy từ 0 tới trước 1.
 */
export const MOTIONS: Record<MotionName, { frames: number; fps: number; at: (box: PixelBox, t: number) => MotionStep }> = {
  // Bị xách: đung đưa như con lắc quanh đỉnh đầu, chỗ bị nắm.
  swing: {
    frames: 8,
    fps: 10,
    at: (box, t) => ({ angle: 7 * Math.sin(2 * Math.PI * t), pivot: { x: box.left + box.width / 2, y: box.top } }),
  },
  // Rơi: chao nghiêng qua lại quanh giữa thân.
  tilt: {
    frames: 8,
    fps: 10,
    at: (box, t) => ({
      angle: 9 * Math.sin(2 * Math.PI * t),
      pivot: { x: box.left + box.width / 2, y: box.top + box.height / 2 },
    }),
  },
  // Ngủ: thở chậm, thân hạ thấp và bè ra chút rồi về, chân giữ trên đất.
  breathe: {
    frames: 6,
    fps: 3,
    at: (box, t) => {
      const depth = (1 - Math.cos(2 * Math.PI * t)) / 2;
      return { sx: 1 + 0.012 * depth, sy: 1 - 0.03 * depth, pivot: { x: box.left + box.width / 2, y: box.bottom + 1 } };
    },
  },
};

/** Cách chọn frame cho một trạng thái (`pick` trong import.json). */
export interface StatePick {
  /** Hàng lấy frame; chỉ có `row` thì lấy cả hàng. */
  row?: string;
  /** Số thứ tự frame trong `row`, hoặc "hàng:số", thêm ":flip" để lật ngang. */
  frames?: (number | string)[];
  /** Chuyển động code thêm vào; `false` tắt chuyển động mặc định của trạng thái. */
  motion?: MotionName | false;
  /** Xoay cả nhóm frame một góc cố định quanh chân (độ, dương là theo chiều kim đồng hồ). */
  angle?: number;
  /**
   * Lật ngang cả trạng thái (`true`) hay giữ như ảnh gốc (`false`). Không ghi thì tự lật khi các frame nhìn ngược phía
   * với frame đi (`directionScore`), trừ đi và leo.
   */
  flip?: boolean;
}

/** Hướng nhân vật nhìn trong ảnh gốc (`facing` của pet.json). */
export type PetFacing = "left" | "right";

/** Cách đổi một pet: phần của import.json không phải nguồn. */
export interface ImportSpec {
  /**
   * Hướng nhân vật nhìn trong frame đi (mặc định `right`). Có sheet vẽ cả hàng `running-right` lẫn `running-left`
   * nhìn sang trái (Aurelion Sol): đặt `left` để app lật ngược lại, không thì pet đi lùi. Frame giữ nguyên như ảnh gốc,
   * chỉ ghi vào pet.json.
   */
  facing?: PetFacing;
  /** Chiều cao dáng đứng trong khung 192 (`DEFAULT_PET_HEIGHT`). */
  height?: number;
  /** Hàng dùng để đo `height` khi `idle` của nguồn không phải dáng đứng. */
  measure?: string;
  /** Phóng hay thu những hàng vẽ khác cỡ: một số cho cả hàng, hoặc mảng theo từng frame. */
  sizes?: Record<string, number | number[]>;
  pick?: Partial<Record<AnimationName, StatePick>>;
}

/** Nguồn của pet nhập: trang Petdex, hoặc file người dùng chọn (zip, thư mục pet). */
export type PetSource =
  | { type: "petdex"; slug: string; page: string; author: string; description?: string; image?: string }
  | { type: "file"; file: string; author?: string; description?: string };

/** `import.json` của pet nhập trong app (desktop/backend/src/user_pets.rs): tên, nguồn và cách đổi. */
export interface PetImportInfo extends ImportSpec {
  name: string;
  source: PetSource;
}

export type PetImportErrorCode =
  | "sheetSize"
  | "noRow"
  | "noFrame"
  | "badRef"
  | "badMotion"
  | "emptyFrame"
  | "jumpFrames";

/** Lỗi lúc đổi pet; `code` để giao diện dịch câu báo lỗi, `message` cho người chạy script. */
export class PetImportError extends Error {
  readonly code: PetImportErrorCode;
  readonly params: Record<string, string | number>;

  constructor(code: PetImportErrorCode, message: string, params: Record<string, string | number> = {}) {
    super(message);
    this.name = "PetImportError";
    this.code = code;
    this.params = params;
  }
}

/** Đổi cỡ ảnh theo hệ số (script: sharp lanczos3; app: `resample`). */
export type ScaleImage = (image: PetImage, factor: number) => PetImage | Promise<PetImage>;

const median = (values: number[]): number => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

function copyPixel(from: Uint8Array, at: number, to: Uint8Array, into: number): void {
  to[into] = from[at];
  to[into + 1] = from[at + 1];
  to[into + 2] = from[at + 2];
  to[into + 3] = from[at + 3];
}

export function emptyImage(width: number, height: number): PetImage {
  return { width, height, pixels: new Uint8Array(width * height * 4) };
}

export function cropImage(image: PetImage, left: number, top: number, width: number, height: number): PetImage {
  const out = emptyImage(width, height);
  for (let y = 0; y < height; y++) {
    const from = ((top + y) * image.width + left) * 4;
    out.pixels.set(image.pixels.subarray(from, from + width * 4), y * width * 4);
  }
  return out;
}

/** Khung bao phần đặc (alpha ≥ `threshold`, mặc định 128: phần app coi là thân pet); ảnh trống thì `null`. */
export function solidBounds(image: PetImage, threshold = SOLID): PixelBox | null {
  let left = image.width;
  let top = image.height;
  let right = -1;
  let bottom = -1;
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      if (image.pixels[(y * image.width + x) * 4 + 3] < threshold) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
    }
  }
  return right < 0 ? null : { left, top, right, bottom, width: right - left + 1, height: bottom - top + 1 };
}

function boundsOrThrow(image: PetImage, threshold = SOLID): PixelBox {
  const box = solidBounds(image, threshold);
  if (!box) throw new PetImportError("emptyFrame", "frame trống sau khi làm sạch");
  return box;
}

export function solidPixels(image: PetImage): number {
  let count = 0;
  for (let p = 3; p < image.pixels.length; p += 4) if (image.pixels[p] >= SOLID) count++;
  return count;
}

// --- Nguồn ---------------------------------------------------------------------------------------------------

/** Sheet có đúng cỡ của định dạng pet Codex không (8 cột ô 192×208, ít nhất 9 hàng). */
export function isPetSheetSize(width: number, height: number): boolean {
  const { columns, cell } = PET_SHEET;
  return width === columns * cell.width && height >= SHEET_ROWS.length * cell.height;
}

/** Sheet pet thành các hàng frame. Số frame của một hàng là số ô có hình liền nhau từ bên trái. */
export function sheetRows(sheet: PetImage): SheetRows {
  const { columns, cell } = PET_SHEET;
  if (!isPetSheetSize(sheet.width, sheet.height)) {
    throw new PetImportError(
      "sheetSize",
      `sheet pet phải rộng ${columns * cell.width}px (8 cột ô ${cell.width}×${cell.height}) và có ít nhất ${SHEET_ROWS.length} hàng; nhận ${sheet.width}×${sheet.height}`,
      { width: sheet.width, height: sheet.height },
    );
  }
  const rows: SheetRows = {};
  SHEET_ROWS.forEach((name, row) => {
    const frames: PetImage[] = [];
    for (let col = 0; col < columns; col++) {
      const frame = cropImage(sheet, col * cell.width, row * cell.height, cell.width, cell.height);
      if (!solidBounds(frame) || solidPixels(frame) < 200) break;
      frames.push(frame);
    }
    // Có sheet vẽ lẫn vài frame chỉ bằng nửa cỡ (Charmander): bỏ frame thấp dưới 60% trung vị của hàng, không thì pet
    // lúc to lúc nhỏ. Ngồi thụp trong `jumping` vẫn trên 70%, không bị bỏ.
    const heights = frames.map((frame) => boundsOrThrow(frame).height);
    const tallest = median(heights);
    rows[name] = frames.filter((_, i) => heights[i] >= tallest * 0.6);
  });
  return rows;
}

/**
 * Sheet tách nền chưa sạch (Snorlax) để lại chấm xám lấm tấm quanh viền và dưới chân: đi theo pet là thấy bẩn, chấm
 * dưới chân còn làm lệch vạch chân. Chấm rác chỉ có vài pixel đặc (đo trên 8 pet đầu: tối đa 12 ở ô 192×208), còn
 * phần vẽ thật đứng rời thân như bong bóng ngủ, đốm lấp lánh, vệt run có từ 37 pixel đặc trở lên. Bỏ mọi mảng rời
 * (nối 8 hướng qua pixel alpha ≥ 32) có dưới `MIN_PART` pixel đặc, và pixel gần trong suốt không sát phần giữ lại.
 */
const MIN_PART = 16 / (192 * 208);
const FAINT = 32;
export function cleanFrame(image: PetImage): PetImage {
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
      const p = part[k];
      const x = p % width;
      const y = (p - x) / width;
      if (pixels[p * 4 + 3] >= SOLID) solid++;
      for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
          const nx = x + dx;
          const ny = y + dy;
          const q = ny * width + nx;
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
      const x = p % width;
      const y = (p - x) / width;
      for (let dy = -1; dy <= 1 && !kept; dy++) {
        for (let dx = -1; dx <= 1 && !kept; dx++) {
          const nx = x + dx;
          const ny = y + dy;
          kept = nx >= 0 && ny >= 0 && nx < width && ny < height && keep[ny * width + nx] === 1;
        }
      }
    }
    if (kept) copyPixel(pixels, p * 4, out.pixels, p * 4);
  }
  return out;
}

/** Làm sạch mọi frame của các hàng (`cleanFrame`). */
export function cleanRows(rows: SheetRows): SheetRows {
  return Object.fromEntries(Object.entries(rows).map(([name, frames]) => [name, frames.map(cleanFrame)]));
}

/**
 * Có sheet vẽ vài hàng to hay nhỏ hơn dáng đứng (Duo: mắt ở hàng `jumping` chỉ bằng 0,86 lần để cánh giơ lên vẫn vừa
 * ô; Usagi: hàng `idle` to hơn các hàng khác 15%), nên pet đổi cỡ khi đổi trạng thái. `sizes` phóng hay thu các hàng
 * đó cho bằng: một số cho cả hàng, hoặc mảng theo từng frame. Frame đổi cỡ quanh điểm giữa đáy ô; mọi frame đặt vào
 * chung một khung để độ lệch giữa các frame (kể cả khác hàng) vẫn đúng.
 */
export async function resizeRows(
  rows: SheetRows,
  sizes: ImportSpec["sizes"],
  scale: ScaleImage,
): Promise<SheetRows> {
  if (!sizes || Object.keys(sizes).length === 0) return rows;
  const factorOf = (row: string, i: number): number => {
    const size = sizes[row];
    return Array.isArray(size) ? (size[i] ?? 1) : (size ?? 1);
  };
  for (const row of Object.keys(sizes)) {
    if (!rows[row]) throw new PetImportError("noRow", `sizes: nguồn không có hàng ${row}`, { row });
  }
  const most = Math.max(1, ...Object.keys(sizes).flatMap((row) => rows[row].map((_, i) => factorOf(row, i))));
  const { width, height } = PET_SHEET.cell;
  const canvas = { width: Math.ceil(width * most), height: Math.ceil(height * most) };
  const out: SheetRows = {};
  for (const [row, frames] of Object.entries(rows)) {
    out[row] = await Promise.all(
      frames.map(async (frame, i) => {
        const factor = factorOf(row, i);
        const scaled = await scaleBy(scale, frame, factor);
        return paste(
          scaled,
          emptyImage(canvas.width, canvas.height),
          Math.round(canvas.width / 2 - (width * factor) / 2),
          canvas.height - scaled.height,
        );
      }),
    );
  }
  return out;
}

/** Hệ số 1 thì giữ nguyên ảnh, khỏi lấy mẫu lại. */
async function scaleBy(scale: ScaleImage, image: PetImage, factor: number): Promise<PetImage> {
  return Math.abs(factor - 1) < 1e-6 ? image : scale(image, factor);
}

/**
 * Ước cỡ vẽ của từng hàng so với hàng đo cỡ, theo căn bậc hai tỉ lệ diện tích thân (trung vị của hàng). Chỉ là gợi ý
 * để soát: dáng dang tay hay nằm cũng làm diện tích khác đi. Bỏ hàng `failed` (nhiều dáng nằm, gục).
 */
export function sizeHints(rows: SheetRows, measure: string, sizes: ImportSpec["sizes"] = {}): [string, number][] {
  if (!rows[measure]?.length) return [];
  const base = median(rows[measure].map(solidPixels));
  return SHEET_ROWS.filter((row) => row !== "failed" && row !== measure && rows[row]?.length && !(row in sizes))
    .map((row): [string, number] => [row, Math.sqrt(median(rows[row].map(solidPixels)) / base)])
    .filter(([, ratio]) => Math.abs(ratio - 1) > 0.12);
}

// --- Chọn frame ----------------------------------------------------------------------------------------------

export interface JumpPhases {
  crouch: number;
  air: number;
  touchdown: number;
  stand: number;
}

/**
 * Pha của cú nhảy trong hàng `jumping`: bay là frame có chân cao nhất trong ô; ngồi thụp và chạm đất là frame thấp
 * nhất trước và sau đó; đứng dậy là frame cuối. `land` là đoạn từ lúc chạm đất tới lúc đứng, lấy đủ 4 frame.
 */
export function jumpPhases(frames: PetImage[]): JumpPhases {
  const boxes = frames.map((image) => boundsOrThrow(image));
  const n = frames.length;
  let air = 0;
  boxes.forEach((box, i) => {
    if (box.bottom < boxes[air].bottom) air = i;
  });
  if (air === 0 || air === n - 1) {
    const at = (t: number) => Math.min(n - 1, Math.round(t * (n - 1)));
    return { crouch: 0, air: at(1 / 3), touchdown: at(2 / 3), stand: n - 1 };
  }
  const lowest = (from: number, to: number) => {
    let best = from;
    for (let i = from; i < to; i++) if (boxes[i].height < boxes[best].height) best = i;
    return best;
  };
  const touchdown = air + 1 < n - 1 ? lowest(air + 1, n - 1) : n - 1;
  return { crouch: lowest(0, air), air, touchdown, stand: n - 1 };
}

/** Một frame trong `frames`: hàng, số thứ tự và có lật không. */
export interface FrameRef {
  row: string;
  index: number;
  flip: boolean;
}

/** Đọc một phần tử của `StatePick.frames`: số thứ tự trong `row`, hoặc "hàng:số", thêm ":flip" để lật ngang. */
export function parseFrameRef(ref: number | string, row: string): FrameRef | null {
  if (typeof ref === "number") return Number.isInteger(ref) && ref >= 0 ? { row, index: ref, flip: false } : null;
  const [name, index, flag, ...rest] = ref.split(":");
  const at = Number(index);
  if (rest.length || !name || !Number.isInteger(at) || at < 0 || (flag !== undefined && flag !== "flip")) return null;
  return { row: name, index: at, flip: flag === "flip" };
}

/** Ngược của `parseFrameRef`: luôn ghi "hàng:số[:flip]". */
export function formatFrameRef(ref: FrameRef): string {
  return `${ref.row}:${ref.index}${ref.flip ? ":flip" : ""}`;
}

function frameAt(ref: number | string, rows: SheetRows, rowName: string, state: ImportState): PetImage {
  const parsed = parseFrameRef(ref, rowName);
  if (!parsed) {
    throw new PetImportError("badRef", `${state.name}: "${ref}" phải là số hoặc "hàng:số", chỉ thêm được ":flip"`, {
      state: state.name,
      ref: String(ref),
    });
  }
  const frame = rows[parsed.row]?.[parsed.index];
  if (!frame) {
    throw new PetImportError("noFrame", `${state.name}: không có frame ${parsed.index} trong ${parsed.row}`, {
      state: state.name,
      row: parsed.row,
      index: parsed.index,
    });
  }
  return parsed.flip ? mirror(frame) : frame;
}

/** Các frame lấy cho một trạng thái theo mặc định hoặc theo `override`, chưa thêm chuyển động. */
export function defaultRefs(state: ImportState, rows: SheetRows): FrameRef[] {
  const row = state.from.row;
  const frames = rows[row];
  if (!frames?.length) return [];
  const indices = (() => {
    if (!state.from.pick) return frames.slice(0, state.count ?? frames.length).map((_, i) => i);
    const phases = jumpPhases(frames);
    if (state.from.pick === "air") return [phases.air];
    if (state.from.pick === "jump") return [phases.crouch, phases.air, phases.touchdown, phases.stand];
    const tail = frames.length - phases.touchdown;
    return Array.from({ length: 4 }, (_, i) => phases.touchdown + Math.min(tail - 1, Math.round((i * (tail - 1)) / 3)));
  })();
  return indices.map((index) => ({ row, index, flip: false }));
}

export function pickFrames(state: ImportState, rows: SheetRows, override?: StatePick): PetImage[] {
  const rowName = override?.row ?? state.from.row;
  if (override?.frames) return override.frames.map((ref) => frameAt(ref, rows, rowName, state));
  const frames = rows[rowName];
  if (!frames?.length) {
    throw new PetImportError("noRow", `nguồn không có hàng ${rowName} cho ${state.name}`, {
      state: state.name,
      row: rowName,
    });
  }
  // Chọn lại hàng mà không chọn frame thì lấy cả hàng (như mặc định không có pha nhảy).
  if (override?.row && override.row !== state.from.row) return state.count ? frames.slice(0, state.count) : frames;
  return defaultRefs(state, rows).map((ref) => frames[ref.index]);
}

// --- Biến đổi frame ------------------------------------------------------------------------------------------

/** Đặt `image` vào ảnh `canvas` (cỡ khác) ở vị trí `left`, `top`; phần ra ngoài bị cắt. */
export function paste(image: PetImage, canvas: PetImage, left: number, top: number): PetImage {
  for (let y = 0; y < image.height; y++) {
    const ty = y + top;
    if (ty < 0 || ty >= canvas.height) continue;
    for (let x = 0; x < image.width; x++) {
      const tx = x + left;
      if (tx >= 0 && tx < canvas.width) copyPixel(image.pixels, (y * image.width + x) * 4, canvas.pixels, (ty * canvas.width + tx) * 4);
    }
  }
  return canvas;
}

export function mirror(image: PetImage): PetImage {
  const out = emptyImage(image.width, image.height);
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      copyPixel(image.pixels, (y * image.width + x) * 4, out.pixels, (y * image.width + image.width - 1 - x) * 4);
    }
  }
  return out;
}

/**
 * Xoay `angle` độ (dương: theo chiều kim đồng hồ trên màn hình) và co giãn `sx`, `sy` quanh `pivot`, lấy mẫu song
 * tuyến trên màu đã nhân alpha (viền không bị quầng tối). Ảnh ra thêm `pad` pixel mỗi bên để không mất góc nào; các
 * frame của một trạng thái dùng chung `pad` và `pivot` nên độ lệch giữa chúng vẫn đúng.
 */
export function transform(image: PetImage, { angle = 0, sx = 1, sy = 1, pivot }: MotionStep, pad: number): PetImage {
  const width = image.width + pad * 2;
  const height = image.height + pad * 2;
  const out = emptyImage(width, height);
  // Điểm lấy mẫu mà cả bốn điểm ảnh quanh nó nằm ngoài khung có hình thì ra trong suốt: bỏ qua luôn.
  const box = solidBounds(image, 1);
  if (!box) return out;
  const cos = Math.cos((angle * Math.PI) / 180);
  const sin = Math.sin((angle * Math.PI) / 180);
  const sum = new Float64Array(4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const dx = x + 0.5 - pad - pivot.x;
      const dy = y + 0.5 - pad - pivot.y;
      const u = (cos * dx + sin * dy) / sx + pivot.x - 0.5;
      const v = (-sin * dx + cos * dy) / sy + pivot.y - 0.5;
      if (u < box.left - 1 || u >= box.right + 1 || v < box.top - 1 || v >= box.bottom + 1) continue;
      const x0 = Math.floor(u);
      const y0 = Math.floor(v);
      const fx = u - x0;
      const fy = v - y0;
      sum.fill(0);
      tap(image, x0, y0, (1 - fx) * (1 - fy), sum);
      tap(image, x0 + 1, y0, fx * (1 - fy), sum);
      tap(image, x0, y0 + 1, (1 - fx) * fy, sum);
      tap(image, x0 + 1, y0 + 1, fx * fy, sum);
      const alpha = sum[3];
      if (alpha < 0.5) continue;
      const to = (y * width + x) * 4;
      for (let c = 0; c < 3; c++) out.pixels[to + c] = Math.round(sum[c] / alpha);
      out.pixels[to + 3] = Math.min(255, Math.round(alpha));
    }
  }
  return out;
}

/** Cộng điểm ảnh (`x`, `y`) với trọng số `weight` vào `sum` (màu nhân alpha, rồi alpha) cho `transform`. */
function tap(image: PetImage, x: number, y: number, weight: number, sum: Float64Array): void {
  if (x < 0 || y < 0 || x >= image.width || y >= image.height) return;
  const at = (y * image.width + x) * 4;
  const a = image.pixels[at + 3] * weight;
  if (!a) return;
  sum[3] += a;
  sum[0] += image.pixels[at] * a;
  sum[1] += image.pixels[at + 1] * a;
  sum[2] += image.pixels[at + 2] * a;
}

/** Khung bao phần đặc chung của cả nhóm frame. */
function groupBox(frames: PetImage[]): PixelBox {
  const boxes = frames.map((frame) => boundsOrThrow(frame));
  const left = Math.min(...boxes.map((b) => b.left));
  const top = Math.min(...boxes.map((b) => b.top));
  const right = Math.max(...boxes.map((b) => b.right));
  const bottom = Math.max(...boxes.map((b) => b.bottom));
  return { left, top, right, bottom, width: right - left + 1, height: bottom - top + 1 };
}

/** Lề đủ để xoay hay giãn không mất góc. */
const padFor = (frames: PetImage[]) => Math.ceil(Math.max(frames[0].width, frames[0].height) * 0.35);

/** Các frame đã chọn thành chuyển động `name` của `MOTIONS`, quanh khung bao chung của cả nhóm. */
export function animate(frames: PetImage[], name: MotionName): PetImage[] {
  const motion = MOTIONS[name];
  if (!motion) throw new PetImportError("badMotion", `không có chuyển động "${name}" (${Object.keys(MOTIONS).join(", ")})`, { motion: name });
  const box = groupBox(frames);
  const pad = padFor(frames);
  return Array.from({ length: motion.frames }, (_, i) =>
    transform(frames[i % frames.length], motion.at(box, i / motion.frames), pad),
  );
}

/** Xoay cả nhóm một góc cố định quanh giữa chân (`angle` trong `pick`). */
export function lean(frames: PetImage[], angle: number): PetImage[] {
  const box = groupBox(frames);
  const pad = padFor(frames);
  return frames.map((frame) => transform(frame, { angle, pivot: { x: box.left + box.width / 2, y: box.bottom + 1 } }, pad));
}

/**
 * Đặt các frame của một trạng thái vào khung 192: chân (pixel đặc thấp nhất) ở y=179, cả nhóm frame canh giữa theo
 * chiều ngang nhưng giữ độ lệch giữa các frame (dáng đi không bị giật qua lại). Alpha gần 0 bị bỏ, dưới chân xoá sạch.
 */
export function place(images: PetImage[]): PetImage[] {
  const boxes = images.map((image) => boundsOrThrow(image));
  const left = Math.min(...boxes.map((b) => b.left));
  const right = Math.max(...boxes.map((b) => b.right));
  const dx = Math.round((PET_FRAME - (right - left + 1)) / 2) - left;
  return images.map((image, i) => {
    const frame = emptyImage(PET_FRAME, PET_FRAME);
    const dy = PET_BASELINE - boxes[i].bottom;
    for (let y = 0; y < image.height; y++) {
      const ty = y + dy;
      if (ty < 0 || ty > PET_BASELINE + 1) continue;
      for (let x = 0; x < image.width; x++) {
        const tx = x + dx;
        const from = (y * image.width + x) * 4;
        if (tx < 0 || tx >= PET_FRAME || image.pixels[from + 3] < 8) continue;
        copyPixel(image.pixels, from, frame.pixels, (ty * PET_FRAME + tx) * 4);
      }
    }
    return frame;
  });
}

// --- Hướng ---------------------------------------------------------------------------------------------------

/**
 * App lật cả pack theo hướng đi, nên mọi trạng thái phải nhìn cùng phía với frame đi. Sheet ngoài hay vẽ các hàng khác
 * nhìn ngược (Boba, Momonga: đuôi bên phải ở mọi hàng trừ hàng chạy), làm pet đi sang phải rồi dừng lại thì quay đầu.
 * Để so, mỗi frame thành một lưới `DIRECTION_GRID`² ô phủ khung bao phần đặc, mỗi ô giữ màu trung bình (nhân alpha) và
 * độ đặc: khác cỡ, khác dáng vẫn so được, còn đuôi, mặt, vật cầm tay lệch bên nào thì lưới lệch bên đó.
 */
const DIRECTION_GRID = 24;
/**
 * Lệch về phía ngược frame đi quá chừng này thì tự lật (`directionScore`). Đo trên 8 pet đầu: hàng vẽ ngược của Boba
 * từ −0,23 tới −0,46, Momonga −0,13 tới −0,27; nhân vật nhìn thẳng chỉ trong ±0,06.
 */
export const FLIP_SCORE = 0.1;
/** Không tự lật: đi là chuẩn hướng; leo cần tay giơ về phía tường, không theo hướng thân (Momonga giơ tay bên đuôi). */
export const NO_AUTO_FLIP: readonly AnimationName[] = ["walk", "climb"];

function directionGrid(image: PetImage): Float64Array {
  const grid = new Float64Array(DIRECTION_GRID * DIRECTION_GRID * 4);
  const box = solidBounds(image);
  if (!box) return grid;
  const count = new Float64Array(DIRECTION_GRID * DIRECTION_GRID);
  for (let y = box.top; y <= box.bottom; y++) {
    const gy = Math.min(DIRECTION_GRID - 1, Math.floor(((y - box.top) / box.height) * DIRECTION_GRID));
    for (let x = box.left; x <= box.right; x++) {
      const gx = Math.min(DIRECTION_GRID - 1, Math.floor(((x - box.left) / box.width) * DIRECTION_GRID));
      const cell = gy * DIRECTION_GRID + gx;
      const at = (y * image.width + x) * 4;
      const alpha = image.pixels[at + 3] / 255;
      grid[cell * 4] += image.pixels[at] * alpha;
      grid[cell * 4 + 1] += image.pixels[at + 1] * alpha;
      grid[cell * 4 + 2] += image.pixels[at + 2] * alpha;
      grid[cell * 4 + 3] += 255 * alpha;
      count[cell]++;
    }
  }
  for (let cell = 0; cell < count.length; cell++) {
    for (let c = 0; c < 4; c++) grid[cell * 4 + c] /= Math.max(1, count[cell]);
  }
  return grid;
}

function mirrorGrid(grid: Float64Array): Float64Array {
  const out = new Float64Array(grid.length);
  for (let y = 0; y < DIRECTION_GRID; y++) {
    for (let x = 0; x < DIRECTION_GRID; x++) {
      const from = (y * DIRECTION_GRID + x) * 4;
      out.set(grid.subarray(from, from + 4), (y * DIRECTION_GRID + DIRECTION_GRID - 1 - x) * 4);
    }
  }
  return out;
}

function gridDistance(a: Float64Array, b: Float64Array): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += Math.abs(a[i] - b[i]);
  return sum;
}

/**
 * Các frame nhìn cùng phía với `reference` (frame đi) không: mỗi frame, và bản lật của nó, so với frame giống nhất trong
 * `reference`. Trả về trung bình của (khác biệt bản lật − khác biệt bản gốc) / tổng hai khác biệt: dương là cùng phía,
 * âm là ngược phía, gần 0 là nhìn thẳng (đối xứng) hay không giống frame nào.
 */
export function directionScore(frames: PetImage[], reference: PetImage[]): number {
  if (!frames.length || !reference.length) return 0;
  const refs = reference.map(directionGrid);
  const nearest = (grid: Float64Array) => Math.min(...refs.map((ref) => gridDistance(grid, ref)));
  let total = 0;
  for (const frame of frames) {
    const grid = directionGrid(frame);
    const same = nearest(grid);
    const flipped = nearest(mirrorGrid(grid));
    if (same + flipped > 0) total += (flipped - same) / (flipped + same);
  }
  return total / frames.length;
}

/** Frame đi (lật nếu `pick.walk.flip`), chưa thêm chuyển động: chuẩn hướng để tự lật các trạng thái khác. */
export function walkFrames(rows: SheetRows, spec: ImportSpec): PetImage[] {
  const walk = IMPORT_STATES.find((state) => state.name === "walk")!;
  const frames = pickFrames(walk, rows, spec.pick?.walk);
  return spec.pick?.walk?.flip ? frames.map(mirror) : frames;
}

// --- Dựng pack -----------------------------------------------------------------------------------------------

/** Frame cuối của một trạng thái, đã đặt vào khung 192. */
export interface BuiltState {
  name: AnimationName;
  fps: number;
  loop: boolean;
  frames: PetImage[];
  /** Cả trạng thái đã lật ngang so với ảnh gốc (tự lật hay theo `pick.flip`). */
  flipped: boolean;
}

/**
 * Frame cho cả 12 trạng thái từ các hàng đã làm sạch và chỉnh cỡ (`cleanRows`, `resizeRows`): chọn frame, thêm chuyển
 * động, thu về cỡ `height` rồi đặt chân ở y=179.
 */
export async function buildStates(spec: ImportSpec, rows: SheetRows, scale: ScaleImage): Promise<BuiltState[]> {
  const factor = measureFactor(spec, rows);
  const reference = walkFrames(rows, spec);
  const chosen = IMPORT_STATES.map((state) => chooseState(state, rows, spec.pick?.[state.name], reference));
  const scaleFactor = factor * packFit(chosen, factor);
  const states: BuiltState[] = [];
  for (const state of chosen) states.push(await placeState(state, scaleFactor, scale));
  return states;
}

/** Frame đã chọn cho một trạng thái, đã thêm chuyển động, chưa thu nhỏ (`chooseState`). */
export interface ChosenState {
  state: ImportState;
  frames: PetImage[];
  /** fps của chuyển động code thêm vào (nếu có). */
  fps?: number;
  /** Cả trạng thái đã lật ngang (`BuiltState.flipped`). */
  flipped: boolean;
}

/**
 * Hệ số thu nhỏ để dáng đứng cao `spec.height`: đo ở hàng `idle`, hoặc `measure` khi idle của nguồn không đứng (Snorlax
 * nằm ngủ).
 */
export function measureFactor(spec: ImportSpec, rows: SheetRows): number {
  const measure = spec.measure ?? "idle";
  if (!rows[measure]?.length) throw new PetImportError("noRow", `nguồn không có hàng ${measure} để đo cỡ`, { row: measure });
  return (spec.height ?? DEFAULT_PET_HEIGHT) / median(rows[measure].map((frame) => boundsOrThrow(frame).height));
}

/**
 * Chọn frame cho `state` (theo `override` hoặc mặc định), lật cả nhóm nếu cần, xoay nếu có `angle`, thêm chuyển động.
 * Có `reference` (frame đi, `walkFrames`) mà `override.flip` không ghi thì tự lật khi các frame nhìn ngược phía
 * (`directionScore`), trừ trạng thái trong `NO_AUTO_FLIP`. Lật cả nhóm chứ không lật lẻ từng frame, để đuôi không nhảy
 * bên giữa một animation.
 */
export function chooseState(
  state: ImportState,
  rows: SheetRows,
  override?: StatePick,
  reference?: PetImage[],
): ChosenState {
  const picked = pickFrames(state, rows, override);
  if (!picked.length) throw new PetImportError("noFrame", `${state.name}: chưa chọn frame nào`, { state: state.name });
  // Engine lấy frame jump theo pha, nên thiếu frame hay thêm chuyển động (ra nhiều frame hơn) là sai pha.
  if (state.name === "jump" && (picked.length !== JUMP_PHASES.length || override?.motion)) {
    throw new PetImportError("jumpFrames", `jump cần đúng ${JUMP_PHASES.length} frame (${JUMP_PHASES.join(", ")}), không thêm chuyển động`, {
      count: JUMP_PHASES.length,
    });
  }
  const flipped =
    override?.flip ??
    (reference !== undefined &&
      !NO_AUTO_FLIP.includes(state.name) &&
      directionScore(picked, reference) < -FLIP_SCORE);
  const oriented = flipped ? picked.map(mirror) : picked;
  const frames = override?.angle ? lean(oriented, override.angle) : oriented;
  // `motion: false` tắt chuyển động mặc định của trạng thái.
  const motion = override?.motion ?? state.from.motion;
  return motion
    ? { state, frames: animate(frames, motion), fps: MOTIONS[motion].fps, flipped }
    : { state, frames, flipped };
}

/**
 * Pose nào sau khi thu theo `factor` vẫn quá khung thì thu cả pack thêm (hệ số trả về ≤ 1), để pet giữ một cỡ ở mọi
 * trạng thái. Đo cả mép mờ (alpha ≥ 8, phần `place` còn giữ), không thì frame rộng nhất chạm mép khung.
 */
export function packFit(chosen: ChosenState[], factor: number): number {
  let fit = 1;
  for (const { frames } of chosen) {
    const boxes = frames.map((frame) => boundsOrThrow(frame, 8));
    const width = Math.max(...boxes.map((b) => b.right)) - Math.min(...boxes.map((b) => b.left)) + 1;
    const height = Math.max(...boxes.map((b) => b.height));
    fit = Math.min(fit, MAX_WIDTH / (width * factor), MAX_HEIGHT / (height * factor));
  }
  return fit;
}

/** Thu các frame của một trạng thái theo `scaleFactor` rồi đặt chân ở y=179 (`place`). */
export async function placeState(chosen: ChosenState, scaleFactor: number, scale: ScaleImage): Promise<BuiltState> {
  const { state, frames, fps: motionFps, flipped } = chosen;
  const placed = place(await Promise.all(frames.map((frame) => scaleBy(scale, frame, scaleFactor))));
  const base = motionFps ?? state.fps;
  const fps = state.within ? Math.max(base, Math.ceil(placed.length / state.within)) : base;
  return { name: state.name, fps, loop: state.loop ?? true, frames: placed, flipped };
}

/**
 * Dựng pack nhiều lần trên cùng một sheet (cửa sổ Nhập pet): giữ frame đã chọn và đã thu nhỏ của từng trạng thái, lần
 * sau chỉ làm lại trạng thái đổi cách chọn; đổi `sizes` thì làm lại hết. Kết quả giống `buildStates`.
 */
export class PetBuilder {
  /** Các hàng đã làm sạch (`cleanRows`). */
  readonly rows: SheetRows;
  private readonly scale: ScaleImage;
  private sizesKey: string | null = null;
  private resized: SheetRows;
  private chosen = new Map<string, ChosenState>();
  private placed = new Map<string, BuiltState>();

  constructor(rows: SheetRows, scale: ScaleImage) {
    this.rows = rows;
    this.resized = rows;
    this.scale = scale;
  }

  async build(spec: ImportSpec): Promise<BuiltState[]> {
    const sizesKey = JSON.stringify(spec.sizes ?? {});
    if (sizesKey !== this.sizesKey) {
      this.resized = await resizeRows(this.rows, spec.sizes, this.scale);
      this.sizesKey = sizesKey;
      this.chosen.clear();
      this.placed.clear();
    }
    const factor = measureFactor(spec, this.resized);
    // Tự lật theo frame đi, nên đổi cách chọn frame đi thì làm lại mọi trạng thái.
    const walk = JSON.stringify(spec.pick?.walk ?? null);
    const keys = IMPORT_STATES.map((state) => `${state.name}:${JSON.stringify(spec.pick?.[state.name] ?? null)}@${walk}`);
    let reference: PetImage[] | undefined;
    const chosen = IMPORT_STATES.map((state, i) => {
      const cached = this.chosen.get(keys[i]);
      if (cached) return cached;
      reference ??= walkFrames(this.resized, spec);
      const fresh = chooseState(state, this.resized, spec.pick?.[state.name], reference);
      this.chosen.set(keys[i], fresh);
      return fresh;
    });
    const scaleFactor = factor * packFit(chosen, factor);
    const states: BuiltState[] = [];
    const placedKeys = keys.map((key) => `${key}@${scaleFactor}`);
    for (const [i, state] of chosen.entries()) {
      let built = this.placed.get(placedKeys[i]);
      if (!built) {
        built = await placeState(state, scaleFactor, this.scale);
        this.placed.set(placedKeys[i], built);
      }
      states.push(built);
    }
    // Chỉ giữ kết quả của lần dựng này, để bộ nhớ không phình theo số lần đổi.
    for (const key of this.chosen.keys()) if (!keys.includes(key)) this.chosen.delete(key);
    for (const key of this.placed.keys()) if (!placedKeys.includes(key)) this.placed.delete(key);
    return states;
  }

  /** Gợi ý hàng vẽ khác cỡ (`sizeHints`) theo các hàng đã chỉnh cỡ của lần dựng gần nhất. */
  hints(spec: ImportSpec): [string, number][] {
    return sizeHints(this.resized, spec.measure ?? "idle", spec.sizes);
  }
}

export interface AtlasAnimation {
  image: string;
  row: number;
  frames: number;
  fps: number;
  loop: boolean;
}

export const ATLAS_FILE = "atlas.webp";

/**
 * Xếp mọi trạng thái vào một atlas, mỗi trạng thái một hàng. Trạng thái dùng đúng các frame của trạng thái trước (run
 * như walk) thì trỏ chung một hàng.
 */
export function packAtlas(states: BuiltState[]): { atlas: PetImage; animations: Record<string, AtlasAnimation> } {
  const same = (a: BuiltState, b: BuiltState) =>
    a.frames.length === b.frames.length && a.frames.every((frame, i) => equalPixels(frame.pixels, b.frames[i].pixels));
  const rowOf: number[] = [];
  const unique: number[] = [];
  states.forEach((state, i) => {
    const earlier = states.findIndex((other, j) => j < i && same(other, state));
    rowOf.push(earlier >= 0 ? rowOf[earlier] : unique.push(i) - 1);
  });
  const columns = Math.max(...states.map((s) => s.frames.length));
  const atlas = emptyImage(PET_FRAME * columns, PET_FRAME * unique.length);
  unique.forEach((index, row) => {
    states[index].frames.forEach((frame, col) => {
      for (let y = 0; y < PET_FRAME; y++) {
        atlas.pixels.set(
          frame.pixels.subarray(y * PET_FRAME * 4, (y + 1) * PET_FRAME * 4),
          ((row * PET_FRAME + y) * atlas.width + col * PET_FRAME) * 4,
        );
      }
    });
  });
  const animations: Record<string, AtlasAnimation> = {};
  states.forEach((state, i) => {
    animations[state.name] = { image: ATLAS_FILE, row: rowOf[i], frames: state.frames.length, fps: state.fps, loop: state.loop };
  });
  return { atlas, animations };
}

function equalPixels(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/** `pet.json` của pack nhập. `facing`: hướng nhân vật nhìn trong frame (`ImportSpec.facing`). */
export function petManifest(
  name: string,
  animations: Record<string, AtlasAnimation>,
  { mouthY, facing = "right" }: { mouthY?: number; facing?: PetFacing } = {},
) {
  return {
    name,
    frameWidth: PET_FRAME,
    frameHeight: PET_FRAME,
    scale: 0.5,
    pixelArt: false,
    facing,
    anchor: { x: PET_FRAME / 2, y: PET_BASELINE + 1 },
    ...(mouthY ? { mouthY } : {}),
    animations,
  };
}

// --- Lấy mẫu lại -------------------------------------------------------------------------------------------

const lanczos = (x: number): number => {
  if (x === 0) return 1;
  if (x <= -3 || x >= 3) return 0;
  const px = Math.PI * x;
  return (3 * Math.sin(px) * Math.sin(px / 3)) / (px * px);
};

/** Cột đầu và cuối có alpha > 0 của hàng `y`; hàng trong suốt thì [-1, -1]. */
function alphaSpan(pixels: Uint8Array, width: number, y: number): [number, number] {
  let first = -1;
  let last = -1;
  for (let x = 0; x < width; x++) {
    if (pixels[(y * width + x) * 4 + 3] === 0) continue;
    if (first < 0) first = x;
    last = x;
  }
  return [first, last];
}

/** Trọng số Lanczos3 cho mỗi ô ra theo một chiều; thu nhỏ thì nới rộng lõi theo hệ số. */
function weights(from: number, to: number): { start: number; values: Float64Array }[] {
  const ratio = from / to;
  const stretch = Math.max(1, ratio);
  const support = 3 * stretch;
  return Array.from({ length: to }, (_, i) => {
    const center = (i + 0.5) * ratio - 0.5;
    const start = Math.max(0, Math.floor(center - support) + 1);
    const end = Math.min(from - 1, Math.ceil(center + support) - 1);
    const values = new Float64Array(Math.max(0, end - start + 1));
    let sum = 0;
    for (let k = start; k <= end; k++) {
      const w = lanczos((k - center) / stretch);
      values[k - start] = w;
      sum += w;
    }
    if (sum !== 0) for (let k = 0; k < values.length; k++) values[k] /= sum;
    return { start, values };
  });
}

/**
 * Đổi cỡ ảnh theo `factor` bằng Lanczos3 trên màu đã nhân alpha (viền mờ không bị quầng tối), cỡ ra làm tròn như
 * script. Cho cửa sổ Nhập pet: không cần canvas nên chạy được cả trong test.
 */
export function resample(image: PetImage, factor: number): PetImage {
  const width = Math.max(1, Math.round(image.width * factor));
  const height = Math.max(1, Math.round(image.height * factor));
  const src = image.pixels;
  const premultiplied = new Float64Array(image.width * image.height * 4);
  for (let p = 0; p < image.width * image.height; p++) {
    const a = src[p * 4 + 3] / 255;
    premultiplied[p * 4] = src[p * 4] * a;
    premultiplied[p * 4 + 1] = src[p * 4 + 1] * a;
    premultiplied[p * 4 + 2] = src[p * 4 + 2] * a;
    premultiplied[p * 4 + 3] = src[p * 4 + 3];
  }
  // Theo chiều ngang trước, rồi chiều dọc. Chỉ tính trong khoảng có hình của từng hàng (pet chỉ chiếm một phần khung,
  // phần còn lại trong suốt nên ra 0).
  const across = weights(image.width, width);
  const middle = new Float64Array(width * image.height * 4);
  // Cột đầu, cuối có giá trị của từng hàng `middle` ([-1, -1] nếu cả hàng bằng 0).
  const middleSpan = new Int32Array(image.height * 2).fill(-1);
  for (let y = 0; y < image.height; y++) {
    const [first, last] = alphaSpan(src, image.width, y);
    if (first < 0) continue;
    let left = width;
    let right = -1;
    for (let x = 0; x < width; x++) {
      const { start, values } = across[x];
      if (start + values.length - 1 < first || start > last) continue;
      left = Math.min(left, x);
      right = Math.max(right, x);
    }
    middleSpan[y * 2] = left;
    middleSpan[y * 2 + 1] = right;
    for (let x = left; x <= right; x++) {
      const { start, values } = across[x];
      const at = (y * width + x) * 4;
      for (let k = 0; k < values.length; k++) {
        const from = (y * image.width + start + k) * 4;
        const w = values[k];
        middle[at] += premultiplied[from] * w;
        middle[at + 1] += premultiplied[from + 1] * w;
        middle[at + 2] += premultiplied[from + 2] * w;
        middle[at + 3] += premultiplied[from + 3] * w;
      }
    }
  }
  const down = weights(image.height, height);
  const out = emptyImage(width, height);
  const clamp = (value: number) => Math.min(255, Math.max(0, Math.round(value)));
  for (let y = 0; y < height; y++) {
    const { start, values } = down[y];
    let left = width;
    let right = -1;
    for (let k = 0; k < values.length; k++) {
      const row = start + k;
      if (middleSpan[row * 2] < 0) continue;
      left = Math.min(left, middleSpan[row * 2]);
      right = Math.max(right, middleSpan[row * 2 + 1]);
    }
    for (let x = left; x <= right; x++) {
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      for (let k = 0; k < values.length; k++) {
        const from = ((start + k) * width + x) * 4;
        const w = values[k];
        r += middle[from] * w;
        g += middle[from + 1] * w;
        b += middle[from + 2] * w;
        a += middle[from + 3] * w;
      }
      const alpha = clamp(a);
      if (alpha === 0) continue;
      const at = (y * width + x) * 4;
      const unmultiply = 255 / a;
      out.pixels[at] = clamp(r * unmultiply);
      out.pixels[at + 1] = clamp(g * unmultiply);
      out.pixels[at + 2] = clamp(b * unmultiply);
      out.pixels[at + 3] = alpha;
    }
  }
  return out;
}
