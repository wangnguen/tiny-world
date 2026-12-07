#!/usr/bin/env node
// Bảng cá của góc câu cá: hình pixel (cá thường dựng theo thông số, tôm, ba ba và rác vẽ tay từng ô), hạng, cỡ, bóng
// dưới nước và điều kiện ra cá. Overlay (Rust) và Cài đặt (React) cùng đọc packages/core/src/fish.json.
//
//   node scripts/fish.mjs                      ghi packages/core/src/fish.json
//   node scripts/fish.mjs --check              báo lỗi nếu fish.json chưa khớp script
//   node scripts/fish.mjs --preview <file.png> ảnh xem thử mọi loài, kèm hai biến thể màu

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "packages/core/src/fish.json");

// Màu.

const rgb = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const css = (v) => "#" + v.map((x) => Math.round(Math.max(0, Math.min(255, x))).toString(16).padStart(2, "0")).join("");
const mix = (a, b, t) => css(rgb(a).map((x, i) => x + (rgb(b)[i] - x) * t));
const darken = (c, t) => mix(c, "#000000", t);
const lighten = (c, t) => mix(c, "#ffffff", t);
const luma = (c) => {
  const [r, g, b] = rgb(c);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
};

/** Biến thể màu: đổi mọi màu theo độ sáng sang dải màu của biến thể, giữ mắt (bạch tạng thì mắt đỏ). */
const RAMPS = {
  albino: ["#a8807c", "#e6c3bc", "#fff7f1"],
  gold: ["#6e4108", "#cf9420", "#ffeaa2"],
};

function variant(palette, kind) {
  const keys = Object.keys(palette).filter((k) => k !== "E" && k !== "W");
  const lumas = keys.map((k) => luma(palette[k]));
  const lo = Math.min(...lumas);
  const hi = Math.max(...lumas);
  const [dark, mid, light] = RAMPS[kind];
  const out = {};
  for (const [k, color] of Object.entries(palette)) {
    if (k === "W") out[k] = color;
    else if (k === "E") out[k] = kind === "albino" ? "#b8322a" : color;
    else {
      const t = hi > lo ? (luma(color) - lo) / (hi - lo) : 0.5;
      out[k] = t < 0.5 ? mix(dark, mid, t * 2) : mix(mid, light, (t - 0.5) * 2);
    }
  }
  return out;
}

// Dựng cá theo thông số. Cá quay sang phải; x tính theo ô, `u` chạy dọc thân từ gốc đuôi (0) tới mõm (1).

function inside(points, x, y) {
  let hit = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const [xi, yi] = points[i];
    const [xj, yj] = points[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) hit = !hit;
  }
  return hit;
}

/** Nét thẳng một ô từ (x1, y1) tới (x2, y2), mỗi bước một ô theo trục dài hơn. */
function line(x1, y1, x2, y2) {
  const steps = Math.max(Math.abs(x2 - x1), Math.abs(y2 - y1), 1);
  const cells = [];
  for (let i = 0; i <= steps; i++) {
    cells.push([Math.round(x1 + ((x2 - x1) * i) / steps), Math.round(y1 + ((y2 - y1) * i) / steps)]);
  }
  return cells;
}

/** Số ngẫu nhiên cố định theo ô, để đốm luôn nằm đúng chỗ cũ. */
function hash(x, y, seed) {
  let h = (x * 374761393 + y * 668265263 + seed * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

function fish(spec, seed) {
  const {
    len,
    depth,
    peak = 0.5,
    ped = 0.4,
    nose = 0.5,
    arch = 0.1,
    tail = { kind: "fork", len: 4, spread: 1.1 },
    fins = [],
    pectoral = true,
    barbels = null,
    eye = 0.84,
    eyeLow = 0.32,
    gill = true,
    pattern = [],
    wave = 0,
    beak = 0,
    colors,
  } = spec;
  const half = depth / 2;
  const tailLen = tail.kind === "none" ? 0 : tail.len;
  const pad = 4;
  const W = Math.ceil(pad + tailLen + len + pad + 6);
  const H = Math.ceil(depth * 2 + 12);
  const cy = Math.floor(H / 2) + (depth % 2 ? 0.5 : 0);
  const x0 = pad + tailLen;
  const grid = Array.from({ length: H }, () => Array(W).fill("."));
  const profile = (u) => {
    if (u < peak) return half * (ped + (1 - ped) * Math.sin(((u / peak) * Math.PI) / 2) ** 0.9);
    return half * (1 - (1 - nose) * ((u - peak) / (1 - peak)) ** 2.4);
  };
  // Thân dài (lươn, chình) uốn lượn: đường giữa thân lên xuống theo hình sin, đầu giữ thẳng.
  const mid = (u) => cy + wave * Math.sin(u * Math.PI * 2.2) * Math.min(1, (1 - u) * 4);
  const top = (u) => mid(u) - profile(u) * (1 + arch);
  const bottom = (u) => mid(u) + profile(u) * (1 - arch);
  const at = (u) => x0 + u * len;
  const fill = (points, c) => {
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) if (inside(points, x + 0.5, y + 0.5)) grid[y][x] = c;
  };

  // Vây và đuôi vẽ trước, thân vẽ đè lên.
  const s = tail.spread * half;
  const L = tail.len;
  const tails = {
    // Hai thuỳ đầy: mép ngoài hơi phình, mép trong lượn về chỗ chẻ.
    fork: [
      [x0 + 0.6, top(0)], [x0 - L * 0.5, cy - s * 0.8], [x0 - L, cy - s], [x0 - L * 0.62, cy - s * 0.3],
      [x0 - L * 0.32, cy], [x0 - L * 0.62, cy + s * 0.3], [x0 - L, cy + s], [x0 - L * 0.5, cy + s * 0.8],
      [x0 + 0.6, bottom(0)],
    ],
    round: [[x0 + 0.6, top(0)], [x0 - L * 0.65, cy - s], [x0 - L, cy - s * 0.45], [x0 - L, cy + s * 0.45], [x0 - L * 0.65, cy + s], [x0 + 0.6, bottom(0)]],
    square: [[x0 + 0.6, top(0)], [x0 - L, cy - s], [x0 - L, cy + s], [x0 + 0.6, bottom(0)]],
    fan: [[x0 + 0.6, top(0)], [x0 - L * 0.55, cy - s * 1.25], [x0 - L, cy - s * 0.85], [x0 - L * 0.7, cy], [x0 - L, cy + s * 0.85], [x0 - L * 0.55, cy + s * 1.25], [x0 + 0.6, bottom(0)]],
  };
  if (tails[tail.kind]) fill(tails[tail.kind], "F");
  for (const fin of fins) {
    const [from, to] = fin.at;
    const up = fin.side !== "bottom";
    const edge = (u) => (up ? top(u) + 0.6 : bottom(u) - 0.6);
    const out = (u, h) => (up ? top(u) - h : bottom(u) + h);
    const base = [];
    for (let i = 0; i <= 8; i++) base.push(from + ((to - from) * i) / 8);
    // Vây nhô cao ở phía trước, thấp dần về phía đuôi (vây lưng), vây dưới thì ngược lại.
    const front = up ? to : from;
    const back = up ? from : to;
    const ridge = [
      [at(back), out(back, fin.h * 0.45)],
      [at(front + (back - front) * 0.25), out(front + (back - front) * 0.25, fin.h)],
      [at(front), out(front, fin.h * 0.7)],
    ];
    const points = [...base.map((u) => [at(u), edge(u)]), ...(up ? ridge.reverse() : ridge)];
    fill(up ? [...base.map((u) => [at(u), edge(u)]).reverse(), ...ridge.reverse()] : points, "F");
    if (fin.spiny) {
      // Gai: cắt hàng trên cùng của vây cách một ô.
      for (let x = Math.floor(at(from)); x <= Math.ceil(at(to)); x++) {
        const col = grid.map((row) => row[x]);
        const y = up ? col.indexOf("F") : col.lastIndexOf("F");
        if (y >= 0 && x % 2 === 0 && grid[up ? y + 1 : y - 1]?.[x] === "F") grid[y][x] = ".";
      }
    }
  }

  // Thân: lưng, hông, bụng.
  const shade = {};
  for (let x = Math.floor(x0); x < x0 + len; x++) {
    const u = (x + 0.5 - x0) / len;
    const t = top(u);
    const b = bottom(u);
    for (let y = 0; y < H; y++) {
      const yc = y + 0.5;
      if (yc < t - 0.15 || yc > b + 0.15) continue;
      const d = (yc - t) / (b - t);
      grid[y][x] = d < 0.3 ? "B" : d < 0.66 ? "Y" : "L";
      shade[`${x},${y}`] = { u, d };
    }
  }
  const body = (x, y) => shade[`${x},${y}`];
  for (const p of pattern) {
    // `c`: hoa văn vẽ bằng màu khác (khai trong `colors.extra`), cho cá nhiều màu như koi, neon, cầu vồng.
    const P = p.c ?? "P";
    const H = p.c ?? "H";
    for (const [key, { u, d }] of Object.entries(shade)) {
      const [x, y] = key.split(",").map(Number);
      const from = p.from ?? 0.08;
      const to = p.to ?? 0.8;
      if (u < from || u > to) continue;
      if (p.kind === "bars" && (x - x0) % p.every === 0 && d > 0.05 && d < (p.down ?? 0.72)) grid[y][x] = P;
      if (p.kind === "spots" && d < (p.down ?? 0.62) && hash(x, y, seed + (p.seed ?? 0)) < p.density) grid[y][x] = P;
      if (p.kind === "scales" && d > 0.18 && d < 0.68 && y % 2 === 0 && (x + y / 2) % 2 === 0) grid[y][x] = H;
      if (p.kind === "line" && Math.abs(d - (p.d ?? 0.42)) < 0.5 / (bottom(u) - top(u)) + 0.02) grid[y][x] = P;
      if (p.kind === "blotch" && d < 0.75 && (x - x0 + Math.round(d * 4) + Math.floor(y / 3)) % 5 < 2) grid[y][x] = P;
    }
  }
  if (pectoral) {
    const u = eye - 0.24;
    const px = at(u);
    const py = top(u) + (bottom(u) - top(u)) * 0.62;
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const dx = (x + 0.5 - px) / 1.6;
        const dy = (y + 0.5 - py) / 0.9;
        if (dx * dx + dy * dy <= 1 && body(x, y)) grid[y][x] = "F";
      }
    }
  }
  if (gill) {
    const u = eye - 0.13;
    for (const [key, { d }] of Object.entries(shade)) {
      const [x, y] = key.split(",").map(Number);
      const gx = Math.round(at(u) - 0.5 + Math.abs(d - 0.5) * 2);
      if (x === gx && d > 0.15 && d < 0.85) grid[y][x] = "G";
    }
  }
  const ex = Math.floor(at(eye));
  const ey = Math.floor(top(eye) + (bottom(eye) - top(eye)) * eyeLow);
  grid[ey][ex] = "E";
  if (depth >= 8) grid[ey][ex - 1] = "W";
  // Miệng: ô sẫm ở mõm, ngay dưới giữa.
  const mouthX = Math.floor(x0 + len - 1);
  const mouthY = Math.floor(cy + profile(0.97) * 0.15);
  if (body(mouthX, mouthY)) grid[mouthY][mouthX] = "M";

  // Viền: ô trống sát cạnh (4 phía) ô có màu.
  const filled = (x, y) => grid[y]?.[x] !== undefined && grid[y][x] !== "." && grid[y][x] !== "K";
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      if (grid[y][x] === "." && (filled(x - 1, y) || filled(x + 1, y) || filled(x, y - 1) || filled(x, y + 1))) {
        grid[y][x] = "K";
      }
    }
  }
  // Râu: nét một ô, không viền.
  if (barbels) {
    const whisker = (x1, y1, x2, y2) => {
      for (const [x, y] of line(x1, y1, x2, y2)) if (grid[y]?.[x] === ".") grid[y][x] = "R";
    };
    const sx = mouthX + 1;
    whisker(sx, mouthY + 1, sx + Math.round(barbels.len * (barbels.forward ?? 0.6)), mouthY + barbels.len);
    if (barbels.top) whisker(sx, mouthY - 1, sx + barbels.top, mouthY - 1 + Math.round(barbels.top * 0.5));
  }
  const outline = colors.outline ?? darken(colors.back, 0.55);
  const palette = {
    K: outline,
    B: colors.back,
    Y: colors.body,
    L: colors.belly,
    F: colors.fin,
    P: colors.pattern ?? darken(colors.back, 0.25),
    H: colors.highlight ?? lighten(colors.body, 0.28),
    G: darken(colors.body, 0.22),
    M: outline,
    E: colors.eye ?? "#1c1915",
    W: "#f3efe6",
    R: colors.barbel ?? darken(colors.fin, 0.15),
    ...colors.extra,
  };
  return crop(grid.map((row) => row.join("")), palette);
}

/** Cắt bỏ hàng, cột trống quanh hình; chỉ giữ màu có dùng. */
function crop(rows, palette) {
  const ys = rows.map((r, y) => (/[^.]/.test(r) ? y : -1)).filter((y) => y >= 0);
  const cols = rows[0].length;
  const xs = [];
  for (let x = 0; x < cols; x++) if (rows.some((r) => r[x] !== ".")) xs.push(x);
  const out = rows.slice(ys[0], ys.at(-1) + 1).map((r) => r.slice(xs[0], xs.at(-1) + 1));
  const used = Object.fromEntries(Object.entries(palette).filter(([k]) => out.some((r) => r.includes(k))));
  return { rows: out, palette: used };
}

