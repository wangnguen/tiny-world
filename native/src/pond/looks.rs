//! Kiểu hồ và kiểu cần câu (cửa hàng bán, chỉ để làm đẹp): bảng màu nước, bờ, đáy; đồ trang trí phía sau, dưới nước,
//! trên mặt nước, trên bờ; hiệu ứng bay lơ lửng; màu và hoạ tiết của cần, phao. Mọi thứ vẽ bằng code theo lưới pixel.

use super::{inset, mix, Scene};
use anyhow::Result;
use std::f32::consts::PI;

/// Kiểu hồ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Style {
    /// Ao sen: bờ đất cỏ, lá sen, bông sen hồng, sậy.
    #[default]
    Lotus,
    /// Hồ đá: viền đá cuội có rêu, đèn đá.
    Stone,
    /// Đầm lầy: nước xanh rêu, rễ đước, nấm đỏ, đom đóm.
    Swamp,
    /// Biển: bờ cát, sóng bạc đầu, san hô, sao biển, cây dừa.
    Sea,
    /// Sông: nước chảy, đá tảng, cọc gỗ, sậy.
    River,
    /// Suối thác: vách đá, thác đổ, bọt nước, hơi nước.
    Falls,
    /// Hồ băng: bờ tuyết, tảng băng nổi, nhũ băng, người tuyết, tuyết rơi.
    Ice,
    /// Rừng tre: thân tre, lá tre rơi.
    Bamboo,
    /// Hồ anh đào: cây anh đào, cánh hoa rơi, nổi trên mặt nước.
    Sakura,
    /// Ốc đảo: bờ cát vàng, cây chà là, xương rồng.
    Oasis,
    /// Hồ ngân hà: nước tím có sao, pha lê phát sáng, bụi sao.
    Galaxy,
    /// Hồ dung nham: đá đen, dung nham đỏ cam, bong bóng nổ, tàn lửa.
    Lava,
}

impl Style {
    pub const ALL: [Self; 12] = [
        Self::Lotus,
        Self::Stone,
        Self::Swamp,
        Self::Sea,
        Self::River,
        Self::Falls,
        Self::Ice,
        Self::Bamboo,
        Self::Sakura,
        Self::Oasis,
        Self::Galaxy,
        Self::Lava,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Lotus => "lotus",
            Self::Stone => "stone",
            Self::Swamp => "swamp",
            Self::Sea => "sea",
            Self::River => "river",
            Self::Falls => "falls",
            Self::Ice => "ice",
            Self::Bamboo => "bamboo",
            Self::Sakura => "sakura",
            Self::Oasis => "oasis",
            Self::Galaxy => "galaxy",
            Self::Lava => "lava",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    pub(super) fn palette(self) -> Palette {
        let p = |day, night, bank, bank_dark, outline, sand, weed, glint| Palette {
            day,
            night,
            bank,
            bank_dark,
            outline,
            sand,
            weed,
            glint,
        };
        match self {
            Self::Lotus => p((0x72d4dc, 0x2a6c9c), (0x3f7a92, 0x16304e), 0x8a5e36, 0x6a4426, 0x3a2414, 0xd8c08a, 0x4f8f4a, 0xd4f2f6),
            Self::Stone => p((0x7adce0, 0x2a7aa0), (0x427e96, 0x163450), 0x9a9a90, 0x76766e, 0x3c3c38, 0xc8c0a8, 0x4f8f4a, 0xdaf4f8),
            Self::Swamp => p((0x8aa65e, 0x34482a), (0x46583a, 0x182414), 0x5a4a30, 0x423620, 0x241c10, 0x6a5a3a, 0x3e6a2a, 0xc8dca0),
            Self::Sea => p((0x4ec8e8, 0x1a4e9a), (0x2a6a9a, 0x0c1e46), 0xe8d39a, 0xcdb47a, 0x8a7448, 0xf0dca8, 0x3aa070, 0xf0fcff),
            Self::River => p((0x6ac4d8, 0x2c6488), (0x3a7088, 0x142c44), 0x7a6a50, 0x5c4e3a, 0x30281c, 0xb8a888, 0x4f8f4a, 0xd8f0f6),
            Self::Falls => p((0x8ae0e8, 0x2e8aa8), (0x4a8aa0, 0x163a52), 0x8a8a7e, 0x6a6a60, 0x34342e, 0xb0a890, 0x5a9a50, 0xf0ffff),
            Self::Ice => p((0xb4e8f4, 0x4a90c0), (0x6aa0c0, 0x1c3a5c), 0xf2f8fc, 0xc8dcec, 0x6a8aa4, 0xd8e4ec, 0x6aa0a0, 0xffffff),
            Self::Bamboo => p((0x86d8c0, 0x2e7a6a), (0x4a8a7a, 0x16362e), 0x7a6a3e, 0x5a4c2a, 0x2e2614, 0xc8b88a, 0x4f9f4a, 0xe0fff0),
            Self::Sakura => p((0x9ad8ec, 0x4870b0), (0x506c96, 0x1c2a4e), 0x8a5e46, 0x6a4434, 0x3a2218, 0xe0c8b8, 0x5a9a5a, 0xffeef6),
            Self::Oasis => p((0x5ad8d0, 0x1e8a96), (0x2e7a86, 0x123a46), 0xe0b870, 0xc09450, 0x7a5a2a, 0xf0d890, 0x4f9f4a, 0xeaffff),
            Self::Galaxy => p((0x7a52c0, 0x1a0e3e), (0x4a2e8a, 0x0c0628), 0x3a3456, 0x28243e, 0x120f20, 0x4a4068, 0x8a6ad0, 0xe8d8ff),
            Self::Lava => p((0xffa040, 0xb8240a), (0xff8a2a, 0x901c08), 0x3a3434, 0x282424, 0x100c0c, 0x5a2a1a, 0x6a2a14, 0xfff0a0),
        }
    }
}

/// Màu của một kiểu hồ: nước (mặt, đáy) ban ngày và ban đêm, bờ, viền, cát đáy, rong, vệt sáng mặt nước.
pub(super) struct Palette {
    pub day: (u32, u32),
    pub night: (u32, u32),
    pub bank: u32,
    pub bank_dark: u32,
    pub outline: u32,
    pub sand: u32,
    pub weed: u32,
    pub glint: u32,
}

/// Kiểu cần câu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Rod {
    /// Cần gỗ, cán bọc lie.
    #[default]
    Wood,
    /// Cần tre có đốt.
    Bamboo,
    /// Sơn mài đỏ, đai vàng.
    Lacquer,
    /// Carbon đen sọc trắng.
    Carbon,
    /// Bạc, ánh sáng chạy dọc cần.
    Silver,
    /// Vàng, lấp lánh.
    Gold,
    /// Ngọc bích xanh.
    Jade,
    /// Hồng có hoa anh đào ở cán và ngọn.
    Sakura,
    /// Kẹo gậy sọc đỏ trắng.
    Candy,
    /// San hô có nhánh.
    Coral,
    /// Pha lê trong, phát sáng.
    Crystal,
    /// Rồng lửa: đỏ đai vàng, ngọn có lửa.
    Dragon,
}

