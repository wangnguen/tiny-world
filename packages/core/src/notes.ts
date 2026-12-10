// Ghi chú (cửa sổ Ghi chú, nút 📝 cạnh pet, `/ghichu` trong tab Giao việc), khớp desktop/backend/src/notes.rs.

/** Một nhóm ghi chú. */
export interface NoteGroup {
  id: string;
  name: string;
  /** Màu dạng `#rrggbb`. */
  color: string;
}

/** Một ghi chú. Chữ là Markdown: dòng `- [ ] việc` là một ô tích. */
export interface Note {
  id: string;
  /** Mã nhóm; `null` là chưa xếp nhóm. */
  group: string | null;
  title: string;
  text: string;
  /** Ghim lên đầu danh sách. */
  pinned: boolean;
  /** Dán lên màn hình: overlay vẽ thành tờ giấy nhớ, kéo được, tích ô được. */
  sticky?: boolean;
  /** Lúc tạo, lúc sửa (ms Unix). */
  created: number;
  updated: number;
}

/** Cả bộ ghi chú (command `get_notes`, `save_notes`, event `notes-changed`). */
export interface NotesState {
  /** Bản định dạng chữ (2: Markdown), backend tự đặt. */
  format?: number;
  groups: NoteGroup[];
  notes: Note[];
}

/** Màu cho nhóm mới, lần lượt (giống `GROUP_COLORS` trong notes.rs). */
export const NOTE_COLORS = ["#7fd8be", "#ffb86b", "#8ab4ff", "#ff8fab", "#c3a6ff", "#ffe066", "#6ee7f2", "#b5e48c"] as const;

/**
 * Giới hạn, giống notes.rs. Bảng chỉ để ghi ngắn (`tableRows` tính cả hàng tiêu đề): tờ dán chỉ rộng chừng 190px, bảng
 * to hơn thì ô sửa báo lỗi, không cho thêm.
 */
export const NOTE_LIMITS = {
  notes: 500,
  groups: 20,
  text: 10000,
  title: 120,
  groupName: 30,
  tableRows: 8,
  tableColumns: 4,
} as const;

/** Bỏ dấu, chữ thường, gộp khoảng trắng, như `fold_vi` trong assistant.rs: để tìm kiếm không cần gõ dấu. */
export function fold(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[đĐ]/g, "d")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();
}

/** `- [ ] việc`, `- [x] việc` (cả `*`, `+`, hay kiểu cũ không có gạch đầu dòng): ô tích (đã tích chưa) và chữ; dòng khác thì `null`. */
export function checkItem(line: string): { done: boolean; text: string } | null {
  const match = /^\s*(?:[-*+]\s+)?\[( |x|X)\]\s?(.*)$/.exec(line);
  return match ? { done: match[1] !== " ", text: match[2] ?? "" } : null;
}

/** Tích (hay bỏ tích) ô ở dòng `line` (đếm từ 0) của `text`; dòng đó không phải ô tích thì trả lại nguyên `text`. */
export function toggleCheck(text: string, line: number): string {
  const lines = text.split("\n");
  const current = lines[line];
  if (current === undefined || !checkItem(current)) return text;
  lines[line] = current.replace(/\[( |x|X)\]/, (_, mark: string) => (mark === " " ? "[x]" : "[ ]"));
  return lines.join("\n");
}
