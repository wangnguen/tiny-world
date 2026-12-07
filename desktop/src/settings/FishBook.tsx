import { useEffect, useRef, useState } from "react";
import {
  FISH,
  FISH_VARIANTS,
  MUTATIONS,
  errorMessage,
  fill,
  rarityOf,
  variantPalette,
  type FishBook as Book,
  type FishBookEntry,
  type FishSpecies,
  type FishTier,
  type FishVariant,
  type Lang,
  type Messages,
  type Mutation,
  type PondSpell,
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
/** Lịch hiện tối đa chừng này đột biến sắp tới. */
const UPCOMING = 3;

const TIERS: FishTier[] = ["common", "rare", "epic", "legend", "junk"];
type TierFilter = FishTier | "all";
type StatusFilter = "all" | "caught" | "missing";
const STATUSES: StatusFilter[] = ["all", "caught", "missing"];

const FISHES = FISH.filter((species) => species.tier !== "junk");
const JUNK = FISH.filter((species) => species.tier === "junk");

export const nameOf = (m: Messages, id: string) => m.fish.names[id as keyof Messages["fish"]["names"]] ?? id;
/** Đột biến của ao mà loài này cần mới ra (cá bảy sắc); loài thường thì rỗng. */
const spellsOf = (species: FishSpecies): Mutation[] =>
  (species.only?.mutation ?? []).filter((key): key is Mutation => (MUTATIONS as string[]).includes(key));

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

  useEffect(() => {
    let alive = true;
    api
      .fishbook()
      .then((loaded) => alive && setBook(loaded))
      .catch((e: unknown) => alive && setError(errorMessage(e)));
    const unlisten = api.onFishbookChanged(setBook);
    return () => {
      alive = false;
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);

  if (!book) return <p className="muted loading">{error ?? m.settings.loading}</p>;

  const caught = (list: FishSpecies[]) => list.filter((species) => book[species.id]).length;
  const shown = FISH.filter(
    (species) =>
      (tier === "all" || species.tier === tier) &&
      (status === "all" || (status === "caught") === Boolean(book[species.id])),
  );
  const pages = Math.max(1, Math.ceil(shown.length / PAGE_SIZE));
  const current = Math.min(page, pages - 1);
  const tiles = shown.slice(current * PAGE_SIZE, (current + 1) * PAGE_SIZE);
  const picked = FISH.find((species) => species.id === selected) ?? FISH[0]!;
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
        <FishDetail key={picked.id} species={picked} entry={book[picked.id]} />
        <div className="segments fishbook__filter" role="group" aria-label={m.fish.book.filterTier}>
          {(["all", ...TIERS] as TierFilter[]).map((t) => (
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
        {tiles.length === 0 ? (
          <p className="hint">{m.fish.book.noMatch}</p>
        ) : (
          <ul className="fishbook">
            {tiles.map((species) => (
              <FishTile
                key={species.id}
                species={species}
                entry={book[species.id]}
                active={species.id === picked.id}
                onPick={() => setSelected(species.id)}
              />
            ))}
          </ul>
        )}
        {pages > 1 && <Pager page={current} pages={pages} onChange={setPage} />}
      </section>
    </>
  );
}

/** Một ô trong lưới: hình (hoặc bóng đen), viền màu theo hạng, số con đã câu, vương miện nếu từng câu cỡ khủng. */
function FishTile({
  species,
  entry,
  active,
  onPick,
}: {
  species: FishSpecies;
  entry: FishBookEntry | undefined;
  active: boolean;
  onPick: () => void;
}) {
  const m = useMessages();
  const label = entry ? nameOf(m, species.id) : `${m.fish.book.unknown} · ${m.fish.tiers[species.tier]}`;
  const className = [
    "fish-tile",
    `fish-tile--${species.tier}`,
    `rarity rarity--${rarityOf(species)}`,
    !entry && "fish-tile--unknown",
    active && "fish-tile--active",
  ].filter(Boolean);
  return (
    <li>
      <button type="button" className={className.join(" ")} aria-pressed={active} title={label} onClick={onPick}>
        <FishSprite species={species} variant={null} shadow={!entry} fit={58} />
        {entry && <span className="fish-tile__count">{entry.count}</span>}
        {entry?.record && <CrownIcon title={m.fish.book.record} className="fish-tile__crown" />}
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
function FishDetail({ species, entry }: { species: FishSpecies; entry: FishBookEntry | undefined }) {
  const m = useMessages();
  const lang = useLang();
  // Biến thể đang xem (bấm chip màu); `null` là màu thường.
  const [variant, setVariant] = useState<FishVariant | null>(null);
  const junk = species.tier === "junk";
  return (
    <div className={`fish-detail fish-detail--${species.tier}${entry ? "" : " fish-detail--unknown"}`}>
      <span className="fish-detail__art">
        <FishSprite species={species} variant={variant} shadow={!entry} fit={120} />
      </span>
      <div className="fish-detail__text">
        <strong className="fish-detail__name">{entry ? nameOf(m, species.id) : m.fish.book.unknown}</strong>
        <span className="fish-detail__tier">{m.fish.tiers[species.tier]}</span>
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
            {entry.variants.length > 0 && (
              <span className="fish-detail__variants">
                {FISH_VARIANTS.filter((key) => entry.variants.includes(key)).map((key) => (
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
            <small className="fish-detail__date">
              {fill(junk ? m.fish.book.found : m.fish.book.first, { date: formatDay(entry.first, lang) })}
            </small>
          </>
        ) : null}
        <small className="fish-detail__hint">{hintOf(m, species.id)}</small>
        {(species.only?.pond ?? []).length > 0 && (
          <span className="fish-detail__spells">
            <small>{m.fish.book.onlyPond}</small>
            {species.only!.pond!.map((key) => (
              <span key={key} className="pond-chip">
                {(m.fish.pondStyles as Record<string, { name: string }>)[key]?.name ?? key}
              </span>
            ))}
          </span>
        )}
        {spellsOf(species).length > 0 && (
          <span className="fish-detail__spells">
            <small>{m.fish.book.onlyDuring}</small>
            {spellsOf(species).map((key) => (
              <span key={key} className={`pond-chip pond-chip--${key}`}>
                {m.fish.mutations[key]}
              </span>
            ))}
          </span>
        )}
      </div>
    </div>
  );
}

/** Ao bây giờ có đột biến gì (còn bao lâu), và vài đột biến sắp tới trong ngày. */
function PondSchedule() {
  const m = useMessages();
  const lang = useLang();
  const [spells, setSpells] = useState<PondSpell[] | null>(null);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    let alive = true;
    const load = () =>
      api
        .pondSchedule()
        .then((next) => {
          if (!alive) return;
          setSpells(next);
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

  if (!spells) return null;
  const active = spells.find((s) => s.start <= now && now < s.end);
  const upcoming = spells.filter((s) => s.start > now).slice(0, UPCOMING);
  const time = (ms: number) =>
    new Date(ms).toLocaleTimeString(lang === "vi" ? "vi-VN" : "en-GB", { hour: "2-digit", minute: "2-digit" });

  return (
    <section className={`pond-now${active ? ` pond-now--${active.mutation}` : ""}`}>
      <div className="pond-now__head">
        <span className="pond-now__label">{m.fish.book.now}</span>
        <strong className="pond-now__name">{active ? m.fish.mutations[active.mutation] : m.fish.book.calm}</strong>
        {active && (
          <span className="pond-now__left">
            {fill(m.fish.book.left, { minutes: Math.max(1, Math.ceil((active.end - now) / 60_000)) })}
          </span>
        )}
      </div>
      <div className="pond-now__next">
        <span className="pond-now__label">{m.fish.book.next}</span>
        {upcoming.length === 0 ? (
          <span className="muted">{fill(m.fish.book.noneSoon, { hours: 24 })}</span>
        ) : (
          <ul className="pond-now__list">
            {upcoming.map((s) => (
              <li key={s.start} className={`pond-chip pond-chip--${s.mutation}`}>
                {fill(m.fish.book.spell, {
                  name: m.fish.mutations[s.mutation],
                  from: time(s.start),
                  to: time(s.end),
                })}
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}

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
 * Hình pixel của loài từ `rows`/`palette` trong bảng cá; `shadow` là bóng đen của loài chưa câu được. Mỗi ô pixel
 * to nguyên số lần, sao cho hình rộng không quá `fit` px; ô to từ 2 px trở lên thì vẽ hình mịn `fine` (gấp đôi điểm
 * ảnh, cùng cỡ) cho nét hơn.
 */
export function FishSprite({
  species,
  variant,
  shadow,
  fit,
}: {
  species: FishSpecies;
  variant: FishVariant | null;
  shadow: boolean;
  fit: number;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const coarse = Math.max(1, Math.min(4, Math.floor(fit / Math.max(...species.rows.map((row) => row.length)))));
  const rows = coarse >= 2 && species.fine?.length ? species.fine : species.rows;
  const width = Math.max(...rows.map((row) => row.length));
  const height = rows.length;
  const scale = rows === species.rows ? coarse : Math.max(1, Math.min(8, Math.floor(fit / width)));

  useEffect(() => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, width, height);
    const palette = variantPalette(species, variant);
    rows.forEach((row, y) => {
      for (let x = 0; x < row.length; x++) {
        const color = shadow ? SHADOW : palette[row[x]!];
        if (row[x] === "." || !color) continue;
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
      style={{ width: width * scale, height: height * scale }}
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
