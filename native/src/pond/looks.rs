//! Kiểu hồ và kiểu cần câu (cửa hàng bán; cần chỉ để làm đẹp, mỗi kiểu hồ có hai loài cá riêng): bảng màu nước, bờ, đáy; đồ trang trí phía sau, dưới nước,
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
    /// Ruộng lúa: khóm lúa trổ bông giữa nước, cò trắng đứng bờ, chuồn chuồn bay.
    Rice,
    /// Ao ngày Tết: cây mai vàng treo đèn lồng, bánh chưng trên bờ, cánh mai rơi, bao lì xì nổi, pháo hoa.
    Tet,
    /// Hồ thu: cây phong lá đỏ, cỏ úa, lá rơi, lá nổi trên mặt nước.
    Autumn,
    /// Hồ kẹo: nước soda dâu, bờ bánh quy, kẹo mút, kẹo gậy, kẹo dẻo nổi, bọt soda.
    Candy,
    /// Hồ ma: cây khô, bia mộ, bí ngô mặt cười, sương xanh, ma trơi, dơi bay.
    Spooky,
    /// Rừng rậm: cây cổ thụ có dây leo rủ, hoa dâm bụt, ếch ngồi lá sen, bướm xanh.
    Jungle,
}

impl Style {
    pub const ALL: [Self; 18] = [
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
        Self::Rice,
        Self::Tet,
        Self::Autumn,
        Self::Candy,
        Self::Spooky,
        Self::Jungle,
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
            Self::Rice => "rice",
            Self::Tet => "tet",
            Self::Autumn => "autumn",
            Self::Candy => "candy",
            Self::Spooky => "spooky",
            Self::Jungle => "jungle",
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
            Self::Rice => p((0x8cc4a8, 0x4a7a5a), (0x4a7262, 0x1a2e24), 0x8a6a3e, 0x6a4e2a, 0x3a2814, 0x7a6a4a, 0x6a9a3a, 0xe8f4d8),
            Self::Tet => p((0x74d0d4, 0x2a6e96), (0x3e7890, 0x162e4c), 0x8a5e36, 0x6a4426, 0x3a2414, 0xd8c08a, 0x4f8f4a, 0xfff4d0),
            Self::Autumn => p((0x7ab8c4, 0x2e5a7a), (0x44708a, 0x162a44), 0x8a5e36, 0x6a4426, 0x3a2414, 0xc8a878, 0x7a8a3a, 0xfff0d8),
            Self::Candy => p((0xf8a8c8, 0xc8508a), (0xa86890, 0x4a1a3a), 0xd8a060, 0xb07a3a, 0x5a3a1a, 0xf0d8e0, 0x8ad8a8, 0xfff0f8),
            Self::Spooky => p((0x5a8a7a, 0x1e3a34), (0x3a5a52, 0x0c1a18), 0x4a4038, 0x342c26, 0x141010, 0x3a3a30, 0x3a5a3a, 0xb8f0d0),
            Self::Jungle => p((0x5ac0a0, 0x1e6a5a), (0x2e6a5a, 0x0e2a24), 0x6a4a2a, 0x4a321a, 0x24180c, 0x8a7a50, 0x3a9a3a, 0xd8fff0),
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

/// Kiểu cần câu: mỗi cây một dáng, một hoạ tiết, một kiểu phao riêng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Rod {
    /// Cần gỗ cán bọc lie; phao bóng đỏ trắng.
    #[default]
    Wood,
    /// Cần tre có đốt, lá buộc ở ngọn; phao cọng lông.
    Bamboo,
    /// Sơn đỏ đai vàng, tua rua ở cán; phao đèn lồng (đêm thì sáng).
    Lantern,
    /// Máy câu carbon: guồng quay lúc kéo, khoen dẫn dây; phao que cam trắng.
    Pro,
    /// Cần vàng, đá quý ở cán, lấp lánh; phao đồng xu xoay.
    Gold,
    /// Đỏ đai vàng, đầu rồng phun lửa ở ngọn; phao ngọc trai phát sáng.
    Dragon,
    /// Kẹo gậy sọc đỏ trắng, đuôi cong; phao kẹo mút xoắn.
    Candy,
    /// Hồng, hoa anh đào dọc thân; phao bông anh đào.
    Sakura,
    /// Cà rốt: thân cam, chùm lá ở đuôi; phao củ cải.
    Carrot,
    /// San hô có nhánh; phao sao biển.
    Coral,
    /// Các khúc pha lê phát sáng; phao viên kim cương.
    Crystal,
    /// Xanh đêm, trăng ở cán, sao ở ngọn; phao ngôi sao.
    Star,
    /// Cần vàng chanh; phao vịt cao su.
    Duck,
    /// Chổi phù thuỷ: cán gỗ, chùm rơm ở đuôi, nơ tím; phao bí ngô (đêm thì mắt sáng).
    Broom,
    /// Cần Noel: xanh lá thông, dây đèn nhấp nháy, nơ đỏ, chuông ở ngọn; phao quả châu.
    Xmas,
    /// Cần cầu vồng: bảy khúc màu, ánh sáng chạy dọc; phao đám mây nhỏ có cầu vồng.
    Rainbow,
    /// Cần trêu mèo: que hồng, chùm lông vũ và chuông ở ngọn; phao cuộn len.
    Cat,
    /// Cần hướng dương: thân xanh có lá, bông hướng dương ở ngọn; phao chú ong vỗ cánh.
    Sunflower,
    /// Cần sấm sét: tím đậm, tia sét chớp dọc thân; phao quả cầu điện.
    Thunder,
    /// Cần băng giá: xanh băng, nhũ băng rủ dưới thân, hơi lạnh; phao bông tuyết.
    Frost,
    /// Cần âm nhạc: sọc phím đàn, nốt nhạc bay lên từ ngọn; phao nốt nhạc.
    Music,
}

impl Rod {
    pub const ALL: [Self; 21] = [
        Self::Wood,
        Self::Bamboo,
        Self::Lantern,
        Self::Pro,
        Self::Gold,
        Self::Dragon,
        Self::Candy,
        Self::Sakura,
        Self::Carrot,
        Self::Coral,
        Self::Crystal,
        Self::Star,
        Self::Duck,
        Self::Broom,
        Self::Xmas,
        Self::Rainbow,
        Self::Cat,
        Self::Sunflower,
        Self::Thunder,
        Self::Frost,
        Self::Music,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::Bamboo => "bamboo",
            Self::Lantern => "lantern",
            Self::Pro => "pro",
            Self::Gold => "gold",
            Self::Dragon => "dragon",
            Self::Candy => "candy",
            Self::Sakura => "sakura",
            Self::Carrot => "carrot",
            Self::Coral => "coral",
            Self::Crystal => "crystal",
            Self::Star => "star",
            Self::Duck => "duck",
            Self::Broom => "broom",
            Self::Xmas => "xmas",
            Self::Rainbow => "rainbow",
            Self::Cat => "cat",
            Self::Sunflower => "sunflower",
            Self::Thunder => "thunder",
            Self::Frost => "frost",
            Self::Music => "music",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.key() == key)
    }

    /// Màu cán (chỗ cầm), thân, ngọn.
    fn colors(self) -> (u32, u32, u32) {
        match self {
            Self::Wood => (0xb08a5a, 0x5e3f22, 0x7a5532),
            Self::Bamboo => (0x8a7a3a, 0xa8b45a, 0xc0c870),
            Self::Lantern => (0x2a1a14, 0xb02a24, 0xd04a3a),
            Self::Pro => (0x2a2c30, 0x222428, 0x3a3c42),
            Self::Gold => (0x6a4a1a, 0xd8a830, 0xf0cc5a),
            Self::Dragon => (0x3a1a10, 0xc02818, 0xe04a20),
            Self::Candy => (0xd8303a, 0xd8303a, 0xd8303a),
            Self::Sakura => (0x7a4a3a, 0xe890b0, 0xf8c0d4),
            Self::Carrot => (0xd86a1a, 0xf08a2a, 0xf8a040),
            Self::Coral => (0x8a4a3a, 0xf07a5a, 0xf8a088),
            Self::Crystal => (0x6a8ab0, 0xa8e0f8, 0xd8f4ff),
            Self::Star => (0x1a2048, 0x2a3270, 0x4a58a8),
            Self::Duck => (0xe8c020, 0xf8d838, 0xfce870),
            Self::Broom => (0x4a2e1a, 0x7a5a3a, 0x8a6a48),
            Self::Xmas => (0x1e5a2e, 0x2e7a3e, 0x4a9a5a),
            Self::Rainbow => (0xe04a4a, 0xf0c040, 0x5a8ae0),
            Self::Cat => (0x6a4a8a, 0xf0a0c0, 0xf8c8dc),
            Self::Sunflower => (0x3a6a2a, 0x5a9a3a, 0x7ab84a),
            Self::Thunder => (0x1e1430, 0x3a2a6a, 0x5a48a0),
            Self::Frost => (0x4a7aa0, 0x9ad4f0, 0xd8f4ff),
            Self::Music => (0x1a1a1e, 0xf4f0e8, 0x2a2a30),
        }
    }
}

