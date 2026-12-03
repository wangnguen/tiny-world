// Vẽ frame cho cửa sổ Nhập pet: một frame của ảnh gốc (ô 192×208) và trạng thái đã dựng chạy động (khung 192).
import { useEffect, useRef } from "react";
import type { BuiltState, PetImage } from "@tinyworld/core";
import { imageData } from "./images";

// Mỗi ảnh chỉ đổi thành ImageBitmap một lần; ảnh từ worker là object mới mỗi lần dựng nên không giữ mãi.
const bitmaps = new WeakMap<PetImage, Promise<ImageBitmap>>();

function bitmapOf(image: PetImage): Promise<ImageBitmap> {
  let bitmap = bitmaps.get(image);
  if (!bitmap) {
    bitmap = createImageBitmap(imageData(image));
    bitmaps.set(image, bitmap);
  }
  return bitmap;
}

/** Đặt cỡ thật của canvas theo cỡ CSS và độ phân giải màn hình; trả về context đã đổi sang đơn vị CSS. */
function prepare(canvas: HTMLCanvasElement, width: number, height: number): CanvasRenderingContext2D | null {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(width * dpr);
  canvas.height = Math.round(height * dpr);
  canvas.style.width = `${width}px`;
  canvas.style.height = `${height}px`;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  return ctx;
}

function drawImage(
  ctx: CanvasRenderingContext2D,
  bitmap: ImageBitmap,
  width: number,
  height: number,
  flip: boolean,
): void {
  ctx.clearRect(0, 0, width, height);
  ctx.save();
  if (flip) {
    ctx.translate(width, 0);
    ctx.scale(-1, 1);
  }
  ctx.drawImage(bitmap, 0, 0, width, height);
  ctx.restore();
}

/** Một frame, thu về rộng `width` (giữ tỉ lệ); `flip` lật ngang. */
export function Frame({ image, width, flip = false }: { image: PetImage; width: number; flip?: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const height = Math.round((image.height * width) / image.width);

  useEffect(() => {
    let cancelled = false;
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = prepare(canvas, width, height);
    bitmapOf(image)
      .then((bitmap) => {
        if (!cancelled && ctx) drawImage(ctx, bitmap, width, height, flip);
      })
      .catch((error) => console.warn("Không vẽ được frame:", error));
    return () => {
      cancelled = true;
    };
  }, [image, width, height, flip]);

  return <canvas ref={ref} aria-hidden="true" />;
}

/**
 * Trạng thái đã dựng chạy theo fps của nó, cỡ `size` (khung 192 thu lại). Trạng thái chạy một lần (bị bấm, chạm đất,
 * nhảy) cũng lặp lại để xem, có nghỉ một nhịp giữa hai lượt.
 */
export function StatePreview({ state, size }: { state: BuiltState; size: number }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = prepare(canvas, size, size);
    if (!ctx) return;
    let cancelled = false;
    let timer = 0;
    Promise.all(state.frames.map(bitmapOf))
      .then((frames) => {
        if (cancelled || frames.length === 0) return;
        let index = 0;
        const step = 1000 / Math.max(1, state.fps);
        const tick = () => {
          if (cancelled) return;
          drawImage(ctx, frames[index], size, size, false);
          const last = index === frames.length - 1;
          index = (index + 1) % frames.length;
          // Chạy một lần thì nghỉ ở frame cuối trước khi lặp lại; một frame thì khỏi hẹn giờ.
          if (frames.length > 1) timer = window.setTimeout(tick, last && !state.loop ? Math.max(step, 600) : step);
        };
        tick();
      })
      .catch((error) => console.warn(`Không vẽ được ${state.name}:`, error));
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [state, size]);

  return <canvas ref={ref} aria-hidden="true" />;
}