/** Hình vẽ tay: `rows` dùng chữ cái trong `palette`, chấm là trong suốt. */
const hand = (rows, palette) => crop(rows, palette);

/**
 * Hình dựng từ elip, đa giác (vẽ lần lượt, sau đè trước); `paint` đổi màu từng ô (đốm, lỗ), `dots` đặt từng ô (mắt),
 * rồi viền; `lines` (chân, râu) vẽ sau viền, chỉ vào ô trống.
 */
function shapes({ w, h, parts, paint = null, dots = [], lines = [], palette }) {
  const grid = Array.from({ length: h }, () => Array(w).fill("."));
  for (const part of parts) {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const [px, py] = [x + 0.5, y + 0.5];
        let hit = false;
        if (part.ellipse) {
          const [cx, cy, rx, ry] = part.ellipse;
          hit = ((px - cx) / rx) ** 2 + ((py - cy) / ry) ** 2 <= 1 && (part.above === undefined || py <= part.above);
        }
        if (part.poly) hit = inside(part.poly, px, py);
        if (hit) grid[y][x] = part.c;
      }
    }
  }
  if (paint) {
    const before = grid.map((row) => [...row]);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) grid[y][x] = paint(x, y, before[y][x], before);
  }
  for (const [x, y, c] of dots) grid[y][x] = c;
  const filled = (x, y) => grid[y]?.[x] !== undefined && grid[y][x] !== "." && grid[y][x] !== "K";
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      if (grid[y][x] === "." && (filled(x - 1, y) || filled(x + 1, y) || filled(x, y - 1) || filled(x, y + 1))) {
        grid[y][x] = "K";
      }
    }
  }
  for (const [x1, y1, x2, y2, c] of lines) {
    for (const [x, y] of line(x1, y1, x2, y2)) if (grid[y]?.[x] === ".") grid[y][x] = c;
  }
  return crop(grid.map((row) => row.join("")), palette);
}

/** Rùa nhìn từ trên xuống: mai tròn dẹt có vành, bốn chân chèo, cổ dài, mõm nhọn (ba ba, rùa vàng). */
const turtle = (palette) =>
  shapes({
    w: 27, h: 17,
    parts: [
      ...[[7.5, 3], [16.5, 3], [7.5, 14], [16.5, 14]].map(([x, y]) => ({ ellipse: [x, y, 1.9, 1.5], c: "H" })),
      { poly: [[3.4, 8], [0.6, 8.5], [3.4, 9]], c: "H" },
      { ellipse: [21.6, 8.5, 2.8, 1.7], c: "H" },
      { poly: [[23.6, 7.7], [26.4, 8.5], [23.6, 9.3]], c: "H" },
      { ellipse: [12, 8.5, 8.4, 6.2], c: "L" },
      { ellipse: [12, 8.5, 6.6, 4.6], c: "S" },
    ],
    paint: (x, y, c) => (c === "S" && hash(x, y, 7) < 0.2 ? "P" : c),
    dots: [[22, 7, "E"], [22, 9, "E"]],
    palette,
  });

// Các loài. `size`: cỡ thật (cm), bóng dưới nước to nhỏ theo cỡ của từng con. `only`: chỉ ra khi đúng điều kiện;
// `more`: mỗi điều kiện đúng thì dễ ra gấp `t.boost` lần. Điều kiện: `time` (dawn 5–7 giờ, day 7–17, dusk 17–19,
// night 19–5), `sky` (như Sky), `lunar` ([tháng, ngày] từ, tới; tính cả hai đầu), `mutation` (đột biến của ao,
// native/src/sim/mutation.rs: mist, rainbow, meteor, aurora, bubbles, gold), `pond` (kiểu hồ đang dùng,
// native/src/pond/looks.rs).

/** Loài riêng của kiểu hồ `pond`: chỉ ra ở hồ đó, và ở đó thì dễ ra hơn (gấp `t.boost` lần). */
const atPond = (pond) => ({ only: { pond: [pond] }, more: [{ pond: [pond] }] });

