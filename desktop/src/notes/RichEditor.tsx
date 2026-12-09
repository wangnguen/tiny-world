import { Fragment, useEffect, type ReactNode } from "react";
import { EditorContent, useEditor, useEditorState, type Editor } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { Markdown } from "@tiptap/markdown";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { Placeholder } from "@tiptap/extensions";
import { api } from "../api";
import { useMessages } from "../i18n";

/**
 * Ô sửa chữ ghi chú kiểu Word (Tiptap), lưu ra Markdown: gõ `# ` thành tiêu đề, `- ` gạch đầu dòng, `1. ` danh sách số,
 * `[ ] ` ô tích, `> ` trích dẫn, `**đậm**`, `` `code` ``; hay bấm nút trên thanh công cụ, phím tắt như Word.
 */
export function RichEditor({
  value,
  placeholder,
  onChange,
}: {
  value: string;
  placeholder: string;
  onChange: (markdown: string) => void;
}) {
  const editor = useEditor({
    extensions: [
      // Markdown không có gạch chân: bỏ để Ctrl+U không tạo chữ lưu không được.
      StarterKit.configure({ underline: false, link: { openOnClick: false, autolink: true, defaultProtocol: "https" } }),
      TaskList,
      TaskItem.configure({ nested: true }),
      Placeholder.configure({ placeholder }),
      Markdown,
    ],
    content: value,
    contentType: "markdown",
    autofocus: "end",
    // Gạch đỏ kiểm tra chính tả (từ điển tiếng Anh) dưới chữ tiếng Việt: tắt.
    editorProps: { attributes: { spellcheck: "false" } },
    onUpdate: ({ editor }) => onChange(editor.getMarkdown()),
  });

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
      <EditorContent editor={editor} className="rich__content" />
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
      bullet: editor.isActive("bulletList"),
      ordered: editor.isActive("orderedList"),
      task: editor.isActive("taskList"),
      quote: editor.isActive("blockquote"),
      codeBlock: editor.isActive("codeBlock"),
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
        </Fragment>
      ))}
      <span className="rich__spacer" />
      {history.map(button)}
    </div>
  );
}
