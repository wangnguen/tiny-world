import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal, flushSync } from "react-dom";
import {
  FISH,
  FISH_GRADES,
  FISH_VARIANTS,
  MUTATIONS,
  POND_WEATHERS,
  errorMessage,
  fill,
  gradeOf,
  rarityOf,
  variantPalette,
  type FishBook as Book,
  type FishBookEntry,
  type FishGrade,
  type FishSpecies,
  type FishVariant,
  type Lang,
  type Messages,
  type Mutation,
  type PondSchedule as Schedule,
  type PondWeather,
} from "@tinyworld/core";
import { api } from "../api";
import { useLang, useMessages } from "../i18n";
import { ChevronIcon } from "./icons";

/** Màu bóng của loài chưa câu được. */
const SHADOW = "#05080f";
/** Mỗi trang chừng này ô (5 cột × 4 hàng). */
const PAGE_SIZE = 20;
/** Đọc lại lịch đột biến của ao mỗi chừng này ms lúc tab đang mở. */
const SCHEDULE_MS = 30_000;
/** Lịch hiện tối đa chừng này đột biến (và chừng này quãng trời) sắp tới. */
const UPCOMING = 3;

type TierFilter = FishGrade | "all";
/** `variants`: khu riêng của cá biến thể, mỗi ô một cặp loài × biến thể đã câu được, khung theo màu biến thể. */
type StatusFilter = "all" | "caught" | "missing" | "variants";
const STATUSES: StatusFilter[] = ["all", "caught", "missing", "variants"];
/** Một ô của lưới: một loài, hoặc (khu biến thể) một loài ở một biến thể. */
type Tile = { species: FishSpecies; variant: FishVariant | null; key: string };

const FISHES = FISH.filter((species) => species.tier !== "junk");
const JUNK = FISH.filter((species) => species.tier === "junk");

export const nameOf = (m: Messages, id: string) => m.fish.names[id as keyof Messages["fish"]["names"]] ?? id;
/** Đột biến của ao mà loài này cần mới ra (cá bảy sắc); loài thường thì rỗng. */
const spellsOf = (species: FishSpecies): Mutation[] =>
  (species.only?.mutation ?? []).filter((key): key is Mutation => (MUTATIONS as string[]).includes(key));
/** Thời tiết ao mà loài này cần mới ra (thời tiết thường hay kỳ ảo); loài ra mọi lúc thì rỗng. */
const needsOf = (species: FishSpecies): PondWeather[] => [
  ...(species.only?.weather ?? []).filter((key): key is PondWeather => (POND_WEATHERS as string[]).includes(key)),
  ...spellsOf(species),
];

const hintOf = (m: Messages, id: string) => m.fish.hints[id as keyof Messages["fish"]["hints"]] ?? "";

/**
 * Tab Sổ cá: lịch đột biến của ao, rồi lưới ô nhỏ mọi loài (lọc theo hạng, đã câu hay chưa; chia trang). Loài chưa
 * câu chỉ hiện bóng đen; bấm một ô thì khung trên lưới hiện chi tiết loài đó.
 */
