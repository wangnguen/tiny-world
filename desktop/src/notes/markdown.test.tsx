// @vitest-environment happy-dom
import { afterEach, describe, expect, test } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Editor } from "@tiptap/react";
import { NOTE_LIMITS } from "@tinyworld/core";
import { NoteMarkdown } from "./NoteMarkdown";
import { applyLink, hasMarkdownTable, linkHref, noteExtensions, removeLink, tableExcess } from "./noteEditor";

const editors: Editor[] = [];
afterEach(() => editors.splice(0).forEach((editor) => editor.destroy()));

function open(markdown: string, onTableTooBig = () => {}) {
  const editor = new Editor({
    element: document.createElement("div"),
    extensions: noteExtensions("", onTableTooBig),
    content: markdown,
    contentType: "markdown",
  });
  editors.push(editor);
  return editor;
}

/** Mở chữ ghi chú bằng ô sửa rồi lưu ra lại, như khi người dùng mở ghi chú, sửa một chỗ khác rồi đóng. */
const roundTrip = (markdown: string) => open(markdown).getMarkdown();
/** So chữ, bỏ khác biệt chỉ ở khoảng trắng (cách Tiptap ghi bảng thẳng cột, dòng trống cuối). */
const words = (markdown: string) => markdown.replace(/\s+/g, " ").trim();

function table(rows: number, columns: number) {
  const line = (cells: string[]) => `| ${cells.join(" | ")} |`;
  const header = line(Array.from({ length: columns }, (_, c) => `H${c + 1}`));
  const rule = line(Array.from({ length: columns }, () => "---"));
  const body = Array.from({ length: rows - 1 }, (_, r) => line(Array.from({ length: columns }, (_, c) => `${r + 1}.${c + 1}`)));
  return [header, rule, ...body].join("\n");
}

describe("ô sửa giữ nguyên chữ ghi chú", () => {
  const same: Record<string, string> = {
    "tiêu đề": "# Đi chợ\n\n## Sáng",
    "đậm, nghiêng, gạch, code": "**đậm** *nghiêng* ~~gạch~~ `code`",
    "gạch đầu dòng lồng nhau": "- Backend\n  - NestJS\n    - Service\n- Frontend",
    "danh sách số": "1. Phân tích\n2. Thiết kế",
    "ô tích lồng nhau": "- [x] Xong\n- [ ] Chưa\n  - [x] Con xong\n  - [ ] Con chưa",
    "trích dẫn": "> Trích dẫn",
    "khối code": "```rust\nfn main() {\n    println!(\"Hello\");\n}\n```",
    "link": "[GitHub](https://github.com)",
    "tiếng Việt và emoji": "Xin chào 🐟 ₫ → ✓",
  };
  for (const [name, markdown] of Object.entries(same)) {
    test(name, () => expect(roundTrip(markdown)).toBe(markdown));
  }

  test("bảng giữ đủ chữ trong ô và căn lề", () => {
    const markdown = "| Tên | Giá |\n| :--- | ---: |\n| Sữa | **30k** |\n| Trứng | `25k` |";
    const out = roundTrip(markdown);
    expect(out).toContain("| Sữa");
    expect(out).toContain("**30k**");
    expect(out).toContain("`25k`");
    expect(out).toMatch(/\| :-+ \| -+: \|/);
    // Mở lại lần nữa không đổi thêm.
    expect(roundTrip(out)).toBe(out);
  });

  test("bảng nằm giữa các đoạn khác không làm mất đoạn nào", () => {
    const markdown = "Trước bảng\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nSau bảng";
    expect(words(roundTrip(markdown))).toBe(words(markdown));
  });

  test("không thêm dòng trống thừa quanh bảng, lưu nhiều lần không đổi", () => {
    const markdown = "Trước\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\nSau";
    const out = roundTrip(markdown);
    expect(out).not.toMatch(/\n\n\n/);
    expect(out.startsWith("Trước\n\n| A")).toBe(true);
    expect(out.endsWith("|\n\nSau")).toBe(true);
    expect(roundTrip(roundTrip(out))).toBe(out);
  });

  test("ký tự thoát giữ nguyên chữ", () => {
    expect(open("\\*không nghiêng\\* và \\# không tiêu đề").getText()).toBe("*không nghiêng* và # không tiêu đề");
  });
});