const SPECIES = [
  // Thường.
  {
    id: "diec", tier: "common", size: [8, 20],
    art: { len: 12, depth: 7, ped: 0.42, arch: 0.14, tail: { kind: "fork", len: 4, spread: 1.05 },
      fins: [{ at: [0.32, 0.74], h: 2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#5d6848", body: "#a2a886", belly: "#e0dec6", fin: "#8e825d" } },
  },
  {
    id: "bong", tier: "common", size: [6, 15],
    art: { len: 11, depth: 5, peak: 0.62, ped: 0.55, nose: 0.68, arch: 0.04, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.38, 0.52], h: 1.6 }, { at: [0.14, 0.32], h: 1.2 }, { at: [0.12, 0.3], h: 1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.28 }],
      colors: { back: "#6d5b43", body: "#a68e6b", belly: "#ddcfae", fin: "#94805f", pattern: "#4a3c2c" } },
  },
  {
    id: "ro-phi", tier: "common", size: [12, 35],
    art: { len: 13, depth: 8, ped: 0.46, nose: 0.45, arch: 0.12, tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.14, 0.8], h: 2, spiny: true }, { at: [0.1, 0.34], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "bars", every: 3, from: 0.1, to: 0.72 }],
      colors: { back: "#4d5c58", body: "#8c9c94", belly: "#d3dacf", fin: "#8a6f68", pattern: "#6c7b74" } },
  },
  {
    id: "me", tier: "common", size: [20, 50],
    art: { len: 15, depth: 7, peak: 0.45, ped: 0.36, nose: 0.55, arch: -0.05, eyeLow: 0.55,
      tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.46, 0.58], h: 2.2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#6e7a85", body: "#b8c1c7", belly: "#e9ecee", fin: "#98a1a6" } },
  },
  {
    id: "chep", tier: "common", size: [20, 60], more: [{ time: ["dawn"] }],
    art: { len: 16, depth: 8, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.3, 0.78], h: 2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 2, forward: 0.5 }, pattern: [{ kind: "scales" }],
      colors: { back: "#6b5326", body: "#b08a40", belly: "#e2cd8e", fin: "#9a7440" } },
  },
  {
    id: "chach", tier: "common", size: [10, 25], more: [{ sky: ["rain", "storm"] }],
    art: { len: 15, depth: 4, ped: 0.62, nose: 0.55, arch: 0.04, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.36, 0.5], h: 1.2 }, { at: [0.16, 0.28], h: 1, side: "bottom" }], pectoral: false, gill: false,
      barbels: { len: 2, forward: 0.8 }, pattern: [{ kind: "spots", density: 0.35, down: 0.75 }],
      colors: { back: "#6a5a3e", body: "#a08a5c", belly: "#d8c9a0", fin: "#8a7650", pattern: "#4f412b" } },
  },
  {
    id: "that-lat", tier: "common", size: [15, 40],
    art: { len: 16, depth: 7, peak: 0.66, ped: 0.22, nose: 0.42, arch: 0.28, tail: { kind: "round", len: 2, spread: 0.7 },
      fins: [{ at: [0.58, 0.65], h: 1.5 }, { at: [0.0, 0.62], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.12, from: 0.05, to: 0.6 }],
      colors: { back: "#6b7176", body: "#aab0b2", belly: "#e2e4e0", fin: "#9aa0a0", pattern: "#585e63" } },
  },
  {
    id: "troi", tier: "common", size: [20, 50],
    art: { len: 15, depth: 6, ped: 0.4, nose: 0.5, arch: 0.08, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.42, 0.62], h: 2.2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#5e6670", body: "#a9b0b6", belly: "#e6e8e6", fin: "#c07a6a" } },
  },
  {
    id: "long-tong", tier: "common", size: [4, 9],
    art: { len: 9, depth: 4, ped: 0.45, nose: 0.55, arch: 0.05, tail: { kind: "fork", len: 3, spread: 1.1 },
      fins: [{ at: [0.4, 0.58], h: 1.4 }, { at: [0.12, 0.3], h: 1, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "line", d: 0.5, from: 0.02, to: 0.85 }],
      colors: { back: "#7c8a72", body: "#c4cab4", belly: "#eef0e2", fin: "#d8a24a", pattern: "#2f3a34" } },
  },
  {
    id: "muong", tier: "common", size: [10, 20],
    art: { len: 12, depth: 4, ped: 0.4, nose: 0.5, arch: 0.02, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.45, 0.6], h: 1.6 }, { at: [0.15, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.45 }],
      colors: { back: "#6f7c88", body: "#c6ced4", belly: "#f0f2f2", fin: "#b8bfc4", pattern: "#9aa4ae" } },
  },
  {
    id: "sac-ran", tier: "common", size: [10, 25],
    art: { len: 11, depth: 7, ped: 0.5, nose: 0.5, arch: 0.1, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.1, 0.7], h: 1.6 }, { at: [0.0, 0.55], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "bars", every: 2, from: 0.1, to: 0.75, down: 0.9 }],
      colors: { back: "#4e5a3c", body: "#a4ac80", belly: "#dcdcb8", fin: "#6d744e", pattern: "#2a3018" } },
  },
  {
    id: "chay", tier: "common", size: [15, 40],
    art: { len: 15, depth: 6, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 5, spread: 1.1 },
      fins: [{ at: [0.42, 0.6], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#5a6a74", body: "#a8b4ba", belly: "#e8ecea", fin: "#a0a8a6", eye: "#b3261e" } },
  },
  {
    id: "dieu-hong", tier: "common", size: [15, 40],
    art: { len: 13, depth: 8, ped: 0.46, nose: 0.45, arch: 0.12, tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.14, 0.8], h: 2, spiny: true }, { at: [0.1, 0.34], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#c4503c", body: "#ec8a6c", belly: "#f8d0b8", fin: "#d9644a" } },
  },
  {
    id: "tre-phi", tier: "common", size: [25, 60], more: [{ time: ["dusk", "night"] }],
    art: { len: 19, depth: 5, peak: 0.62, ped: 0.55, nose: 0.62, arch: 0.02, tail: { kind: "round", len: 3, spread: 0.8 },
      fins: [{ at: [0.08, 0.72], h: 1.2 }, { at: [0.04, 0.56], h: 1.2, side: "bottom" }], gill: false,
      barbels: { len: 3, forward: 1.2, top: 3 }, pattern: [{ kind: "spots", density: 0.2 }],
      colors: { back: "#4e5157", body: "#7f848a", belly: "#c9c6bc", fin: "#62666b", pattern: "#3a3d42" } },
  },
  {
    id: "me-hoa", tier: "common", size: [30, 70],
    art: { len: 16, depth: 8, peak: 0.42, ped: 0.34, nose: 0.58, arch: -0.05, eyeLow: 0.58,
      tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.46, 0.58], h: 2.2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.14 }],
      colors: { back: "#5c5a52", body: "#a39d8c", belly: "#e4dfd2", fin: "#8a8578", pattern: "#3e3c36" } },
  },
  {
    id: "keo", tier: "common", size: [10, 20], more: [{ time: ["dawn"] }],
    art: { len: 13, depth: 4, peak: 0.7, ped: 0.6, nose: 0.7, arch: 0, eyeLow: 0.15, eye: 0.86,
      tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.48, 0.62], h: 1.4 }, { at: [0.1, 0.4], h: 1.2 }, { at: [0.08, 0.4], h: 1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.22, down: 0.6 }],
      colors: { back: "#6b6f62", body: "#a9ab98", belly: "#dcdac8", fin: "#8a8c78", pattern: "#4b4e43" } },
  },
  {
    id: "thoi-loi", tier: "common", size: [8, 20], more: [{ sky: ["sunny", "clear"] }],
    art: { len: 12, depth: 5, peak: 0.75, ped: 0.6, nose: 0.78, arch: 0.1, eyeLow: 0.05, eye: 0.82,
      tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.15, 0.45], h: 2.4 }, { at: [0.5, 0.65], h: 1.5 }, { at: [0.08, 0.4], h: 1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.25 }],
      colors: { back: "#5c5a48", body: "#8d8a70", belly: "#cfc9ad", fin: "#4a6b80", pattern: "#7bc0e0" } },
  },
  {
    id: "doi", tier: "common", size: [20, 45], more: [{ time: ["dawn"] }],
    art: { len: 16, depth: 6, ped: 0.4, nose: 0.55, arch: 0.02, tail: { kind: "fork", len: 5, spread: 1.1 },
      fins: [{ at: [0.5, 0.6], h: 1.6 }, { at: [0.18, 0.3], h: 1.4 }, { at: [0.15, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.3 }, { kind: "line", d: 0.5 }],
      colors: { back: "#4e5c68", body: "#a6b0b8", belly: "#eceee9", fin: "#8a949c", pattern: "#56626e" } },
  },
  {
    id: "he", tier: "common", size: [15, 35],
    art: { len: 13, depth: 8, ped: 0.4, nose: 0.45, arch: 0.12, tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.32, 0.62], h: 2.2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#8a8f86", body: "#c8ccc0", belly: "#f0efe6", fin: "#d9472f" } },
  },
  {
    id: "bay-mau", tier: "common", size: [3, 6], more: [{ time: ["day"] }],
    art: { len: 7, depth: 4, ped: 0.5, nose: 0.5, arch: 0.08, tail: { kind: "fan", len: 6, spread: 1.6 },
      fins: [{ at: [0.3, 0.6], h: 1.6 }], pectoral: false, gill: false,
      colors: { back: "#7d8a8a", body: "#b8c4c0", belly: "#e8ece6", fin: "#e05a8a", outline: "#3a4446" } },
  },
  {
    id: "nganh", tier: "common", size: [20, 45], more: [{ time: ["night"] }],
    art: { len: 16, depth: 5, peak: 0.55, ped: 0.45, nose: 0.55, arch: 0.04, tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.5, 0.62], h: 2.2 }, { at: [0.12, 0.24], h: 1 }, { at: [0.1, 0.3], h: 1.3, side: "bottom" }],
      barbels: { len: 3, forward: 1.1, top: 2 }, gill: false,
      colors: { back: "#7a6a42", body: "#b9a46c", belly: "#e8dcb4", fin: "#a08a56" } },
  },
  {
    id: "chot", tier: "common", size: [8, 18], more: [{ time: ["night"] }],
    art: { len: 12, depth: 4, peak: 0.55, ped: 0.5, nose: 0.55, arch: 0.03, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.5, 0.64], h: 1.8 }, { at: [0.12, 0.22], h: 1 }, { at: [0.1, 0.3], h: 1, side: "bottom" }],
      barbels: { len: 3, forward: 1.4, top: 2 }, gill: false, pattern: [{ kind: "line", d: 0.5 }],
      colors: { back: "#6a6048", body: "#b0a682", belly: "#e4dcbc", fin: "#9a9070", pattern: "#4a4232" } },
  },
  {
    id: "me-vinh", tier: "common", size: [15, 35],
    art: { len: 13, depth: 8, ped: 0.4, nose: 0.48, arch: 0.12, tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.4, 0.62], h: 2.2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#8a7a4a", body: "#cdbd84", belly: "#f2e8c4", fin: "#d86a3a" } },
  },
  {
    id: "son", tier: "common", size: [3, 8],
    art: { len: 8, depth: 5, ped: 0.4, nose: 0.5, arch: 0.1, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.2, 0.5], h: 1.6 }, { at: [0.55, 0.75], h: 1.6 }, { at: [0.1, 0.45], h: 1.4, side: "bottom" }],
      gill: false, pattern: [{ kind: "bars", every: 2, from: 0.2, to: 0.7 }],
      colors: { back: "#a9c4cc", body: "#d8e8ec", belly: "#f4fafb", fin: "#c6dade", pattern: "#b4ccd4",
        outline: "#5f7c86" } },
  },
  {
    id: "sac-diep", tier: "common", size: [10, 25],
    art: { len: 12, depth: 7, ped: 0.5, nose: 0.5, arch: 0.1, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.3, 0.7], h: 1.6 }, { at: [0.0, 0.6], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.45 }, { kind: "spots", density: 0.1, c: "Q" }],
      colors: { back: "#5c6a52", body: "#9aa684", belly: "#d8d8b4", fin: "#7c8862", pattern: "#3d3a30",
        extra: { Q: "#c8d0a8" } } },
  },
  {
    id: "kim", tier: "common", size: [10, 25],
    art: { len: 18, depth: 3, peak: 0.5, ped: 0.7, nose: 0.3, arch: 0, beak: 5, tail: { kind: "fork", len: 3, spread: 1.4 },
      fins: [{ at: [0.0, 0.15], h: 1.2 }, { at: [0.0, 0.15], h: 1.2, side: "bottom" }], pectoral: false, gill: false,
      pattern: [{ kind: "line", d: 0.45 }],
      colors: { back: "#5e7a78", body: "#b8ccc6", belly: "#eef4f0", fin: "#9ab0aa", pattern: "#4a6664" } },
  },
  {
    id: "cua-dong", tier: "common", size: [5, 10], more: [{ sky: ["rain", "storm"] }],
    // Nhìn ngang: mai tròn dẹt, hai càng giơ lên, mắt lồi trên mai, chân khều xuống dưới.
    hand: shapes({
      w: 22, h: 13,
      parts: [
        { ellipse: [11, 7.6, 6.2, 3.8], c: "B" },
        { ellipse: [11, 6.6, 4.4, 2], c: "H" },
        { poly: [[5.2, 7], [3.4, 5.4], [4.4, 4.6], [6.2, 6.2]], c: "C" },
        { poly: [[16.8, 7], [18.6, 5.4], [17.6, 4.6], [15.8, 6.2]], c: "C" },
        { ellipse: [3.4, 3.6, 2.2, 1.7], c: "C" },
        { ellipse: [18.6, 3.6, 2.2, 1.7], c: "C" },
      ],
      dots: [[9, 3, "E"], [13, 3, "E"]],
      lines: [[7, 12, 5, 12, "l"], [8, 11, 7, 12, "l"], [14, 11, 15, 12, "l"], [15, 12, 17, 12, "l"]],
      palette: { K: "#3e2a1a", B: "#7a5634", H: "#94704a", C: "#8a5e36", E: "#1c1915", l: "#6a4a2c" },
    }),
  },
  // Hiếm.
  {
    id: "ro-dong", tier: "rare", size: [8, 22], more: [{ sky: ["rain", "storm"] }],
    art: { len: 12, depth: 6, ped: 0.5, nose: 0.5, arch: 0.1, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.14, 0.8], h: 1.8, spiny: true }, { at: [0.1, 0.4], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "scales" }, { kind: "bars", every: 4, from: 0.05, to: 0.12 }],
      colors: { back: "#4f4a2f", body: "#7f7a4f", belly: "#c9c39a", fin: "#6e6a48", pattern: "#2f2b1a" } },
  },
  {
    id: "tre", tier: "rare", size: [20, 50], more: [{ time: ["dusk", "night"] }],
    art: { len: 18, depth: 5, peak: 0.62, ped: 0.55, nose: 0.62, arch: 0.02, tail: { kind: "round", len: 3, spread: 0.8 },
      fins: [{ at: [0.08, 0.72], h: 1.2 }, { at: [0.04, 0.56], h: 1.2, side: "bottom" }], gill: false,
      barbels: { len: 3, forward: 1.2, top: 3 },
      colors: { back: "#3f3a36", body: "#6a625a", belly: "#b8ab98", fin: "#574f48" } },
  },
  {
    id: "luon", tier: "rare", size: [30, 70], more: [{ sky: ["rain", "storm"] }, { time: ["night"] }],
    art: { len: 26, depth: 3, peak: 0.62, ped: 0.12, nose: 0.62, arch: 0, tail: { kind: "none" }, pectoral: false,
      gill: false, eye: 0.9, wave: 1.2, pattern: [{ kind: "spots", density: 0.16, from: 0.0, to: 0.85, down: 0.5 }],
      colors: { back: "#5a4a25", body: "#8a7236", belly: "#c9b06a", fin: "#7a6430", pattern: "#3e3318" } },
  },
  {
    id: "loc", tier: "rare", size: [25, 80], more: [{ time: ["dusk", "night"] }],
    art: { len: 20, depth: 5, peak: 0.55, ped: 0.62, nose: 0.62, arch: 0.05, tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.06, 0.7], h: 1.4 }, { at: [0.04, 0.5], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.02, to: 0.78 }],
      colors: { back: "#3b3f33", body: "#6d6f5c", belly: "#c8c3aa", fin: "#4e5244", pattern: "#2c2f26" } },
  },
  {
    id: "tram-co", tier: "rare", size: [30, 90],
    art: { len: 19, depth: 6, ped: 0.42, nose: 0.5, arch: 0.05, tail: { kind: "fork", len: 5, spread: 1.1 },
      fins: [{ at: [0.45, 0.62], h: 2 }, { at: [0.15, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#4f5a37", body: "#8d9466", belly: "#d8d6b2", fin: "#7a7a55" } },
  },
  {
    id: "tom-cang", tier: "rare", size: [10, 25], more: [{ time: ["night"] }],
    // Thân cong hình chữ C: đầu bên phải, đốt bụng cong ra sau rồi quặp xuống, càng dài màu xanh chìa ra trước.
    hand: shapes({
      w: 31, h: 16,
      parts: [
        { poly: [[9.4, 10.6], [12.4, 13.2], [10.4, 14.2], [7.6, 13], [7.8, 11.4]], c: "F" },
        ...[180, 155, 130, 105, 80, 55].map((deg, i) => {
          const a = (deg * Math.PI) / 180;
          return { ellipse: [13.4 + 5.2 * Math.cos(a), 9.6 - 5.2 * Math.sin(a), 1.7 + i * 0.08, 1.7 + i * 0.08], c: i % 2 ? "Y" : "B" };
        }),
        { ellipse: [18.8, 7.6, 3.6, 2.5], c: "C" },
        { poly: [[21, 6.4], [25.8, 5.2], [21.6, 7.6]], c: "C" },
        { poly: [[19, 9.2], [25.2, 10.4], [25.2, 11.5], [19, 10.3]], c: "A" },
        { ellipse: [26.8, 10.9, 1.9, 1.3], c: "A" },
      ],
      dots: [[20, 6, "E"]],
      lines: [[15, 11, 15, 13, "l"], [17, 10, 17, 13, "l"], [13, 12, 13, 14, "l"], [21, 5, 29, 1, "a"], [20, 4, 12, 0, "a"]],
      palette: { K: "#2f4150", B: "#5a7f99", Y: "#7fa2b8", C: "#6b90a8", F: "#6f8fa3", A: "#2f5f8a", E: "#1c1915",
        a: "#8fa5b3", l: "#6f8fa3" },
    }),
  },
  {
    id: "tram-den", tier: "rare", size: [40, 100],
    art: { len: 20, depth: 6, ped: 0.42, nose: 0.5, arch: 0.05, tail: { kind: "fork", len: 5, spread: 1.1 },
      fins: [{ at: [0.45, 0.62], h: 2 }, { at: [0.15, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#2a2c2e", body: "#4a4e52", belly: "#8a8c88", fin: "#2e3032", outline: "#121314" } },
  },
  {
    id: "koi", tier: "rare", size: [30, 70], more: [{ time: ["dawn"] }],
    art: { len: 16, depth: 8, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.3, 0.78], h: 2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 2, forward: 0.5 }, pattern: [{ kind: "blotch", from: 0.05, to: 0.95 }],
      colors: { back: "#f2efe8", body: "#f6f3ec", belly: "#fbf9f4", fin: "#f0ece4", pattern: "#e2512c",
        outline: "#7a6a5a", highlight: "#ffffff" } },
  },
  {
    id: "lia-thia", tier: "rare", size: [4, 7], more: [{ sky: ["sunny"] }],
    art: { len: 7, depth: 4, ped: 0.5, nose: 0.5, arch: 0.08, tail: { kind: "fan", len: 6, spread: 1.8 },
      fins: [{ at: [0.15, 0.65], h: 2.6 }, { at: [0.0, 0.6], h: 2.6, side: "bottom" }], pectoral: false,
      colors: { back: "#3a2a8a", body: "#5a3ab0", belly: "#7a5ac8", fin: "#c8324a", outline: "#1e1440" } },
  },
  {
    id: "neon", tier: "rare", size: [2, 4],
    art: { len: 7, depth: 3, ped: 0.5, nose: 0.5, arch: 0.05, tail: { kind: "fork", len: 3, spread: 1.2 },
      fins: [{ at: [0.4, 0.55], h: 1.2 }], pectoral: false, gill: false,
      pattern: [{ kind: "line", d: 0.3, from: 0.05, to: 0.95 }, { kind: "line", d: 0.75, from: 0.0, to: 0.55, c: "Q" }],
      colors: { back: "#3a4a5a", body: "#8a9aa8", belly: "#d8dde2", fin: "#b8c0c8", pattern: "#3ad6f0",
        extra: { Q: "#e0443a" } } },
  },
  {
    id: "than-tien", tier: "rare", size: [8, 15],
    art: { len: 9, depth: 9, peak: 0.45, ped: 0.3, nose: 0.4, arch: 0, tail: { kind: "fork", len: 4, spread: 1.4 },
      fins: [{ at: [0.1, 0.6], h: 4 }, { at: [0.08, 0.55], h: 4, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "bars", every: 3, from: 0.2, to: 0.8, down: 1.0 }],
      colors: { back: "#b8bcc0", body: "#e4e6e6", belly: "#f4f4f2", fin: "#c8ccd0", pattern: "#2a2c30",
        outline: "#5a5e64" } },
  },
  {
    id: "chim-trang", tier: "rare", size: [20, 45],
    art: { len: 13, depth: 10, peak: 0.5, ped: 0.3, nose: 0.45, arch: 0.05, tail: { kind: "fork", len: 4, spread: 1.0 },
      fins: [{ at: [0.25, 0.45], h: 2 }, { at: [0.05, 0.4], h: 1.8, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#6e787e", body: "#b4bcc0", belly: "#e08a6a", fin: "#c86a4a" } },
  },
  {
    id: "basa", tier: "rare", size: [40, 90], more: [{ time: ["night"] }],
    art: { len: 20, depth: 6, peak: 0.55, ped: 0.4, nose: 0.6, arch: 0.02, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.55, 0.66], h: 2.5 }, { at: [0.1, 0.2], h: 1 }, { at: [0.05, 0.35], h: 1.6, side: "bottom" }],
      barbels: { len: 2, forward: 1, top: 2 }, gill: false,
      colors: { back: "#5a6470", body: "#a2aab2", belly: "#eeeeea", fin: "#8a929a" } },
  },
  {
    id: "bong-tuong", tier: "rare", size: [20, 50], more: [{ time: ["night"] }],
    art: { len: 15, depth: 6, peak: 0.7, ped: 0.55, nose: 0.7, arch: 0.05, eyeLow: 0.25,
      tail: { kind: "round", len: 4, spread: 1.0 },
      fins: [{ at: [0.45, 0.6], h: 1.8 }, { at: [0.15, 0.38], h: 1.6 }, { at: [0.1, 0.38], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "blotch" }],
      colors: { back: "#5a4a32", body: "#8e7650", belly: "#d0c09a", fin: "#6e5a3c", pattern: "#3e3020" } },
  },
  {
    id: "com", tier: "rare", size: [40, 90],
    art: { len: 20, depth: 8, peak: 0.66, ped: 0.22, nose: 0.42, arch: 0.28, tail: { kind: "round", len: 2, spread: 0.7 },
      fins: [{ at: [0.58, 0.65], h: 1.5 }, { at: [0.0, 0.62], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.1, from: 0.05, to: 0.45, down: 0.85 }],
      colors: { back: "#6e7478", body: "#b0b6b8", belly: "#e6e8e4", fin: "#9aa0a2", pattern: "#2a2a2a" } },
  },
  {
    id: "chem", tier: "rare", size: [30, 90], more: [{ time: ["dawn", "dusk"] }],
    art: { len: 19, depth: 7, peak: 0.45, ped: 0.45, nose: 0.4, arch: 0.12, eyeLow: 0.3,
      tail: { kind: "round", len: 4, spread: 1.0 },
      fins: [{ at: [0.12, 0.75], h: 2.2, spiny: true }, { at: [0.1, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#5a6668", body: "#a8b2b0", belly: "#e8ebe6", fin: "#8c9694", eye: "#c88a20" } },
  },
  {
    id: "tai-tuong", tier: "rare", size: [30, 70],
    art: { len: 16, depth: 10, peak: 0.5, ped: 0.4, nose: 0.45, arch: 0.1, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.15, 0.6], h: 1.8 }, { at: [0.0, 0.55], h: 1.8, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#7a6e6a", body: "#b8aaa4", belly: "#e8dcd4", fin: "#8a7c76" } },
  },
  {
    id: "vuoc", tier: "rare", size: [25, 55], more: [{ time: ["dawn", "dusk"] }],
    art: { len: 16, depth: 7, peak: 0.45, ped: 0.45, nose: 0.45, arch: 0.1, eyeLow: 0.35,
      tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.15, 0.42], h: 2, spiny: true }, { at: [0.48, 0.7], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.8 }],
      colors: { back: "#3e5a2e", body: "#7e9a5a", belly: "#e0e4c0", fin: "#5e7a44", pattern: "#2e4220" } },
  },
  {
    id: "hoi-van", tier: "rare", size: [25, 60], more: [{ sky: ["fog", "cloudy"] }],
    art: { len: 16, depth: 6, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "square", len: 4, spread: 1.1 },
      fins: [{ at: [0.42, 0.58], h: 1.8 }, { at: [0.12, 0.2], h: 1 }, { at: [0.12, 0.28], h: 1.3, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.5 }, { kind: "spots", density: 0.12, down: 0.42, c: "Q" }],
      colors: { back: "#5a7060", body: "#b0bcae", belly: "#eceee6", fin: "#9aa896", pattern: "#d86a7a",
        extra: { Q: "#3a4a3a" } } },
  },
  {
    id: "nheo", tier: "rare", size: [40, 100], more: [{ time: ["night"] }],
    art: { len: 22, depth: 5, peak: 0.4, ped: 0.35, nose: 0.55, arch: 0.02, tail: { kind: "round", len: 2, spread: 0.8 },
      fins: [{ at: [0.6, 0.65], h: 1 }, { at: [0.0, 0.6], h: 1.5, side: "bottom" }],
      barbels: { len: 4, forward: 1.3, top: 4 }, gill: false,
      colors: { back: "#4a4a4a", body: "#808080", belly: "#c8c4bc", fin: "#5c5c5c" } },
  },
  {
    id: "chien", tier: "rare", size: [40, 100], more: [{ sky: ["rain", "storm"] }],
    art: { len: 20, depth: 6, peak: 0.45, ped: 0.45, nose: 0.6, arch: 0.02, tail: { kind: "fork", len: 5, spread: 1.3 },
      fins: [{ at: [0.55, 0.66], h: 2.4 }, { at: [0.12, 0.2], h: 1 }, { at: [0.1, 0.3], h: 1.4, side: "bottom" }],
      barbels: { len: 3, forward: 1.1, top: 3 }, gill: false, pattern: [{ kind: "blotch" }],
      colors: { back: "#6a5a42", body: "#a8946c", belly: "#dcd0b0", fin: "#7a6a4e", pattern: "#3a3022" } },
  },
  {
    id: "lang-cham", tier: "rare", size: [40, 100], more: [{ time: ["night"] }],
    art: { len: 20, depth: 6, peak: 0.55, ped: 0.4, nose: 0.55, arch: 0.08, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.55, 0.68], h: 2.5 }, { at: [0.14, 0.32], h: 1.2 }, { at: [0.1, 0.26], h: 1.5, side: "bottom" }],
      barbels: { len: 3, forward: 1.3, top: 4 }, pattern: [{ kind: "spots", density: 0.12, down: 0.7 }],
      colors: { back: "#56606a", body: "#98a0a8", belly: "#e2e4e2", fin: "#7a8288", pattern: "#2e343a" } },
  },
  {
    id: "piranha", tier: "rare", size: [15, 30],
    art: { len: 11, depth: 9, peak: 0.5, ped: 0.35, nose: 0.5, arch: 0.04, eyeLow: 0.3,
      tail: { kind: "fork", len: 3, spread: 1.0 },
      fins: [{ at: [0.35, 0.5], h: 1.8 }, { at: [0.08, 0.15], h: 1 }, { at: [0.08, 0.35], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.15, down: 0.5 }],
      colors: { back: "#6a727a", body: "#b0b8be", belly: "#d6403a", fin: "#8a3a32", pattern: "#8a929a" } },
  },
  {
    id: "noc", tier: "rare", size: [3, 8],
    art: { len: 8, depth: 7, peak: 0.5, ped: 0.4, nose: 0.55, arch: 0, tail: { kind: "round", len: 2, spread: 0.7 },
      fins: [{ at: [0.15, 0.25], h: 1.2 }, { at: [0.15, 0.25], h: 1.2, side: "bottom" }], gill: false,
      pattern: [{ kind: "spots", density: 0.3, down: 0.65 }],
      colors: { back: "#7a8a3a", body: "#c0c870", belly: "#f0eed0", fin: "#a8b060", pattern: "#3e4a20" } },
  },
  {
    id: "mang", tier: "rare", size: [30, 70],
    art: { len: 18, depth: 6, ped: 0.38, nose: 0.5, arch: 0.02, tail: { kind: "fork", len: 6, spread: 1.4 },
      fins: [{ at: [0.45, 0.58], h: 2.2 }, { at: [0.15, 0.28], h: 1.2, side: "bottom" }],
      colors: { back: "#5a7a88", body: "#b8c8d0", belly: "#eef2f2", fin: "#9ab0bc" } },
  },
  {
    id: "chuot", tier: "rare", size: [3, 7],
    art: { len: 8, depth: 5, peak: 0.55, ped: 0.45, nose: 0.45, arch: 0.25, tail: { kind: "fork", len: 3, spread: 1.1 },
      fins: [{ at: [0.5, 0.68], h: 2 }, { at: [0.1, 0.3], h: 1, side: "bottom" }],
      barbels: { len: 1, forward: 0.5 }, pattern: [{ kind: "spots", density: 0.3, down: 0.7 }],
      colors: { back: "#8a7a5a", body: "#c8b890", belly: "#eee4c8", fin: "#b8a888", pattern: "#4a3e2a" } },
  },
  {
    id: "bong-bong", tier: "rare", size: [4, 10], only: { mutation: ["bubbles"] },
    art: { len: 7, depth: 7, ped: 0.5, nose: 0.55, arch: 0, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.4, 0.6], h: 1.4 }], gill: false,
      pattern: [{ kind: "spots", density: 0.25, down: 0.7 }],
      colors: { back: "#6ab0d8", body: "#a8d8f0", belly: "#e8f6fc", fin: "#8ac4e4", pattern: "#f4fcff",
        outline: "#2e6a8e" } },
  },
  // Quý.
  {
    id: "lang", tier: "epic", size: [40, 100], more: [{ time: ["night"] }],
    art: { len: 20, depth: 6, peak: 0.55, ped: 0.4, nose: 0.55, arch: 0.08, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.55, 0.68], h: 2.5 }, { at: [0.14, 0.32], h: 1.2 }, { at: [0.1, 0.26], h: 1.5, side: "bottom" }],
      barbels: { len: 3, forward: 1.3, top: 4 },
      colors: { back: "#5c5963", body: "#9a96a0", belly: "#ded6d6", fin: "#8a7f86" } },
  },
  {
    id: "chinh", tier: "epic", size: [50, 120], only: { time: ["dusk", "night"] }, more: [{ sky: ["rain", "storm"] }],
    art: { len: 26, depth: 4, peak: 0.6, ped: 0.16, nose: 0.55, arch: 0, tail: { kind: "none" },
      fins: [{ at: [0.0, 0.55], h: 1 }, { at: [0.0, 0.45], h: 1, side: "bottom" }], eye: 0.9, gill: false, wave: 1.2,
      pattern: [{ kind: "blotch", from: 0.0, to: 0.85 }],
      colors: { back: "#4a4428", body: "#7d7445", belly: "#c4bb8a", fin: "#6b6238", pattern: "#3a3520" } },
  },
  {
    id: "ba-ba", tier: "epic", size: [20, 45], more: [{ sky: ["sunny", "clear"] }],
    hand: turtle({ K: "#3b3a24", S: "#6f6e45", P: "#4d4c2e", L: "#b9b58a", H: "#8b8a5c", E: "#1c1915" }),
  },
  {
    id: "bong-lau", tier: "epic", size: [40, 90], more: [{ sky: ["cloudy", "fog"] }],
    art: { len: 21, depth: 7, ped: 0.36, nose: 0.5, arch: 0.1, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.55, 0.68], h: 2.5 }, { at: [0.15, 0.3], h: 1 }, { at: [0.1, 0.35], h: 1.5, side: "bottom" }],
      barbels: { len: 1, forward: 0.5 },
      colors: { back: "#6c7378", body: "#b6bcbf", belly: "#eef0ee", fin: "#c9b27a" } },
  },
  {
    id: "linh", tier: "epic", size: [8, 18], only: { lunar: [[7, 1], [10, 30]] },
    art: { len: 10, depth: 5, ped: 0.4, nose: 0.5, arch: 0.1, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.42, 0.6], h: 1.8 }, { at: [0.15, 0.3], h: 1.2, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "line", d: 0.4, from: 0.05, to: 0.7 }],
      colors: { back: "#7a8290", body: "#c0c7cf", belly: "#eef1f3", fin: "#b3a98a", pattern: "#9aa3ad" } },
  },
  {
    id: "rong", tier: "epic", size: [40, 90],
    art: { len: 22, depth: 6, peak: 0.45, ped: 0.35, nose: 0.45, arch: 0.22, eyeLow: 0.25,
      tail: { kind: "round", len: 4, spread: 0.9 },
      fins: [{ at: [0.0, 0.22], h: 2 }, { at: [0.0, 0.25], h: 2, side: "bottom" }],
      barbels: { len: 2, forward: 1.4 }, pattern: [{ kind: "scales" }],
      colors: { back: "#6a7a6a", body: "#c0c8b8", belly: "#eaeee0", fin: "#8a9a7a", highlight: "#f0f4e8" } },
  },
  {
    id: "la-han", tier: "epic", size: [20, 40],
    art: { len: 13, depth: 9, peak: 0.7, ped: 0.4, nose: 0.55, arch: 0.3, tail: { kind: "round", len: 4, spread: 1.0 },
      fins: [{ at: [0.15, 0.75], h: 2.2, spiny: true }, { at: [0.05, 0.4], h: 2, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.5, from: 0.1, to: 0.6 }, { kind: "spots", density: 0.15, c: "Q" }],
      colors: { back: "#b83a4a", body: "#e0707a", belly: "#f0b8a0", fin: "#c8505a", pattern: "#2a1a1e",
        extra: { Q: "#f4e8c8" } } },
  },
  {
    id: "dia", tier: "epic", size: [12, 20],
    art: { len: 11, depth: 11, peak: 0.5, ped: 0.3, nose: 0.5, arch: 0, tail: { kind: "round", len: 2, spread: 0.7 },
      fins: [{ at: [0.1, 0.85], h: 1.8 }, { at: [0.05, 0.8], h: 1.8, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "line", d: 0.25 }, { kind: "line", d: 0.42 }, { kind: "line", d: 0.6 }, { kind: "line", d: 0.78 }],
      colors: { back: "#d0602a", body: "#e8904a", belly: "#f0b070", fin: "#c86030", pattern: "#2a8ab0" } },
  },
  {
    id: "tam", tier: "epic", size: [60, 150], more: [{ sky: ["fog", "cloudy"] }],
    art: { len: 24, depth: 5, peak: 0.4, ped: 0.3, nose: 0.3, arch: 0.1, beak: 3, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.15, 0.25], h: 1.6 }, { at: [0.1, 0.3], h: 1.4, side: "bottom" }],
      barbels: { len: 2, forward: 0.3 }, pattern: [{ kind: "line", d: 0.15, c: "Q" }, { kind: "line", d: 0.55, c: "Q" }],
      colors: { back: "#4e5a60", body: "#8a969c", belly: "#e0e2dc", fin: "#5e6a70", extra: { Q: "#d8d4c8" } } },
  },
  {
    id: "ca-cho", tier: "epic", size: [40, 100], more: [{ time: ["dawn"] }],
    art: { len: 22, depth: 5, peak: 0.4, ped: 0.55, nose: 0.45, arch: 0.02, beak: 2, tail: { kind: "fork", len: 4, spread: 1.1 },
      fins: [{ at: [0.05, 0.2], h: 1.6 }, { at: [0.05, 0.2], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.22, c: "Q" }],
      colors: { back: "#3e5a32", body: "#6e8a52", belly: "#e0e4c4", fin: "#7a7a4a", extra: { Q: "#e4e8b0" } } },
  },
  {
    id: "hoi", tier: "epic", size: [50, 100], only: { lunar: [[9, 1], [11, 30]] }, more: [{ sky: ["rain"] }],
    art: { len: 20, depth: 7, ped: 0.42, nose: 0.5, arch: 0.08, tail: { kind: "square", len: 4, spread: 1.1 },
      fins: [{ at: [0.45, 0.58], h: 2 }, { at: [0.12, 0.2], h: 1 }, { at: [0.12, 0.28], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.08, down: 0.4 }],
      colors: { back: "#4a5e6a", body: "#a8b4ba", belly: "#f2b8a0", fin: "#7a8a92", pattern: "#2e3a42" } },
  },
  {
    id: "day", tier: "epic", size: [20, 50], more: [{ time: ["dawn"] }],
    art: { len: 16, depth: 7, ped: 0.42, nose: 0.45, arch: 0.12, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.35, 0.75], h: 2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 1, forward: 0.5 }, pattern: [{ kind: "scales" }],
      colors: { back: "#4e5e5a", body: "#94a6a0", belly: "#dee6e0", fin: "#c09a5a" } },
  },
  {
    id: "loc-bong", tier: "epic", size: [40, 120], more: [{ time: ["dusk"] }],
    art: { len: 21, depth: 5, peak: 0.55, ped: 0.62, nose: 0.62, arch: 0.05, tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.06, 0.7], h: 1.4 }, { at: [0.04, 0.5], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.02, to: 0.78 }, { kind: "spots", density: 0.08, c: "Q" }],
      colors: { back: "#4a3a2a", body: "#8a6a4a", belly: "#d8c4a0", fin: "#c87a3a", pattern: "#2a2018",
        extra: { Q: "#e8a050" } } },
  },
  {
    id: "may", tier: "epic", size: [20, 40], only: { sky: ["cloudy", "fog"] },
    art: { len: 13, depth: 8, peak: 0.5, ped: 0.5, nose: 0.6, arch: 0, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.25, 0.7], h: 2.4 }, { at: [0.1, 0.5], h: 2, side: "bottom" }], gill: false,
      pattern: [{ kind: "spots", density: 0.3, c: "H" }],
      colors: { back: "#b8c8e0", body: "#dce6f4", belly: "#f6f9fd", fin: "#c8d6ec", highlight: "#ffffff",
        outline: "#6a7ea0" } },
  },
  {
    id: "suong-tim", tier: "epic", size: [20, 45], only: { mutation: ["mist"] },
    art: { len: 15, depth: 6, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 5, spread: 1.3 },
      fins: [{ at: [0.35, 0.65], h: 2.4 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }], gill: false,
      pattern: [{ kind: "spots", density: 0.2, c: "H" }],
      colors: { back: "#8a74c0", body: "#c0b0e8", belly: "#ece6fa", fin: "#a890dc", highlight: "#f4f0ff",
        outline: "#4a3a7a" } },
  },
  {
    id: "bang", tier: "epic", size: [20, 40], only: { lunar: [[11, 1], [12, 30]] }, more: [{ sky: ["snow", "fog"] }],
    art: { len: 14, depth: 6, ped: 0.42, nose: 0.5, arch: 0.08, tail: { kind: "fork", len: 5, spread: 1.3 },
      fins: [{ at: [0.2, 0.7], h: 2.2, spiny: true }, { at: [0.12, 0.35], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.2 }],
      colors: { back: "#7ab0d0", body: "#c0e0f0", belly: "#f0f8fc", fin: "#a0d0e8", pattern: "#ffffff",
        outline: "#3a6a8a" } },
  },
  {
    id: "sam", tier: "epic", size: [25, 60], only: { sky: ["storm"] },
    art: { len: 16, depth: 6, ped: 0.4, nose: 0.45, arch: 0.08, tail: { kind: "fork", len: 6, spread: 1.4 },
      fins: [{ at: [0.2, 0.7], h: 2.6, spiny: true }, { at: [0.1, 0.35], h: 1.8, side: "bottom" }],
      pattern: [{ kind: "bars", every: 4, from: 0.1, to: 0.85 }],
      colors: { back: "#2a3466", body: "#4a5aa0", belly: "#8a9ad0", fin: "#f0d040", pattern: "#f8e060" } },
  },
  {
    id: "cau-vong", tier: "epic", size: [15, 35], only: { mutation: ["rainbow"] },
    art: { len: 14, depth: 6, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.35, 0.65], h: 2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.2 }, { kind: "line", d: 0.38, c: "Q" }, { kind: "line", d: 0.56, c: "S" },
        { kind: "line", d: 0.74, c: "T" }],
      colors: { back: "#8a5ab0", body: "#e8e4f0", belly: "#f8f6fc", fin: "#b08ad0", pattern: "#e04a4a",
        extra: { Q: "#f0c040", S: "#4ac070", T: "#4ab0e0" } } },
  },
  {
    id: "hoa-dao", tier: "epic", size: [10, 25], only: { lunar: [[12, 25], [1, 15]] }, more: [{ sky: ["petals"] }],
    art: { len: 11, depth: 6, ped: 0.45, nose: 0.5, arch: 0.1, tail: { kind: "fan", len: 5, spread: 1.5 },
      fins: [{ at: [0.3, 0.65], h: 2 }, { at: [0.12, 0.35], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.18 }],
      colors: { back: "#d86a8a", body: "#f0a0b8", belly: "#fce0e8", fin: "#f4b8c8", pattern: "#fff4f8" } },
  },
  {
    id: "den-long", tier: "epic", size: [15, 30], only: { lunar: [[8, 10], [8, 20]] }, more: [{ time: ["night"] }],
    art: { len: 11, depth: 9, ped: 0.5, nose: 0.55, arch: 0, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.35, 0.6], h: 1.6 }, { at: [0.3, 0.55], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "bars", every: 3, from: 0.1, to: 0.9, down: 1.0 }],
      colors: { back: "#b8282a", body: "#e0403a", belly: "#f08a5a", fin: "#f0c040", pattern: "#f0c040",
        outline: "#5a1010" } },
  },
  {
    id: "dom-dom", tier: "epic", size: [8, 15], only: { time: ["night"] },
    art: { len: 10, depth: 5, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.35, 0.6], h: 1.6 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.34, down: 0.9 }],
      colors: { back: "#1e2a3a", body: "#2e3e50", belly: "#4a5a6a", fin: "#2a3848", pattern: "#d8f060",
        outline: "#0c121a", eye: "#d8f060" } },
  },
  {
    id: "mat-troi", tier: "epic", size: [20, 40], only: { sky: ["sunny"] },
    art: { len: 12, depth: 10, peak: 0.5, ped: 0.4, nose: 0.5, arch: 0, tail: { kind: "round", len: 3, spread: 1.1 },
      fins: [{ at: [0.15, 0.8], h: 2.4, spiny: true }, { at: [0.1, 0.7], h: 2.4, side: "bottom", spiny: true }],
      colors: { back: "#e07a1a", body: "#f4b030", belly: "#fde27a", fin: "#f05a20" } },
  },
  {
    id: "sao", tier: "epic", size: [10, 20], only: { mutation: ["meteor"] },
    art: { len: 11, depth: 5, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.35, 0.62], h: 1.8 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.3, down: 0.9 }],
      colors: { back: "#1a2450", body: "#2c3a78", belly: "#4a5a9a", fin: "#3a4888", pattern: "#fff2a0",
        outline: "#0a1030" } },
  },
  {
    id: "chinh-hoa", tier: "epic", size: [60, 150], only: { time: ["dusk", "night"] },
    art: { len: 27, depth: 4, peak: 0.6, ped: 0.16, nose: 0.55, arch: 0, tail: { kind: "none" },
      fins: [{ at: [0.0, 0.55], h: 1 }, { at: [0.0, 0.45], h: 1, side: "bottom" }], eye: 0.9, gill: false, wave: 1.2,
      pattern: [{ kind: "blotch", from: 0.0, to: 0.85 }],
      colors: { back: "#3a3a22", body: "#7a7a3e", belly: "#d0c890", fin: "#5a5a2e", pattern: "#c8b860" } },
  },
  {
    id: "la-phong", tier: "epic", size: [8, 18], only: { lunar: [[8, 1], [10, 30]] },
    art: { len: 10, depth: 8, peak: 0.4, ped: 0.3, nose: 0.25, arch: 0, beak: 1, tail: { kind: "round", len: 2, spread: 0.8 },
      fins: [{ at: [0.2, 0.6], h: 1.6 }, { at: [0.1, 0.6], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.5 }],
      colors: { back: "#b8541a", body: "#e07a2a", belly: "#f0a848", fin: "#c86a22", pattern: "#8a3a12" } },
  },
  {
    id: "banh-troi", tier: "epic", size: [4, 8], only: { lunar: [[3, 1], [3, 5]] },
    art: { len: 7, depth: 7, ped: 0.5, nose: 0.65, arch: 0, tail: { kind: "round", len: 2, spread: 0.8 },
      fins: [{ at: [0.4, 0.55], h: 1 }], gill: false, pectoral: false,
      colors: { back: "#e8e2d0", body: "#f6f2e6", belly: "#fffcf4", fin: "#e0d6bc", outline: "#8a7e66" } },
  },
  {
    id: "ngu-gat", tier: "epic", size: [15, 35], only: { time: ["dusk"] },
    art: { len: 14, depth: 7, peak: 0.55, ped: 0.45, nose: 0.6, arch: 0.04, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.3, 0.6], h: 1.8 }, { at: [0.12, 0.35], h: 1.4, side: "bottom" }],
      colors: { back: "#5a4a7a", body: "#8a7aa8", belly: "#cfc4e0", fin: "#6e5e90", eye: "#3a2e50" } },
  },
  {
    id: "cuc-quang", tier: "epic", size: [20, 45], only: { mutation: ["aurora"] },
    art: { len: 15, depth: 6, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fan", len: 6, spread: 1.4 },
      fins: [{ at: [0.3, 0.7], h: 2.4 }, { at: [0.12, 0.35], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.3, c: "Q" }, { kind: "line", d: 0.55 }],
      colors: { back: "#1e4a50", body: "#2e7a7a", belly: "#8ad8c0", fin: "#9a7ae0", pattern: "#b08aff",
        extra: { Q: "#6af0c0" } } },
  },
  {
    id: "kim-tien", tier: "epic", size: [10, 25], only: { mutation: ["gold"] },
    art: { len: 10, depth: 9, peak: 0.5, ped: 0.35, nose: 0.5, arch: 0, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.3, 0.6], h: 1.8 }, { at: [0.2, 0.5], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#a8741a", body: "#e8b838", belly: "#fde890", fin: "#d89a2a", highlight: "#fff4c0",
        outline: "#5a3a08" } },
  },
  // Huyền thoại.
  {
    id: "vang", tier: "legend", size: [5, 12],
    art: { len: 9, depth: 7, ped: 0.48, nose: 0.5, arch: 0.15, tail: { kind: "fan", len: 6, spread: 1.4 },
      fins: [{ at: [0.32, 0.72], h: 2.2 }, { at: [0.15, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#b8551f", body: "#e0843a", belly: "#f3c27a", fin: "#f0a35a", outline: "#6e2c0d" } },
  },
  {
    id: "ho", tier: "legend", size: [80, 200], more: [{ time: ["dawn"] }],
    art: { len: 24, depth: 10, peak: 0.45, ped: 0.36, nose: 0.45, arch: 0.15, tail: { kind: "fork", len: 7, spread: 1.2 },
      fins: [{ at: [0.45, 0.6], h: 3 }, { at: [0.12, 0.28], h: 2, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#4c5258", body: "#8f979d", belly: "#d6dadb", fin: "#3e4247" } },
  },
  {
    id: "tra-dau", tier: "legend", size: [100, 250], more: [{ time: ["night"] }],
    art: { len: 26, depth: 9, ped: 0.36, nose: 0.55, arch: 0.05, tail: { kind: "fork", len: 7, spread: 1.25 },
      fins: [{ at: [0.55, 0.68], h: 3 }, { at: [0.15, 0.28], h: 1 }, { at: [0.08, 0.35], h: 2, side: "bottom" }],
      colors: { back: "#565d63", body: "#9aa2a7", belly: "#e2e5e4", fin: "#707880" } },
  },
  {
    id: "chep-do", tier: "legend", size: [25, 60], only: { lunar: [[12, 15], [12, 23]] },
    art: { len: 17, depth: 9, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fork", len: 6, spread: 1.2 },
      fins: [{ at: [0.3, 0.78], h: 2.2 }, { at: [0.12, 0.3], h: 1.8, side: "bottom" }],
      barbels: { len: 2, forward: 0.5 }, pattern: [{ kind: "scales" }],
      colors: { back: "#8f2f1e", body: "#cf5639", belly: "#f2b27a", fin: "#e07a45", highlight: "#f6c766" } },
  },
  {
    id: "anh-vu", tier: "legend", size: [30, 60], more: [{ time: ["dawn"] }],
    art: { len: 16, depth: 7, ped: 0.42, nose: 0.62, arch: 0.1, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.35, 0.75], h: 2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 1, forward: 0.5 }, pattern: [{ kind: "scales" }],
      colors: { back: "#5a5a4a", body: "#a0a088", belly: "#e4e0cc", fin: "#8a8a6e", outline: "#3a3420" } },
  },
  {
    id: "hai-tuong", tier: "legend", size: [150, 300], more: [{ time: ["dawn"] }],
    art: { len: 28, depth: 7, peak: 0.5, ped: 0.5, nose: 0.55, arch: 0.05, tail: { kind: "round", len: 4, spread: 1.0 },
      fins: [{ at: [0.0, 0.2], h: 2 }, { at: [0.0, 0.2], h: 2, side: "bottom" }],
      pattern: [{ kind: "scales", from: 0.3, to: 0.8 }, { kind: "scales", from: 0.0, to: 0.3, c: "Q" }],
      colors: { back: "#3e4a3e", body: "#7a8a74", belly: "#c8ccb4", fin: "#8a2a22", extra: { Q: "#c0302a" } } },
  },
  {
    id: "huyet-long", tier: "legend", size: [50, 90],
    art: { len: 22, depth: 6, peak: 0.45, ped: 0.35, nose: 0.45, arch: 0.22, eyeLow: 0.25,
      tail: { kind: "round", len: 4, spread: 0.9 },
      fins: [{ at: [0.0, 0.22], h: 2 }, { at: [0.0, 0.25], h: 2, side: "bottom" }],
      barbels: { len: 2, forward: 1.4 }, pattern: [{ kind: "scales" }],
      colors: { back: "#8a1e1e", body: "#d04a3a", belly: "#f08a6a", fin: "#c0302a", highlight: "#f8c0a0" } },
  },
  {
    id: "sau-hoa-tien", tier: "legend", size: [150, 300], more: [{ time: ["night"] }],
    art: { len: 30, depth: 5, peak: 0.45, ped: 0.5, nose: 0.4, arch: 0.02, beak: 5, tail: { kind: "round", len: 4, spread: 0.9 },
      fins: [{ at: [0.02, 0.12], h: 1.6 }, { at: [0.02, 0.12], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.1 }],
      colors: { back: "#5a5a42", body: "#9a9a78", belly: "#e0dcc4", fin: "#6a6a4e", pattern: "#2e2e20" } },
  },
  {
    id: "chep-hoa-rong", tier: "legend", size: [50, 100], only: { lunar: [[3, 1], [3, 10]] },
    art: { len: 18, depth: 8, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fan", len: 7, spread: 1.5 },
      fins: [{ at: [0.3, 0.78], h: 2.6 }, { at: [0.12, 0.3], h: 1.8, side: "bottom" }],
      barbels: { len: 4, forward: 1.5, top: 4 }, pattern: [{ kind: "scales" }],
      colors: { back: "#c0401a", body: "#f0a020", belly: "#fde07a", fin: "#e85a2a", highlight: "#fff0a0" } },
  },
  {
    id: "sao-bang", tier: "legend", size: [30, 60], only: { mutation: ["meteor"] },
    art: { len: 17, depth: 6, ped: 0.4, nose: 0.45, arch: 0.05, tail: { kind: "fork", len: 7, spread: 1.6 },
      fins: [{ at: [0.35, 0.65], h: 2.4 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.4, from: 0.0, to: 0.9 }, { kind: "spots", density: 0.1, c: "Q" }],
      colors: { back: "#141c40", body: "#26306a", belly: "#4a5a9a", fin: "#e8f0ff", pattern: "#ffffff",
        extra: { Q: "#ffe88a" }, outline: "#060a20" } },
  },
  {
    id: "trang-ram", tier: "legend", size: [40, 80], only: { lunar: [[1, 14], [1, 16]] }, more: [{ time: ["night"] }],
    art: { len: 16, depth: 9, ped: 0.45, nose: 0.5, arch: 0.05, tail: { kind: "fan", len: 6, spread: 1.4 },
      fins: [{ at: [0.3, 0.7], h: 2.4 }, { at: [0.15, 0.45], h: 2, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#c8c8a8", body: "#eeeed8", belly: "#fffff0", fin: "#d8d8b8", highlight: "#ffffff",
        outline: "#7a7a5a" } },
  },
  {
    id: "ca-ma", tier: "legend", size: [30, 60], only: { mutation: ["mist"], time: ["night"] },
    art: { len: 16, depth: 6, ped: 0.4, nose: 0.5, arch: 0.04, tail: { kind: "fan", len: 7, spread: 1.6 },
      fins: [{ at: [0.3, 0.7], h: 2.6 }, { at: [0.1, 0.45], h: 2, side: "bottom" }], gill: false,
      colors: { back: "#9ab0b8", body: "#c8dade", belly: "#e8f2f4", fin: "#b0c8d0", outline: "#5a7a84", eye: "#2ad0c0" } },
  },
  {
    id: "phuong-hoang", tier: "legend", size: [40, 80], only: { mutation: ["rainbow"] },
    art: { len: 17, depth: 7, ped: 0.42, nose: 0.45, arch: 0.1, tail: { kind: "fan", len: 8, spread: 1.7 },
      fins: [{ at: [0.25, 0.75], h: 3, spiny: true }, { at: [0.1, 0.4], h: 2.2, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#b8281a", body: "#f06a2a", belly: "#ffc05a", fin: "#ffd040", highlight: "#ffe08a" } },
  },
  {
    id: "duoi-khong-lo", tier: "legend", size: [150, 300], more: [{ time: ["night"] }],
    // Nhìn từ trên xuống: thân tròn dẹt như cái đĩa, đuôi roi dài, mắt nhỏ ở phía trước.
    hand: shapes({
      w: 34, h: 20,
      parts: [
        { poly: [[0.6, 9.6], [12, 9.2], [12, 10.8], [0.6, 10.4]], c: "T" },
        { ellipse: [21, 10, 11.6, 9.2], c: "B" },
        { ellipse: [22, 10, 7.6, 5.6], c: "H" },
      ],
      paint: (x, y, c) => ((c === "B" || c === "H") && hash(x, y, 31) < 0.12 ? "S" : c),
      dots: [[28, 8, "E"], [28, 12, "E"]],
      palette: { K: "#3a3226", B: "#7a6a50", H: "#8c7c60", S: "#5a4c38", T: "#6a5a44", E: "#1c1915" },
    }),
  },
  {
    id: "rua-vang", tier: "legend", size: [40, 100], more: [{ time: ["dawn"] }],
    hand: turtle({ K: "#5a4a14", S: "#b8962a", P: "#8a6e18", L: "#e8d07a", H: "#c8a848", E: "#1c1915" }),
  },
  {
    id: "ngoc-trai", tier: "legend", size: [10, 20], only: { mutation: ["bubbles"] },
    art: { len: 11, depth: 7, ped: 0.45, nose: 0.5, arch: 0.06, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.3, 0.65], h: 2 }, { at: [0.12, 0.35], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#d8d0e8", body: "#f0ecf8", belly: "#ffffff", fin: "#e0d8f0", highlight: "#ffffff",
        outline: "#8a80a0" } },
  },
  {
    id: "rong-may", tier: "legend", size: [100, 200], only: { sky: ["storm"] },
    art: { len: 28, depth: 4, peak: 0.6, ped: 0.3, nose: 0.6, arch: 0, tail: { kind: "fan", len: 4, spread: 1.6 },
      fins: [{ at: [0.05, 0.8], h: 1.6, spiny: true }], eye: 0.88, gill: false, wave: 1.4,
      barbels: { len: 4, forward: 1.4, top: 4 }, pattern: [{ kind: "scales" }],
      colors: { back: "#2a6a5a", body: "#4aa08a", belly: "#d8e8c0", fin: "#e0c040", barbel: "#e0c040" } },
  },
  {
    id: "loc-xuan", tier: "legend", size: [10, 25], only: { lunar: [[1, 1], [1, 7]] },
    art: { len: 12, depth: 7, ped: 0.45, nose: 0.5, arch: 0.12, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.3, 0.7], h: 2 }, { at: [0.12, 0.35], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#a81e1e", body: "#e03a2a", belly: "#f6c050", fin: "#f6c050", highlight: "#ffe080" } },
  },
  {
    id: "tam-trang", tier: "legend", size: [150, 300], only: { lunar: [[11, 1], [1, 30]] }, more: [{ sky: ["fog"] }],
    art: { len: 30, depth: 7, peak: 0.4, ped: 0.3, nose: 0.3, arch: 0.1, beak: 3, tail: { kind: "fork", len: 7, spread: 1.3 },
      fins: [{ at: [0.15, 0.25], h: 2 }, { at: [0.1, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 2, forward: 0.3 }, pattern: [{ kind: "line", d: 0.15, c: "Q" }, { kind: "line", d: 0.55, c: "Q" }],
      colors: { back: "#7a8890", body: "#b8c4ca", belly: "#eef0ee", fin: "#8a98a0", extra: { Q: "#eef0e8" } } },
  },
  {
    id: "thien-ha", tier: "legend", size: [40, 80], only: { mutation: ["aurora"] },
    art: { len: 18, depth: 7, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fan", len: 7, spread: 1.6 },
      fins: [{ at: [0.3, 0.7], h: 2.6 }, { at: [0.12, 0.4], h: 1.8, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.3, down: 0.9 }, { kind: "spots", density: 0.14, down: 0.9, seed: 9, c: "Q" }],
      colors: { back: "#1a1040", body: "#3a2a7a", belly: "#6a5ab0", fin: "#c08aff", pattern: "#ffffff",
        extra: { Q: "#6af0e0" }, outline: "#0a0620" } },
  },
  {
    id: "than-tai", tier: "legend", size: [30, 60], only: { mutation: ["gold"] },
    art: { len: 16, depth: 9, ped: 0.42, nose: 0.45, arch: 0.18, tail: { kind: "fan", len: 7, spread: 1.6 },
      fins: [{ at: [0.3, 0.78], h: 2.4 }, { at: [0.12, 0.3], h: 1.8, side: "bottom" }],
      barbels: { len: 3, forward: 1.2, top: 3 }, pattern: [{ kind: "scales" }],
      colors: { back: "#c8380a", body: "#f0b020", belly: "#fff0a0", fin: "#e8341a", highlight: "#fff8d0",
        barbel: "#f0c040" } },
  },
  // Rác.
  {
    id: "dep-to-ong", tier: "junk",
    hand: shapes({
      w: 22, h: 11,
      parts: [
        { ellipse: [12.8, 8, 8, 6.4], above: 8, c: "W" },
        { poly: [[0.8, 8], [0.8, 5.2], [2.6, 4.8], [5.4, 8]], c: "W" },
        { poly: [[0.6, 7.8], [20.6, 7.8], [21, 9.6], [0.4, 9.6]], c: "S" },
      ],
      // Lỗ tổ ong so le trên mũ dép, chừa một ô sát mép.
      paint: (x, y, c, g) => {
        const inner = c === "W" && [g[y - 1]?.[x], g[y + 1]?.[x], g[y][x - 1], g[y][x + 1]].every((n) => n === "W");
        return inner && y % 2 === 0 && (x + (y % 4 === 0 ? 0 : 1)) % 2 === 0 ? "H" : c;
      },
      palette: { K: "#5d7386", W: "#dbe7ef", H: "#8ea7ba", S: "#b7c9d6" },
    }),
  },
  {
    id: "lon-nuoc", tier: "junk",
    hand: hand(
      [
        ".KKKKKKKKKK.",
        "KGRRRRRRRRGK",
        "KGRWWWRRRRGK",
        "KGRRRWWWRRGK",
        "KGRRRRRRRRGK",
        ".KKKKKKKKKK.",
      ],
      { K: "#4a2a2a", G: "#b9bcbf", R: "#b8443a", W: "#f1e6dc" },
    ),
  },
  {
    id: "chai-nhua", tier: "junk",
    hand: hand(
      [
        "..KKKKKKKKKK.....",
        ".KCCCCCCCCCCKK...",
        "KCWCCLLLLLCCCCKKK",
        "KCCCCLLLLLCCCCKBK",
        ".KCCCCCCCCCCKK.K.",
        "..KKKKKKKKKK.....",
      ],
      { K: "#4b6577", C: "#b9d3df", W: "#eef6f9", L: "#7fae8f", B: "#3f78a8" },
    ),
  },
  {
    id: "tui-nilon", tier: "junk",
    hand: hand(
      [
        ".KK....KK.",
        "K..K..K..K",
        "K..KKKK..K",
        ".KWWWWWWK.",
        "KWWSWWWWWK",
        "KWWWWSWWWK",
        "KWSWWWWSWK",
        ".KWWWSWWK.",
        "..KKKKKK..",
      ],
      { K: "#8a8f96", W: "#eef0f2", S: "#c9ced4" },
    ),
  },
  {
    id: "canh-cay", tier: "junk",
    hand: hand(
      [
        "..........K.K...",
        ".........KTKT...",
        "KKKK....KTK.K...",
        "KTTTKKKKTTKKKKK.",
        "KDTTTTTTTTTTTTTK",
        ".KKKKDDTTTKKKKK.",
        ".....KKKKK......",
      ],
      { K: "#3b2a1c", T: "#7a5a3a", D: "#5a412a" },
    ),
  },
  {
    id: "ung", tier: "junk",
    hand: hand(
      [
        "..KKKKK....",
        "..KBBBK....",
        "..KBHBK....",
        "..KBHBK....",
        "..KBBBK....",
        "..KBBBKKKK.",
        "..KBBBBBBBK",
        ".KBBBBBBBBK",
        ".KSSSSSSSSK",
        "..KKKKKKKK.",
      ],
      { K: "#1e2a1e", B: "#3e6a3a", H: "#5e8a56", S: "#2a3a28" },
    ),
  },
  {
    id: "lop-xe", tier: "junk",
    hand: shapes({
      w: 16, h: 16,
      parts: [{ ellipse: [8, 8, 7.4, 7.4], c: "T" }, { ellipse: [8, 8, 4.4, 4.4], c: "." }],
      paint: (x, y, c) => (c === "T" && (x + y) % 3 === 0 ? "D" : c),
      palette: { K: "#141414", T: "#3a3a3a", D: "#575757" },
    }),
  },
  {
    id: "chia-khoa", tier: "junk",
    hand: hand(
      [
        ".KKK..........",
        "KGGGK.........",
        "KG.GKKKKKKKKK.",
        "KG.GGGGGGGGGGK",
        "KGGGKKKKKGKGK.",
        ".KKK....KK.K..",
      ],
      { K: "#4a3a1a", G: "#a08a50" },
    ),
  },
  {
    id: "non-la", tier: "junk",
    hand: hand(
      [
        "........KK........",
        "......KKLLKK......",
        "....KKLLSLLLKK....",
        "..KKLLLLLLSLLLKK..",
        ".KLLSLLLLLLLLSLLK.",
        "KSSSSSSSSSSSSSSSSK",
        ".KKKKKKKKKKKKKKKK.",
      ],
      { K: "#6a5428", L: "#e0c888", S: "#c0a060" },
    ),
  },
  {
    id: "kinh", tier: "junk",
    hand: hand(
      [
        "KKKKKKKKKKKKKKK",
        "KDDDDK...KDDDDK",
        "KDHDDK...KDHDDK",
        "KDDDDK...KDDDDK",
        ".KKKK.....KKKK.",
      ],
      { K: "#1a1a1a", D: "#2a3a4a", H: "#8aa0b8" },
    ),
  },

  // Cá riêng của từng kiểu hồ (Cửa hàng): mỗi hồ một loài hiếm, một loài sử thi, chỉ câu được khi đang dùng hồ đó.
  // Để cuối danh sách cho hình các loài trên không đổi (hạt ngẫu nhiên theo thứ tự).
  {
    id: "sen", tier: "rare", size: [8, 22], ...atPond("lotus"),
    art: { len: 12, depth: 6, peak: 0.55, ped: 0.45, nose: 0.5, arch: 0.08, tail: { kind: "fan", len: 4, spread: 1.2 },
      fins: [{ at: [0.35, 0.65], h: 2 }, { at: [0.15, 0.32], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.15 }],
      colors: { back: "#c9798f", body: "#f0b8c6", belly: "#fbe6ea", fin: "#e893ab", pattern: "#fff1f4" } },
  },
  {
    id: "chep-ngoc-sen", tier: "epic", size: [30, 70], ...atPond("lotus"),
    art: { len: 16, depth: 8, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fan", len: 5, spread: 1.25 },
      fins: [{ at: [0.3, 0.78], h: 2.2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 2, forward: 0.5 },
      pattern: [{ kind: "blotch", from: 0.05, to: 0.95, c: "Q" }, { kind: "spots", density: 0.08, c: "X", seed: 4 }],
      colors: { back: "#eadfd4", body: "#faf3ec", belly: "#ffffff", fin: "#f2b8c8", outline: "#8a6a6e", highlight: "#ffffff",
        extra: { Q: "#e8708e", X: "#f0c24a" } } },
  },
  {
    id: "cuoi", tier: "rare", size: [8, 20], ...atPond("stone"),
    art: { len: 11, depth: 6, ped: 0.5, nose: 0.5, arch: 0.08, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.35, 0.6], h: 1.6 }, { at: [0.15, 0.32], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.38 }, { kind: "spots", density: 0.14, c: "Q", seed: 3 }],
      colors: { back: "#6e6e6a", body: "#a3a39c", belly: "#d6d4cc", fin: "#8a8a84", pattern: "#5a5a56", extra: { Q: "#cfcdc4" } } },
  },
  {
    id: "reu", tier: "epic", size: [20, 45], ...atPond("stone"),
    art: { len: 15, depth: 7, ped: 0.45, nose: 0.45, arch: 0.12, tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.15, 0.82], h: 2.4, spiny: true }, { at: [0.1, 0.34], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.9 }],
      colors: { back: "#3e5a3a", body: "#6f8c5a", belly: "#c8d4a8", fin: "#557a44", pattern: "#2e4a2a" } },
  },
  {
    id: "ngach", tier: "rare", size: [15, 40], ...atPond("river"),
    art: { len: 16, depth: 5, peak: 0.6, ped: 0.5, nose: 0.6, arch: 0.04, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.55, 0.68], h: 2.2 }, { at: [0.12, 0.4], h: 1.2, side: "bottom" }], gill: false,
      barbels: { len: 3, forward: 0.8, top: 2 },
      colors: { back: "#6a6250", body: "#a69c80", belly: "#e0d8c0", fin: "#8a8068" } },
  },
  {
    id: "hoang-song", tier: "epic", size: [30, 80], ...atPond("river"),
    art: { len: 18, depth: 7, ped: 0.4, nose: 0.48, arch: 0.1, tail: { kind: "fork", len: 6, spread: 1.25 },
      fins: [{ at: [0.4, 0.62], h: 2.4 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }, { kind: "line", d: 0.45, c: "Q", from: 0.05, to: 0.85 }],
      colors: { back: "#8a6a2a", body: "#d4a84a", belly: "#f4e4b0", fin: "#c08a3a", extra: { Q: "#f8e08a" } } },
  },
  {
    id: "ma-lua", tier: "rare", size: [5, 14], ...atPond("rice"),
    art: { len: 10, depth: 4, ped: 0.45, nose: 0.55, arch: 0.04, tail: { kind: "fork", len: 3, spread: 1.15 },
      fins: [{ at: [0.4, 0.58], h: 1.4 }, { at: [0.12, 0.3], h: 1, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "line", d: 0.5, from: 0.02, to: 0.85 }],
      colors: { back: "#5a8a3a", body: "#9cc46a", belly: "#e4f0c8", fin: "#7aa84a", pattern: "#3e6a2a" } },
  },
  {
    id: "bong-lua", tier: "epic", size: [15, 35], ...atPond("rice"),
    art: { len: 14, depth: 6, ped: 0.45, nose: 0.5, arch: 0.1, tail: { kind: "fan", len: 4, spread: 1.25 },
      fins: [{ at: [0.3, 0.7], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "bars", every: 3, from: 0.1, to: 0.8, down: 0.6 }],
      colors: { back: "#a8842a", body: "#e0bc4a", belly: "#f8e8a8", fin: "#d4a83a", pattern: "#c8962a" } },
  },
  {
    id: "la-tre", tier: "rare", size: [10, 30], ...atPond("bamboo"),
    art: { len: 18, depth: 4, peak: 0.45, ped: 0.35, nose: 0.3, arch: 0.02, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.45, 0.6], h: 1.4 }, { at: [0.15, 0.3], h: 1, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "line", d: 0.5, from: 0.05, to: 0.9 }],
      colors: { back: "#4a7a3a", body: "#8ab85a", belly: "#d8ecb0", fin: "#6a9a4a", pattern: "#c8e08a" } },
  },
  {
    id: "mang-tre", tier: "epic", size: [25, 60], ...atPond("bamboo"),
    art: { len: 16, depth: 7, ped: 0.42, nose: 0.45, arch: 0.08, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.4, 0.62], h: 2.2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "bars", every: 4, from: 0.08, to: 0.9, down: 0.95 }],
      colors: { back: "#6a8a3a", body: "#b8c870", belly: "#eef0c8", fin: "#8aa850", pattern: "#4a6a2a" } },
  },
  {
    id: "nuc", tier: "rare", size: [12, 30], ...atPond("sea"),
    art: { len: 15, depth: 5, ped: 0.38, nose: 0.48, arch: 0.04, tail: { kind: "fork", len: 5, spread: 1.3 },
      fins: [{ at: [0.42, 0.62], h: 1.8 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.4, c: "Q", from: 0.02, to: 0.9 }],
      colors: { back: "#3a5a7a", body: "#8ab0c8", belly: "#e8f0f4", fin: "#c8b04a", extra: { Q: "#e0c050" } } },
  },
  {
    id: "hong-bien", tier: "epic", size: [30, 80], ...atPond("sea"),
    art: { len: 16, depth: 8, ped: 0.44, nose: 0.42, arch: 0.16, tail: { kind: "square", len: 4, spread: 1.05 },
      fins: [{ at: [0.15, 0.8], h: 2.4, spiny: true }, { at: [0.1, 0.34], h: 1.8, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#a83a2e", body: "#e06a50", belly: "#f8c8b8", fin: "#c84a3a" } },
  },
  {
    id: "bun", tier: "rare", size: [10, 25], ...atPond("swamp"),
    art: { len: 16, depth: 4, ped: 0.62, nose: 0.55, arch: 0.02, wave: 0.6, tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.2, 0.7], h: 1.1 }, { at: [0.15, 0.5], h: 1, side: "bottom" }], pectoral: false, gill: false,
      pattern: [{ kind: "spots", density: 0.3 }],
      colors: { back: "#4a4030", body: "#7a6a4a", belly: "#b8a880", fin: "#5a4c34", pattern: "#2e281c" } },
  },
  {
    id: "nam", tier: "epic", size: [15, 35], ...atPond("swamp"),
    art: { len: 12, depth: 8, peak: 0.55, ped: 0.5, nose: 0.5, arch: 0.22, tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.3, 0.62], h: 1.6 }, { at: [0.15, 0.35], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.16, down: 0.5, c: "Q" }],
      colors: { back: "#a8302a", body: "#d84a3a", belly: "#f0d8c0", fin: "#b83a30", extra: { Q: "#fff4e8" } } },
  },
  {
    id: "cat", tier: "rare", size: [8, 22], ...atPond("oasis"),
    art: { len: 13, depth: 4, ped: 0.5, nose: 0.4, arch: -0.02, eyeLow: 0.2, tail: { kind: "fork", len: 3, spread: 1.1 },
      fins: [{ at: [0.35, 0.6], h: 1.4 }, { at: [0.15, 0.32], h: 1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.2 }],
      colors: { back: "#b89a5a", body: "#e0c88a", belly: "#f8ecc8", fin: "#c8a86a", pattern: "#a08048" } },
  },
  {
    id: "ao-anh", tier: "epic", size: [20, 50], ...atPond("oasis"),
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.48, arch: 0.08, tail: { kind: "fan", len: 5, spread: 1.3 },
      fins: [{ at: [0.32, 0.7], h: 2.4 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.42, c: "Q", from: 0.05, to: 0.9 }],
      colors: { back: "#6ac0c8", body: "#a8e8e8", belly: "#f0ffff", fin: "#c8f0f8", outline: "#3e7a86", extra: { Q: "#f8e8a8" } } },
  },
  {
    id: "la-kho", tier: "rare", size: [8, 22], ...atPond("autumn"),
    art: { len: 12, depth: 8, peak: 0.5, ped: 0.3, nose: 0.25, arch: 0.04, tail: { kind: "round", len: 2, spread: 0.6 },
      fins: [{ at: [0.4, 0.55], h: 1.2 }], pectoral: false,
      pattern: [{ kind: "line", d: 0.5, from: 0.02, to: 0.95 }],
      colors: { back: "#7a4a22", body: "#b0703a", belly: "#d8a870", fin: "#8a5a2a", pattern: "#5a3416" } },
  },
  {
    id: "ho-phach", tier: "epic", size: [25, 55], ...atPond("autumn"),
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.46, arch: 0.12, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.32, 0.72], h: 2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#a8601a", body: "#e0962a", belly: "#f8d08a", fin: "#c87a22", highlight: "#ffe0a0" } },
  },
  {
    id: "canh-hoa", tier: "rare", size: [6, 16], ...atPond("sakura"),
    art: { len: 10, depth: 6, peak: 0.5, ped: 0.5, nose: 0.55, arch: 0.06, tail: { kind: "fan", len: 4, spread: 1.3 },
      fins: [{ at: [0.35, 0.62], h: 2 }, { at: [0.15, 0.32], h: 1.4, side: "bottom" }],
      colors: { back: "#d888a8", body: "#f4c0d4", belly: "#fff0f6", fin: "#f8d8e6" } },
  },
  {
    id: "anh-dao", tier: "epic", size: [20, 45], ...atPond("sakura"),
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.45, arch: 0.14, tail: { kind: "fan", len: 5, spread: 1.25 },
      fins: [{ at: [0.3, 0.75], h: 2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.95, c: "Q" }],
      colors: { back: "#f0e8ec", body: "#fbf6f8", belly: "#ffffff", fin: "#f0c0d0", outline: "#8a6a74", highlight: "#ffffff",
        extra: { Q: "#e8789c" } } },
  },
  {
    id: "bot", tier: "rare", size: [8, 20], ...atPond("falls"),
    art: { len: 12, depth: 5, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.4, 0.6], h: 1.8 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.2, c: "Q" }],
      colors: { back: "#8aa8b8", body: "#d0e4ec", belly: "#ffffff", fin: "#b8d0dc", extra: { Q: "#ffffff" } } },
  },
  {
    id: "vuot-thac", tier: "epic", size: [35, 80], ...atPond("falls"),
    art: { len: 18, depth: 7, ped: 0.4, nose: 0.42, arch: 0.2, tail: { kind: "square", len: 4, spread: 1.15 },
      fins: [{ at: [0.42, 0.6], h: 2 }, { at: [0.1, 0.16], h: 1.2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.12, down: 0.4 }],
      colors: { back: "#4a5a6a", body: "#c87a6a", belly: "#f0d0c0", fin: "#a85a4a", pattern: "#3a4450" } },
  },
  {
    id: "la-chuoi", tier: "rare", size: [10, 28], ...atPond("jungle"),
    art: { len: 15, depth: 6, peak: 0.5, ped: 0.4, nose: 0.4, arch: 0.04, tail: { kind: "fork", len: 4, spread: 1.1 },
      fins: [{ at: [0.35, 0.65], h: 1.8 }, { at: [0.15, 0.32], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "bars", every: 3, from: 0.1, to: 0.85, down: 0.7 }],
      colors: { back: "#3a7a3a", body: "#6ab05a", belly: "#d0eab0", fin: "#4a8a3a", pattern: "#2e5a2a" } },
  },
  {
    id: "dam-but", tier: "epic", size: [20, 45], ...atPond("jungle"),
    art: { len: 13, depth: 7, ped: 0.45, nose: 0.5, arch: 0.1, tail: { kind: "fan", len: 6, spread: 1.5 },
      fins: [{ at: [0.25, 0.72], h: 3 }, { at: [0.12, 0.4], h: 2.4, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.4, c: "Q", from: 0.05, to: 0.85 }],
      colors: { back: "#a81e2a", body: "#e0303a", belly: "#f8b0b0", fin: "#f06a6a", extra: { Q: "#ffe060" } } },
  },
  {
    id: "tuyet", tier: "rare", size: [20, 60], ...atPond("ice"),
    art: { len: 16, depth: 7, ped: 0.4, nose: 0.48, arch: 0.08, tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.6, 0.75], h: 1.6 }, { at: [0.35, 0.52], h: 1.6 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      barbels: { len: 2, forward: 0.3 }, pattern: [{ kind: "spots", density: 0.25 }],
      colors: { back: "#7a8a90", body: "#b8c4c8", belly: "#eef4f6", fin: "#98a8ae", pattern: "#6a787e" } },
  },
  {
    id: "nhu-bang", tier: "epic", size: [15, 40], ...atPond("ice"),
    art: { len: 16, depth: 5, ped: 0.4, nose: 0.3, arch: 0.04, tail: { kind: "fork", len: 5, spread: 1.25 },
      fins: [{ at: [0.4, 0.65], h: 2.2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.38, c: "Q", from: 0.02, to: 0.95 }],
      colors: { back: "#8ac8e8", body: "#c8ecff", belly: "#ffffff", fin: "#a8dcf4", outline: "#4a7aa0", extra: { Q: "#ffffff" } } },
  },
  {
    id: "li-xi", tier: "rare", size: [8, 22], ...atPond("tet"),
    art: { len: 11, depth: 7, ped: 0.48, nose: 0.5, arch: 0.1, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.32, 0.68], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "bars", every: 4, from: 0.15, to: 0.8, down: 0.95, c: "Q" }],
      colors: { back: "#a01c1c", body: "#d83030", belly: "#f0a080", fin: "#e8b030", extra: { Q: "#f0c040" } } },
  },
  {
    id: "mai-vang", tier: "epic", size: [25, 55], ...atPond("tet"),
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.46, arch: 0.12, tail: { kind: "fan", len: 5, spread: 1.3 },
      fins: [{ at: [0.3, 0.72], h: 2.2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.1, c: "Q" }],
      colors: { back: "#c89a1a", body: "#f0c83a", belly: "#fff0b0", fin: "#f8d860", extra: { Q: "#e8801a" } } },
  },
  {
    id: "keo-deo", tier: "rare", size: [6, 16], ...atPond("candy"),
    art: { len: 10, depth: 6, peak: 0.5, ped: 0.55, nose: 0.6, arch: 0.04, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.35, 0.6], h: 1.6 }, { at: [0.15, 0.32], h: 1.2, side: "bottom" }], gill: false,
      colors: { back: "#e86a9a", body: "#f8a0c0", belly: "#ffd8e8", fin: "#f890b8", outline: "#a83a6a", highlight: "#ffffff" } },
  },
  {
    id: "keo-mut", tier: "epic", size: [15, 35], ...atPond("candy"),
    art: { len: 13, depth: 8, peak: 0.5, ped: 0.5, nose: 0.5, arch: 0.08, tail: { kind: "fan", len: 4, spread: 1.25 },
      fins: [{ at: [0.3, 0.66], h: 2 }, { at: [0.14, 0.32], h: 1.5, side: "bottom" }], gill: false,
      pattern: [{ kind: "bars", every: 2, from: 0.05, to: 0.9, down: 0.95, c: "Q" }],
      colors: { back: "#f8f4f0", body: "#ffffff", belly: "#ffffff", fin: "#f05a7a", outline: "#8a3a4a", extra: { Q: "#e83a5a" } } },
  },
  {
    id: "xuong", tier: "rare", size: [10, 30], ...atPond("spooky"),
    art: { len: 14, depth: 6, ped: 0.42, nose: 0.48, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.4, 0.6], h: 1.6 }], pectoral: false,
      pattern: [{ kind: "bars", every: 2, from: 0.08, to: 0.7, down: 0.92 }],
      colors: { back: "#d8d4c4", body: "#c8c4b4", belly: "#e8e4d8", fin: "#b8b4a4", pattern: "#3a3a3a", eye: "#c83a2a" } },
  },
  {
    id: "ma-troi", tier: "epic", size: [15, 40], ...atPond("spooky"),
    art: { len: 14, depth: 6, peak: 0.6, ped: 0.35, nose: 0.6, arch: 0.04, tail: { kind: "round", len: 4, spread: 1.1 },
      fins: [{ at: [0.4, 0.62], h: 1.8 }, { at: [0.15, 0.32], h: 1.2, side: "bottom" }], gill: false,
      pattern: [{ kind: "spots", density: 0.15, c: "Q" }],
      colors: { back: "#5ab8a0", body: "#9ae8d0", belly: "#e0fff4", fin: "#7ad8c0", outline: "#2a6a5a", extra: { Q: "#ffffff" } } },
  },
  {
    id: "bui-sao", tier: "rare", size: [8, 22], ...atPond("galaxy"),
    art: { len: 12, depth: 6, ped: 0.45, nose: 0.5, arch: 0.08, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.35, 0.65], h: 1.8 }, { at: [0.12, 0.3], h: 1.3, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.18, c: "Q" }],
      colors: { back: "#3a2a6a", body: "#6a4aa8", belly: "#a88ad8", fin: "#8a6ad0", extra: { Q: "#fff4c0" } } },
  },
  {
    id: "tinh-van", tier: "epic", size: [25, 60], ...atPond("galaxy"),
    art: { len: 16, depth: 8, ped: 0.42, nose: 0.45, arch: 0.12, tail: { kind: "fan", len: 5, spread: 1.35 },
      fins: [{ at: [0.3, 0.75], h: 2.4 }, { at: [0.12, 0.32], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.95, c: "Q" }, { kind: "spots", density: 0.1, c: "X", seed: 5 }],
      colors: { back: "#2a1a5a", body: "#8a4ac0", belly: "#e08ad0", fin: "#6a8af0", extra: { Q: "#4ac0e8", X: "#ffffff" } } },
  },
  {
    id: "than", tier: "rare", size: [10, 28], ...atPond("lava"),
    art: { len: 13, depth: 6, ped: 0.45, nose: 0.45, arch: 0.08, tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.2, 0.75], h: 1.8, spiny: true }, { at: [0.12, 0.3], h: 1.3, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.12, c: "Q" }],
      colors: { back: "#1e1a1a", body: "#3a3232", belly: "#5a4a44", fin: "#2a2222", outline: "#0a0606", extra: { Q: "#ff6a20" } } },
  },
  {
    id: "nham-thach", tier: "epic", size: [25, 60], ...atPond("lava"),
    art: { len: 16, depth: 8, ped: 0.44, nose: 0.44, arch: 0.14, tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.2, 0.78], h: 2.4, spiny: true }, { at: [0.12, 0.32], h: 1.7, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.95, c: "Q" }],
      colors: { back: "#8a1e0a", body: "#e0501a", belly: "#ffb040", fin: "#c8320e", outline: "#3a0a04", extra: { Q: "#ffe070" } } },
  },
];

