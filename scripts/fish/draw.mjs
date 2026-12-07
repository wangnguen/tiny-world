// Vẽ cá pixel cho bảng cá (scripts/fish.mjs): màu, biến thể màu, cá dựng theo thông số, hình vẽ tay và
// hình dựng từ elip, đa giác.

// Màu.

export const rgb = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
export const css = (v) => "#" + v.map((x) => Math.round(Math.max(0, Math.min(255, x))).toString(16).padStart(2, "0")).join("");
export const mix = (a, b, t) => css(rgb(a).map((x, i) => x + (rgb(b)[i] - x) * t));
export const darken = (c, t) => mix(c, "#000000", t);
export const lighten = (c, t) => mix(c, "#ffffff", t);
export const luma = (c) => {
  const [r, g, b] = rgb(c);
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
};

/**
 * Biến thể màu: đổi mọi màu theo độ sáng sang dải màu `ramp` ([tối, giữa, sáng]) của biến thể, giữ mắt (`eye`: màu
 * mắt riêng, như mắt đỏ của cá bạch tạng). Overlay (Rust, `fishing::recolor`) và Cài đặt (`variantPalette` trong
 * packages/core/src/fish.ts) tính y hệt lúc chạy, theo `ramps` trong fish/rates.json.
 */
export function variant(palette, ramp, eye = null) {
  const keys = Object.keys(palette).filter((k) => k !== "E" && k !== "W");
  const lumas = keys.map((k) => luma(palette[k]));
  const lo = Math.min(...lumas);
  const hi = Math.max(...lumas);
  const [dark, mid, light] = ramp;
  const out = {};
  for (const [k, color] of Object.entries(palette)) {
    if (k === "W") out[k] = color;
    else if (k === "E") out[k] = eye ?? color;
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
export function line(x1, y1, x2, y2) {
  const steps = Math.max(Math.abs(x2 - x1), Math.abs(y2 - y1), 1);
  const cells = [];
  for (let i = 0; i <= steps; i++) {
    cells.push([Math.round(x1 + ((x2 - x1) * i) / steps), Math.round(y1 + ((y2 - y1) * i) / steps)]);
  }
  return cells;
}

/** Số ngẫu nhiên cố định theo ô, để đốm luôn nằm đúng chỗ cũ. */
export function hash(x, y, seed) {
  let h = (x * 374761393 + y * 668265263 + seed * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/**
 * Cá dựng theo `spec`. `k`: số ô mịn trên một ô thường (2: hình mịn gấp đôi điểm ảnh, vẽ ở cùng cỡ): hình học nhân
 * `k`, viền, mang, râu mảnh một ô mịn; vảy mịn hơn; sọc, đốm, mảng giữ đúng chỗ của hình thường.
 */
export function fish(spec, seed, k = 1) {
  const {
    len: len1,
    depth: depth1,
    peak = 0.5,
    ped = 0.4,
    nose = 0.5,
    arch = 0.1,
    tail: tail1 = { kind: "fork", len: 4, spread: 1.1 },
    fins: fins1 = [],
    pectoral = true,
    barbels: barbels1 = null,
    eye = 0.84,
    eyeLow = 0.32,
    gill = true,
    pattern = [],
    wave: wave1 = 0,
    beak = 0,
    colors,
  } = spec;
  const len = len1 * k;
  const depth = depth1 * k;
  const wave = wave1 * k;
  const tail = { ...tail1, len: (tail1.len ?? 0) * k };
  const fins = fins1.map((f) => ({ ...f, h: f.h * k }));
  const barbels = barbels1 && { ...barbels1, len: barbels1.len * k, top: barbels1.top && barbels1.top * k };
  // Ô thường chứa ô mịn (x, y).
  const big = (v) => Math.floor(v / k);
  const half = depth / 2;
  const tailLen = tail.kind === "none" ? 0 : tail.len;
  const pad = 4 * k;
  const W = Math.ceil(pad + tailLen + len + pad + 6 * k);
  const H = Math.ceil(depth * 2 + 12 * k);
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
        if (y >= 0 && big(x) % 2 === 0 && grid[up ? y + 1 : y - 1]?.[x] === "F") grid[y][x] = ".";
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
      // Hình mịn: chỗ giao hai mảng màu đan ô bàn cờ một hàng cho chuyển màu mềm.
      if (k > 1 && Math.abs(d - 0.3) < 0.5 / (b - t) && (x + y) % 2) grid[y][x] = "Y";
      if (k > 1 && Math.abs(d - 0.66) < 0.5 / (b - t) && (x + y) % 2) grid[y][x] = "L";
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
      if (p.kind === "bars" && big(x - x0) % p.every === 0 && d > 0.05 && d < (p.down ?? 0.72)) grid[y][x] = P;
      if (p.kind === "spots" && d < (p.down ?? 0.62) && hash(big(x), big(y), seed + (p.seed ?? 0)) < p.density) grid[y][x] = P;
      if (p.kind === "scales" && d > 0.18 && d < 0.68 && y % 2 === 0 && (x + y / 2) % 2 === 0) grid[y][x] = H;
      // Trừ 1e-9: ô nằm đúng mép nét (vd. `d: 0.5` với thân chẵn ô) tính là ngoài nét, không để sai số làm tròn (khác
      // nhau giữa các bản Node) quyết định.
      if (p.kind === "line" && Math.abs(d - (p.d ?? 0.42)) < (0.5 * k) / (bottom(u) - top(u)) + 0.02 - 1e-9) grid[y][x] = P;
      if (p.kind === "blotch" && d < 0.75 && (big(x - x0) + Math.round(d * 4) + Math.floor(y / (3 * k))) % 5 < 2) grid[y][x] = P;
    }
  }
  if (pectoral) {
    const u = eye - 0.24;
    const px = at(u);
    const py = top(u) + (bottom(u) - top(u)) * 0.62;
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const dx = (x + 0.5 - px) / (1.6 * k);
        const dy = (y + 0.5 - py) / (0.9 * k);
        if (dx * dx + dy * dy <= 1 && body(x, y)) grid[y][x] = "F";
      }
    }
  }
  if (gill) {
    const u = eye - 0.13;
    for (const [key, { d }] of Object.entries(shade)) {
      const [x, y] = key.split(",").map(Number);
      const gx = Math.round(at(u) - 0.5 + Math.abs(d - 0.5) * 2 * k);
      if (x === gx && d > 0.15 && d < 0.85) grid[y][x] = "G";
    }
  }
  // Mắt: một ô thường (k×k ô mịn), cá to có thêm lòng trắng phía sau; hình mịn có đốm sáng ở góc trên mắt.
  const ex = Math.floor(at(eye) / k) * k;
  const ey = Math.floor((top(eye) + (bottom(eye) - top(eye)) * eyeLow) / k) * k;
  for (let i = 0; i < k; i++) {
    for (let j = 0; j < k; j++) {
      grid[ey + j][ex + i] = "E";
      if (depth1 >= 8) grid[ey + j][ex - k + i] = "W";
    }
  }
  if (k > 1) grid[ey][ex + k - 1] = "W";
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
export function crop(rows, palette) {
  const ys = rows.map((r, y) => (/[^.]/.test(r) ? y : -1)).filter((y) => y >= 0);
  const cols = rows[0].length;
  const xs = [];
  for (let x = 0; x < cols; x++) if (rows.some((r) => r[x] !== ".")) xs.push(x);
  const out = rows.slice(ys[0], ys.at(-1) + 1).map((r) => r.slice(xs[0], xs.at(-1) + 1));
  const used = Object.fromEntries(Object.entries(palette).filter(([k]) => out.some((r) => r.includes(k))));
  return { rows: out, palette: used };
}

/** Phóng hình gấp đôi kiểu Scale2x: đúng cỡ, đúng dáng, chỉ bậc thang ở cạnh chéo được bo mượt. */
export function scale2x(rows) {
  const at = (x, y) => rows[y]?.[x] ?? ".";
  const out = [];
  for (let y = 0; y < rows.length; y++) {
    const top = [];
    const bottom = [];
    for (let x = 0; x < rows[y].length; x++) {
      const [p, a, b, c, d] = [at(x, y), at(x, y - 1), at(x + 1, y), at(x - 1, y), at(x, y + 1)];
      const ok = a !== d && c !== b;
      top.push(ok && c === a ? a : p, ok && a === b ? b : p);
      bottom.push(ok && d === c ? c : p, ok && b === d ? d : p);
    }
    out.push(top.join(""), bottom.join(""));
  }
  return out;
}

/** Viền và nét nhận diện giữ vị trí từ hình gốc. */
const INK = new Set([".", "K", "E", "W", "M", "R"]);
const canPaint = (pixel) => pixel !== undefined && !INK.has(pixel);

/**
 * Giữ dáng, cỡ và viền từ Scale2x. Lấy màu thân, vây và hoa văn từ bản dựng chi tiết (nếu có), rồi chấm sáng góc mắt.
 * Viền `K` giữ dày 2 ô mịn (1 ô gốc): làm mảnh còn 1 ô thì ở cỡ thật cá nhạt, mờ hẳn đi (chủ repo đã bắt lỗi này).
 */
export function refine(rows, detail = null, glint = false) {
  const base = scale2x(rows);
  const out = base.map((row) => [...row]);
  const H = out.length;
  const W = out[0].length;
  // Bản dựng mịn cắt riêng nên lệch vài ô: tìm chỗ khớp nhất rồi mới chép.
  let [dx, dy] = [0, 0];
  if (detail) {
    let best = -1;
    for (let oy = -4; oy <= 4; oy++) {
      for (let ox = -4; ox <= 4; ox++) {
        let score = 0;
        for (let y = 0; y < H; y++) {
          for (let x = 0; x < W; x++) {
            const d = detail[y + oy]?.[x + ox];
            if (d && d !== "." && base[y][x] !== ".") score += d === base[y][x] ? 2 : 1;
          }
        }
        if (score > best) [best, dx, dy] = [score, ox, oy];
      }
    }
  }
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const d = detail?.[y + dy]?.[x + dx];
      const pixel = base[y][x];
      if (canPaint(pixel) && canPaint(d)) out[y][x] = d;
    }
  }
  if (glint) {
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        // Góc trên phải của mắt (khối E ít nhất 2×2).
        const e = (i, j) => out[j]?.[i] === "E";
        if (e(x, y) && e(x - 1, y) && e(x, y + 1) && !e(x + 1, y) && !e(x, y - 1)) out[y][x] = "W";
      }
    }
  }
  return out.map((r) => r.join(""));
}