describe("giới hạn bảng", () => {
  test("chèn bảng mặc định được", () => {
    const editor = open("Chữ");
    expect(editor.chain().focus("end").insertTable({ rows: 3, cols: 2, withHeaderRow: true }).run()).toBe(true);
    expect(editor.getMarkdown()).toContain("|");
  });

  test("không thêm hàng quá giới hạn, báo lỗi", () => {
    let warned = 0;
    const editor = open(table(NOTE_LIMITS.tableRows, 2), () => warned++);
    editor.commands.setTextSelection(3);
    const before = editor.getMarkdown();
    editor.commands.addRowAfter();
    expect(warned).toBe(1);
    expect(editor.getMarkdown()).toBe(before);
  });

  test("không thêm cột quá giới hạn, báo lỗi", () => {
    let warned = 0;
    const editor = open(table(2, NOTE_LIMITS.tableColumns), () => warned++);
    editor.commands.setTextSelection(3);
    editor.commands.addColumnAfter();
    expect(warned).toBe(1);
    expect(tableExcess(editor.state.doc)).toBe(0);
  });

  test("dán bảng to quá bị chặn, báo lỗi", () => {
    let warned = 0;
    const editor = open("Chữ", () => warned++);
    editor.commands.insertContent(table(NOTE_LIMITS.tableRows + 3, 2), { contentType: "markdown" });
    expect(warned).toBe(1);
    expect(editor.getMarkdown()).toBe("Chữ");
  });

  test("bảng to sẵn từ trước: vẫn mở, sửa chữ khác được, không mất bảng", () => {
    const big = table(NOTE_LIMITS.tableRows + 2, NOTE_LIMITS.tableColumns + 1);
    let warned = 0;
    const editor = open(`Đầu\n\n${big}`, () => warned++);
    editor.commands.insertContentAt(1, "Thêm ");
    expect(warned).toBe(0);
    const out = editor.getMarkdown();
    expect(out.startsWith("Thêm Đầu")).toBe(true);
    expect(out).toContain(`${NOTE_LIMITS.tableRows + 1}.${NOTE_LIMITS.tableColumns + 1}`);
  });
});

function paste(editor: Editor, data: Record<string, string>) {
  const transfer = new DataTransfer();
  for (const [type, value] of Object.entries(data)) transfer.setData(type, value);
  const event = new Event("paste", { bubbles: true, cancelable: true }) as ClipboardEvent;
  Object.defineProperty(event, "clipboardData", { value: transfer });
  editor.view.dom.dispatchEvent(event);
}

/** Gõ từng ký tự như bàn phím (qua `handleTextInput` như trình duyệt), để quy tắc gõ của Tiptap chạy. */
function typeText(editor: Editor, text: string) {
  for (const char of text) {
    const view = editor.view;
    const { from, to } = view.state.selection;
    const typed = () => view.state.tr.insertText(char, from, to);
    if (!view.someProp("handleTextInput", (handle) => handle(view, from, to, char, typed))) view.dispatch(typed());
  }
}

