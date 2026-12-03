// Web Worker của cửa sổ Nhập pet: giải mã và làm sạch sheet, dựng lại 12 trạng thái mỗi lần đổi cách chọn frame
// (`PetBuilder` giữ phần không đổi), xếp atlas và mã hoá WebP lúc lưu. Dựng một lần mất cả nửa giây, nên không chạy
// trên luồng giao diện. Lệnh và trả lời: `BuildRequest`, `BuildResponse` ở builder.ts.
import { PetBuilder, PetImportError, cleanRows, packAtlas, resample, sheetRows } from "@tinyworld/core";
import type { BuildRequest, BuildResponse } from "./builder";
import { decodeImage, encodeImage } from "./images";

let builder: PetBuilder | null = null;
// Làm lần lượt từng lệnh: lệnh dựng sau không chen vào giữa lệnh trước.
let queue: Promise<void> = Promise.resolve();

const post = (response: BuildResponse) => (self as unknown as Worker).postMessage(response);

async function handle(request: BuildRequest): Promise<BuildResponse> {
  const { id } = request;
  switch (request.type) {
    case "load": {
      const sheet = await decodeImage(request.sheet);
      builder = new PetBuilder(cleanRows(sheetRows(sheet)), resample);
      return { id, type: "loaded", rows: builder.rows };
    }
    case "build": {
      if (!builder) throw new Error("Chưa nạp sheet.");
      const states = await builder.build(request.spec);
      return { id, type: "built", states, hints: builder.hints(request.spec) };
    }
    case "atlas": {
      // Dựng lại theo đúng `spec` được lưu (lấy từ bộ nhớ đệm nếu vừa dựng), không theo lần dựng gần nhất: người dùng
      // có thể đổi tiếp trong lúc đang lưu.
      if (!builder) throw new Error("Chưa nạp sheet.");
      const { atlas, animations } = packAtlas(await builder.build(request.spec));
      return { id, type: "atlas", webp: await encodeImage(atlas, "image/webp"), animations };
    }
  }
}

self.onmessage = (event: MessageEvent<BuildRequest>) => {
  const request = event.data;
  queue = queue.then(async () => {
    try {
      post(await handle(request));
    } catch (error) {
      if (error instanceof PetImportError) {
        post({ id: request.id, type: "error", code: error.code, params: error.params, message: error.message });
      } else {
        post({ id: request.id, type: "error", message: error instanceof Error ? error.message : String(error) });
      }
    }
  });
};
