import { Extension, type AnyExtension, type Editor } from "@tiptap/react";
import type { Node as ProseNode } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { canJoin } from "@tiptap/pm/transform";
import StarterKit from "@tiptap/starter-kit";
import { Markdown } from "@tiptap/markdown";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { Table, TableCell, TableHeader, TableRow, renderTableToMarkdown } from "@tiptap/extension-table";
import { Placeholder } from "@tiptap/extensions";
import { NOTE_LIMITS } from "@tinyworld/core";
import { NoteImageExtension, NoteParagraph } from "./NoteImage";

/** Mỗi ô bảng là một đoạn chữ: Markdown không ghi được danh sách hay tiêu đề trong ô bảng. */
const NoteTableCell = TableCell.extend({ content: "paragraph" });
const NoteTableHeader = TableHeader.extend({ content: "paragraph" });
/** Tiptap ghi bảng kèm dòng trống đầu và cuối, cộng với dòng trống giữa các khối thành 2–3 dòng trống thừa: bỏ đi. */
const NoteTable = Table.extend({
  renderMarkdown: (node, helpers) => renderTableToMarkdown(node, helpers).replace(/^\n+|\n+$/g, ""),
});

/** Chữ dán vào có bảng Markdown (`| a | b |` ngay trên `|---|---|`): đọc cả đoạn như Markdown để thành bảng thật. */
export function hasMarkdownTable(text: string): boolean {
  const lines = text.split(/\r?\n/).map((line) => line.trim());
  return lines.some(
    (line, i) => line.startsWith("|") && /^\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?$/.test(lines[i + 1] ?? "") && lines[i + 1]!.includes("|"),
  );
}

/** Số hàng, cột vượt giới hạn của mọi bảng trong `doc` (0 là không bảng nào quá to). */
export function tableExcess(doc: ProseNode): number {
  let excess = 0;
  doc.descendants((node) => {
    if (node.type.name !== "table") return true;
    let columns = 0;
    node.forEach((row) => {
      columns = Math.max(columns, row.childCount);
    });
    excess += Math.max(0, node.childCount - NOTE_LIMITS.tableRows) + Math.max(0, columns - NOTE_LIMITS.tableColumns);
    return false;
  });
  return excess;
}

/**
 * Chặn sửa làm bảng to quá `NOTE_LIMITS` (thêm hàng, cột, dán bảng to) và gọi `onTooBig` để báo. Bảng to sẵn từ trước
 * vẫn mở và sửa chữ được, chỉ không to thêm.
 */
export const TableLimit = Extension.create<{ onTooBig: () => void }>({
  name: "tableLimit",
  addOptions: () => ({ onTooBig: () => {} }),
  addProseMirrorPlugins() {
    const onTooBig = () => this.options.onTooBig();
    return [
      new Plugin({
        key: new PluginKey("tableLimit"),
        filterTransaction: (tr, state) => {
          if (!tr.docChanged || tableExcess(tr.doc) <= tableExcess(state.doc)) return true;
          onTooBig();
          return false;
        },
      }),
    ];
  },
});

/**
 * Dán chữ thường có bảng Markdown (chép từ README, ChatGPT...): đọc cả đoạn như Markdown để bảng thành bảng thật. Chữ
 * khác, hay dán từ trang web/Excel (có HTML), vẫn dán như cũ. Bảng to quá thì `TableLimit` chặn và báo.
 */
export const MarkdownTablePaste = Extension.create({
  name: "markdownTablePaste",
  addProseMirrorPlugins() {
    const editor = this.editor;
    return [
      new Plugin({
        key: new PluginKey("markdownTablePaste"),
        props: {
          handlePaste: (view, event) => {
            const data = event.clipboardData;
            const text = data?.getData("text/plain") ?? "";
            if (!data || data.getData("text/html") || data.files.length || !hasMarkdownTable(text)) return false;
            // Chỉ ở hàng ngoài cùng (như nút chèn bảng): trong danh sách, trích dẫn, ô bảng, khối code thì dán chữ như
            // thường vì Markdown không ghi được bảng ở đó.
            if (view.state.selection.$from.depth !== 1 || editor.isActive("codeBlock")) return false;
            editor.commands.insertContent(text, { contentType: "markdown" });
            return true;
          },
        },
      }),
    ];
  },
});

const LISTS = new Set(["bulletList", "orderedList", "taskList"]);

