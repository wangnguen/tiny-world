/**
 * Bảng cá của góc câu cá, do `scripts/fish.mjs` dựng thành các file trong `fish/`, mỗi nhóm loài một file (overlay nhúng
 * cùng các file đó lúc build). Ở đây chỉ khai báo phần Cài đặt cần để vẽ tab Sổ cá: hạng, cỡ, hình pixel và bảng màu.
 */
import common from "./fish/common.json";
import rare from "./fish/rare.json";
import epic from "./fish/epic.json";
import legend from "./fish/legend.json";
import seasons from "./fish/seasons.json";
import ponds from "./fish/ponds.json";
import junk from "./fish/junk.json";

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
  /**
   * Điều kiện xuất hiện; Cài đặt chỉ cần `mutation` (loài chỉ ra khi ao có đột biến) và `pond` (loài riêng của kiểu
   * hồ trong Cửa hàng).
   */
  only?: { mutation?: string[]; pond?: string[] };
}

/** Mọi loài theo thứ tự trong sổ: các nhóm ghép đúng thứ tự `GROUPS` trong scripts/fish.mjs. */
export const FISH: readonly FishSpecies[] = [common, rare, epic, legend, seasons, ponds, junk].flat() as unknown as FishSpecies[];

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

/** Màu nền ô cá theo độ hiếm: trắng, lục, lam, tím; loài chỉ ra lúc ao đột biến thì cầu vồng. */
export type Rarity = "white" | "green" | "blue" | "purple" | "rainbow";

const TIER_RARITY: Record<FishTier, Rarity> = {
  junk: "white",
  common: "white",
  rare: "green",
  epic: "blue",
  legend: "purple",
};

/** Độ hiếm (màu nền) của loài: loài có điều kiện `mutation` là cầu vồng, còn lại theo hạng. */
export function rarityOf(species: Pick<FishSpecies, "tier" | "only">): Rarity {
  return species.only?.mutation?.length ? "rainbow" : TIER_RARITY[species.tier];
}

/** Một con trong giỏ (native/src/tackle.rs), cũ nhất ở đầu. */
export interface Kept {
  /** Mã loài. */
  id: string;
  /** Cỡ (cm); rác không có. */
  size: number | null;
  variant: FishVariant | null;
  record: boolean;
  /** Lúc câu được (ms epoch). */
  at: number;
  /** Giá bán (xu). */
  value: number;
  /** Cỡ bóng dưới nước lúc cắn câu, 1–7 (0: con câu từ trước khi có mục này). */
  shadow: number;
}

export type LookKind = "rod" | "pond";

/** Một cần câu hay kiểu hồ trong cửa hàng. */
export interface ShopItem {
  id: string;
  price: number;
  owned: boolean;
}

/** Giỏ cá, ví xu và cửa hàng (lệnh `tackle`, sự kiện `tackle-changed`). */
export interface TackleState {
  coins: number;
  /** Tổng xu đã kiếm. */
  earned: number;
  basket: Kept[];
  basketMax: number;
  /** Cần và hồ đang dùng. */
  rod: string;
  pond: string;
  rods: ShopItem[];
  ponds: ShopItem[];
}
