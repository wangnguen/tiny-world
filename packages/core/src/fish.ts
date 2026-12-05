/**
 * Bảng cá của góc câu cá, do `scripts/fish.mjs` dựng thành `fish.json` (overlay nhúng cùng file đó lúc build). Ở
 * đây chỉ khai báo phần Cài đặt cần để vẽ tab Sổ cá: hạng, cỡ, hình pixel và bảng màu.
 */
import table from "./fish.json";

export type FishTier = "common" | "rare" | "epic" | "legend" | "junk";
export type FishVariant = "albino" | "gold";

export interface FishSpecies {
  id: string;
  tier: FishTier;
  /** Khoảng cỡ (cm); rác không có. */
  size?: [number, number];
  /** Hình pixel: mỗi chuỗi là một hàng, mỗi ký tự một ô; `.` là trong suốt, ký tự khác tra trong `palette`. */
  rows: string[];
  palette: Record<string, string>;
  /** Bảng màu thay thế cho từng biến thể (chỉ ghi đè các ký tự có trong đó). */
  variants?: Partial<Record<FishVariant, Record<string, string>>>;
}

/** Cá trước, rác sau, theo thứ tự trong sổ. */
export const FISH: readonly FishSpecies[] = table.fish as unknown as FishSpecies[];

/** Một loài trong sổ cá (`fishbook.json`, native/src/fishbook.rs). */
export interface FishBookEntry {
  count: number;
  /** Con to nhất (cm); rác không có. */
  best: number | null;
  /** Con to nhất là cỡ khủng. */
  record: boolean;
  variants: FishVariant[];
  /** Ngày câu được con đầu tiên, dạng "2026-12-06". */
  first: string;
}

/** Sổ cá theo mã loài; loài chưa câu được thì không có. */
export type FishBook = Record<string, FishBookEntry>;
