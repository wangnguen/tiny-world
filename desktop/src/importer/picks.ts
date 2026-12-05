// Đổi cách chọn frame (`ImportSpec`) theo thao tác trong màn chọn frame. Mọi hàm trả về spec mới, không sửa spec cũ.
import {
  IMPORT_STATES,
  NO_AUTO_FLIP,
  defaultRefs,
  formatFrameRef,
  parseFrameRef,
  type AnimationName,
  type FrameRef,
  type ImportSpec,
  type ImportState,
  type MotionName,
  type SheetRows,
  type StatePick,
} from "@tinyworld/core";

/** Tối đa chừng này frame cho một trạng thái (atlas rộng 8 ô, như hàng dài nhất của sheet). */
export const MAX_STATE_FRAMES = 8;

/**
 * Trạng thái chọn theo ô cố định thay vì danh sách tự do: nhảy có đúng 4 ô theo pha (`JUMP_PHASES`), bấm frame trong
 * ảnh gốc thì thay ô đang chọn (`withSlot`).
 */
export const SLOT_STATES: readonly AnimationName[] = ["jump"];

export function stateOf(name: AnimationName): ImportState {
  const state = IMPORT_STATES.find((s) => s.name === name);
  if (!state) throw new Error(`Không có trạng thái ${name}.`);
  return state;
}

/** Frame một trạng thái đang dùng: theo `pick` hoặc mặc định. Phần tử hỏng bị bỏ qua (lúc dựng sẽ báo lỗi). */
export function currentRefs(name: AnimationName, rows: SheetRows, pick?: StatePick): FrameRef[] {
  const state = stateOf(name);
  const row = pick?.row ?? state.from.row;
  if (pick?.frames) return pick.frames.flatMap((ref) => parseFrameRef(ref, row) ?? []);
  if (pick?.row && pick.row !== state.from.row) {
    const count = rows[row]?.length ?? 0;
    return Array.from({ length: state.count ? Math.min(state.count, count) : count }, (_, index) => ({
      row,
      index,
      flip: false,
    }));
  }
  return defaultRefs(state, rows);
}

/**
 * Lựa chọn hướng của `name`: `auto` (app tự lật nếu vẽ ngược phía với Đi), `keep` hay `flip`. Trạng thái không tự lật
 * (`NO_AUTO_FLIP`) không có `auto`.
 */
export function flipChoice(name: AnimationName, pick?: StatePick): "auto" | "keep" | "flip" {
  if (pick?.flip === true) return "flip";
  if (pick?.flip === false || NO_AUTO_FLIP.includes(name)) return "keep";
  return "auto";
}

/** Trạng thái đang dùng frame mặc định (chưa chọn frame hay hàng khác). */
export function usesDefault(pick?: StatePick): boolean {
  return !pick?.frames && !pick?.row;
}

/** Chuyển động đang dùng: theo `pick`, không thì mặc định của trạng thái; `null` là không có. */
export function currentMotion(name: AnimationName, pick?: StatePick): MotionName | null {
  if (pick?.motion === false) return null;
  return pick?.motion ?? stateOf(name).from.motion ?? null;
}

function withPick(spec: ImportSpec, name: AnimationName, pick: StatePick | undefined): ImportSpec {
  const next = { ...spec.pick };
  if (pick && Object.keys(pick).length > 0) next[name] = pick;
  else delete next[name];
  const { pick: _, ...rest } = spec;
  return Object.keys(next).length > 0 ? { ...rest, pick: next } : rest;
}

/** Đặt danh sách frame cho `name`; rỗng thì về mặc định (giữ chuyển động đã chọn). */
export function withRefs(spec: ImportSpec, name: AnimationName, refs: FrameRef[]): ImportSpec {
  const { row: _, frames: __, ...rest } = spec.pick?.[name] ?? {};
  if (refs.length === 0) return withPick(spec, name, rest);
  return withPick(spec, name, { ...rest, frames: refs.map(formatFrameRef) });
}