/** Tỉ lệ mỗi lần cá cắn: `junk` trước, rồi chọn hạng theo trọng số, rồi chọn loài trong hạng. */
const RATES = {
  junk: 0.08,
  tiers: { common: 58, rare: 27, epic: 9.5, legend: 5.5 },
  boost: 3,
  variants: { albino: 0.015, gold: 0.005 },
  /** Cỡ từ chừng này phần của khoảng cỡ trở lên là cỡ khủng. */
  record: 0.9,
};

function build() {
  const fish = SPECIES.map((s, i) => {
    const art = s.hand ?? fish_(s.art, i + 1);
    const entry = { id: s.id, tier: s.tier };
    if (s.size) entry.size = s.size;
    if (s.only) entry.only = s.only;
    if (s.more) entry.more = s.more;
    entry.rows = art.rows;
    entry.palette = art.palette;
    if (s.tier !== "junk") entry.variants = { albino: variant(art.palette, "albino"), gold: variant(art.palette, "gold") };
    return entry;
  });
  return { rates: RATES, fish };
}

function fish_(spec, seed) {
  return fish(spec, seed);
}

/** fish.json gọn: mỗi loài một khối, hàng ảnh mỗi hàng một dòng. */
function format(data) {
  return JSON.stringify(data, null, 2).replace(/\[\n\s+(\d+|"[^"]*"),\n\s+(\d+|"[^"]*")\n\s+\]/g, "[$1, $2]") + "\n";
}

