import { useEffect, useState, type ReactNode } from "react";

/** Chờ lúc rảnh chừng này ms là cùng, rồi dựng sẵn ô kế tiếp. */
const IDLE_TIMEOUT_MS = 1500;

/**
 * Các ô (tab, mục) bấm qua lại: ô đã dựng thì giữ lại, chỉ ẩn đi, quay lại không phải dựng lại, đọc lại dữ liệu
 * ("Đang tải…" rồi nhảy). Ô chưa mở thì dựng sẵn lúc rảnh, mỗi lần một ô, để lần bấm đầu cũng hiện ngay.
 * `ids` phải là mảng cố định (khai báo ngoài component).
 */
export function Panels<T extends string>({
  ids,
  active,
  children,
}: {
  ids: readonly T[];
  active: T;
  children: (id: T) => ReactNode;
}) {
  const [mounted, setMounted] = useState<ReadonlySet<T>>(() => new Set([active]));
  // Bấm sang ô chưa dựng: dựng ngay trong lần render này.
  if (!mounted.has(active)) {
    setMounted(new Set(mounted).add(active));
  }

  useEffect(() => {
    const next = ids.find((id) => !mounted.has(id));
    if (next === undefined) return;
    const handle = requestIdleCallback(() => setMounted((current) => new Set(current).add(next)), {
      timeout: IDLE_TIMEOUT_MS,
    });
    return () => cancelIdleCallback(handle);
  }, [ids, mounted]);

  return (
    <>
      {ids
        .filter((id) => mounted.has(id))
        .map((id) => (
          <div key={id} className="panel" hidden={id !== active}>
            {children(id)}
          </div>
        ))}
    </>
  );
}