export function FishBook() {
  const m = useMessages();
  const [book, setBook] = useState<Book | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tier, setTier] = useState<TierFilter>("all");
  const [status, setStatus] = useState<StatusFilter>("all");
  const [page, setPage] = useState(0);
  const [selected, setSelected] = useState<string>(FISH[0]!.id);
  // Khung chi tiết luôn cao bằng con nhiều chữ nhất: đổi con khác thì bộ lọc và lưới bên dưới không xê dịch.
  const [detailHeight, setDetailHeight] = useState(0);

  useEffect(() => {
    let alive = true;
    let received = false;
    const unlisten = api.onFishbookChanged((next) => {
      if (alive) {
        received = true;
        setBook(next);
      }
    });
    unlisten
      .then(() => api.fishbook())
      .then((loaded) => alive && !received && setBook(loaded))
      .catch((e: unknown) => alive && setError(errorMessage(e)));
    return () => {
      alive = false;
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);
  const grid = useRevealTop<HTMLUListElement>(`${tier}|${status}|${page}`);

  if (!book) return <p className="muted loading">{error ?? m.settings.loading}</p>;

  const caught = (list: FishSpecies[]) => list.filter((species) => book[species.id]).length;
  const inTier = (species: FishSpecies) => tier === "all" || gradeOf(species) === tier;
  // Cá biến thể không xếp chung với ô loài thường (khung màu độ hiếm): chỉ hiện ở khu Biến thể.
  const shown: Tile[] =
    status === "variants"
      ? FISH.filter(inTier).flatMap((species) =>
          FISH_VARIANTS.filter((variant) => book[species.id]?.variants.includes(variant)).map((variant) => ({
            species,
            variant,
            key: `${species.id}:${variant}`,
          })),
        )
      : FISH.filter((species) => inTier(species) && (status === "all" || (status === "caught") === Boolean(book[species.id]))).map(
          (species) => ({ species, variant: null, key: species.id }),
        );
  const pages = Math.max(1, Math.ceil(shown.length / PAGE_SIZE));
  const current = Math.min(page, pages - 1);
  const tiles = shown.slice(current * PAGE_SIZE, (current + 1) * PAGE_SIZE);
  // Lọc ra trang trống thì vẫn giữ ô chi tiết (con đang chọn), để khung không co lại.
  const fallback = FISH.find((species) => species.id === selected.split(":")[0]) ?? FISH[0]!;
  const picked: Tile = tiles.find((tile) => tile.key === selected) ?? tiles[0] ?? { species: fallback, variant: null, key: fallback.id };
  const filter = (next: () => void) => {
    next();
    setPage(0);
  };

  return (
    <>
      <PondSchedule />
      <section className="field">
        <div className="field__head">
          <h2 className="field__label">
            <HookIcon />
            {m.settings.tabs.fishbook}
          </h2>
          <span className="fishbook__total">
            {fill(m.fish.book.species, { caught: caught(FISHES), total: FISHES.length })}
          </span>
          <span className="fishbook__total fishbook__total--junk">
            {fill(m.fish.book.junkCount, { caught: caught(JUNK), total: JUNK.length })}
          </span>
        </div>
        {Object.keys(book).length === 0 && <p className="hint">{m.fish.book.empty}</p>}
        <p className="hint">{m.fish.book.weatherVariants}</p>
        <FishDetail
          key={picked.key}
          species={picked.species}
          entry={book[picked.species.id]}
          initial={picked.variant}
          minHeight={detailHeight}
        />
        <DetailMeasure book={book} onHeight={setDetailHeight} />
        <div className="segments fishbook__filter" role="group" aria-label={m.fish.book.filterTier}>
          {(["all", ...FISH_GRADES] as TierFilter[]).map((t) => (
            <button
              key={t}
              type="button"
              className={`segment${t !== "all" ? ` segment--tier-${t}` : ""}${tier === t ? " segment--active" : ""}`}
              aria-pressed={tier === t}
              onClick={() => filter(() => setTier(t))}
            >
              {t === "all" ? m.fish.book.all : m.fish.tiers[t]}
            </button>
          ))}
        </div>
        <div className="segments fishbook__filter" role="group" aria-label={m.fish.book.filterStatus}>
          {STATUSES.map((s) => (
            <button
              key={s}
              type="button"
              className={`segment${status === s ? " segment--active" : ""}`}
              aria-pressed={status === s}
              onClick={() => filter(() => setStatus(s))}
            >
              {m.fish.book[s]}
            </button>
          ))}
        </div>
        {/*
          Có nhiều trang thì lưới luôn cao bằng một trang đầy và chừa chỗ cho thanh trang: sang trang cuối ít con thì
          thanh trang không nhảy. Chỉ một trang thì lưới vừa đủ số ô, không để lại khoảng trống dưới cùng.
        */}
        <ul className={pages > 1 ? "fishbook fishbook--paged" : "fishbook"} ref={grid}>
          {tiles.length === 0 && (
            <li className="fishbook__none hint">{status === "variants" ? m.fish.book.noVariants : m.fish.book.noMatch}</li>
          )}
          {tiles.map((tile) => (
            <FishTile
              key={tile.key}
              species={tile.species}
              variant={tile.variant}
              entry={book[tile.species.id]}
              active={tile.key === picked.key}
              onPick={() => setSelected(tile.key)}
            />
          ))}
        </ul>
        {pages > 1 && (
          <div className="fishbook__pages">
            <Pager page={current} pages={pages} onChange={setPage} />
          </div>
        )}
      </section>
    </>
  );
}

/**
 * Một ô trong lưới: hình (hoặc bóng đen), viền màu theo hạng, số con đã câu, vương miện nếu từng câu cỡ khủng. Ô biến
 * thể (`variant`): hình màu biến thể, khung lấp lánh theo màu biến thể thay cho nền độ hiếm, nhãn tên biến thể.
 */
function FishTile({
  species,
  variant,
  entry,
  active,
  onPick,
}: {
  species: FishSpecies;
  variant: FishVariant | null;
  entry: FishBookEntry | undefined;
  active: boolean;
  onPick: () => void;
}) {
  const m = useMessages();
  const name = entry ? nameOf(m, species.id) : `${m.fish.book.unknown} · ${m.fish.tiers[gradeOf(species)]}`;
  const label = variant ? `${name} · ${m.fish.variants[variant]}` : name;
  const className = [
    "fish-tile",
    `fish-tile--${gradeOf(species)}`,
    variant ? `fish-tile--variant variant-frame variant-frame--${variant}` : `rarity rarity--${rarityOf(species)}`,
    !entry && "fish-tile--unknown",
    active && "fish-tile--active",
  ].filter(Boolean);
  return (
    <li>
      <button type="button" className={className.join(" ")} aria-pressed={active} title={label} onClick={onPick}>
        <FishSprite species={species} variant={variant} shadow={!entry} cell={1} />
        {variant ? (
          <span className="fish-tile__variant">{m.fish.variants[variant]}</span>
        ) : (
          entry && <span className="fish-tile__count">{entry.count}</span>
        )}
        {!variant && entry?.record && <CrownIcon title={m.fish.book.record} className="fish-tile__crown" />}
        {spellsOf(species).length > 0 && (
          <span className="fish-tile__spell" aria-hidden="true">
            ✦
          </span>
        )}
      </button>
    </li>
  );
}

/** Khung chi tiết loài đang chọn: hình to, tên, hạng, gợi ý; đã câu thì thêm số con, con to nhất, biến thể, ngày. */
function FishDetail({
  species,
  entry,
  initial = null,
  minHeight = 0,
  art = true,
}: {
  species: FishSpecies;
  entry: FishBookEntry | undefined;
  /** Mở sẵn ở biến thể này (bấm ô trong khu Biến thể). */
  initial?: FishVariant | null;
  /** Cao ít nhất chừng này px (con nhiều chữ nhất, xem `DetailMeasure`). */
  minHeight?: number;
  /** `false`: bỏ hình (ô hình vẫn giữ cỡ), dùng khi chỉ đo chiều cao. */
  art?: boolean;
}) {
  const m = useMessages();
  const lang = useLang();
  // Biến thể đang xem (bấm chip màu); `null` là màu thường.
  const [variant, setVariant] = useState<FishVariant | null>(initial);
  const junk = species.tier === "junk";
  const variants = entry ? FISH_VARIANTS.filter((key) => entry.variants.includes(key)) : [];
  const ponds = species.only?.pond ?? [];
  const spells = needsOf(species);
  return (
    <div
      className={`fish-detail fish-detail--${gradeOf(species)}${entry ? "" : " fish-detail--unknown"}`}
      style={minHeight > 0 ? { minHeight } : undefined}
    >
      <span className="fish-detail__art">
        {art && <FishSprite species={species} variant={variant} shadow={!entry} cell={2} />}
      </span>
      <div className="fish-detail__text">
        <strong className="fish-detail__name">{entry ? nameOf(m, species.id) : m.fish.book.unknown}</strong>
        <span className="fish-detail__tier">{m.fish.tiers[gradeOf(species)]}</span>
        {entry ? (
          <>
            <span className="fish-detail__stat">
              {fill(junk ? m.fish.book.countJunk : m.fish.book.count, { count: entry.count })}
              {species.size && ` · ${fill(m.fish.book.sizeRange, { min: species.size[0], max: species.size[1] })}`}
            </span>
            {entry.best !== null && (
              <span className={entry.record ? "fish-detail__stat fish-detail__best--record" : "fish-detail__stat"}>
                {entry.record && <CrownIcon title={m.fish.book.record} />}
                {fill(m.fish.book.best, { size: Math.floor(entry.best) })}
              </span>
            )}
            <small className="fish-detail__date">
              {fill(junk ? m.fish.book.found : m.fish.book.first, { date: formatDay(entry.first, lang) })}
            </small>
          </>
        ) : null}
        <small className="fish-detail__hint">{hintOf(m, species.id)}</small>
      </div>
      {/* Chip biến thể, kiểu hồ, đột biến: hàng riêng trải hết bề rộng khung, để đủ 9 biến thể cũng chỉ chừng hai dòng. */}
      {(variants.length > 0 || ponds.length > 0 || spells.length > 0) && (
        <div className="fish-detail__extra">
          {variants.length > 0 && (
            <span className="fish-detail__variants">
              {variants.map((key) => (
                <button
                  key={key}
                  type="button"
                  className={`variant variant--${key}${variant === key ? " variant--active" : ""}`}
                  aria-pressed={variant === key}
                  onClick={() => setVariant(variant === key ? null : key)}
                >
                  {m.fish.variants[key]}
                </button>
              ))}
            </span>
          )}
          {ponds.length > 0 && (
            <span className="fish-detail__spells">
              <small>{m.fish.book.onlyPond}</small>
              {ponds.map((key) => (
                <span key={key} className="pond-chip">
                  {(m.fish.pondStyles as Record<string, { name: string }>)[key]?.name ?? key}
                </span>
              ))}
            </span>
          )}
          {spells.length > 0 && (
            <span className="fish-detail__spells">
              <small>{m.fish.book.onlyDuring}</small>
              {spells.map((key) => (
                <span key={key} className={`pond-chip ${tone("pond-chip", key)}`}>
                  {m.fish.pondWeather[key]}
                </span>
              ))}
            </span>
          )}
        </div>
      )}
    </div>
  );
}

/**
 * Đo khung chi tiết của mọi loài (theo sổ và ngôn ngữ đang dùng) bằng bản ẩn cùng bề rộng, báo chiều cao lớn nhất.
 * Đo lại khi sổ, ngôn ngữ hay bề rộng cửa sổ đổi; bấm lọc, đổi trang thì không render lại (`memo`).
 */
const DetailMeasure = memo(function DetailMeasure({ book, onHeight }: { book: Book; onHeight: (height: number) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const lang = useLang();
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    let alive = true;
    const measure = () => {
      // Chưa có bề rộng (chưa dàn trang) thì chưa đo được: lúc có, `ResizeObserver` gọi lại.
      if (!alive || el.getBoundingClientRect().width === 0) return 0;
      let max = 0;
      for (const child of Array.from(el.children)) {
        max = Math.max(max, child.getBoundingClientRect().height);
      }
      return Math.ceil(max);
    };
    const first = measure();
    if (first > 0) onHeight(first);
    // Gọi sau bước bố cục, trước khi vẽ: render ngay (`flushSync`) để khung hiện ra đã đúng cao, không nhảy.
    const observer = new ResizeObserver(() => {
      const height = measure();
      if (height > 0) flushSync(() => onHeight(height));
    });
    observer.observe(el);
    void document.fonts?.ready.then(() => {
      const height = measure();
      if (height > 0) onHeight(height);
    });
    return () => {
      alive = false;
      observer.disconnect();
    };
  }, [book, lang, onHeight]);
  const measurer = (
    <div className="fish-detail-measure" ref={box} aria-hidden="true">
      {FISH.map((species) => (
        <FishDetail key={species.id} species={species} entry={book[species.id]} art={false} />
      ))}
    </div>
  );
  // Đặt thẳng trong `.page`, không nằm trong tab: tab đang ẩn (dựng sẵn, xem `Panels`) vẫn đo được, và hiện tab ra
  // thì trình duyệt không phải dàn trang lại 280 khung đo.
  const page = document.querySelector<HTMLElement>(".page");
  return page ? createPortal(measurer, page) : measurer;
});

