import { useEffect, useState, type CSSProperties } from "react";
import {
  FISH,
  errorMessage,
  fill,
  rarityOf,
  type Kept,
  type LookKind,
  type Messages,
  type ShopItem,
  type TackleState,
} from "@tinyworld/core";
import { api } from "../api";
import { useLang, useMessages } from "../i18n";
import { FishBook, FishSprite, Pager, nameOf } from "./FishBook";

/** Số con mỗi trang trong Giỏ cá. */
const BASKET_PAGE = 20;

type Section = "book" | "basket" | "shop";
const SECTIONS: Section[] = ["book", "basket", "shop"];

/** Tab cá: chọn giữa Sổ cá, Giỏ cá và Cửa hàng. */
export function FishArea() {
  const m = useMessages();
  const [section, setSection] = useState<Section>("book");
  return (
    <>
      <div className="segments fishing__sections" role="tablist">
        {SECTIONS.map((id) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={section === id}
            className={`segment${section === id ? " segment--active" : ""}`}
            onClick={() => setSection(id)}
          >
            {m.fish.sections[id]}
          </button>
        ))}
      </div>
      {section === "book" && <FishBook />}
      {section === "basket" && <Tackle view="basket" />}
      {section === "shop" && <Tackle view="shop" />}
    </>
  );
}

