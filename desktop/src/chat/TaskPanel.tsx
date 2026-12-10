import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent, type WheelEvent } from "react";
import {
  TASK_COMMANDS,
  errorMessage,
  fill,
  fold,
  taskNames,
  type Lang,
  type TaskCommand,
  type TaskOption,
  type TaskTargets,
} from "@tinyworld/core";
import { api } from "../api";
import { useMessages } from "../i18n";
import { MESSAGE_MAX } from "./prompt";

/** Việc giao được gần đây (hàng Gần đây), lưu trên máy (WebView2 của khung chat). */
const RECENT_KEY = "tinyworld.tasks.recent";
/** Hàng Gần đây giữ chừng này việc khác nhau. */
const RECENT_MAX = 12;
/** Câu đã gõ (cả câu không hiểu), ↑↓ trong ô nhập để gõ lại. */
const HISTORY_KEY = "tinyworld.tasks.history";
/** ↑ lùi lại được tối đa chừng này câu. */
const HISTORY_MAX = 50;
/** Bảng gợi ý hiện tối đa chừng này ứng dụng, trang web. */
const MENU_MAX = 8;
/** Gõ "/" kèm chừng này chữ trở lên thì bảng lệnh gợi ý cả ứng dụng, trang web trùng tên. */
const MENU_TARGET_QUERY = 2;
/** Đọc lại danh sách ứng dụng trên máy sau chừng này ms. */
const TARGETS_MS = 60_000;
/** Chữ "Đã chép" hiện chừng này ms. */
const COPIED_MS = 1500;

interface TaskEntry {
  id: number;
  kind: "user" | "pet" | "note" | "image";
  text: string;
  /** Câu pet không hiểu việc: lệnh gợi ý. */
  suggest?: TaskCommand[];
  /** Chưa rõ mở app nào: tên các app, bấm là mở app đó. */
  choices?: string[];
  /** Nút kèm câu trả lời (huỷ từng hẹn của `/hen`): bấm là giao luôn lệnh của nút. */
  options?: TaskOption[];
  /** Lệnh của các nút đã bấm (hẹn đã huỷ): bỏ hàng đó khỏi danh sách. */
  used?: string[];
  /** Ảnh chụp màn hình (`kind: "image"`): ảnh PNG dạng `data:`. */
  src?: string;
}

/** Một dòng trong bảng gợi ý: lệnh "/" hay ứng dụng, trang web. */
type MenuItem = {
  key: string;
  label: string;
  detail: string;
} & ({ command: TaskCommand } | { run: string });

function loadList(key: string): string[] {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(list) ? list.filter((t): t is string => typeof t === "string") : [];
  } catch {
    return [];
  }
}

function saveList(key: string, list: string[]) {
  try {
    localStorage.setItem(key, JSON.stringify(list));
  } catch (e) {
    console.warn("Không lưu được việc đã giao:", e);
  }
}

/** `text` lên đầu `list` (bỏ chỗ cũ), giữ tối đa `max` câu. */
const pushFront = (list: string[], text: string, max: number) => [text, ...list.filter((t) => t !== text)].slice(0, max);

