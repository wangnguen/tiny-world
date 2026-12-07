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
  {
    id: "o-gay", tier: "junk",
    // Ô gãy nằm nghiêng: tán sọc đỏ trắng, một bên rủ xuống, cán cong.
    hand: hand(
      [
        ".....KKKKKKK.....",
        "...KKRRWWRRWWKK..",
        "..KRRRWWRRRWWRRK.",
        ".KRRRWWWRRRWWWRRK",
        "KKKKKKKKKKKKKKKRK",
        "........H......KK",
        "........H........",
        "........H...H....",
        ".........HHH.....",
      ],
      { K: "#4a1e1e", R: "#d23a3a", W: "#f3ece4", H: "#5a4030" },
    ),
  },
  {
    id: "chai-thu", tier: "junk",
    // Chai thuỷ tinh nút bần, trong có cuộn thư.
    hand: hand(
      [
        "..KKKKKKKKKKKK.....",
        ".KGGGGGGGGGGGGKKK..",
        "KGWGPPPPPPPGGGGGKKK",
        "KGGGPLPPLPPGGGGGKCK",
        "KGGGPPPPPPPGGGGGKKK",
        ".KGGGGGGGGGGGGKKK..",
        "..KKKKKKKKKKKK.....",
      ],
      { K: "#2e4a3a", G: "#8ec4a8", W: "#e4f6ec", P: "#f0e4c4", L: "#b89a6a", C: "#a8743a" },
    ),
  },
  {
    id: "ban-chai", tier: "junk",
    hand: hand(
      [
        ".K.K.K.K.",
        "KWKWKWKWK",
        "KWWWWWWWK",
        "KBBBBBBBBKKKKKKKKK",
        "KBHBBBBBBBBBBBBBBBK",
        "KBBBBBBBBBBBBBBBBK",
        ".KKKKKKKKKKKKKKKK",
      ],
      { K: "#1e3a5a", W: "#f4f8fa", B: "#4a90d0", H: "#a8d0f0" },
    ),
  },
  {
    id: "khau-trang", tier: "junk",
    // Khẩu trang xanh có nếp gấp, hai quai.
    hand: hand(
      [
        "...KKKKKKKK...",
        "LLKBBBBBBBBKLL",
        "L.KSSSSSSSSK.L",
        "L.KBBBBBBBBK.L",
        "L.KSSSSSSSSK.L",
        "LLKBBBBBBBBKLL",
        "...KKKKKKKK...",
      ],
      { K: "#3a6a8a", B: "#a8d8f0", S: "#7ab8dc", L: "#f0f4f6" },
    ),
  },
  {
    id: "vit-cao-su", tier: "junk",
    hand: shapes({
      w: 19, h: 13,
      parts: [
        { poly: [[2.6, 8.5], [1, 5.2], [4.6, 7.4]], c: "Y" },
        { ellipse: [8.5, 9, 6.2, 3.4], c: "Y" },
        { ellipse: [13, 4.8, 3, 2.7], c: "Y" },
        { ellipse: [7.6, 8.6, 2.6, 1.3], c: "H" },
        { poly: [[15.4, 4.2], [18.2, 5], [15.4, 6]], c: "O" },
      ],
      dots: [[14, 4, "E"]],
      palette: { K: "#8a6a10", Y: "#f8d838", H: "#e0b820", O: "#f07a1a", E: "#1a1a1a" },
    }),
  },
  {
    id: "bong-nhua", tier: "junk",
    hand: shapes({
      w: 14, h: 14,
      parts: [{ ellipse: [7, 7, 6, 6], c: "R" }],
      // Múi ba màu chéo nhau.
      paint: (x, y, c) => {
        if (c !== "R") return c;
        const band = (x - y + 21) % 9;
        return band < 3 ? "Y" : band < 6 ? "B" : "R";
      },
      dots: [[4, 3, "W"], [3, 4, "W"]],
      palette: { K: "#4a2a2a", R: "#e84a4a", Y: "#f8d040", B: "#4a90e0", W: "#ffffff" },
    }),
  },
  {
    id: "doi-dua", tier: "junk",
    // Đôi đũa tre, đầu sơn đỏ, so le nhau.
    hand: hand(
      [
        "KKKKKKKKKKKKKKKKKK..",
        "KRRRTTTTTTTTTTTTTTKK",
        "KKKKKKKKKKKKKKKKKKKK",
        "..KRRRTTTTTTTTTTTTTTK",
        "..KKKKKKKKKKKKKKKKKK",
      ],
      { K: "#4a3418", R: "#b8302a", T: "#d8b878" },
    ),
  },
  {
    id: "dien-thoai", tier: "junk",
    // Điện thoại "cục gạch": ăng-ten, màn hình xanh, phím bấm.
    hand: hand(
      [
        "..KK......",
        "..KAK.....",
        "..KAK.....",
        ".KKKKKKKK.",
        "KDDDDDDDDK",
        "KDSSSSSSDK",
        "KDSHSSSSDK",
        "KDSSSSSSDK",
        "KDDDDDDDDK",
        "KDBDBDBDDK",
        "KDDDDDDDDK",
        "KDBDBDBDDK",
        "KDDDDDDDDK",
        ".KKKKKKKK.",
      ],
      { K: "#1a1c20", A: "#3a3e46", D: "#5a606a", S: "#9ac87a", H: "#d8f0b8", B: "#c8ccd4" },
    ),
  },
  {
    id: "coc-tra-sua", tier: "junk",
    // Cốc trà sữa nắp vòm, ống hút hồng, trân châu dưới đáy.
    hand: hand(
      [
        "......KK...",
        ".....KSK...",
        ".....KSK...",
        ".KKKKKSKKK.",
        "KLLLLLLLLLK",
        "KWWWWWWWWWK",
        ".KMMMMMMMK.",
        ".KMMMMMMMK.",
        ".KMBMMBMMK.",
        "..KBMBMBK..",
        "..KKKKKKK..",
      ],
      { K: "#5a4030", S: "#e84a7a", L: "#e8f0f4", W: "#f8f4ee", M: "#c89a6a", B: "#3a2418" },
    ),
  },
  {
    id: "mo-neo", tier: "junk",
    // Mỏ neo gỉ sét.
    hand: hand(
      [
        "....KKK....",
        "...KR.RK...",
        "....KRK....",
        ".KKKKRKKKK.",
        ".KRRRRRRRK.",
        ".KKKKRKKKK.",
        "....KRK....",
        "....KRK....",
        "K...KRK...K",
        "KRK.KRK.KRK",
        ".KRKKRKKRK.",
        "..KRRRRRK..",
        "...KKKKK...",
      ],
      { K: "#3a2418", R: "#9a5a32" },
    ),
  },
];
