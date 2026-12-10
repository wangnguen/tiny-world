import { useEffect, useMemo, useRef, useState } from "react";
import { fold } from "@tinyworld/core";
import { fill, useLang, useMessages } from "../i18n";
import { supportedEmoji } from "./emojiSupport";

type Emoji = (typeof import("emojibase-data/en/compact.json").default)[number];
type EmojiMessages = typeof import("emojibase-data/en/messages.json").default;

const loadCatalog = {
  en: () => Promise.all([import("emojibase-data/en/compact.json"), import("emojibase-data/en/messages.json")]),
  vi: () => Promise.all([import("emojibase-data/vi/compact.json"), import("emojibase-data/vi/messages.json")]),
};

/** Emoji font của máy vẽ được (dò một lần, cho mọi lần mở bộ chọn). */
let drawable: Promise<((hexcode: string) => boolean) | null> | undefined;
const loadDrawable = () =>
  (drawable ??= import("emojibase-data/versions/emoji.json").then((versions) => supportedEmoji(versions.default)));

export function NoteEmojiPanel({ onPick }: { onPick: (unicode: string) => void }) {
  const lang = useLang();
  const t = useMessages().notes.emojiPicker;
  const [catalog, setCatalog] = useState<{ lang: typeof lang; emojis: Emoji[]; groups: EmojiMessages["groups"] }>();
  const [failed, setFailed] = useState(false);
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState("0");
  const [variants, setVariants] = useState<Emoji | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const back = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    let active = true;
    setFailed(false);
    Promise.all([loadCatalog[lang](), loadDrawable()]).then(
      ([[data, labels], draws]) => {
        if (!active) return;
        const ok = draws ?? (() => true);
        // Bộ dữ liệu còn có 26 ký tự chỉ thị vùng riêng lẻ dùng để ghép cờ. Emoji (và tông da) máy không vẽ được thì bỏ.
        const emojis = data.default
          .filter((emoji) => emoji.group !== undefined && ok(emoji.hexcode))
          .map((emoji) => (emoji.skins ? { ...emoji, skins: emoji.skins.filter((skin) => ok(skin.hexcode)) } : emoji));
        setCatalog({ lang, emojis, groups: labels.default.groups });
      },
      () => {
        if (active) setFailed(true);
      },
    );
    return () => { active = false; };
  }, [lang]);

  const entries = useMemo(() => (catalog?.emojis ?? []).map((emoji) => ({
    emoji,
    keywords: fold([emoji.label, ...(emoji.tags ?? [])].join(" ")),
  })), [catalog]);
  const words = fold(query).split(" ").filter(Boolean);
  const results = variants
    ? [variants, ...(variants.skins ?? [])]
    : entries.filter(({ emoji, keywords }) => words.length
      ? words.every((word) => keywords.includes(word)) || emoji.unicode === query.trim()
      : group === "all" || String(emoji.group) === group,
    ).map(({ emoji }) => emoji);

  useEffect(() => {
    list.current?.scrollTo({ top: 0 });
    if (variants) back.current?.focus();
  }, [group, query, variants]);

  const ready = catalog?.lang === lang;
  return (
    <div className="rich__emoji-panel" role="group" aria-label={t.label}>
      {variants ? (
        <button
          ref={back}
          type="button"
          className="rich__emoji-back"
          onClick={() => {
            setVariants(null);
            requestAnimationFrame(() => search.current?.focus());
          }}
        >
          ← {variants.label}
        </button>
      ) : (
        <div className="rich__emoji-filters">
          <input
            ref={search}
            type="search"
            aria-label={t.search}
            placeholder={t.search}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              if (event.key === "ArrowDown") {
                event.preventDefault();
                list.current?.querySelector("button")?.focus();
              } else if (event.key === "Enter") {
                event.preventDefault();
                event.stopPropagation();
                if (results[0] && ready) onPick(results[0].unicode);
              }
            }}
            autoFocus
          />
          <select
            aria-label={t.category}
            value={group}
            disabled={!ready || Boolean(words.length)}
            onChange={(event) => setGroup(event.target.value)}
          >
            <option value="all">{t.all}</option>
            {catalog?.groups.map((category) => (
              <option key={category.key} value={category.order}>{category.message}</option>
            ))}
          </select>
        </div>
      )}
      <div className="rich__emoji-results" ref={list}>
        {ready && results.length ? (
          <div className="rich__emoji-grid">
            {results.map((emoji) => (
              <div className="rich__emoji-cell" key={emoji.hexcode}>
                <button
                  type="button"
                  className="rich__tool rich__emoji-choice"
                  title={emoji.label}
                  aria-label={emoji.label}
                  onClick={() => onPick(emoji.unicode)}
                >
                  {emoji.unicode}
                </button>
                {!variants && Boolean(emoji.skins?.length) && (
                  <button
                    type="button"
                    className="rich__emoji-variants"
                    aria-label={fill(t.variants, { emoji: emoji.label })}
                    title={fill(t.variants, { emoji: emoji.label })}
                    onClick={() => setVariants(emoji)}
                  />
                )}
              </div>
            ))}
          </div>
        ) : (
          <p className="rich__emoji-status" role="status">{failed ? t.failed : ready ? t.empty : t.loading}</p>
        )}
      </div>
    </div>
  );
}
