import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import {
  NOTE_COLORS,
  NOTE_LIMITS,
  checkItem,
  errorMessage,
  fill,
  type Lang,
  type Note,
  type NoteGroup,
  type NotesState,
} from "@tinyworld/core";
import { api } from "../api";
import { LangContext, guessLang, useMessages } from "../i18n";
import { fold } from "../chat/TaskPanel";

/** Sửa xong chừng này ms thì lưu (gõ liền tay không lưu mỗi phím). */
const SAVE_MS = 400;
/** Bộ lọc: tất cả, một nhóm, hay ghi chú chưa xếp nhóm. */
type Filter = "all" | "none" | string;

const newId = (prefix: string) => `${prefix}${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;

const two = (n: number) => String(n).padStart(2, "0");

/** Lúc sửa: "08/12 14:05" (tiếng Anh tháng trước "12/08 14:05"), khác năm thì thêm năm. */
function stamp(ms: number, lang: Lang): string {
  const d = new Date(ms);
  const day = lang === "vi" ? `${two(d.getDate())}/${two(d.getMonth() + 1)}` : `${two(d.getMonth() + 1)}/${two(d.getDate())}`;
  const year = d.getFullYear() === new Date().getFullYear() ? "" : `/${d.getFullYear()}`;
  return `${day}${year} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** Ghim trước, rồi sửa gần đây trước. */
const byPin = (a: Note, b: Note) => Number(b.pinned) - Number(a.pinned) || b.updated - a.updated;

/**
 * Cửa sổ Ghi chú (nút 📝 cạnh pet, `/ghichu`): ghi chú dạng thẻ theo nhóm có màu, bấm vào thẻ là sửa ngay tại chỗ, tự
 * lưu. Dòng `[ ] việc` là ô tích, bấm để tích. Tìm theo chữ (không dấu cũng được), xuất cả bộ ra file `.md`.
 */
