// Phía giao diện của worker dựng pack (worker.ts): gửi lệnh, chờ trả lời theo `id`.
import type {
  AtlasAnimation,
  BuiltState,
  ImportSpec,
  PetImportErrorCode,
  SheetRows,
} from "@tinyworld/core";

export type BuildRequest =
  | { id: number; type: "load"; sheet: Uint8Array<ArrayBuffer> }
  | { id: number; type: "build"; spec: ImportSpec }
  | { id: number; type: "atlas"; spec: ImportSpec };

export type BuildResponse =
  | { id: number; type: "loaded"; rows: SheetRows }
  | { id: number; type: "built"; states: BuiltState[]; hints: [string, number][] }
  | { id: number; type: "atlas"; webp: Uint8Array<ArrayBuffer>; animations: Record<string, AtlasAnimation> }
  | { id: number; type: "error"; code?: PetImportErrorCode; params?: Record<string, string | number>; message: string };

/** Lỗi worker trả về; `code` có khi là lỗi đổi pet (`PetImportError`), để giao diện dịch câu báo. */
export class BuildError extends Error {
  readonly code?: PetImportErrorCode;
  readonly params: Record<string, string | number>;

  constructor(message: string, code?: PetImportErrorCode, params: Record<string, string | number> = {}) {
    super(message);
    this.name = "BuildError";
    this.code = code;
    this.params = params;
  }
}

type Reply<T extends BuildResponse["type"]> = Extract<BuildResponse, { type: T }>;

export class BuildClient {
  private readonly worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  private next = 1;
  private readonly pending = new Map<number, (response: BuildResponse) => void>();

  constructor() {
    this.worker.onmessage = (event: MessageEvent<BuildResponse>) => {
      const resolve = this.pending.get(event.data.id);
      this.pending.delete(event.data.id);
      resolve?.(event.data);
    };
  }

  private send<T extends BuildResponse["type"]>(request: DistributiveOmit<BuildRequest, "id">, expect: T): Promise<Reply<T>> {
    const id = this.next++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, (response) => {
        if (response.type === "error") reject(new BuildError(response.message, response.code, response.params));
        else if (response.type === expect) resolve(response as Reply<T>);
        else reject(new BuildError(`Trả lời lạ: ${response.type}`));
      });
      this.worker.postMessage({ ...request, id });
    });
  }

  /** Nạp sheet (bytes ảnh); trả về các hàng frame đã làm sạch. */
  async load(sheet: Uint8Array<ArrayBuffer>): Promise<SheetRows> {
    return (await this.send({ type: "load", sheet }, "loaded")).rows;
  }

  async build(spec: ImportSpec): Promise<{ states: BuiltState[]; hints: [string, number][] }> {
    const { states, hints } = await this.send({ type: "build", spec }, "built");
    return { states, hints };
  }

  /** Atlas WebP và phần `animations` của pet.json dựng theo `spec`. */
  async atlas(spec: ImportSpec): Promise<{ webp: Uint8Array<ArrayBuffer>; animations: Record<string, AtlasAnimation> }> {
    const { webp, animations } = await this.send({ type: "atlas", spec }, "atlas");
    return { webp, animations };
  }

  dispose(): void {
    this.worker.terminate();
    this.pending.clear();
  }
}

type DistributiveOmit<T, K extends keyof T> = T extends unknown ? Omit<T, K> : never;
