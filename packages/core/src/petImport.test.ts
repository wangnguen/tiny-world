import { describe, expect, it } from "vitest";
import {
  IMPORT_STATES,
  MOTIONS,
  PET_BASELINE,
  PET_FRAME,
  PET_SHEET,
  PetBuilder,
  PetImportError,
  SHEET_ROWS,
  animate,
  buildStates,
  cleanFrame,
  cleanRows,
  emptyImage,
  formatFrameRef,
  jumpPhases,
  packAtlas,
  parseFrameRef,
  petManifest,
  pickFrames,
  place,
  resample,
  resizeRows,
  sheetRows,
  solidBounds,
  type BuiltState,
  type ImportSpec,
  type ImportState,
  type PetImage,
} from "./petImport";
import { ANIMATION_NAMES, parseSpriteManifest } from "./sprite";

const CELL = PET_SHEET.cell;

/** Một khối đặc w×h, đáy ở `bottom`, mép trái ở `left`. */
function block(image: PetImage, left: number, bottom: number, width: number, height: number): PetImage {
  for (let y = bottom - height + 1; y <= bottom; y++) {
    for (let x = left; x < left + width; x++) image.pixels.set([200, 120, 60, 255], (y * image.width + x) * 4);
  }
  return image;
}

/** Mã băm FNV-1a 32 bit, đủ để so hai ảnh. */
function fnv(bytes: Uint8Array): number {
  let hash = 0x811c9dc5;
  for (const byte of bytes) hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  return hash;
}

const cell = (left: number, bottom: number, width: number, height: number) =>
  block(emptyImage(CELL.width, CELL.height), left, bottom, width, height);
const state = (name: string): ImportState => IMPORT_STATES.find((s) => s.name === name)!;

/** Sheet đủ 9 hàng, mỗi hàng `counts[row]` ô vẽ một khối đứng chân ở đáy ô. */
function sheet(counts: number[]): PetImage {
  const image = emptyImage(CELL.width * 8, CELL.height * 11);
  counts.forEach((count, row) => {
    for (let col = 0; col < count; col++) block(image, col * CELL.width + 60, row * CELL.height + 190, 60, 120);
  });
  return image;
}

describe("pet sheet", () => {
  it("yields the leading run of drawn cells per row", () => {
    const counts = [7, 8, 8, 4, 5, 8, 6, 6, 6];
    const image = sheet(counts);
    // A stray cell after a gap is not part of the animation.
    block(image, 7 * CELL.width + 60, 3 * CELL.height + 190, 60, 120);
    const rows = sheetRows(image);
    expect(SHEET_ROWS.map((name) => rows[name].length)).toEqual(counts);
  });

  it("rejects sheets that are not the Codex pet grid", () => {
    const error = (() => {
      try {
        sheetRows(emptyImage(1024, 1024));
      } catch (e) {
        return e;
      }
    })();
    expect(error).toBeInstanceOf(PetImportError);
    expect((error as PetImportError).code).toBe("sheetSize");
  });
});

