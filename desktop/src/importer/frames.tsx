// Vẽ frame cho cửa sổ Nhập pet: một frame của ảnh gốc (ô 192×208), trạng thái đã dựng chạy động (khung 192) và pet
// đi qua lại như trên màn hình.
import { useEffect, useRef } from "react";
import { PET_BASELINE, PET_FRAME, solidBounds, type BuiltState, type PetFacing, type PetImage } from "@tinyworld/core";
import { imageData } from "./images";

/** Độ đặc tối thiểu overlay coi là có hình (`ALPHA_THRESHOLD` trong native/src/sprites.rs): tay chạm tường ở đó. */
const WALL_ALPHA = 32;

/** Tốc độ đi của pet trên màn hình, px/s ở cỡ 100% (`WALK_SPEED` trong native/src/sim/tuning.rs). */
const WALK_SPEED = 30;
/** Pet đi chừng này giây, đứng lại chừng này giây rồi quay đầu. */
const STROLL_WALK_S = 4;
const STROLL_REST_S = 1.5;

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
  backdrop?: (ctx: CanvasRenderingContext2D) => void,
): void {
  ctx.clearRect(0, 0, width, height);
  backdrop?.(ctx);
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
 * Tường ở phía `side` của frame leo, đúng chỗ overlay áp tường (`climb_reach` trong sprites.rs): mép xa nhất của các
 * frame về phía đó. Tay giơ phía bên kia thì thấy ngay thân chạm tường còn tay vẫy ra ngoài.
 */
function wallOf(frames: PetImage[], side: PetFacing, size: number): (ctx: CanvasRenderingContext2D) => void {
  const boxes = frames.flatMap((frame) => solidBounds(frame, WALL_ALPHA) ?? []);
  const edge = side === "right" ? Math.max(...boxes.map((b) => b.right + 1)) : Math.min(...boxes.map((b) => b.left));
  const x = (edge * size) / PET_FRAME;
  const ground = ((PET_BASELINE + 1) * size) / PET_FRAME;
  return (ctx) => {
    ctx.fillStyle = "rgba(141, 163, 212, 0.14)";
    if (side === "right") ctx.fillRect(x, 0, size - x, ground);
    else ctx.fillRect(0, 0, x, ground);
    ctx.fillStyle = "rgba(156, 192, 255, 0.75)";
    ctx.fillRect(side === "right" ? x : x - 1, 0, 1, ground);
  };
}

/**
 * Trạng thái đã dựng chạy theo fps của nó, cỡ `size` (khung 192 thu lại). Trạng thái chạy một lần (bị bấm, chạm đất,
 * nhảy) cũng lặp lại để xem, có nghỉ một nhịp giữa hai lượt. `wall`: vẽ tường ở phía đó (trạng thái leo).
 */
export function StatePreview({ state, size, wall }: { state: BuiltState; size: number; wall?: PetFacing }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = prepare(canvas, size, size);
    if (!ctx) return;
    let cancelled = false;
    let timer = 0;
    const backdrop = wall && state.frames.length ? wallOf(state.frames, wall, size) : undefined;
    Promise.all(state.frames.map(bitmapOf))
      .then((frames) => {
        if (cancelled || frames.length === 0) return;
        let index = 0;
        const step = 1000 / Math.max(1, state.fps);
        const tick = () => {
          if (cancelled) return;
          drawImage(ctx, frames[index], size, size, false, backdrop);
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
  }, [state, size, wall]);

  return <canvas ref={ref} aria-hidden="true" />;
}

/**
 * Pet đi qua lại trong dải rộng `width`, cao `size` (khung 192 thu lại, đúng cỡ trên màn hình): đi sang phải, đứng lại,
 * quay đầu đi sang trái, đứng lại. Frame lật theo `facing` như overlay (`view.rs`), nên khai sai hướng nhân vật nhìn
 * trong ảnh gốc thì thấy ngay pet đi lùi; đứng lại mà quay ngược cũng thấy.
 */
export function StrollPreview({
  walk,
  idle,
  facing,
  width,
  size,
}: {
  walk: BuiltState;
  idle: BuiltState;
  facing: PetFacing;
  width: number;
  size: number;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  // Dựng lại (đổi frame, đổi hướng) thì đi tiếp từ chỗ cũ, không chạy lại từ đầu.
  const start = useRef(performance.now());

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = prepare(canvas, width, size);
    if (!ctx) return;
    let cancelled = false;
    let request = 0;
    Promise.all([Promise.all(walk.frames.map(bitmapOf)), Promise.all(idle.frames.map(bitmapOf))])
      .then(([walking, standing]) => {
        if (cancelled || walking.length === 0 || standing.length === 0) return;
        const leg = Math.min(WALK_SPEED * STROLL_WALK_S, width - size);
        const walkTime = leg / WALK_SPEED;
        const half = walkTime + STROLL_REST_S;
        const from = (width - leg) / 2;
        const draw = (now: number) => {
          if (cancelled) return;
          const t = ((now - start.current) / 1000) % (half * 2);
          const dir = t < half ? 1 : -1;
          const local = t % half;
          const moving = local < walkTime;
          const travelled = Math.min(local, walkTime) * WALK_SPEED;
          // Điểm chân ở giữa khung (anchor x = 96/192).
          const foot = dir > 0 ? from + travelled : from + leg - travelled;
          const frames = moving ? walking : standing;
          const fps = moving ? walk.fps : idle.fps;
          const bitmap = frames[Math.floor((moving ? local : local - walkTime) * fps) % frames.length];
          const flip = dir > 0 !== (facing === "right");
          ctx.clearRect(0, 0, width, size);
          ctx.save();
          ctx.translate(Math.round(foot - size / 2) + (flip ? size : 0), 0);
          if (flip) ctx.scale(-1, 1);
          ctx.drawImage(bitmap, 0, 0, size, size);
          ctx.restore();
          request = requestAnimationFrame(draw);
        };
        request = requestAnimationFrame(draw);
      })
      .catch((error) => console.warn("Không vẽ được pet đi thử:", error));
    return () => {
      cancelled = true;
      cancelAnimationFrame(request);
    };
  }, [walk, idle, facing, width, size]);

  return <canvas ref={ref} aria-hidden="true" />;
}