/** Đọc giỏ cá và ví xu, nghe `tackle-changed`; dùng chung cho Giỏ cá và Cửa hàng. */
function Tackle({ view }: { view: "basket" | "shop" }) {
  const m = useMessages();
  const [state, setState] = useState<TackleState | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .tackle()
      .then((loaded) => alive && setState(loaded))
      .catch((e: unknown) => alive && setError(errorMessage(e)));
    const unlisten = api.onTackleChanged(setState);
    return () => {
      alive = false;
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);

  /** Chạy một lệnh trả về giỏ mới; lỗi thì hiện dưới trang như các mục Cài đặt khác. */
  const run = async (task: () => Promise<TackleState | void>) => {
    try {
      const next = await task();
      if (next) setState(next);
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  if (!state) return <p className="muted loading">{error ?? m.settings.loading}</p>;
  return (
    <>
      {view === "basket" ? <Basket state={state} run={run} /> : <Shop state={state} run={run} />}
      {error && <p className="error">{error}</p>}
    </>
  );
}

type Run = (task: () => Promise<TackleState | void>) => Promise<void>;

function Coins({ coins }: { coins: number }) {
  const m = useMessages();
  return (
    <span className="coins">
      <span className="coin" aria-hidden="true" />
      {fill(m.fish.coins, { coins })}
    </span>
  );
}

const speciesOf = (id: string) => FISH.find((species) => species.id === id);

function Basket({ state, run }: { state: TackleState; run: Run }) {
  const m = useMessages();
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [page, setPage] = useState(0);
  // Chỉ số trong giỏ (cũ nhất ở đầu); hiện con mới nhất trước.
  const rows = state.basket.map((kept, index) => ({ kept, index })).reverse();
  // Bán bớt thì số trang giảm: đang ở trang cuối thì lùi về trang còn có.
  const pages = Math.max(1, Math.ceil(rows.length / BASKET_PAGE));
  const current = Math.min(page, pages - 1);
  const shown = rows.slice(current * BASKET_PAGE, (current + 1) * BASKET_PAGE);
  // Giỏ đổi (bán, câu thêm) thì bỏ chọn, vì chỉ số có thể lệch.
  useEffect(() => setPicked(new Set()), [state.basket.length, state.basket[0]?.at]);

  const toggle = (index: number) =>
    setPicked((prev) => {
      const next = new Set(prev);
      if (!next.delete(index)) next.add(index);
      return next;
    });
  const total = (list: Kept[]) => list.reduce((sum, kept) => sum + kept.value, 0);
  const selected = [...picked].sort((a, b) => a - b);
  const selectedValue = total(selected.map((i) => state.basket[i]!).filter(Boolean));

  return (
    <section className="field">
      <div className="field__head">
        <h2 className="field__label">{m.fish.sections.basket}</h2>
        <span className="fishbook__total">
          {fill(m.fish.basket.count, { count: state.basket.length, max: state.basketMax })}
        </span>
        <Coins coins={state.coins} />
      </div>
      <p className="hint">{m.fish.basket.full}</p>
      {rows.length === 0 ? (
        <p className="hint">{m.fish.basket.empty}</p>
      ) : (
        <>
          <div className="basket__actions">
            <button
              type="button"
              className="button button--quiet basket__pick"
              onClick={() =>
                setPicked(picked.size === rows.length ? new Set() : new Set(rows.map((row) => row.index)))
              }
            >
              {picked.size === rows.length ? m.fish.basket.clearSelection : m.fish.basket.selectAll}
            </button>
            <button
              type="button"
              className="button"
              disabled={selected.length === 0}
              onClick={() => run(() => api.sellFish(selected))}
            >
              {fill(m.fish.basket.sellSelected, { count: selected.length, coins: selectedValue })}
            </button>
            <button type="button" className="button button--primary" onClick={() => run(() => api.sellFish(null))}>
              {fill(m.fish.basket.sellAll, { coins: total(state.basket) })}
            </button>
          </div>
          <ul className="basket">
            {shown.map(({ kept, index }) => (
              <BasketRow key={`${kept.at}:${index}`} kept={kept} on={picked.has(index)} onToggle={() => toggle(index)} />
            ))}
          </ul>
          {pages > 1 && <Pager page={current} pages={pages} onChange={setPage} />}
        </>
      )}
      <small className="hint">{fill(m.fish.basket.earned, { coins: state.earned })}</small>
    </section>
  );
}

function BasketRow({ kept, on, onToggle }: { kept: Kept; on: boolean; onToggle: () => void }) {
  const m = useMessages();
  const lang = useLang();
  const species = speciesOf(kept.id);
  const time = new Date(kept.at).toLocaleString(lang === "vi" ? "vi-VN" : "en-GB", {
    hour: "2-digit",
    minute: "2-digit",
    day: "2-digit",
    month: "2-digit",
  });
  return (
    <li>
      <label className={`basket-row rarity rarity--${species ? rarityOf(species) : "white"}${on ? " basket-row--on" : ""}`}>
        <input
          className="checkbox"
          type="checkbox"
          checked={on}
          aria-label={m.fish.basket.select}
          onChange={onToggle}
        />
        <span className="basket-row__art">
          {species && <FishSprite species={species} variant={kept.variant} shadow={false} fit={52} />}
        </span>
        <span className="basket-row__text">
          <strong>{nameOf(m, kept.id)}</strong>
          <small>
            {kept.size !== null && fill(m.fish.basket.size, { size: Math.floor(kept.size) })}
            {kept.size !== null && " · "}
            {kept.shadow > 0 && `${fill(m.fish.basket.shadow, { shadow: kept.shadow })} · `}
            {fill(m.fish.basket.caught, { time })}
          </small>
        </span>
        <span className="basket-row__badges">
          {kept.variant && <span className={`variant variant--${kept.variant}`}>{m.fish.variants[kept.variant]}</span>}
          {kept.record && <span className="variant variant--record">{m.fish.basket.record}</span>}
        </span>
        <span className="basket-row__value">{fill(m.fish.basket.value, { coins: kept.value })}</span>
      </label>
    </li>
  );
}

/** Màu minh hoạ cho mỗi cần (thân, phao) và mỗi hồ (nước, bờ); chỉ để vẽ ô màu. */
const ROD_COLORS: Record<string, [string, string]> = {
  wood: ["#a8743c", "#e8453c"],
  bamboo: ["#8fb85a", "#f2e8c9"],
  lantern: ["#c8322f", "#ffd24a"],
  pro: ["#3a4452", "#d8dde6"],
  gold: ["#f2c23c", "#ffe58a"],
  dragon: ["#7a2fb8", "#f4ecff"],
  candy: ["#ff6b8a", "#ffffff"],
  sakura: ["#f7a8c4", "#ffd9e6"],
  carrot: ["#ff8a2a", "#7ccf4a"],
  coral: ["#ff7a6b", "#ffb347"],
  crystal: ["#7fd8ff", "#c9f1ff"],
  star: ["#5a63d8", "#ffe36a"],
  duck: ["#e6ee3a", "#ffd23a"],
  broom: ["#7a5a3a", "#e8741a"],
  xmas: ["#2e7a3e", "#d02a2a"],
  rainbow: ["#e04a4a", "#4a9ae0"],
  cat: ["#f0a0c0", "#8a7ad8"],
  sunflower: ["#5a9a3a", "#f8c820"],
  thunder: ["#3a2a6a", "#fff07a"],
  frost: ["#9ad4f0", "#ffffff"],
  music: ["#f4f0e8", "#1a1a1e"],
};
const POND_COLORS: Record<string, [string, string]> = {
  lotus: ["#2f7f8f", "#ff9fc4"],
  stone: ["#4a6a86", "#8a93a6"],
  swamp: ["#3f5f2f", "#c9e85a"],
  sea: ["#1f7fd0", "#f2dca0"],
  river: ["#3a8fd0", "#8a6a3a"],
  falls: ["#5ab8e8", "#e8f6ff"],
  ice: ["#a8dcf0", "#ffffff"],
  bamboo: ["#3f8a5a", "#9ad06a"],
  sakura: ["#6a8fc8", "#ffc2d8"],
  oasis: ["#2fb0b8", "#e8c46a"],
  galaxy: ["#1a1a4a", "#b884ff"],
  lava: ["#c8321a", "#ffa63a"],
  rice: ["#8cc4a8", "#d8b440"],
  tet: ["#74d0d4", "#f8d040"],
  autumn: ["#7ab8c4", "#c8462a"],
  candy: ["#f8a8c8", "#d8a060"],
  spooky: ["#3a5a52", "#7af0c8"],
  jungle: ["#1e6a5a", "#3e9a3e"],
};

function Shop({ state, run }: { state: TackleState; run: Run }) {
  const m = useMessages();
  return (
    <>
      <div className="shop__wallet">
        <Coins coins={state.coins} />
      </div>
      <ShopSection kind="rod" items={state.rods} equipped={state.rod} coins={state.coins} run={run} />
      <ShopSection kind="pond" items={state.ponds} equipped={state.pond} coins={state.coins} run={run} />
      <small className="hint">{m.fish.shop.previewHint}</small>
    </>
  );
}

function lookText(m: Messages, kind: LookKind, id: string): { name: string; desc: string } {
  const table = (kind === "rod" ? m.fish.rods : m.fish.pondStyles) as Record<string, { name: string; desc: string }>;
  return table[id] ?? { name: id, desc: "" };
}

function ShopSection({
  kind,
  items,
  equipped,
  coins,
  run,
}: {
  kind: LookKind;
  items: ShopItem[];
  equipped: string;
  coins: number;
  run: Run;
}) {
  const m = useMessages();
  return (
    <section className="field">
      <h2 className="field__label">{kind === "rod" ? m.fish.shop.rods : m.fish.shop.ponds}</h2>
      <p className="hint">{kind === "rod" ? m.fish.shop.rodsHint : m.fish.shop.pondsHint}</p>
      <ul className="shop">
        {items.map((item) => {
          const text = lookText(m, kind, item.id);
          const [a, b] = (kind === "rod" ? ROD_COLORS : POND_COLORS)[item.id] ?? ["#7d8fb3", "#dbe3f6"];
          const inUse = item.id === equipped;
          const missing = item.price - coins;
          return (
            <li key={item.id} className={`shop-card${inUse ? " shop-card--active" : ""}`}>
              <span
                className={`swatch swatch--${kind}`}
                style={{ "--a": a, "--b": b } as CSSProperties}
                aria-hidden="true"
              />
              <span className="shop-card__text">
                <strong>{text.name}</strong>
                <small>{text.desc}</small>
                <span className="shop-card__price">
                  {inUse
                    ? m.fish.shop.equipped
                    : item.owned
                      ? m.fish.shop.owned
                      : item.price === 0
                        ? m.fish.shop.free
                        : fill(m.fish.shop.price, { coins: item.price })}
                </span>
              </span>
              <span className="shop-card__buttons">
                {!item.owned && (
                  <button
                    type="button"
                    className="button button--primary"
                    disabled={missing > 0}
                    title={missing > 0 ? fill(m.fish.shop.needCoins, { coins: missing }) : undefined}
                    onClick={() => run(() => api.buyLook(kind, item.id))}
                  >
                    {missing > 0 ? fill(m.fish.shop.needCoins, { coins: missing }) : m.fish.shop.buy}
                  </button>
                )}
                {item.owned && !inUse && (
                  <button type="button" className="button" onClick={() => run(() => api.equipLook(kind, item.id))}>
                    {m.fish.shop.equip}
                  </button>
                )}
                {!item.owned && (
                  <button
                    type="button"
                    className="button button--quiet"
                    onClick={() => run(() => api.previewLook(kind, item.id))}
                  >
                    {m.fish.shop.preview}
                  </button>
                )}
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
