// Demo góc câu cá: pet ngồi câu trên tấm ván, bấm nút để đổi kiểu hồ, kiểu cần như Xem thử trong Cửa hàng. Ảnh ao,
// cần, phao là ảnh động vẽ bằng đúng code của overlay (scripts/render-ponds.mjs, /img/fishing/), cần chồng lên ao;
// pet là sprite của app ở dáng ngồi (`perch`) như lúc câu.
import { Sprite, preload } from "./sprite.js";

const BASE = "/img/fishing";
/** Pet 96 CSS px như cỡ mặc định trong app, trong cảnh rộng đúng cỡ ảnh (1 px ảnh = 1 px overlay ở 100%). */
const PET_SCALE = 0.5;
/** Cảnh phóng to tối đa chừng này lần (ảnh pixel, phóng nguyên lần cho nét). */
const MAX_ZOOM = 2;
/** Chừa hai bên cảnh, và dải cỏ dưới cảnh (CSS px, khớp `.fish-demo__scene`). */
const MARGIN = 16;
const GROUND = 42;

export class FishingDemo {
  constructor(root, def, info) {
    this.info = info;
    this.stage = root.querySelector("[data-fish-stage]");
    this.scene = root.querySelector("[data-fish-scene]");
    this.pond = root.querySelector("[data-fish-pond]");
    this.rod = root.querySelector("[data-fish-rod]");
    this.scene.style.width = `${info.width}px`;
    this.scene.style.height = `${info.height}px`;
    this.chips = {
      pond: [...document.querySelectorAll("[data-pond-chips] [data-pond]")],
      rod: [...document.querySelectorAll("[data-rod-chips] [data-rod]")],
    };
    for (const [kind, chips] of Object.entries(this.chips)) {
      for (const chip of chips) chip.addEventListener("click", () => this.pick(kind, chip.dataset[kind]));
    }
    this.visible = false;
    this.running = false;
    this.pick("pond", info.ponds[0]);
    this.pick("rod", info.rods[0]);
    this.setPet(def);
    new ResizeObserver(() => this.fit()).observe(this.stage);
    // Ảnh động chỉ tải khi sắp cuộn tới.
    new IntersectionObserver(
      ([entry]) => {
        this.visible = entry.isIntersecting;
        if (this.visible) {
          this.load();
          this.run();
        }
      },
      { rootMargin: "300px 0px" },
    ).observe(this.stage);
  }

  /** Chọn kiểu hồ (`kind` "pond") hay kiểu cần ("rod"). */
  pick(kind, id) {
    this[`${kind}Id`] = id;
    for (const chip of this.chips[kind]) chip.setAttribute("aria-pressed", String(chip.dataset[kind] === id));
    if (this.loaded) this.load();
  }

  load() {
    this.loaded = true;
    const src = (kind, id) => `${BASE}/${kind}-${id}.webp`;
    if (this.pond.dataset.id !== this.pondId) {
      this.pond.dataset.id = this.pondId;
      this.pond.src = src("pond", this.pondId);
    }
    if (this.rod.dataset.id !== this.rodId) {
      this.rod.dataset.id = this.rodId;
      this.rod.src = src("rod", this.rodId);
    }
  }

  /** Đổi con ngồi câu (bấm một nhân vật trong bảng). */
  setPet(def) {
    preload(def);
    this.sprite?.el.remove();
    this.sprite = new Sprite(def, PET_SCALE, "demo-pet");
    this.scene.append(this.sprite.el);
    this.sprite.play("perch", performance.now());
    this.sprite.update(performance.now());
    // Chân ở chỗ ngồi trên tấm ván, quay mặt ra ao.
    this.sprite.place(this.info.spot, this.info.floor, 1);
    this.run();
  }

  /** Phóng cảnh to nhất vừa khung (tối đa `MAX_ZOOM` lần), đáy cảnh chạm dải cỏ. */
  fit() {
    const room = Math.min((this.stage.clientWidth - MARGIN * 2) / this.info.width, (this.stage.clientHeight - GROUND - 8) / this.info.height);
    this.scene.style.setProperty("--zoom", String(Math.min(MAX_ZOOM, room)));
  }

  run() {
    if (this.running || !this.visible || !this.sprite) return;
    this.running = true;
    requestAnimationFrame((t) => this.frame(t));
  }

  frame(now) {
    if (!this.visible) {
      this.running = false;
      return;
    }
    this.sprite.update(now);
    requestAnimationFrame((t) => this.frame(t));
  }
}