/** Hình vẽ tay: `rows` dùng chữ cái trong `palette`, chấm là trong suốt; hàng ngắn được đệm chấm cho đủ bề ngang. */
export const hand = (rows, palette) => {
  const w = Math.max(...rows.map((r) => r.length));
  return crop(rows.map((r) => r.padEnd(w, ".")), palette);
};

/**
 * Hình dựng từ elip, đa giác (vẽ lần lượt, sau đè trước); `paint` đổi màu từng ô (đốm, lỗ), `dots` đặt từng ô (mắt),
 * rồi viền; `lines` (chân, râu) vẽ sau viền, chỉ vào ô trống. `k`: như ở `fish`, hình mịn gấp `k` lần; `paint` lấy
 * kết quả của hình thường cho ô mịn cùng màu với ô thường chứa nó, chấm thành khối k×k, viền và nét mảnh một ô mịn.
 */
export function shapes(spec, k = 1) {
  const { w: w1, h: h1, parts, paint = null, dots = [], lines = [], palette } = spec;
  const w = w1 * k;
  const h = h1 * k;
  const coarse = k > 1 ? solid(spec) : null;
  const grid = Array.from({ length: h }, () => Array(w).fill("."));
  for (const part of parts) {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const [px, py] = [(x + 0.5) / k, (y + 0.5) / k];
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
  if (coarse) {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const [fx, fy] = [Math.floor(x / k), Math.floor(y / k)];
        if (coarse.before[fy][fx] === grid[y][x]) grid[y][x] = coarse.after[fy][fx];
      }
    }
  } else if (paint) {
    const before = grid.map((row) => [...row]);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) grid[y][x] = paint(x, y, before[y][x], before);
  }
  for (const [x, y, c] of dots) for (let j = 0; j < k; j++) for (let i = 0; i < k; i++) grid[y * k + j][x * k + i] = c;
  const filled = (x, y) => grid[y]?.[x] !== undefined && grid[y][x] !== "." && grid[y][x] !== "K";
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      if (grid[y][x] === "." && (filled(x - 1, y) || filled(x + 1, y) || filled(x, y - 1) || filled(x, y + 1))) {
        grid[y][x] = "K";
      }
    }
  }
  const o = (k - 1) / 2;
  for (const [x1, y1, x2, y2, c] of lines) {
    const cells = line(Math.round(x1 * k + o), Math.round(y1 * k + o), Math.round(x2 * k + o), Math.round(y2 * k + o));
    for (const [x, y] of cells) if (grid[y]?.[x] === ".") grid[y][x] = c;
  }
  const out = crop(grid.map((row) => row.join("")), palette);
  // Hình thường mang theo hình mịn của nó (`fine`), để bảng cá ghi cả hai.
  if (k === 1) out.fine = shapes(spec, 2);
  return out;
}

/** Màu từng ô của hình thường trước và sau `paint` (chưa chấm, chưa viền), để hình mịn tô theo. */
function solid({ w, h, parts, paint = null }) {
  const before = Array.from({ length: h }, () => Array(w).fill("."));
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
        if (hit) before[y][x] = part.c;
      }
    }
  }
  const after = paint ? before.map((row, y) => row.map((c, x) => paint(x, y, c, before))) : before;
  return { before, after };
}

/** Rùa nhìn từ trên xuống: mai tròn dẹt có vành, bốn chân chèo, cổ dài, mõm nhọn (ba ba, rùa vàng). */
export const turtle = (palette) =>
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
