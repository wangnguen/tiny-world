import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import ts from "typescript";

// Chạy đúng code của khung chat; hai file này không import gì.
async function load(file) {
  const code = ts.transpileModule(readFileSync(new URL(`../desktop/src/chat/${file}`, import.meta.url), "utf8"), {
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  return import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);
}
const { parseInline, parseReply } = await load("markdown.ts");
const { buildPrompt, dayKey, dayText, personaOf, pickSuggestions, turnsOf, HISTORY_TURNS, PROMPT_MAX } = await load("prompt.ts");
// Chữ của khung chat theo ngôn ngữ (file chữ dùng chung, packages/core/src/i18n).
const words = (lang) =>
  JSON.parse(readFileSync(new URL(`../packages/core/src/i18n/${lang}.json`, import.meta.url), "utf8"));
const vi = words("vi");
const en = words("en");
const SUGGESTION_POOL = vi.prompt.suggestions;

test("chữ đậm, code, link markdown và link trần (bỏ dấu câu dính sau)", () => {
  assert.deepEqual(parseInline("Xem **tỉ giá** ở [Vietcombank](https://vcb.com.vn/ty-gia) hoặc https://sbv.gov.vn. Gõ `npm i`."), [
    { kind: "text", text: "Xem " },
    { kind: "bold", text: "tỉ giá" },
    { kind: "text", text: " ở " },
    { kind: "link", text: "Vietcombank", url: "https://vcb.com.vn/ty-gia" },
    { kind: "text", text: " hoặc " },
    { kind: "link", text: "https://sbv.gov.vn", url: "https://sbv.gov.vn" },
    { kind: "text", text: ". Gõ " },
    { kind: "code", text: "npm i" },
    { kind: "text", text: "." },
  ]);
});

test("link markdown thiếu `)` ở cuối dòng vẫn là link, không hiện ngoặc thô", () => {
  const url = "https://support.google.com/websearch/answer/136878";
  assert.deepEqual(parseInline(`Source: [Google Weather](${url}`), [
    { kind: "text", text: "Source: " },
    { kind: "link", text: "Google Weather", url },
  ]);
  // Còn chữ phía sau thì không đoán: chỉ link trần như cũ.
  assert.deepEqual(parseInline(`[A](${url} nhé`), [
    { kind: "text", text: "[A](" },
    { kind: "link", text: url, url },
    { kind: "text", text: " nhé" },
  ]);
});

test("chữ nghiêng sát chữ hai đầu; dấu nhân có cách thì không phải chữ nghiêng", () => {
  assert.deepEqual(parseInline("*Lưu ý:* giá có thể chênh"), [
    { kind: "italic", text: "Lưu ý:" },
    { kind: "text", text: " giá có thể chênh" },
  ]);
  assert.deepEqual(parseInline("5 * 3 = 15, 2 * 4 = 8"), [{ kind: "text", text: "5 * 3 = 15, 2 * 4 = 8" }]);
});

test("bỏ biểu tượng cảm xúc trong câu trả lời, giữ dấu ngoặc của chữ", () => {
  assert.deepEqual(parseInline("Tỉ giá khoảng 25.982 :)))"), [{ kind: "text", text: "Tỉ giá khoảng 25.982" }]);
  assert.deepEqual(parseInline("Chịu thôi :(( mai hỏi lại nhé ;)"), [{ kind: "text", text: "Chịu thôi mai hỏi lại nhé" }]);
  assert.deepEqual(parseInline("f(x) = (a:b)"), [{ kind: "text", text: "f(x) = (a:b)" }]);
});

test("không nhận link javascript:, HTML giữ nguyên là chữ", () => {
  assert.deepEqual(parseInline("[bấm](javascript:alert(1)) <b>x</b>"), [
    { kind: "text", text: "[bấm](javascript:alert(1)) <b>x</b>" },
  ]);
});

test("đoạn, tiêu đề, gạch đầu dòng, danh sách số, khối code", () => {
  const blocks = parseReply("## Tỉ giá\nUSD hôm nay:\n- Mua: 25.000\n- Bán: 25.400\n\n1. Một\n2. Hai\n```\nlet a = 1;\n```\nHết.");
  assert.deepEqual(blocks.map((b) => b.kind), ["heading", "paragraph", "list", "list", "code", "paragraph"]);
  assert.equal(blocks[2].ordered, false);
  assert.equal(blocks[2].items.length, 2);
  assert.equal(blocks[3].ordered, true);
  assert.equal(blocks[4].text, "let a = 1;");
});

test("câu gửi đi có tính cách, giờ, chỉ vài lượt gần nhất, không quá dài", () => {
  const persona = personaOf("c-boggo", "Boggo", vi);
  const history = Array.from({ length: 10 }, (_, i) => ({ from: i % 2 ? "pet" : "user", text: `lượt ${i}` }));
  const prompt = buildPrompt(persona, history, "Tỉ giá USD?", new Date(2026, 9, 1, 22, 40), vi);
  assert.match(prompt, /Bạn là Boggo, ếch coder mắt lúc nào cũng mệt/);
  assert.match(prompt, /Thứ Năm 01\/10\/2026, 22:40/);
  assert.ok(!prompt.includes(`lượt ${9 - HISTORY_TURNS}`));
  assert.ok(prompt.includes("lượt 9"));
  assert.ok(prompt.endsWith("Người dùng: Tỉ giá USD?\nBoggo:"));
  const long = buildPrompt(persona, [{ from: "user", text: "x".repeat(10_000) }], "Hỏi", new Date(), vi);
  assert.ok(long.length <= PROMPT_MAX);
  assert.ok(long.endsWith("Boggo:"));
  assert.deepEqual(personaOf("z-moi", "Mới", vi), { name: "Mới", about: "pet nhỏ dễ thương" });
});

test("câu gửi đi bằng tiếng Anh khi dùng tiếng Anh", () => {
  const persona = personaOf("c-boggo", "Boggo", en);
  const prompt = buildPrompt(persona, [{ from: "user", text: "hi" }], "USD rate?", new Date(2026, 9, 1, 22, 40), en);
  assert.match(prompt, /^You are Boggo, a coder frog with forever-tired eyes/);
  assert.match(prompt, /Reply in English/);
  assert.match(prompt, /Thursday, October 1, 2026, 22:40/);
  assert.ok(prompt.includes("Recent chat:\n\nUser: hi"));
  assert.ok(prompt.endsWith("User: USD rate?\nBoggo:"));
});

test("câu gợi ý: bốc ngẫu nhiên không trùng, ngày gửi Rust theo giờ máy", () => {
  const picked = pickSuggestions(SUGGESTION_POOL);
  assert.equal(picked.length, 4);
  assert.equal(new Set(picked).size, 4);
  assert.ok(picked.every((s) => SUGGESTION_POOL.includes(s)));
  // Câu trùng chỉ tính một lần; ít câu hơn số cần thì lấy hết.
  assert.deepEqual(pickSuggestions(["a", "a", "b"], 4, () => 0), ["a", "b"]);
  assert.deepEqual(pickSuggestions(["a", "b", "c"], 2, () => 0.99), ["c", "b"]);
  const day = new Date(2026, 9, 1, 23, 50);
  assert.equal(dayKey(day), "2026-10-01");
  assert.equal(dayText(day, vi), "Thứ Năm 01/10/2026");
  assert.equal(dayText(day, en), "Thursday, October 1, 2026");
});

test("lượt gửi kèm: bỏ ghi chú, Google trả lời lâu quá thì bỏ các lượt trước đó", () => {
  const lines = [
    { kind: "user", text: "Chiikawa là ai?" },
    { kind: "pet", text: "Là nhân vật của Nagano." },
    { kind: "note", text: "Mất mạng" },
    { kind: "user", text: "Cho xem ảnh" },
  ];
  assert.deepEqual(turnsOf(lines), [
    { from: "user", text: "Chiikawa là ai?" },
    { from: "pet", text: "Là nhân vật của Nagano." },
    { from: "user", text: "Cho xem ảnh" },
  ]);
  const restarted = [...lines, { kind: "restart", text: vi.chat.restart }];
  assert.deepEqual(turnsOf(restarted), []);
  assert.deepEqual(turnsOf([...restarted, { kind: "user", text: "Tỉ giá USD?" }, { kind: "pet", text: "25.000" }]), [
    { from: "user", text: "Tỉ giá USD?" },
    { from: "pet", text: "25.000" },
  ]);
});
