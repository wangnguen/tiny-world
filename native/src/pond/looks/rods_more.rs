//! Các kiểu cần hạng Quý và Huyền thoại thêm sau (giá ở `packages/core/src/tackle.json`).
//!
//! Quy ước theo hạng (đắt hơn thì nhiều chi tiết hơn):
//! - Quý (1.501–3.999 xu): 4 tông + viền, hai chuyển động, tối đa 6 hạt, ban đêm có quầng sáng.
//! - Huyền thoại (từ 4.000 xu): thêm hiệu ứng riêng lúc cá cắn (`Bite`, `Fight`) và lúc giật lên (`Reel`), 8–16 hạt,
//!   ánh sáng chạy dọc cần, phao riêng.
//!
//! Hoạ tiết vẽ theo ô nguyên px (`dot`, `rect`), ánh sáng từ trên bên trái.

use super::super::{mix, Scene};
use super::{hash, Rod};
use crate::sim::fishing::Phase;
use anyhow::Result;
use std::f32::consts::PI;

/// Lúc cá đang cắn câu hay kéo co.
fn biting(phase: Phase) -> bool {
    matches!(phase, Phase::Bite | Phase::Fight)
}

impl Scene<'_> {
    /// Một ô 1 px ở chỗ gần (`x`, `y`) nhất.
    fn dot(&self, x: f32, y: f32, hex: u32, alpha: f32) -> Result<()> {
        if alpha > 0.01 {
            self.rect(x.round(), y.round(), 1.0, 1.0, hex, alpha.min(1.0))?;
        }
        Ok(())
    }

    /// Giây đã qua của pha giật cần (`None`: không phải lúc giật).
    fn reeling(&self) -> Option<f32> {
        matches!(self.s.phase, Phase::Reel { .. }).then_some(self.s.time as f32)
    }

    /// Hoạ tiết của các cần thêm sau, vẽ sau thân cần (cán, thân, ngọn) ở `draw_rod`.
    pub(super) fn rod_more(
        &self,
        base: (f32, f32),
        at: &impl Fn(f32) -> (f32, f32),
        side: &impl Fn(f32, f32) -> (f32, f32),
        normal: (f32, f32),
    ) -> Result<()> {
        let t = self.now;
        let back = {
            let (tip, start) = (at(1.0), base);
            let len = ((tip.0 - start.0).powi(2) + (tip.1 - start.1).powi(2)).sqrt().max(1.0);
            ((start.0 - tip.0) / len, (start.1 - tip.1) / len)
        };
        match self.rod {
            Rod::Feather => {
                // Ba lông vũ buộc ở cán, rủ ra sau, đung đưa; nút buộc bằng chỉ đỏ.
                let (x, y) = at(0.05);
                for (i, (spread, tone)) in [(-3.0, (0x2a6a8a, 0x4aa8c8, 0xa8e0f0)), (0.0, (0x2a5a7a, 0x3a8ab8, 0x8ad0f0)), (3.0, (0x3a7a6a, 0x5ab89a, 0xb0f0d8))]
                    .into_iter()
                    .enumerate()
                {
                    let sway = (t * 1.6 + i as f32 * 0.9).sin() * 1.2;
                    let end = (x + back.0 * 10.0 + normal.0 * spread + sway, y + back.1 * 10.0 + normal.1 * spread + 4.0);
                    self.feather(x, y, end, tone)?;
                }
                self.rect(x.round() - 1.0, y.round() - 1.0, 3.0, 2.0, 0xa02a2a, 1.0)?;
                self.dot(x, y - 1.0, 0xe85a4a, 1.0)?;
                // Vòng chỉ quấn dọc thân.
                for k in [0.3, 0.5, 0.7] {
                    let (wx, wy) = at(k);
                    self.dot(wx, wy, 0x3a8ab8, 1.0)?;
                    self.dot(wx + 1.0, wy, 0x2a5a7a, 1.0)?;
                }
                // Lông tơ bay lên từ ngọn.
                let (tx, ty) = at(1.0);
                for i in 0..3 {
                    let k = (t * 0.35 + i as f32 / 3.0) % 1.0;
                    let fx = tx + 2.0 + (k * 7.0 + i as f32).sin() * 3.0 + k * 4.0;
                    self.dot(fx, ty - k * 14.0, 0xffffff, 0.9 * (1.0 - k))?;
                }
            }
            Rod::Jade => {
                // Đai vàng, ánh ngọc chạy dọc thân; ngọc bội tròn treo ở cán, tua đỏ đung đưa.
                for k in [0.18, 0.42, 0.66, 0.9] {
                    let (x, y) = at(k);
                    self.rect(x.round() - 1.0, y.round() - 1.0, 3.0, 2.0, 0x8a6010, 1.0)?;
                    self.rect(x.round() - 1.0, y.round() - 1.0, 2.0, 1.0, 0xf0c850, 1.0)?;
                }
                self.shine(at, 0xd8fff0)?;
                let (x, y) = at(0.12);
                let swing = (t * 1.4).sin() * 1.5;
                let (px, py) = ((x + swing).round(), (y + 6.0).round());
                self.canvas.line((x, y + 1.0), (px, py - 3.0), &self.solid(0xd03028, 1.0)?, 0.8);
                self.jade_disc(px, py)?;
                for dx in [-1.0, 0.0, 1.0] {
                    let tail = (t * 1.4 + 0.6).sin() * 1.5;
                    self.rect(px + dx + (tail * 0.5).round(), py + 4.0, 1.0, 4.0 + dx.abs(), 0xd8302a, 1.0)?;
                }
                self.rect(px - 1.0, py + 3.0, 3.0, 1.0, 0xf0c850, 1.0)?;
            }
            Rod::Porcelain => {
                // Men trắng vẽ lam: dải hoa văn cuốn, chấm hoa nhỏ, viền lam ở cán và ngọn.
                for (i, k) in [0.24, 0.32, 0.4, 0.48, 0.56, 0.64, 0.72, 0.8, 0.88].into_iter().enumerate() {
                    let (x, y) = side(k, if i % 2 == 0 { 0.6 } else { -0.6 });
                    self.dot(x, y, if i % 3 == 0 { 0x1a3a9a } else { 0x3a6ad0 }, 1.0)?;
                }
                for k in [0.36, 0.68] {
                    let (x, y) = side(k, 2.6);
                    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                        self.dot(x + dx, y + dy, 0x3a6ad0, 1.0)?;
                    }
                    self.dot(x, y, 0xf0f4ff, 1.0)?;
                }
                for k in [0.17, 0.19, 0.95] {
                    let (x, y) = at(k);
                    self.rect(x.round() - 1.0, y.round(), 3.0, 1.0, 0x1a3a9a, 1.0)?;
                }
                self.shine(at, 0xffffff)?;
                // Cánh hoa lam rơi chậm từ ngọn.
                let (tx, ty) = at(1.0);
                for i in 0..2 {
                    let k = (t * 0.22 + i as f32 * 0.5) % 1.0;
                    let x = tx + 3.0 + i as f32 * 4.0 + (t * 1.5 + i as f32).sin() * 2.0;
                    self.rect((x).round(), (ty + 4.0 + k * 40.0).round(), 2.0, 1.0, 0x4a7ae0, 1.0 - k)?;
                }
            }
            Rod::Spinlamp => {
                // Sơn son đai vàng; đèn kéo quân nhỏ treo ở ngọn, hình cá chạy vòng trong đèn; tua đỏ ở cán.
                for k in [0.22, 0.4, 0.58, 0.76] {
                    let (x, y) = at(k);
                    self.rect(x.round() - 1.0, y.round(), 3.0, 1.0, 0xf0c040, 1.0)?;
                }
                let (x, y) = at(0.16);
                let sway = (t * 1.8).sin();
                for dx in [-1.0, 0.0, 1.0] {
                    self.rect((x + dx + sway).round(), y.round() + 2.0, 1.0, 5.0, 0xd02a24, 1.0)?;
                }
                self.rect(x.round() - 1.0, y.round() + 1.0, 3.0, 1.0, 0xf0c040, 1.0)?;
                let (x, y) = at(1.0);
                let swing = ((t * 1.2).sin() * 1.0).round();
                self.rect(x.round() + swing, y.round() + 1.0, 1.0, 3.0, 0x3a2414, 1.0)?;
                self.spin_lantern(x.round() + swing, y.round() + 9.0, 1.0)?;
            }
            Rod::Moon => {
                // Xanh đêm bạc, sao li ti lấp lánh dọc thân; trăng khuyết ở ngọn; bụi sao rơi.
                for (i, k) in [0.26, 0.38, 0.5, 0.62, 0.74, 0.86].into_iter().enumerate() {
                    let (x, y) = side(k, if i % 2 == 0 { 0.5 } else { -0.5 });
                    let tw = (t * 2.5 + i as f32 * 1.7).sin() * 0.5 + 0.5;
                    self.dot(x, y, 0xe8eeff, 0.35 + tw * 0.65)?;
                }
                self.running_light(at, 0xd8e4ff, 0.7)?;
                let (x, y) = at(1.0);
                let bright = biting(self.s.phase) || self.reeling().is_some();
                self.crescent(x + 1.0, y - 4.0, if bright { 0xfff8d0 } else { 0xf0e4a0 })?;
                for i in 0..8u32 {
                    let k = (t * (0.18 + hash(i) * 0.12) + hash(i + 9)) % 1.0;
                    let dx = (hash(i + 3) - 0.5) * 16.0;
                    self.dot(x + 1.0 + dx + k * 2.0, y - 2.0 + k * 34.0, if i % 3 == 0 { 0xfff0a0 } else { 0xd8e4ff }, 0.9 * (1.0 - k))?;
                }
                if biting(self.s.phase) {
                    // Cá cắn: sao băng vụt qua trăng.
                    let k = (t * 1.5) % 1.0;
                    let (sx, sy) = (x + 12.0 - k * 22.0, y - 14.0 + k * 10.0);
                    for j in 0..5 {
                        self.dot(sx + j as f32 * 1.5, sy - j as f32 * 0.7, 0xffffff, (1.0 - k) * (1.0 - j as f32 / 5.0))?;
                    }
                }
            }
            Rod::Goldlotus => {
                // Vàng chạm cánh sen; búp sen ở ngọn hé nở lúc cá cắn; phấn vàng bay lên.
                for k in [0.24, 0.36, 0.48, 0.6, 0.72, 0.84] {
                    let (x, y) = side(k, 0.8);
                    self.dot(x, y, 0xfff0a0, 1.0)?;
                    let (x, y) = side(k + 0.03, -0.8);
                    self.dot(x, y, 0x9a6a10, 1.0)?;
                }
                self.running_light(at, 0xfff8d0, 0.85)?;
                let (x, y) = at(1.0);
                let open = if biting(self.s.phase) || self.reeling().is_some() { 1.0 } else { 0.0 };
                self.lotus_gold(x.round(), y.round() - 1.0, open)?;
                for i in 0..10u32 {
                    let k = (t * (0.2 + hash(i) * 0.15) + hash(i + 5)) % 1.0;
                    let (px, py) = side(0.3 + hash(i + 11) * 0.7, 2.0 + k * 10.0);
                    self.dot(px + (t + i as f32).sin(), py - k * 6.0, 0xffe070, 0.9 * (1.0 - k))?;
                }
            }
            Rod::Phoenix => {
                // Thân lửa đỏ cam, vệt sáng chạy dọc; chùm lông phượng ở ngọn (xoè rộng lúc cá cắn); tàn lửa bay.
                for (i, k) in [0.25, 0.35, 0.45, 0.55, 0.65, 0.75, 0.85].into_iter().enumerate() {
                    let (x, y) = side(k, 0.7);
                    self.dot(x, y, if i % 2 == 0 { 0xffc040 } else { 0xff8a2a }, 1.0)?;
                }
                self.running_light(at, 0xfff0a0, 1.0)?;
                let (x, y) = at(1.0);
                let spread = if biting(self.s.phase) { 1.6 } else { 1.0 };
                self.phoenix_plume(x, y, spread)?;
                for i in 0..10u32 {
                    let k = (t * (0.3 + hash(i) * 0.3) + hash(i + 2)) % 1.0;
                    let ex = x - 4.0 + hash(i + 7) * 14.0 + (t * 3.0 + i as f32).sin() * 2.0;
                    let tone = [0xffe070, 0xff9a2a, 0xff5a1a][(i % 3) as usize];
                    self.dot(ex, y - 6.0 - k * 22.0, tone, 1.0 - k)?;
                }
            }
            Rod::Aurora => {
                // Thân đổi màu theo dải cực quang; dải sáng uốn lượn phía trên cần; hạt sáng lấp lánh.
                let colors = [0x2ad8a0, 0x4ae8c8, 0x6ab8ff, 0xb890ff, 0x6ab8ff, 0x4ae8c8];
                for i in 0..10 {
                    let a = 0.2 + i as f32 * 0.08;
                    let tone = colors[((t * 2.0) as usize + i) % colors.len()];
                    self.canvas.line(at(a), at((a + 0.08).min(1.0)), &self.solid(tone, 1.0)?, if a < 0.6 { 2.0 } else { 1.3 });
                }
                self.running_light(at, 0xffffff, 0.8)?;
                let strong = if biting(self.s.phase) { 1.6 } else { 1.0 };
                for j in 0..26 {
                    let k = 0.35 + j as f32 * 0.025;
                    let wave = (t * 2.0 + j as f32 * 0.45).sin() * 2.0 * strong;
                    let (x, y) = side(k, 7.0 + wave);
                    let tone = colors[(j / 4 + (t * 1.5) as usize) % colors.len()];
                    self.dot(x, y, tone, 0.55 * strong.min(1.2))?;
                    self.dot(x, y + 1.0, tone, 0.3)?;
                }
                for i in 0..10u32 {
                    let k = ((t * (0.8 + hash(i) * 1.2) + hash(i + 4) * 6.0).sin() * 0.5 + 0.5).powi(3);
                    let (x, y) = side(0.3 + hash(i + 8) * 0.7, (hash(i + 12) - 0.3) * 14.0);
                    self.dot(x, y, 0xe8fff8, k)?;
                }
            }
            Rod::Cosmos => {
                // Thân tím thẫm có sao bên trong; thiên hà xoắn quay ở ngọn (quay nhanh lúc cá cắn); sao bay quanh.
                for (i, k) in [0.24, 0.31, 0.38, 0.45, 0.52, 0.59, 0.66, 0.73, 0.8, 0.87].into_iter().enumerate() {
                    let tw = (t * 3.0 + i as f32 * 2.1).sin() * 0.5 + 0.5;
                    let (x, y) = at(k);
                    self.dot(x, y, [0xffffff, 0xd8c8ff, 0xa8e0ff][i % 3], 0.3 + tw * 0.7)?;
                }
                self.running_light(at, 0xd8c8ff, 0.7)?;
                let (x, y) = at(1.0);
                let speed = if biting(self.s.phase) { 3.0 } else { 0.8 };
                let (cx, cy) = (x + 2.0, y - 7.0);
                for arm in 0..2 {
                    for s in 0..9 {
                        let r = 1.0 + s as f32 * 0.7;
                        let ang = t * speed + arm as f32 * PI + s as f32 * 0.55;
                        let tone = if s < 3 { 0xffffff } else if s < 6 { 0xd8b8ff } else { 0x8a6ad8 };
                        self.dot(cx + ang.cos() * r, cy + ang.sin() * r * 0.55, tone, 1.0 - s as f32 * 0.07)?;
                    }
                }
                self.rect(cx.round() - 1.0, cy.round(), 2.0, 1.0, 0xffffff, 1.0)?;
                for i in 0..12u32 {
                    let ang = t * (0.4 + hash(i) * 0.5) + hash(i + 3) * PI * 2.0;
                    let r = 9.0 + hash(i + 6) * 6.0;
                    let tw = (t * 4.0 + i as f32).sin() * 0.5 + 0.5;
                    self.dot(cx + ang.cos() * r, cy + ang.sin() * r * 0.5, 0xfff6e0, 0.25 + tw * 0.6)?;
                }
            }
            Rod::Unicorn => {
                // Hồng phấn ánh ngọc trai; sừng xoắn vàng trắng ở ngọn; bờm cầu vồng rủ ở cán; cá cắn thì vồng cầu vồng nhỏ.
                for k in [0.3, 0.45, 0.6, 0.75] {
                    let (x, y) = side(k, 0.7);
                    self.dot(x, y, 0xffffff, 1.0)?;
                }
                self.running_light(at, 0xffffff, 0.9)?;
                let (x, y) = at(1.0);
                self.horn(x, y)?;
                let (bx, by) = at(0.04);
                for (i, tone) in [0xff8ab0, 0xffc870, 0xfff0a0, 0x9ae8b0, 0x8ac8ff, 0xc8a0ff].into_iter().enumerate() {
                    let sway = (t * 1.5 + i as f32 * 0.4).sin() * 1.5;
                    for j in 0..7 {
                        let k = j as f32 / 6.0;
                        let (mx, my) = (bx + back.0 * (2.0 + k * 7.0) + normal.0 * (i as f32 - 2.5) * 0.9 + sway * k, by + back.1 * (2.0 + k * 7.0) + normal.1 * (i as f32 - 2.5) * 0.9 + k * 3.0);
                        self.dot(mx, my, tone, 1.0)?;
                    }
                }
                for i in 0..12u32 {
                    let k = ((t * (0.9 + hash(i) * 1.1) + hash(i + 4) * 6.0).sin() * 0.5 + 0.5).powi(4);
                    let (sx, sy) = side(0.2 + hash(i + 8) * 0.8, (hash(i + 13) - 0.4) * 12.0);
                    self.sparkle(sx, sy, [0xffffff, 0xffd8f0, 0xd8f0ff][(i % 3) as usize], k)?;
                }
                if biting(self.s.phase) {
                    for (i, tone) in [0xff6a8a, 0xffc040, 0x6ad8a0, 0x6aa8ff].into_iter().enumerate() {
                        let r = 9.0 - i as f32;
                        for a in 0..14 {
                            let ang = PI + a as f32 * PI / 13.0;
                            self.dot(x + 6.0 + ang.cos() * r, y - 2.0 + ang.sin() * r * 0.7, tone, 0.85)?;
                        }
                    }
                }
            }
            Rod::Tempest => {
                // Vàng chạm tia sét; mây giông nhỏ trên ngọn, chốc chốc giáng sét vàng; cá cắn thì sét đánh xuống phao.
                for k in [0.3, 0.52, 0.74] {
                    let (x, y) = at(k);
                    self.dot(x - 1.0, y - 1.0, 0x7a5a10, 1.0)?;
                    self.dot(x, y, 0x7a5a10, 1.0)?;
                    self.dot(x - 1.0, y + 1.0, 0x7a5a10, 1.0)?;
                }
                self.running_light(at, 0xfff8c0, 1.0)?;
                let (x, y) = at(1.0);
                let (cx, cy) = (x + 3.0, y - 10.0);
                self.storm_cloud(cx, cy)?;
                let strike = (t * 0.9) % 1.0 < 0.12 || biting(self.s.phase) && (t * 3.0) % 1.0 < 0.3;
                if strike {
                    let seed = (t * 3.0) as u32;
                    let mut prev = (cx, cy + 3.0);
                    for s in 1..=4u32 {
                        let next = (cx + (hash(seed * 7 + s) - 0.5) * 6.0, cy + 3.0 + s as f32 * 3.0);
                        self.canvas.line(prev, next, &self.solid(0xfff07a, 1.0)?, 1.0);
                        prev = next;
                    }
                }
                for i in 0..14u32 {
                    let k = ((t * (1.5 + hash(i) * 2.0) + hash(i + 4) * 6.0).sin() * 0.5 + 0.5).powi(6);
                    let (sx, sy) = side(0.25 + hash(i + 8) * 0.75, (hash(i + 13) - 0.5) * 8.0);
                    self.dot(sx, sy, 0xfff07a, k)?;
                }
            }
            _ => {}
        }
        // Huyền thoại: giật cần lên thì toé một vòng hạt sáng quanh ngọn.
        if let Some(k) = self.reeling().filter(|_| self.legend_rod()) {
            let (x, y) = at(1.0);
            let tone = self.rod_glow();
            for i in 0..12 {
                let ang = i as f32 * PI / 6.0;
                let r = 3.0 + k * 16.0;
                self.dot(x + ang.cos() * r, y + ang.sin() * r, tone, 1.0 - k / 0.6)?;
            }
        }
        Ok(())
    }

    /// Cần hạng Huyền thoại trong số cần thêm sau.
    fn legend_rod(&self) -> bool {
        matches!(self.rod, Rod::Moon | Rod::Goldlotus | Rod::Phoenix | Rod::Aurora | Rod::Cosmos | Rod::Unicorn | Rod::Tempest)
    }

    /// Màu sáng chủ đạo của cần (quầng đêm, hạt toé).
    fn rod_glow(&self) -> u32 {
        match self.rod {
            Rod::Feather => 0x8ad8f0,
            Rod::Jade => 0x8af0c0,
            Rod::Porcelain => 0x8ab0ff,
            Rod::Spinlamp => 0xffa040,
            Rod::Moon => 0xe8f0ff,
            Rod::Goldlotus => 0xffe070,
            Rod::Phoenix => 0xff8a2a,
            Rod::Aurora => 0x6af0c8,
            Rod::Cosmos => 0xb890ff,
            Rod::Unicorn => 0xffc8ec,
            Rod::Tempest => 0xfff07a,
            _ => 0xffffff,
        }
    }

    /// Ánh sáng chạy dọc thân (hai ô sáng nối nhau), nhanh hơn `shine`.
    fn running_light(&self, at: &impl Fn(f32) -> (f32, f32), tone: u32, alpha: f32) -> Result<()> {
        let k = (self.now * 0.7) % 1.3;
        if k < 1.0 {
            for j in 0..4 {
                let a = (k - j as f32 * 0.02).max(0.0);
                let (x, y) = at(a);
                self.dot(x, y, tone, alpha * (1.0 - j as f32 * 0.22))?;
            }
        }
        Ok(())
    }

    /// Lông vũ từ gốc `(x, y)` tới `end`: sống lông sáng, phiến lông hai bên (tối, giữa, sáng).
    fn feather(&self, x: f32, y: f32, end: (f32, f32), (dark, mid, light): (u32, u32, u32)) -> Result<()> {
        let n = 10;
        for s in 0..=n {
            let k = s as f32 / n as f32;
            let (fx, fy) = (x + (end.0 - x) * k, y + (end.1 - y) * k);
            let w = if k < 0.2 { 0.0 } else { ((k - 0.2) * PI / 0.8).sin() * 2.0 };
            for d in 1..=w.round() as i32 {
                self.dot(fx, fy - d as f32, light, 1.0)?;
                self.dot(fx, fy + d as f32, if d as f32 >= w.round() { dark } else { mid }, 1.0)?;
            }
            self.dot(fx, fy, if k < 0.2 { 0xf8f4ec } else { mid }, 1.0)?;
        }
        Ok(())
    }

    /// Ngọc bội tròn có lỗ giữa, tâm (`x`, `y`).
    fn jade_disc(&self, x: f32, y: f32) -> Result<()> {
        self.rect(x - 2.0, y - 3.0, 5.0, 7.0, 0x1e4a32, 1.0)?;
        self.rect(x - 3.0, y - 2.0, 7.0, 5.0, 0x1e4a32, 1.0)?;
        self.rect(x - 2.0, y - 2.0, 5.0, 5.0, 0x4aa878, 1.0)?;
        self.rect(x - 2.0, y - 2.0, 2.0, 1.0, 0xa8f0c8, 1.0)?;
        self.dot(x - 2.0, y - 1.0, 0x8ad8a8, 1.0)?;
        self.rect(x + 1.0, y + 2.0, 2.0, 1.0, 0x2e7a52, 1.0)?;
        self.dot(x, y, 0x1e4a32, 1.0)
    }

    /// Đèn kéo quân nhỏ, tâm (`x`, `y`): khung đỏ, giấy vàng, hình cá chạy vòng bên trong; `scale` 1.
    fn spin_lantern(&self, x: f32, y: f32, _scale: f32) -> Result<()> {
        let t = self.now;
        self.rect(x - 4.0, y - 5.0, 9.0, 10.0, 0x5a1a10, 1.0)?;
        self.rect(x - 3.0, y - 4.0, 7.0, 8.0, if self.night { 0xffe8a0 } else { 0xf8d880 }, 1.0)?;
        self.rect(x - 3.0, y - 4.0, 7.0, 1.0, 0xfff4d0, 1.0)?;
        self.rect(x - 4.0, y - 6.0, 9.0, 1.0, 0xd83a2a, 1.0)?;
        self.rect(x - 4.0, y + 5.0, 9.0, 1.0, 0xd83a2a, 1.0)?;
        // Bóng cá chạy vòng: hai con nối đuôi trôi từ trái sang phải trên mặt giấy.
        for i in 0..2 {
            let k = (t * 0.6 + i as f32 * 0.5) % 1.0;
            let fx = (x - 3.0 + k * 7.0).floor();
            let fy = y - 1.0 + i as f32 * 2.0;
            for (dx, w) in [(0.0, 2.0), (-1.0, 1.0)] {
                let px = fx + dx;
                if px >= x - 3.0 && px + w <= x + 4.0 {
                    self.rect(px, fy, w, 1.0, 0x8a3a1a, 0.85)?;
                }
            }
        }
        self.rect(x, y + 6.0, 1.0, 2.0, 0xd8302a, 1.0)
    }

    /// Trăng khuyết bạc, tâm (`x`, `y`) bán kính 4.
    fn crescent(&self, x: f32, y: f32, tone: u32) -> Result<()> {
        let (x, y) = (x.round(), y.round());
        for dy in -4..=4 {
            for dx in -4..=4 {
                let (fx, fy) = (dx as f32 + 0.5, dy as f32 + 0.5);
                let outer = fx * fx + fy * fy <= 18.0;
                let cut = (fx - 2.0).powi(2) + (fy + 1.0).powi(2) <= 12.0;
                if outer && !cut {
                    let edge = fx * fx + fy * fy > 12.0 || (fx - 2.0).powi(2) + (fy + 1.0).powi(2) <= 16.0;
                    self.rect(x + dx as f32, y + dy as f32, 1.0, 1.0, if edge { mix(tone, 0x6a6a90, 0.35) } else { tone }, 1.0)?;
                }
            }
        }
        Ok(())
    }

    /// Hoa sen vàng ở (`x`, `y`): `open` 0 là búp, 1 là nở xoè.
    fn lotus_gold(&self, x: f32, y: f32, open: f32) -> Result<()> {
        let (dark, mid, light) = (0x9a6a10, 0xe0a828, 0xfff0a0);
        if open < 0.5 {
            self.rect(x - 2.0, y - 4.0, 5.0, 4.0, dark, 1.0)?;
            self.rect(x - 1.0, y - 5.0, 3.0, 5.0, mid, 1.0)?;
            self.rect(x - 1.0, y - 5.0, 1.0, 3.0, light, 1.0)?;
            self.dot(x, y - 6.0, light, 1.0)?;
        } else {
            for (dx, h) in [(-4.0, 2.0), (-3.0, 3.0), (-1.0, 5.0), (1.0, 5.0), (3.0, 3.0), (4.0, 2.0)] {
                self.rect(x + dx, y - h, 1.0, h, mid, 1.0)?;
                self.dot(x + dx, y - h, light, 1.0)?;
            }
            self.rect(x - 4.0, y, 9.0, 1.0, dark, 1.0)?;
            self.rect(x - 1.0, y - 2.0, 3.0, 2.0, 0xffe070, 1.0)?;
        }
        Ok(())
    }

    /// Chùm lông phượng ở ngọn: năm lông cong ra sau, đỏ cam vàng; `spread` xoè rộng hơn.
    fn phoenix_plume(&self, x: f32, y: f32, spread: f32) -> Result<()> {
        let t = self.now;
        for (i, tone) in [0xd8301a, 0xf05a1a, 0xff8a2a, 0xffb83a, 0xffe070].into_iter().enumerate() {
            let ang = -PI * 0.15 - i as f32 * 0.22 * spread + (t * 2.0 + i as f32).sin() * 0.06;
            let len = 8.0 + i as f32 * 1.5;
            for s in 0..len as i32 {
                let k = s as f32 / len;
                let r = s as f32;
                let curl = k * k * 3.0;
                self.dot(x + ang.cos() * r, y + ang.sin() * r + curl, if s as f32 > len - 2.0 { 0xfff4c0 } else { tone }, 1.0)?;
            }
        }
        Ok(())
    }

    /// Sừng kỳ lân xoắn ở ngọn: sọc vàng trắng xen kẽ, thon dần.
    fn horn(&self, x: f32, y: f32) -> Result<()> {
        for s in 0..9 {
            let w = (3.0 - s as f32 * 0.3).max(1.0).round();
            let (hx, hy) = (x + s as f32 * 0.5, y - 1.0 - s as f32);
            let tone = if (s + (self.now * 4.0) as i32) % 3 == 0 { 0xffffff } else if s % 2 == 0 { 0xf8d860 } else { 0xfff4c0 };
            self.rect((hx - w / 2.0).round(), hy.round(), w, 1.0, tone, 1.0)?;
        }
        Ok(())
    }

    /// Chấm sáng hình chữ thập (sáng nhất ở giữa), độ sáng `k`.
    fn sparkle(&self, x: f32, y: f32, tone: u32, k: f32) -> Result<()> {
        self.dot(x, y, tone, k)?;
        if k > 0.6 {
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                self.dot(x + dx, y + dy, tone, (k - 0.6) * 2.0)?;
            }
        }
        Ok(())
    }

    /// Đám mây giông nhỏ (xám tím, viền sáng vàng ở dưới), tâm (`x`, `y`).
    fn storm_cloud(&self, x: f32, y: f32) -> Result<()> {
        let (x, y) = (x.round(), y.round());
        let drift = ((self.now * 0.8).sin() * 1.0).round();
        let x = x + drift;
        self.rect(x - 5.0, y - 2.0, 11.0, 4.0, 0x2a2440, 1.0)?;
        self.rect(x - 3.0, y - 4.0, 7.0, 2.0, 0x2a2440, 1.0)?;
        self.rect(x - 4.0, y - 2.0, 9.0, 3.0, 0x5a5478, 1.0)?;
        self.rect(x - 2.0, y - 3.0, 5.0, 2.0, 0x7a7498, 1.0)?;
        self.rect(x - 2.0, y - 3.0, 2.0, 1.0, 0xa8a4c0, 1.0)?;
        self.rect(x - 4.0, y + 1.0, 9.0, 1.0, 0xd8b040, if self.night { 1.0 } else { 0.6 })
    }

    /// Quầng đêm của các cần thêm sau (gọi từ `rod_at_night`).
    pub(super) fn rod_more_night(&self, at: &impl Fn(f32) -> (f32, f32), side: &impl Fn(f32, f32) -> (f32, f32)) -> Result<()> {
        let t = self.now;
        let pulse = |speed: f32, phase: f32| (t * speed + phase).sin() * 0.5 + 0.5;
        let glow = self.rod_glow();
        match self.rod {
            Rod::Feather => {
                let (x, y) = at(0.05);
                self.halo(x - 3.0, y + 3.0, 5.0, glow, 0.2 + pulse(1.5, 0.0) * 0.1)?;
            }
            Rod::Jade => {
                self.canvas.line(at(0.2), at(0.95), &self.solid(glow, 0.18 + pulse(1.5, 0.0) * 0.08)?, 6.0);
                let (x, y) = at(0.12);
                self.halo(x, y + 6.0, 5.0, glow, 0.3)?;
            }
            Rod::Porcelain => {
                for (i, k) in [0.36, 0.68].into_iter().enumerate() {
                    let (x, y) = side(k, 2.6);
                    self.halo(x, y, 4.0, glow, 0.2 + pulse(2.0, i as f32 * 1.5) * 0.15)?;
                }
            }
            Rod::Spinlamp => {
                let (x, y) = at(1.0);
                self.halo(x, y + 9.0, 9.0, glow, 0.3 + pulse(3.0, 0.0) * 0.06)?;
            }
            Rod::Moon => {
                let (x, y) = at(1.0);
                self.halo(x + 1.0, y - 4.0, 10.0, 0xf0f0d0, 0.3 + pulse(1.2, 0.0) * 0.1)?;
                self.canvas.line(at(0.25), at(0.95), &self.solid(0xa8b8ff, 0.16)?, 6.0);
            }
            Rod::Goldlotus => {
                let (x, y) = at(1.0);
                self.halo(x, y - 3.0, 9.0, glow, 0.32 + pulse(2.0, 0.0) * 0.1)?;
                self.canvas.line(at(0.2), at(0.95), &self.solid(glow, 0.18)?, 6.0);
            }
            Rod::Phoenix => {
                let (x, y) = at(1.0);
                self.halo(x - 3.0, y - 3.0, 11.0 + pulse(8.0, 0.0), glow, 0.35)?;
                self.canvas.line(at(0.2), at(0.95), &self.solid(0xff6a2a, 0.2)?, 7.0);
            }
            Rod::Aurora => {
                for (i, tone) in [0x2ad8a0, 0x6ab8ff, 0xb890ff].into_iter().enumerate() {
                    let (x, y) = side(0.45 + i as f32 * 0.2, 7.0);
                    self.halo(x, y, 8.0, tone, 0.16 + pulse(1.5, i as f32) * 0.1)?;
                }
            }
            Rod::Cosmos => {
                let (x, y) = at(1.0);
                self.halo(x + 2.0, y - 7.0, 12.0, glow, 0.3 + pulse(1.5, 0.0) * 0.1)?;
            }
            Rod::Unicorn => {
                let (x, y) = at(1.0);
                self.halo(x + 2.0, y - 5.0, 8.0, 0xfff4d0, 0.35)?;
                self.canvas.line(at(0.2), at(0.95), &self.solid(glow, 0.2)?, 6.0);
            }
            Rod::Tempest => {
                let (x, y) = at(1.0);
                self.halo(x + 3.0, y - 9.0, 11.0, glow, 0.2 + pulse(5.0, 0.0) * 0.12)?;
                self.canvas.line(at(0.2), at(0.95), &self.solid(0xffd860, 0.22)?, 6.0);
            }
            _ => {}
        }
        Ok(())
    }

    /// Quầng đêm quanh phao của các cần thêm sau (gọi từ `bobber_glow`).
    pub(super) fn bobber_more_glow(&self, x: f32, cy: f32) -> Result<()> {
        let pulse = (self.now * 2.5).sin() * 0.5 + 0.5;
        if matches!(self.rod, Rod::Feather | Rod::Jade | Rod::Porcelain | Rod::Spinlamp) || self.legend_rod() {
            let r = if self.legend_rod() { 8.0 } else { 6.0 };
            self.halo(x, cy - 2.0, r, self.rod_glow(), 0.25 + pulse * 0.12)?;
        }
        Ok(())
    }

    /// Phao của các cần thêm sau, giữa ở (`x`, `cy`) (gọi từ `draw_bobber`).
    pub(super) fn bobber_more(&self, x: f32, cy: f32) -> Result<()> {
        let t = self.now;
        let (x, cy) = (x.round(), cy.round());
        let edge = 0x2a1e1a;
        match self.rod {
            Rod::Feather => {
                // Phao lông: que trắng, phiến lông xanh ngọc.
                self.rect(x - 1.0, cy - 9.0, 2.0, 11.0, edge, 1.0)?;
                self.rect(x, cy - 8.0, 1.0, 10.0, 0xf8f4ec, 1.0)?;
                for (dy, tone) in [(-8.0, 0xa8e0f0), (-7.0, 0x4aa8c8), (-6.0, 0x4aa8c8), (-5.0, 0x2a6a8a)] {
                    self.dot(x - 1.0, cy + dy, tone, 1.0)?;
                    self.dot(x + 1.0, cy + dy, tone, 1.0)?;
                }
            }
            Rod::Jade => {
                self.rect(x - 3.0, cy - 4.0, 6.0, 5.0, 0x1e4a32, 1.0)?;
                self.rect(x - 2.0, cy - 5.0, 4.0, 7.0, 0x1e4a32, 1.0)?;
                self.rect(x - 2.0, cy - 4.0, 4.0, 5.0, 0x4aa878, 1.0)?;
                self.rect(x - 2.0, cy - 4.0, 2.0, 1.0, 0xa8f0c8, 1.0)?;
                self.rect(x - 1.0, cy - 6.0, 2.0, 1.0, 0xf0c850, 1.0)?;
            }
            Rod::Porcelain => {
                // Bình gốm nhỏ: miệng, cổ, thân phình, dải lam.
                self.rect(x - 2.0, cy - 8.0, 4.0, 1.0, edge, 1.0)?;
                self.rect(x - 1.0, cy - 7.0, 2.0, 2.0, 0xf4f6fa, 1.0)?;
                self.rect(x - 3.0, cy - 5.0, 6.0, 6.0, 0x3a4a7a, 1.0)?;
                self.rect(x - 2.0, cy - 5.0, 4.0, 6.0, 0xf4f6fa, 1.0)?;
                self.rect(x - 2.0, cy - 3.0, 4.0, 1.0, 0x2a5ad0, 1.0)?;
                self.dot(x - 2.0, cy - 5.0, 0xffffff, 1.0)?;
            }
            Rod::Spinlamp => self.spin_lantern(x, cy - 4.0, 1.0)?,
            Rod::Moon => {
                // Ngọc trai trăng có trăng khuyết nhỏ.
                self.rect(x - 2.0, cy - 5.0, 5.0, 6.0, 0x3a4470, 1.0)?;
                self.rect(x - 1.0, cy - 5.0, 3.0, 6.0, 0xe8ecff, 1.0)?;
                self.rect(x - 2.0, cy - 4.0, 5.0, 4.0, 0xe8ecff, 1.0)?;
                self.dot(x - 1.0, cy - 4.0, 0xffffff, 1.0)?;
                self.dot(x + 1.0, cy - 2.0, 0xa8b4e0, 1.0)?;
                self.crescent(x + 1.0, cy - 10.0, 0xf0e4a0)?;
            }
            Rod::Goldlotus => self.lotus_gold(x, cy, 1.0)?,
            Rod::Phoenix => {
                // Phao lông lửa: thân đỏ, ngọn lửa nhảy múa.
                self.rect(x - 2.0, cy - 4.0, 4.0, 5.0, 0x5a1008, 1.0)?;
                self.rect(x - 1.0, cy - 4.0, 2.0, 5.0, 0xd8401a, 1.0)?;
                for i in 0..3 {
                    let h = 3.0 + ((t * 10.0 + i as f32 * 2.0).sin().abs() * 3.0).round();
                    let tone = [0xffe070, 0xff9a2a, 0xff5a1a][i];
                    self.rect(x - 1.0 + i as f32 - 1.0 + 1.0, cy - 4.0 - h, 1.0, h, tone, 1.0)?;
                }
            }
            Rod::Aurora => {
                let colors = [0x2ad8a0, 0x6ab8ff, 0xb890ff];
                let tone = colors[((t * 1.5) as usize) % 3];
                self.rect(x - 3.0, cy - 5.0, 6.0, 6.0, 0x0e2a3a, 1.0)?;
                self.rect(x - 2.0, cy - 5.0, 4.0, 6.0, tone, 1.0)?;
                self.rect(x - 3.0, cy - 4.0, 6.0, 4.0, tone, 1.0)?;
                self.rect(x - 2.0, cy - 4.0, 2.0, 1.0, 0xffffff, 1.0)?;
            }
            Rod::Cosmos => {
                // Hành tinh có vành.
                self.rect(x - 2.0, cy - 6.0, 5.0, 6.0, 0x3a1a6a, 1.0)?;
                self.rect(x - 1.0, cy - 6.0, 3.0, 6.0, 0x8a6ad8, 1.0)?;
                self.rect(x - 2.0, cy - 5.0, 5.0, 4.0, 0x8a6ad8, 1.0)?;
                self.rect(x - 1.0, cy - 5.0, 1.0, 1.0, 0xd8c8ff, 1.0)?;
                self.rect(x - 4.0, cy - 3.0, 9.0, 1.0, 0xf0d8a0, 1.0)?;
                self.dot(x - 4.0, cy - 2.0, 0xc8a870, 1.0)?;
                self.dot(x + 4.0, cy - 4.0, 0xc8a870, 1.0)?;
            }
            Rod::Unicorn => {
                self.rect(x - 3.0, cy - 4.0, 6.0, 5.0, 0x9a6a8a, 1.0)?;
                self.rect(x - 2.0, cy - 4.0, 4.0, 5.0, 0xffe8f4, 1.0)?;
                self.rect(x - 3.0, cy - 3.0, 6.0, 3.0, 0xffe8f4, 1.0)?;
                self.dot(x - 2.0, cy - 3.0, 0xffffff, 1.0)?;
                self.horn(x - 0.5, cy - 3.0)?;
            }
            Rod::Tempest => {
                self.rect(x - 3.0, cy - 5.0, 6.0, 6.0, 0x5a3a08, 1.0)?;
                self.rect(x - 2.0, cy - 5.0, 4.0, 6.0, 0xf0c040, 1.0)?;
                self.rect(x - 3.0, cy - 4.0, 6.0, 4.0, 0xf0c040, 1.0)?;
                self.dot(x, cy - 4.0, 0x7a4a08, 1.0)?;
                self.dot(x - 1.0, cy - 3.0, 0x7a4a08, 1.0)?;
                self.dot(x, cy - 2.0, 0x7a4a08, 1.0)?;
                self.dot(x - 2.0, cy - 4.0, 0xfff8c0, 1.0)?;
                if (t * 3.0) % 1.0 < 0.2 {
                    for (dx, dy) in [(-4.0, -6.0), (4.0, -5.0), (0.0, -8.0)] {
                        self.dot(x + dx, cy + dy, 0xfff07a, 1.0)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}