describe("link", () => {
  const ticket = "https://project.ntq.app/projects/pdab1/work_packages/191543/activity";

  test("gõ `[chữ](link)` thành link khi gõ dấu `)` đóng, gõ tiếp là chữ thường", () => {
    const editor = open("");
    editor.commands.focus("end");
    typeText(editor, `Việc [191543](${ticket}`);
    expect(editor.getText()).toBe(`Việc [191543](${ticket}`);
    typeText(editor, ") xong");
    expect(editor.getText()).toBe("Việc 191543 xong");
    expect(editor.getMarkdown()).toBe(`Việc [191543](${ticket}) xong`);
  });

  test("dán chữ có `[chữ](link)` thành link", () => {
    const editor = open("Đầu");
    editor.commands.focus("end");
    paste(editor, { "text/plain": ` xem [191543](${ticket}) nhé` });
    expect(editor.getText()).toBe("Đầu xem 191543 nhé");
    expect(editor.getMarkdown()).toBe(`Đầu xem [191543](${ticket}) nhé`);
  });

  test("gõ trong khối code hay link `javascript:`: giữ nguyên chữ", () => {
    const code = open("```\n\n```");
    code.commands.focus("start");
    typeText(code, "[a](https://b.c)");
    expect(code.getText().trim()).toBe("[a](https://b.c)");
    const bad = open("");
    bad.commands.focus("end");
    typeText(bad, "[độc](javascript:alert(1))");
    expect(bad.getText()).toBe("[độc](javascript:alert(1))");
  });

  test("địa chỉ thiếu `https://` thì thêm", () => {
    expect(linkHref("  github.com/tinyworld ")).toBe("https://github.com/tinyworld");
    expect(linkHref("http://a.b")).toBe("http://a.b");
    expect(linkHref("mailto:a@b.c")).toBe("mailto:a@b.c");
    expect(linkHref("javascript:alert(1)")).toBe("javascript:alert(1)");
    expect(linkHref("localhost:3000")).toBe("https://localhost:3000");
    expect(linkHref("   ")).toBe("");
  });

  test("nút link: chữ đang chọn thành link", () => {
    const editor = open("Mở trang chủ đi");
    expect(applyLink(editor, { from: 4, to: 13 }, "github.com")).toBe(true);
    expect(editor.getMarkdown()).toBe("Mở [trang chủ](https://github.com) đi");
  });

  test("nút link: con trỏ ở chỗ trống thì chèn link mới, gõ tiếp là chữ thường", () => {
    const editor = open("Việc ");
    const end = editor.state.doc.content.size - 1;
    expect(applyLink(editor, { from: end, to: end }, ticket, "191543")).toBe(true);
    typeText(editor, " xong");
    expect(editor.getMarkdown()).toBe(`Việc [191543](${ticket}) xong`);
    // Không nhập chữ hiện thì hiện chính địa chỉ.
    const bare = open("Xem ");
    const at = bare.state.doc.content.size - 1;
    expect(applyLink(bare, { from: at, to: at }, "a.b", "  ")).toBe(true);
    expect(bare.getMarkdown()).toBe("Xem [https://a.b](https://a.b)");
  });

  test("nút link: con trỏ trong link thì đổi địa chỉ cả link, bỏ link thì giữ chữ", () => {
    const editor = open("Xem [trang chủ](https://a.b) nhé");
    expect(applyLink(editor, { from: 8, to: 8 }, "https://c.d")).toBe(true);
    expect(editor.getMarkdown()).toBe("Xem [trang chủ](https://c.d) nhé");
    expect(removeLink(editor, { from: 8, to: 8 })).toBe(true);
    expect(editor.getMarkdown()).toBe("Xem trang chủ nhé");
  });

  test("nút link: địa chỉ không dùng được thì không sửa gì", () => {
    const editor = open("Chữ");
    expect(applyLink(editor, { from: 1, to: 4 }, "javascript:alert(1)")).toBe(false);
    expect(applyLink(editor, { from: 1, to: 4 }, "  ")).toBe(false);
    expect(editor.getMarkdown()).toBe("Chữ");
  });
});

describe("danh sách sát nhau gộp làm một", () => {
  // Ô sửa luôn có đoạn trống ở cuối (để gõ tiếp dưới danh sách): chỉ đếm danh sách.
  const lists = (editor: Editor) =>
    editor.state.doc.content.content.map((node) => node.type.name).filter((name) => name.endsWith("List"));

  test("ô tích có dòng trống giữa (tờ dán hở một dòng): sửa là gộp, lưu không còn dòng trống", () => {
    const editor = open("- [x] a\n- [ ] b (pending)\n\n- [x] c\n- [ ] d");
    // Mở ra chưa sửa thì giữ nguyên chữ.
    expect(editor.getMarkdown()).toBe("- [x] a\n- [ ] b (pending)\n\n- [x] c\n- [ ] d");
    editor.commands.focus("end");
    typeText(editor, "!");
    expect(lists(editor)).toEqual(["taskList"]);
    expect(editor.getMarkdown().trimEnd()).toBe("- [x] a\n- [ ] b (pending)\n- [x] c\n- [ ] d!");
  });

  test("xoá đoạn chữ giữa hai danh sách cùng loại thì hai danh sách nối liền", () => {
    const editor = open("- một\n\ngiữa\n\n- hai");
    let at = -1;
    editor.state.doc.forEach((node, offset) => {
      if (node.type.name === "paragraph") at = offset;
    });
    editor.commands.deleteRange({ from: at, to: at + editor.state.doc.nodeAt(at)!.nodeSize });
    expect(lists(editor)).toEqual(["bulletList"]);
    expect(editor.getMarkdown().trimEnd()).toBe("- một\n- hai");
  });

  test("khác loại thì không gộp", () => {
    const editor = open("- a\n\n1. b");
    editor.commands.focus("end");
    typeText(editor, "c");
    expect(lists(editor)).toEqual(["bulletList", "orderedList"]);
  });
});