/** Lớp màu của thời tiết `w`: kiểu kỳ ảo theo đột biến (`pond-chip--rainbow`), kiểu thường theo trời (`--sky-rain`). */
const tone = (base: string, w: PondWeather) =>
  (MUTATIONS as string[]).includes(w) ? `${base}--${w}` : `${base}--sky-${w}`;

/** Thời tiết ao bây giờ (còn bao lâu), vài quãng sắp tới, và các quãng kỳ ảo (đột biến) sắp tới trong 24 giờ. */
function PondSchedule() {
  const m = useMessages();
  const lang = useLang();
  const [schedule, setSchedule] = useState<Schedule | null>(null);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    let alive = true;
    const load = () =>
      api
        .pondSchedule()
        .then((next) => {
          if (!alive) return;
          setSchedule(next);
          setNow(Date.now());
        })
        .catch((e: unknown) => console.warn("Không đọc được lịch đột biến:", errorMessage(e)));
    void load();
    const timer = window.setInterval(load, SCHEDULE_MS);
    // Bật, tắt xem thử đột biến thì đọc lại ngay.
    const unlisten = api.onPreviewChanged(() => void load());
    return () => {
      alive = false;
      window.clearInterval(timer);
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);

  if (!schedule) return null;
  const { spells, weather } = schedule;
  // Đang xem thử thì quãng xem thử đứng đầu danh sách, che lịch thật.
  const current = weather.find((s) => s.start <= now && now < s.end);
  const ahead = weather.filter((s) => s.start > now).slice(0, UPCOMING);
  // Kỳ ảo sắp tới: bỏ những quãng đã hiện ở dòng Sắp tới.
  const magicAhead = spells.filter((s) => s.start > now && !ahead.some((a) => a.start === s.start)).slice(0, UPCOMING);
  const magicSoon = ahead.some((s) => (MUTATIONS as string[]).includes(s.weather));
  const time = (ms: number) =>
    new Date(ms).toLocaleTimeString(lang === "vi" ? "vi-VN" : "en-GB", { hour: "2-digit", minute: "2-digit" });
  const minutesLeft = (end: number) => fill(m.fish.book.left, { minutes: Math.max(1, Math.ceil((end - now) / 60_000)) });
  const chip = (w: PondWeather, start: number, end: number) => (
    <li key={start} className={`pond-chip ${tone("pond-chip", w)}`}>
      {fill(m.fish.book.spell, { name: m.fish.pondWeather[w], from: time(start), to: time(end) })}
    </li>
  );

  return (
    <section className={`pond-now${current ? ` ${tone("pond-now", current.weather)}` : ""}`}>
      {current && (
        <div className="pond-now__head">
          <span className="pond-now__label">{m.fish.book.now}</span>
          <strong className="pond-now__name">{m.fish.pondWeather[current.weather]}</strong>
          <span className="pond-now__left">{minutesLeft(current.end)}</span>
        </div>
      )}
      {ahead.length > 0 && (
        <div className="pond-now__next">
          <span className="pond-now__label">{m.fish.book.next}</span>
          <ul className="pond-now__list">{ahead.map((s) => chip(s.weather, s.start, s.end))}</ul>
        </div>
      )}
      {(magicAhead.length > 0 || !magicSoon) && (
        <div className="pond-now__next">
          <span className="pond-now__label">{m.fish.book.skyNext}</span>
          {magicAhead.length === 0 ? (
            <span className="muted">{fill(m.fish.book.noneSoon, { hours: 24 })}</span>
          ) : (
            <ul className="pond-now__list">{magicAhead.map((s) => chip(s.mutation, s.start, s.end))}</ul>
          )}
        </div>
      )}
    </section>
  );
}

