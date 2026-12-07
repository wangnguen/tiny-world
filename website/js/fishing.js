// Demo góc câu cá: pet ngồi câu trên tấm ván, bấm nút để đổi kiểu hồ, kiểu cần như Xem thử trong Cửa hàng. Ảnh ao,
// cần, phao là ảnh động vẽ bằng đúng code của overlay (scripts/render-ponds.mjs, /img/fishing/), cần chồng lên ao;
// pet là sprite của app ở dáng ngồi (`perch`) như lúc câu. Ngày đêm theo phút của đồng hồ như ao trong app
// (native/src/sim/fishing.rs, `pond_light`): ảnh ban đêm phủ lên ảnh ban ngày, đậm dần khi trời tối.
import { Sprite, preload } from "./sprite.js";

const BASE = "/img/fishing";
/** Pet 96 CSS px như cỡ mặc định trong app, trong cảnh rộng đúng cỡ ảnh (1 px ảnh = 1 px overlay ở 100%). */
const PET_SCALE = 0.5;
/** Cảnh phóng to tối đa chừng này lần. */
const MAX_ZOOM = 2;
/** Chừa hai bên cảnh, và dải cỏ dưới cảnh (CSS px, khớp `.fish-demo__scene`). */
const MARGIN = 16;
const GROUND = 42;
/** Độ sáng dưới mức này là đêm (`NIGHT_LIGHT` của app). */
const NIGHT_LIGHT = 0.3;

/** Độ sáng của ao lúc phút `minute` của giờ: 10–25 ngày tối dần, 40–50 ngày, còn lại là đêm. */
export function pondLight(minute) {
  const m = ((minute % 60) + 60) % 60;
  if (m >= 10 && m < 25) return 1 - (m - 10) / 15;
  if (m >= 40 && m < 50) return 1;
  return 0;
}

export class FishingDemo {
  /** `version`: "?v=..." gắn vào link ảnh (mã phiên bản của bộ ảnh câu cá), rỗng nếu không có. */
  constructor(root, def, info, text = {}, version = "") {
    this.info = info;
    this.text = text;
    this.version = version;
    this.stage = root.querySelector("[data-fish-stage]");
    this.scene = root.querySelector("[data-fish-scene]");
    this.layers = {
      pond: root.querySelector("[data-fish-pond]"),
      pondNight: root.querySelector("[data-fish-pond-night]"),
      rod: root.querySelector("[data-fish-rod]"),
      rodNight: root.querySelector("[data-fish-rod-night]"),
    };
    this.lightNow = document.querySelector("[data-light-now]");
    this.scene.style.width = `${info.width}px`;
    this.scene.style.height = `${info.height}px`;
    this.chips = {
      pond: [...document.querySelectorAll("[data-pond-chips] [data-pond]")],
      rod: [...document.querySelectorAll("[data-rod-chips] [data-rod]")],
      light: [...document.querySelectorAll("[data-light-chips] [data-light]")],
    };
    for (const [kind, chips] of Object.entries(this.chips)) {
      for (const chip of chips) chip.addEventListener("click", () => this.pick(kind, chip.dataset[kind]));
    }
    this.visible = false;
    this.running = false;
    this.lightMode = "auto";
    this.pick("pond", info.ponds[0]);
    this.pick("rod", info.rods[0]);
    this.setPet(def);
    this.shade();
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

  /** Chọn kiểu hồ (`kind` "pond"), kiểu cần ("rod") hay ngày đêm ("light": auto, day, night). */
  pick(kind, id) {
    if (kind === "light") this.lightMode = id;
    else this[`${kind}Id`] = id;
    for (const chip of this.chips[kind]) chip.setAttribute("aria-pressed", String(chip.dataset[kind] === id));
    if (kind === "light") this.shade();
    else if (this.loaded) this.load();
  }

  /** Độ sáng lúc này: theo đồng hồ, hay ép ngày, đêm. */
  get light() {
    if (this.lightMode === "day") return 1;
    if (this.lightMode === "night") return 0;
    const now = new Date();
    return pondLight(now.getMinutes() + now.getSeconds() / 60);
  }

  load() {
    this.loaded = true;
    const nightRod = (this.info.nightRods ?? []).includes(this.rodId);
    const set = (layer, src) => {
      if (layer.dataset.src === src) return;
      layer.dataset.src = src;
      layer.src = src;
    };
    const url = (name) => `${BASE}/${name}.webp${this.version}`;
    set(this.layers.pond, url(`pond-${this.pondId}`));
    set(this.layers.pondNight, url(`pond-${this.pondId}-night`));
    set(this.layers.rod, url(`rod-${this.rodId}`));
    // Cần ban đêm trông như ban ngày thì không cần lớp đêm.
    if (nightRod) set(this.layers.rodNight, url(`rod-${this.rodId}-night`));
    else {
      this.layers.rodNight.removeAttribute("src");
      delete this.layers.rodNight.dataset.src;
    }
  }

  /** Tô trời, sao, lớp ảnh đêm theo độ sáng; ghi ao đang ngày, tối dần hay đêm. */
  shade() {
    const light = this.light;
    const dark = 1 - light;
    this.stage.style.setProperty("--light", light.toFixed(3));
    this.layers.pondNight.style.opacity = dark.toFixed(3);
    this.layers.rodNight.style.opacity = light < NIGHT_LIGHT ? "1" : "0";
    const state = light >= 1 ? "Day" : light > 0 ? "Dusk" : "Night";
    if (this.lightNow) this.lightNow.textContent = this.text[`lightNow${state}`] ?? "";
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
    // Trời đổi chậm: tô lại mỗi giây là đủ.
    if (!(now - (this.shaded ?? -1e9) < 1000)) {
      this.shaded = now;
      this.shade();
    }
    requestAnimationFrame((t) => this.frame(t));
  }
}
