// Câu báo lỗi của cửa sổ Nhập pet: lỗi đổi pet (worker), lỗi đọc file, lỗi overlay trả về (đã dịch sẵn).
import { errorMessage, fill, type Messages } from "@tinyworld/core";
import { BuildError } from "./builder";
import { SourceError } from "./sources";

export function describeError(m: Messages, error: unknown): string {
  if (error instanceof SourceError) return m.importer.errors[error.code];
  if (error instanceof BuildError && error.code) {
    const params = { ...error.params };
    const state = String(params.state ?? "");
    const row = String(params.row ?? "");
    if (state in m.importer.states) params.state = m.importer.states[state as keyof Messages["importer"]["states"]];
    if (row in m.importer.rows) params.row = m.importer.rows[row as keyof Messages["importer"]["rows"]];
    return fill(m.importer.errors[error.code], params);
  }
  return errorMessage(error);
}
