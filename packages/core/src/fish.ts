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
import rates from "./fish/rates.json";

export type FishTier = "common" | "rare" | "epic" | "legend" | "junk";
/**
 * Biến thể màu (đột biến màu): vàng kim, bạch tạng (lúc nào cũng có thể ra) và biến thể của từng kiểu thời tiết ao
 * (`weather_variant` trong native/src/sim/fishing.rs; mưa vàng ra vàng kim).
 */
export type FishVariant =
  | "albino"
  | "gold"
  | "moon"
  | "snow"
  | "aurora"
  | "thunder"
  | "heat"
  | "fog"
  | "wind"
  | "sun"
  | "cloud"
  | "rain"
  | "rainbow"
  | "meteor"
  | "mist"
  | "bubbles";
/** Mọi biến thể, theo thứ tự hiện trong sổ cá. */
export const FISH_VARIANTS: readonly FishVariant[] = [
  "gold",
  "albino",
  "sun",
  "heat",
  "cloud",
  "rain",
  "thunder",
  "snow",
  "fog",
  "wind",
  "moon",
  "rainbow",
  "meteor",
  "aurora",
  "mist",
  "bubbles",
];

export interface FishSpecies {
  id: string;
  tier: FishTier;
  /** Khoảng cỡ (cm); rác không có. */
  size?: [number, number];
  /** Hình pixel: mỗi chuỗi là một hàng, mỗi ký tự một ô; `.` là trong suốt, ký tự khác tra trong `palette`. */
  rows: string[];
  /** Hình mịn gấp đôi điểm ảnh, vẽ cùng cỡ với `rows` (mỗi ô nửa cỡ): cùng dáng, cạnh chéo mượt, chi tiết mịn hơn. Rác không có. */
  fine?: string[];
  palette: Record<string, string>;
  /**
   * Điều kiện xuất hiện; Cài đặt chỉ cần `mutation` (loài chỉ ra khi ao có thời tiết kỳ ảo đó), `weather` (loài chỉ
   * ra khi ao có thời tiết đó) và `pond` (loài riêng của kiểu hồ trong Cửa hàng) để xếp độ hiếm, hiện điều kiện.
   */
  only?: { mutation?: string[]; pond?: string[]; weather?: string[] };
}

/** Mọi loài theo thứ tự trong sổ: các nhóm ghép đúng thứ tự `GROUPS` trong scripts/fish.mjs. */
export const FISH: readonly FishSpecies[] = [common, rare, epic, legend, seasons, ponds, junk].flat() as unknown as FishSpecies[];

const rgb = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const hex = (v: number[]) =>
  "#" + v.map((x) => Math.round(Math.max(0, Math.min(255, x))).toString(16).padStart(2, "0")).join("");
const mix = (a: string, b: string, t: number) => {
  const [x, y] = [rgb(a), rgb(b)];
  return hex(x.map((v, i) => v + (y[i]! - v) * t));
};
const luma = (c: string) => {
  const [r, g, b] = rgb(c) as [number, number, number];
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
};

/**
 * Bảng màu để vẽ con `variant` của loài: đổi mọi màu theo độ sáng sang dải màu của biến thể (`ramps` trong
 * fish/rates.json), giữ lòng trắng mắt, mắt giữ nguyên trừ khi biến thể có màu mắt riêng. Giống hệt `variant` trong
 * scripts/fish/draw.mjs và `fishing::recolor` của overlay.
 */
export function variantPalette(species: Pick<FishSpecies, "palette">, variant: FishVariant | null): Record<string, string> {
  const ramp = variant ? (rates.ramps as Record<string, string[]>)[variant] : undefined;
  if (!ramp) return species.palette;
  const eye = (rates.eyes as Record<string, string>)[variant!];
  const lumas = Object.entries(species.palette)
    .filter(([k]) => k !== "E" && k !== "W")
    .map(([, c]) => luma(c));
  const [lo, hi] = [Math.min(...lumas), Math.max(...lumas)];
  const [dark, mid, light] = ramp as [string, string, string];
  return Object.fromEntries(
    Object.entries(species.palette).map(([k, c]) => {
      if (k === "W") return [k, c];
      if (k === "E") return [k, eye ?? c];
      const t = hi > lo ? (luma(c) - lo) / (hi - lo) : 0.5;
      return [k, t < 0.5 ? mix(dark, mid, t * 2) : mix(mid, light, (t - 0.5) * 2)];
    }),
  );
}