/**
 * Danh sách luôn cao bằng một trang đầy (thanh trang không nhảy), nên sang trang ít con hay lọc ra ít con thì chỗ
 * đang xem chỉ còn khoảng trống. `key` đổi mà đầu danh sách đã cuộn khuất phía trên thì cuộn lên tới đầu danh sách.
 */
export function useRevealTop<T extends HTMLElement>(key: string | number) {
  const ref = useRef<T>(null);
  const last = useRef(key);
  useEffect(() => {
    if (last.current === key) {
      return;
    }
    last.current = key;
    const list = ref.current;
    let scroller = list?.parentElement ?? null;
    while (scroller && !/(auto|scroll)/.test(getComputedStyle(scroller).overflowY)) {
      scroller = scroller.parentElement;
    }
    if (!list || !scroller) {
      return;
    }
    const above = list.getBoundingClientRect().top - scroller.getBoundingClientRect().top - REVEAL_MARGIN;
    if (above < 0) {
      const smooth = !matchMedia("(prefers-reduced-motion: reduce)").matches;
      scroller.scrollBy({ top: above, behavior: smooth ? "smooth" : "auto" });
    }
  }, [key]);
  return ref;
}

/** Chừa chút khoảng phía trên đầu danh sách khi cuộn lên (px). */
const REVEAL_MARGIN = 12;