export function NotesApp() {
  const [lang, setLang] = useState<Lang>(guessLang);
  useEffect(() => {
    api
      .getSettings()
      .then((settings) => setLang(settings.lang))
      .catch(() => {});
    const unlisten = api.onSettingsChanged((settings) => setLang(settings.lang));
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);
  return (
    <LangContext.Provider value={lang}>
      <Notes lang={lang} />
    </LangContext.Provider>
  );
}

function Notes({ lang }: { lang: Lang }) {
  const m = useMessages();
  const [state, setState] = useState<NotesState | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const saveTimer = useRef<number | null>(null);
  const latest = useRef<NotesState | null>(null);

  useEffect(() => {
    api
      .getNotes()
      .then((loaded) => {
        latest.current = loaded;
        setState(loaded);
      })
      .catch((e: unknown) => setError(errorMessage(e)));
    // Ghi nhanh từ tab Giao việc: thêm những ghi chú, nhóm chưa có (đang sửa dở thì không mất chữ).
    const unlisten = api.onNotesChanged((server) => {
      const local = latest.current;
      if (!local) {
        latest.current = server;
        setState(server);
        return;
      }
      const merged: NotesState = {
        groups: [...local.groups, ...server.groups.filter((g) => !local.groups.some((own) => own.id === g.id))],
        notes: [...server.notes.filter((n) => !local.notes.some((own) => own.id === n.id)), ...local.notes],
      };
      latest.current = merged;
      setState(merged);
    });
    return () => {
      unlisten.then((stop) => stop()).catch(() => {});
    };
  }, []);

  // Đóng cửa sổ lúc còn chờ lưu: lưu ngay.
  useEffect(() => {
    const flush = () => {
      if (saveTimer.current !== null && latest.current) void api.saveNotes(latest.current);
    };
    window.addEventListener("beforeunload", flush);
    return () => window.removeEventListener("beforeunload", flush);
  }, []);

  /** Đổi bộ ghi chú rồi hẹn lưu. */
  const update = (change: (current: NotesState) => NotesState) => {
    const current = latest.current;
    if (!current) return;
    const next = change(current);
    latest.current = next;
    setState(next);
    if (saveTimer.current !== null) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      saveTimer.current = null;
      api.saveNotes(next).then(
        () => setError(null),
        (e: unknown) => setError(errorMessage(e)),
      );
    }, SAVE_MS);
  };

  const patchNote = (id: string, patch: Partial<Note>) =>
    update((s) => ({ ...s, notes: s.notes.map((n) => (n.id === id ? { ...n, ...patch, updated: Date.now() } : n)) }));

  const removeNote = (id: string) => update((s) => ({ ...s, notes: s.notes.filter((n) => n.id !== id) }));

  const addNote = () => {
    if (!state || state.notes.length >= NOTE_LIMITS.notes) return;
    const now = Date.now();
    const group = filter !== "all" && filter !== "none" ? filter : null;
    const note: Note = { id: newId("n"), group, title: "", text: "", pinned: false, created: now, updated: now };
    update((s) => ({ ...s, notes: [note, ...s.notes] }));
    setQuery("");
    setEditing(note.id);
  };

  /** Thôi sửa: ghi chú trống thì bỏ luôn. */
  const stopEditing = (id: string) => {
    setEditing((current) => (current === id ? null : current));
    const note = latest.current?.notes.find((n) => n.id === id);
    if (note && !note.title.trim() && !note.text.trim()) removeNote(id);
  };

  const addGroup = (name: string) => {
    const clean = name.trim().slice(0, NOTE_LIMITS.groupName);
    if (!clean || !state || state.groups.length >= NOTE_LIMITS.groups) return;
    const existing = state.groups.find((g) => fold(g.name) === fold(clean));
    if (existing) {
      setFilter(existing.id);
      return;
    }
    const group: NoteGroup = { id: newId("g"), name: clean, color: NOTE_COLORS[state.groups.length % NOTE_COLORS.length] };
    update((s) => ({ ...s, groups: [...s.groups, group] }));
    setFilter(group.id);
  };

  const patchGroup = (id: string, patch: Partial<NoteGroup>) =>
    update((s) => ({ ...s, groups: s.groups.map((g) => (g.id === id ? { ...g, ...patch } : g)) }));

  /** Xoá nhóm: ghi chú trong nhóm thành chưa xếp nhóm, không mất. */
  const removeGroup = (id: string) => {
    update((s) => ({
      groups: s.groups.filter((g) => g.id !== id),
      notes: s.notes.map((n) => (n.group === id ? { ...n, group: null } : n)),
    }));
    setFilter("all");
  };

  const exportNotes = async () => {
    try {
      if (saveTimer.current !== null && latest.current) {
        window.clearTimeout(saveTimer.current);
        saveTimer.current = null;
        await api.saveNotes(latest.current);
      }
      const path = await api.exportNotes();
      setNotice(fill(m.notes.exported, { path }));
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const shown = useMemo(() => {
    if (!state) return [];
    const q = fold(query);
    return state.notes
      .filter((n) => filter === "all" || (filter === "none" ? n.group === null : n.group === filter))
      .filter((n) => !q || fold(`${n.title} ${n.text}`).includes(q))
      .sort(byPin);
  }, [state, filter, query]);

  if (!state) {
    return <main className="notes">{error && <p className="notes__error">{error}</p>}</main>;
  }
  const groupOf = (note: Note) => state.groups.find((g) => g.id === note.group) ?? null;
  const ungrouped = state.notes.filter((n) => n.group === null).length;

  return (
    <main className="notes">
      <header className="notes__head">
        <h1>{m.notes.title}</h1>
        <input
          className="notes__search"
          type="search"
          placeholder={m.notes.search}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <button type="button" className="notes__export" title={m.notes.exportHint} onClick={() => void exportNotes()}>
          {m.notes.export}
        </button>
        <button type="button" className="notes__add" onClick={addNote}>
          + {m.notes.add}
        </button>
      </header>
      <GroupBar
        groups={state.groups}
        notes={state.notes}
        ungrouped={ungrouped}
        filter={filter}
        onFilter={setFilter}
        onAdd={addGroup}
        onPatch={patchGroup}
        onRemove={removeGroup}
      />
      {(error || notice) && (
        <p className={error ? "notes__error" : "notes__notice"} onClick={() => setNotice(null)}>
          {error ?? notice}
        </p>
      )}
      <section className="notes__grid">
        {shown.length === 0 && <p className="notes__empty">{query ? m.notes.emptySearch : m.notes.empty}</p>}
        {shown.map((note) => (
          <NoteCard
            key={note.id}
            note={note}
            group={groupOf(note)}
            groups={state.groups}
            lang={lang}
            editing={editing === note.id}
            onEdit={() => setEditing(note.id)}
            onDone={() => stopEditing(note.id)}
            onPatch={(patch) => patchNote(note.id, patch)}
            onRemove={() => {
              setEditing(null);
              removeNote(note.id);
            }}
          />
        ))}
      </section>
    </main>
  );
}

function GroupBar({
  groups,
  notes,
  ungrouped,
  filter,
  onFilter,
  onAdd,
  onPatch,
  onRemove,
}: {
  groups: NoteGroup[];
  notes: Note[];
  ungrouped: number;
  filter: Filter;
  onFilter: (filter: Filter) => void;
  onAdd: (name: string) => void;
  onPatch: (id: string, patch: Partial<NoteGroup>) => void;
  onRemove: (id: string) => void;
}) {
  const m = useMessages();
  const [adding, setAdding] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const count = (id: string) => notes.filter((n) => n.group === id).length;
  /** Ô nhập tên nhóm: Enter là xong, Esc là thôi. */
  const nameKeys = (done: (value: string) => void, cancel: () => void) => (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") done(event.currentTarget.value);
    if (event.key === "Escape") cancel();
  };
  return (
    <nav className="groups">
      <button type="button" className={filter === "all" ? "group group--active" : "group"} onClick={() => onFilter("all")}>
        {m.notes.all} <small>{notes.length}</small>
      </button>
      {groups.map((group) => (
        <span key={group.id} className={filter === group.id ? "group group--active" : "group"}>
          <button
            type="button"
            className="group__dot"
            style={{ background: group.color }}
            title={m.notes.groupColor}
            aria-label={m.notes.groupColor}
            onClick={() => {
              const at = NOTE_COLORS.indexOf(group.color as (typeof NOTE_COLORS)[number]);
              onPatch(group.id, { color: NOTE_COLORS[(at + 1) % NOTE_COLORS.length] });
            }}
          />
          {renaming === group.id ? (
            <input
              className="group__input"
              defaultValue={group.name}
              maxLength={30}
              autoFocus
              onBlur={(event) => {
                if (event.currentTarget.value.trim()) onPatch(group.id, { name: event.currentTarget.value.trim() });
                setRenaming(null);
              }}
              onKeyDown={nameKeys(
                (value) => {
                  if (value.trim()) onPatch(group.id, { name: value.trim() });
                  setRenaming(null);
                },
                () => setRenaming(null),
              )}
            />
          ) : (
            <button
              type="button"
              className="group__name"
              title={m.notes.renameGroup}
              onClick={() => onFilter(group.id)}
              onDoubleClick={() => setRenaming(group.id)}
            >
              {group.name} <small>{count(group.id)}</small>
            </button>
          )}
          <button
            type="button"
            className={confirm === group.id ? "group__x group__x--confirm" : "group__x"}
            title={confirm === group.id ? m.notes.deleteGroupConfirm : m.notes.deleteGroup}
            aria-label={m.notes.deleteGroup}
            onBlur={() => setConfirm(null)}
            onClick={() => {
              if (confirm === group.id) {
                setConfirm(null);
                onRemove(group.id);
              } else {
                setConfirm(group.id);
              }
            }}
          >
            ×
          </button>
        </span>
      ))}
      {ungrouped > 0 && groups.length > 0 && (
        <button type="button" className={filter === "none" ? "group group--active" : "group"} onClick={() => onFilter("none")}>
          {m.notes.ungrouped} <small>{ungrouped}</small>
        </button>
      )}
      {adding ? (
        <input
          className="group__input group__input--new"
          placeholder={m.notes.groupName}
          maxLength={30}
          autoFocus
          onBlur={(event) => {
            onAdd(event.currentTarget.value);
            setAdding(false);
          }}
          onKeyDown={nameKeys(
            (value) => {
              onAdd(value);
              setAdding(false);
            },
            () => setAdding(false),
          )}
        />
      ) : (
        groups.length < 20 && (
          <button type="button" className="group group--add" onClick={() => setAdding(true)}>
            + {m.notes.addGroup}
          </button>
        )
      )}
    </nav>
  );
}

function NoteCard({
  note,
  group,
  groups,
  lang,
  editing,
  onEdit,
  onDone,
  onPatch,
  onRemove,
}: {
  note: Note;
  group: NoteGroup | null;
  groups: NoteGroup[];
  lang: Lang;
  editing: boolean;
  onEdit: () => void;
  onDone: () => void;
  onPatch: (patch: Partial<Note>) => void;
  onRemove: () => void;
}) {
  const m = useMessages();
  const [confirm, setConfirm] = useState(false);
  const card = useRef<HTMLElement>(null);
  const text = useRef<HTMLTextAreaElement>(null);
  const when = stamp(note.updated, lang);

  // Ô chữ cao theo nội dung.
  useEffect(() => {
    const box = text.current;
    if (!box) return;
    box.style.height = "auto";
    box.style.height = `${box.scrollHeight}px`;
  }, [editing, note.text]);

  /** Bấm ô tích ở dòng `index` (chế độ xem). */
  const toggle = (index: number) => {
    const lines = note.text.split("\n");
    const item = checkItem(lines[index] ?? "");
    if (!item) return;
    lines[index] = `[${item.done ? " " : "x"}] ${item.text}`;
    onPatch({ text: lines.join("\n") });
  };

  const style = { "--group": group?.color ?? "#3f5f9f" } as React.CSSProperties;

  if (editing) {
    return (
      <article
        ref={card}
        className="note note--editing"
        style={style}
        onBlur={(event) => {
          if (!card.current?.contains(event.relatedTarget as Node | null)) onDone();
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") onDone();
        }}
      >
        <input
          className="note__title-input"
          placeholder={m.notes.titlePlaceholder}
          value={note.title}
          maxLength={NOTE_LIMITS.title}
          onChange={(event) => onPatch({ title: event.target.value })}
        />
        <textarea
          ref={text}
          className="note__text-input"
          placeholder={m.notes.textPlaceholder}
          value={note.text}
          maxLength={NOTE_LIMITS.text}
          autoFocus
          onChange={(event) => onPatch({ text: event.target.value })}
        />
        <footer className="note__tools">
          <select
            className="note__group"
            value={note.group ?? ""}
            aria-label={m.notes.group}
            onChange={(event) => onPatch({ group: event.target.value || null })}
          >
            <option value="">{m.notes.noGroup}</option>
            {groups.map((g) => (
              <option key={g.id} value={g.id}>
                {g.name}
              </option>
            ))}
          </select>
          <button
            type="button"
            className={confirm ? "note__delete note__delete--confirm" : "note__delete"}
            onBlur={() => setConfirm(false)}
            onClick={() => (confirm ? onRemove() : setConfirm(true))}
          >
            {confirm ? m.notes.deleteConfirm : m.notes.delete}
          </button>
          <button type="button" className="note__done" onClick={onDone}>
            {m.notes.done}
          </button>
        </footer>
      </article>
    );
  }

  const lines = note.text.split("\n");
  return (
    <article className="note" style={style}>
      <button
        type="button"
        className={note.pinned ? "note__pin note__pin--on" : "note__pin"}
        title={note.pinned ? m.notes.unpin : m.notes.pin}
        aria-label={note.pinned ? m.notes.unpin : m.notes.pin}
        onClick={() => onPatch({ pinned: !note.pinned })}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <path d="M6 2h4l-.6 4 2.6 2.4H4L6.6 6zM8 8.4V14" />
        </svg>
      </button>
      <div className="note__body" role="button" tabIndex={0} onClick={onEdit} onKeyDown={(e) => e.key === "Enter" && onEdit()}>
        {note.title.trim() && <h2 className="note__title">{note.title}</h2>}
        {lines.map((line, i) => {
          const item = checkItem(line);
          return item ? (
            <label key={i} className={item.done ? "check check--done" : "check"} onClick={(e) => e.stopPropagation()}>
              <input type="checkbox" checked={item.done} onChange={() => toggle(i)} />
              <span>{item.text}</span>
            </label>
          ) : (
            <p key={i} className="note__line">
              {line || " "}
            </p>
          );
        })}
      </div>
      <footer className="note__meta">
        {group && <span className="note__tag">{group.name}</span>}
        <time>{when}</time>
      </footer>
    </article>
  );
}
