// Ảnh cho cửa sổ Nhập pet: giải mã sheet thành RGBA (`PetImage` của packages/core), mã hoá atlas WebP, base64.
import type { PetImage } from "@tinyworld/core";

/** Giải mã ảnh (WebP, PNG...) thành điểm ảnh RGBA chưa nhân alpha. Chạy được cả trong Web Worker. */
export async function decodeImage(bytes: Uint8Array<ArrayBuffer>): Promise<PetImage> {
  const bitmap = await createImageBitmap(new Blob([bytes]), {
    colorSpaceConversion: "none",
    premultiplyAlpha: "none",
  });
  try {
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) throw new Error("Không tạo được canvas.");
    ctx.drawImage(bitmap, 0, 0);
    const { data } = ctx.getImageData(0, 0, bitmap.width, bitmap.height);
    return { width: bitmap.width, height: bitmap.height, pixels: new Uint8Array(data.buffer) };
  } finally {
    bitmap.close();
  }
}

export function imageData(image: PetImage): ImageData {
  const pixels = new Uint8ClampedArray(image.width * image.height * 4);
  pixels.set(image.pixels);
  return new ImageData(pixels, image.width, image.height);
}

/** Mã hoá ảnh thành `type` ("image/webp" chất lượng 0,92 như atlas của script, hay "image/png"). */
export async function encodeImage(image: PetImage, type: "image/webp" | "image/png"): Promise<Uint8Array<ArrayBuffer>> {
  const canvas = new OffscreenCanvas(image.width, image.height);
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Không tạo được canvas.");
  ctx.putImageData(imageData(image), 0, 0);
  const blob = await canvas.convertToBlob({ type, quality: 0.92 });
  // Trình duyệt không mã hoá được kiểu đó thì trả PNG.
  if (blob.type !== type) throw new Error(`Không mã hoá được ${type}.`);
  return new Uint8Array(await blob.arrayBuffer());
}

/** Đuôi file theo mấy byte đầu: WebP hay PNG; loại khác thì `null`. */
export function imageExt(bytes: Uint8Array): "webp" | "png" | null {
  const ascii = (from: number, to: number) => String.fromCharCode(...bytes.subarray(from, to));
  if (bytes.length > 12 && ascii(0, 4) === "RIFF" && ascii(8, 12) === "WEBP") return "webp";
  if (bytes.length > 8 && bytes[0] === 0x89 && ascii(1, 4) === "PNG") return "png";
  return null;
}

export function toBase64(bytes: Uint8Array): string {
  let text = "";
  // Từng đoạn, để `String.fromCharCode(...)` không vượt giới hạn số tham số.
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(text);
}

export function fromBase64(data: string): Uint8Array<ArrayBuffer> {
  const text = atob(data);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return bytes;
}
