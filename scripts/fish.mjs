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
    for (const [key, { u, d }] of Object.entries(shade)) {
      const [x, y] = key.split(",").map(Number);
      const from = p.from ?? 0.08;
      const to = p.to ?? 0.8;
      if (u < from || u > to) continue;
      if (p.kind === "bars" && (x - x0) % p.every === 0 && d > 0.05 && d < (p.down ?? 0.72)) grid[y][x] = "P";
      if (p.kind === "spots" && d < (p.down ?? 0.62) && hash(x, y, seed) < p.density) grid[y][x] = "P";
      if (p.kind === "scales" && d > 0.18 && d < 0.68 && y % 2 === 0 && (x + y / 2) % 2 === 0) grid[y][x] = "H";
      if (p.kind === "line" && Math.abs(d - (p.d ?? 0.42)) < 0.5 / (bottom(u) - top(u)) + 0.02) grid[y][x] = "P";
      if (p.kind === "blotch" && d < 0.75 && (x - x0 + Math.round(d * 4) + Math.floor(y / 3)) % 5 < 2) grid[y][x] = "P";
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

// Các loài. `shadow`: cỡ bóng dưới nước (xs, s, m, l, xl). `size`: cỡ thật (cm). `only`: chỉ ra khi đúng điều kiện;
// `more`: mỗi điều kiện đúng thì dễ ra gấp `t.boost` lần. Điều kiện: `time` (dawn 5–7 giờ, day 7–17, dusk 17–19,
// night 19–5), `sky` (như Sky), `lunar` ([tháng, ngày] từ, tới; tính cả hai đầu).

const SPECIES = [
  // Thường.
  {
    id: "diec", tier: "common", shadow: "s", size: [8, 20],
    art: { len: 12, depth: 7, ped: 0.42, arch: 0.14, tail: { kind: "fork", len: 4, spread: 1.05 },
      fins: [{ at: [0.32, 0.74], h: 2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#5d6848", body: "#a2a886", belly: "#e0dec6", fin: "#8e825d" } },
  },
  {
    id: "bong", tier: "common", shadow: "xs", size: [6, 15],
    art: { len: 11, depth: 5, peak: 0.62, ped: 0.55, nose: 0.68, arch: 0.04, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.38, 0.52], h: 1.6 }, { at: [0.14, 0.32], h: 1.2 }, { at: [0.12, 0.3], h: 1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.28 }],
      colors: { back: "#6d5b43", body: "#a68e6b", belly: "#ddcfae", fin: "#94805f", pattern: "#4a3c2c" } },
  },
  {
    id: "ro-phi", tier: "common", shadow: "m", size: [12, 35],
    art: { len: 13, depth: 8, ped: 0.46, nose: 0.45, arch: 0.12, tail: { kind: "square", len: 3, spread: 1.0 },
      fins: [{ at: [0.14, 0.8], h: 2, spiny: true }, { at: [0.1, 0.34], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "bars", every: 3, from: 0.1, to: 0.72 }],
      colors: { back: "#4d5c58", body: "#8c9c94", belly: "#d3dacf", fin: "#8a6f68", pattern: "#6c7b74" } },
  },
  {
    id: "me", tier: "common", shadow: "m", size: [20, 50],
    art: { len: 15, depth: 7, peak: 0.45, ped: 0.36, nose: 0.55, arch: -0.05, eyeLow: 0.55,
      tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.46, 0.58], h: 2.2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#6e7a85", body: "#b8c1c7", belly: "#e9ecee", fin: "#98a1a6" } },
  },
  {
    id: "chep", tier: "common", shadow: "m", size: [20, 60], more: [{ time: ["dawn"] }],
    art: { len: 16, depth: 8, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fork", len: 5, spread: 1.15 },
      fins: [{ at: [0.3, 0.78], h: 2 }, { at: [0.12, 0.3], h: 1.6, side: "bottom" }],
      barbels: { len: 2, forward: 0.5 }, pattern: [{ kind: "scales" }],
      colors: { back: "#6b5326", body: "#b08a40", belly: "#e2cd8e", fin: "#9a7440" } },
  },
  {
    id: "chach", tier: "common", shadow: "s", size: [10, 25], more: [{ sky: ["rain", "storm"] }],
    art: { len: 15, depth: 4, ped: 0.62, nose: 0.55, arch: 0.04, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.36, 0.5], h: 1.2 }, { at: [0.16, 0.28], h: 1, side: "bottom" }], pectoral: false, gill: false,
      barbels: { len: 2, forward: 0.8 }, pattern: [{ kind: "spots", density: 0.35, down: 0.75 }],
      colors: { back: "#6a5a3e", body: "#a08a5c", belly: "#d8c9a0", fin: "#8a7650", pattern: "#4f412b" } },
  },
  {
    id: "that-lat", tier: "common", shadow: "m", size: [15, 40],
    art: { len: 16, depth: 7, peak: 0.66, ped: 0.22, nose: 0.42, arch: 0.28, tail: { kind: "round", len: 2, spread: 0.7 },
      fins: [{ at: [0.58, 0.65], h: 1.5 }, { at: [0.0, 0.62], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.12, from: 0.05, to: 0.6 }],
      colors: { back: "#6b7176", body: "#aab0b2", belly: "#e2e4e0", fin: "#9aa0a0", pattern: "#585e63" } },
  },
  // Hiếm.
  {
    id: "ro-dong", tier: "rare", shadow: "s", size: [8, 22], more: [{ sky: ["rain", "storm"] }],
    art: { len: 12, depth: 6, ped: 0.5, nose: 0.5, arch: 0.1, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.14, 0.8], h: 1.8, spiny: true }, { at: [0.1, 0.4], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "scales" }, { kind: "bars", every: 4, from: 0.05, to: 0.12 }],
      colors: { back: "#4f4a2f", body: "#7f7a4f", belly: "#c9c39a", fin: "#6e6a48", pattern: "#2f2b1a" } },
  },
  {
    id: "tre", tier: "rare", shadow: "m", size: [20, 50], more: [{ time: ["dusk", "night"] }],
    art: { len: 18, depth: 5, peak: 0.62, ped: 0.55, nose: 0.62, arch: 0.02, tail: { kind: "round", len: 3, spread: 0.8 },
      fins: [{ at: [0.08, 0.72], h: 1.2 }, { at: [0.04, 0.56], h: 1.2, side: "bottom" }], gill: false,
      barbels: { len: 3, forward: 1.2, top: 3 },
      colors: { back: "#3f3a36", body: "#6a625a", belly: "#b8ab98", fin: "#574f48" } },
  },
  {
    id: "luon", tier: "rare", shadow: "m", size: [30, 70], more: [{ sky: ["rain", "storm"] }, { time: ["night"] }],
    art: { len: 26, depth: 3, peak: 0.62, ped: 0.12, nose: 0.62, arch: 0, tail: { kind: "none" }, pectoral: false,
      gill: false, eye: 0.9, wave: 1.2, pattern: [{ kind: "spots", density: 0.16, from: 0.0, to: 0.85, down: 0.5 }],
      colors: { back: "#5a4a25", body: "#8a7236", belly: "#c9b06a", fin: "#7a6430", pattern: "#3e3318" } },
  },
  {
    id: "loc", tier: "rare", shadow: "l", size: [25, 80], more: [{ time: ["dusk", "night"] }],
    art: { len: 20, depth: 5, peak: 0.55, ped: 0.62, nose: 0.62, arch: 0.05, tail: { kind: "round", len: 3, spread: 0.9 },
      fins: [{ at: [0.06, 0.7], h: 1.4 }, { at: [0.04, 0.5], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.02, to: 0.78 }],
      colors: { back: "#3b3f33", body: "#6d6f5c", belly: "#c8c3aa", fin: "#4e5244", pattern: "#2c2f26" } },
  },
  {
    id: "tram-co", tier: "rare", shadow: "l", size: [30, 90],
    art: { len: 19, depth: 6, ped: 0.42, nose: 0.5, arch: 0.05, tail: { kind: "fork", len: 5, spread: 1.1 },
      fins: [{ at: [0.45, 0.62], h: 2 }, { at: [0.15, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#4f5a37", body: "#8d9466", belly: "#d8d6b2", fin: "#7a7a55" } },
  },
  {
    id: "tom-cang", tier: "rare", shadow: "s", size: [10, 25], more: [{ time: ["night"] }],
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
  // Quý.
  {
    id: "lang", tier: "epic", shadow: "l", size: [40, 100], more: [{ time: ["night"] }],
    art: { len: 20, depth: 6, peak: 0.55, ped: 0.4, nose: 0.55, arch: 0.08, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.55, 0.68], h: 2.5 }, { at: [0.14, 0.32], h: 1.2 }, { at: [0.1, 0.26], h: 1.5, side: "bottom" }],
      barbels: { len: 3, forward: 1.3, top: 4 },
      colors: { back: "#5c5963", body: "#9a96a0", belly: "#ded6d6", fin: "#8a7f86" } },
  },
  {
    id: "chinh", tier: "epic", shadow: "l", size: [50, 120], only: { time: ["dusk", "night"] }, more: [{ sky: ["rain", "storm"] }],
    art: { len: 26, depth: 4, peak: 0.6, ped: 0.16, nose: 0.55, arch: 0, tail: { kind: "none" },
      fins: [{ at: [0.0, 0.55], h: 1 }, { at: [0.0, 0.45], h: 1, side: "bottom" }], eye: 0.9, gill: false, wave: 1.2,
      pattern: [{ kind: "blotch", from: 0.0, to: 0.85 }],
      colors: { back: "#4a4428", body: "#7d7445", belly: "#c4bb8a", fin: "#6b6238", pattern: "#3a3520" } },
  },
  {
    id: "ba-ba", tier: "epic", shadow: "l", size: [20, 45], more: [{ sky: ["sunny", "clear"] }],
    // Nhìn từ trên xuống: mai tròn dẹt có vành, bốn chân chèo, cổ dài, mõm nhọn.
    hand: shapes({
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
      palette: { K: "#3b3a24", S: "#6f6e45", P: "#4d4c2e", L: "#b9b58a", H: "#8b8a5c", E: "#1c1915" },
    }),
  },
  {
    id: "bong-lau", tier: "epic", shadow: "xl", size: [40, 90], more: [{ sky: ["cloudy", "fog"] }],
    art: { len: 21, depth: 7, ped: 0.36, nose: 0.5, arch: 0.1, tail: { kind: "fork", len: 6, spread: 1.3 },
      fins: [{ at: [0.55, 0.68], h: 2.5 }, { at: [0.15, 0.3], h: 1 }, { at: [0.1, 0.35], h: 1.5, side: "bottom" }],
      barbels: { len: 1, forward: 0.5 },
      colors: { back: "#6c7378", body: "#b6bcbf", belly: "#eef0ee", fin: "#c9b27a" } },
  },
  {
    id: "linh", tier: "epic", shadow: "s", size: [8, 18], only: { lunar: [[7, 1], [10, 30]] },
    art: { len: 10, depth: 5, ped: 0.4, nose: 0.5, arch: 0.1, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.42, 0.6], h: 1.8 }, { at: [0.15, 0.3], h: 1.2, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "line", d: 0.4, from: 0.05, to: 0.7 }],
      colors: { back: "#7a8290", body: "#c0c7cf", belly: "#eef1f3", fin: "#b3a98a", pattern: "#9aa3ad" } },
  },
  // Huyền thoại.
  {
    id: "vang", tier: "legend", shadow: "xs", size: [5, 12],
    art: { len: 9, depth: 7, ped: 0.48, nose: 0.5, arch: 0.15, tail: { kind: "fan", len: 6, spread: 1.4 },
      fins: [{ at: [0.32, 0.72], h: 2.2 }, { at: [0.15, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#b8551f", body: "#e0843a", belly: "#f3c27a", fin: "#f0a35a", outline: "#6e2c0d" } },
  },
  {
    id: "ho", tier: "legend", shadow: "xl", size: [80, 200], more: [{ time: ["dawn"] }],
    art: { len: 24, depth: 10, peak: 0.45, ped: 0.36, nose: 0.45, arch: 0.15, tail: { kind: "fork", len: 7, spread: 1.2 },
      fins: [{ at: [0.45, 0.6], h: 3 }, { at: [0.12, 0.28], h: 2, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#4c5258", body: "#8f979d", belly: "#d6dadb", fin: "#3e4247" } },
  },
  {
    id: "tra-dau", tier: "legend", shadow: "xl", size: [100, 250], more: [{ time: ["night"] }],
    art: { len: 26, depth: 9, ped: 0.36, nose: 0.55, arch: 0.05, tail: { kind: "fork", len: 7, spread: 1.25 },
      fins: [{ at: [0.55, 0.68], h: 3 }, { at: [0.15, 0.28], h: 1 }, { at: [0.08, 0.35], h: 2, side: "bottom" }],
      colors: { back: "#565d63", body: "#9aa2a7", belly: "#e2e5e4", fin: "#707880" } },
  },
  {
    id: "chep-do", tier: "legend", shadow: "m", size: [25, 60], only: { lunar: [[12, 15], [12, 23]] },
    art: { len: 17, depth: 9, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fork", len: 6, spread: 1.2 },
      fins: [{ at: [0.3, 0.78], h: 2.2 }, { at: [0.12, 0.3], h: 1.8, side: "bottom" }],
      barbels: { len: 2, forward: 0.5 }, pattern: [{ kind: "scales" }],
      colors: { back: "#8f2f1e", body: "#cf5639", belly: "#f2b27a", fin: "#e07a45", highlight: "#f6c766" } },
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
];

/** Tỉ lệ mỗi lần cá cắn: `junk` trước, rồi chọn hạng theo trọng số, rồi chọn loài trong hạng. */
const RATES = {
  junk: 0.08,
  tiers: { common: 62, rare: 28, epic: 9, legend: 1 },
  boost: 3,
  variants: { albino: 0.015, gold: 0.005 },
  /** Cỡ từ chừng này phần của khoảng cỡ trở lên là cỡ khủng. */
  record: 0.9,
};

function build() {
  const fish = SPECIES.map((s, i) => {
    const art = s.hand ?? fish_(s.art, i + 1);
    const entry = { id: s.id, tier: s.tier };
    if (s.shadow) entry.shadow = s.shadow;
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
        `${names[f.id] ?? f.id} · ${tiers[f.tier] ?? f.tier}${f.size ? ` · ${f.size[0]}–${f.size[1]} cm` : ""}${f.shadow ? ` · bóng ${f.shadow}` : ""}</text>`,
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