// Ảnh xem thử.

async function preview(file, { cell = 6, only = null } = {}) {
  const { default: sharp } = await import("sharp");
  const text = JSON.parse(readFileSync(join(ROOT, "packages/core/src/i18n/vi.json"), "utf8")).fish;
  const names = text?.names ?? {};
  const tiers = text?.tiers ?? {};
  const data = build();
  if (only) data.fish = data.fish.filter((f) => only.includes(f.id));
  const widest = Math.max(...data.fish.map((f) => f.rows[0].length));
  const colWidth = 40 + 3 * (widest * cell + 40);
  const tierColor = { common: "#8a8f96", rare: "#3f7fbf", epic: "#9b59b6", legend: "#d4a017", junk: "#7a6a5a" };
  let y = 20;
  const parts = [];
  for (const f of data.fish) {
    const w = f.rows[0].length;
    const h = f.rows.length;
    parts.push(
      `<text x="20" y="${y + 18}" font-family="Segoe UI, Arial" font-size="20" fill="${tierColor[f.tier]}">` +
        `${names[f.id] ?? f.id} · ${tiers[f.tier] ?? f.tier}${f.size ? ` · ${f.size[0]}–${f.size[1]} cm` : ""}</text>`,
    );
    const palettes = [f.palette, ...(f.variants ? [f.variants.albino, f.variants.gold] : [])];
    palettes.forEach((palette, k) => {
      const ox = 20 + k * (w * cell + 40);
      const oy = y + 30;
      f.rows.forEach((row, r) => {
        [...row].forEach((ch, c) => {
          if (ch !== ".") parts.push(`<rect x="${ox + c * cell}" y="${oy + r * cell}" width="${cell}" height="${cell}" fill="${palette[ch]}"/>`);
        });
      });
    });
    y += 30 + h * cell + 24;
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${colWidth}" height="${y}"><rect width="100%" height="100%" fill="#f6f3ea"/>${parts.join("")}</svg>`;
  await sharp(Buffer.from(svg)).png().toFile(file);
  console.log(`Đã ghi ${file}`);
}

const args = process.argv.slice(2);
if (args[0] === "--preview") {
  const opt = (name) => args.find((a) => a.startsWith(`--${name}=`))?.split("=")[1];
  await preview(args[1] ?? "fish-preview.png", {
    cell: Number(opt("cell") ?? 6),
    only: opt("only")?.split(",") ?? null,
  });
} else if (args[0] === "--check") {
  const want = format(build());
  let have = "";
  try {
    have = readFileSync(OUT, "utf8").replace(/\r\n/g, "\n");
  } catch {}
  if (have !== want) {
    console.error("packages/core/src/fish.json chưa khớp scripts/fish.mjs: chạy node scripts/fish.mjs");
    process.exit(1);
  }
  console.log("fish.json khớp.");
} else {
  writeFileSync(OUT, format(build()));
  console.log(`Đã ghi ${OUT}`);
}