export function Pager({ page, pages, onChange }: { page: number; pages: number; onChange: (page: number) => void }) {
  const m = useMessages();
  return (
    <nav className="pager fishbook__pager" aria-label={m.picker.pages}>
      <button
        type="button"
        className="pager__arrow"
        aria-label={m.picker.previous}
        disabled={page === 0}
        onClick={() => onChange(page - 1)}
      >
        <ChevronIcon direction="left" />
      </button>
      {Array.from({ length: pages }, (_, i) => (
        <button
          key={i}
          type="button"
          className={i === page ? "pager__dot pager__dot--active" : "pager__dot"}
          aria-label={fill(m.picker.page, { n: i + 1 })}
          aria-current={i === page ? "page" : undefined}
          onClick={() => onChange(i)}
        />
      ))}
      <button
        type="button"
        className="pager__arrow"
        aria-label={m.picker.next}
        disabled={page === pages - 1}
        onClick={() => onChange(page + 1)}
      >
        <ChevronIcon direction="right" />
      </button>
    </nav>
  );
}

/** "2026-12-06" thành "06/12/2026" (vi) hay "6 Dec 2026" (en); chuỗi lạ thì giữ nguyên. */
function formatDay(day: string, lang: Lang): string {
  const [y, mo, d] = day.split("-").map(Number);
  if (!y || !mo || !d) return day;
  const date = new Date(y, mo - 1, d);
  return lang === "vi"
    ? date.toLocaleDateString("vi-VN", { day: "2-digit", month: "2-digit", year: "numeric" })
    : date.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
}