impl Rod {
    pub const ALL: [Self; 12] = [
        Self::Wood,
        Self::Bamboo,
        Self::Lacquer,
        Self::Carbon,
        Self::Silver,
        Self::Gold,
        Self::Jade,
        Self::Sakura,
        Self::Candy,
        Self::Coral,
        Self::Crystal,
        Self::Dragon,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::Bamboo => "bamboo",
            Self::Lacquer => "lacquer",
            Self::Carbon => "carbon",
            Self::Silver => "silver",
            Self::Gold => "gold",
            Self::Jade => "jade",
            Self::Sakura => "sakura",
            Self::Candy => "candy",
            Self::Coral => "coral",
            Self::Crystal => "crystal",
            Self::Dragon => "dragon",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.key() == key)
    }

    /// Màu cán (chỗ cầm), thân, ngọn, nửa trên của phao.
    pub(super) fn colors(self) -> (u32, u32, u32, u32) {
        match self {
            Self::Wood => (0xb08a5a, 0x5e3f22, 0x7a5532, 0xd2493a),
            Self::Bamboo => (0x8a7a3a, 0xa8b45a, 0xc0c870, 0x4a9a3a),
            Self::Lacquer => (0x2a1a14, 0xb02a24, 0xd04a3a, 0xd8a83a),
            Self::Carbon => (0x8a8a8a, 0x222428, 0x3a3c42, 0x2a8ad8),
            Self::Silver => (0x5a5a62, 0xb8bcc8, 0xd8dce4, 0x8a5ad8),
            Self::Gold => (0x6a4a1a, 0xd8a830, 0xf0cc5a, 0xf0cc5a),
            Self::Jade => (0x3a5a3a, 0x3aa070, 0x6ac89a, 0x3aa070),
            Self::Sakura => (0x7a4a3a, 0xe890b0, 0xf8c0d4, 0xf08ab4),
            Self::Candy => (0xf4f0ec, 0xd8303a, 0xf4f0ec, 0xd8303a),
            Self::Coral => (0x8a4a3a, 0xf07a5a, 0xf8a088, 0xf07a5a),
            Self::Crystal => (0x6a8ab0, 0xa8e0f8, 0xd8f4ff, 0x7ad0f8),
            Self::Dragon => (0x3a1a10, 0xc02818, 0xe04a20, 0xf0b030),
        }
    }
}

/// Số giả ngẫu nhiên cố định 0–1 cho món trang trí thứ `i`.
fn hash(i: u32) -> f32 {
    let mut z = i.wrapping_mul(0x9e37_79b9).wrapping_add(0x7f4a_7c15);
    z = (z ^ (z >> 15)).wrapping_mul(0x2c1b_3c6d);
    z = (z ^ (z >> 12)).wrapping_mul(0x297a_2d39);
    (z ^ (z >> 15)) as f32 / u32::MAX as f32
}