/// Ruộng lúa: chỗ các khóm lúa (phần bề ngang ao).
const RICE: [f32; 4] = [0.14, 0.3, 0.7, 0.86];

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
            Style::Rice => {
                // Gốc lúa chìm dưới nước, ốc bò dưới bùn.
                for fx in RICE {
                    let x = (left + w * fx).round();
                    for dx in [-2.0, 0.0, 2.0] {
                        self.rect(x + dx, top + 1.0, 1.0, floor - top - 4.0, 0x4a7a3a, 0.45)?;
                    }
                }
                for fx in [0.22, 0.58] {
                    let x = (left + w * fx).round();
                    self.rect(x, floor - 5.0, 3.0, 2.0, 0x5a4636, 1.0)?;
                    self.px(x + 1.0, floor - 5.0, 0x8a7458)?;
                }
            }
            Style::Candy => {
                // Bọt soda nổi lên, cốm màu rắc dưới đáy.
                for i in 0..12 {
                    let k = (t * (0.25 + hash(i) * 0.2) + hash(i + 5)) % 1.0;
                    let x = left + 6.0 + hash(i + 11) * (w - 12.0) + (t * 2.0 + i as f32).sin();
                    let y = floor - 5.0 - k * (floor - top - 6.0);
                    self.rect(x.round(), y.round(), 1.0, 1.0, 0xffffff, 0.75 - k * 0.35)?;
                }
                for i in 0..14 {
                    let x = left + 4.0 + hash(i + 40) * (w - 8.0);
                    let tone = [0xf04a6a, 0x4ab0f0, 0xf0d040, 0x6ad06a][(i % 4) as usize];
                    self.rect(x.round(), floor - 4.0 + (i % 2) as f32, 2.0, 1.0, tone, 1.0)?;
                }
            }
            Style::Spooky => {
                // Bộ xương cá nằm dưới đáy.
                let (x, y) = ((left + w * 0.62).round(), floor - 6.0);
                let bone = 0xd8d4c0;
                self.rect(x, y, 12.0, 1.0, bone, 0.8)?;
                for i in 0..4 {
                    self.rect(x + 2.0 + i as f32 * 2.0, y - 2.0, 1.0, 5.0, bone, 0.8)?;
                }
                self.rect(x + 12.0, y - 2.0, 4.0, 4.0, bone, 0.8)?;
                self.px(x + 14.0, y - 1.0, 0x1e3a34)?;
                self.rect(x - 2.0, y - 2.0, 1.0, 2.0, bone, 0.8)?;
                self.rect(x - 2.0, y + 1.0, 1.0, 2.0, bone, 0.8)?;
                self.rect(x - 1.0, y, 1.0, 1.0, bone, 0.8)?;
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
            Style::Rice => {
                // Khóm lúa trổ bông, ngọn lúa nghiêng theo gió.
                for (i, fx) in RICE.into_iter().enumerate() {
                    let x = (left + w * fx).round();
                    for (j, (dx, h)) in [(-3.0, 12.0), (-1.0, 16.0), (1.0, 14.0), (3.0, 11.0)].into_iter().enumerate() {
                        let sway = ((self.now * 1.2 + i as f32 + j as f32 * 0.6).sin() * 1.0).round();
                        let stem = if j % 2 == 0 { 0x6aa83a } else { 0x4a8a2a };
                        let half = (h / 2.0_f32).round();
                        self.rect(x + dx, top - half + 2.0, 1.0, half, stem, 1.0)?;
                        self.rect(x + dx + sway, top - h + 2.0, 1.0, h - half, stem, 1.0)?;
                        self.rect(x + dx + sway, top - h - 2.0, 1.0, 4.0, 0xd8b440, 1.0)?;
                        self.px(x + dx + sway + if dx < 0.0 { -1.0 } else { 1.0 }, top - h + 1.0, 0xc89a30)?;
                    }
                }
            }
            Style::Tet => {
                for i in 0..8 {
                    let x = left + (hash(i + 5) * w + self.now * 1.2).rem_euclid(w);
                    self.rect(x.round(), top - 1.0, 2.0, 1.0, if i % 2 == 0 { 0xf8d040 } else { 0xf0b020 }, 1.0)?;
                }
                // Bao lì xì trôi trên mặt nước.
                let bob = ((self.now * 1.2).sin() * 0.6).round();
                let x = (left + w * 0.3).round();
                self.rect(x - 1.0, top - 4.0 + bob, 8.0, 6.0, 0x6a1010, 1.0)?;
                self.rect(x, top - 3.0 + bob, 6.0, 4.0, 0xd82a2a, 1.0)?;
                self.rect(x + 2.0, top - 2.0 + bob, 2.0, 2.0, 0xf0c040, 1.0)?;
            }
            Style::Autumn => {
                for i in 0..6 {
                    let x = (left + (hash(i + 21) * w + self.now * (0.8 + hash(i) * 0.8)).rem_euclid(w - 4.0)).round();
                    let bob = ((self.now * 1.3 + i as f32).sin() * 0.5).round();
                    let tone = [0xd8482a, 0xf08a2a, 0xe8b83a][(i % 3) as usize];
                    self.rect(x, top - 1.0 + bob, 3.0, 1.0, tone, 1.0)?;
                    self.px(x + 1.0, top - 2.0 + bob, tone)?;
                }
            }
            Style::Candy => {
                // Kẹo dẻo trắng, hồng nổi lềnh bềnh.
                for (i, fx) in [0.28, 0.55, 0.8].into_iter().enumerate() {
                    let bob = ((self.now * 1.1 + i as f32 * 2.0).sin() * 0.6).round();
                    let x = (left + w * fx).round();
                    let tone = if i % 2 == 0 { 0xfff4f8 } else { 0xffc8dc };
                    self.rect(x - 1.0, top - 5.0 + bob, 7.0, 7.0, 0xb07a8a, 1.0)?;
                    self.rect(x, top - 4.0 + bob, 5.0, 5.0, tone, 1.0)?;
                    self.rect(x, top - 4.0 + bob, 5.0, 1.0, 0xffffff, 1.0)?;
                }
            }
            Style::Spooky => {
                // Sương xanh trôi sát mặt nước.
                let puff = self.solid(0xa8f0c8, 0.18)?;
                for i in 0..6 {
                    let x = left - 10.0 + (self.now * 3.0 + i as f32 * 41.0) % (w + 20.0);
                    self.canvas.fill_ellipse(x, top - 2.0 + (i % 2) as f32 * 2.0, 12.0, 3.0, &puff);
                }
            }
            Style::Jungle => {
                self.pad(left + w * 0.35, 12.0, top, green)?;
                let y = self.pad(left + w * 0.78, 18.0, top, green)?;
                self.frog((left + w * 0.78).round(), y)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Ếch ngồi trên lá sen (`y`: mặt lá): thỉnh thoảng chớp mắt, phồng má.
    fn frog(&self, x: f32, y: f32) -> Result<()> {
        let (edge, body, light) = (0x1e3a12, 0x5aa83a, 0x9ad468);
        let t = self.now;
        self.rect(x - 4.0, y - 5.0, 9.0, 5.0, edge, 1.0)?;
        self.rect(x - 3.0, y - 5.0, 7.0, 4.0, body, 1.0)?;
        self.rect(x - 3.0, y - 2.0, 7.0, 1.0, light, 1.0)?;
        self.px(x - 4.0, y - 1.0, body)?;
        self.px(x + 4.0, y - 1.0, body)?;
        let blink = t % 4.0 < 0.15;
        for dx in [-3.0, 2.0] {
            self.rect(x + dx - 1.0, y - 8.0, 4.0, 4.0, edge, 1.0)?;
            self.rect(x + dx, y - 7.0, 2.0, 2.0, if blink { body } else { 0xffffff }, 1.0)?;
            if !blink {
                self.px(x + dx + 1.0, y - 6.0, 0x101010)?;
            }
        }
        if t % 3.0 < 0.6 {
            let k = ((t % 3.0) / 0.6 * PI).sin();
            self.canvas.fill_ellipse(x + 1.0, y - 1.5, 2.0 + k, 1.0 + k, &self.solid(0xe8f0a0, 0.9)?);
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
            Style::Tet => self.apricot_tree(right + 8.0, top)?,
            Style::Autumn => {
                // Cây phong bên phải: tán tròn đỏ cam, đốm lá nhiều màu.
                let (bark, dark) = (0x5a3a26, 0x2e1c12);
                let x = right + 2.0;
                self.rect(x - 1.0, top - 58.0, 7.0, 58.0, dark, 1.0)?;
                self.rect(x, top - 58.0, 5.0, 58.0, bark, 1.0)?;
                self.rect(x + 1.0, top - 58.0, 1.0, 58.0, 0x7a5236, 1.0)?;
                for j in 0..22 {
                    self.rect(x - j as f32, top - 50.0 + j as f32 * 0.3, 2.0, 2.0, bark, 1.0)?;
                }
                for (cx, cy, r) in [(x - 22.0, top - 66.0, 12.0), (x - 4.0, top - 76.0, 15.0), (x + 10.0, top - 64.0, 9.0)] {
                    self.canvas.fill_circle(cx, cy, r + 1.0, &self.solid(0x6a1e12, 1.0)?);
                    self.canvas.fill_circle(cx, cy, r, &self.solid(0xc8462a, 1.0)?);
                }
                for i in 0..60 {
                    let cx = x - 32.0 + hash(i + 7) * 48.0;
                    let cy = top - 90.0 + hash(i + 140) * 34.0 + (cx - x).abs() * 0.15;
                    let tone = [0xe8642a, 0xf09a30, 0xa82a1e, 0xe8c040, 0xd83a24][(i % 5) as usize];
                    self.rect(cx.round(), cy.round(), 3.0, 2.0, tone, 1.0)?;
                }
            }
            Style::Spooky => {
                // Cây khô trụi lá, cành ngoằn ngoèo.
                let (bark, dark) = (0x3a3430, 0x141010);
                let x = right + 5.0;
                for j in 0..64 {
                    let k = j as f32 / 63.0;
                    let tx = (x + (k * PI * 1.5).sin() * 3.0 - k * 4.0).round();
                    self.rect(tx - 1.0, top - j as f32, 5.0, 1.0, dark, 1.0)?;
                    self.rect(tx, top - j as f32, 3.0, 1.0, bark, 1.0)?;
                }
                for (from, len, dir, rise) in
                    [((x - 2.0, top - 44.0), 28, -1.0, 0.5), ((x - 3.0, top - 60.0), 20, -1.0, 0.9), ((x + 2.0, top - 52.0), 14, 1.0, 0.8), ((x - 1.0, top - 30.0), 16, -1.0, 0.2)]
                {
                    let mut end = from;
                    for s in 0..len {
                        let k = s as f32;
                        end = (from.0 + dir * k, from.1 - k * rise + (k * 0.5).sin() * 1.5);
                        self.rect(end.0.round(), end.1.round(), 1.0, if s < len / 2 { 2.0 } else { 1.0 }, dark, 1.0)?;
                    }
                    // Hai nhánh con chĩa ra ở đầu cành.
                    for (dx, dy) in [(dir * 3.0, -4.0), (dir * 4.0, 1.0)] {
                        self.canvas.line(end, (end.0 + dx, end.1 + dy), &self.solid(dark, 1.0)?, 1.0);
                    }
                }
            }
            Style::Jungle => {
                // Cây cổ thụ bên phải, tán lá rậm, dây leo rủ xuống ao.
                let x = right + 8.0;
                self.rect(x - 1.0, top - 96.0, 9.0, 96.0, 0x24180c, 1.0)?;
                self.rect(x, top - 96.0, 7.0, 96.0, 0x5a3e22, 1.0)?;
                self.rect(x + 1.0, top - 96.0, 2.0, 96.0, 0x7a5632, 1.0)?;
                for (mx, my) in [(x, top - 30.0), (x + 3.0, top - 52.0), (x + 1.0, top - 74.0)] {
                    self.rect(mx, my, 4.0, 3.0, 0x4a8a3a, 1.0)?;
                }
                for (cx, cy, r) in [(x - 46.0, top - 94.0, 10.0), (x - 30.0, top - 100.0, 13.0), (x - 11.0, top - 104.0, 14.0), (x + 5.0, top - 97.0, 8.0)] {
                    self.canvas.fill_circle(cx, cy, r + 1.0, &self.solid(0x123a16, 1.0)?);
                    self.canvas.fill_circle(cx, cy, r, &self.solid(0x2e7a2e, 1.0)?);
                    self.canvas.fill_circle(cx - r * 0.3, cy - r * 0.3, r * 0.5, &self.solid(0x4a9a3a, 1.0)?);
                }
                for (i, (vx, len)) in [(x - 44.0, 52.0), (x - 30.0, 66.0), (x - 18.0, 42.0), (x - 6.0, 58.0)].into_iter().enumerate() {
                    for j in 0..len as i32 {
                        let k = j as f32 / len;
                        let sway = ((self.now * 0.8 + i as f32).sin() * 2.0 * k).round();
                        let y = top - 90.0 + j as f32;
                        self.rect(vx + sway, y, 1.0, 1.0, 0x3a7a2a, 1.0)?;
                        if j % 6 == 3 {
                            let dx = if (j / 6) % 2 == 0 { -2.0 } else { 1.0 };
                            self.rect(vx + sway + dx, y, 2.0, 1.0, 0x5ab84a, 1.0)?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Cây mai vàng (Ao ngày Tết): thân cong, ba cành chìa ra, hoa năm cánh, một đèn lồng đỏ treo trên cành.
    fn apricot_tree(&self, x: f32, top: f32) -> Result<()> {
        let (bark, dark) = (0x5a3a26, 0x2e1c12);
        for j in 0..56 {
            let k = j as f32 / 55.0;
            let tx = (x - (k * PI).sin() * 5.0 - k * 4.0).round();
            self.rect(tx - 1.0, top - j as f32, 5.0, 1.0, dark, 1.0)?;
            self.rect(tx, top - j as f32, 3.0, 1.0, bark, 1.0)?;
        }
        let branches = [((x - 4.0, top - 48.0), (x - 40.0, top - 62.0)), ((x - 2.0, top - 30.0), (x - 32.0, top - 38.0)), ((x - 5.0, top - 54.0), (x + 8.0, top - 70.0))];
        let at = |(from, to): ((f32, f32), (f32, f32)), k: f32| (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k - (k * PI).sin() * 3.0);
        for branch in branches {
            for s in 0..24 {
                let k = s as f32 / 23.0;
                let (bx, by) = at(branch, k);
                self.rect(bx.round(), by.round(), 2.0, if k < 0.5 { 2.0 } else { 1.0 }, bark, 1.0)?;
            }
        }
        // Đèn lồng treo ở cành dưới, đung đưa; đêm thì sáng.
        let (lx, ly) = at(branches[1], 0.7);
        let sway = (self.now * 1.2).sin();
        self.canvas.line((lx, ly + 1.0), (lx + sway, ly + 6.0), &self.solid(0x3a2414, 1.0)?, 0.6);
        let cx = (lx + sway).round();
        let ly = ly.round();
        if self.night {
            self.canvas.fill_circle(cx, ly + 10.0, 8.0, &self.solid(0xff9a40, 0.18)?);
        }
        self.rect(cx - 2.0, ly + 6.0, 4.0, 1.0, 0xe0b040, 1.0)?;
        self.rect(cx - 3.0, ly + 7.0, 6.0, 5.0, 0x8a1410, 1.0)?;
        self.rect(cx - 2.0, ly + 7.0, 4.0, 5.0, 0xd8302a, 1.0)?;
        self.rect(cx - 1.0, ly + 8.0, 1.0, 3.0, 0xf06a5a, 1.0)?;
        self.rect(cx - 2.0, ly + 12.0, 4.0, 1.0, 0xe0b040, 1.0)?;
        self.rect(cx, ly + 13.0, 1.0, 3.0, 0xe0b040, 1.0)?;
        // Hoa mai nở dọc các cành.
        for i in 0..39u32 {
            let k = (0.15 + hash(i) * 0.9).min(1.0);
            let (bx, by) = at(branches[(i % 3) as usize], k);
            let (fx, fy) = ((bx + (hash(i + 50) - 0.5) * 8.0).round(), (by + (hash(i + 90) - 0.5) * 7.0).round());
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                self.px(fx + dx, fy + dy, if i % 3 == 0 { 0xfff0a0 } else { 0xf8d040 })?;
            }
            self.px(fx, fy, 0xe8801a)?;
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
            Style::Rice => {
                self.mound(left - 7.0, left + 3.0, top, grass.0, grass.1, grass.2)?;
                self.mound(right - 3.0, right + 9.0, top, grass.0, grass.1, grass.2)?;
                self.egret(right + 4.0, top - 5.0)?;
            }
            Style::Tet => {
                self.mound(left - 7.0, left + 3.0, top, grass.0, grass.1, grass.2)?;
                self.mound(right - 3.0, right + 9.0, top, grass.0, grass.1, grass.2)?;
                // Bánh chưng buộc lạt.
                let (bx, by) = (right - 3.0, top - 11.0);
                self.rect(bx - 1.0, by - 1.0, 8.0, 7.0, 0x1e3a12, 1.0)?;
                self.rect(bx, by, 6.0, 5.0, 0x3e8a32, 1.0)?;
                self.rect(bx, by, 6.0, 1.0, 0x5aa84a, 1.0)?;
                self.rect(bx + 2.0, by, 1.0, 5.0, 0xe8dca0, 1.0)?;
                self.rect(bx, by + 2.0, 6.0, 1.0, 0xe8dca0, 1.0)?;
            }
            Style::Autumn => {
                let (dry, light, edge) = (0xb8a040, 0xd8c060, 0x4a3a18);
                self.mound(left - 7.0, left + 3.0, top, dry, light, edge)?;
                self.mound(right - 3.0, right + 9.0, top, dry, light, edge)?;
                // Lá rụng thành đống trên bờ.
                for i in 0..14 {
                    let x = if i < 10 { right - 3.0 + hash(i + 3) * 11.0 } else { left - 7.0 + hash(i + 3) * 6.0 };
                    let tone = [0xc83a24, 0xe8642a, 0xf09a30][(i % 3) as usize];
                    self.rect(x.round(), top - 6.0 - (i % 2) as f32, 2.0, 1.0, tone, 1.0)?;
                }
            }
            Style::Candy => {
                let (cookie, light, edge) = (0xd8a060, 0xf0c888, 0x5a3a1a);
                self.mound(left - 7.0, left + 3.0, top, cookie, light, edge)?;
                self.mound(right - 3.0, right + 9.0, top, cookie, light, edge)?;
                for x in [left - 5.0, left - 1.0, right, right + 4.0, right + 7.0] {
                    self.px(x, top - 3.0, 0x5a3a1a)?;
                }
                // Kẹo dẻo trên bờ trái.
                self.rect(left - 7.0, top - 9.0, 6.0, 4.0, 0x1e5a2a, 1.0)?;
                self.rect(left - 6.0, top - 10.0, 4.0, 1.0, 0x1e5a2a, 1.0)?;
                self.rect(left - 6.0, top - 9.0, 4.0, 4.0, 0x4ac060, 1.0)?;
                self.px(left - 5.0, top - 8.0, 0xffffff)?;
                // Kẹo gậy cắm bờ phải.
                let cx = right - 2.0;
                for j in 0..12 {
                    self.rect(cx, top - 6.0 - j as f32, 2.0, 1.0, if (j / 2) % 2 == 0 { 0xd8303a } else { 0xffffff }, 1.0)?;
                }
                self.rect(cx - 2.0, top - 19.0, 3.0, 2.0, 0xffffff, 1.0)?;
                self.rect(cx - 3.0, top - 18.0, 2.0, 2.0, 0xd8303a, 1.0)?;
                self.rect(cx - 3.0, top - 16.0, 1.0, 1.0, 0xffffff, 1.0)?;
                // Kẹo mút vòng xoắn xoay chậm.
                let (lx, ly) = (right + 5.0, top - 5.0);
                self.rect(lx, ly - 14.0, 1.0, 14.0, 0xf8f4f0, 1.0)?;
                let (cx, cy) = (lx + 0.5, ly - 19.0);
                self.canvas.fill_circle(cx, cy, 5.6, &self.solid(0x8a2a4a, 1.0)?);
                self.canvas.fill_circle(cx, cy, 5.0, &self.solid(0xffffff, 1.0)?);
                for s in 0..16 {
                    let r = s as f32 * 0.3;
                    let ang = s as f32 * 0.8 + self.now * 1.5;
                    let tone = if s % 2 == 0 { 0xf0508a } else { 0x6ac0f0 };
                    self.rect((cx + ang.cos() * r - 0.5).round(), (cy + ang.sin() * r - 0.5).round(), 1.0, 1.0, tone, 1.0)?;
                }
            }
            Style::Spooky => {
                let (moss, light, edge) = (0x3a4a34, 0x4a5a40, 0x141a10);
                self.mound(left - 7.0, left + 3.0, top, moss, light, edge)?;
                self.mound(right - 3.0, right + 9.0, top, moss, light, edge)?;
                // Bia mộ có chữ thập.
                let (gx, gy) = (right - 1.0, top - 5.0);
                self.rect(gx - 1.0, gy - 12.0, 10.0, 12.0, 0x1a1a1e, 1.0)?;
                self.rect(gx, gy - 13.0, 8.0, 1.0, 0x1a1a1e, 1.0)?;
                self.rect(gx, gy - 11.0, 8.0, 11.0, 0x7a7a80, 1.0)?;
                self.rect(gx + 1.0, gy - 12.0, 6.0, 1.0, 0x7a7a80, 1.0)?;
                self.rect(gx + 1.0, gy - 11.0, 6.0, 1.0, 0x9a9aa0, 1.0)?;
                self.rect(gx + 3.0, gy - 10.0, 2.0, 7.0, 0x4a4a52, 1.0)?;
                self.rect(gx + 1.0, gy - 8.0, 6.0, 2.0, 0x4a4a52, 1.0)?;
                self.rect(gx, gy - 2.0, 3.0, 1.0, 0x4a6a3a, 1.0)?;
                self.pumpkin(left - 4.0, top - 8.5, 3.5, 3.0, true)?;
            }
            Style::Jungle => {
                let (lush, light, edge) = (0x3e9a3e, 0x6ac85a, 0x1a3a14);
                self.mound(left - 7.0, left + 3.0, top, lush, light, edge)?;
                self.mound(right - 3.0, right + 9.0, top, lush, light, edge)?;
                // Dương xỉ xoè lá.
                for (x, dir) in [(right + 2.0, -1.0), (right + 6.0, 1.0), (left - 5.0, -1.0)] {
                    for s in 0..10 {
                        let k = s as f32 / 9.0;
                        let (fx, fy) = ((x + dir * k * 8.0).round(), (top - 5.0 - (k * PI * 0.8).sin() * 9.0).round());
                        self.px(fx, fy, 0x3a8a32)?;
                        if s % 2 == 1 {
                            self.px(fx, fy - 1.0, 0x6ac85a)?;
                        }
                    }
                }
                self.flower(right + 4.0, top - 13.0, 1.6, 0xe0303a)?;
            }
        }
        Ok(())
    }

    /// Cò trắng đứng trên bờ (`y`: mặt đất), quay về phía ao; thỉnh thoảng cúi xuống mổ.
    fn egret(&self, x: f32, y: f32) -> Result<()> {
        let c = self.canvas;
        let dip = self.now % 6.0 > 5.2;
        let edge = self.solid(0x5a6a74, 1.0)?;
        let white = self.solid(0xffffff, 1.0)?;
        self.rect(x, y - 7.0, 1.0, 7.0, 0x2a2a2a, 1.0)?;
        self.rect(x + 2.0, y - 7.0, 1.0, 7.0, 0x2a2a2a, 1.0)?;
        c.fill_ellipse(x + 1.5, y - 10.0, 5.0, 3.2, &edge);
        c.fill_ellipse(x + 1.5, y - 10.0, 4.4, 2.6, &white);
        self.rect(x + 5.0, y - 11.0, 2.0, 1.0, 0xe8eef0, 1.0)?;
        let (hx, hy) = if dip { (x - 4.0, y - 8.0) } else { (x - 2.0, y - 18.0) };
        c.line((x - 1.0, y - 11.0), (hx + 1.0, hy + 1.0), &edge, 2.4);
        c.line((x - 1.0, y - 11.0), (hx + 1.0, hy + 1.0), &white, 1.4);
        c.fill_ellipse(hx, hy, 2.3, 1.9, &edge);
        c.fill_ellipse(hx, hy, 1.8, 1.4, &white);
        self.rect((hx - 5.0).round(), hy.round(), 3.0, 1.0, 0xe8b030, 1.0)?;
        self.px(hx - 1.0, hy - 1.0, 0x1a1a1a)
    }

    /// Bí ngô giữa ở (`cx`, `cy`), có múi; `face`: khoét mặt cười, đêm thì sáng vàng.
    fn pumpkin(&self, cx: f32, cy: f32, rx: f32, ry: f32, face: bool) -> Result<()> {
        let c = self.canvas;
        c.fill_ellipse(cx, cy, rx + 0.7, ry + 0.7, &self.solid(0x4a1e08, 1.0)?);
        c.fill_ellipse(cx, cy, rx, ry, &self.solid(0xe8741a, 1.0)?);
        c.fill_ellipse(cx, cy, rx * 0.35, ry, &self.solid(0xf89a3a, 1.0)?);
        let ridge = self.solid(0xb8501a, 1.0)?;
        for dx in [-0.55, 0.55] {
            c.line((cx + rx * dx, cy - ry * 0.75), (cx + rx * dx, cy + ry * 0.75), &ridge, 0.6);
        }
        self.rect((cx - 0.5).round(), (cy - ry - 2.0).round(), 1.0, 2.0, 0x4a7a2a, 1.0)?;
        if face {
            let glow = if self.night { 0xffe070 } else { 0x3a1a08 };
            self.rect((cx - rx * 0.5).round(), (cy - ry * 0.35).round(), 1.0, 1.0, glow, 1.0)?;
            self.rect((cx + rx * 0.5 - 1.0).round(), (cy - ry * 0.35).round(), 1.0, 1.0, glow, 1.0)?;
            self.rect((cx - rx * 0.45).round(), (cy + ry * 0.3).round(), (rx * 0.9).round().max(2.0), 1.0, glow, 1.0)?;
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
            Style::Rice => {
                // Hai con chuồn chuồn bay lượn, cánh rung.
                for i in 0..2 {
                    let x = (x0 + ((t * 0.5 + i as f32 * 3.0).sin() * 0.5 + 0.5) * w + (t * 3.0 + i as f32).sin() * 4.0).round();
                    let y = (top - 30.0 - i as f32 * 14.0 + (t * 2.3 + i as f32).cos() * 6.0).round();
                    self.rect(x - 3.0, y, 6.0, 1.0, [0xd8402a, 0x3a8ad8][i], 1.0)?;
                    self.px(x - 3.0, y - 1.0, 0x1a1a1a)?;
                    let wing = self.solid(0xe8f4ff, 0.75)?;
                    if ((t * 30.0) as i32 + i as i32) % 2 == 0 {
                        self.canvas.fill_rect(x - 1.0, y - 2.0, 1.0, 2.0, &wing);
                        self.canvas.fill_rect(x + 1.0, y - 2.0, 1.0, 2.0, &wing);
                    } else {
                        self.canvas.fill_rect(x - 2.0, y - 1.0, 2.0, 1.0, &wing);
                        self.canvas.fill_rect(x + 1.0, y - 1.0, 2.0, 1.0, &wing);
                    }
                }
            }
            Style::Tet => {
                for i in 0..10 {
                    let k = (t * (0.07 + hash(i) * 0.05) + hash(i + 30)) % 1.0;
                    let x = x0 + hash(i + 60) * w - k * 16.0 + (t * 1.3 + i as f32).sin() * 4.0;
                    let tone = if i % 2 == 0 { 0xf8d040 } else { 0xf0b020 };
                    self.rect(x.round(), (top - 80.0 + k * 80.0).round(), 2.0, 1.0, tone, 1.0)?;
                }
                // Pháo hoa: cứ vài giây một chùm nổ trên cao.
                for i in 0..2u32 {
                    let clock = t + i as f32 * 1.7;
                    let k = (clock % 3.5) / 1.2;
                    if k > 1.0 {
                        continue;
                    }
                    let n = (clock / 3.5) as u32 * 2 + i;
                    let (cx, cy) = (x0 + 20.0 + hash(n) * (w - 40.0), top - 70.0 - hash(n + 3) * 35.0);
                    let tone = [0xffd040, 0xff6a6a, 0x8ae0ff, 0xc8a0ff][(n % 4) as usize];
                    for a in 0..10 {
                        let ang = a as f32 * PI / 5.0;
                        let r = 2.0 + k * 12.0;
                        let (px, py) = (cx + ang.cos() * r, cy + ang.sin() * r + k * k * 4.0);
                        self.rect(px.round(), py.round(), 1.0, 1.0, tone, 1.0 - k)?;
                    }
                }
            }
            Style::Autumn => {
                for i in 0..10 {
                    let k = (t * (0.06 + hash(i) * 0.05) + hash(i + 30)) % 1.0;
                    let x = (x0 + hash(i + 60) * w - k * 16.0 + (t * 1.4 + i as f32).sin() * 5.0).round();
                    let y = (top - 86.0 + k * 86.0).round();
                    let tone = [0xc83a24, 0xe8642a, 0xf09a30, 0xe8c040][(i % 4) as usize];
                    // Lá chao lật qua lại lúc rơi.
                    if ((t * 3.0 + i as f32) as i32) % 2 == 0 {
                        self.rect(x, y, 3.0, 1.0, tone, 1.0)?;
                        self.px(x + 1.0, y - 1.0, tone)?;
                    } else {
                        self.rect(x + 1.0, y - 1.0, 1.0, 3.0, tone, 1.0)?;
                        self.px(x, y, tone)?;
                    }
                }
            }
            Style::Spooky => {
                // Ma trơi lập loè, dơi bay ngang.
                for i in 0..4 {
                    let x = x0 + hash(i + 3) * w + (t * 0.6 + i as f32 * 2.0).sin() * 10.0;
                    let y = top - 14.0 - hash(i + 8) * 40.0 + (t * 1.1 + i as f32).cos() * 4.0;
                    let k = (t * 2.0 + i as f32 * 1.3).sin() * 0.5 + 0.5;
                    self.canvas.fill_circle(x, y, 4.0, &self.solid(0x7af0c8, 0.12 + 0.12 * k)?);
                    self.canvas.fill_circle(x - 1.0, y + 2.5, 1.0, &self.solid(0x7af0c8, 0.3 * k)?);
                    self.canvas.fill_circle(x, y, 1.6, &self.solid(0xc8fff0, 0.5 + 0.4 * k)?);
                }
                for i in 0..2 {
                    let k = (t * 0.12 + i as f32 * 0.5) % 1.0;
                    let x = (x0 - 10.0 + k * (w + 20.0)).round();
                    let y = (top - 60.0 - i as f32 * 20.0 + (t * 3.0 + i as f32).sin() * 4.0).round();
                    let bat = 0x1a1420;
                    self.rect(x - 1.0, y, 3.0, 2.0, bat, 1.0)?;
                    self.px(x - 1.0, y - 1.0, bat)?;
                    self.px(x + 1.0, y - 1.0, bat)?;
                    let up = ((t * 10.0 + i as f32) as i32) % 2 == 0;
                    let dy: f32 = if up { -1.0 } else { 1.0 };
                    self.rect(x - 4.0, y + dy.max(0.0), 3.0, 1.0, bat, 1.0)?;
                    self.rect(x + 2.0, y + dy.max(0.0), 3.0, 1.0, bat, 1.0)?;
                    self.px(x - 4.0, y + dy * 2.0, bat)?;
                    self.px(x + 4.0, y + dy * 2.0, bat)?;
                }
            }
            Style::Jungle => {
                // Bướm xanh chập chờn.
                for i in 0..2 {
                    let x = (x0 + ((t * 0.25 + i as f32 * 2.5).sin() * 0.5 + 0.5) * w).round();
                    let y = (top - 26.0 - i as f32 * 18.0 + (t * 1.7 + i as f32).sin() * 6.0).round();
                    let tone = [0x3a8af0, 0xf0a030][i];
                    self.rect(x, y - 1.0, 1.0, 3.0, 0x1a1a1a, 1.0)?;
                    if ((t * 8.0 + i as f32) as i32) % 2 == 0 {
                        self.rect(x - 2.0, y - 2.0, 2.0, 3.0, tone, 1.0)?;
                        self.rect(x + 1.0, y - 2.0, 2.0, 3.0, tone, 1.0)?;
                    } else {
                        self.rect(x - 1.0, y - 2.0, 1.0, 3.0, tone, 1.0)?;
                        self.rect(x + 1.0, y - 2.0, 1.0, 3.0, tone, 1.0)?;
                    }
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
            Style::Candy => (0xe0b070, 0xf0d098, 0xa87a3a, 0xf06a9a),
            Style::Spooky => (0x4a3a2e, 0x6a5444, 0x241a12, 0x8a8a7a),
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

    /// Cần câu từ gốc `base` tới ngọn `tip` theo kiểu cần: cán, thân, ngọn thon dần, rồi hoạ tiết riêng.
    pub(super) fn draw_rod(&self, base: (f32, f32), tip: (f32, f32)) -> Result<()> {
        let c = self.canvas;
        let (grip, body, end) = self.rod.colors();
        let at = |k: f32| (base.0 + (tip.0 - base.0) * k, base.1 + (tip.1 - base.1) * k);
        let len = ((tip.0 - base.0).powi(2) + (tip.1 - base.1).powi(2)).sqrt().max(1.0);
        // Pháp tuyến (vuông góc với cần, hướng lên trên) cho nhánh, lá, khoen.
        let normal = ((tip.1 - base.1) / len, -(tip.0 - base.0) / len);
        let normal = if normal.1 > 0.0 { (-normal.0, -normal.1) } else { normal };
        let side = |k: f32, d: f32| {
            let (x, y) = at(k);
            (x + normal.0 * d, y + normal.1 * d)
        };
        let t = self.now;
        let solid = |hex: u32| self.solid(hex, 1.0);
        c.line(at(0.0), at(1.0), &self.solid(0x1a1410, 0.55)?, 2.8);
        c.line(at(0.0), at(0.18), &solid(grip)?, 3.0);
        c.line(at(0.18), at(0.6), &solid(body)?, 2.0);
        c.line(at(0.6), at(1.0), &solid(end)?, 1.3);
        match self.rod {
            Rod::Wood => {
                c.line(at(0.02), at(0.16), &solid(0xd8b07a)?, 2.2);
                for k in [0.05, 0.1, 0.15] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 0.6, &solid(0x8a6a3a)?);
                }
            }
            Rod::Bamboo => {
                for k in [0.22, 0.34, 0.46, 0.58, 0.7, 0.82, 0.92] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, if k < 0.6 { 1.5 } else { 1.0 }, &solid(0x6a7a2a)?);
                }
                // Hai lá tre buộc ở ngọn, đung đưa.
                let (x, y) = at(0.95);
                let sway = (t * 2.0).sin() * 1.5;
                c.line((x, y), (x + 5.0, y + 3.0 + sway), &solid(0x5aa83a)?, 1.6);
                c.line((x, y), (x - 2.0, y + 5.0 - sway), &solid(0x8ad460)?, 1.4);
            }
            Rod::Lantern => {
                for k in [0.18, 0.32, 0.46, 0.6, 0.78] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 1.5, &solid(0xe0b040)?);
                }
                // Tua rua đỏ rủ xuống từ cán.
                let (x, y) = at(0.17);
                let sway = (t * 1.8).sin();
                c.fill_circle(x, y + 1.5, 1.3, &solid(0xe0b040)?);
                for dx in [-1.0, 0.0, 1.0] {
                    c.line((x + dx * 0.8, y + 2.5), (x + dx + sway, y + 9.0), &solid(0xd02a24)?, 0.8);
                }
            }
            Rod::Pro => {
                c.line(at(0.25), at(0.97), &self.solid(0xe8e8e8, 0.55)?, 0.5);
                // Khoen dẫn dây dọc cần.
                for k in [0.35, 0.5, 0.64, 0.77, 0.88, 0.97] {
                    let (x, y) = side(k, 1.8);
                    c.stroke_ellipse(x, y, 1.1, 1.1, &solid(0xc8ccd4)?, 0.6);
                }
                // Máy câu dưới cán: thân xám, guồng quay nhanh lúc kéo co, giật cần.
                let (x, y) = side(0.13, -3.5);
                let spin = if matches!(self.s.phase, super::Phase::Fight | super::Phase::Reel { .. }) { t * 18.0 } else { 0.4 };
                c.fill_circle(x, y, 3.0, &solid(0x1a1c20)?);
                c.fill_circle(x, y, 2.3, &solid(0x8a8e98)?);
                c.fill_circle(x, y, 0.8, &solid(0xd8dce4)?);
                let arm = (x + spin.cos() * 3.5, y + spin.sin() * 3.5);
                c.line((x, y), arm, &solid(0xd8dce4)?, 0.8);
                c.fill_circle(arm.0, arm.1, 0.9, &solid(0xe04a2a)?);
            }
            Rod::Gold => {
                let (x, y) = at(0.09);
                c.fill_circle(x, y, 2.0, &solid(0x7a1a3a)?);
                c.fill_circle(x, y, 1.4, &solid(0xe83a7a)?);
                self.rect(x.round() - 1.0, y.round() - 1.0, 1.0, 1.0, 0xffd0e0, 1.0)?;
                self.shine(&at, 0xfff8d0)?;
                for i in 0..3 {
                    let k = ((t * 0.7 + i as f32 * 0.33) % 1.0) * 0.9 + 0.1;
                    let (x, y) = at(k);
                    let a = ((t * 5.0 + i as f32 * 2.0).sin() * 0.5 + 0.5) * 0.9;
                    self.rect(x.round() - 1.0, y.round() - 3.0, 3.0, 1.0, 0xfff0a0, a)?;
                    self.rect(x.round(), y.round() - 4.0, 1.0, 3.0, 0xfff0a0, a)?;
                }
            }
            Rod::Dragon => {
                // Vảy vàng dọc thân, đầu rồng ở ngọn há miệng phun lửa.
                for k in [0.22, 0.3, 0.38, 0.46, 0.54, 0.62, 0.7, 0.78] {
                    let (x, y) = side(k, 1.2);
                    c.fill_circle(x, y, 0.9, &solid(0xf0c040)?);
                }
                let (x, y) = at(0.97);
                c.fill_ellipse(x, y, 3.2, 2.4, &solid(0x7a1008)?);
                c.fill_ellipse(x, y, 2.6, 1.8, &solid(0xd83018)?);
                c.line((x - 1.0, y - 2.0), (x - 3.0, y - 5.0), &solid(0xf0c040)?, 1.0);
                c.line((x + 1.0, y - 2.0), (x + 1.5, y - 5.0), &solid(0xf0c040)?, 1.0);
                self.rect(x.round(), y.round() - 1.0, 1.0, 1.0, 0xffe070, 1.0)?;
                for i in 0..3 {
                    let h = 3.0 + (t * 12.0 + i as f32 * 2.0).sin().abs() * 3.0;
                    let tone = [0xffe070, 0xff9a2a, 0xe03a1a][i];
                    c.fill_ellipse(x + 2.0 + h / 2.0, y - 1.0, h / 2.0 + i as f32, 1.6 - i as f32 * 0.3, &self.solid(tone, 0.85)?);
                }
            }
            Rod::Candy => {
                let mut k = 0.0;
                while k < 1.0 {
                    c.line(at(k), at((k + 0.05).min(1.0)), &solid(0xf8f4f0)?, if k < 0.6 { 2.0 } else { 1.3 });
                    k += 0.1;
                }
                // Đuôi cong như kẹo gậy.
                let (x, y) = at(0.0);
                c.stroke_ellipse(x - 2.5, y, 2.5, 2.5, &solid(0xd8303a)?, 1.8);
            }
            Rod::Sakura => {
                for (i, k) in [0.12, 0.4, 0.66, 0.97].into_iter().enumerate() {
                    let (x, y) = side(k, if i % 2 == 0 { 1.5 } else { -1.5 });
                    self.flower(x, y, 1.2, 0xf8b8d0)?;
                }
            }
            Rod::Carrot => {
                for k in [0.3, 0.45, 0.6, 0.75] {
                    let (x, y) = side(k, 0.6);
                    c.line((x, y), (x + normal.0 * 1.2, y + normal.1 * 1.2), &solid(0xb8501a)?, 0.8);
                }
                // Chùm lá ở đuôi.
                let (x, y) = at(0.0);
                let sway = (t * 2.2).sin();
                for (dx, dy, tone) in [(-4.0, -5.0, 0x4a9a3a), (-1.0, -7.0, 0x6ab84a), (2.0, -5.0, 0x4a9a3a)] {
                    c.line((x, y), (x + dx + sway, y + dy), &solid(tone)?, 1.6);
                }
            }
            Rod::Coral => {
                for (k, d) in [(0.25, 1.0), (0.4, -1.0), (0.55, 1.0), (0.7, -1.0)] {
                    let (x, y) = at(k);
                    let b = side(k + 0.04, 3.5 * d);
                    c.line((x, y), b, &solid(0xf8a088)?, 1.1);
                    c.fill_circle(b.0, b.1, 0.9, &solid(0xffc8b0)?);
                }
            }
            Rod::Crystal => {
                for k in [0.25, 0.42, 0.6, 0.78] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 1.8, &solid(0x6ab8e8)?);
                    c.fill_circle(x, y, 1.1, &solid(0xe8faff)?);
                }
                self.shine(&at, 0xffffff)?;
                let (x, y) = at(1.0);
                c.fill_circle(x, y, 3.5 + (t * 3.0).sin(), &self.solid(0x9ae8ff, 0.35)?);
            }
            Rod::Star => {
                // Trăng khuyết ở cán, sao năm cánh ở ngọn, bụi sao bay quanh cần.
                let (x, y) = at(0.08);
                c.fill_circle(x, y, 2.4, &solid(0xf8e080)?);
                c.fill_circle(x + 1.2, y - 0.8, 2.0, &solid(0x1a2048)?);
                let (x, y) = at(1.0);
                self.star(x, y, 3.5, 0xffe060)?;
                for i in 0..4 {
                    let k = (t * 0.4 + i as f32 * 0.25) % 1.0;
                    let (sx, sy) = side(0.2 + k * 0.75, 3.0 + (t * 3.0 + i as f32).sin() * 2.0);
                    self.rect(sx.round(), sy.round(), 1.0, 1.0, 0xfff0a0, (1.0 - k) * 0.9)?;
                }
            }
            Rod::Duck => {
                for k in [0.3, 0.55, 0.8] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 1.2, &solid(0x4ab0f0)?);
                }
            }
            Rod::Broom => {
                // Chùm rơm xoè ra sau đuôi cần, buộc nơ tím; sao tím lấp lánh quanh ngọn.
                let back = ((base.0 - tip.0) / len, (base.1 - tip.1) / len);
                let (x, y) = at(0.0);
                for (i, spread) in [-3.0f32, -1.5, 0.0, 1.5, 3.0].into_iter().enumerate() {
                    let end = (x + back.0 * 7.0 + normal.0 * spread, y + back.1 * 7.0 + normal.1 * spread);
                    c.line((x, y), end, &solid(if i % 2 == 0 { 0xd8b050 } else { 0xb88a30 })?, 1.2);
                }
                let (x, y) = at(0.03);
                c.fill_circle(x, y, 1.7, &solid(0x6a3a9a)?);
                for i in 0..3 {
                    let k = (t * 0.6 + i as f32 / 3.0) % 1.0;
                    let (sx, sy) = side(0.7 + k * 0.3, 3.0 + i as f32);
                    self.rect(sx.round(), sy.round(), 1.0, 1.0, 0xd8b0ff, 1.0 - k)?;
                }
            }
            Rod::Xmas => {
                // Dây đèn quấn thân, nhấp nháy lần lượt; nơ đỏ ở cán, chuông vàng ở ngọn.
                for (i, k) in [0.22, 0.3, 0.38, 0.46, 0.54, 0.62, 0.7, 0.78, 0.86].into_iter().enumerate() {
                    let (x, y) = side(k, if i % 2 == 0 { 1.4 } else { -1.4 });
                    let on = ((t * 3.0) as usize + i) % 3 != 0;
                    let tone = [0xff4a4a, 0xffd040, 0x4ab0ff][i % 3];
                    if on {
                        c.fill_circle(x, y, 2.0, &self.solid(tone, 0.3)?);
                    }
                    c.fill_circle(x, y, 0.9, &self.solid(tone, if on { 1.0 } else { 0.45 })?);
                }
                let (x, y) = at(0.17);
                c.fill_ellipse(x - 1.8, y, 1.6, 1.1, &solid(0xd02a2a)?);
                c.fill_ellipse(x + 1.8, y, 1.6, 1.1, &solid(0xd02a2a)?);
                c.fill_circle(x, y, 0.9, &solid(0xf04a4a)?);
                let (x, y) = at(0.98);
                let swing = (t * 4.0).sin() * 0.8;
                c.fill_ellipse(x + swing, y + 2.0, 1.8, 1.6, &solid(0xe0b030)?);
                self.px(x + swing, y + 3.0, 0x8a6010)?;
            }
            Rod::Rainbow => {
                for (i, tone) in [0xe04a4a, 0xf08a3a, 0xf0d040, 0x5ac05a, 0x4a9ae0, 0x6a5ad0, 0xb05ad0].into_iter().enumerate() {
                    let a = 0.1 + i as f32 * 0.128;
                    c.line(at(a), at((a + 0.128).min(1.0)), &solid(tone)?, if a < 0.6 { 2.0 } else { 1.3 });
                }
                self.shine(&at, 0xffffff)?;
            }
            Rod::Cat => {
                // Chùm lông vũ treo ở ngọn, đung đưa; chuông nhỏ chỗ buộc; đốm trắng dọc thân.
                for k in [0.3, 0.5, 0.7] {
                    let (x, y) = at(k);
                    c.fill_circle(x, y, 0.8, &solid(0xffffff)?);
                }
                let (x, y) = at(1.0);
                let sway = (t * 2.5).sin() * 2.5;
                let end = (x + 2.0 + sway, y + 7.0);
                c.line((x, y), end, &self.solid(0xe8e0d0, 0.9)?, 0.6);
                for (dx, dy, tone) in [(-2.0, 5.0, 0x7ad0f0), (0.0, 6.0, 0xf0a0c0), (2.0, 5.0, 0xf0e070)] {
                    c.line(end, (end.0 + dx + sway * 0.3, end.1 + dy), &solid(tone)?, 1.6);
                }
                c.fill_circle(end.0, end.1, 1.2, &solid(0xe0b030)?);
            }
            Rod::Sunflower => {
                for (k, d) in [(0.3, 1.0), (0.48, -1.0), (0.66, 1.0)] {
                    let (x, y) = at(k);
                    let leaf = side(k + 0.05, 3.5 * d);
                    c.line((x, y), leaf, &solid(0x4a9a3a)?, 2.0);
                    c.line((x, y), leaf, &solid(0x7ac85a)?, 0.8);
                }
                let (x, y) = at(1.0);
                for a in 0..10 {
                    let ang = a as f32 * PI / 5.0 + t * 0.2;
                    c.fill_ellipse(x + ang.cos() * 3.0, y + ang.sin() * 3.0, 1.4, 1.4, &solid(if a % 2 == 0 { 0xf8c820 } else { 0xf0a818 })?);
                }
                c.fill_circle(x, y, 2.2, &solid(0x5a3416)?);
                c.fill_circle(x - 0.6, y - 0.6, 0.8, &solid(0x8a5a2a)?);
            }
            Rod::Thunder => {
                // Hình tia sét vàng trên thân; cứ chốc chốc một tia sét chớp dọc cần.
                for k in [0.3, 0.55, 0.8] {
                    let (x, y) = at(k);
                    let bolt = solid(0xf0d040)?;
                    c.line((x - 1.2, y - 1.4), (x + 0.6, y), &bolt, 0.8);
                    c.line((x + 0.6, y), (x - 0.6, y + 1.4), &bolt, 0.8);
                }
                let flash = (t * 1.3) % 1.0;
                if flash < 0.25 {
                    let seed = (t * 1.3) as u32;
                    let mut prev = side(0.2, 0.0);
                    for s in 1..=8u32 {
                        let next = side((0.2 + s as f32 * 0.1).min(1.0), (hash(seed * 13 + s) - 0.5) * 6.0);
                        c.line(prev, next, &self.solid(0xfff07a, 1.0 - flash * 4.0)?, 1.0);
                        prev = next;
                    }
                }
                let (x, y) = at(1.0);
                c.fill_circle(x, y, 2.5 + (t * 6.0).sin() * 0.5, &self.solid(0xa08aff, 0.35)?);
            }
            Rod::Frost => {
                // Nhũ băng rủ dưới thân, hơi lạnh bay lên.
                for (i, k) in [0.25, 0.37, 0.5, 0.62, 0.75, 0.86].into_iter().enumerate() {
                    let (x, y) = side(k, -1.0);
                    let h = [3.0, 4.5, 2.5, 4.0, 3.0, 2.0][i];
                    c.line((x, y), (x, y + h), &solid(0xd8f4ff)?, 1.0);
                }
                self.shine(&at, 0xffffff)?;
                for i in 0..3 {
                    let k = (t * 0.5 + i as f32 / 3.0) % 1.0;
                    let (x, y) = side(0.3 + i as f32 * 0.25, 2.0 + k * 6.0);
                    self.rect(x.round(), y.round(), 1.0, 1.0, 0xe8f8ff, 0.8 * (1.0 - k))?;
                }
            }
            Rod::Music => {
                // Sọc phím đàn đen trên thân trắng; nốt nhạc bay lên từ ngọn.
                let mut k = 0.2;
                while k < 0.6 {
                    c.line(at(k), at(k + 0.03), &solid(0x1a1a1e)?, 2.0);
                    k += 0.07;
                }
                let (x, y) = at(1.0);
                for i in 0..2 {
                    let k = (t * 0.45 + i as f32 * 0.5) % 1.0;
                    let (nx, ny) = (x + 4.0 + k * 10.0 + (k * 8.0).sin() * 2.0, y - 2.0 - k * 16.0);
                    self.note(nx, ny, [0x2a2a30, 0x6a4ac0][i], 1.0 - k)?;
                }
            }
        }
        if self.night {
            self.rod_at_night(&at, &side)?;
        }
        Ok(())
    }

    /// Quầng sáng tròn mờ quanh (`x`, `y`), hai lớp cho mép dịu.
    fn halo(&self, x: f32, y: f32, r: f32, tone: u32, alpha: f32) -> Result<()> {
        self.canvas.fill_circle(x, y, r, &self.solid(tone, alpha * 0.6)?);
        self.canvas.fill_circle(x, y, r * 0.6, &self.solid(tone, alpha * 0.8)?);
        Ok(())
    }

    /// Cần xịn (từ cần Noel trở lên) có dáng đêm riêng: chỗ phát sáng toả quầng, như mặt bí ngô của chổi phù thuỷ.
    fn rod_at_night(&self, at: &impl Fn(f32) -> (f32, f32), side: &impl Fn(f32, f32) -> (f32, f32)) -> Result<()> {
        let c = self.canvas;
        let t = self.now;
        let pulse = |speed: f32, phase: f32| (t * speed + phase).sin() * 0.5 + 0.5;
        match self.rod {
            Rod::Xmas => {
                for (i, k) in [0.22, 0.3, 0.38, 0.46, 0.54, 0.62, 0.7, 0.78, 0.86].into_iter().enumerate() {
                    if ((t * 3.0) as usize + i) % 3 != 0 {
                        let (x, y) = side(k, if i % 2 == 0 { 1.4 } else { -1.4 });
                        self.halo(x, y, 4.0, [0xff4a4a, 0xffd040, 0x4ab0ff][i % 3], 0.35)?;
                    }
                }
            }
            Rod::Pro => {
                // Đèn ngọn câu đêm: chấm xanh lá ở đầu cần, nhấp nháy chậm.
                let (x, y) = at(1.0);
                self.halo(x, y, 4.0, 0x7aff8a, 0.3 + pulse(2.0, 0.0) * 0.2)?;
                c.fill_circle(x, y, 1.0, &self.solid(0xd8ffd8, 1.0)?);
            }
            Rod::Rainbow => {
                // Thân cầu vồng toả quầng bảy màu, lung linh theo nhịp.
                for (i, tone) in [0xe04a4a, 0xf08a3a, 0xf0d040, 0x5ac05a, 0x4a9ae0, 0x6a5ad0, 0xb05ad0].into_iter().enumerate() {
                    let a = 0.1 + i as f32 * 0.128;
                    let glow = 0.2 + pulse(2.5, i as f32 * 0.8) * 0.18;
                    c.line(at(a), at((a + 0.128).min(1.0)), &self.solid(tone, glow)?, 6.0);
                }
            }
            Rod::Star => {
                let (x, y) = at(0.08);
                self.halo(x, y, 5.0, 0xf8e080, 0.3)?;
                let (x, y) = at(1.0);
                self.halo(x, y, 7.0 + pulse(2.0, 0.0), 0xffe060, 0.35)?;
                // Thêm sao li ti nhấp nháy quanh cần.
                for i in 0..5 {
                    let (sx, sy) = side(0.15 + i as f32 * 0.18, if i % 2 == 0 { 5.0 } else { -4.0 });
                    self.rect(sx.round(), sy.round(), 1.0, 1.0, 0xfff6c0, pulse(3.0, i as f32 * 1.7))?;
                }
            }
            Rod::Frost => {
                // Băng phát sáng xanh nhạt, đầu nhũ băng lấp lánh.
                c.line(at(0.2), at(0.92), &self.solid(0x9ad8ff, 0.28)?, 7.0);
                for (i, k) in [0.25, 0.37, 0.5, 0.62, 0.75, 0.86].into_iter().enumerate() {
                    let (x, y) = side(k, -1.0);
                    let h = [3.0, 4.5, 2.5, 4.0, 3.0, 2.0][i];
                    self.rect(x.round(), (y + h).round(), 1.0, 1.0, 0xffffff, pulse(2.0, i as f32 * 1.3))?;
                }
            }
            Rod::Crystal => {
                for (i, k) in [0.25, 0.42, 0.6, 0.78].into_iter().enumerate() {
                    let (x, y) = at(k);
                    self.halo(x, y, 4.5, 0x9ae8ff, 0.25 + pulse(3.0, i as f32) * 0.15)?;
                }
                let (x, y) = at(1.0);
                self.halo(x, y, 8.0, 0x9ae8ff, 0.35)?;
            }
            Rod::Thunder => {
                // Lúc sét chớp thì cả cần sáng loá tím.
                let flash = (t * 1.3) % 1.0;
                if flash < 0.25 {
                    c.line(at(0.2), at(1.0), &self.solid(0xc8b8ff, 0.3 * (1.0 - flash * 4.0))?, 9.0);
                }
                let (x, y) = at(1.0);
                self.halo(x, y, 6.0, 0xa08aff, 0.3 + pulse(6.0, 0.0) * 0.15)?;
            }
            Rod::Gold => {
                // Viên đá hồng ở cán sáng lên, thân vàng ánh kim.
                let (x, y) = at(0.09);
                self.halo(x, y, 5.0, 0xff7ab0, 0.3 + pulse(2.0, 0.0) * 0.15)?;
                c.line(at(0.15), at(0.95), &self.solid(0xffd860, 0.25)?, 6.0);
                for i in 0..3 {
                    let k = ((t * 0.7 + i as f32 * 0.33) % 1.0) * 0.9 + 0.1;
                    let (x, y) = at(k);
                    self.halo(x, y - 2.5, 3.0, 0xfff0a0, 0.3 * pulse(5.0, i as f32 * 2.0))?;
                }
            }
            Rod::Dragon => {
                // Lửa rồng hắt quầng cam, mắt rồng sáng vàng, vảy lấp lánh.
                let (x, y) = at(0.97);
                self.halo(x + 5.0, y - 1.0, 8.0 + pulse(12.0, 0.0) * 1.5, 0xff8a2a, 0.35)?;
                self.rect(x.round(), y.round() - 1.0, 1.0, 1.0, 0xffffa0, 1.0)?;
                for (i, k) in [0.22, 0.38, 0.54, 0.7].into_iter().enumerate() {
                    let (sx, sy) = side(k, 1.2);
                    self.halo(sx, sy, 2.0, 0xffd060, 0.4 * pulse(3.0, i as f32 * 1.5))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Nốt nhạc móc đơn, đầu nốt ở (`x`, `y`).
    fn note(&self, x: f32, y: f32, tone: u32, alpha: f32) -> Result<()> {
        self.canvas.fill_ellipse(x, y, 1.6, 1.2, &self.solid(tone, alpha)?);
        self.rect(x + 0.8, y - 5.0, 1.0, 5.0, tone, alpha)?;
        self.rect(x + 0.8, y - 5.0, 3.0, 1.0, tone, alpha)?;
        self.rect(x + 2.8, y - 4.0, 1.0, 1.0, tone, alpha)
    }

    /// Ánh sáng chạy dọc cần.
    fn shine(&self, at: &impl Fn(f32) -> (f32, f32), tone: u32) -> Result<()> {
        let k = (self.now * 0.5) % 1.4;
        if k < 1.0 {
            self.canvas.line(at((k - 0.06).max(0.0)), at(k), &self.solid(tone, 0.8)?, 1.4);
        }
        Ok(())
    }

    fn flower(&self, x: f32, y: f32, r: f32, tone: u32) -> Result<()> {
        for a in 0..5 {
            let ang = a as f32 * PI * 0.4 + self.now * 0.3;
            self.canvas.fill_circle(x + ang.cos() * r * 1.3, y + ang.sin() * r * 1.3, r, &self.solid(tone, 1.0)?);
        }
        self.canvas.fill_circle(x, y, r * 0.7, &self.solid(0xffe060, 1.0)?);
        Ok(())
    }

    fn star(&self, x: f32, y: f32, r: f32, tone: u32) -> Result<()> {
        let brush = self.solid(tone, 1.0)?;
        for a in 0..5 {
            let ang = -PI / 2.0 + a as f32 * PI * 0.4;
            self.canvas.line((x, y), (x + ang.cos() * r, y + ang.sin() * r), &brush, 1.6);
        }
        self.canvas.fill_circle(x, y, r * 0.45, &brush);
        Ok(())
    }

    /// Quầng sáng ban đêm quanh phao của cần xịn (và lồng đèn), vẽ trước phao. Bên gọi không cắt quầng theo mặt
    /// nước như thân phao, để ánh sáng loang cả xuống nước.
    pub(super) fn bobber_glow(&self, x: f32, cy: f32) -> Result<()> {
        if !self.night {
            return Ok(());
        }
        let t = self.now;
        let pulse = (t * 2.5).sin() * 0.5 + 0.5;
        match self.rod {
            Rod::Lantern => self.canvas.fill_circle(x, cy - 2.0, 6.0, &self.solid(0xff9a40, 0.18 + (t * 3.0).sin() * 0.04)?),
            Rod::Xmas => self.halo(x, cy - 2.0, 5.0, 0xff5a4a, 0.25 + pulse * 0.1)?,
            Rod::Pro => self.halo(x, cy - 6.0, 4.0, 0x7aff8a, 0.3 + pulse * 0.15)?,
            Rod::Rainbow => self.halo(x, cy - 3.0, 6.0, 0xffe8f8, 0.2 + pulse * 0.1)?,
            Rod::Star => self.halo(x, cy - 1.5, 6.5, 0xffe060, 0.3 + pulse * 0.15)?,
            Rod::Frost => self.halo(x, cy - 2.5, 6.0, 0x9ad8ff, 0.25 + pulse * 0.1)?,
            Rod::Crystal => self.halo(x, cy - 2.0, 8.0, 0x9ae8ff, 0.3 + pulse * 0.15)?,
            Rod::Thunder => self.halo(x, cy - 2.0, 7.0, 0xa08aff, 0.3 + pulse * 0.15)?,
            Rod::Gold => self.halo(x, cy - 1.5, 6.0, 0xffd860, 0.25 + pulse * 0.15)?,
            Rod::Dragon => self.halo(x, cy - 1.0, 8.0, 0xfff0d8, 0.3 + pulse * 0.15)?,
            _ => {}
        }
        Ok(())
    }

    /// Phao theo kiểu cần, giữa ở (`x`, `cy`): nửa trên nổi trên mặt nước. Phần chìm do bên gọi phủ màu nước lên.
    pub(super) fn draw_bobber(&self, x: f32, cy: f32) -> Result<()> {
        let c = self.canvas;
        let t = self.now;
        let solid = |hex: u32| self.solid(hex, 1.0);
        let edge = solid(0x2a1e1a)?;
        match self.rod {
            Rod::Wood => {
                c.fill_circle(x, cy - 1.0, 2.9, &edge);
                c.fill_circle(x, cy - 1.0, 2.2, &solid(0xf3efe6)?);
                c.push_clip(x - 3.0, cy - 4.0, 6.0, 3.0);
                c.fill_circle(x, cy - 1.0, 2.2, &solid(0xd2493a)?);
                c.pop_clip();
            }
            Rod::Bamboo => {
                // Cọng lông: que mảnh, ngọn xanh.
                self.rect(x - 1.0, cy - 7.0, 2.0, 9.0, 0x2a1e1a, 1.0)?;
                self.rect(x - 0.5, cy - 6.0, 1.0, 8.0, 0xf3efe6, 1.0)?;
                self.rect(x - 0.5, cy - 6.0, 1.0, 3.0, 0x4ab83a, 1.0)?;
            }
            Rod::Lantern => {
                self.rect(x - 2.5, cy - 5.0, 5.0, 6.0, 0x3a1a10, 1.0)?;
                self.rect(x - 2.0, cy - 4.0, 4.0, 4.0, 0xd8302a, 1.0)?;
                self.rect(x - 1.0, cy - 6.0, 2.0, 1.0, 0xe0b040, 1.0)?;
                self.rect(x - 1.0, cy + 1.0, 2.0, 1.0, 0xe0b040, 1.0)?;
                if self.night {
                    self.rect(x - 1.0, cy - 3.0, 2.0, 2.0, 0xffe070, 1.0)?;
                }
            }
            Rod::Pro => {
                self.rect(x - 1.0, cy - 8.0, 2.0, 10.0, 0x2a1e1a, 1.0)?;
                self.rect(x - 0.5, cy - 7.0, 1.0, 9.0, 0xf3efe6, 1.0)?;
                self.rect(x - 0.5, cy - 7.0, 1.0, 2.0, 0xf07a1a, 1.0)?;
                self.rect(x - 0.5, cy - 4.0, 1.0, 1.0, 0xf07a1a, 1.0)?;
                if self.night {
                    // Que phao gắn đèn: đầu que xanh lá phát sáng.
                    self.rect(x - 0.5, cy - 7.0, 1.0, 2.0, 0x9aff9a, 1.0)?;
                }
            }
            Rod::Gold => {
                // Đồng xu xoay: bề ngang co giãn theo nhịp.
                let w = (t * 4.0).cos().abs() * 2.5 + 0.6;
                c.fill_ellipse(x, cy - 1.5, w + 0.6, 3.1, &edge);
                c.fill_ellipse(x, cy - 1.5, w, 2.5, &solid(0xf0c040)?);
                c.fill_ellipse(x, cy - 1.5, w * 0.5, 1.4, &solid(0xfff0a0)?);
            }
            Rod::Dragon => {
                c.fill_circle(x, cy - 1.0, 4.5, &self.solid(0xfff0d8, 0.25 + (t * 2.5).sin() * 0.08)?);
                c.fill_circle(x, cy - 1.0, 2.8, &edge);
                c.fill_circle(x, cy - 1.0, 2.2, &solid(0xf4eee8)?);
                self.rect(x - 1.0, cy - 3.0, 1.0, 1.0, 0xffffff, 1.0)?;
            }
            Rod::Candy => {
                self.rect(x - 0.5, cy, 1.0, 3.0, 0xf3efe6, 1.0)?;
                c.fill_circle(x, cy - 2.0, 3.2, &edge);
                c.fill_circle(x, cy - 2.0, 2.6, &solid(0xf8f4f0)?);
                for a in 0..3 {
                    let ang = t * 2.0 + a as f32 * PI * 2.0 / 3.0;
                    c.line((x, cy - 2.0), (x + ang.cos() * 2.4, cy - 2.0 + ang.sin() * 2.4), &solid([0xe03a5a, 0x4ab0f0, 0xf0c040][a])?, 1.0);
                }
            }
            Rod::Sakura => self.flower(x, cy - 1.5, 1.4, 0xf8b8d0)?,
            Rod::Carrot => {
                c.fill_circle(x, cy - 1.0, 2.8, &edge);
                c.fill_circle(x, cy - 1.0, 2.2, &solid(0xf0f0f0)?);
                c.push_clip(x - 3.0, cy - 4.0, 6.0, 2.5);
                c.fill_circle(x, cy - 1.0, 2.2, &solid(0xe8506a)?);
                c.pop_clip();
                c.line((x, cy - 3.5), (x - 1.5, cy - 6.0), &solid(0x4a9a3a)?, 1.0);
                c.line((x, cy - 3.5), (x + 1.5, cy - 6.0), &solid(0x6ab84a)?, 1.0);
            }
            Rod::Coral => {
                self.star(x, cy - 1.5, 3.2, 0xf08a3a)?;
                self.rect(x, cy - 2.0, 1.0, 1.0, 0xffd0a0, 1.0)?;
            }
            Rod::Crystal => {
                let glow = 0.3 + (t * 3.0).sin() * 0.1;
                c.fill_circle(x, cy - 2.0, 5.0, &self.solid(0x9ae8ff, glow)?);
                for (dy, w, tone) in [(-5.0, 1.0, 0xe8faff), (-4.0, 3.0, 0xa8e8ff), (-3.0, 5.0, 0x7ad0f8), (-2.0, 3.0, 0x4aa8e0), (-1.0, 1.0, 0x2a78c0)] {
                    self.rect(x - w / 2.0, cy + dy, w, 1.0, tone, 1.0)?;
                }
            }
            Rod::Star => {
                self.star(x, cy - 1.5, 3.4, 0x6a4a10)?;
                self.star(x, cy - 1.5, 2.8, 0xffe060)?;
            }
            Rod::Duck => {
                // Vịt cao su: thân, đầu, mỏ cam, mắt.
                c.fill_ellipse(x, cy - 1.0, 3.6, 2.4, &edge);
                c.fill_ellipse(x, cy - 1.0, 3.0, 1.9, &solid(0xf8d838)?);
                c.fill_circle(x + 1.5, cy - 3.5, 2.0, &edge);
                c.fill_circle(x + 1.5, cy - 3.5, 1.5, &solid(0xf8d838)?);
                self.rect(x + 3.0, cy - 3.5, 2.0, 1.0, 0xf07a1a, 1.0)?;
                self.rect(x + 1.0, cy - 4.0, 1.0, 1.0, 0x1a1a1a, 1.0)?;
            }
            Rod::Broom => self.pumpkin(x, cy - 1.5, 3.2, 2.6, true)?,
            Rod::Xmas => {
                // Quả châu đỏ, nắp vàng, loé sáng.
                c.fill_circle(x, cy - 2.0, 3.0, &edge);
                c.fill_circle(x, cy - 2.0, 2.4, &solid(0xd02a2a)?);
                self.rect(x - 1.0, cy - 6.0, 2.0, 1.5, 0xe0b030, 1.0)?;
                c.fill_circle(x - 0.9, cy - 2.9, 0.7, &solid(0xffffff)?);
                if (t * 0.8) % 1.0 < 0.2 {
                    self.rect((x + 3.0).round(), (cy - 6.0).round(), 1.0, 3.0, 0xffffff, 0.9)?;
                    self.rect((x + 2.0).round(), (cy - 5.0).round(), 3.0, 1.0, 0xffffff, 0.9)?;
                }
            }
            Rod::Rainbow => {
                // Đám mây trắng, cầu vồng nhỏ vồng qua.
                c.push_clip(x - 6.0, cy - 8.0, 12.0, 6.0);
                for (i, tone) in [0xe04a4a, 0xf0d040, 0x4a9ae0].into_iter().enumerate() {
                    c.stroke_ellipse(x, cy - 2.0, 4.6 - i as f32, 4.6 - i as f32, &self.solid(tone, 0.95)?, 0.9);
                }
                c.pop_clip();
                let puffs = [(-2.4, -1.0, 2.0), (0.0, -2.0, 2.4), (2.4, -1.0, 2.0)];
                for (dx, dy, r) in puffs {
                    c.fill_circle(x + dx, cy + dy, r + 0.6, &solid(0x6a7a90)?);
                }
                for (dx, dy, r) in puffs {
                    c.fill_circle(x + dx, cy + dy, r, &solid(0xffffff)?);
                }
            }
            Rod::Cat => {
                // Cuộn len tím, sợi len quấn, đầu sợi thò ra.
                c.fill_circle(x, cy - 1.5, 3.2, &edge);
                c.fill_circle(x, cy - 1.5, 2.6, &solid(0x8a7ad8)?);
                let strand = solid(0xb8a8f8)?;
                c.stroke_ellipse(x, cy - 1.5, 1.4, 2.3, &strand, 0.6);
                c.line((x - 2.2, cy - 2.8), (x + 2.0, cy - 0.2), &strand, 0.6);
                c.line((x + 2.6, cy - 1.0), (x + 4.2, cy - 0.2), &solid(0x8a7ad8)?, 0.6);
            }
            Rod::Sunflower => {
                // Chú ong: thân vàng sọc đen, cánh vỗ.
                c.fill_ellipse(x, cy - 2.0, 3.4, 2.4, &edge);
                c.fill_ellipse(x, cy - 2.0, 2.8, 1.9, &solid(0xf8d030)?);
                self.rect(x - 1.0, cy - 4.0, 1.0, 4.0, 0x2a1e1a, 1.0)?;
                self.rect(x + 1.0, cy - 4.0, 1.0, 4.0, 0x2a1e1a, 1.0)?;
                let wing = self.solid(0xffffff, 0.85)?;
                if ((t * 16.0) as i32) % 2 == 0 {
                    c.fill_ellipse(x - 0.5, cy - 5.2, 1.2, 1.8, &wing);
                    c.fill_ellipse(x + 1.2, cy - 5.2, 1.2, 1.8, &wing);
                } else {
                    c.fill_ellipse(x - 1.2, cy - 4.6, 2.0, 1.0, &wing);
                    c.fill_ellipse(x + 1.6, cy - 4.6, 2.0, 1.0, &wing);
                }
                self.rect(x + 2.0, cy - 3.0, 1.0, 1.0, 0x1a1a1a, 1.0)?;
            }
            Rod::Thunder => {
                // Quả cầu điện, tia lửa loé ra.
                c.fill_circle(x, cy - 2.0, 5.0, &self.solid(0x9a8aff, 0.25 + (t * 8.0).sin().abs() * 0.15)?);
                c.fill_circle(x, cy - 2.0, 2.8, &edge);
                c.fill_circle(x, cy - 2.0, 2.2, &solid(0x6a5ae0)?);
                c.fill_circle(x - 0.6, cy - 2.6, 0.9, &solid(0xe0e8ff)?);
                if (t * 3.0) % 1.0 < 0.2 {
                    for a in 0..3 {
                        let ang = a as f32 * 2.1 + t;
                        let spark = solid(0xfff07a)?;
                        c.line((x + ang.cos() * 2.6, cy - 2.0 + ang.sin() * 2.6), (x + ang.cos() * 5.0, cy - 2.0 + ang.sin() * 5.0), &spark, 0.7);
                    }
                }
            }
            Rod::Frost => {
                // Bông tuyết sáu cánh xoay chậm.
                let cy = cy - 2.5;
                for (tone, width) in [(0x4a7aa0, 1.8), (0xe8f8ff, 0.9)] {
                    let brush = solid(tone)?;
                    for a in 0..3 {
                        let ang = a as f32 * PI / 3.0 + t * 0.6;
                        let (dx, dy) = (ang.cos() * 3.2, ang.sin() * 3.2);
                        c.line((x - dx, cy - dy), (x + dx, cy + dy), &brush, width);
                    }
                }
                c.fill_circle(x, cy, 1.0, &solid(0xffffff)?);
            }
            Rod::Music => {
                c.fill_circle(x, cy - 3.0, 4.0, &self.solid(0xffffff, 0.3)?);
                self.note(x - 1.0, cy - 1.0, 0x1a1a1e, 1.0)?;
            }
        }
        Ok(())
    }
}