/**
 * Hình pixel của loài; `shadow` là bóng đen của loài chưa câu được. Mọi loài cùng một cỡ ô: mỗi ô của hình mịn
 * `fine` rộng `cell` px (rác không có `fine`: ô gốc rộng `2 × cell`), như ngoài ao (ô mịn 1 điểm ảnh). Cá to hiện
 * to, cá nhỏ hiện nhỏ, không co giãn cho vừa khung. Con to nhất rộng 80 ô mịn, cao 40.
 */
export function FishSprite({
  species,
  variant,
  shadow,
  cell,
}: {
  species: FishSpecies;
  variant: FishVariant | null;
  shadow: boolean;
  cell: number;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const rows = species.fine?.length ? species.fine : species.rows;
  const width = Math.max(...rows.map((row) => row.length));
  const height = rows.length;
  const zoom = rows === species.rows ? cell * 2 : cell;

  useEffect(() => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, width, height);
    const palette = variantPalette(species, variant);
    rows.forEach((row, y) => {
      for (let x = 0; x < row.length; x++) {
        const pixel = row[x]!;
        if (pixel === ".") continue;
        const color = shadow ? SHADOW : palette[pixel];
        if (!color) continue;
        ctx.fillStyle = color;
        ctx.fillRect(x, y, 1, 1);
      }
    });
  }, [rows, species, variant, shadow, width, height]);

  return (
    <canvas
      ref={canvas}
      className={variant && !shadow ? `fish-sprite fish-sprite--${variant}` : "fish-sprite"}
      width={width}
      height={height}
      style={{ width: width * zoom, height: height * zoom }}
    />
  );
}

/** Lưỡi câu cạnh tiêu đề tab. */
function HookIcon() {
  return (
    <svg className="icon icon--hook" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M14 3v11a5 5 0 0 1-10 0v-2l3 2" />
      <circle cx="14" cy="3" r="1.4" />
    </svg>
  );
}

/** Vương miện: con to nhất là cỡ khủng. */
function CrownIcon({ title, className = "" }: { title: string; className?: string }) {
  return (
    <svg className={`icon--crown ${className}`} viewBox="0 0 16 12" role="img" aria-label={title}>
      <title>{title}</title>
      <path d="M1 3l3.5 3L8 1l3.5 5L15 3l-1.5 8h-11z" />
    </svg>
  );
}