/** Lệnh gần giống câu `text` không hiểu: chung chữ với tên, mô tả lệnh; không có thì vài lệnh hay dùng nhất. */
function suggestFor(text: string, lang: Lang, titleOf: (c: TaskCommand) => string): TaskCommand[] {
  const words = fold(text.replace(/^\//, "")).split(" ").filter((w) => w.length >= 2);
  const scored = TASK_COMMANDS.map((command) => {
    const haystack = fold(`${taskNames(command).join(" ")} ${titleOf(command)} ${command.names[lang]}`);
    return { command, score: words.filter((w) => haystack.includes(w) || w.includes(command.names[lang])).length };
  }).filter((s) => s.score > 0);
  scored.sort((a, b) => b.score - a.score);
  const picked = scored.slice(0, 4).map((s) => s.command);
  return picked.length > 0 ? picked : TASK_COMMANDS.filter((c) => ["yt", "app", "web", "vol"].includes(c.id));
}

/** Ảnh PNG dạng `data:` thành `Blob` để chép (không `fetch`: CSP chỉ cho `ipc:`). */
function pngBlob(src: string): Blob {
  const bytes = atob(src.slice(src.indexOf(",") + 1));
  const data = new Uint8Array(bytes.length);
  for (let i = 0; i < bytes.length; i++) data[i] = bytes.charCodeAt(i);
  return new Blob([data], { type: "image/png" });
}

/** Lăn chuột dọc trên hàng Gần đây thì cuộn ngang. */
function scrollSideways(event: WheelEvent<HTMLDivElement>) {
  if (Math.abs(event.deltaY) > Math.abs(event.deltaX)) event.currentTarget.scrollLeft += event.deltaY;
}

/**
 * Tab Giao việc của khung chat: gõ lệnh "/" (bảng lệnh hiện ra, lọc theo chữ gõ) hay câu tự nhiên ("mở ytb"); `/app`,
 * `/web` gợi ý ứng dụng trên máy và trang web quen. Pet làm ngay trên máy (command `run_command`), không qua AI. Hàng
 * Gần đây nhớ các việc đã giao, bấm là làm lại; ↑↓ trong ô nhập gõ lại câu trước. `/chup` xong thì ảnh hiện ở đây để
 * chép.
 */
export function TaskPanel({
  name,
  lang,
  active,
  ready,
  filled,
}: {
  name: string;
  lang: Lang;
  active: boolean;
  ready: boolean;
  /** Chữ điền sẵn vào ô nhập (nút hẹn giờ cạnh pet); `key` mới là điền lại. */
  filled?: { text: string; key: number } | null;
}) {
  const m = useMessages();
  const [entries, setEntries] = useState<TaskEntry[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const [recent, setRecent] = useState(() => loadList(RECENT_KEY));
  const [targets, setTargets] = useState<TaskTargets | null>(null);
  const [highlight, setHighlight] = useState(0);
  /** Đã bấm Esc đóng bảng gợi ý cho đúng chữ này (hay đang xem lại câu cũ bằng ↑↓). */
  const [dismissed, setDismissed] = useState<string | null>(null);
  /** Ảnh vừa chép (id), hiện chữ "Đã chép"; `-id` là chép lỗi. */
  const [copied, setCopied] = useState<number | null>(null);
  const history = useRef(loadList(HISTORY_KEY));
  /** Đang xem câu thứ mấy của `history` bằng ↑↓ (`null`: đang gõ câu mới, giữ ở `draft`). */
  const browsing = useRef<number | null>(null);
  const draft = useRef("");
  const targetsAt = useRef(0);
  const nextId = useRef(1);
  const box = useRef<HTMLTextAreaElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const options = useRef<(HTMLButtonElement | null)[]>([]);
  const argumentHintId = useId();
  const titleOf = (command: TaskCommand) => m.tasks.commands[command.id as keyof typeof m.tasks.commands]?.title ?? command.id;
  /** Chữ thêm sau lệnh ("từ khoá", "+ | - | tắt"); lệnh không cần thêm chữ thì rỗng. */
  const argsOf = (command: TaskCommand) => {
    const text = m.tasks.commands[command.id as keyof typeof m.tasks.commands];
    return text && "args" in text ? text.args : "";
  };
  const slash = (command: TaskCommand) => `/${command.names[lang]}`;
  const argumentSyntax = (command: TaskCommand) => {
    const args = argsOf(command);
    if (!args || command.arg === "none") return "";
    return command.arg === "required" ? `<${args}>` : `[${args}]`;
  };
  const commandSyntax = (command: TaskCommand) => [slash(command), argumentSyntax(command)].filter(Boolean).join(" ");
  const commandNamed = (typed: string) => TASK_COMMANDS.find((c) => taskNames(c).includes(fold(typed)));
  const bareName = /^\/(\S+)$/.exec(input.trim())?.[1];
  const bareCommand = bareName ? commandNamed(bareName) : undefined;
  const argumentHint = bareCommand ? argumentSyntax(bareCommand) : "";
  const argumentRequired = bareCommand?.arg === "required";

  useEffect(() => {
    if (active) box.current?.focus();
  }, [active]);

  useEffect(() => {
    if (!filled) return;
    browsing.current = null;
    setDismissed(null);
    setInput(filled.text);
    // Đặt con trỏ cuối chữ sau khi ô nhập đã có chữ mới.
    requestAnimationFrame(() => {
      const el = box.current;
      if (!el) return;
      el.focus();
      el.setSelectionRange(filled.text.length, filled.text.length);
    });
  }, [filled]);

  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [entries, busy]);

  const add = (entry: Omit<TaskEntry, "id">) => setEntries((list) => [...list, { id: nextId.current++, ...entry }]);

  useEffect(() => {
    let alive = true;
    const stop = api.onTaskImage((image) => {
      if (alive) add({ kind: "image", text: image.path, src: image.src });
    });
    return () => {
      alive = false;
      stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  /** Danh sách ứng dụng, trang web cho `/app`, `/web`, "mở ...": đọc khi cần, cũ quá thì đọc lại. */
  const wantTargets = () => {
    if (Date.now() - targetsAt.current < TARGETS_MS) return;
    targetsAt.current = Date.now();
    api
      .taskTargets()
      .then((next) => {
        setTargets(next);
        // Chưa quét xong ứng dụng trên máy: lần gõ sau hỏi lại.
        if (!next.ready) targetsAt.current = 0;
      })
      .catch((e: unknown) => console.warn("Không đọc được danh sách ứng dụng:", errorMessage(e)));
  };

  /**
   * Ứng dụng, trang web có một chữ trong tên bắt đầu bằng `query` ("tel": Telegram, không lấy Intel), gõ dài thì chứa
   * `query` ở đâu cũng được; trùng đầu tên lên trước.
   */
  const matching = (pool: { name: string; group: string }[], query: string, prefix: (group: string) => string) => {
    const q = fold(query);
    const hit = (name: string) => {
      const f = fold(name);
      return !q || f.startsWith(q) || f.split(/[^a-z0-9]+/).some((w) => w.startsWith(q)) || (q.length >= 4 && f.includes(q));
    };
    return pool
      .filter((p) => hit(p.name))
      .sort((a, b) => Number(!fold(a.name).startsWith(q)) - Number(!fold(b.name).startsWith(q)))
      .slice(0, MENU_MAX)
      .map((p): MenuItem => ({ key: `${p.group}:${p.name}`, label: p.name, detail: p.group, run: `${prefix(p.group)}${p.name}` }));
  };

  const menu = useMemo((): { title: string; items: MenuItem[] } | null => {
    if (dismissed === input) return null;
    const apps = (targets?.apps ?? []).map((n) => ({ name: n, group: m.tasks.apps }));
    const sites = (targets?.sites ?? []).map((n) => ({ name: n, group: m.tasks.sites }));
    const opener = (group: string) => (group === m.tasks.apps ? "/app " : "/web ");
    // Đang gõ tên lệnh: "/", "/y", "/amlu"; gõ đủ chữ thì thêm ứng dụng, trang web trùng tên ("/tele", "/zal").
    const naming = /^\/(\S*)$/.exec(input);
    if (naming) {
      const query = fold(naming[1] ?? "");
      const commands = TASK_COMMANDS.filter(
        (c) => !query || taskNames(c).some((n) => n.startsWith(query)) || fold(titleOf(c)).includes(query),
      ).map((c): MenuItem => ({ key: c.id, label: commandSyntax(c), detail: titleOf(c), command: c }));
      const others = query.length >= MENU_TARGET_QUERY ? matching([...sites, ...apps], query, opener) : [];
      const items = [...commands, ...others];
      return items.length > 0 ? { title: m.tasks.menuHint, items } : null;
    }
    // Đã có lệnh `/app`, `/web` (hay câu "mở ...", "open ..."): gợi ý ứng dụng, trang web theo chữ gõ sau đó.
    const argument = /^\/(\S+)\s+(.*)$/.exec(input);
    const command = argument && commandNamed(argument[1] ?? "");
    const natural = /^(mở|mo|open|bật|bat)\s+(.*)$/i.exec(input);
    let items: MenuItem[];
    if (argument && (command?.id === "app" || command?.id === "web")) {
      const prefix = `/${argument[1]} `;
      items = matching(command.id === "app" ? apps : sites, argument[2] ?? "", () => prefix);
    } else if (natural && (natural[2] ?? "").trim().length > 0) {
      const prefix = `${natural[1]} `;
      items = matching([...sites, ...apps], natural[2] ?? "", () => prefix);
    } else {
      return null;
    }
    return items.length > 0 ? { title: m.tasks.typeMore, items } : null;
    // `m`, `lang` đổi thì `titleOf`, `slash` đổi theo.
  }, [input, targets, dismissed, m, lang]);

  useEffect(() => {
    setHighlight(0);
    const named = /^\/(\S+)/.exec(input);
    const command = named && commandNamed(named[1] ?? "");
    if (
      (named && (command?.id === "app" || command?.id === "web" || (!command && (named[1] ?? "").length >= MENU_TARGET_QUERY))) ||
      /^(mở|mo|open|bật|bat)\s+\S/i.test(input)
    ) {
      wantTargets();
    }
  }, [input]);

  // Dòng đang sáng luôn nằm trong khung bảng gợi ý (↑↓ qua dòng bị khuất thì cuộn theo).
  useEffect(() => {
    options.current[highlight]?.scrollIntoView({ block: "nearest" });
  }, [highlight, menu]);

  const saveRecent = (next: string[]) => {
    saveList(RECENT_KEY, next);
    setRecent(next);
  };

  /** Giao việc `raw`. `shown`: chữ hiện ở câu của người dùng thay cho lệnh (nút bấm), không lưu vào lịch sử gõ. */
  const run = async (raw: string, shown?: string) => {
    const text = raw.trim().slice(0, MESSAGE_MAX);
    if (!text || busy || !ready) return;
    setInput("");
    setDismissed(null);
    browsing.current = null;
    if (shown === undefined) {
      history.current = pushFront(history.current, text, HISTORY_MAX);
      saveList(HISTORY_KEY, history.current);
    }
    add({ kind: "user", text: shown ?? text });
    setBusy(true);
    try {
      const outcome = await api.runCommand(text);
      if (outcome.handled) {
        add({
          kind: "pet",
          text: outcome.reply,
          ...(outcome.choices.length > 0 ? { choices: outcome.choices } : {}),
          ...(outcome.options.length > 0 ? { options: outcome.options } : {}),
        });
        if (!outcome.failed) saveRecent(pushFront(loadList(RECENT_KEY), text, RECENT_MAX));
      } else {
        add({ kind: "pet", text: m.tasks.notUnderstood, suggest: suggestFor(text, lang, titleOf) });
      }
    } catch (e) {
      add({ kind: "note", text: errorMessage(e) });
    } finally {
      setBusy(false);
      box.current?.focus();
    }
  };

  const fillDraft = (text: string) => {
    browsing.current = null;
    setDismissed(null);
    setInput(text);
    requestAnimationFrame(() => {
      const el = box.current;
      if (el?.value !== text) return;
      el.focus();
      el.setSelectionRange(text.length, text.length);
    });
  };

  const selectCommand = (command: TaskCommand) => {
    if (command.arg === "none") void run(slash(command));
    else fillDraft(`${slash(command)} `);
  };

  const pick = (item: MenuItem) => {
    if ("command" in item) selectCommand(item.command);
    else void run(item.run);
  };

  const submitInput = () => {
    if (argumentRequired) {
      if (!/\s$/.test(input)) fillDraft(`${input} `);
      return;
    }
    void run(input);
  };

  /** ↑ (`step` 1) lùi về câu đã gõ trước, ↓ tới câu sau; qua câu mới nhất thì trả lại câu đang gõ dở. */
  const recall = (step: 1 | -1) => {
    const list = history.current;
    const at = browsing.current;
    const next = (at ?? -1) + step;
    if (next >= list.length || (at === null && step < 0)) return false;
    if (at === null) draft.current = input;
    const text = next < 0 ? draft.current : (list[next] ?? "");
    browsing.current = next < 0 ? null : next;
    // Câu cũ có thể là "/app zalo": không bật bảng gợi ý lúc đang lật.
    setDismissed(next < 0 ? null : text);
    setInput(text);
    return true;
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing) return;
    const items = menu?.items ?? [];
    const arrow = event.key === "ArrowUp" ? 1 : event.key === "ArrowDown" ? -1 : 0;
    if (arrow !== 0 && !input.includes("\n") && (browsing.current !== null || items.length === 0)) {
      if (recall(arrow)) event.preventDefault();
      return;
    }
    if (arrow !== 0 && items.length > 0) {
      event.preventDefault();
      setHighlight((h) => (h - arrow + items.length) % items.length);
      return;
    }
    if (items.length > 0 && event.key === "Escape") {
      event.preventDefault();
      setDismissed(input);
      return;
    }
    if ((event.key === "Enter" && !event.shiftKey) || (event.key === "Tab" && items.length > 0)) {
      event.preventDefault();
      const item = items[Math.min(highlight, items.length - 1)];
      // Đã gõ đủ tên lệnh không bắt buộc thêm chữ ("/vol", "/nhac"): Enter là làm luôn.
      if (event.key === "Enter" && highlight === 0 && bareCommand && !argumentRequired) {
        submitInput();
        return;
      }
      // Bảng lệnh đang mở thì Enter chọn dòng đang sáng; bảng ứng dụng thì chọn nếu đã dò bằng mũi tên hoặc Tab.
      if (item && (event.key === "Tab" || (input.startsWith("/") && !/\s/.test(input)) || highlight > 0)) {
        pick(item);
      } else {
        submitInput();
      }
    }
  };

  const copyImage = async (entry: TaskEntry) => {
    if (!entry.src) return;
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": pngBlob(entry.src) })]);
      setCopied(entry.id);
    } catch (e) {
      console.warn("Không chép được ảnh:", errorMessage(e));
      setCopied(-entry.id);
    }
    window.setTimeout(() => setCopied((shown) => (Math.abs(shown ?? 0) === entry.id ? null : shown)), COPIED_MS);
  };

  return (
    <div className="chat__pane" hidden={!active}>
      {recent.length > 0 && (
        <div className="recent">
          <span className="recent__title">{m.tasks.recent}</span>
          <div className="recent__list" onWheel={scrollSideways}>
            {recent.map((text) => (
              <span key={text} className="recent__item">
                <button type="button" className="recent__run" disabled={busy || !ready} title={text} onClick={() => void run(text)}>
                  {text}
                </button>
                <button
                  type="button"
                  className="recent__x"
                  aria-label={`${m.tasks.forget}: ${text}`}
                  title={m.tasks.forget}
                  onClick={() => saveRecent(recent.filter((t) => t !== text))}
                >
                  <svg viewBox="0 0 12 12" aria-hidden="true">
                    <path d="M3 3l6 6M9 3l-6 6" />
                  </svg>
                </button>
              </span>
            ))}
          </div>
          <button
            type="button"
            className="recent__clear"
            aria-label={m.tasks.clearRecent}
            title={m.tasks.clearRecent}
            onClick={() => saveRecent([])}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 8.5h5.8l.6-8.5" />
            </svg>
          </button>
        </div>
      )}
      <section className="chat__list" aria-live="polite">
        {entries.length === 0 && (
          <div className="chat__empty tasks__empty">
            <div className="chat__hello">
              <strong>{fill(m.tasks.hello, { name })}</strong>
              <span>{m.tasks.intro}</span>
            </div>
            <div className="tasks__can">
              <span className="tasks__can-title">{m.tasks.can}</span>
              <ul className="tasks__commands">
                {TASK_COMMANDS.map((command) => {
                  const args = argumentSyntax(command);
                  return (
                    <li key={command.id}>
                      <button
                        type="button"
                        className="tasks__command"
                        title={`${commandSyntax(command)} · ${titleOf(command)}`}
                        disabled={command.arg === "none" && (busy || !ready)}
                        onClick={() => selectCommand(command)}
                      >
                        <span className="tasks__command-heading">
                          <code>{slash(command)}</code>
                          <span>{titleOf(command)}</span>
                        </span>
                        {args && <small className="tasks__command-args">{args}</small>}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </div>
          </div>
        )}
        {entries.map((entry) =>
          entry.kind === "note" ? (
            <p key={entry.id} className="note">
              {entry.text}
            </p>
          ) : entry.kind === "user" ? (
            <div key={entry.id} className="msg msg--user">
              {entry.text}
            </div>
          ) : entry.kind === "image" ? (
            <div key={entry.id} className="msg msg--pet shot">
              <span className="msg__name">{name}</span>
              <button type="button" className="shot__image" title={m.tasks.copyImage} onClick={() => void copyImage(entry)}>
                <img src={entry.src} alt={entry.text} />
              </button>
              <div className="shot__actions">
                <button type="button" className="chip chip--small" onClick={() => void copyImage(entry)}>
                  {copied === entry.id ? m.tasks.copied : copied === -entry.id ? m.tasks.copyFailed : m.tasks.copyImage}
                </button>
                <button
                  type="button"
                  className="chip chip--small"
                  title={entry.text}
                  onClick={() => api.openScreenshots().catch((e: unknown) => add({ kind: "note", text: errorMessage(e) }))}
                >
                  {m.tasks.openFolder}
                </button>
              </div>
            </div>
          ) : (
            <div key={entry.id} className="msg msg--pet">
              <span className="msg__name">{name}</span>
              <p>{entry.text}</p>
              {entry.choices && (
                <div className="tasks__suggest">
                  {entry.choices.map((app) => (
                    <button
                      key={app}
                      type="button"
                      className="chip chip--small"
                      disabled={busy || !ready}
                      onClick={() => void run(`/app ${app}`)}
                    >
                      {app}
                    </button>
                  ))}
                </div>
              )}
              {entry.options && (
                <OptionList
                  options={entry.options}
                  used={entry.used ?? []}
                  disabled={busy || !ready}
                  cancelLabel={m.tasks.cancel}
                  onPick={(option, rows) => {
                    // Huỷ hết thì gạch cả danh sách.
                    const done = option.clock ? [option.command] : [option.command, ...rows.map((r) => r.command)];
                    setEntries((list) =>
                      list.map((e) => (e.id === entry.id ? { ...e, used: [...(e.used ?? []), ...done] } : e)),
                    );
                    void run(option.command, option.clock ? `${m.tasks.cancel}: ${option.clock} · ${option.label}` : option.label);
                  }}
                />
              )}
              {entry.suggest && (
                <div className="tasks__suggest">
                  {entry.suggest.map((command) => (
                    <button
                      key={command.id}
                      type="button"
                      className="chip chip--small tasks__suggest-command"
                      title={titleOf(command)}
                      disabled={command.arg === "none" && (busy || !ready)}
                      onClick={() => selectCommand(command)}
                    >
                      {commandSyntax(command)} · {titleOf(command)}
                    </button>
                  ))}
                </div>
              )}
            </div>
          ),
        )}
        <div ref={end} />
      </section>
      <form
        className="composer composer--task"
        onSubmit={(event) => {
          event.preventDefault();
          submitInput();
        }}
      >
        {menu && (
          <div className="tasks__menu" role="listbox" aria-label={menu.title}>
            <ul>
              {menu.items.map((item, i) => (
                <li key={item.key}>
                  <button
                    ref={(node) => {
                      options.current[i] = node;
                    }}
                    type="button"
                    role="option"
                    aria-selected={i === highlight}
                    className={i === highlight ? "tasks__option tasks__option--active" : "tasks__option"}
                    onMouseEnter={() => setHighlight(i)}
                    onMouseDown={(event) => event.preventDefault()}
                    onClick={() => pick(item)}
                  >
                    <span className="tasks__option-label">{item.label}</span>
                    <span className="tasks__option-detail">{item.detail}</span>
                  </button>
                </li>
              ))}
            </ul>
            <small className="tasks__menu-hint">{menu.title}</small>
          </div>
        )}
        {bareCommand && argumentHint && (
          <small className="tasks__arg-hint" id={argumentHintId}>
            <code>{slash(bareCommand)}</code> {argumentHint}
          </small>
        )}
        <textarea
          ref={box}
          className="composer__input"
          rows={1}
          maxLength={MESSAGE_MAX}
          placeholder={fill(m.tasks.placeholder, { name })}
          aria-describedby={argumentHint ? argumentHintId : undefined}
          value={input}
          onChange={(event) => {
            browsing.current = null;
            setInput(event.target.value);
          }}
          onKeyDown={onKeyDown}
        />
        <button
          type="submit"
          className="composer__send"
          aria-label={m.tasks.send}
          title={m.tasks.sendTitle}
          disabled={!ready || busy || !input.trim() || argumentRequired}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M5 12.5l4.5 4.5L19 7.5" />
          </svg>
        </button>
      </form>
    </div>
  );
}

/**
 * Nút kèm câu trả lời của pet. Hàng có giờ (danh sách hẹn `/hen`) là một bảng: giờ đậm, lời nhắc, còn bao lâu, nút ✕;
 * nút khác ("Huỷ hết", khi còn từ hai hẹn) nằm dưới bảng. Hẹn đã huỷ thì bỏ khỏi bảng.
 */
function OptionList({
  options,
  used,
  disabled,
  cancelLabel,
  onPick,
}: {
  options: TaskOption[];
  used: string[];
  disabled: boolean;
  cancelLabel: string;
  onPick: (option: TaskOption, rows: TaskOption[]) => void;
}) {
  const all = options.filter((o) => o.clock);
  const rows = all.filter((r) => !used.includes(r.command));
  // Nút khác ("Huỷ hết") chỉ hiện khi còn từ hai hẹn; danh sách không phải hẹn thì luôn hiện.
  const others = options.filter((o) => !o.clock && !used.includes(o.command) && (all.length === 0 || rows.length > 1));
  if (rows.length === 0 && others.length === 0) return null;
  return (
    <div className="options">
      {rows.length > 0 && (
        <ul className="alarms">
          {rows.map((row) => {
            return (
              <li key={row.command} className="alarm">
                <span className="alarm__clock">{row.clock}</span>
                <span className="alarm__body">
                  <span className="alarm__text" title={row.label}>
                    {row.label}
                  </span>
                  {row.detail && <span className="alarm__left">{row.detail}</span>}
                </span>
                <button
                  type="button"
                  className="alarm__x"
                  disabled={disabled}
                  title={`${cancelLabel}: ${row.clock} · ${row.label}`}
                  aria-label={`${cancelLabel}: ${row.clock} · ${row.label}`}
                  onClick={() => onPick(row, all)}
                >
                  <svg viewBox="0 0 10 10" aria-hidden="true">
                    <path d="M2 2l6 6M8 2l-6 6" />
                  </svg>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {others.length > 0 && (
        <div className="tasks__suggest">
          {others.map((option) => (
            <button
              key={option.command}
              type="button"
              className="chip chip--small"
              disabled={disabled}
              onClick={() => onPick(option, all)}
            >
              {option.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
