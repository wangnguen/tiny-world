import { Fragment, useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { EditorContent, useEditor, useEditorState, type Editor } from "@tiptap/react";
import type { Transaction } from "@tiptap/pm/state";
import { NOTE_LIMITS, fill } from "@tinyworld/core";
import { api } from "../api";
import { useMessages } from "../i18n";
import { storeClipboardImage } from "./NoteImage";
import { applyLink, noteExtensions, removeLink } from "./noteEditor";
import { NoteEmojiPanel } from "./NoteEmojiPanel";

/**
 * Ô sửa chữ ghi chú kiểu Word (Tiptap), lưu ra Markdown: gõ `# ` thành tiêu đề, `- ` gạch đầu dòng, `1. ` danh sách số,
 * `[ ] ` ô tích, `> ` trích dẫn, `**đậm**`, `` `code` ``, `[chữ](https://...)` thành link; hay bấm nút trên thanh công cụ,
 * phím tắt như Word.
 */
export function RichEditor({
  value,
  placeholder,
  title,
  onChange,
}: {
  value: string;
  placeholder: string;
  title: ReactNode;
  onChange: (markdown: string) => void;
}) {
  const m = useMessages();
  const [error, setError] = useState<"image" | "table" | null>(null);
  const editor = useEditor({
    extensions: noteExtensions(placeholder, () => setError("table")),
    content: value,
    contentType: "markdown",
    autofocus: "end",
    // Gạch đỏ kiểm tra chính tả (từ điển tiếng Anh) dưới chữ tiếng Việt: tắt.
    editorProps: { attributes: { spellcheck: "false" } },
    onUpdate: ({ editor }) => {
      // Sửa được (bảng đã nhỏ lại, hay gõ tiếp) thì thôi báo bảng to quá.
      setError((current) => (current === "table" ? null : current));
      onChange(editor.getMarkdown());
    },
  });

  useEffect(() => {
    if (!editor) return;
    const paste = (event: ClipboardEvent) => {
      const images = Array.from(event.clipboardData?.files ?? []).filter((file) => file.type.startsWith("image/"));
      if (!images.length) return;
      // Copy từ Word hay trang web có cả chữ lẫn ảnh: để Tiptap dán chữ như thường, ảnh chèn sau chữ vừa dán.
      const withText = Boolean(event.clipboardData?.getData("text/plain").trim());
      if (!withText) event.preventDefault();
      setError(null);
      const selection = editor.state.selection;
      let position = selection.to;
      let changed = false;
      const movePosition = ({ transaction }: { transaction: Transaction }) => {
        changed ||= transaction.docChanged;
        position = transaction.mapping.map(position, withText ? 1 : -1);
      };
      editor.on("transaction", movePosition);
      void (async () => {
        try {
          const refs: string[] = [];
          for (const image of images) refs.push(await storeClipboardImage(image));
          if (editor.isDestroyed) return;
          const length = Array.from(editor.getMarkdown()).length + refs.reduce((size, ref) => size + ref.length + 12, 0);
          if (length > NOTE_LIMITS.text) throw new Error("Note size limit");
          const content = refs.map((src) => ({ type: "image", attrs: { src } }));
          const sameSelection = !changed && editor.state.selection.eq(selection);
          const target = sameSelection ? { from: selection.from, to: selection.to } : position;
          if (!editor.commands.insertContentAt(target, content, { updateSelection: sameSelection })) {
            throw new Error("Image insertion failed");
          }
        } catch {
          if (!editor.isDestroyed) setError("image");
        } finally {
          editor.off("transaction", movePosition);
        }
      })();
    };
    const dom = editor.view.dom;
    dom.addEventListener("paste", paste, true);
    return () => dom.removeEventListener("paste", paste, true);
  }, [editor]);

  // Ctrl+bấm vào link thì mở bằng trình duyệt (bấm thường là để sửa chữ).
  useEffect(() => {
    const dom = editor?.view.dom;
    if (!dom) return;
    const open = (event: MouseEvent) => {
      const link = (event.target as HTMLElement).closest("a");
      if (!link) return;
      event.preventDefault();
      if (event.ctrlKey && /^https?:\/\//.test(link.href)) {
        api.openLink(link.href).catch((e: unknown) => console.warn("Không mở được link:", e));
      }
    };
    dom.addEventListener("click", open);
    return () => dom.removeEventListener("click", open);
  }, [editor]);

  return (
    <div className="rich">
      {editor && <Toolbar editor={editor} />}
      {title}
      {error && (
        <p className="rich__error" role="alert">
          {error === "image"
            ? m.errors.noteImage
            : fill(m.errors.noteTable, { rows: NOTE_LIMITS.tableRows, columns: NOTE_LIMITS.tableColumns })}
        </p>
      )}
      <EditorContent editor={editor} className="rich__content editor__scroll" />
    </div>
  );
}

/** Hình trên nút (16×16, nét theo màu chữ). Vẽ tay, không lấy của bộ icon nào. */
const ICONS: Record<string, ReactNode> = {
  heading: (
    <>
      <path d="M2.5 3v10M8.5 3v10M2.5 8h6" />
      <path d="M11 8.6c.3-.7.9-1.1 1.6-1.1.9 0 1.5.6 1.5 1.4 0 1.1-1.5 1.8-3.1 3.6h3.3" />
    </>
  ),
  bold: <path d="M4.5 3h4.3a2.4 2.4 0 0 1 0 4.8H4.5zm0 4.8h5a2.6 2.6 0 0 1 0 5.2h-5z" />,
  italic: <path d="M7 3h5.5M3.5 13H9M10 3 6.5 13" />,
  strike: (
    <path d="M2.5 8h11M11 4.6C10.4 3.6 9.3 3 7.9 3 6.2 3 5 4 5 5.3c0 .9.5 1.6 1.4 2M5 11.2c.6 1.1 1.8 1.8 3.2 1.8 1.8 0 3.1-1 3.1-2.4 0-.5-.2-1-.5-1.3" />
  ),
  code: <path d="M5.5 4.5 2 8l3.5 3.5m5-7L14 8l-3.5 3.5" />,
  link: (
    <path d="M6.8 9.2a2.6 2.6 0 0 0 3.7 0l2.3-2.3a2.6 2.6 0 0 0-3.7-3.7l-1 1m.9 4.6a2.6 2.6 0 0 0-3.7 0l-2.3 2.3a2.6 2.6 0 0 0 3.7 3.7l1-1" />
  ),
  bullet: (
    <>
      <path d="M6.5 4h7M6.5 8h7M6.5 12h7" />
      <circle cx="3" cy="4" r=".9" className="fill" />
      <circle cx="3" cy="8" r=".9" className="fill" />
      <circle cx="3" cy="12" r=".9" className="fill" />
    </>
  ),
  ordered: (
    <>
      <path d="M7 4h6.5M7 8h6.5M7 12h6.5" />
      <path d="M2.4 3.2 3.6 2.5V6" />
      <path d="M2.2 9.8c.2-.5.6-.8 1.2-.8.6 0 1 .4 1 .9 0 .7-1 1.2-2.2 2.4h2.3" />
    </>
  ),
  task: <path d="m2 4.4 1.3 1.3 2.3-2.4M2 10.4l1.3 1.3 2.3-2.4M8 4.5h6M8 10.5h6" />,
  quote: <path d="M3 10c0-3 1.3-5 3.4-6M3 10h2.8v3H3zm6 0c0-3 1.3-5 3.4-6M9 10h2.8v3H9z" />,
  codeBlock: (
    <>
      <rect x="2" y="2.5" width="12" height="11" rx="2" />
      <path d="M6.5 6.2 4.8 8l1.7 1.8m3-3.6L11.2 8 9.5 9.8" />
    </>
  ),
  table: (
    <>
      <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
      <path d="M2 6.2h12M2 9.8h12M6 2.5v11M10 2.5v11" />
    </>
  ),
  addRow: (
    <>
      <rect x="2" y="2.5" width="12" height="6" rx="1.5" />
      <path d="M2 5.5h12M8 10.5v4M6 12.5h4" />
    </>
  ),
  addColumn: (
    <>
      <rect x="2" y="2" width="6" height="12" rx="1.5" />
      <path d="M5 2v12M10.5 8h4M12.5 6v4" />
    </>
  ),
  deleteRow: (
    <>
      <rect x="2" y="2.5" width="12" height="6" rx="1.5" />
      <path d="M2 5.5h12M6 12.5h4" />
    </>
  ),
  deleteColumn: (
    <>
      <rect x="2" y="2" width="6" height="12" rx="1.5" />
      <path d="M5 2v12M10.5 8h4" />
    </>
  ),
  deleteTable: (
    <>
      <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
      <path d="m5.5 5.5 5 5m0-5-5 5" />
    </>
  ),
  undo: <path d="M5.5 3.5 2.5 6.5l3 3m-3-3h7a3.5 3.5 0 0 1 0 7H7" />,
  redo: <path d="m10.5 3.5 3 3-3 3m3-3h-7a3.5 3.5 0 0 0 0 7H9" />,
};

type Tool = { key: string; title: string; on?: boolean; disabled?: boolean; run: () => void };

function Toolbar({ editor }: { editor: Editor }) {
  const m = useMessages();
  const t = m.notes.format;
  const s = useEditorState({
    editor,
    selector: ({ editor }) => ({
      heading: editor.isActive("heading"),
      bold: editor.isActive("bold"),
      italic: editor.isActive("italic"),
      strike: editor.isActive("strike"),
      code: editor.isActive("code"),
      link: editor.isActive("link"),
      // Khối code, code trong dòng không gắn được link.
      canLink: editor.isActive("link") || editor.can().setLink({ href: "https://example.com" }),
      bullet: editor.isActive("bulletList"),
      ordered: editor.isActive("orderedList"),
      task: editor.isActive("taskList"),
      quote: editor.isActive("blockquote"),
      codeBlock: editor.isActive("codeBlock"),
      table: editor.isActive("table"),
      // Bảng chỉ chèn ở hàng ngoài cùng: Markdown không ghi được bảng trong danh sách hay trích dẫn.
      canTable: editor.state.selection.$from.depth === 1,
      undo: editor.can().undo(),
      redo: editor.can().redo(),
    }),
  });
  const chain = () => editor.chain().focus();
  const groups: Tool[][] = [
    [{ key: "heading", title: t.heading, on: s.heading, run: () => chain().toggleHeading({ level: 2 }).run() }],
    [
      { key: "bold", title: t.bold, on: s.bold, run: () => chain().toggleBold().run() },
      { key: "italic", title: t.italic, on: s.italic, run: () => chain().toggleItalic().run() },
      { key: "strike", title: t.strike, on: s.strike, run: () => chain().toggleStrike().run() },
      { key: "code", title: t.code, on: s.code, run: () => chain().toggleCode().run() },
    ],
    [
      { key: "bullet", title: t.bullet, on: s.bullet, run: () => chain().toggleBulletList().run() },
      { key: "ordered", title: t.ordered, on: s.ordered, run: () => chain().toggleOrderedList().run() },
      { key: "task", title: t.task, on: s.task, run: () => chain().toggleTaskList().run() },
    ],
    [
      { key: "quote", title: t.quote, on: s.quote, run: () => chain().toggleBlockquote().run() },
      { key: "codeBlock", title: t.codeBlock, on: s.codeBlock, run: () => chain().toggleCodeBlock().run() },
    ],
  ];
  const history: Tool[] = [
    { key: "undo", title: t.undo, disabled: !s.undo, run: () => chain().undo().run() },
    { key: "redo", title: t.redo, disabled: !s.redo, run: () => chain().redo().run() },
  ];
  const button = (tool: Tool) => (
    <button
      key={tool.key}
      type="button"
      className={tool.on ? "rich__tool rich__tool--on" : "rich__tool"}
      title={tool.title}
      aria-label={tool.title}
      aria-pressed={tool.on}
      disabled={tool.disabled}
      // Giữ chỗ con trỏ trong ô chữ khi bấm nút.
      onMouseDown={(event) => event.preventDefault()}
      onClick={tool.run}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        {ICONS[tool.key]}
      </svg>
    </button>
  );
  return (
    <div className="rich__tools" role="toolbar" aria-label={t.toolbar}>
      {groups.map((group, i) => (
        <Fragment key={group[0]?.key}>
          {i > 0 && <span className="rich__sep" aria-hidden="true" />}
          {group.map(button)}
          {/* Link nằm cùng nhóm chữ (đậm, nghiêng...), sau nút code. */}
          {i === 1 && <LinkMenu editor={editor} on={s.link} disabled={!s.canLink} />}
        </Fragment>
      ))}
      <span className="rich__sep" aria-hidden="true" />
      <TableMenu editor={editor} inTable={s.table} canInsert={s.canTable} />
      <EmojiPicker editor={editor} />
      <span className="rich__spacer" />
      {history.map(button)}
    </div>
  );
}

/**
 * Một nút bảng (thanh công cụ không dài thêm): ngoài bảng thì bấm là chèn bảng 3×2; con trỏ trong bảng thì bấm mở menu
 * thêm, xoá hàng, cột, bảng.
 */
function TableMenu({ editor, inTable, canInsert }: { editor: Editor; inTable: boolean; canInsert: boolean }) {
  const t = useMessages().notes.format;
  const container = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!inTable) setOpen(false);
  }, [inTable]);
  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      if (!container.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, [open]);
  const chain = () => editor.chain().focus();
  const actions: { key: string; label: string; run: () => boolean }[] = [
    { key: "addRow", label: t.addRow, run: () => chain().addRowAfter().run() },
    { key: "addColumn", label: t.addColumn, run: () => chain().addColumnAfter().run() },
    { key: "deleteRow", label: t.deleteRow, run: () => chain().deleteRow().run() },
    { key: "deleteColumn", label: t.deleteColumn, run: () => chain().deleteColumn().run() },
    { key: "deleteTable", label: t.deleteTable, run: () => chain().deleteTable().run() },
  ];
  return (
    <div
      ref={container}
      className="rich__menu-anchor"
      onKeyDown={(event) => {
        if (!open || event.key !== "Escape") return;
        event.stopPropagation();
        setOpen(false);
      }}
    >
      <button
        type="button"
        className={inTable ? "rich__tool rich__tool--on" : "rich__tool"}
        title={t.table}
        aria-label={t.table}
        aria-haspopup={inTable ? "menu" : undefined}
        aria-expanded={inTable ? open : undefined}
        disabled={!inTable && !canInsert}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          if (inTable) setOpen(!open);
          else chain().insertTable({ rows: 3, cols: 2, withHeaderRow: true }).run();
        }}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          {ICONS.table}
        </svg>
      </button>
      {open && (
        <div className="rich__menu" role="menu" aria-label={t.table}>
          {actions.map((action) => (
            <button
              key={action.key}
              type="button"
              role="menuitem"
              className="rich__menu-item"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                action.run();
                // Xoá bảng thì con trỏ ra ngoài bảng: menu tự đóng (effect trên).
              }}
            >
              <svg viewBox="0 0 16 16" aria-hidden="true">
                {ICONS[action.key]}
              </svg>
              {action.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** Ô nhập link đang mở: chỗ chọn lúc mở, địa chỉ, chữ hiện (chỉ hỏi khi chèn link mới), có đang sửa link sẵn không. */
type LinkForm = { at: { from: number; to: number }; href: string; text?: string; editing: boolean };

/**
 * Nút link (Ctrl+K như Word): chọn chữ rồi bấm thì gắn link cho chữ đó; con trỏ trong link thì sửa hay bỏ link; con trỏ ở
 * chỗ khác thì chèn link mới, hỏi thêm chữ hiện.
 */
function LinkMenu({ editor, on, disabled }: { editor: Editor; on: boolean; disabled: boolean }) {
  const t = useMessages().notes.format;
  const container = useRef<HTMLDivElement>(null);
  const [form, setForm] = useState<LinkForm | null>(null);
  const [invalid, setInvalid] = useState(false);
  const open = form !== null;

  const start = useCallback(() => {
    const { from, to, empty } = editor.state.selection;
    const editing = editor.isActive("link");
    const href: unknown = editing ? editor.getAttributes("link").href : "";
    setInvalid(false);
    setForm({ at: { from, to }, href: typeof href === "string" ? href : "", text: empty && !editing ? "" : undefined, editing });
  }, [editor]);
  const close = () => {
    setForm(null);
    editor.commands.focus();
  };

  useEffect(() => {
    if (!open) return;
    const closeOutside = (event: PointerEvent) => {
      if (!container.current?.contains(event.target as Node)) setForm(null);
    };
    document.addEventListener("pointerdown", closeOutside);
    return () => document.removeEventListener("pointerdown", closeOutside);
  }, [open]);

  // Ctrl+K trong ô chữ mở ô nhập link.
  useEffect(() => {
    if (disabled) return;
    const dom = editor.view.dom;
    const shortcut = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== "k") return;
      event.preventDefault();
      start();
    };
    dom.addEventListener("keydown", shortcut);
    return () => dom.removeEventListener("keydown", shortcut);
  }, [editor, disabled, start]);

  return (
    <div
      ref={container}
      className="rich__menu-anchor"
      onKeyDown={(event) => {
        if (!open || event.key !== "Escape") return;
        event.stopPropagation();
        close();
      }}
    >
      <button
        type="button"
        className={on ? "rich__tool rich__tool--on" : "rich__tool"}
        title={t.link}
        aria-label={t.link}
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => (open ? close() : start())}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          {ICONS.link}
        </svg>
      </button>
      {form && (
        <form
          className="rich__link"
          aria-label={t.link}
          onSubmit={(event) => {
            event.preventDefault();
            if (!applyLink(editor, form.at, form.href, form.text)) setInvalid(true);
            else setForm(null);
          }}
        >
          <label className="rich__link-field">
            <span>{t.linkUrl}</span>
            <input
              type="text"
              inputMode="url"
              // Mở ô nhập là gõ (dán) địa chỉ được ngay.
              autoFocus
              spellCheck={false}
              placeholder="https://"
              value={form.href}
              aria-invalid={invalid || undefined}
              onChange={(event) => {
                setInvalid(false);
                setForm({ ...form, href: event.target.value });
              }}
            />
          </label>
          {form.text !== undefined && (
            <label className="rich__link-field">
              <span>{t.linkText}</span>
              <input
                type="text"
                spellCheck={false}
                placeholder={t.linkTextHint}
                value={form.text}
                onChange={(event) => setForm({ ...form, text: event.target.value })}
              />
            </label>
          )}
          {invalid && (
            <p className="rich__link-error" role="alert">
              {t.linkInvalid}
            </p>
          )}
          <div className="rich__link-actions">
            {form.editing && (
              <button
                type="button"
                className="rich__link-remove"
                onClick={() => {
                  removeLink(editor, form.at);
                  setForm(null);
                }}
              >
                {t.linkRemove}
              </button>
            )}
            <button type="submit" className="rich__link-apply" disabled={!form.href.trim()}>
              {t.linkApply}
            </button>
          </div>
        </form>
      )}
    </div>
  );
}

function EmojiPicker({ editor }: { editor: Editor }) {
  const m = useMessages();
  const container = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const insertAt = useRef<{ from: number; to: number }>(editor.state.selection);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      if (!container.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, [open]);
  return (
    <div
      ref={container}
      onKeyDown={(event) => {
        if (!open || event.key !== "Escape") return;
        event.stopPropagation();
        setOpen(false);
        toggle.current?.focus();
      }}
    >
      <button
        ref={toggle}
        type="button"
        className="rich__tool"
        title={m.notes.format.emoji}
        aria-label={m.notes.format.emoji}
        aria-expanded={open}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          if (!open) insertAt.current = editor.state.selection;
          setOpen(!open);
        }}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <circle cx="8" cy="8" r="6" />
          <path d="M5.4 9.4a2.8 2.8 0 0 0 5.2 0M6 6.3h.1m3.8 0h.1" />
        </svg>
      </button>
      {open && (
        <NoteEmojiPanel
          onPick={(emoji) => {
            editor.chain().focus().insertContentAt(insertAt.current, emoji).run();
            setOpen(false);
          }}
        />
      )}
    </div>
  );
}