describe("dán bảng Markdown", () => {
  test("nhận ra bảng Markdown trong chữ dán", () => {
    expect(hasMarkdownTable("| A | B |\n| --- | :-: |\n| 1 | 2 |")).toBe(true);
    expect(hasMarkdownTable("Trước\n|A|B|\n|-|-|")).toBe(true);
    expect(hasMarkdownTable("| chỉ là chữ |\nkhông có dòng kẻ")).toBe(false);
    expect(hasMarkdownTable("- a\n- b")).toBe(false);
  });

  test("chữ thường có bảng Markdown thành bảng thật", () => {
    const editor = open("Đầu");
    editor.commands.focus("end");
    paste(editor, { "text/plain": "\n| Tên | Giá |\n| --- | --- |\n| Sữa | **30k** |" });
    expect(editor.state.doc.firstChild?.textContent).toBe("Đầu");
    let tables = 0;
    editor.state.doc.descendants((node) => {
      if (node.type.name === "table") tables++;
    });
    expect(tables).toBe(1);
    expect(editor.getMarkdown()).toContain("**30k**");
  });

  test("bảng Markdown to quá: không dán, báo lỗi", () => {
    let warned = 0;
    const editor = open("Đầu", () => warned++);
    editor.commands.focus("end");
    paste(editor, { "text/plain": table(NOTE_LIMITS.tableRows + 4, 2) });
    expect(warned).toBe(1);
    expect(editor.getMarkdown()).toBe("Đầu");
  });

  test("dán trong danh sách hay khối code: vẫn là chữ thường", () => {
    const editor = open("- mục");
    editor.commands.focus("end");
    paste(editor, { "text/plain": "| A | B |\n| --- | --- |" });
    let tables = 0;
    editor.state.doc.descendants((node) => {
      if (node.type.name === "table") tables++;
    });
    expect(tables).toBe(0);
  });
});

describe("thẻ ghi chú an toàn với chữ lạ", () => {
  const render = (text: string) => renderToStaticMarkup(<NoteMarkdown text={text} onChange={() => {}} />);

  test("HTML chỉ hiện thành chữ: không có phần tử script, img, button hay thuộc tính sự kiện thật", () => {
    const box = document.createElement("div");
    box.innerHTML = render(
      '<script>alert(1)</script>\n\n<img src="x" onerror="alert(1)">\n\n<button onclick="alert(1)">bấm</button>',
    );
    expect(box.querySelector("script, img, button, [onerror], [onclick]")).toBeNull();
    expect(box.textContent).toContain("<script>alert(1)</script>");
  });

  test("link javascript: không thành href chạy được", () => {
    expect(render("[độc](javascript:alert(1))")).not.toMatch(/href="javascript:/i);
  });

  test("Markdown viết sai vẫn hiện, không lỗi", () => {
    const html = render("**chưa đóng\n\n*nghiêng dở\n\n[link dở\n\n| A | B |\n|---|\n| 1 | 2 | 3 |\n\n```\n```\n\n###\n\n-");
    expect(html).toContain("**chưa đóng");
    expect(html).toContain("[link dở");
  });

  test("bảng hiện thành bảng", () => {
    expect(render("| A | B |\n| --- | --- |\n| 1 | 2 |")).toContain("<table>");
  });
});