/** Một loài trong sổ cá (native/src/fishbook.rs). */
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
/**
 * Độ hiếm hiện trong Sổ cá, Giỏ cá (màu khung, nền ô), từ thấp tới cao: trắng (thường, rác), xanh lá (hiếm), xanh dương
 * (quý), tím (huyền thoại), vàng (thần thoại: huyền thoại chỉ ra vào ngày âm lịch đặc biệt hay theo trời), bảy sắc (cao
 * nhất: chỉ ra khi ao có đột biến). Cá biến thể có khung riêng theo màu biến thể, không thuộc thang này.
 */
export type Rarity = "white" | "green" | "blue" | "purple" | "gold" | "rainbow";

/** Thang độ hiếm từ thấp tới cao. */
export const RARITIES: readonly Rarity[] = ["white", "green", "blue", "purple", "gold", "rainbow"];

const TIER_RARITY: Record<FishTier, Rarity> = {
  junk: "white",
  common: "white",
  rare: "green",
  epic: "blue",
  legend: "purple",
};

/** Độ hiếm (màu khung) của loài: chỉ ra khi ao có thời tiết kỳ ảo là bảy sắc; huyền thoại chờ thời tiết là vàng. */
export function rarityOf(species: Pick<FishSpecies, "tier" | "only">): Rarity {
  if (species.only?.mutation?.length) return "rainbow";
  if (species.tier === "legend" && species.only?.weather?.length) return "gold";
  return TIER_RARITY[species.tier];
}

/** Hạng hiện trong Sổ cá (lọc, nhãn, màu khung): bốn hạng của bảng cá, thêm thần thoại và bảy sắc theo `rarityOf`. */
export type FishGrade = "common" | "rare" | "epic" | "legend" | "mythic" | "rainbow" | "junk";

export const FISH_GRADES: readonly FishGrade[] = ["common", "rare", "epic", "legend", "mythic", "rainbow", "junk"];

const RARITY_GRADE: Record<Rarity, FishGrade> = {
  white: "common",
  green: "rare",
  blue: "epic",
  purple: "legend",
  gold: "mythic",
  rainbow: "rainbow",
};

export function gradeOf(species: Pick<FishSpecies, "tier" | "only">): FishGrade {
  return species.tier === "junk" ? "junk" : RARITY_GRADE[rarityOf(species)];
}

/** Một con trong giỏ (native/src/tackle.rs), cũ nhất ở đầu. */
export interface Kept {
  /** Mã riêng của con này trong giỏ. */
  key: number;
  /** Mã loài. */
  id: string;
  /** Cỡ (cm); rác không có. */
  size: number | null;
  variant: FishVariant | null;
  record: boolean;
  /** Lúc câu được (ms epoch). Bản cũ có thể không còn giờ thật. */
  at: number | null;
  /** Giá bán (xu). */
  value: number;
}

export type LookKind = "rod" | "pond";

/** Một cần câu hay kiểu hồ trong cửa hàng. */
export interface ShopItem {
  id: string;
  price: number;
  owned: boolean;
}

/**
 * Hạng của món trong cửa hàng, theo giá: đắt hơn thì vẽ nhiều chi tiết, nhiều hiệu ứng hơn.
 * Thường ≤ 500 xu, Đẹp ≤ 1.500, Quý dưới 4.000, Huyền thoại từ 4.000.
 */
export type LookTier = "basic" | "fine" | "rare" | "legend";
export const LOOK_TIERS: LookTier[] = ["basic", "fine", "rare", "legend"];

export function lookTier(price: number): LookTier {
  if (price <= 500) return "basic";
  if (price <= 1500) return "fine";
  if (price < 4000) return "rare";
  return "legend";
}

/** Giỏ cá, ví xu và cửa hàng (lệnh `tackle`, sự kiện `tackle-changed`). */
export interface TackleState {
  revision: number;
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
  /** Cần, hồ đang xem thử ở góc câu (null: đang hiện đồ đang dùng). */
  preview?: { rod: string | null; pond: string | null };
}