describe("frame picks", () => {
  it("follow the frame lifted highest for jump phases", () => {
    // crouch (short), take-off, air (feet raised), touchdown (short), stand.
    const frames = [cell(60, 200, 60, 90), cell(60, 200, 60, 120), cell(60, 150, 60, 120), cell(60, 200, 60, 95), cell(60, 200, 60, 120)];
    expect(jumpPhases(frames)).toEqual({ crouch: 0, air: 2, touchdown: 3, stand: 4 });
    expect(pickFrames(state("jump"), { jumping: frames })).toEqual([frames[0], frames[2], frames[3], frames[4]]);
    expect(pickFrames(state("land"), { jumping: frames })).toEqual([frames[3], frames[3], frames[4], frames[4]]);
    // Without a lifted frame the phases are spread evenly.
    const flat = [0, 1, 2, 3].map(() => cell(60, 200, 60, 120));
    expect(jumpPhases(flat)).toEqual({ crouch: 0, air: 1, touchdown: 2, stand: 3 });
  });

  it("choose rows and frames by index", () => {
    const failed = [cell(10, 200, 40, 100), cell(20, 200, 40, 100), cell(30, 200, 40, 100)];
    expect(pickFrames(state("dizzy"), { failed })).toEqual([failed[0]]);
    expect(pickFrames(state("dizzy"), { failed }, { frames: [2] })).toEqual([failed[2]]);
    expect(() => pickFrames(state("dizzy"), { failed }, { frames: [5] })).toThrow(/frame 5/);
  });

  it("take a whole other row when only the row is chosen", () => {
    const waiting = [cell(10, 200, 40, 100), cell(20, 200, 40, 100)];
    expect(pickFrames(state("fall"), { waiting }, { row: "waiting" })).toEqual(waiting);
  });

  it("name other rows and mirror frames", () => {
    const waving = [cell(10, 200, 40, 100), cell(20, 200, 40, 100)];
    const rows = { "running-right": [cell(0, 200, 10, 10)], waving };
    const [same, flipped] = pickFrames(state("climb"), rows, { frames: ["waving:1", "waving:1:flip"] });
    expect(same).toBe(waving[1]);
    expect(solidBounds(flipped)).toEqual({ ...solidBounds(waving[1]), left: CELL.width - 60, right: CELL.width - 21 });
    expect(() => pickFrames(state("climb"), rows, { frames: ["waving:1:upside"] })).toThrow(/flip/);
  });

  it("read and write frame refs", () => {
    expect(parseFrameRef(2, "waving")).toEqual({ row: "waving", index: 2, flip: false });
    expect(parseFrameRef("failed:3:flip", "waving")).toEqual({ row: "failed", index: 3, flip: true });
    expect(parseFrameRef("failed:x", "waving")).toBeNull();
    expect(parseFrameRef(-1, "waving")).toBeNull();
    expect(formatFrameRef({ row: "idle", index: 4, flip: true })).toBe("idle:4:flip");
  });
});

describe("frame transforms", () => {
  it("pivot code motions where the pet is held or stands", () => {
    const body = cell(70, 190, 50, 120);
    // Swinging from the scruff: the top stays put while the feet move sideways.
    const swing = animate([body], "swing");
    expect(swing).toHaveLength(MOTIONS.swing.frames);
    const [still, side] = [swing[0], swing[2]].map((frame) => solidBounds(frame)!);
    const shift = Math.abs((side.left + side.right) / 2 - (still.left + still.right) / 2);
    expect(shift).toBeGreaterThan(3);
    // The top corners tip a little around the held point, far less than the feet swing.
    expect(Math.abs(side.top - still.top)).toBeLessThan(shift / 2);
    // Breathing keeps the feet on the ground and only lowers the head.
    const breathe = animate([body], "breathe").map((frame) => solidBounds(frame)!);
    expect(breathe.every((box) => box.bottom === breathe[0].bottom)).toBe(true);
    expect(Math.max(...breathe.map((box) => box.top))).toBeGreaterThan(breathe[0].top);
  });

  it("stand placed frames on the baseline and keep their relative offsets", () => {
    const [a, b] = place([cell(20, 150, 40, 100), cell(50, 170, 40, 60)]).map((frame) => solidBounds(frame)!);
    expect(a.bottom).toBe(PET_BASELINE);
    expect(b.bottom).toBe(PET_BASELINE);
    expect(b.left - a.left).toBe(30);
    expect(Math.round((a.left + b.right) / 2)).toBe(96);
  });

  it("drop background-removal specks but keep drawn effects", () => {
    const frame = cell(60, 190, 60, 120);
    block(frame, 10, 20, 2, 2); // a speck: 4 solid pixels, away from the body
    block(frame, 150, 40, 8, 8); // a drawn effect (bubble, sparkle): 64 solid pixels
    frame.pixels.set([200, 200, 200, 20], (100 * CELL.width + 20) * 4); // a faint stray pixel
    const out = cleanFrame(frame);
    const alpha = (x: number, y: number) => out.pixels[(y * CELL.width + x) * 4 + 3];
    expect(alpha(10, 20)).toBe(0);
    expect(alpha(20, 100)).toBe(0);
    expect(alpha(150, 40)).toBe(255);
    expect(alpha(80, 150)).toBe(255);
  });

  it("resample to the rounded size without dark fringes", () => {
    const image = cell(60, 190, 60, 120);
    const half = resample(image, 0.5);
    expect([half.width, half.height]).toEqual([96, 104]);
    const box = solidBounds(half)!;
    expect(box.width).toBeGreaterThanOrEqual(29);
    expect(box.width).toBeLessThanOrEqual(31);
    // Edge pixels keep the body's colour instead of fading towards black.
    for (let p = 0; p < half.width * half.height; p++) {
      if (half.pixels[p * 4 + 3] < 16) continue;
      expect(Math.abs(half.pixels[p * 4] - 200)).toBeLessThanOrEqual(2);
      expect(Math.abs(half.pixels[p * 4 + 1] - 120)).toBeLessThanOrEqual(2);
    }
  });
});