/**
 * Bấm một frame của ảnh gốc khi đang sửa `name`: đang dùng mặc định thì chọn lại từ frame này, không thì thêm vào cuối
 * (tối đa `MAX_STATE_FRAMES`). Trạng thái chỉ dùng một frame (choáng) thì thay frame đó. Trả về `null` khi đã đủ frame.
 */
export function addRef(spec: ImportSpec, name: AnimationName, rows: SheetRows, ref: FrameRef): ImportSpec | null {
  const pick = spec.pick?.[name];
  const state = stateOf(name);
  if (usesDefault(pick) || state.count === 1) return withRefs(spec, name, [ref]);
  const refs = currentRefs(name, rows, pick);
  if (refs.length >= MAX_STATE_FRAMES) return null;
  return withRefs(spec, name, [...refs, ref]);
}

/** Thay frame ở ô `at` của `name` (trạng thái trong `SLOT_STATES`) bằng `ref`; số ô giữ nguyên. */
export function withSlot(spec: ImportSpec, name: AnimationName, rows: SheetRows, at: number, ref: FrameRef): ImportSpec {
  const refs = [...currentRefs(name, rows, spec.pick?.[name])];
  if (at < 0 || at >= refs.length) return spec;
  refs[at] = ref;
  return withRefs(spec, name, refs);
}

/** Lật, bỏ hay đổi chỗ frame thứ `at` của `name`. */
export function editRef(
  spec: ImportSpec,
  name: AnimationName,
  rows: SheetRows,
  at: number,
  action: "flip" | "remove" | "earlier" | "later",
): ImportSpec {
  const refs = [...currentRefs(name, rows, spec.pick?.[name])];
  if (!refs[at]) return spec;
  if (action === "flip") refs[at] = { ...refs[at], flip: !refs[at].flip };
  else if (action === "remove") refs.splice(at, 1);
  else {
    const to = action === "earlier" ? at - 1 : at + 1;
    if (to < 0 || to >= refs.length) return spec;
    [refs[at], refs[to]] = [refs[to], refs[at]];
  }
  return withRefs(spec, name, refs);
}

/** Đặt chuyển động; trùng mặc định của trạng thái thì bỏ khỏi `pick`. */
export function withMotion(spec: ImportSpec, name: AnimationName, motion: MotionName | null): ImportSpec {
  const { motion: _, ...rest } = spec.pick?.[name] ?? {};
  const fallback = stateOf(name).from.motion ?? null;
  if (motion === fallback) return withPick(spec, name, rest);
  return withPick(spec, name, { ...rest, motion: motion ?? false });
}

/** Lật cả trạng thái (`true`), giữ như ảnh gốc (`false`) hay để app tự quyết (`null`, bỏ khỏi `pick`). */
export function withFlip(spec: ImportSpec, name: AnimationName, flip: boolean | null): ImportSpec {
  const { flip: _, ...rest } = spec.pick?.[name] ?? {};
  return withPick(spec, name, flip === null ? rest : { ...rest, flip });
}

/** Bỏ mọi lựa chọn của `name`: về frame và chuyển động mặc định. */
export function resetState(spec: ImportSpec, name: AnimationName): ImportSpec {
  return withPick(spec, name, undefined);
}

/** Cỡ của hàng `row` (1 là giữ nguyên); số gần 1 thì bỏ khỏi `sizes`. */
export function withSize(spec: ImportSpec, row: string, size: number): ImportSpec {
  const sizes = { ...spec.sizes };
  if (Math.abs(size - 1) < 0.005) delete sizes[row];
  else sizes[row] = Math.round(size * 100) / 100;
  const { sizes: _, ...rest } = spec;
  return Object.keys(sizes).length > 0 ? { ...rest, sizes } : rest;
}

/** Cỡ đang dùng của một hàng; cỡ theo từng frame (script) thì lấy trung bình để hiện. */
export function rowSize(spec: ImportSpec, row: string): number {
  const size = spec.sizes?.[row];
  if (Array.isArray(size)) return size.length ? size.reduce((a, b) => a + b, 0) / size.length : 1;
  return size ?? 1;
}
