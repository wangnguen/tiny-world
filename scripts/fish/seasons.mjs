// Cá theo mùa (âm lịch): mỗi mùa vài loài chỉ ra trong mùa đó, và vài loài chỉ ra quanh một ngày lễ. Thứ tự trong file
// là thứ tự trong sổ cá.
// Các trường của một loài (cỡ, điều kiện ra cá, hình): xem đầu scripts/fish.mjs.

/** Chỉ ra từ ngày `from` tới ngày `to` âm lịch ([tháng, ngày], tính cả hai đầu); `more`: điều kiện dễ ra hơn. */
const during = (from, to, more = []) => ({ only: { lunar: [from, to] }, ...(more.length ? { more } : {}) });

const SPRING = [[1, 1], [3, 30]];
const SUMMER = [[4, 1], [6, 30]];
const AUTUMN = [[7, 1], [9, 30]];
const WINTER = [[10, 1], [12, 30]];

export default [
  // Mùa xuân (tháng Giêng – tháng Ba).
  {
    id: "mam-xuan", tier: "common", size: [4, 10], ...during(...SPRING),
    art: { len: 10, depth: 4, peak: 0.5, ped: 0.45, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 3, spread: 1.2 },
      fins: [{ at: [0.4, 0.58], h: 1.6 }, { at: [0.15, 0.3], h: 1, side: "bottom" }], pectoral: false,
      pattern: [{ kind: "spots", density: 0.12, c: "Q" }],
      colors: { back: "#5aa83a", body: "#a8d878", belly: "#eef8d8", fin: "#8ac860", extra: { Q: "#e8f8b0" } } },
  },
  {
    id: "en", tier: "common", size: [10, 25], ...during(...SPRING, [{ sky: ["sunny", "clear"] }]),
    // Đuôi chẻ sâu như đuôi chim én, lưng xanh đen bụng trắng.
    art: { len: 13, depth: 4, peak: 0.5, ped: 0.35, nose: 0.5, arch: 0.04, tail: { kind: "fork", len: 6, spread: 1.6 },
      fins: [{ at: [0.4, 0.6], h: 2 }, { at: [0.15, 0.4], h: 1.6, side: "bottom" }],
      colors: { back: "#1e2a4a", body: "#4a5a80", belly: "#f4f6fa", fin: "#2e3a5a" } },
  },
  {
    id: "mua-phun", tier: "rare", size: [8, 20], ...during(...SPRING, [{ sky: ["rain", "fog"] }]),
    art: { len: 12, depth: 5, peak: 0.5, ped: 0.42, nose: 0.5, arch: 0.08, tail: { kind: "fork", len: 4, spread: 1.15 },
      fins: [{ at: [0.38, 0.62], h: 1.8 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.3, c: "Q" }],
      colors: { back: "#7a8a9a", body: "#bcc8d2", belly: "#eef2f6", fin: "#a0b0c0", extra: { Q: "#e8f0f8" } } },
  },
  {
    id: "loc-non", tier: "rare", size: [10, 25], ...during([1, 1], [2, 30]),
    art: { len: 13, depth: 6, peak: 0.5, ped: 0.42, nose: 0.48, arch: 0.1, tail: { kind: "fan", len: 4, spread: 1.3 },
      fins: [{ at: [0.3, 0.72], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.6, c: "Q" }],
      colors: { back: "#8a3a3a", body: "#c87a5a", belly: "#f4dcc0", fin: "#9ac85a", extra: { Q: "#b8d870" } } },
  },
  {
    id: "hoa-ban", tier: "rare", size: [10, 25], ...during([2, 1], [3, 30]),
    art: { len: 12, depth: 7, peak: 0.5, ped: 0.42, nose: 0.46, arch: 0.12, tail: { kind: "fan", len: 4, spread: 1.3 },
      fins: [{ at: [0.3, 0.72], h: 2.2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.4, c: "Q" }, { kind: "line", d: 0.6, c: "Q" }],
      colors: { back: "#e8e0ec", body: "#faf6fc", belly: "#ffffff", fin: "#d8b8e8", outline: "#7a6a8a", extra: { Q: "#c890d8" } } },
  },
  {
    id: "thanh-minh", tier: "epic", size: [20, 45], ...during([3, 1], [3, 15], [{ sky: ["fog", "cloudy"] }]),
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.46, arch: 0.12, tail: { kind: "fork", len: 5, spread: 1.25 },
      fins: [{ at: [0.3, 0.75], h: 2.4 }, { at: [0.12, 0.32], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }, { kind: "spots", density: 0.08, c: "Q" }],
      colors: { back: "#4a7a6a", body: "#8ac0a8", belly: "#e4f4ec", fin: "#6aa890", highlight: "#c8f0dc", extra: { Q: "#f8f0c0" } } },
  },
  {
    id: "ky-lan", tier: "legend", size: [60, 130], ...during(...SPRING, [{ time: ["dawn"] }]),
    // Kỳ lân: vảy xanh ngọc viền vàng, sừng nhỏ trên đầu (vây lưng nhọn phía trước), bờm đỏ.
    art: { len: 18, depth: 9, ped: 0.42, nose: 0.45, arch: 0.16, tail: { kind: "fan", len: 7, spread: 1.6 },
      fins: [{ at: [0.62, 0.78], h: 3.6, spiny: true }, { at: [0.15, 0.55], h: 2.4 }, { at: [0.12, 0.35], h: 2.2, side: "bottom" }],
      barbels: { len: 4, forward: 0.8, top: 3 },
      pattern: [{ kind: "scales" }, { kind: "line", d: 0.65, c: "Q", from: 0.05, to: 0.9 }],
      colors: { back: "#1a6a6a", body: "#3ab8a0", belly: "#e8f8e8", fin: "#e04a3a", highlight: "#f0d050", barbel: "#f0d050",
        extra: { Q: "#f0d050" } } },
  },
  // Mùa hạ (tháng Tư – tháng Sáu).
  {
    id: "ve", tier: "common", size: [6, 15], ...during(...SUMMER, [{ time: ["day"] }]),
    art: { len: 11, depth: 5, peak: 0.55, ped: 0.5, nose: 0.6, arch: 0.08, tail: { kind: "fork", len: 3, spread: 1.15 },
      fins: [{ at: [0.3, 0.7], h: 2.2 }, { at: [0.15, 0.3], h: 1.1, side: "bottom" }],
      pattern: [{ kind: "bars", every: 2, from: 0.1, to: 0.5, down: 0.6 }],
      colors: { back: "#4a5a3a", body: "#8a9a6a", belly: "#dcdcc0", fin: "#c8e0e8", pattern: "#2e3a24" } },
  },
  {
    id: "nang-ha", tier: "common", size: [8, 20], ...during(...SUMMER, [{ sky: ["sunny"] }]),
    art: { len: 12, depth: 6, peak: 0.5, ped: 0.42, nose: 0.48, arch: 0.1, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.32, 0.68], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#e08a1a", body: "#f8c040", belly: "#fff0b8", fin: "#f8a030", highlight: "#fff0a0" } },
  },
  {
    id: "phuong-do", tier: "rare", size: [10, 28], ...during([4, 1], [5, 30]),
    art: { len: 13, depth: 6, peak: 0.5, ped: 0.42, nose: 0.48, arch: 0.1, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.28, 0.74], h: 2.4 }, { at: [0.12, 0.32], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.1, c: "Q" }],
      colors: { back: "#b81a1a", body: "#e8402a", belly: "#f8b8a0", fin: "#f05a2a", extra: { Q: "#5aa83a" } } },
  },
  {
    id: "bang-lang", tier: "rare", size: [10, 28], ...during([4, 1], [5, 30]),
    art: { len: 13, depth: 6, peak: 0.5, ped: 0.42, nose: 0.48, arch: 0.1, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.28, 0.74], h: 2.4 }, { at: [0.12, 0.32], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.95, c: "Q" }],
      colors: { back: "#7a4ab0", body: "#a87ad8", belly: "#ecdcf8", fin: "#c8a0f0", extra: { Q: "#d8c0f4" } } },
  },
  {
    id: "vai", tier: "rare", size: [8, 20], ...during([5, 1], [6, 30]),
    // Đỏ sẫm sần sùi như vỏ vải thiều, bụng trắng ngà.
    art: { len: 11, depth: 7, peak: 0.5, ped: 0.5, nose: 0.55, arch: 0.08, tail: { kind: "round", len: 3, spread: 1.0 },
      fins: [{ at: [0.35, 0.62], h: 1.6 }, { at: [0.15, 0.3], h: 1.1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.35, down: 0.6 }],
      colors: { back: "#9a1a2a", body: "#c8304a", belly: "#f8f0e0", fin: "#a8283a", pattern: "#6a0e1a" } },
  },
  {
    id: "giong", tier: "epic", size: [30, 70], ...during(...SUMMER, [{ sky: ["storm"] }]),
    art: { len: 17, depth: 7, peak: 0.5, ped: 0.4, nose: 0.45, arch: 0.08, tail: { kind: "fork", len: 6, spread: 1.4 },
      fins: [{ at: [0.15, 0.8], h: 2.6, spiny: true }, { at: [0.12, 0.35], h: 1.8, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.45, c: "Q", from: 0.05, to: 0.9 }],
      colors: { back: "#2a2e4a", body: "#5a6080", belly: "#b8bcd0", fin: "#40466a", extra: { Q: "#f8e060" } } },
  },
  {
    id: "doan-ngo", tier: "epic", size: [15, 35], ...during([5, 1], [5, 5], [{ time: ["day"] }]),
    // Tết Đoan Ngọ: thân xanh lá dong buộc lạt như bánh tro, vây đỏ.
    art: { len: 13, depth: 7, peak: 0.5, ped: 0.55, nose: 0.6, arch: 0.04, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.3, 0.7], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "bars", every: 4, from: 0.1, to: 0.85, down: 0.95, c: "Q" }],
      colors: { back: "#3a7a3a", body: "#7ab85a", belly: "#e8f0c0", fin: "#e04a3a", extra: { Q: "#f0e4b0" } } },
  },
  {
    id: "long-vuong", tier: "legend", size: [120, 250], ...during(...SUMMER, [{ sky: ["rain", "storm"] }]),
    // Long Vương: vua biển mùa mưa, xanh lam thẫm vảy vàng, râu và vây dài.
    art: { len: 22, depth: 8, peak: 0.55, ped: 0.45, nose: 0.5, arch: 0.08, wave: 0.6, tail: { kind: "fan", len: 7, spread: 1.6 },
      fins: [{ at: [0.12, 0.85], h: 3, spiny: true }, { at: [0.1, 0.5], h: 2.2, side: "bottom" }],
      barbels: { len: 5, forward: 1.2, top: 4 },
      pattern: [{ kind: "scales" }, { kind: "line", d: 0.62, c: "Q", from: 0.05, to: 0.9 }],
      colors: { back: "#0e2a6a", body: "#2a5ab0", belly: "#c8e0f8", fin: "#3ac8e8", highlight: "#f0d050", barbel: "#f0d050",
        extra: { Q: "#f0d050" } } },
  },
  // Mùa thu (tháng Bảy – tháng Chín).
  {
    id: "heo-may", tier: "common", size: [8, 20], ...during(...AUTUMN, [{ sky: ["cloudy"] }]),
    art: { len: 13, depth: 5, peak: 0.5, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.4, 0.6], h: 1.8 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "line", d: 0.35, c: "Q" }],
      colors: { back: "#8a7a6a", body: "#c8bcaa", belly: "#f2ece0", fin: "#b0a08a", extra: { Q: "#e8dcc8" } } },
  },
  {
    id: "ngau", tier: "epic", size: [15, 35], ...during([7, 1], [7, 7], [{ sky: ["rain"] }]),
    // Mưa ngâu: xanh lam điểm giọt bạc, hai vây như đôi cánh quạ khách.
    art: { len: 14, depth: 6, peak: 0.5, ped: 0.42, nose: 0.48, arch: 0.08, tail: { kind: "fork", len: 5, spread: 1.4 },
      fins: [{ at: [0.3, 0.72], h: 2.6 }, { at: [0.12, 0.4], h: 2, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.16, c: "Q" }],
      colors: { back: "#2a4a7a", body: "#5a80b8", belly: "#d8e4f4", fin: "#1e2a40", extra: { Q: "#e8f0ff" } } },
  },
  {
    id: "vu-lan", tier: "epic", size: [15, 35], ...during([7, 10], [7, 15]),
    // Mùa Vu Lan: hồng như đoá hồng cài áo, vây trắng.
    art: { len: 13, depth: 7, ped: 0.42, nose: 0.46, arch: 0.12, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.3, 0.74], h: 2.4 }, { at: [0.12, 0.32], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#c83a5a", body: "#f07a90", belly: "#fde0e6", fin: "#fff4f6", highlight: "#f8b0c0" } },
  },
  {
    id: "com-xanh", tier: "rare", size: [6, 16], ...during([8, 1], [9, 30]),
    art: { len: 11, depth: 5, peak: 0.5, ped: 0.45, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 3, spread: 1.2 },
      fins: [{ at: [0.38, 0.6], h: 1.6 }, { at: [0.15, 0.3], h: 1.1, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.3, c: "Q" }],
      colors: { back: "#6a9a3a", body: "#a8cc6a", belly: "#e8f4c8", fin: "#8ab850", extra: { Q: "#c8e48a" } } },
  },
  {
    id: "qua-hong", tier: "rare", size: [10, 25], ...during([8, 1], [9, 30]),
    art: { len: 11, depth: 8, peak: 0.5, ped: 0.55, nose: 0.55, arch: 0.06, tail: { kind: "round", len: 3, spread: 0.95 },
      fins: [{ at: [0.4, 0.6], h: 1.8 }], pectoral: false,
      pattern: [{ kind: "spots", density: 0.05, c: "Q" }],
      colors: { back: "#d8601a", body: "#f8902a", belly: "#ffc870", fin: "#4a7a2a", extra: { Q: "#ffd8a0" } } },
  },
  {
    id: "cuc", tier: "rare", size: [8, 20], ...during([9, 1], [9, 30]),
    // Tết Trùng Cửu, mùa hoa cúc: vàng tươi, vây xoè nhiều tia như cánh cúc.
    art: { len: 12, depth: 7, peak: 0.5, ped: 0.45, nose: 0.48, arch: 0.1, tail: { kind: "fan", len: 5, spread: 1.5 },
      fins: [{ at: [0.15, 0.78], h: 2.4, spiny: true }, { at: [0.12, 0.4], h: 1.8, spiny: true, side: "bottom" }],
      colors: { back: "#d8a010", body: "#f8d030", belly: "#fff4b0", fin: "#f8c020" } },
  },
  {
    id: "hang-nga", tier: "legend", size: [40, 90], ...during([8, 14], [8, 16], [{ time: ["night"] }]),
    // Hằng Nga: trắng bạc như trăng rằm tháng Tám, vây dài như dải lụa.
    art: { len: 17, depth: 8, ped: 0.4, nose: 0.45, arch: 0.12, tail: { kind: "fan", len: 8, spread: 1.8 },
      fins: [{ at: [0.2, 0.78], h: 3.8 }, { at: [0.1, 0.4], h: 3, side: "bottom" }],
      pattern: [{ kind: "scales" }, { kind: "spots", density: 0.06, c: "Q" }],
      colors: { back: "#c8ccd8", body: "#f0f2f8", belly: "#ffffff", fin: "#e8e0f8", outline: "#5a6080", highlight: "#ffffff",
        extra: { Q: "#f8e8a0" } } },
  },
  // Mùa đông (tháng Mười – tháng Chạp).
  {
    id: "gio-bac", tier: "common", size: [10, 25], ...during(...WINTER, [{ sky: ["cloudy", "fog"] }]),
    art: { len: 14, depth: 5, peak: 0.5, ped: 0.42, nose: 0.5, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.4, 0.6], h: 1.8 }, { at: [0.12, 0.3], h: 1.2, side: "bottom" }],
      pattern: [{ kind: "scales" }],
      colors: { back: "#4a5a6a", body: "#94a4b0", belly: "#e4eaee", fin: "#6a7a88" } },
  },
  {
    id: "hoa-sua", tier: "rare", size: [8, 20], ...during([9, 15], [10, 30], [{ time: ["night"] }]),
    art: { len: 12, depth: 6, peak: 0.5, ped: 0.45, nose: 0.5, arch: 0.08, tail: { kind: "fan", len: 4, spread: 1.3 },
      fins: [{ at: [0.32, 0.68], h: 2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.25, c: "Q" }],
      colors: { back: "#c8d0b8", body: "#eef2e4", belly: "#ffffff", fin: "#dce4cc", outline: "#6a7a5a", extra: { Q: "#ffffff" } } },
  },
  {
    id: "suong-gia", tier: "rare", size: [10, 25], ...during([11, 1], [12, 30], [{ sky: ["fog"] }]),
    art: { len: 14, depth: 5, peak: 0.5, ped: 0.42, nose: 0.48, arch: 0.06, tail: { kind: "fork", len: 4, spread: 1.25 },
      fins: [{ at: [0.38, 0.62], h: 2 }, { at: [0.12, 0.3], h: 1.3, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.2, c: "Q" }, { kind: "line", d: 0.45, c: "X" }],
      colors: { back: "#7a9ab0", body: "#c0d4e0", belly: "#f4f8fa", fin: "#a8c0d0", extra: { Q: "#ffffff", X: "#e0ecf4" } } },
  },
  {
    id: "bep-lua", tier: "rare", size: [10, 25], ...during([11, 1], [12, 30], [{ time: ["night"] }]),
    art: { len: 12, depth: 6, peak: 0.5, ped: 0.45, nose: 0.48, arch: 0.08, tail: { kind: "fork", len: 4, spread: 1.2 },
      fins: [{ at: [0.3, 0.7], h: 2.2 }, { at: [0.12, 0.3], h: 1.4, side: "bottom" }],
      pattern: [{ kind: "blotch", from: 0.05, to: 0.6, c: "Q" }],
      colors: { back: "#8a3a1a", body: "#d8702a", belly: "#f8c870", fin: "#f0a030", extra: { Q: "#f8b030" } } },
  },
  {
    id: "tuyet-dau-mua", tier: "epic", size: [20, 45], ...during([11, 1], [12, 30], [{ sky: ["snow"] }]),
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.46, arch: 0.1, tail: { kind: "fan", len: 5, spread: 1.4 },
      fins: [{ at: [0.3, 0.74], h: 2.4 }, { at: [0.12, 0.32], h: 1.6, side: "bottom" }],
      pattern: [{ kind: "spots", density: 0.2, c: "Q" }],
      colors: { back: "#8aaac8", body: "#d8e8f4", belly: "#ffffff", fin: "#b8d0e8", outline: "#3a5a7a", extra: { Q: "#ffffff" } } },
  },
  {
    id: "ha-nguyen", tier: "epic", size: [20, 50], ...during([10, 14], [10, 16]),
    // Rằm tháng Mười, mùa gặt: vàng rơm, đốm như hạt thóc mới.
    art: { len: 15, depth: 7, ped: 0.42, nose: 0.46, arch: 0.12, tail: { kind: "fork", len: 5, spread: 1.2 },
      fins: [{ at: [0.3, 0.75], h: 2.2 }, { at: [0.12, 0.3], h: 1.5, side: "bottom" }],
      pattern: [{ kind: "scales" }, { kind: "spots", density: 0.12, c: "Q" }],
      colors: { back: "#a8842a", body: "#e0c060", belly: "#f8ecc0", fin: "#c8a040", extra: { Q: "#f8e090" } } },
  },
  {
    id: "bach-long", tier: "legend", size: [120, 250], ...during(...WINTER, [{ sky: ["snow", "fog"] }]),
    // Bạch long: rồng trắng mùa đông, thân dài lượn, vảy bạc ánh xanh, râu dài.
    art: { len: 23, depth: 7, peak: 0.55, ped: 0.45, nose: 0.5, arch: 0.06, wave: 0.8, tail: { kind: "fan", len: 7, spread: 1.6 },
      fins: [{ at: [0.12, 0.85], h: 2.8, spiny: true }, { at: [0.1, 0.5], h: 2, side: "bottom" }],
      barbels: { len: 5, forward: 1.2, top: 4 },
      pattern: [{ kind: "scales" }, { kind: "line", d: 0.6, c: "Q", from: 0.05, to: 0.9 }],
      colors: { back: "#c8d8e8", body: "#f4f8fc", belly: "#ffffff", fin: "#a8d0f0", outline: "#3a5a7a", highlight: "#ffffff",
        barbel: "#a8d0f0", extra: { Q: "#a8d0f0" } } },
  },
];
