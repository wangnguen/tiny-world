import { describe, expect, it } from "vitest";
import { ZipError, findPetJson, findSheet, readZip } from "./zip";

interface File {
  name: string;
  data: Uint8Array;
  /** Dữ liệu đã nén deflate (method 8); không có thì lưu thẳng. */
  deflated?: Uint8Array;
  /** Cỡ ghi trong mục lục (mặc định đúng cỡ thật). */
  size?: number;
}

/** Zip tối giản: header cục bộ, mục lục, mục cuối; CRC để 0 (bộ đọc không kiểm). */
function makeZip(files: File[]): Uint8Array {
  const encoder = new TextEncoder();
  const parts: Uint8Array[] = [];
  const central: Uint8Array[] = [];
  let offset = 0;
  for (const file of files) {
    const name = encoder.encode(file.name);
    const body = file.deflated ?? file.data;
    const size = file.size ?? file.data.length;
    const local = new Uint8Array(30 + name.length);
    const lv = new DataView(local.buffer);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(8, file.deflated ? 8 : 0, true);
    lv.setUint32(18, body.length, true);
    lv.setUint32(22, size, true);
    lv.setUint16(26, name.length, true);
    local.set(name, 30);
    const entry = new Uint8Array(46 + name.length);
    const cv = new DataView(entry.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(10, file.deflated ? 8 : 0, true);
    cv.setUint32(20, body.length, true);
    cv.setUint32(24, size, true);
    cv.setUint16(28, name.length, true);
    cv.setUint32(42, offset, true);
    entry.set(name, 46);
    parts.push(local, body);
    central.push(entry);
    offset += local.length + body.length;
  }
  const centralSize = central.reduce((n, part) => n + part.length, 0);
  const end = new Uint8Array(22);
  const ev = new DataView(end.buffer);
  ev.setUint32(0, 0x06054b50, true);
  ev.setUint16(8, files.length, true);
  ev.setUint16(10, files.length, true);
  ev.setUint32(12, centralSize, true);
  ev.setUint32(16, offset, true);
  const all = [...parts, ...central, end];
  const out = new Uint8Array(all.reduce((n, part) => n + part.length, 0));
  let at = 0;
  for (const part of all) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

async function deflate(data: Uint8Array): Promise<Uint8Array> {
  const stream = new Blob([new Uint8Array(data)]).stream().pipeThrough(new CompressionStream("deflate-raw"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

describe("zip", () => {
  it("reads stored and deflated files", async () => {
    const json = new TextEncoder().encode('{"id":"boba","spritesheetPath":"spritesheet.webp"}');
    const sheet = new Uint8Array(5000).map((_, i) => i % 7);
    const zip = makeZip([
      { name: "pet.json", data: json },
      { name: "spritesheet.webp", data: sheet, deflated: await deflate(sheet) },
      { name: "extra/", data: new Uint8Array() },
    ]);
    const entries = readZip(zip);
    expect(entries.map((e) => e.name)).toEqual(["pet.json", "spritesheet.webp"]);
    expect(new TextDecoder().decode(await entries[0].read())).toContain("boba");
    expect(await entries[1].read()).toEqual(sheet);
  });

  it("rejects files that are not zips, and entries that inflate past their size", async () => {
    expect(() => readZip(new Uint8Array(100))).toThrow(ZipError);
    const data = new Uint8Array(4000).fill(1);
    const zip = makeZip([{ name: "big.webp", data, deflated: await deflate(data), size: 100 }]);
    await expect(readZip(zip)[0].read()).rejects.toThrow(ZipError);
  });
});

describe("pet files", () => {
  it("find the shallowest pet.json and its sheet", () => {
    const names = ["boba/pet.json", "boba/spritesheet.webp", "boba/preview/x.png", "other/deep/pet.json"];
    expect(findPetJson(names)).toBe("boba/pet.json");
    expect(findSheet(names, "boba/pet.json", "spritesheet.webp")).toBe("boba/spritesheet.webp");
    expect(findSheet(names, "boba/pet.json", "missing.webp")).toBe("boba/spritesheet.webp");
    expect(findSheet(["a/b/sheet.png", "c.webp"])).toBe("c.webp");
    expect(findPetJson(["sheet.webp"])).toBeUndefined();
  });
});