describe("built pack", () => {
  it("has all 12 animations on the baseline, with repeated states sharing a row", async () => {
    const rows = cleanRows(sheetRows(sheet([6, 8, 8, 4, 5, 8, 6, 6, 6])));
    const states = await buildStates({ pick: { sleep: { row: "waiting", frames: [1], motion: "breathe" } } }, rows, resample);
    expect(states.map((s) => s.name).sort()).toEqual([...ANIMATION_NAMES].sort());
    const byName = Object.fromEntries(states.map((s) => [s.name, s]));
    expect(byName.jump.frames).toHaveLength(4);
    expect(byName.dizzy.frames).toHaveLength(1);
    expect(byName.sleep.frames).toHaveLength(MOTIONS.breathe.frames);
    expect(byName.react.fps).toBeGreaterThanOrEqual(byName.react.frames.length / 0.5);
    for (const { frames } of states) {
      for (const frame of frames) {
        expect(frame.width).toBe(PET_FRAME);
        expect(solidBounds(frame)!.bottom).toBe(PET_BASELINE);
      }
    }
    const { atlas, animations } = packAtlas(states);
    // walk and run use the same frames, so does perch with idle.
    expect(animations.run.row).toBe(animations.walk.row);
    expect(animations.perch.row).toBe(animations.idle.row);
    expect(atlas.height).toBe(PET_FRAME * (new Set(Object.values(animations).map((a) => a.row)).size));
    const manifest = parseSpriteManifest(petManifest("Test", animations));
    expect(Object.keys(manifest.animations).sort()).toEqual([...ANIMATION_NAMES].sort());
  });

  it("is rebuilt by PetBuilder exactly like buildStates, also after edits", async () => {
    const rows = cleanRows(sheetRows(sheet([6, 8, 8, 4, 5, 8, 6, 6, 6])));
    const builder = new PetBuilder(rows, resample);
    const specs: ImportSpec[] = [
      {},
      { pick: { sleep: { row: "waiting", frames: [1], motion: "breathe" } } },
      { pick: { sleep: { row: "waiting", frames: [1], motion: "breathe" }, climb: { frames: ["waving:2:flip"] } } },
      { height: 110, sizes: { jumping: 1.1 }, pick: { dizzy: { frames: ["failed:3"] } } },
    ];
    // So mã băm của pixel: toEqual trên vài chục mảng 147 KB chậm cả phút.
    const digest = (states: BuiltState[]) =>
      states.map(({ name, fps, loop, frames }) => ({ name, fps, loop, frames: frames.map((frame) => fnv(frame.pixels)) }));
    for (const spec of specs) {
      const expected = await buildStates(spec, await resizeRows(rows, spec.sizes, resample), resample);
      expect(digest(await builder.build(spec))).toEqual(digest(expected));
    }
  }, 30_000);
});
