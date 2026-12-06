//! Vẽ góc câu cá (`sim::fishing::Session`): tấm ván chỗ pet ngồi, ao có bờ đất và cỏ, mặt nước gợn, bóng cá bơi, cần
//! câu cắm ở bờ, dây, phao nhấp nhô (cá rỉa thì giật, cá cắn thì chìm), cá bay lên bờ lúc câu được, nước bắn lúc xổng.
//! Ao có đột biến (`sim::mutation`) thì nước đổi màu và có thêm hiệu ứng: sương tím, cầu vồng, sao băng, cực quang,
//! bong bóng, mưa vàng. Một lớp vẽ nằm dưới các pet, chỉ vẽ lúc đang câu; cả lớp hiện dần, mờ dần theo `Session::fade`.

use crate::gfx::{scale, Canvas, Color, Gfx, Layer};
use crate::sim::fishing::{self, Phase, Session, CAST_TIME, POND_DEPTH, REEL_TIME, SHOW_TIME, TABLE};
use crate::sim::mutation::Mutation;
use anyhow::Result;
use std::collections::BTreeMap;
use std::f32::consts::PI;
use windows::Win32::Graphics::Direct2D::ID2D1Brush;

/// Lớp vẽ phủ từ chừng này px bên trái chỗ ngồi tới quá bờ phải ao, từ chừng này px trên mặt đất (ngọn cần, cá bay).
const LEFT: f64 = 38.0;
const RIGHT: f64 = 22.0;
const ABOVE: f64 = 150.0;
/// Cần câu: gốc cắm ở bờ trái ao, ngọn chìa ra trên mặt nước.
const ROD_REACH: f32 = 60.0;
const ROD_HEIGHT: f32 = 100.0;
/// Mỗi ô của hình cá to chừng này px, cá to quá thì thu nhỏ cho vừa `FISH_MAX` px.
const FISH_CELL: f32 = 2.0;
const FISH_MAX: f32 = 60.0;
/// Cá văng từ đầu dây lên bờ trong chừng này giây, vồng lên chừng này px.
const FLIGHT: f32 = 0.5;
const ARC: f32 = 26.0;
/// Đầu dây (phao) lúc giật xong treo dưới ngọn cần chừng này px.
const HANG: f32 = 14.0;

/// Kiểu ao: bờ đất có sen, sậy; hay hồ viền đá cuội có rêu, đèn đá.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Lotus,
    Stone,
}

pub struct Pond {
    layer: Layer,
    shown: bool,
    pub style: Style,
    /// Xem thử: ép ngày (`false`) hay đêm (`true`).
    pub force_night: Option<bool>,
}

impl Pond {
    pub fn new(mut layer: Layer) -> Result<Self> {
        layer.set_visible(false)?;
        Ok(Self { layer, shown: false, style: Style::default(), force_night: None })
    }

    /// Vẽ lại theo buổi câu `session` (`None`: ẩn). `now`: giây, cho sóng nước, lấp lánh; `night`: nước tối hơn;
    /// `mutation`: đột biến đang có ở ao.
    pub fn update(
        &mut self,
        gfx: &Gfx,
        session: Option<&Session>,
        now: f64,
        night: bool,
        mutation: Option<Mutation>,
        px: f64,
    ) -> Result<()> {
        let night = self.force_night.unwrap_or(night);
        let Some(s) = session else {
            if self.shown {
                self.shown = false;
                self.layer.set_visible(false)?;
            }
            return Ok(());
        };
        let x0 = s.spot - LEFT;
        let y0 = s.pond.floor - ABOVE;
        let width = s.pond.right + RIGHT - x0;
        let (w, h) = ((width * px).ceil() as u32, (ABOVE * px).ceil() as u32);
        self.layer.resize(gfx, w, h)?;
        self.layer.move_to((x0 * px).round() as f32, (y0 * px).round() as f32)?;
        self.layer.set_opacity(s.fade as f32)?;
        if !self.shown {
            self.shown = true;
            self.layer.set_visible(true)?;
        }
        self.layer.draw(|canvas| {
            canvas.transform(&scale(px as f32, px as f32));
            Scene { canvas, s, x0, y0, now: now as f32, night, mutation, style: self.style }.draw()
        })
    }
}

struct Scene<'a> {
    canvas: &'a Canvas,
    s: &'a Session,
    x0: f64,
    y0: f64,
    now: f32,
    night: bool,
    mutation: Option<Mutation>,
    style: Style,
}

/// Đáy ao bo tròn: hàng thứ `k` tính từ đáy lên thụt vào chừng này px mỗi bên.
const ROUND: [f32; 5] = [9.0, 5.0, 3.0, 2.0, 1.0];

fn inset(rows_from_bottom: f32) -> f32 {
    ROUND.get(rows_from_bottom as usize).copied().unwrap_or(0.0)
}

fn mix(a: u32, b: u32, k: f32) -> u32 {
    let ch = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        ((x + (y - x) * k).round() as u32) << shift
    };
    ch(16) | ch(8) | ch(0)
}

