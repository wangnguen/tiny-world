import { useEffect, useRef, useState } from "react";
import {
  FISH,
  errorMessage,
  fill,
  type FishBook as Book,
  type FishBookEntry,
  type FishSpecies,
  type FishVariant,
  type Lang,
  type Messages,
} from "@tinyworld/core";
import { api } from "../api";
import { useLang, useMessages } from "../i18n";

/** Mỗi ô pixel của hình cá vẽ thành chừng này CSS pixel; cá to nhất (35 ô) vừa khít thẻ. */
const SCALE = 3;
/** Màu bóng của loài chưa câu được. */
const SHADOW = "#05080f";

const FISHES = FISH.filter((species) => species.tier !== "junk");
const JUNK = FISH.filter((species) => species.tier === "junk");

/** Tab Sổ cá: các loài pet đã câu được, loài chưa câu chỉ hiện bóng đen và gợi ý. */
export function FishBook() {
  const m = useMessages();
  const [book, setBook] = useState<Book | null>(null);
  const [error, setError] = useState<string | null>(null);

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
  const fishCount = caught(FISHES);
  const junkCount = caught(JUNK);

  return (
    <>
      <section className="field">
        <div className="field__head">
          <h2 className="field__label">
            <HookIcon />
            {m.settings.tabs.fishbook}
          </h2>
          <span className="fishbook__total">{fill(m.fish.book.species, { caught: fishCount, total: FISHES.length })}</span>
        </div>
        {fishCount + junkCount === 0 && <p className="hint">{m.fish.book.empty}</p>}
        <ul className="fishbook">
          {FISHES.map((species) => (
            <FishCard key={species.id} species={species} entry={book[species.id]} />
          ))}
        </ul>
      </section>
      <section className="field">
        <div className="field__head">
          <h2 className="field__label">{m.fish.book.junk}</h2>
          <span className="fishbook__total">{fill(m.fish.book.junkCount, { caught: junkCount, total: JUNK.length })}</span>
        </div>
        <ul className="fishbook">
          {JUNK.map((species) => (
            <FishCard key={species.id} species={species} entry={book[species.id]} />
          ))}
        </ul>
      </section>
    </>
  );
}

function FishCard({ species, entry }: { species: FishSpecies; entry: FishBookEntry | undefined }) {
  const m = useMessages();
  const lang = useLang();
  // Biến thể đang xem (bấm vào chip màu dưới thẻ); `null` là màu thường.
  const [variant, setVariant] = useState<FishVariant | null>(null);
  const name = m.fish.names[species.id as keyof Messages["fish"]["names"]] ?? species.id;
  const hint = m.fish.hints[species.id as keyof Messages["fish"]["hints"]] ?? "";
  const tier = m.fish.tiers[species.tier];

  if (!entry) {
    return (
      <li className={`fish-card fish-card--${species.tier} fish-card--unknown`}>
        <FishSprite species={species} variant={null} shadow />
        <strong className="fish-card__name">{m.fish.book.unknown}</strong>
        <span className="fish-card__tier">{tier}</span>
        <small className="fish-card__hint">{hint}</small>
      </li>
    );
  }

  const junk = species.tier === "junk";
  return (
    <li className={`fish-card fish-card--${species.tier}`}>
      <FishSprite species={species} variant={variant} shadow={false} />
      <strong className="fish-card__name">{name}</strong>
      <span className="fish-card__tier">{tier}</span>
      <span className="fish-card__stat">{fill(junk ? m.fish.book.countJunk : m.fish.book.count, { count: entry.count })}</span>
      {entry.best !== null && (
        <span className={entry.record ? "fish-card__stat fish-card__best--record" : "fish-card__stat"}>
          {entry.record && <CrownIcon title={m.fish.book.record} />}
          {fill(m.fish.book.best, { size: Math.floor(entry.best) })}
        </span>
      )}
      {entry.variants.length > 0 && (
        <span className="fish-card__variants">
          {entry.variants.map((key) => (
            <button
              key={key}
              type="button"
              className={`variant variant--${key}${variant === key ? " variant--active" : ""}`}
              aria-pressed={variant === key}
              title={m.fish.variants[key]}
              onClick={() => setVariant(variant === key ? null : key)}
            >
              {m.fish.variants[key]}
            </button>
          ))}
        </span>
      )}
      <small className="fish-card__date">
        {fill(junk ? m.fish.book.found : m.fish.book.first, { date: formatDay(entry.first, lang) })}
      </small>
    </li>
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

/** Hình pixel của loài từ `rows`/`palette` trong fish.json; `shadow` là bóng đen của loài chưa câu được. */
function FishSprite({ species, variant, shadow }: { species: FishSpecies; variant: FishVariant | null; shadow: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const width = Math.max(...species.rows.map((row) => row.length));
  const height = species.rows.length;

  useEffect(() => {
    const ctx = canvas.current?.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, width, height);
    const palette = { ...species.palette, ...(variant ? species.variants?.[variant] : undefined) };
    species.rows.forEach((row, y) => {
      for (let x = 0; x < row.length; x++) {
        const color = shadow ? SHADOW : palette[row[x]!];
        if (row[x] === "." || !color) continue;
        ctx.fillStyle = color;
        ctx.fillRect(x, y, 1, 1);
      }
    });
  }, [species, variant, shadow, width, height]);

  return (
    <span className="fish-card__art">
      <canvas ref={canvas} width={width} height={height} style={{ width: width * SCALE, height: height * SCALE }} />
    </span>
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

/** Vương miện cạnh cỡ con to nhất khi đó là cỡ khủng. */
function CrownIcon({ title }: { title: string }) {
  return (
    <svg className="icon--crown" viewBox="0 0 16 12" role="img" aria-label={title}>
      <title>{title}</title>
      <path d="M1 3l3.5 3L8 1l3.5 5L15 3l-1.5 8h-11z" />
    </svg>
  );
}
