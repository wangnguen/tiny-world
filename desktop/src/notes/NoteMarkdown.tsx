import { createContext, useContext } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { toggleCheck } from "@tinyworld/core";
import { api } from "../api";
import { NoteImage } from "./NoteImage";

const ToggleCheckContext = createContext<(line: number) => void>(() => {});

const components: Components = {
  // Giữ kiểu component khi thẻ vẽ lại để ảnh trong ô tích hoặc trong link không bị dựng lại.
  input: () => null,
  li: function NoteItem({ node, className, children }) {
    const toggle = useContext(ToggleCheckContext);
    // Danh sách có dòng trống giữa các mục ("loose") thì ô tích nằm trong `<p>` đầu tiên.
    const first = node?.children.find((child) => child.type === "element");
    const holder = first?.type === "element" && first.tagName === "p" ? first : node;
    const box = holder?.children.find((child) => child.type === "element" && child.tagName === "input");
    const line = node?.position?.start.line;
    if (!box || box.type !== "element" || line === undefined) return <li className={className}>{children}</li>;
    const done = Boolean(box.properties.checked);
    return (
      <li className={done ? "check check--done" : "check"}>
        <input
          type="checkbox"
          checked={done}
          onClick={(event) => event.stopPropagation()}
          onChange={() => toggle(line - 1)}
        />
        <span>{children}</span>
      </li>
    );
  },
  a: ({ href, children }) => (
    <a
      href={href}
      onClick={(event) => {
        event.preventDefault();
        event.stopPropagation();
        if (href && /^https?:\/\//.test(href)) {
          api.openLink(href).catch((e: unknown) => console.warn("Không mở được link:", e));
        }
      }}
    >
      {children}
    </a>
  ),
  img: ({ src, alt }) => <NoteImage reference={src} alt={alt} lazy />,
};

/**
 * Chữ ghi chú (Markdown) trên thẻ ngoài lưới: tiêu đề, đậm, nghiêng, danh sách, bảng, trích dẫn, code. Ô tích bấm được
 * (đổi đúng dòng đó trong chữ gốc); link mở bằng trình duyệt. Không nhận HTML thô.
 */
export function NoteMarkdown({ text, onChange }: { text: string; onChange: (text: string) => void }) {
  return (
    <div className="md">
      <ToggleCheckContext.Provider value={(line) => onChange(toggleCheck(text, line))}>
        <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>
          {text}
        </ReactMarkdown>
      </ToggleCheckContext.Provider>
    </div>
  );
}
