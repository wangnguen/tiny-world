/**
 * Emoji nào font emoji của Windows (Segoe UI Emoji) vẽ được. Ghi chú dùng font emoji có sẵn của máy, như tờ dán trên
 * màn hình (DirectWrite), nên bộ chọn emoji chỉ đưa ra emoji máy này vẽ được, không để ô vuông. Windows 10 dừng ở
 * khoảng Emoji 12, Windows 11 có thêm bản mới; dò mỗi phiên bản bằng vài emoji mẫu vẽ lên canvas.
 */

type Versions = Record<string, string[]>;

const FONT_SIZE = 32;
/** Phiên bản cũ thì Windows 10 nào cũng có, khỏi dò. */
const ALWAYS = new Set(["0", "0.6", "0.7", "1", "2", "3", "4", "5"]);
/** Mã tông da: emoji mẫu bỏ các mã này để chỉ dò hình gốc. */
const SKIN = /-1F3F[B-F]/;

export function emojiOf(hexcode: string): string {
  return String.fromCodePoint(...hexcode.split("-").map((hex) => Number.parseInt(hex, 16)));
}

/** `true` nếu `emoji` vẽ ra một hình màu, rộng như một emoji (không phải ô vuông hay hai emoji đứng cạnh nhau). */
function draws(context: CanvasRenderingContext2D, emoji: string, width: number): boolean {
  const size = FONT_SIZE * 3;
  context.clearRect(0, 0, size, size);
  context.fillText(emoji, 0, FONT_SIZE * 1.5);
  if (context.measureText(emoji).width > width * 1.4) return false;
  const pixels = context.getImageData(0, 0, size, size).data;
  for (let i = 0; i < pixels.length; i += 4) {
    const [r, g, b, a] = [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]];
    if (a > 128 && (Math.abs(r - g) > 40 || Math.abs(g - b) > 40 || Math.abs(r - b) > 40)) return true;
  }
  return false;
}

/**
 * Bảng mã emoji → vẽ được không, theo `versions` (`emojibase-data/versions/emoji.json`). `null` nếu không dò được (không
 * có canvas): khi đó coi như vẽ được hết.
 */
export function supportedEmoji(versions: Versions): ((hexcode: string) => boolean) | null {
  let context: CanvasRenderingContext2D | null = null;
  try {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = FONT_SIZE * 3;
    context = canvas.getContext("2d", { willReadFrequently: true });
  } catch {
    return null;
  }
  if (!context) return null;
  context.font = `${FONT_SIZE}px "Segoe UI Emoji"`;
  context.textBaseline = "middle";
  context.fillStyle = "#000";
  const width = context.measureText("😀").width;
  if (!width || !draws(context, "😀", width)) return null;

  const missing = new Set<string>();
  for (const [version, hexcodes] of Object.entries(versions)) {
    if (ALWAYS.has(version)) continue;
    // Hai emoji mẫu (không tông da) của phiên bản, ưu tiên mã 1F… (mặc định là hình màu; ký tự cũ như ♟ U+265F mặc định
    // là chữ đen trắng nên thêm FE0F): vẽ được cả hai mới tính là có.
    const plain = hexcodes.filter((hexcode) => !SKIN.test(hexcode));
    const samples = [...plain.filter((hexcode) => hexcode.startsWith("1F")), ...plain.filter((hexcode) => !hexcode.startsWith("1F"))]
      .slice(0, 2)
      .map((hexcode) => (hexcode.includes("-") ? emojiOf(hexcode) : `${emojiOf(hexcode)}️`));
    if (!samples.every((emoji) => draws(context, emoji, width))) missing.add(version);
  }
  if (!missing.size) return () => true;
  const blocked = new Set<string>();
  for (const version of missing) for (const hexcode of versions[version] ?? []) blocked.add(hexcode);
  return (hexcode) => !blocked.has(hexcode);
}