impl Scene<'_> {
    fn px(&self, x: f32, y: f32, hex: u32) -> Result<()> {
        self.rect(x.round(), y.round(), 1.0, 1.0, hex, 1.0)
    }

    fn bounds(&self) -> (f32, f32, f32, f32) {
        let p = self.s.pond;
        (self.x(p.left), self.x(p.right), self.y(p.top), self.y(p.floor))
    }

    /// Hòn đá tròn có viền, mặt sáng, đáy tối.
    fn stone(&self, x: f32, y: f32, w: f32, h: f32, tone: u32, edge: u32) -> Result<()> {
        self.rect(x + 1.0, y - 1.0, w - 2.0, h + 2.0, edge, 1.0)?;
        self.rect(x, y, w, h, edge, 1.0)?;
        self.rect(x + 1.0, y, w - 2.0, h, tone, 1.0)?;
        self.rect(x + 2.0, y, w - 4.0, 1.0, mix(tone, 0xffffff, 0.35), 1.0)?;
        self.rect(x + 1.0, y + h - 1.0, w - 2.0, 1.0, mix(tone, 0x000000, 0.25), 1.0)
    }

    /// Gò (cỏ, cát, tuyết) phủ lên viền bờ từ `x0` tới `x1`, có viền và mặt sáng.
    fn mound(&self, x0: f32, x1: f32, top: f32, fill: u32, light: u32, edge: u32) -> Result<()> {
        self.rect(x0, top - 5.0, x1 - x0, 4.0, edge, 1.0)?;
        self.rect(x0 + 1.0, top - 5.0, x1 - x0 - 2.0, 3.0, fill, 1.0)?;
        self.rect(x0 + 1.0, top - 5.0, x1 - x0 - 2.0, 1.0, light, 1.0)
    }

    /// Bụi sậy bông nâu, lắc theo gió, mọc từ `y` lên.
    fn reeds(&self, x: f32, y: f32, heights: &[f32]) -> Result<()> {
        for (i, h) in heights.iter().enumerate() {
            let sway = ((self.now * 1.1 + i as f32 * 0.8).sin() * 1.2).round();
            let rx = x + i as f32 * 3.0;
            self.rect(rx, y - h, 1.0, *h, if i % 2 == 0 { 0x6fb04a } else { 0x4a8432 }, 1.0)?;
            self.rect(rx - 1.0 + sway, y - h - 6.0, 3.0, 7.0, 0x7a4a2a, 1.0)?;
            self.rect(rx - 1.0 + sway, y - h - 6.0, 1.0, 7.0, 0x5a3218, 1.0)?;
            self.rect(rx + sway, y - h - 7.0, 1.0, 1.0, 0x9a6a40, 1.0)?;
        }
        Ok(())
    }

    /// Cây dừa / chà là: thân cong từ (`x`, `y`) cao `h`, tán lá xoè, có khi vài trái.
    fn palm(&self, x: f32, y: f32, h: f32, fruit: u32) -> Result<()> {
        let (trunk, ring) = (0x9a6a3a, 0x6a4626);
        let mut top = (x, y);
        for j in 0..h as i32 {
            let k = j as f32 / h;
            let tx = x - (k * k) * 8.0;
            self.rect(tx.round(), y - j as f32, 3.0, 1.0, if j % 3 == 0 { ring } else { trunk }, 1.0)?;
            top = (tx + 1.0, y - j as f32);
        }
        let sway = (self.now * 0.9).sin() * 1.5;
        for (i, (dx, dy)) in [(-14.0, 4.0), (-9.0, -3.0), (0.0, -6.0), (9.0, -3.0), (14.0, 5.0), (-4.0, 7.0)].into_iter().enumerate() {
            let tone = if i % 2 == 0 { 0x3e9a4a } else { 0x5ab85a };
            for s in 0..12 {
                let k = s as f32 / 11.0;
                let px = top.0 + (dx + sway * k) * k;
                let py = top.1 + dy * k + 5.0 * k * k - 3.0 * (k * PI).sin();
                self.rect(px.round(), py.round(), 2.0, 1.0, tone, 1.0)?;
            }
        }
        for dx in [-2.0, 1.0] {
            self.rect(top.0 + dx, top.1 + 1.0, 2.0, 2.0, fruit, 1.0)?;
        }
        Ok(())
    }

    /// Bờ ao, lòng ao, đáy, rong; đồ dưới nước của từng kiểu hồ.
    pub(super) fn basin(&self) -> Result<()> {
        let pal = self.style.palette();
        let (left, right, top, floor) = self.bounds();
        let depth = floor - top;
        let mut y = top - 3.0;
        while y < floor {
            let k = inset(floor - 1.0 - y);
            let (x0, x1) = (left - 6.0 + k, right + 6.0 - k);
            let tone = if y > floor - 4.0 { pal.bank_dark } else { pal.bank };
            self.rect(x0, y, x1 - x0, 1.0, if y >= floor - 1.0 { pal.outline } else { tone }, 1.0)?;
            self.rect(x0, y, 1.0, 1.0, pal.outline, 1.0)?;
            self.rect(x1 - 1.0, y, 1.0, 1.0, pal.outline, 1.0)?;
            y += 1.0;
        }
        for i in 0..12 {
            let side = if i % 2 == 0 { left - 4.0 } else { right + 2.0 };
            self.rect(side + (i % 3) as f32, top + 2.0 + (i * 5 % 20) as f32, 1.0, 1.0, pal.bank_dark, 1.0)?;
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
        let (sand, pebble) = (mix(pal.sand, deep, 0.35), mix(0x8a7a64, deep, 0.3));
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
        if !matches!(self.style, Style::Lava | Style::Ice) {
            let weed = mix(pal.weed, deep, 0.25);
            for (i, h) in [(0.12, 9.0), (0.18, 6.0), (0.63, 11.0), (0.7, 7.0), (0.88, 8.0)].into_iter().enumerate() {
                let base = left + (right - left) * h.0;
                for j in 0..h.1 as i32 {
                    let sway = ((self.now * 1.3 + i as f32 + j as f32 * 0.35).sin() * (j as f32 / h.1) * 2.0).round();
                    self.rect(base + sway, sand_top - 1.0 - j as f32, 1.0, 1.0, weed, 0.85)?;
                }
            }
        }
        if self.style != Style::Lava {
            let ray = self.solid(0xffffff, 0.05)?;
            for i in 0..4 {
                let x = left + 20.0 + i as f32 * (right - left) / 4.0 + (self.now * 0.7 + i as f32).sin() * 3.0;
                for j in 0..(depth - 6.0) as i32 {
                    self.canvas.fill_rect(x + j as f32 * 0.5, top + 1.0 + j as f32, 3.0, 1.0, &ray);
                }
            }
        }
        self.underwater(left, right, top, floor)
    }

    /// Đồ dưới nước: san hô, sao biển (biển); dòng chảy (sông, suối); sao (ngân hà); vệt sáng, bong bóng (dung nham);
    /// bùn lơ lửng (đầm lầy).
    fn underwater(&self, left: f32, right: f32, top: f32, floor: f32) -> Result<()> {
        let t = self.now;
        let w = right - left;
        match self.style {
            Style::Sea => {
                for (i, (fx, tone)) in [(0.25, 0xf06a8a), (0.32, 0xf0a04a), (0.78, 0xb06ad8)].into_iter().enumerate() {
                    let x = left + w * fx;
                    for j in 0..8 {
                        let sway = ((t + i as f32 + j as f32 * 0.3).sin() * 0.6).round();
                        self.px(x + sway, floor - 4.0 - j as f32, tone)?;
                        if j % 3 == 1 {
                            self.px(x + sway - 1.0 - (j / 3) as f32, floor - 5.0 - j as f32, tone)?;
                            self.px(x + sway + 1.0 + (j / 3) as f32, floor - 6.0 - j as f32, tone)?;
                        }
                    }
                }
                let sx = left + w * 0.55;
                for (dx, dy) in [(0.0, -2.0), (-2.0, 0.0), (2.0, 0.0), (-1.0, 1.0), (1.0, 1.0), (0.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (0.0, 0.0)] {
                    self.px(sx + dx, floor - 5.0 + dy, 0xf0a030)?;
                }
                self.rect(left + w * 0.66, floor - 5.0, 3.0, 2.0, 0xf8e8d8, 1.0)?;
            }
            Style::River | Style::Falls => {
                let flow = self.solid(0xffffff, 0.18)?;
                for i in 0..10 {
                    let speed = if self.style == Style::Falls { 18.0 } else { 26.0 };
                    let x = left + (t * speed + hash(i) * w) % w;
                    let y = top + 3.0 + hash(i + 40) * (floor - top - 9.0);
                    self.canvas.fill_rect(x, y.round(), (5.0 + hash(i + 80) * 6.0).min(right - x), 1.0, &flow);
                }
            }
            Style::Galaxy => {
                for i in 0..22 {
                    let k = ((t * (0.8 + hash(i) * 1.5) + hash(i + 7) * 6.0).sin() * 0.5 + 0.5).powi(2);
                    let x = left + 3.0 + hash(i + 20) * (w - 6.0);
                    let y = top + 2.0 + hash(i + 50) * (floor - top - 6.0);
                    let tone = [0xffffff, 0xd8c8ff, 0xa8e0ff][(i % 3) as usize];
                    self.rect(x.round(), y.round(), 1.0, 1.0, tone, 0.3 + 0.7 * k)?;
                    if k > 0.85 && i % 4 == 0 {
                        self.rect(x.round() - 1.0, y.round(), 3.0, 1.0, tone, 0.4)?;
                        self.rect(x.round(), y.round() - 1.0, 1.0, 3.0, tone, 0.4)?;
                    }
                }
            }
            Style::Lava => {
                for i in 0..6 {
                    let x = left + 10.0 + hash(i) * (w - 20.0);
                    let k = (t * (0.3 + hash(i + 9) * 0.3) + hash(i + 3)) % 1.0;
                    let y = floor - 5.0 - k * (floor - top - 6.0);
                    self.rect(x.round(), y.round(), 2.0, 2.0, 0xffe070, 0.8 * (1.0 - k))?;
                }
                for i in 0..5 {
                    let x = left + 8.0 + hash(i + 30) * (w - 16.0);
                    let glow = (t * 1.5 + i as f32).sin() * 0.25 + 0.6;
                    self.rect(x.round(), floor - 4.0, 6.0, 1.0, 0xffd040, glow)?;
                }
            }
            Style::Swamp => {
                for i in 0..14 {
                    let x = left + (hash(i) * w + t * 2.0 * (hash(i + 5) - 0.5)).rem_euclid(w);
                    let y = top + 3.0 + hash(i + 17) * (floor - top - 8.0) + (t + i as f32).sin();
                    self.rect(x.round(), y.round(), 1.0, 1.0, 0x9aaa6a, 0.5)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Mặt nước: dải sáng gợn sóng (biển thì sóng to có bọt), đốm lấp lánh; đồ nổi trên mặt nước.
    pub(super) fn surface(&self) -> Result<()> {
        let (left, right, top, _) = self.bounds();
        let glint = self.glint_color();
        let rough = match self.style {
            Style::Sea => 2.0,
            Style::River | Style::Falls => 1.4,
            Style::Lava => 0.6,
            _ => 1.0,
        };
        let drift = if matches!(self.style, Style::River | Style::Falls) { self.now * 6.0 } else { 0.0 };
        let mut x = left;
        while x < right {
            let wave = ((x * 0.22 + self.now * 2.2 - drift * 0.2).sin() + (x * 0.07 - self.now).sin() * 0.6) * rough;
            let wave = wave.round().clamp(-rough.ceil(), rough.ceil());
            let alpha = if wave < 0.0 { 0.85 } else { 0.45 };
            self.rect(x, top + wave.max(0.0), 1.0, 1.0, glint, alpha)?;
            if self.style == Style::Sea && wave <= -2.0 {
                self.rect(x, top - 1.0, 1.0, 1.0, 0xffffff, 0.9)?;
            }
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
        self.floating(left, right, top)
    }

    /// Lá sen nổi, nhấp nhô theo sóng (nhìn ngang nên dẹt, có khía). Trả về mặt trên của lá.
    fn pad(&self, cx: f32, w: f32, top: f32, tone: (u32, u32, u32)) -> Result<f32> {
        let bob = ((self.now * 1.5 + cx * 0.1).sin() * 0.6).round();
        let y = top - 2.0 + bob;
        self.rect(cx - w / 2.0 + 1.0, y - 1.0, w - 2.0, 1.0, 0x2e5420, 1.0)?;
        self.rect(cx - w / 2.0, y, w, 2.0, tone.0, 1.0)?;
        self.rect(cx - w / 2.0 + 2.0, y, w - 4.0, 1.0, tone.1, 1.0)?;
        self.rect(cx - w / 2.0, y + 2.0, w, 1.0, tone.2, 1.0)?;
        self.rect(cx + w / 4.0, y - 1.0, 2.0, 2.0, tone.2, 1.0)?;
        Ok(y)
    }

    fn lotus_flower(&self, cx: f32, y: f32) -> Result<()> {
        self.rect(cx - 4.0, y - 3.0, 9.0, 3.0, 0xd8608e, 1.0)?;
        self.rect(cx - 3.0, y - 3.0, 7.0, 2.0, 0xf08ab4, 1.0)?;
        self.rect(cx - 2.0, y - 6.0, 5.0, 3.0, 0xf8b4d0, 1.0)?;
        self.rect(cx - 1.0, y - 8.0, 3.0, 2.0, 0xffd6e6, 1.0)?;
        self.rect(cx, y - 9.0, 1.0, 1.0, 0xffffff, 1.0)?;
        self.rect(cx - 1.0, y - 4.0, 3.0, 1.0, 0xffd860, 1.0)
    }

    /// Đồ nổi trên mặt nước của từng kiểu hồ.
    fn floating(&self, left: f32, right: f32, top: f32) -> Result<()> {
        let w = right - left;
        let green = (0x5fa83e, 0x86c85a, 0x3a6a26);
        match self.style {
            Style::Lotus => {
                let y = self.pad(left + w * 0.7, 22.0, top, green)?;
                self.pad(left + w * 0.86, 14.0, top, green)?;
                self.pad(left + w * 0.5, 10.0, top, green)?;
                self.lotus_flower(left + w * 0.7 - 4.0, y)?;
            }
            Style::Swamp => {
                self.pad(left + w * 0.6, 16.0, top, (0x6a8a3a, 0x8aaa4a, 0x445a22))?;
                for i in 0..16 {
                    let x = left + 6.0 + hash(i + 3) * (w - 12.0);
                    self.rect(x.round(), top, 2.0, 1.0, 0x8ab84a, 0.95)?;
                }
                self.rect(left + w * 0.35, top - 3.0, 26.0, 4.0, 0x2a1e12, 1.0)?;
                self.rect(left + w * 0.35 + 1.0, top - 3.0, 24.0, 3.0, 0x6a4a2a, 1.0)?;
                self.rect(left + w * 0.35 + 1.0, top - 3.0, 24.0, 1.0, 0x8a6a42, 1.0)?;
                self.rect(left + w * 0.35 + 22.0, top - 3.0, 3.0, 3.0, 0xa8865a, 1.0)?;
            }
            Style::Ice => {
                for (fx, fw) in [(0.3, 20.0), (0.62, 14.0), (0.8, 10.0)] {
                    let bob = ((self.now * 0.8 + fx * 9.0).sin() * 0.5).round();
                    let x = left + w * fx;
                    self.rect(x - 1.0, top - 3.0 + bob, fw + 2.0, 5.0, 0x6a8aa4, 1.0)?;
                    self.rect(x, top - 3.0 + bob, fw, 4.0, 0xe8f6ff, 1.0)?;
                    self.rect(x, top + 1.0 + bob, fw, 1.0, 0xa8d0e8, 1.0)?;
                    self.rect(x + 2.0, top - 3.0 + bob, fw / 2.0, 1.0, 0xffffff, 1.0)?;
                }
            }
            Style::Sakura => {
                for i in 0..9 {
                    let x = left + (hash(i) * w + self.now * 1.5).rem_euclid(w);
                    self.rect(x.round(), top - 1.0, 2.0, 1.0, if i % 2 == 0 { 0xf8b8d0 } else { 0xf090b4 }, 1.0)?;
                }
            }
            Style::Bamboo => {
                let x = left + (w * 0.4 + self.now * 2.0).rem_euclid(w - 10.0);
                self.rect(x.round(), top - 1.0, 7.0, 1.0, 0x7ab84a, 1.0)?;
                self.rect(x.round() + 1.0, top - 2.0, 4.0, 1.0, 0x9ad468, 1.0)?;
            }
            Style::Lava => {
                for i in 0..5 {
                    let x = left + 10.0 + hash(i + 60) * (w - 30.0);
                    self.rect(x.round(), top - 1.0, 6.0 + hash(i) * 8.0, 2.0, 0x3a1a10, 0.9)?;
                }
                for i in 0..3 {
                    let k = (self.now * 0.7 + hash(i + 90) * 3.0) % 1.0;
                    let x = left + 20.0 + hash(i + 70) * (w - 40.0);
                    let r = 1.0 + k * 3.0;
                    self.canvas.stroke_ellipse(x, top - r * 0.6, r, r * 0.7, &self.solid(0xffe070, 0.9 * (1.0 - k))?, 0.8);
                }
            }
            Style::Oasis => {
                self.pad(left + w * 0.75, 12.0, top, green)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Đồ phía sau (vẽ trước lòng ao): vách đá có thác, thân tre, cây anh đào.
    pub(super) fn backdrop(&self) -> Result<()> {
        let (_, right, top, floor) = self.bounds();
        match self.style {
            Style::Falls => {
                // Vách đá xếp tầng bên phải, thác đổ từ đỉnh xuống ao.
                let (rock, light, edge) = (0x7a7a70, 0x9a9a90, 0x34342e);
                for (x, y, w, h) in [(right - 18.0, top - 40.0, 30.0, 40.0), (right - 30.0, top - 22.0, 16.0, 22.0), (right - 4.0, top - 56.0, 18.0, 18.0)] {
                    self.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, edge, 1.0)?;
                    self.rect(x, y, w, h, rock, 1.0)?;
                    self.rect(x, y, w, 2.0, light, 1.0)?;
                    self.rect(x + 2.0, y + 2.0, 3.0, 1.0, 0x6f9a48, 1.0)?;
                }
                let (fx, fw) = (right - 14.0, 10.0);
                self.rect(fx, top - 44.0, fw, 44.0, 0x9ae8f4, 0.9)?;
                for i in 0..8 {
                    let k = (self.now * 1.6 + i as f32 / 8.0) % 1.0;
                    self.rect(fx + 1.0 + (i % 4) as f32 * 2.0, top - 44.0 + k * 40.0, 1.0, 5.0, 0xffffff, 0.8)?;
                }
                for i in 0..6 {
                    let k = (self.now * 1.2 + i as f32 / 6.0) % 1.0;
                    self.rect(fx - 4.0 + i as f32 * 3.0, top - 2.0 - k * 6.0, 2.0, 2.0, 0xffffff, 0.7 * (1.0 - k))?;
                }
            }
            Style::Bamboo => {
                for (i, (dx, h)) in [(-2.0, 80.0), (6.0, 96.0), (13.0, 70.0)].into_iter().enumerate() {
                    let x = right + dx;
                    let sway = ((self.now * 0.6 + i as f32).sin() * 1.0).round();
                    self.rect(x - 1.0, floor - h, 5.0, h - (floor - top) + 3.0, 0x2e4a1e, 1.0)?;
                    self.rect(x, floor - h, 3.0, h - (floor - top) + 3.0, 0x6aa83a, 1.0)?;
                    self.rect(x, floor - h, 1.0, h - (floor - top) + 3.0, 0x9ad468, 1.0)?;
                    let mut y = floor - h + 10.0;
                    while y < top - 4.0 {
                        self.rect(x - 1.0, y, 5.0, 1.0, 0x3e6a24, 1.0)?;
                        y += 12.0;
                    }
                    for (lx, ly) in [(-6.0, 4.0), (4.0, 10.0), (-5.0, 22.0)] {
                        self.rect(x + lx + sway, floor - h + ly, 6.0, 2.0, 0x5aa83a, 1.0)?;
                        self.rect(x + lx + sway + 1.0, floor - h + ly, 4.0, 1.0, 0x8ad460, 1.0)?;
                    }
                }
            }
            Style::Sakura => {
                // Thân cây bên phải, cành chìa ra trên ao, tán hoa hồng từng đốm.
                let (bark, dark) = (0x6a4434, 0x3a2218);
                let x = right + 6.0;
                self.rect(x - 1.0, top - 60.0, 7.0, 60.0, dark, 1.0)?;
                self.rect(x, top - 60.0, 5.0, 60.0, bark, 1.0)?;
                for j in 0..30 {
                    self.rect(x - j as f32, top - 58.0 + j as f32 * 0.35, 2.0, 2.0, bark, 1.0)?;
                }
                for i in 0..70 {
                    let cx = x - 34.0 + hash(i) * 50.0;
                    let cy = top - 78.0 + hash(i + 100) * 28.0 + (cx - x).abs() * 0.15;
                    let tone = [0xf8c0d8, 0xf090b4, 0xffe0ec, 0xe878a0][(i % 4) as usize];
                    self.rect(cx.round(), cy.round(), 3.0, 2.0, tone, 1.0)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Đồ trên bờ hai bên (vẽ sau mặt nước).
    pub(super) fn banks(&self) -> Result<()> {
        let (left, right, top, _) = self.bounds();
        let grass = (0x6fb04a, 0x9ad468, 0x2e5420);
        match self.style {
            Style::Lotus => {
                self.mound(left - 7.0, left + 3.0, top, grass.0, grass.1, grass.2)?;
                self.mound(right - 3.0, right + 7.0, top, grass.0, grass.1, grass.2)?;
                for (i, dx) in [1.0, 3.0, 6.0, 8.0].into_iter().enumerate() {
                    let h = [3.0, 5.0, 2.0, 4.0][i];
                    self.rect(left - 7.0 + dx, top - 5.0 - h, 1.0, h, grass.0, 1.0)?;
                }
                self.reeds(right - 6.0, top - 5.0, &[22.0, 30.0, 18.0, 26.0])?;
            }
            Style::Stone => {
                let edge = 0x3c3c38;
                for (x, y, w, h, tone) in [
                    (left - 9.0, top - 7.0, 10.0, 7.0, 0xa8a89e),
                    (left - 1.0, top - 4.0, 7.0, 5.0, 0x92928a),
                    (right - 6.0, top - 4.0, 8.0, 5.0, 0x9a9a90),
                    (right + 1.0, top - 7.0, 10.0, 7.0, 0xb4b4aa),
                ] {
                    self.stone(x, y, w, h, tone, edge)?;
                }
                for (x, y) in [(left - 7.0, top - 8.0), (left - 5.0, top - 8.0), (right + 3.0, top - 8.0), (right + 5.0, top - 8.0)] {
                    self.rect(x, y, 2.0, 1.0, 0x6f9a48, 1.0)?;
                }
                let (lx, ly) = (right + 4.0, top - 8.0);
                self.rect(lx - 1.0, ly - 5.0, 6.0, 5.0, edge, 1.0)?;
                self.rect(lx, ly - 5.0, 4.0, 5.0, 0x8a8a82, 1.0)?;
                self.rect(lx - 3.0, ly - 14.0, 10.0, 9.0, edge, 1.0)?;
                self.rect(lx - 2.0, ly - 13.0, 8.0, 8.0, 0x9a9a90, 1.0)?;
                self.rect(lx - 5.0, ly - 17.0, 14.0, 4.0, edge, 1.0)?;
                self.rect(lx - 4.0, ly - 17.0, 12.0, 3.0, 0x7a7a72, 1.0)?;
                self.rect(lx - 1.0, ly - 20.0, 6.0, 3.0, edge, 1.0)?;
                self.rect(lx, ly - 19.0, 4.0, 2.0, 0x8a8a82, 1.0)?;
                self.rect(lx, ly - 11.0, 4.0, 4.0, if self.night { 0xffd27a } else { 0x5a5a54 }, 1.0)?;
                if self.night {
                    let k = (self.now * 2.0).sin() * 0.05 + 0.18;
                    self.canvas.fill_circle(lx + 2.0, ly - 9.0, 10.0, &self.solid(0xffd27a, k)?);
                }
            }
            Style::Swamp => {
                self.mound(left - 7.0, left + 3.0, top, 0x5a7a34, 0x7a9a44, 0x24341a)?;
                self.mound(right - 3.0, right + 7.0, top, 0x5a7a34, 0x7a9a44, 0x24341a)?;
                // Rễ đước cong cắm xuống nước.
                for (i, x) in [right - 2.0, right + 3.0].into_iter().enumerate() {
                    for j in 0..14 {
                        let k = j as f32 / 13.0;
                        self.rect((x - 10.0 * (k * PI).sin() - i as f32 * 4.0).round(), top - 6.0 + k * 10.0, 2.0, 1.0, 0x5a4428, 1.0)?;
                    }
                }
                // Nấm đỏ chấm trắng.
                for (x, h) in [(left - 5.0, 4.0), (left - 1.0, 3.0), (right + 2.0, 5.0)] {
                    self.rect(x + 1.0, top - 5.0 - h, 1.0, h, 0xf0e8d8, 1.0)?;
                    self.rect(x - 1.0, top - 7.0 - h, 5.0, 2.0, 0xd8302a, 1.0)?;
                    self.rect(x, top - 8.0 - h, 3.0, 1.0, 0xd8302a, 1.0)?;
                    self.px(x, top - 7.0 - h, 0xffffff)?;
                    self.px(x + 2.0, top - 6.0 - h, 0xffffff)?;
                }
                self.reeds(right - 8.0, top - 5.0, &[20.0, 26.0, 16.0])?;
            }
            Style::Sea => {
                self.mound(left - 7.0, left + 3.0, top, 0xf0dca8, 0xfff0c8, 0x8a7448)?;
                self.mound(right - 3.0, right + 9.0, top, 0xf0dca8, 0xfff0c8, 0x8a7448)?;
                self.palm(right + 6.0, top - 5.0, 54.0, 0x7a4a1a)?;
                for (dx, dy) in [(0.0, -2.0), (-2.0, 0.0), (2.0, 0.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0)] {
                    self.px(left - 3.0 + dx, top - 7.0 + dy, 0xf06a3a)?;
                }
                self.rect(right - 1.0, top - 7.0, 3.0, 2.0, 0xf8e0e8, 1.0)?;
            }
            Style::River => {
                self.mound(left - 7.0, left + 3.0, top, grass.0, grass.1, grass.2)?;
                self.mound(right - 3.0, right + 7.0, top, grass.0, grass.1, grass.2)?;
                self.stone(left + 30.0, top - 3.0, 9.0, 5.0, 0x8a8a80, 0x34342e)?;
                self.stone(right - 40.0, top - 2.0, 7.0, 4.0, 0x9a9a90, 0x34342e)?;
                // Cọc gỗ buộc thuyền.
                let px = right - 12.0;
                self.rect(px - 1.0, top - 16.0, 5.0, 22.0, 0x3a2414, 1.0)?;
                self.rect(px, top - 16.0, 3.0, 22.0, 0x8a5e36, 1.0)?;
                self.rect(px, top - 16.0, 3.0, 1.0, 0xb08050, 1.0)?;
                self.rect(px - 1.0, top - 10.0, 5.0, 1.0, 0xd8c890, 1.0)?;
                self.reeds(right + 1.0, top - 5.0, &[20.0, 26.0])?;
            }
            Style::Falls => {
                self.stone(left - 9.0, top - 7.0, 11.0, 7.0, 0x8a8a7e, 0x34342e)?;
                self.stone(left + 1.0, top - 4.0, 7.0, 5.0, 0x9a9a8e, 0x34342e)?;
                for (x, y) in [(left - 7.0, top - 8.0), (left - 5.0, top - 8.0)] {
                    self.rect(x, y, 2.0, 1.0, 0x6f9a48, 1.0)?;
                }
            }
            Style::Ice => {
                self.mound(left - 7.0, left + 3.0, top, 0xffffff, 0xffffff, 0x6a8aa4)?;
                self.mound(right - 3.0, right + 9.0, top, 0xffffff, 0xffffff, 0x6a8aa4)?;
                // Nhũ băng rủ xuống mép bờ.
                for (i, x) in [left - 1.0, left + 1.0, right - 2.0, right + 1.0].into_iter().enumerate() {
                    let h = [4.0, 6.0, 5.0, 3.0][i];
                    self.rect(x, top - 1.0, 1.0, h, 0xc8ecff, 1.0)?;
                }
                // Người tuyết nhỏ.
                let (sx, sy) = (right + 3.0, top - 5.0);
                self.canvas.fill_circle(sx, sy - 5.0, 5.5, &self.solid(0x6a8aa4, 1.0)?);
                self.canvas.fill_circle(sx, sy - 5.0, 5.0, &self.solid(0xffffff, 1.0)?);
                self.canvas.fill_circle(sx, sy - 13.0, 4.0, &self.solid(0x6a8aa4, 1.0)?);
                self.canvas.fill_circle(sx, sy - 13.0, 3.5, &self.solid(0xffffff, 1.0)?);
                self.px(sx - 2.0, sy - 14.0, 0x222222)?;
                self.px(sx + 1.0, sy - 14.0, 0x222222)?;
                self.rect(sx - 1.0, sy - 12.0, 3.0, 1.0, 0xf08a2a, 1.0)?;
                self.rect(sx - 4.0, sy - 10.0, 8.0, 2.0, 0xd8303a, 1.0)?;
            }
            Style::Bamboo => {
                self.mound(left - 7.0, left + 3.0, top, 0x5a9a3a, 0x7ab84a, 0x24401a)?;
                self.mound(right - 3.0, right + 9.0, top, 0x5a9a3a, 0x7ab84a, 0x24401a)?;
                self.stone(right - 12.0, top - 6.0, 8.0, 5.0, 0x8a9a82, 0x2e3a2a)?;
            }
            Style::Sakura => {
                self.mound(left - 7.0, left + 3.0, top, grass.0, grass.1, grass.2)?;
                self.mound(right - 3.0, right + 9.0, top, grass.0, grass.1, grass.2)?;
                for i in 0..6 {
                    self.rect(right - 2.0 + hash(i) * 9.0, top - 5.0, 2.0, 1.0, 0xf8b8d0, 1.0)?;
                }
            }
            Style::Oasis => {
                self.mound(left - 7.0, left + 3.0, top, 0xf0d890, 0xfff0b8, 0x7a5a2a)?;
                self.mound(right - 3.0, right + 9.0, top, 0xf0d890, 0xfff0b8, 0x7a5a2a)?;
                self.palm(right + 8.0, top - 5.0, 48.0, 0x8a4a2a)?;
                // Xương rồng có hoa.
                let cx = right - 6.0;
                for (x, y, w, h) in [(cx, top - 21.0, 4.0, 16.0), (cx - 4.0, top - 16.0, 3.0, 2.0), (cx - 4.0, top - 20.0, 2.0, 5.0), (cx + 4.0, top - 14.0, 3.0, 2.0), (cx + 5.0, top - 18.0, 2.0, 5.0)] {
                    self.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, 0x24401a, 1.0)?;
                    self.rect(x, y, w, h, 0x4a9a4a, 1.0)?;
                }
                self.rect(cx + 1.0, top - 21.0, 1.0, 14.0, 0x6ab86a, 1.0)?;
                self.rect(cx + 1.0, top - 23.0, 2.0, 2.0, 0xf06a9a, 1.0)?;
            }
            Style::Galaxy => {
                self.stone(left - 9.0, top - 6.0, 11.0, 6.0, 0x4a4468, 0x120f20)?;
                self.stone(right - 2.0, top - 6.0, 11.0, 6.0, 0x4a4468, 0x120f20)?;
                // Cụm pha lê phát sáng.
                for (x, h, tone) in [(left - 5.0, 10.0, 0xb08af8), (left - 2.0, 6.0, 0x7ae0f8), (right + 1.0, 12.0, 0x7ae0f8), (right + 5.0, 8.0, 0xf08ae0)] {
                    let glow = (self.now * 2.0 + x * 0.1).sin() * 0.15 + 0.25;
                    self.canvas.fill_circle(x + 1.0, top - 6.0 - h / 2.0, h * 0.7, &self.solid(tone, glow)?);
                    self.rect(x, top - 6.0 - h, 3.0, h, tone, 1.0)?;
                    self.rect(x + 1.0, top - 7.0 - h, 1.0, 1.0, tone, 1.0)?;
                    self.rect(x, top - 6.0 - h, 1.0, h, 0xffffff, 0.6)?;
                }
            }
            Style::Lava => {
                for (x, y, w, h) in [(left - 9.0, top - 7.0, 11.0, 7.0), (left + 1.0, top - 4.0, 6.0, 5.0), (right - 4.0, top - 5.0, 8.0, 6.0), (right + 3.0, top - 9.0, 9.0, 9.0)] {
                    self.stone(x, y, w, h, 0x2e2828, 0x0c0808)?;
                    let glow = (self.now * 2.0 + x).sin() * 0.3 + 0.6;
                    self.rect(x + 2.0, y + h - 2.0, w - 4.0, 1.0, 0xff6a20, glow)?;
                }
                // Khói bốc lên.
                for i in 0..5 {
                    let k = (self.now * 0.25 + i as f32 / 5.0) % 1.0;
                    let x = left + 30.0 + hash(i) * (right - left - 60.0) + (k * 6.0 + i as f32).sin() * 3.0;
                    self.canvas.fill_circle(x, top - 4.0 - k * 40.0, 2.0 + k * 4.0, &self.solid(0x5a5050, 0.25 * (1.0 - k))?);
                }
            }
        }
        Ok(())
    }

    /// Hiệu ứng bay lơ lửng phủ trên cùng: đom đóm, tuyết, cánh hoa, lá tre, bụi sao, tàn lửa, hơi nước.
    pub(super) fn ambient(&self) -> Result<()> {
        let (left, right, top, _) = self.bounds();
        let w = right - left + 30.0;
        let x0 = left - 10.0;
        let t = self.now;
        match self.style {
            Style::Swamp => {
                let n = if self.night { 10 } else { 4 };
                for i in 0..n {
                    let x = x0 + hash(i) * w + (t * 0.7 + i as f32).sin() * 8.0;
                    let y = top - 10.0 - hash(i + 9) * 40.0 + (t * 0.9 + i as f32 * 2.0).cos() * 5.0;
                    let k = ((t * 3.0 + i as f32 * 1.7).sin() * 0.5 + 0.5).powi(2);
                    self.canvas.fill_circle(x, y, 2.5, &self.solid(0xe0ff70, 0.25 * k)?);
                    self.rect(x.round(), y.round(), 1.0, 1.0, 0xf0ffa0, 0.4 + 0.6 * k)?;
                }
            }
            Style::Ice => {
                for i in 0..18 {
                    let k = (t * (0.08 + hash(i) * 0.06) + hash(i + 30)) % 1.0;
                    let x = x0 + hash(i + 60) * w + (t + i as f32).sin() * 3.0;
                    self.rect(x.round(), (top - 90.0 + k * 90.0).round(), 1.0, 1.0, 0xffffff, 0.9)?;
                }
            }
            Style::Sakura => {
                for i in 0..14 {
                    let k = (t * (0.07 + hash(i) * 0.05) + hash(i + 30)) % 1.0;
                    let x = x0 + hash(i + 60) * w - k * 20.0 + (t * 1.3 + i as f32).sin() * 4.0;
                    let tone = if i % 2 == 0 { 0xf8b8d0 } else { 0xf090b4 };
                    self.rect(x.round(), (top - 80.0 + k * 80.0).round(), 2.0, 1.0, tone, 1.0)?;
                }
            }
            Style::Bamboo => {
                for i in 0..4 {
                    let k = (t * 0.06 + hash(i + 30)) % 1.0;
                    let x = x0 + hash(i + 60) * w + (t * 1.1 + i as f32).sin() * 6.0;
                    self.rect(x.round(), (top - 90.0 + k * 90.0).round(), 4.0, 1.0, 0x7ab84a, 1.0)?;
                }
            }
            Style::Galaxy => {
                for i in 0..16 {
                    let k = ((t * (0.6 + hash(i) * 1.2) + hash(i + 7) * 6.0).sin() * 0.5 + 0.5).powi(3);
                    let x = x0 + hash(i + 20) * w;
                    let y = top - 8.0 - hash(i + 50) * 70.0 - (t * 2.0 + hash(i) * 30.0) % 10.0;
                    self.rect(x.round(), y.round(), 1.0, 1.0, [0xffffff, 0xd8c8ff, 0xa8e0ff][(i % 3) as usize], k)?;
                }
            }
            Style::Lava => {
                for i in 0..12 {
                    let k = (t * (0.2 + hash(i) * 0.25) + hash(i + 30)) % 1.0;
                    let x = left + hash(i + 60) * (right - left) + (t * 2.0 + i as f32).sin() * 3.0;
                    let tone = if i % 3 == 0 { 0xffe070 } else { 0xff7a2a };
                    self.rect(x.round(), (top - 2.0 - k * 60.0).round(), 1.0, 1.0, tone, 1.0 - k)?;
                }
            }
            Style::Falls => {
                for i in 0..8 {
                    let k = (t * 0.3 + hash(i)) % 1.0;
                    let x = right - 20.0 + hash(i + 9) * 24.0 + k * 6.0;
                    self.canvas.fill_circle(x, top - 4.0 - k * 14.0, 1.5 + k * 3.0, &self.solid(0xffffff, 0.25 * (1.0 - k))?);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Sàn gỗ chỗ pet ngồi: ván có đinh, chìa ra một chút trên mép ao. Hồ ngân hà, dung nham thì sàn đá sẫm; hồ băng thì
    /// sàn gỗ phủ tuyết.
    pub(super) fn dock(&self) -> Result<()> {
        let (left, right) = (self.x(self.s.spot) - 28.0, self.x(self.s.pond.left) + 3.0);
        let floor = self.y(self.s.pond.floor);
        let (wood, light, dark, nail) = match self.style {
            Style::Galaxy => (0x3a3456, 0x5a5480, 0x1e1a30, 0x8a6ad0),
            Style::Lava => (0x3a3434, 0x5a5050, 0x1a1414, 0xff6a20),
            Style::Bamboo => (0x9a9a4a, 0xc0c070, 0x6a6a2a, 0x4a4a1a),
            _ => (0x9a6a3e, 0xc08a52, 0x6a4526, 0x3e2a18),
        };
        self.rect(left, floor - 5.0, right - left, 5.0, wood, 1.0)?;
        self.rect(left, floor - 5.0, right - left, 1.0, if self.style == Style::Ice { 0xffffff } else { light }, 1.0)?;
        self.rect(left, floor - 1.0, right - left, 1.0, dark, 1.0)?;
        let mut x = left + 7.0;
        while x < right - 2.0 {
            self.rect(x, floor - 4.0, 1.0, 3.0, dark, 1.0)?;
            self.rect(x - 3.0, floor - 3.0, 1.0, 1.0, nail, 0.8)?;
            x += 8.0;
        }
        Ok(())
    }

    /// Cần câu từ gốc `base` tới ngọn `tip` theo kiểu cần: cán, thân, ngọn thon dần, hoạ tiết riêng.
    pub(super) fn draw_rod(&self, base: (f32, f32), tip: (f32, f32)) -> Result<()> {
        let c = self.canvas;
        let (grip, body, end, _) = self.rod.colors();
        let at = |k: f32| (base.0 + (tip.0 - base.0) * k, base.1 + (tip.1 - base.1) * k);
        // Viền sẫm cho cần nổi trên nền sáng tối.
        c.line(at(0.0), at(1.0), &self.solid(0x1a1410, 0.5)?, 2.6);
        c.line(at(0.0), at(0.16), &self.solid(grip, 1.0)?, 3.0);
        c.line(at(0.16), at(0.6), &self.solid(body, 1.0)?, 2.0);
        c.line(at(0.6), at(1.0), &self.solid(end, 1.0)?, 1.2);
        let t = self.now;
        match self.rod {
            Rod::Bamboo => {
                for k in [0.25, 0.38, 0.5, 0.62, 0.74, 0.86] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 1.3, &self.solid(0x6a7a2a, 1.0)?);
                }
            }
            Rod::Lacquer | Rod::Dragon => {
                for k in [0.16, 0.3, 0.45, 0.6] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 1.4, &self.solid(0xe0b040, 1.0)?);
                }
            }
            Rod::Carbon => {
                c.line(at(0.2), at(0.95), &self.solid(0xffffff, 0.5)?, 0.5);
            }
            Rod::Candy => {
                let mut k = 0.0;
                while k < 1.0 {
                    c.line(at(k), at((k + 0.05).min(1.0)), &self.solid(0xf4f0ec, 1.0)?, if k < 0.6 { 2.0 } else { 1.2 });
                    k += 0.1;
                }
            }
            Rod::Sakura => {
                for k in [0.12, 0.98] {
                    let (x, y) = at(k);
                    for (dx, dy) in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
                        c.fill_circle(x + dx, y + dy, 1.2, &self.solid(0xf8b8d0, 1.0)?);
                    }
                    c.fill_circle(x, y, 0.8, &self.solid(0xffe060, 1.0)?);
                }
            }
            Rod::Coral => {
                for (k, side) in [(0.3, 1.0), (0.45, -1.0), (0.6, 1.0)] {
                    let (x, y) = at(k);
                    c.line((x, y), (x + 3.0 * side, y - 3.0), &self.solid(0xf8a088, 1.0)?, 1.0);
                }
            }
            Rod::Silver | Rod::Gold | Rod::Jade | Rod::Crystal => {
                // Ánh sáng chạy dọc cần.
                let k = (t * 0.5) % 1.4;
                if k < 1.0 {
                    c.line(at((k - 0.06).max(0.0)), at(k), &self.solid(0xffffff, 0.8)?, 1.4);
                }
                if self.rod == Rod::Crystal {
                    let (x, y) = at(1.0);
                    c.fill_circle(x, y, 3.0 + (t * 3.0).sin(), &self.solid(0x9ae8ff, 0.35)?);
                }
                if self.rod == Rod::Gold {
                    for i in 0..3 {
                        let k = ((t * 0.7 + i as f32 * 0.33) % 1.0) * 0.9;
                        let (x, y) = at(k);
                        let a = ((t * 5.0 + i as f32 * 2.0).sin() * 0.5 + 0.5) * 0.9;
                        self.rect(x.round() - 1.0, y.round() - 3.0, 3.0, 1.0, 0xfff0a0, a)?;
                        self.rect(x.round(), y.round() - 4.0, 1.0, 3.0, 0xfff0a0, a)?;
                    }
                }
            }
            Rod::Wood => {}
        }
        if self.rod == Rod::Dragon {
            // Lửa nhỏ bập bùng ở ngọn.
            let (x, y) = at(1.0);
            for i in 0..3 {
                let h = 3.0 + (t * 12.0 + i as f32 * 2.0).sin().abs() * 3.0;
                let tone = [0xffe070, 0xff9a2a, 0xe03a1a][i];
                c.fill_ellipse(x, y - h / 2.0, 1.8 - i as f32 * 0.3, h / 2.0 + i as f32, &self.solid(tone, 0.85)?);
            }
        }
        // Giá cắm cần.
        self.rect(base.0 - 1.5, base.1, 3.0, 5.0, 0x4a3320, 1.0)
    }
}
