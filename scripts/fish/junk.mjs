// Rác vớt lên. Thứ tự trong file là thứ tự trong sổ cá.
// Các trường của một loài (cỡ, điều kiện ra cá, hình): xem đầu scripts/fish.mjs.

import { hand, shapes } from "./draw.mjs";

export default [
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

];
