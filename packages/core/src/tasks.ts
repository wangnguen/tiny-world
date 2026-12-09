import catalog from "./tasks.json";
import type { Lang } from "./types";

/** Lệnh "/" của tab Giao việc có cần thêm chữ phía sau không (`/yt nhạc lofi`, `/chup`). */
export type TaskArg = "none" | "optional" | "required";

/** Một lệnh "/" (packages/core/src/tasks.json, Rust đọc cùng file trong assistant.rs). */
export interface TaskCommand {
  id: string;
  /** Tên hiện trong bảng lệnh theo ngôn ngữ. */
  names: Record<Lang, string>;
  /** Tên gọi khác, gõ cũng hiểu. */
  aliases: string[];
  arg: TaskArg;
}

export const TASK_COMMANDS: readonly TaskCommand[] = catalog.commands as TaskCommand[];

/** Mọi tên gõ được của `command`: tên theo các ngôn ngữ, tên gọi khác. */
export function taskNames(command: TaskCommand): string[] {
  return [...new Set([command.id, ...Object.values(command.names), ...command.aliases])];
}

/** Kết quả giao một việc (command `run_command`), khớp `CommandOutcome` trong assistant.rs. */
export interface CommandOutcome {
  /** `false`: không hiểu việc này (khung chat gợi ý lệnh gần giống). */
  handled: boolean;
  /** Câu pet trả lời. */
  reply: string;
  /** Hiểu việc nhưng máy không có ứng dụng đó: không lưu vào hàng Gần đây. */
  failed: boolean;
  /** Chưa rõ mở app nào: tên các app để bấm chọn (pet hỏi lại). */
  choices: string[];
  /** Nút bấm kèm câu trả lời (huỷ từng hẹn của `/hen`): bấm là giao luôn `command`. */
  options: TaskOption[];
}

/** Một nút bấm kèm câu trả lời của pet, khớp `TaskOption` trong assistant.rs. */
export interface TaskOption {
  label: string;
  command: string;
  /** Hàng của danh sách hẹn `/hen`: giờ nhắc ("17:30", "07:00 mai") và còn bao lâu; không có thì là nút thường. */
  clock?: string;
  detail?: string;
}

/** Thứ giao việc mở được (command `task_targets`), khớp `TaskTargets` trong assistant.rs. */
export interface TaskTargets {
  /** Công cụ có sẵn của Windows rồi ứng dụng trên máy. */
  apps: string[];
  /** Trang web quen. */
  sites: string[];
  /** `false`: chưa quét xong ứng dụng trên máy, hỏi lại sau. */
  ready: boolean;
}

/** Cách mở trang web, ứng dụng khi giao việc, khớp `OpenMode` trong settings.rs. */
/** Ảnh chụp màn hình của `/chup` vừa lưu (event `task-image`). */
export interface TaskImage {
  /** Chỗ lưu file PNG trên máy. */
  path: string;
  /** Ảnh PNG dạng `data:`. */
  src: string;
}

export type OpenMode = "walk" | "fast";