impl Scene<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, hex: u32, alpha: f32) -> Result<()> {
        if w > 0.0 && h > 0.0 {
            self.canvas.fill_rect(x, y, w, h, &self.solid(hex, alpha)?);
        }
        Ok(())
    }

    fn x(&self, x: f64) -> f32 {
        (x - self.x0) as f32
    }

    fn y(&self, y: f64) -> f32 {
        (y - self.y0) as f32
    }

    fn solid(&self, hex: u32, alpha: f32) -> Result<ID2D1Brush> {
        Ok(self.canvas.brush(Color::hex(hex, alpha))?.into())
    }

    /// Màu mặt nước, đáy ao: theo ngày đêm; đột biến có màu riêng.
    fn water_colors(&self) -> (u32, u32) {
        match self.mutation {
            Some(Mutation::Mist) => (0x9a8cc4, 0x4c3d78),
            Some(Mutation::Aurora) => (0x4fa89a, 0x18404c),
            Some(Mutation::Gold) => (0xa8b88a, 0x5e6a44),
            Some(Mutation::Meteor) => (0x34507a, 0x141e3a),
            Some(Mutation::Bubbles) => (0x78c0d8, 0x356e8c),
            _ if self.night => (0x3f7a92, 0x16304e),
            _ => (0x72d4dc, 0x2a6c9c),
        }
    }

    fn glint_color(&self) -> u32 {
        match self.mutation {
            Some(Mutation::Gold) => 0xffe27a,
            Some(Mutation::Mist) => 0xe0d4ff,
            Some(Mutation::Aurora) => 0xa8ffe0,
            _ if self.night => 0x8fb4c8,
            _ => 0xc4e3ec,
        }
    }

    /// Hiệu ứng trên trời của ao, vẽ trước cả tấm ván: cầu vồng, cực quang, sao băng.
    fn sky_effect(&self) -> Result<()> {
        let c = self.canvas;
        let p = self.s.pond;
        let (left, right, top) = (self.x(p.left), self.x(p.right), self.y(p.top));
        let t = self.now;
        match self.mutation {
            Some(Mutation::Rainbow) => {
                // Sáu dải màu cong qua ao, chân cầu vồng chìm dưới mặt nước.
                let (cx, rx) = ((left + right) / 2.0, (right - left) / 2.0 + 4.0);
                c.push_clip(0.0, 0.0, right + RIGHT as f32, top);
                for (i, hex) in [0xff6b6b, 0xffa94d, 0xffe066, 0x69db7c, 0x4dabf7, 0x9775fa].into_iter().enumerate() {
                    let r = rx - i as f32 * 2.0;
                    c.stroke_ellipse(cx, top + 2.0, r, r * 0.85, &self.solid(hex, 0.5)?, 2.0);
                }
                c.pop_clip();
            }
            Some(Mutation::Aurora) => {
                // Hai dải sáng xanh, tím uốn lượn, chậm rãi đổi dáng.
                for (k, (hex, base, alpha)) in [(0x63e6be, 16.0, 0.28), (0xb197fc, 30.0, 0.22)].into_iter().enumerate() {
                    let brush = self.solid(hex, alpha)?;
                    let mut x = left - 12.0;
                    while x < right + 6.0 {
                        let wave = (x * 0.06 + t * 0.8 + k as f32 * 1.7).sin() * 6.0;
                        let h = 10.0 + (x * 0.11 - t * 0.5).sin().abs() * 10.0;
                        c.fill_rect(x, base + wave, 2.0, h, &brush);
                        x += 2.0;
                    }
                }
            }
            Some(Mutation::Meteor) => {
                // Sao nhỏ lấp lánh, ba vệt sao băng thay nhau vụt qua.
                for (i, (sx, sy)) in [(0.1, 8.0), (0.35, 22.0), (0.55, 4.0), (0.8, 16.0), (0.95, 30.0)].into_iter().enumerate() {
                    let k = (t * 2.0 + i as f32 * 1.3).sin() * 0.5 + 0.5;
                    let star = self.canvas.brush(Color::rgba(255, 248, 220, f64::from(0.35 + 0.5 * k)))?;
                    c.fill_rect(left + (right - left) * sx, sy, 1.0, 1.0, &star);
                }
                for i in 0..3 {
                    let k = ((t + i as f32 * 0.9) % 2.7) / 0.7;
                    if k > 1.0 {
                        continue;
                    }
                    let from = (left + (right - left) * (0.45 + 0.25 * i as f32), 4.0 + i as f32 * 7.0);
                    let head = (from.0 - 48.0 * k, from.1 + 34.0 * k);
                    let fade = f64::from(1.0 - k);
                    let trail = self.canvas.brush(Color::rgba(255, 240, 200, 0.8 * fade))?;
                    let bright = self.canvas.brush(Color::rgba(255, 255, 240, fade))?;
                    c.line((head.0 + 22.0, head.1 - 16.0), head, &trail, 1.6);
                    c.fill_circle(head.0, head.1, 1.6, &bright);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Hiệu ứng trên mặt ao, vẽ đè lên nước và bóng cá: sương tím trôi, bong bóng nổi lên, mưa vàng.
    fn water_effect(&self) -> Result<()> {
        let c = self.canvas;
        let p = self.s.pond;
        let (left, right, top) = (self.x(p.left), self.x(p.right), self.y(p.top));
        let width = right - left;
        let t = self.now;
        match self.mutation {
            Some(Mutation::Mist) => {
                let puff = self.solid(0xd6c8ff, 0.28)?;
                for i in 0..7 {
                    let x = left - 24.0 + (t * 4.0 + i as f32 * 37.0) % (width + 48.0);
                    let y = top - 3.0 + (i % 3) as f32 * 3.0;
                    c.fill_ellipse(x, y, 14.0, 3.5, &puff);
                }
            }
            Some(Mutation::Bubbles) => {
                for i in 0..10 {
                    let k = (t * 0.35 + i as f32 * 0.137) % 1.0;
                    let x = left + 8.0 + (i * 53) as f32 % (width - 16.0) + (t * 2.0 + i as f32).sin() * 2.0;
                    let y = top + 8.0 - k * 72.0;
                    let r = 1.2 + (i % 3) as f32 * 0.6;
                    let ring = self.canvas.brush(Color::rgba(230, 248, 255, f64::from(0.85 * (1.0 - k))))?;
                    c.stroke_ellipse(x, y, r, r, &ring, 0.7);
                    c.fill_rect(x - r * 0.5, y - r * 0.5, 0.8, 0.8, &ring);
                }
            }
            Some(Mutation::Gold) => {
                // Hạt vàng rơi xuống ao, chạm nước thì loé lên.
                for i in 0..18 {
                    let k = (t * 0.6 + i as f32 * 0.057) % 1.0;
                    let x = left + (i * 29) as f32 % width;
                    let drop = self.canvas.brush(Color::rgba(255, 214, 90, 0.9))?;
                    c.fill_rect(x, k * (top - 2.0), 1.5, 3.0, &drop);
                    if k > 0.9 {
                        let flash = self.canvas.brush(Color::rgba(255, 240, 160, f64::from((1.0 - k) * 8.0)))?;
                        c.fill_rect(x - 1.5, top, 4.0, 1.0, &flash);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn draw(&self) -> Result<()> {
        self.sky_effect()?;
        self.basin()?;
        self.shadows()?;
        self.surface()?;
        self.dock()?;
        self.water_effect()?;
        let tip = self.rod()?;
        // Pet còn đang đi ra: cần cắm sẵn ở bờ, chưa thả dây.
        if self.s.phase != Phase::Travel {
            self.line_and_bobber(tip)?;
        }
        self.catch(tip)?;
        Ok(())
    }

    /// Sàn gỗ chỗ pet ngồi: ván có đinh, hai cọc chống, chìa ra một chút trên mép ao.
    fn dock(&self) -> Result<()> {
        let (left, right) = (self.x(self.s.spot) - 28.0, self.x(self.s.pond.left) + 3.0);
        let floor = self.y(self.s.pond.floor);
        let (wood, light, dark, nail) = match self.style {
            Style::Lotus => (0x9a6a3e, 0xc08a52, 0x6a4526, 0x3e2a18),
            Style::Stone => (0x8a6440, 0xb08458, 0x5c3f24, 0x3a2716),
        };
        self.rect(left, floor - 5.0, right - left, 5.0, wood, 1.0)?;
        self.rect(left, floor - 5.0, right - left, 1.0, light, 1.0)?;
        self.rect(left, floor - 1.0, right - left, 1.0, dark, 1.0)?;
        let mut x = left + 7.0;
        while x < right - 2.0 {
            self.rect(x, floor - 4.0, 1.0, 3.0, dark, 1.0)?;
            self.rect(x - 3.0, floor - 3.0, 1.0, 1.0, nail, 0.8)?;
            x += 8.0;
        }
        Ok(())
    }

    /// Bờ ao (đất có cỏ hay viền đá cuội) và lòng ao: nước sẫm dần xuống đáy, đáy cát có sỏi, rong lắc lư.
    fn basin(&self) -> Result<()> {
        let p = self.s.pond;
        let (left, right, top, floor) = (self.x(p.left), self.x(p.right), self.y(p.top), self.y(p.floor));
        let depth = floor - top;
        // Bờ: dày 5 px quanh lòng ao, theo đáy bo tròn, viền ngoài sẫm.
        let (bank, bank_dark, outline) = match self.style {
            Style::Lotus => (0x8a5e36, 0x6a4426, 0x3a2414),
            Style::Stone => (0x9a9a90, 0x76766e, 0x3c3c38),
        };
        let mut y = top - 3.0;
        while y < floor {
            let k = inset(floor - 1.0 - y);
            let (x0, x1) = (left - 6.0 + k, right + 6.0 - k);
            let tone = if y > floor - 4.0 { bank_dark } else { bank };
            self.rect(x0, y, x1 - x0, 1.0, if y >= floor - 1.0 { outline } else { tone }, 1.0)?;
            self.rect(x0, y, 1.0, 1.0, outline, 1.0)?;
            self.rect(x1 - 1.0, y, 1.0, 1.0, outline, 1.0)?;
            y += 1.0;
        }
        // Đất lốm đốm.
        for i in 0..12 {
            let side = if i % 2 == 0 { left - 4.0 } else { right + 2.0 };
            self.rect(side + (i % 3) as f32, top + 2.0 + (i * 5 % 20) as f32, 1.0, 1.0, bank_dark, 1.0)?;
        }
        // Nước, từng hàng một cho ra dải màu kiểu pixel.
        let (surface, deep) = self.water_colors();
        let sand_top = floor - 3.0;
        let mut y = top;
        while y < sand_top {
            let k = inset(floor - 1.0 - y);
            let t = ((y - top) / (sand_top - top)).clamp(0.0, 1.0);
            self.rect(left + k, y, right - left - 2.0 * k, 1.0, mix(surface, deep, t), 0.94)?;
            y += 1.0;
        }
        // Đáy cát, sỏi.
        let (sand, pebble) = (mix(0xd8c08a, deep, 0.35), mix(0x8a7a64, deep, 0.3));
        let mut y = sand_top;
        while y < floor {
            let k = inset(floor - 1.0 - y);
            self.rect(left + k, y, right - left - 2.0 * k, 1.0, sand, 0.95)?;
            y += 1.0;
        }
        for i in 0..9 {
            let x = left + 12.0 + (i * 23 % 97) as f32 * (right - left - 24.0) / 97.0;
            self.rect(x, sand_top + (i % 2) as f32, 2.0, 1.0, pebble, 0.9)?;
        }
        // Rong: vài cọng mọc từ đáy, ngọn lắc theo nước.
        let weed = mix(0x4f8f4a, deep, 0.25);
        for (i, h) in [(0.12, 9.0), (0.18, 6.0), (0.63, 11.0), (0.7, 7.0), (0.88, 8.0)].into_iter().enumerate() {
            let base = left + (right - left) * h.0;
            for j in 0..h.1 as i32 {
                let sway = ((self.now * 1.3 + i as f32 + j as f32 * 0.35).sin() * (j as f32 / h.1) * 2.0).round();
                self.rect(base + sway, sand_top - 1.0 - j as f32, 1.0, 1.0, weed, 0.85)?;
            }
        }
        // Tia sáng chéo mờ trong nước.
        let ray = self.solid(0xffffff, 0.05)?;
        for i in 0..4 {
            let x = left + 20.0 + i as f32 * (right - left) / 4.0 + (self.now * 0.7 + i as f32).sin() * 3.0;
            for j in 0..(depth - 6.0) as i32 {
                self.canvas.fill_rect(x + j as f32 * 0.5, top + 1.0 + j as f32, 3.0, 1.0, &ray);
            }
        }
        Ok(())
    }

    /// Mặt nước: một dải sáng gợn sóng, đốm lấp lánh chớp tắt; rồi cỏ, đá, sậy hai bên bờ.
    fn surface(&self) -> Result<()> {
        let p = self.s.pond;
        let (left, right, top) = (self.x(p.left), self.x(p.right), self.y(p.top));
        let glint = self.glint_color();
        let mut x = left;
        while x < right {
            let wave = ((x * 0.22 + self.now * 2.2).sin() + (x * 0.07 - self.now).sin() * 0.6).round().clamp(-1.0, 1.0);
            let alpha = if wave < 0.0 { 0.85 } else { 0.45 };
            self.rect(x, top + wave.max(0.0), 1.0, 1.0, glint, alpha)?;
            x += 1.0;
        }
        for i in 0..6 {
            let k = (self.now * 0.9 + i as f32 * 0.37) % 1.0;
            if k < 0.5 {
                let x = left + 8.0 + ((i * 41) % 100) as f32 * (right - left - 16.0) / 100.0;
                let y = top + 2.0 + (i % 3) as f32 * 2.0;
                self.rect(x, y, 1.0, 1.0, 0xffffff, 0.9 * (1.0 - k * 2.0))?;
            }
        }
        match self.style {
            Style::Lotus => self.lotus_banks(left, right, top),
            Style::Stone => self.stone_banks(left, right, top),
        }
    }

    /// Ao sen: gò cỏ hai bờ, bụi sậy bông nâu bên phải, lá sen nổi, một bông sen hồng.
    fn lotus_banks(&self, left: f32, right: f32, top: f32) -> Result<()> {
        let (grass, light, dark, outline) = (0x6fb04a, 0x9ad468, 0x4a8432, 0x2e5420);
        // Gò cỏ phủ lên viền đất hai bên, có viền sẫm.
        for (x0, x1) in [(left - 7.0, left + 3.0), (right - 3.0, right + 7.0)] {
            self.rect(x0, top - 5.0, x1 - x0, 4.0, outline, 1.0)?;
            self.rect(x0 + 1.0, top - 5.0, x1 - x0 - 2.0, 3.0, grass, 1.0)?;
            self.rect(x0 + 1.0, top - 5.0, x1 - x0 - 2.0, 1.0, light, 1.0)?;
            for (i, dx) in [1.0, 3.0, 6.0, 8.0].into_iter().enumerate() {
                let h = [3.0, 5.0, 2.0, 4.0][i];
                self.rect(x0 + dx, top - 5.0 - h, 1.0, h, if i % 2 == 0 { grass } else { dark }, 1.0)?;
            }
        }
        // Sậy: thân xanh, bông nâu, lắc nhẹ.
        for (i, (dx, h)) in [(-2.0, 22.0), (1.0, 30.0), (4.0, 18.0), (7.0, 26.0)].into_iter().enumerate() {
            let sway = ((self.now * 1.1 + i as f32 * 0.8).sin() * 1.2).round();
            let x = right + dx - 4.0;
            self.rect(x, top - 5.0 - h, 1.0, h, if i % 2 == 0 { grass } else { dark }, 1.0)?;
            self.rect(x - 1.0 + sway, top - 5.0 - h - 6.0, 3.0, 7.0, 0x7a4a2a, 1.0)?;
            self.rect(x + sway, top - 5.0 - h - 7.0, 1.0, 1.0, 0x9a6a40, 1.0)?;
            self.rect(x - 1.0 + sway, top - 5.0 - h - 6.0, 1.0, 7.0, 0x5a3218, 1.0)?;
        }
        // Lá sen nổi, nhấp nhô theo sóng: dẹt vì nhìn ngang, có khía.
        let pad = |cx: f32, w: f32| -> Result<f32> {
            let bob = ((self.now * 1.5 + cx * 0.1).sin() * 0.6).round();
            let y = top - 2.0 + bob;
            self.rect(cx - w / 2.0 + 1.0, y - 1.0, w - 2.0, 1.0, outline, 1.0)?;
            self.rect(cx - w / 2.0, y, w, 2.0, 0x5fa83e, 1.0)?;
            self.rect(cx - w / 2.0 + 2.0, y, w - 4.0, 1.0, 0x86c85a, 1.0)?;
            self.rect(cx - w / 2.0, y + 2.0, w, 1.0, 0x3a6a26, 1.0)?;
            self.rect(cx + w / 4.0, y - 1.0, 2.0, 2.0, 0x3a6a26, 1.0)?;
            Ok(y)
        };
        let big = left + (right - left) * 0.7;
        let y = pad(big, 22.0)?;
        pad(left + (right - left) * 0.86, 14.0)?;
        pad(left + (right - left) * 0.5, 10.0)?;
        // Bông sen hồng trên lá lớn: cánh ngoài đậm, cánh trong nhạt, nhuỵ vàng.
        let cx = big - 4.0;
        self.rect(cx - 4.0, y - 3.0, 9.0, 3.0, 0xd8608e, 1.0)?;
        self.rect(cx - 3.0, y - 3.0, 7.0, 2.0, 0xf08ab4, 1.0)?;
        self.rect(cx - 2.0, y - 6.0, 5.0, 3.0, 0xf8b4d0, 1.0)?;
        self.rect(cx - 1.0, y - 8.0, 3.0, 2.0, 0xffd6e6, 1.0)?;
        self.rect(cx, y - 9.0, 1.0, 1.0, 0xffffff, 1.0)?;
        self.rect(cx - 1.0, y - 4.0, 3.0, 1.0, 0xffd860, 1.0)?;
        Ok(())
    }

    /// Hồ đá: hàng đá cuội tròn dọc hai bờ, có rêu; đèn đá bên phải (đêm thì sáng).
    fn stone_banks(&self, left: f32, right: f32, top: f32) -> Result<()> {
        let stone = |x: f32, y: f32, w: f32, h: f32, tone: u32| -> Result<()> {
            let edge = 0x3c3c38;
            self.rect(x + 1.0, y - 1.0, w - 2.0, h + 2.0, edge, 1.0)?;
            self.rect(x, y, w, h, edge, 1.0)?;
            self.rect(x + 1.0, y, w - 2.0, h, tone, 1.0)?;
            self.rect(x + 2.0, y, w - 4.0, 1.0, mix(tone, 0xffffff, 0.35), 1.0)?;
            self.rect(x + 1.0, y + h - 1.0, w - 2.0, 1.0, mix(tone, 0x000000, 0.25), 1.0)?;
            Ok(())
        };
        for (x, y, w, h, tone) in [
            (left - 9.0, top - 7.0, 10.0, 7.0, 0xa8a89e),
            (left - 1.0, top - 4.0, 7.0, 5.0, 0x92928a),
            (right - 6.0, top - 4.0, 8.0, 5.0, 0x9a9a90),
            (right + 1.0, top - 7.0, 10.0, 7.0, 0xb4b4aa),
        ] {
            stone(x, y, w, h, tone)?;
        }
        // Rêu trên đá.
        for (x, y) in [(left - 7.0, top - 8.0), (left - 5.0, top - 8.0), (left - 4.0, top - 7.0), (right + 3.0, top - 8.0), (right + 5.0, top - 8.0)] {
            self.rect(x, y, 2.0, 1.0, 0x6f9a48, 1.0)?;
        }
        // Mấy viên sỏi nhỏ dưới đáy.
        let floor = self.y(self.s.pond.floor);
        for (x, w) in [(left + 30.0, 5.0), (left + 90.0, 4.0), (right - 50.0, 6.0)] {
            stone(x, floor - 7.0, w, 3.0, 0x7e7e76)?;
        }
        // Đèn đá: chân, thân, mái, ô đèn.
        let (lx, ly) = (right + 4.0, top - 8.0);
        let edge = 0x3c3c38;
        self.rect(lx - 1.0, ly - 5.0, 6.0, 5.0, edge, 1.0)?;
        self.rect(lx, ly - 5.0, 4.0, 5.0, 0x8a8a82, 1.0)?;
        self.rect(lx - 3.0, ly - 14.0, 10.0, 9.0, edge, 1.0)?;
        self.rect(lx - 2.0, ly - 13.0, 8.0, 8.0, 0x9a9a90, 1.0)?;
        self.rect(lx - 5.0, ly - 17.0, 14.0, 4.0, edge, 1.0)?;
        self.rect(lx - 4.0, ly - 17.0, 12.0, 3.0, 0x7a7a72, 1.0)?;
        self.rect(lx - 1.0, ly - 20.0, 6.0, 3.0, edge, 1.0)?;
        self.rect(lx, ly - 19.0, 4.0, 2.0, 0x8a8a82, 1.0)?;
        let glow = if self.night { 0xffd27a } else { 0x5a5a54 };
        self.rect(lx, ly - 11.0, 4.0, 4.0, glow, 1.0)?;
        if self.night {
            let k = (self.now * 2.0).sin() * 0.05 + 0.18;
            self.canvas.fill_circle(lx + 2.0, ly - 9.0, 10.0, &self.solid(0xffd27a, k)?);
        }
        Ok(())
    }

    /// Bóng cá: elip sẫm có đuôi, nằm ở độ sâu riêng; cá huyền thoại thì lấp lánh.
    fn shadows(&self) -> Result<()> {
        let c = self.canvas;
        let p = self.s.pond;
        let top = self.y(p.top);
        let room = POND_DEPTH as f32 - 6.0;
        for shadow in &self.s.shadows {
            // Con to (phải kéo co) bóng đậm hơn.
            let big = shadow.catch.big();
            let alpha = shadow.alpha as f32 * if big { 0.62 } else { 0.5 };
            if alpha <= 0.01 {
                continue;
            }
            let brush = self.canvas.brush(Color::rgba(16, 30, 42, f64::from(alpha)))?;
            let len = shadow.length as f32;
            let ry = (len * 0.17).max(1.5);
            let floor = self.y(p.floor);
            let y = (top + 3.0 + shadow.depth as f32 * room).clamp(top + ry + 1.0, (floor - ry - 1.0).max(top + ry + 1.0));
            let x = self.x(shadow.x);
            c.fill_ellipse(x, y, len * 0.4, ry, &brush);
            // Đuôi: cá đang vùng lúc kéo co thì quẫy mạnh.
            let thrash = shadow.swim == fishing::Swim::Hooked && self.s.fight.is_some_and(|f| f.thrashing(self.s.time));
            let flap = if thrash { (self.now * 28.0).sin() * ry } else { 0.0 };
            let tail = x - shadow.dir as f32 * len * 0.42;
            c.fill_ellipse(tail, y + flap, len * 0.12, ry * 1.1, &brush);
            if TABLE.fish[shadow.catch.species].tier == fishing::Tier::Legend {
                let k = ((self.now * 3.0 + x * 0.1).sin() * 0.5 + 0.5) * shadow.alpha as f32;
                let spark = self.canvas.brush(Color::rgba(255, 236, 170, f64::from(0.9 * k)))?;
                c.fill_rect(x - len * 0.2, y - ry - 1.0, 1.0, 1.0, &spark);
                c.fill_rect(x + len * 0.25, y + 1.0, 1.0, 1.0, &spark);
            }
        }
        Ok(())
    }

    /// Cần câu cắm ở bờ trái ao: cá cắn thì cong xuống, giật thì vút lên. Trả về ngọn cần.
    fn rod(&self) -> Result<(f32, f32)> {
        let c = self.canvas;
        let base = (self.x(self.s.pond.left) - 4.0, self.y(self.s.pond.floor) - 5.0);
        let (mut dx, mut dy) = (ROD_REACH, -ROD_HEIGHT);
        let t = self.s.time as f32;
        match self.s.phase {
            Phase::Bite => {
                let tug = 6.0 + (t * 18.0).sin() * 1.5;
                dx += 3.0;
                dy += tug;
            }
            Phase::Nibble { .. } => dy += ((t * 14.0).sin().max(0.0)) * 2.0,
            // Kéo co: cần cong hẳn xuống, cá vùng thì rung mạnh, mỗi lần bấm thì bật lên một cái.
            Phase::Fight => {
                let f = self.s.fight;
                let thrash = f.is_some_and(|f| f.thrashing(self.s.time));
                let tug = f.map_or(1.0, |f| (self.s.time - f.tug) as f32);
                dx += 6.0;
                dy += 14.0 + if thrash { (t * 30.0).sin() * 3.0 } else { (t * 6.0).sin() };
                if (0.0..0.15).contains(&tug) {
                    dy -= 6.0 * (1.0 - tug / 0.15);
                }
            }
            Phase::Reel { .. } => {
                let k = (t / REEL_TIME as f32).min(1.0);
                dx -= 10.0 * (k * PI).sin();
                dy -= 8.0 * (k * PI).sin();
            }
            _ => {}
        }
        let tip = (base.0 + dx, base.1 + dy);
        // Cán sẫm, phần cầm bọc lie, ngọn mảnh dần.
        let handle = (base.0 + dx * 0.16, base.1 + dy * 0.16);
        let mid = (base.0 + dx * 0.6, base.1 + dy * 0.6);
        c.line(base, handle, &self.solid(0xb08a5a, 1.0)?, 3.0);
        c.line(handle, mid, &self.solid(0x5e3f22, 1.0)?, 2.0);
        c.line(mid, tip, &self.solid(0x7a5532, 1.0)?, 1.2);
        // Giá cắm cần.
        c.fill_rect(base.0 - 1.5, base.1, 3.0, 5.0, &self.solid(0x4a3320, 1.0)?);
        Ok(tip)
    }

    fn line_and_bobber(&self, tip: (f32, f32)) -> Result<()> {
        let c = self.canvas;
        let top = self.y(self.s.pond.top);
        let bx = self.x(self.s.bobber);
        let t = self.s.time as f32;
        let line = self.canvas.brush(Color::rgba(236, 236, 230, 0.85))?;
        // Chỗ phao: đang bay ra khi quăng, nhấp nhô khi chờ, giật khi cá rỉa, chìm khi cá cắn, bay về ngọn khi giật.
        let (x, y, sunk) = match self.s.phase {
            Phase::Cast => {
                let k = (t / CAST_TIME as f32).min(1.0);
                let x = tip.0 + (bx - tip.0) * k;
                let y = tip.1 + (top - tip.1) * k - 30.0 * (k * PI).sin();
                (x, y, 0.0)
            }
            Phase::Reel { .. } | Phase::Show(_) | Phase::Miss => {
                let k = if matches!(self.s.phase, Phase::Reel { .. }) { (t / REEL_TIME as f32).min(1.0) } else { 1.0 };
                // Giật mạnh lúc đầu rồi chậm dần.
                let k = 1.0 - (1.0 - k) * (1.0 - k);
                (bx + (tip.0 - bx) * k, top + (tip.1 + HANG - top) * k, 0.0)
            }
            Phase::Bite => (bx, top + 1.0, 3.5 + (t * 16.0).sin()),
            Phase::Fight => (bx, top + 1.0, 4.0 + (t * 20.0).sin() * 0.8),
            Phase::Nibble { .. } => (bx, top, ((t * 14.0).sin().max(0.0)) * 2.2),
            _ => (bx, top, ((self.now * 2.0).sin() * 0.5 + 0.5) * 0.8),
        };
        c.line(tip, (x, y + sunk - 2.0), &line, 0.8);
        // Vòng sóng: lúc phao vừa rơi xuống, lúc cá cắn.
        let ring = |age: f32| -> Result<()> {
            let k = (age / 0.8).min(1.0);
            let brush = self.canvas.brush(Color::rgba(220, 240, 246, f64::from(0.7 * (1.0 - k))))?;
            c.stroke_ellipse(bx, top + 0.5, 2.0 + 9.0 * k, 1.0 + 2.0 * k, &brush, 0.8);
            Ok(())
        };
        match self.s.phase {
            Phase::Wait { .. } if t < 0.8 => ring(t)?,
            Phase::Bite => ring(t % 0.8)?,
            Phase::Fight => ring((t * 1.6) % 0.8)?,
            _ => {}
        }
        // Phao đỏ trắng; chìm thì chỉ thấy phần trên mặt nước.
        let (red, white, edge) = (self.solid(0xd2493a, 1.0)?, self.solid(0xf3efe6, 1.0)?, self.solid(0x3a2a24, 1.0)?);
        let cy = y + sunk;
        c.fill_circle(x, cy - 1.0, 2.9, &edge);
        c.fill_circle(x, cy - 1.0, 2.2, &white);
        c.push_clip(x - 3.0, cy - 4.0, 6.0, 3.0);
        c.fill_circle(x, cy - 1.0, 2.2, &red);
        c.pop_clip();
        if sunk > 0.5 {
            // Phần dưới mặt nước: phủ lại bằng màu nước cho thấy phao chìm.
            let (surface, deep) = self.water_colors();
            let water = c.linear((0.0, top), (0.0, self.y(self.s.pond.floor)), &[(0.0, Color::hex(surface, 0.85)), (1.0, Color::hex(deep, 0.85))])?;
            c.fill_rect(x - 3.5, top + 1.0, 7.0, cy + 3.0 - top, &water);
        }
        if self.s.phase == Phase::Fight {
            self.fight_marks(bx, top)?;
        }
        // Giật cần: nước bắn tung lên chỗ phao (được cá thì bắn mạnh hơn).
        if let (Phase::Reel { catch }, true) = (self.s.phase, t < 0.6) {
            let drop = self.canvas.brush(Color::rgba(200, 228, 238, f64::from(0.9 * (1.0 - t / 0.6))))?;
            let power = if catch.is_some() { 1.4 } else { 1.0 };
            for (vx, vy) in [(-18.0, -30.0), (-8.0, -46.0), (-2.0, -36.0), (6.0, -42.0), (13.0, -28.0), (20.0, -20.0)] {
                let (px, py) = (bx + vx * power * t, top + vy * power * t + 70.0 * t * t);
                c.fill_rect(px, py, 1.5, 1.5, &drop);
            }
            ring(t)?;
        }
        // Được cá: con cá treo ở đầu dây, giãy đành đạch, theo dây lên tới ngọn cần.
        if let Phase::Reel { catch: Some(catch) } = self.s.phase {
            let species = &TABLE.fish[catch.species];
            if let Some((cell, w, _)) = fish_cell(&species.rows) {
                let wiggle = ((t * 9.0) as i32) % 2 == 0;
                self.sprite(&species.rows, species.colors(catch.variant), (x - w / 2.0, y + 1.0), cell, wiggle, 1.0)?;
            }
        }
        Ok(())
    }

    /// Kéo co: cá vùng thì nước bắn tung quanh phao; trên phao là thanh sức của cá (xanh, vàng, đỏ dần khi đuối),
    /// cá đang vùng thì viền thanh nháy đỏ.
    fn fight_marks(&self, bx: f32, top: f32) -> Result<()> {
        let Some(f) = self.s.fight else {
            return Ok(());
        };
        let c = self.canvas;
        let time = self.s.time;
        let thrash = f.thrashing(time);
        if thrash {
            let k = (self.now * 4.0) % 1.0;
            let drop = self.canvas.brush(Color::rgba(210, 236, 244, f64::from(0.9 * (1.0 - k))))?;
            for (vx, vy) in [(-10.0, -16.0), (-4.0, -22.0), (5.0, -20.0), (11.0, -14.0)] {
                c.fill_rect(bx + vx * k * 1.4, top + vy * k + 22.0 * k * k, 1.5, 1.5, &drop);
            }
        }
        let (w, h) = (34.0, 4.0);
        let (x, y) = (bx - w / 2.0, top - 24.0);
        let hp = f.hp.clamp(0.0, 1.0) as f32;
        let fill = match hp {
            h if h > 0.6 => 0xe0574a,
            h if h > 0.3 => 0xf0b440,
            _ => 0x6cc464,
        };
        let edge = if thrash && ((self.now * 10.0) as i32) % 2 == 0 { 0xff4a3a } else { 0x2a1e1a };
        c.fill_rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, &self.solid(edge, 0.95)?);
        c.fill_rect(x, y, w, h, &self.solid(0x433630, 0.9)?);
        c.fill_rect(x, y, w * hp, h, &self.solid(fill, 1.0)?);
        c.fill_rect(x, y, w * hp, 1.0, &self.solid(0xffffff, 0.35)?);
        Ok(())
    }

    /// Con vừa câu được: từ đầu dây văng lên tấm ván, giãy vài cái rồi mờ đi.
    fn catch(&self, tip: (f32, f32)) -> Result<()> {
        let Phase::Show(catch) = self.s.phase else {
            return Ok(());
        };
        let species = &TABLE.fish[catch.species];
        let rows = &species.rows;
        let Some((cell, w, h)) = fish_cell(rows) else {
            return Ok(());
        };
        let t = self.s.time as f32;
        let from = (tip.0, tip.1 + HANG + 1.0 + h / 2.0);
        let to = (self.x(self.s.pond.left) - w / 2.0 - 4.0, self.y(self.s.pond.floor) - 4.0 - h / 2.0);
        let k = (t / FLIGHT).min(1.0);
        let (cx, cy) = (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k - ARC * (k * PI).sin());
        // Giãy: lật qua lật lại lúc mới lên bờ.
        let flop = t > FLIGHT && t < FLIGHT + 1.6 && ((t * 7.0) as i32) % 2 == 0;
        let alpha = (((SHOW_TIME as f32) - t) / 0.5).clamp(0.0, 1.0);
        self.sprite(rows, species.colors(catch.variant), (cx - w / 2.0, cy - h / 2.0), cell, !flop, alpha)?;
        // Cỡ khủng, biến thể: lấp lánh quanh cá.
        if catch.record || catch.variant.is_some() || species.tier == fishing::Tier::Legend {
            let k = (self.now * 5.0).sin() * 0.5 + 0.5;
            let spark = self.canvas.brush(Color::rgba(255, 232, 150, f64::from(alpha * k)))?;
            for (dx, dy) in [(-0.55, -0.6), (0.5, -0.7), (0.6, 0.5)] {
                let (x, y) = (cx + dx * w, cy + dy * h);
                self.canvas.fill_rect(x - 1.5, y, 4.0, 1.0, &spark);
                self.canvas.fill_rect(x, y - 1.5, 1.0, 4.0, &spark);
            }
        }
        Ok(())
    }

    /// Vẽ hình pixel `rows` với bảng màu `colors`, góc trên trái `at`; `right`: quay sang phải như trong bảng.
    fn sprite(&self, rows: &[String], colors: &BTreeMap<String, String>, at: (f32, f32), cell: f32, right: bool, alpha: f32) -> Result<()> {
        let width = rows.iter().map(String::len).max().unwrap_or(0);
        let mut brushes: BTreeMap<u8, ID2D1Brush> = BTreeMap::new();
        for (r, row) in rows.iter().enumerate() {
            for (col, ch) in row.bytes().enumerate() {
                if ch == b'.' {
                    continue;
                }
                let brush = match brushes.get(&ch) {
                    Some(b) => b.clone(),
                    None => {
                        let Some(hex) = colors.get(&(ch as char).to_string()).and_then(|c| parse_hex(c)) else {
                            continue;
                        };
                        let b = self.solid(hex, alpha)?;
                        brushes.insert(ch, b.clone());
                        b
                    }
                };
                let c = if right { col } else { width - 1 - col };
                self.canvas.fill_rect(at.0 + c as f32 * cell, at.1 + r as f32 * cell, cell, cell, &brush);
            }
        }
        Ok(())
    }
}

/// Cỡ ô, bề rộng, bề cao (px) của hình cá `rows`: ô `FISH_CELL` px, cá to quá thì thu nhỏ cho vừa `FISH_MAX`.
fn fish_cell(rows: &[String]) -> Option<(f32, f32, f32)> {
    let cols = rows.iter().map(String::len).max().unwrap_or(0) as f32;
    if cols == 0.0 {
        return None;
    }
    let cell = FISH_CELL.min(FISH_MAX / cols);
    Some((cell, cols * cell, rows.len() as f32 * cell))
}

fn parse_hex(color: &str) -> Option<u32> {
    u32::from_str_radix(color.strip_prefix('#')?, 16).ok()
}

/// Điểm (CSS pixel của overlay) nằm trên mặt ao của `session`: bấm vào đó để thả câu.
pub fn hit(session: &Session, x: f64, y: f64) -> bool {
    let p = session.pond;
    session.phase != Phase::End && x >= p.left && x <= p.right && y >= p.top - 4.0 && y <= p.floor
}

