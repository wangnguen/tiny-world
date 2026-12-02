import assert from "node:assert/strict";
import test from "node:test";
import { emptyImage } from "./prepare-sprites.mjs";
import { MOTIONS, SHEET_ROWS, STATES, animate, clean, jumpPhases, pickFrames, place, sheetRows, solidBounds } from "./import-pet.mjs";

const CELL = { width: 192, height: 208 };

// Một khối đặc w×h, đáy ở `bottom`, mép trái ở `left`.
function block(image, left, bottom, width, height) {
  for (let y = bottom - height + 1; y <= bottom; y++) {
    for (let x = left; x < left + width; x++) image.pixels.set([200, 120, 60, 255], (y * image.width + x) * 4);
  }
  return image;
}

function cell(left, bottom, width, height) {
  return block(emptyImage(CELL.width, CELL.height), left, bottom, width, height);
}

test("pet sheets yield the leading run of drawn cells per row", () => {
  const sheet = emptyImage(CELL.width * 8, CELL.height * 11);
  const counts = [7, 8, 8, 4, 5, 8, 6, 6, 6];
  counts.forEach((count, row) => {
    for (let col = 0; col < count; col++) block(sheet, col * CELL.width + 60, row * CELL.height + 190, 60, 120);
  });
  // A stray cell after a gap is not part of the animation.
  block(sheet, 7 * CELL.width + 60, 3 * CELL.height + 190, 60, 120);
  const rows = sheetRows(sheet);
  assert.deepEqual(SHEET_ROWS.map((name) => rows[name].length), counts);
});

test("jump phases follow the frame lifted highest", () => {
  // crouch (short), take-off, air (feet raised), touchdown (short), stand.
  const frames = [cell(60, 200, 60, 90), cell(60, 200, 60, 120), cell(60, 150, 60, 120), cell(60, 200, 60, 95), cell(60, 200, 60, 120)];
  assert.deepEqual(jumpPhases(frames), { crouch: 0, air: 2, touchdown: 3, stand: 4 });
  const jump = STATES.find((s) => s.name === "jump"), land = STATES.find((s) => s.name === "land");
  assert.deepEqual(pickFrames(jump, { jumping: frames }), [frames[0], frames[2], frames[3], frames[4]]);
  assert.deepEqual(pickFrames(land, { jumping: frames }), [frames[3], frames[3], frames[4], frames[4]]);
  // Without a lifted frame the phases are spread evenly.
  const flat = [0, 1, 2, 3].map(() => cell(60, 200, 60, 120));
  assert.deepEqual(jumpPhases(flat), { crouch: 0, air: 1, touchdown: 2, stand: 3 });
});

test("pick overrides choose rows and frames by index", () => {
  const failed = [cell(10, 200, 40, 100), cell(20, 200, 40, 100), cell(30, 200, 40, 100)];
  const dizzy = STATES.find((s) => s.name === "dizzy");
  assert.deepEqual(pickFrames(dizzy, { failed }), [failed[0]]);
  assert.deepEqual(pickFrames(dizzy, { failed }, { frames: [2] }), [failed[2]]);
  assert.throws(() => pickFrames(dizzy, { failed }, { frames: [5] }), /frame 5/);
});

test("pick refs name other rows and mirror frames", () => {
  const waving = [cell(10, 200, 40, 100), cell(20, 200, 40, 100)];
  const climb = STATES.find((s) => s.name === "climb");
  const [same, flipped] = pickFrames(climb, { "running-right": [cell(0, 200, 10, 10)], waving }, { frames: ["waving:1", "waving:1:flip"] });
  assert.equal(same, waving[1]);
  assert.deepEqual(solidBounds(flipped), { ...solidBounds(waving[1]), left: CELL.width - 60, right: CELL.width - 21 });
  assert.throws(() => pickFrames(climb, { "running-right": [], waving }, { frames: ["waving:1:upside"] }), /flip/);
});

test("code motions pivot where the pet is held or stands", () => {
  const body = cell(70, 190, 50, 120);
  // Swinging from the scruff: the top stays put while the feet move sideways.
  const swing = animate([body], "swing");
  assert.equal(swing.length, MOTIONS.swing.frames);
  const [still, side] = [swing[0], swing[2]].map((frame) => solidBounds(frame));
  const shift = Math.abs((side.left + side.right) / 2 - (still.left + still.right) / 2);
  assert.ok(shift > 3, "swung frame moves sideways");
  // The top corners tip a little around the held point, far less than the feet swing.
  assert.ok(Math.abs(side.top - still.top) < shift / 2, "held at the top");
  // Breathing keeps the feet on the ground and only lowers the head.
  const breathe = animate([body], "breathe").map((frame) => solidBounds(frame));
  assert.ok(breathe.every((box) => box.bottom === breathe[0].bottom));
  assert.ok(Math.max(...breathe.map((box) => box.top)) > breathe[0].top);
});

test("placed frames stand on the baseline and keep their relative offsets", () => {
  const frames = place([cell(20, 150, 40, 100), cell(50, 170, 40, 60)]);
  const [a, b] = frames.map((frame) => solidBounds(frame));
  assert.equal(a.bottom, 179);
  assert.equal(b.bottom, 179);
  assert.equal(b.left - a.left, 30, "horizontal offset between frames kept");
  assert.equal(Math.round((a.left + b.right) / 2), 96, "group centred");
});


test("cleanup drops background-removal specks but keeps drawn effects", () => {
  const frame = cell(60, 190, 60, 120);
  block(frame, 10, 20, 2, 2); // a speck: 4 solid pixels, away from the body
  block(frame, 150, 40, 8, 8); // a drawn effect (bubble, sparkle): 64 solid pixels
  frame.pixels.set([200, 200, 200, 20], (100 * CELL.width + 20) * 4); // a faint stray pixel
  const out = clean(frame);
  const alpha = (x, y) => out.pixels[(y * CELL.width + x) * 4 + 3];
  assert.equal(alpha(10, 20), 0, "speck removed");
  assert.equal(alpha(20, 100), 0, "faint stray pixel removed");
  assert.equal(alpha(150, 40), 255, "effect kept");
  assert.equal(alpha(80, 150), 255, "body kept");
});