/** Chỗ nối của các cặp danh sách cùng loại nằm sát nhau trong `node` (nội dung bắt đầu ở `start`), cả danh sách lồng. */
function listSeams(node: ProseNode, start: number, out: number[]) {
  let previous: ProseNode | null = null;
  node.forEach((child, offset) => {
    const pos = start + offset;
    if (previous?.type === child.type && LISTS.has(child.type.name)) out.push(pos);
    if (!child.isTextblock && !child.isLeaf) listSeams(child, pos + 1, out);
    previous = child;
  });
}

/**
 * Hai danh sách cùng loại nằm sát nhau thì gộp làm một. Không gộp thì ô sửa hiện khoảng trống giữa hai danh sách mà
 * xoá không được, lưu ra Markdown có dòng trống giữa các mục nên tờ dán trên màn hình cũng hở một dòng (thoát danh sách
 * bằng Enter rồi gõ `[ ] ` lại, xoá đoạn chữ giữa hai danh sách...). Chỉ gộp lúc sửa: mở ghi chú không tính là sửa.
 */
export const JoinLists = Extension.create({
  name: "joinLists",
  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: new PluginKey("joinLists"),
        appendTransaction: (transactions, _old, state) => {
          if (!transactions.some((tr) => tr.docChanged)) return null;
          const seams: number[] = [];
          listSeams(state.doc, 0, seams);
          if (!seams.length) return null;
          const tr = state.tr;
          // Từ cuối lên để vị trí phía trước không đổi.
          for (const pos of seams.reverse()) if (canJoin(tr.doc, pos)) tr.join(pos);
          return tr.docChanged ? tr : null;
        },
      }),
    ];
  },
});

/**
 * Chữ gõ vào ô địa chỉ link thành `href`: bỏ khoảng trắng hai đầu, thiếu `https://` thì thêm (gõ `github.com` như Word).
 * Có sẵn giao thức (`mailto:`, cả `javascript:` để `setLink` từ chối) thì giữ; `localhost:3000` là cổng, không phải giao thức.
 */
export function linkHref(input: string): string {
  const href = input.trim().replace(/\s+/g, "%20");
  if (!href || /^[a-z][a-z0-9+.-]*:(?!\d)/i.test(href)) return href;
  return `https://${href}`;
}

/**
 * Gắn link từ nút link (Ctrl+K) vào chỗ `at` đã chọn lúc mở ô nhập: có `text` thì chèn chữ đó (trống thì chèn chính địa
 * chỉ) thành link, gõ tiếp sau đó là chữ thường; không có `text` thì chữ đang chọn, hay cả link quanh con trỏ, nhận địa
 * chỉ mới. Địa chỉ không dùng được (trống, `javascript:`...) hay chỗ không gắn được link (khối code) thì trả `false`,
 * không sửa gì.
 */
export function applyLink(editor: Editor, at: { from: number; to: number }, address: string, text?: string): boolean {
  const href = linkHref(address);
  if (!href || !editor.can().chain().setTextSelection(at).setLink({ href }).run()) return false;
  const chain = editor.chain().focus().setTextSelection(at);
  if (text !== undefined) {
    const content = { type: "text", text: text.trim() || href, marks: [{ type: "link", attrs: { href } }] };
    return chain.insertContentAt(at, content).unsetMark("link").run();
  }
  if (at.from !== at.to) return chain.setLink({ href }).run();
  return chain.extendMarkRange("link").setLink({ href }).setTextSelection(at.to).run();
}

/** Bỏ link ở chỗ `at` (con trỏ trong link thì bỏ cả link đó), giữ nguyên chữ. */
export function removeLink(editor: Editor, at: { from: number; to: number }): boolean {
  return editor.chain().focus().setTextSelection(at).unsetLink().run();
}

/** Các phần của ô sửa ghi chú; dùng chung cho `RichEditor` và test. */
export function noteExtensions(placeholder: string, onTableTooBig: () => void = () => {}): AnyExtension[] {
  return [
    // Markdown không có gạch chân: bỏ để Ctrl+U không tạo chữ lưu không được.
    StarterKit.configure({
      paragraph: false,
      underline: false,
      // `markdownLinks`: gõ hay dán `[chữ](https://...)` thành link ngay (gõ thì đổi lúc gõ dấu `)` đóng).
      link: { openOnClick: false, autolink: true, defaultProtocol: "https", markdownLinks: true },
    }),
    NoteParagraph,
    TaskList,
    TaskItem.configure({ nested: true }),
    NoteTable.configure({ resizable: false }),
    TableRow,
    NoteTableHeader,
    NoteTableCell,
    TableLimit.configure({ onTooBig: onTableTooBig }),
    MarkdownTablePaste,
    JoinLists,
    Placeholder.configure({ placeholder }),
    Markdown,
    NoteImageExtension,
  ];
}
