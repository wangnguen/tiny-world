//! Các kiểu hồ thêm sau (giá ở `packages/core/src/tackle.json`).
//!
//! Quy ước theo hạng (đắt hơn thì nhiều chi tiết hơn):
//! - Thường (≤ 500 xu): 3 tông + viền, đứng yên (chỉ mặt nước gợn như mọi hồ).
//! - Quý (1.501–3.999 xu): 4 tông + viền, hai chuyển động, tối đa 6 hạt, ban đêm có quầng sáng.
//! - Huyền thoại (từ 4.000 xu): thêm hiệu ứng riêng lúc cá cắn (`Bite`, `Fight`) và lúc giật lên (`Reel`), 8–16 hạt,
//!   ánh sáng chạy, nhiều lớp.
//!
//! Mọi hình theo ô nguyên px, ánh sáng từ trên bên trái; cây vẽ qua `Pixels` (pond/trees.rs).

use super::super::trees::{Bark, Leaves, Pixels};
use super::super::{mix, Scene};
use super::{hash, Style, TREE_GAP};
use crate::sim::fishing::Phase;
use anyhow::Result;
use std::f32::consts::PI;

impl Scene<'_> {
    /// Cá đang cắn câu hay kéo co.
    fn pond_biting(&self) -> bool {
        matches!(self.s.phase, Phase::Bite | Phase::Fight)
    }

    /// Giây đã qua của pha giật cần (`None`: không phải lúc giật).
    fn pond_reeling(&self) -> Option<f32> {
        matches!(self.s.phase, Phase::Reel { .. }).then_some(self.s.time as f32)
    }

    /// Ô 1 px.
    fn cell(&self, x: f32, y: f32, hex: u32, alpha: f32) -> Result<()> {
        if alpha > 0.01 {
            self.rect(x.round(), y.round(), 1.0, 1.0, hex, alpha.min(1.0))?;
        }
        Ok(())
    }

    /// Đồ phía sau (vẽ trước lòng ao) của các hồ thêm sau.
    pub(super) fn backdrop_more(&self) -> Result<()> {
        let (left, right, top, floor) = self.bounds();
        let t = self.now;
        match self.style {
            Style::Cloud => {
                // Mây trôi chậm phía sau.
                for (i, (y, w)) in [(top - 52.0, 22.0), (top - 34.0, 16.0), (top - 70.0, 12.0)].into_iter().enumerate() {
                    let span = right - left + 60.0;
                    let x = left - 30.0 + (hash(i as u32 + 3) * span + t * (1.5 + i as f32)) % span;
                    self.puff(x.round(), y, w, 0.75)?;
                }
            }
            Style::Polar => {
                // Màn cực quang buông sau ao, uốn lượn; ban đêm rực hơn.
                let strength = if self.night { 0.55 } else { 0.22 };
                let colors = [0x3af0a8, 0x4ae0d0, 0x6ab8ff, 0xa890ff];
                let mut x = left - 20.0;
                let mut i = 0;
                while x < right + 30.0 {
                    let wave = (x * 0.05 + t * 0.7).sin() * 6.0 + (x * 0.11 - t * 0.4).sin() * 3.0;
                    let h = 14.0 + ((x * 0.09 + t * 0.5).sin() * 0.5 + 0.5) * 16.0;
                    let y0 = (top - 78.0 + wave).round();
                    let tone = colors[(i / 6) % colors.len()];
                    for j in 0..h as i32 {
                        let fade = 1.0 - j as f32 / h;
                        self.cell(x, y0 + j as f32, tone, strength * fade)?;
                    }
                    x += 2.0;
                    i += 1;
                }
            }
            Style::Moon => {
                // Trăng tròn có miệng hố, quầng sáng.
                let (mx, my) = ((right + 6.0).round(), (top - 74.0).round());
                self.halo(mx, my, 18.0, 0xf8f4d8, if self.night { 0.22 } else { 0.12 })?;
                for dy in -8..=8 {
                    for dx in -8..=8 {
                        let (fx, fy) = (dx as f32 + 0.5, dy as f32 + 0.5);
                        let d = fx * fx + fy * fy;
                        if d > 72.0 {
                            continue;
                        }
                        let tone = if d > 58.0 {
                            0xc8c0a0
                        } else if fx + fy < -5.0 {
                            0xfffcf0
                        } else if fx + fy > 6.0 {
                            0xe0d8b8
                        } else {
                            0xf4eed0
                        };
                        self.rect(mx + dx as f32, my + dy as f32, 1.0, 1.0, tone, 1.0)?;
                    }
                }
                for (dx, dy, w) in [(-3.0, -2.0, 3.0), (2.0, 2.0, 2.0), (-1.0, 4.0, 2.0), (3.0, -4.0, 1.0)] {
                    self.rect(mx + dx, my + dy, w, 1.0, 0xd8d0b0, 1.0)?;
                    self.rect(mx + dx, my + dy + 1.0, w, 1.0, 0xfffcf0, 1.0)?;
                }
            }
            Style::Worldtree => self.world_tree(right + TREE_GAP, floor)?,
            _ => {}
        }
        Ok(())
    }

    /// Đồ dưới nước của các hồ thêm sau.
    pub(super) fn underwater_more(&self, left: f32, right: f32, top: f32, floor: f32) -> Result<()> {
        let t = self.now;
        let w = right - left;
        match self.style {
            Style::Mushroom => {
                // Phù du phát sáng lơ lửng.
                for i in 0..10u32 {
                    let k = ((t * (0.6 + hash(i) * 0.8) + hash(i + 7) * 6.0).sin() * 0.5 + 0.5).powi(2);
                    let x = left + 4.0 + hash(i + 20) * (w - 8.0) + (t * 0.5 + i as f32).sin() * 2.0;
                    let y = top + 4.0 + hash(i + 50) * (floor - top - 9.0);
                    self.cell(x, y, if i % 2 == 0 { 0x7af0f0 } else { 0xc8a0ff }, 0.3 + 0.6 * k)?;
                }
            }
            Style::Palace => self.sea_palace(left, right, floor)?,
            Style::Worldtree => {
                // Rễ cây thần cắm xuống nước, mạch sáng chạy theo rễ.
                let x0 = right - 2.0;
                for (i, (dx, len)) in [(0.0, 18.0), (-7.0, 14.0), (-14.0, 10.0)].into_iter().enumerate() {
                    for j in 0..len as i32 {
                        let k = j as f32 / len;
                        let x = (x0 + dx - k * 8.0 - (k * PI).sin() * 3.0).round();
                        let y = (top - 1.0 + j as f32 * 0.9).round();
                        self.rect(x, y, 2.0, 1.0, 0x3e2e1a, 0.95)?;
                        let pulse = ((t * 1.5 - k * 3.0 - i as f32).sin() * 0.5 + 0.5).powi(3);
                        self.cell(x, y, 0x7affd0, 0.8 * pulse)?;
                    }
                }
            }
            Style::Golddragon => {
                // Vảy vàng lấp lánh dưới đáy.
                for i in 0..10u32 {
                    let k = ((t * (1.0 + hash(i)) + hash(i + 9) * 6.0).sin() * 0.5 + 0.5).powi(4);
                    let x = left + 6.0 + hash(i + 30) * (w - 12.0);
                    self.rect(x.round(), floor - 4.0 - (i % 2) as f32, 2.0, 1.0, 0xf0c040, 0.5 + 0.5 * k)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Đồ nổi trên mặt nước của các hồ thêm sau.
    pub(super) fn floating_more(&self, left: f32, right: f32, top: f32) -> Result<()> {
        let w = right - left;
        let t = self.now;
        match self.style {
            Style::Duckweed => {
                // Bèo tấm phủ từng mảng, bèo tây có hoa tím (đứng yên).
                for patch in 0..5u32 {
                    let cx = left + 10.0 + hash(patch + 40) * (w - 20.0);
                    let n = 6 + (hash(patch) * 6.0) as u32;
                    for i in 0..n {
                        let x = (cx + (hash(patch * 31 + i) - 0.5) * 22.0).round();
                        let tone = [0x4a8a2a, 0x6ab83a, 0x9ad860][(i % 3) as usize];
                        self.rect(x, top - 1.0, 2.0, 1.0, tone, 1.0)?;
                        if i % 3 == 2 {
                            self.rect(x, top, 2.0, 1.0, 0x2e5a1e, 0.9)?;
                        }
                    }
                }
                for fx in [0.22, 0.74] {
                    let x = (left + w * fx).round();
                    self.rect(x - 4.0, top - 3.0, 9.0, 3.0, 0x2e5a1e, 1.0)?;
                    self.rect(x - 3.0, top - 3.0, 3.0, 2.0, 0x6ab83a, 1.0)?;
                    self.rect(x + 1.0, top - 3.0, 3.0, 2.0, 0x4a8a2a, 1.0)?;
                    self.rect(x, top - 8.0, 1.0, 5.0, 0x4a8a2a, 1.0)?;
                    self.rect(x - 1.0, top - 9.0, 3.0, 3.0, 0x6a4a9a, 1.0)?;
                    self.rect(x - 1.0, top - 9.0, 2.0, 1.0, 0xb8a0e8, 1.0)?;
                    self.cell(x, top - 8.0, 0xf0d040, 1.0)?;
                }
            }
            Style::Well => {
                for fx in [0.35, 0.62] {
                    let x = (left + w * fx).round();
                    self.rect(x, top - 1.0, 3.0, 1.0, 0x8a9a3a, 1.0)?;
                    self.cell(x + 1.0, top - 2.0, 0xb0b84a, 1.0)?;
                }
            }
            Style::Polar => {
                // Tảng băng trôi có chim cánh cụt.
                let bob = ((t * 0.8).sin() * 0.5).round();
                let x = (left + w * 0.55).round();
                self.rect(x - 1.0, top - 3.0 + bob, 20.0, 5.0, 0x5a7a9a, 1.0)?;
                self.rect(x, top - 3.0 + bob, 18.0, 4.0, 0xe8f6ff, 1.0)?;
                self.rect(x, top + 1.0 + bob, 18.0, 1.0, 0xa8d0e8, 1.0)?;
                self.rect(x + 2.0, top - 3.0 + bob, 8.0, 1.0, 0xffffff, 1.0)?;
                self.penguin(x + 12.0, top - 3.0 + bob)?;
            }
            Style::Moon => {
                // Bóng trăng trên mặt nước: các vạch sáng lung linh, ánh sáng chạy ngang; cá cắn thì sáng loá.
                let mx = right + 6.0;
                let bright = if self.pond_biting() { 1.0 } else { 0.7 };
                for j in 0..8 {
                    let y = top + 1.0 + j as f32 * 2.5;
                    let half = 10.0 - j as f32 * 0.9 + (t * 2.0 + j as f32).sin() * 2.0;
                    let cx = mx - 30.0 - j as f32 * 4.0;
                    let x0 = (cx - half).round();
                    for x in x0 as i32..(cx + half).round() as i32 {
                        if (x as f32) < right - 2.0 && (x + j) % 3 != 0 {
                            let run = (((x as f32) * 0.2 - t * 3.0).sin() * 0.5 + 0.5).powi(2);
                            self.cell(x as f32, y, 0xfffcf0, (0.35 + run * 0.5) * bright)?;
                        }
                    }
                }
                if let Some(k) = self.pond_reeling() {
                    // Giật cần: cột sáng trăng chiếu xuống chỗ phao.
                    let bx = self.x(self.s.bobber).round();
                    let fade = (1.0 - k / 0.6).max(0.0);
                    for y in (top - 90.0) as i32..top as i32 {
                        self.rect(bx - 2.0, y as f32, 5.0, 1.0, 0xfffcf0, 0.25 * fade)?;
                        self.cell(bx, y as f32, 0xffffff, 0.6 * fade)?;
                    }
                }
            }
            Style::Golddragon => self.gold_dragon(left, right, top)?,
            _ => {}
        }
        // Huyền thoại: cá cắn thì vòng sóng sáng quanh phao.
        if self.pond_biting() && matches!(self.style, Style::Palace | Style::Moon | Style::Worldtree | Style::Golddragon) {
            let bx = self.x(self.s.bobber);
            let tone = match self.style {
                Style::Palace => 0x9af8ff,
                Style::Moon => 0xfffcf0,
                Style::Worldtree => 0x7affd0,
                _ => 0xffe070,
            };
            for r in 0..2 {
                let k = ((self.s.time as f32 * 1.2 + r as f32 * 0.5) % 1.0).max(0.0);
                let rx = 3.0 + k * 12.0;
                for a in 0..24 {
                    let ang = a as f32 * PI / 12.0;
                    self.cell(bx + ang.cos() * rx, top + ang.sin() * rx * 0.25, tone, 0.9 * (1.0 - k))?;
                }
            }
        }
        Ok(())
    }

    /// Đồ trên bờ hai bên của các hồ thêm sau.
    pub(super) fn banks_more(&self) -> Result<()> {
        let (left, right, top, _) = self.bounds();
        let t = self.now;
        let grass = (0x6fb04a, 0x9ad468, 0x2e5420);
        match self.style {
            Style::Duckweed => {
                self.mound(left - 7.0, left + 3.0, top, grass.0, grass.1, grass.2)?;
                self.mound(right - 3.0, right + 9.0, top, grass.0, grass.1, grass.2)?;
                // Khóm cói đứng yên: ba tông, viền tối.
                for (i, (dx, h)) in [(0.0, 16.0), (2.0, 22.0), (4.0, 13.0), (7.0, 19.0)].into_iter().enumerate() {
                    let x = right + dx;
                    self.rect(x, top - 5.0 - h, 1.0, h, if i % 2 == 0 { 0x6a9a3a } else { 0x4a7a2a }, 1.0)?;
                    self.cell(x, top - 6.0 - h, 0x9ac860, 1.0)?;
                }
                // Cọc tre cắm bờ trái.
                self.rect(left - 4.0, top - 14.0, 3.0, 10.0, 0x4a4a1a, 1.0)?;
                self.rect(left - 3.0, top - 14.0, 1.0, 10.0, 0xb8b860, 1.0)?;
                self.rect(left - 4.0, top - 10.0, 3.0, 1.0, 0x6a6a2a, 1.0)?;
            }
            Style::Well => {
                // Bờ đá ong: từng viên gạch đỏ có lỗ rỗ.
                for (x0, x1) in [(left - 8.0, left + 3.0), (right - 3.0, right + 13.0)] {
                    let mut y = top - 9.0;
                    let mut row = 0;
                    while y < top - 1.0 {
                        let mut x = x0 + if row % 2 == 0 { 0.0 } else { -2.0 };
                        while x < x1 {
                            let bw = 5.0f32.min(x1 - x.max(x0));
                            let bx = x.max(x0);
                            self.rect(bx, y, bw, 3.0, 0x3a1a10, 1.0)?;
                            self.rect(bx, y, (bw - 1.0).max(1.0), 2.0, 0xb0603a, 1.0)?;
                            self.rect(bx, y, (bw - 1.0).max(1.0), 1.0, 0xd0805a, 1.0)?;
                            if bw >= 4.0 {
                                self.cell(bx + 2.0, y + 1.0, 0x7a3a24, 1.0)?;
                            }
                            x += 5.0;
                        }
                        y += 3.0;
                        row += 1;
                    }
                }
                // Khung giếng: hai cột gỗ đứng trên bờ gạch, xà ngang, ròng rọc, dây và gầu treo giữa hai cột.
                let (a, b, h) = (right - 2.0, right + 10.0, 34.0);
                for x in [a, b] {
                    self.rect(x - 1.0, top - 9.0 - h, 4.0, h, 0x3a2414, 1.0)?;
                    self.rect(x, top - 9.0 - h, 2.0, h, 0x8a5e36, 1.0)?;
                    self.rect(x, top - 9.0 - h, 1.0, h, 0xb08050, 1.0)?;
                }
                self.rect(a - 2.0, top - 11.0 - h, b - a + 6.0, 3.0, 0x3a2414, 1.0)?;
                self.rect(a - 1.0, top - 11.0 - h, b - a + 4.0, 2.0, 0x8a5e36, 1.0)?;
                let (px, py) = ((a + b) / 2.0 + 1.0, top - 7.0 - h);
                self.rect(px - 2.0, py - 1.0, 5.0, 4.0, 0x3a2414, 1.0)?;
                self.rect(px - 1.0, py, 3.0, 2.0, 0x9a9a90, 1.0)?;
                self.rect(px, py + 3.0, 1.0, 16.0, 0xd8c890, 1.0)?;
                let gy = py + 19.0;
                self.rect(px - 3.0, gy, 7.0, 5.0, 0x3a2414, 1.0)?;
                self.rect(px - 2.0, gy, 5.0, 4.0, 0x8a5e36, 1.0)?;
                self.rect(px - 2.0, gy + 1.0, 5.0, 1.0, 0x5a3a20, 1.0)?;
                self.rect(px - 2.0, gy - 1.0, 5.0, 1.0, 0x3a2414, 1.0)?;
                // Chum nước ở bờ trái.
                let (jx, jy) = (left - 8.0, top - 9.0);
                self.rect(jx, jy - 9.0, 8.0, 9.0, 0x3a1a10, 1.0)?;
                self.rect(jx + 1.0, jy - 9.0, 6.0, 8.0, 0x8a4a2a, 1.0)?;
                self.rect(jx + 1.0, jy - 8.0, 2.0, 6.0, 0xb06a3a, 1.0)?;
                self.rect(jx + 1.0, jy - 10.0, 6.0, 1.0, 0x3a1a10, 1.0)?;
            }
            Style::Mushroom => {
                let (moss, light, edge) = (0x3a6a4a, 0x5a8a5a, 0x101810);
                self.mound(left - 7.0, left + 3.0, top, moss, light, edge)?;
                self.mound(right - 3.0, right + 9.0, top, moss, light, edge)?;
                let caps = [
                    (right + 2.0, top - 5.0, 26.0, 16.0, 0x4ae0e0),
                    (right - 3.0, top - 5.0, 9.0, 7.0, 0xb07af0),
                    (right + 10.0, top - 5.0, 12.0, 8.0, 0xb07af0),
                    (left - 5.0, top - 5.0, 8.0, 7.0, 0x4ae0e0),
                    (left, top - 5.0, 5.0, 5.0, 0xb07af0),
                ];
                for (i, (x, y, h, w, tone)) in caps.into_iter().enumerate() {
                    let pulse = (t * 1.6 + i as f32 * 1.1).sin() * 0.5 + 0.5;
                    self.mushroom(x, y, h, w, tone, pulse)?;
                }
                // Bào tử bay lên từ mũ nấm.
                for i in 0..6u32 {
                    let k = (t * (0.12 + hash(i) * 0.08) + hash(i + 4)) % 1.0;
                    let (x, _, h, _, tone) = caps[(i % 3) as usize];
                    let sx = x + (hash(i + 8) - 0.5) * 12.0 + (t + i as f32).sin() * 3.0;
                    self.cell(sx, top - 5.0 - h - 2.0 - k * 30.0, tone, 0.9 * (1.0 - k))?;
                }
            }
            Style::Cloud => {
                // Bờ mây bông: ba lớp tròn, viền xám xanh; ban đêm ánh bạc.
                for (x0, x1) in [(left - 9.0, left + 4.0), (right - 4.0, right + 12.0)] {
                    self.cloud_bank(x0, x1, top)?;
                }
                // Đèn sao nhỏ treo lơ lửng bên phải.
                let bob = ((t * 1.1).sin() * 1.5).round();
                let (sx, sy) = (right + 22.0, top - 30.0 + bob);
                if self.night {
                    self.halo(sx, sy, 8.0, 0xfff0a0, 0.3)?;
                }
                self.rect(sx, sy - 12.0, 1.0, 10.0, 0xc8d4e8, 0.8)?;
                self.star(sx + 0.5, sy, 3.0, 0xffe070)?;
                // Nắng lấp lánh trên mây.
                for i in 0..4u32 {
                    let k = ((t * (1.0 + hash(i)) + hash(i + 3) * 6.0).sin() * 0.5 + 0.5).powi(4);
                    let x = if i < 2 { left - 7.0 + hash(i + 5) * 10.0 } else { right - 2.0 + hash(i + 5) * 12.0 };
                    self.cell(x, top - 9.0 - hash(i + 9) * 3.0, 0xffffff, k)?;
                }
            }
            Style::Temple => {
                let edge = 0x2e2e26;
                for (x, y, w, h, tone) in [
                    (left - 9.0, top - 7.0, 10.0, 7.0, 0x9a9a88),
                    (left - 1.0, top - 4.0, 7.0, 5.0, 0x8a8a7a),
                    (right - 7.0, top - 5.0, 21.0, 6.0, 0x9a9a88),
                ] {
                    self.stone(x, y, w, h, tone, edge)?;
                    self.rect(x + 1.0, y - 1.0, 3.0, 1.0, 0x5a8a3a, 1.0)?;
                }
                // Bia đá rêu phủ bên trái.
                self.rect(left - 7.0, top - 20.0, 7.0, 13.0, edge, 1.0)?;
                self.rect(left - 6.0, top - 19.0, 5.0, 12.0, 0x8a8a7a, 1.0)?;
                self.rect(left - 6.0, top - 19.0, 5.0, 1.0, 0xa8a898, 1.0)?;
                for dy in [-16.0, -14.0, -12.0] {
                    self.rect(left - 5.0, top + dy, 3.0, 1.0, 0x5a5a4c, 1.0)?;
                }
                self.rect(left - 6.0, top - 9.0, 2.0, 2.0, 0x5a8a3a, 1.0)?;
                // Miếu ngồi trọn trên phiến đá bờ phải, không chìa ra ngoài.
                self.shrine(right + 3.0, top - 5.0)?;
            }
            Style::Polar => {
                self.mound(left - 7.0, left + 3.0, top, 0xffffff, 0xffffff, 0x5a7a9a)?;
                self.mound(right - 3.0, right + 11.0, top, 0xffffff, 0xffffff, 0x5a7a9a)?;
                // Tinh thể băng nhô lên.
                for (x, h, tone) in [(right + 2.0, 9.0, 0xa8e0ff), (right + 5.0, 13.0, 0xd8f4ff), (right + 8.0, 7.0, 0x8ac8f0), (left - 4.0, 7.0, 0xd8f4ff)] {
                    self.rect(x - 1.0, top - 5.0 - h, 3.0, h, 0x5a7a9a, 1.0)?;
                    self.rect(x, top - 5.0 - h, 1.0, h, tone, 1.0)?;
                    self.cell(x, top - 6.0 - h, 0x5a7a9a, 1.0)?;
                    let glint = ((t * 2.0 + x * 0.3).sin() * 0.5 + 0.5).powi(4);
                    self.cell(x, top - 4.0 - h, 0xffffff, glint)?;
                }
                self.penguin(left - 2.0, top - 5.0)?;
            }
            Style::Palace => {
                // Cột san hô đầu ngọc trai hai bên, vỏ sò trên cát.
                let (sand, light, edge) = (0xf0dcc0, 0xfff0dc, 0x8a6a4a);
                self.mound(left - 7.0, left + 3.0, top, sand, light, edge)?;
                self.mound(right - 3.0, right + 9.0, top, sand, light, edge)?;
                for (x, h) in [(left - 5.0, 18.0), (right + 3.0, 24.0)] {
                    self.rect(x - 1.0, top - 5.0 - h, 6.0, h, 0x6a2a2a, 1.0)?;
                    self.rect(x, top - 5.0 - h, 4.0, h, 0xe86a5a, 1.0)?;
                    self.rect(x, top - 5.0 - h, 1.0, h, 0xff9a88, 1.0)?;
                    let mut y = top - 3.0 - h;
                    while y < top - 6.0 {
                        self.rect(x, y, 4.0, 1.0, 0xc8483a, 1.0)?;
                        y += 4.0;
                    }
                    let glow = (t * 2.0 + x * 0.2).sin() * 0.5 + 0.5;
                    if self.night {
                        self.halo(x + 2.0, top - 8.0 - h, 5.0, 0xf8f0ff, 0.25 + glow * 0.15)?;
                    }
                    self.rect(x, top - 9.0 - h, 4.0, 4.0, 0x8a7a9a, 1.0)?;
                    self.rect(x + 1.0, top - 9.0 - h, 2.0, 4.0, 0xf8f4ff, 1.0)?;
                    self.rect(x, top - 8.0 - h, 4.0, 2.0, 0xf8f4ff, 1.0)?;
                    self.cell(x + 1.0, top - 8.0 - h, 0xffffff, 1.0)?;
                }
                self.rect(right - 1.0, top - 7.0, 4.0, 2.0, 0xf0a0b0, 1.0)?;
                self.rect(right, top - 8.0, 2.0, 1.0, 0xf8c8d0, 1.0)?;
            }
            Style::Moon => {
                let (stone, light, edge) = (0xd8d8e8, 0xf4f4ff, 0x5a5a7a);
                self.mound(left - 7.0, left + 3.0, top, stone, light, edge)?;
                self.mound(right - 3.0, right + 11.0, top, stone, light, edge)?;
                self.moon_rabbit(right + 4.0, top - 5.0)?;
                // Bụi trăng lơ lửng.
                for i in 0..12u32 {
                    let k = ((t * (0.5 + hash(i) * 0.8) + hash(i + 3) * 6.0).sin() * 0.5 + 0.5).powi(3);
                    let x = left - 10.0 + hash(i + 20) * (right - left + 40.0) + (t * 0.4 + i as f32).sin() * 4.0;
                    let y = top - 12.0 - hash(i + 40) * 60.0 - (t * 1.5 + hash(i) * 20.0) % 8.0;
                    self.cell(x, y, if i % 3 == 0 { 0xfff8d0 } else { 0xe8ecff }, k)?;
                }
            }
            Style::Worldtree => {
                let (lush, light, edge) = (0x3a8a5a, 0x5ab87a, 0x12301e);
                self.mound(left - 7.0, left + 3.0, top, lush, light, edge)?;
                self.mound(right - 3.0, right + 11.0, top, lush, light, edge)?;
                for (x, h) in [(left - 5.0, 5.0), (left - 2.0, 7.0)] {
                    self.rect(x, top - 5.0 - h, 1.0, h, 0x3a8a5a, 1.0)?;
                    self.cell(x, top - 6.0 - h, 0x9affd8, 0.9)?;
                }
            }
            Style::Golddragon => {
                // Bờ đá đỏ viền vàng; cột đèn đỏ bên trái; cổng nhỏ mái cong bên phải.
                let (stone, light, edge) = (0xa8301e, 0xd8503a, 0x3a0a08);
                self.mound(left - 7.0, left + 3.0, top, stone, light, edge)?;
                self.mound(right - 3.0, right + 11.0, top, stone, light, edge)?;
                self.rect(left - 7.0, top - 2.0, 10.0, 1.0, 0xf0c040, 1.0)?;
                self.rect(right - 3.0, top - 2.0, 14.0, 1.0, 0xf0c040, 1.0)?;
                let lx = left - 4.0;
                self.rect(lx - 1.0, top - 24.0, 3.0, 19.0, 0x3a0a08, 1.0)?;
                self.rect(lx, top - 24.0, 1.0, 19.0, 0xc8402a, 1.0)?;
                if self.night {
                    self.halo(lx + 0.5, top - 27.0, 7.0, 0xffb040, 0.3)?;
                }
                self.rect(lx - 2.0, top - 30.0, 5.0, 6.0, 0x5a1008, 1.0)?;
                self.rect(lx - 1.0, top - 29.0, 3.0, 4.0, if self.night { 0xffe070 } else { 0xe8402a }, 1.0)?;
                self.rect(lx - 2.0, top - 31.0, 5.0, 1.0, 0xf0c040, 1.0)?;
                // Hai chân cổng đứng trên bờ đá (bờ tới `right + 11`).
                self.gate(right + 4.0, top - 5.0)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Hiệu ứng bay lơ lửng của các hồ thêm sau.
    pub(super) fn ambient_more(&self) -> Result<()> {
        let (left, right, top, _) = self.bounds();
        let t = self.now;
        let w = right - left + 30.0;
        let x0 = left - 10.0;
        match self.style {
            Style::Cloud => {
                // Bốn cụm mây nhỏ bay ngang thấp.
                for i in 0..4u32 {
                    let k = (t * (0.03 + hash(i) * 0.02) + hash(i + 7)) % 1.0;
                    let x = x0 - 10.0 + k * (w + 20.0);
                    let y = top - 14.0 - hash(i + 3) * 30.0;
                    self.rect(x.round(), y.round(), 4.0, 1.0, 0xffffff, 0.75)?;
                    self.rect(x.round() + 1.0, y.round() - 1.0, 2.0, 1.0, 0xffffff, 0.75)?;
                }
            }
            Style::Temple => {
                // Khói hương bay lên từ lư hương.
                let (hx, hy) = (right + 12.0, top - 14.0);
                for i in 0..6u32 {
                    let k = (t * 0.25 + i as f32 / 6.0) % 1.0;
                    let x = hx + (k * 9.0 + t + i as f32).sin() * 2.5 + k * 3.0;
                    self.rect(x.round(), (hy - k * 30.0).round(), 1.0, 2.0, 0xd8d8e0, 0.55 * (1.0 - k))?;
                }
            }
            Style::Polar => {
                for i in 0..6u32 {
                    let k = (t * (0.07 + hash(i) * 0.05) + hash(i + 30)) % 1.0;
                    let x = x0 + hash(i + 60) * w + (t + i as f32).sin() * 3.0;
                    self.cell(x, top - 80.0 + k * 80.0, 0xffffff, 0.9)?;
                }
            }
            Style::Palace => {
                // Bong bóng nổi lên từ cung điện; giật cần thì bọt toé quanh phao.
                for i in 0..12u32 {
                    let k = (t * (0.18 + hash(i) * 0.15) + hash(i + 5)) % 1.0;
                    let x = left + 8.0 + hash(i + 11) * (right - left - 16.0) + (t * 2.0 + i as f32).sin();
                    let y = self.y(self.s.pond.floor) - 6.0 - k * (self.y(self.s.pond.floor) - top - 6.0);
                    if k < 0.6 {
                        self.cell(x, y, 0xe8ffff, 0.8 - k)?;
                    } else {
                        self.rect(x.round() - 1.0, y.round(), 3.0, 1.0, 0xe8ffff, 0.4)?;
                    }
                }
                if let Some(k) = self.pond_reeling() {
                    let bx = self.x(self.s.bobber);
                    for i in 0..10 {
                        let ang = -PI * (0.1 + i as f32 * 0.09);
                        let r = 2.0 + k * 22.0;
                        self.cell(bx + ang.cos() * r, top + ang.sin() * r, 0xe8ffff, 1.0 - k / 0.6)?;
                    }
                }
            }
            Style::Worldtree => {
                // Hạt sáng xoay vòng bay lên quanh cây; giật cần thì lá sáng rơi.
                let (cx, cy) = (right + TREE_GAP, top - 52.0);
                for i in 0..14u32 {
                    let k = (t * (0.06 + hash(i) * 0.04) + hash(i + 3)) % 1.0;
                    let ang = t * 0.6 + hash(i + 9) * PI * 2.0 + k * 4.0;
                    let r = 8.0 + k * 22.0;
                    let x = cx - 10.0 + ang.cos() * r;
                    let y = cy + 40.0 - k * 60.0 + ang.sin() * 3.0;
                    self.cell(x, y, if i % 3 == 0 { 0xfff0a0 } else { 0x9affd8 }, 0.9 * (1.0 - k) * (0.6 + 0.4 * (t * 4.0 + i as f32).sin().abs()))?;
                }
                if let Some(k) = self.pond_reeling() {
                    for i in 0..12u32 {
                        let x = cx - 20.0 + hash(i + 70) * 30.0;
                        let y = cy - 6.0 + k * 50.0 + hash(i + 80) * 10.0;
                        self.rect(x.round(), y.round(), 2.0, 1.0, 0x9affd8, 1.0 - k / 0.6)?;
                    }
                }
            }
            Style::Golddragon => {
                // Mây lành và kim tuyến bay quanh rồng.
                for i in 0..16u32 {
                    let k = ((t * (0.8 + hash(i)) + hash(i + 4) * 6.0).sin() * 0.5 + 0.5).powi(3);
                    let x = left + hash(i + 20) * (right - left);
                    let y = top - 6.0 - hash(i + 40) * 30.0 - (t * 2.0 + hash(i) * 10.0) % 6.0;
                    self.cell(x, y, if i % 4 == 0 { 0xffffff } else { 0xffe070 }, k)?;
                }
                if let Some(k) = self.pond_reeling() {
                    let bx = self.x(self.s.bobber);
                    for i in 0..16 {
                        let ang = i as f32 * PI / 8.0;
                        let r = 3.0 + k * 20.0;
                        self.cell(bx + ang.cos() * r, top - 4.0 + ang.sin() * r * 0.6, 0xffe070, 1.0 - k / 0.6)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Đám mây bông: hai lớp bầu, viền xám xanh, mặt trên sáng, tâm (`x`, `y`), rộng `w`.
    fn puff(&self, x: f32, y: f32, w: f32, alpha: f32) -> Result<()> {
        let (edge, body, light) = if self.night { (0x5a6a90, 0xb8c4e0, 0xe0e8ff) } else { (0x9ab0d0, 0xf4f8ff, 0xffffff) };
        let h = (w / 3.0).round();
        self.rect(x - w / 2.0 - 1.0, y - 1.0, w + 2.0, h + 2.0, edge, alpha)?;
        self.rect(x - w / 4.0, y - h / 2.0 - 1.0, w / 2.0, h / 2.0 + 1.0, edge, alpha)?;
        self.rect(x - w / 2.0, y, w, h, body, alpha)?;
        self.rect(x - w / 4.0 + 1.0, y - h / 2.0, w / 2.0 - 2.0, h / 2.0 + 1.0, body, alpha)?;
        self.rect(x - w / 4.0 + 1.0, y - h / 2.0, w / 4.0, 1.0, light, alpha)
    }

    /// Bờ mây từ `x0` tới `x1` trên mặt nước `top`.
    fn cloud_bank(&self, x0: f32, x1: f32, top: f32) -> Result<()> {
        let (edge, body, mid, light) = if self.night { (0x4a5a80, 0xb8c4e0, 0x9aa8c8, 0xe8eeff) } else { (0x7a90b8, 0xf4f8ff, 0xd8e4f4, 0xffffff) };
        let w = x1 - x0;
        self.rect(x0, top - 6.0, w, 6.0, edge, 1.0)?;
        self.rect(x0 + 2.0, top - 9.0, w * 0.45, 3.0, edge, 1.0)?;
        self.rect(x0 + w * 0.4, top - 11.0, w * 0.4, 5.0, edge, 1.0)?;
        self.rect(x0 + 1.0, top - 5.0, w - 2.0, 4.0, body, 1.0)?;
        self.rect(x0 + 3.0, top - 8.0, w * 0.45 - 2.0, 3.0, body, 1.0)?;
        self.rect(x0 + w * 0.4 + 1.0, top - 10.0, w * 0.4 - 2.0, 4.0, body, 1.0)?;
        self.rect(x0 + 1.0, top - 2.0, w - 2.0, 1.0, mid, 1.0)?;
        self.rect(x0 + w * 0.4 + 1.0, top - 10.0, w * 0.2, 1.0, light, 1.0)?;
        self.rect(x0 + 3.0, top - 8.0, 3.0, 1.0, light, 1.0)
    }

    /// Nấm phát sáng: chân trắng, mũ tròn (viền, tối, giữa, sáng) có đốm; `pulse` 0–1 nhịp sáng.
    fn mushroom(&self, x: f32, ground: f32, h: f32, w: f32, tone: u32, pulse: f32) -> Result<()> {
        let (x, ground) = (x.round(), ground.round());
        let stem_w = (w / 4.0).round().max(1.0);
        self.rect(x - stem_w / 2.0 - 1.0, ground - h, stem_w + 2.0, h, 0x2a3a3a, 1.0)?;
        self.rect(x - stem_w / 2.0, ground - h, stem_w, h, 0xd8e8e0, 1.0)?;
        self.rect(x - stem_w / 2.0, ground - h, 1.0, h, 0xffffff, 1.0)?;
        let cap_h = (w / 2.5).round().max(3.0);
        let top = ground - h - cap_h + 1.0;
        if self.night {
            self.halo(x, top + cap_h / 2.0, w * 0.7, tone, 0.18 + pulse * 0.14)?;
        }
        let dark = mix(tone, 0x101830, 0.55);
        let light = mix(tone, 0xffffff, 0.55);
        for j in 0..cap_h as i32 {
            let k = j as f32 / cap_h;
            let half = (w / 2.0 * (0.45 + 0.55 * (k * PI / 2.0).sin())).round();
            let y = top + j as f32;
            self.rect(x - half - 1.0, y, half * 2.0 + 2.0, 1.0, 0x1a2030, 1.0)?;
            let body = if j as f32 >= cap_h - 1.0 { dark } else { tone };
            self.rect(x - half, y, half * 2.0, 1.0, body, 1.0)?;
            if j < 2 {
                self.rect(x - half, y, half.max(1.0), 1.0, light, 1.0)?;
            }
        }
        self.rect(x - (w / 2.0).round() + 1.0, top - 1.0, w - 2.0, 1.0, 0x1a2030, 1.0)?;
        for (dx, dy) in [(-0.25, 0.4), (0.2, 0.3), (0.05, 0.6)] {
            self.cell(x + w * dx, top + cap_h * dy, 0xffffff, 0.6 + 0.4 * pulse)?;
        }
        Ok(())
    }

    /// Chim cánh cụt đứng trên mặt (`x`, `y`): thân đen, bụng trắng, mỏ chân cam, thỉnh thoảng chớp mắt.
    fn penguin(&self, x: f32, y: f32) -> Result<()> {
        let (x, y) = (x.round(), y.round());
        self.rect(x - 3.0, y - 9.0, 6.0, 9.0, 0x14181e, 1.0)?;
        self.rect(x - 2.0, y - 10.0, 4.0, 1.0, 0x14181e, 1.0)?;
        self.rect(x - 2.0, y - 6.0, 4.0, 5.0, 0xf4f8ff, 1.0)?;
        self.rect(x - 1.0, y - 7.0, 2.0, 1.0, 0xf4f8ff, 1.0)?;
        self.rect(x - 2.0, y - 9.0, 1.0, 1.0, 0x3a4250, 1.0)?;
        let blink = self.now % 4.5 < 0.15;
        self.cell(x + 1.0, y - 8.0, if blink { 0x14181e } else { 0xffffff }, 1.0)?;
        self.rect(x + 2.0, y - 7.0, 2.0, 1.0, 0xf09a2a, 1.0)?;
        self.rect(x - 2.0, y, 2.0, 1.0, 0xf09a2a, 1.0)?;
        self.rect(x + 1.0, y, 2.0, 1.0, 0xf09a2a, 1.0)
    }

    /// Miếu nhỏ: nền đá, hai cột đỏ, mái ngói cong vểnh, đèn trong miếu, lư hương phía trước.
    fn shrine(&self, x: f32, ground: f32) -> Result<()> {
        let (x, g) = (x.round(), ground.round());
        let t = self.now;
        self.rect(x - 9.0, g - 3.0, 19.0, 3.0, 0x2e2e26, 1.0)?;
        self.rect(x - 8.0, g - 3.0, 17.0, 2.0, 0x9a9a88, 1.0)?;
        self.rect(x - 8.0, g - 3.0, 17.0, 1.0, 0xb8b8a8, 1.0)?;
        // Thân miếu, cột.
        self.rect(x - 6.0, g - 15.0, 13.0, 12.0, 0x3a1a10, 1.0)?;
        self.rect(x - 5.0, g - 14.0, 11.0, 11.0, 0x6a3a2a, 1.0)?;
        for cx in [x - 5.0, x + 4.0] {
            self.rect(cx, g - 14.0, 2.0, 11.0, 0xb8302a, 1.0)?;
            self.rect(cx, g - 14.0, 1.0, 11.0, 0xe0503a, 1.0)?;
        }
        let flicker = (t * 9.0).sin() * 0.15 + 0.85;
        let lamp = if self.night { 0xffd070 } else { 0xd8a040 };
        if self.night {
            self.halo(x + 0.5, g - 9.0, 9.0, 0xffb050, 0.28 * flicker)?;
        }
        self.rect(x - 2.0, g - 11.0, 5.0, 6.0, 0x2a140c, 1.0)?;
        self.rect(x - 1.0, g - 10.0, 3.0, 4.0, lamp, flicker)?;
        // Mái ngói cong: viền, ngói xanh rêu, đầu đao vểnh.
        self.rect(x - 9.0, g - 18.0, 19.0, 3.0, 0x1a2a1a, 1.0)?;
        self.rect(x - 8.0, g - 18.0, 17.0, 2.0, 0x3a6a4a, 1.0)?;
        self.rect(x - 6.0, g - 20.0, 13.0, 2.0, 0x1a2a1a, 1.0)?;
        self.rect(x - 5.0, g - 20.0, 11.0, 1.0, 0x5a8a5a, 1.0)?;
        self.rect(x - 8.0, g - 18.0, 17.0, 1.0, 0x5a8a5a, 1.0)?;
        self.rect(x - 11.0, g - 20.0, 2.0, 2.0, 0x1a2a1a, 1.0)?;
        self.rect(x + 10.0, g - 20.0, 2.0, 2.0, 0x1a2a1a, 1.0)?;
        self.cell(x - 11.0, g - 21.0, 0x5a8a5a, 1.0)?;
        self.cell(x + 11.0, g - 21.0, 0x5a8a5a, 1.0)?;
        self.rect(x - 1.0, g - 22.0, 3.0, 2.0, 0xd8a040, 1.0)?;
        // Lư hương và ba nén nhang (đầu nhang đỏ, đêm sáng).
        self.rect(x - 3.0, g - 5.0 + 3.0, 7.0, 3.0, 0x5a3a10, 1.0)?;
        self.rect(x - 2.0, g - 5.0 + 3.0, 5.0, 2.0, 0xc89a30, 1.0)?;
        for dx in [-1.0, 0.0, 1.0] {
            self.rect(x + dx, g - 7.0, 1.0, 5.0, 0xc8a060, 1.0)?;
            self.cell(x + dx, g - 8.0, 0xff5a2a, if self.night { 1.0 } else { 0.8 })?;
        }
        Ok(())
    }

    /// Thỏ ngọc ngồi giã thuốc trên bờ trăng (`x`, `y`: mặt đất).
    fn moon_rabbit(&self, x: f32, y: f32) -> Result<()> {
        let (x, y) = (x.round(), y.round());
        let t = self.now;
        let (edge, body, light) = (0x7a7a98, 0xf4f4ff, 0xffffff);
        self.rect(x - 3.0, y - 6.0, 7.0, 6.0, edge, 1.0)?;
        self.rect(x - 2.0, y - 6.0, 5.0, 5.0, body, 1.0)?;
        self.rect(x - 2.0, y - 10.0, 5.0, 4.0, edge, 1.0)?;
        self.rect(x - 1.0, y - 10.0, 3.0, 4.0, body, 1.0)?;
        for dx in [-1.0, 1.0] {
            self.rect(x + dx, y - 14.0, 1.0, 4.0, body, 1.0)?;
            self.cell(x + dx, y - 13.0, 0xf0b0c0, 1.0)?;
        }
        self.cell(x + 1.0, y - 9.0, 0xd0405a, 1.0)?;
        self.rect(x - 2.0, y - 6.0, 2.0, 1.0, light, 1.0)?;
        // Chày giã lên xuống.
        let up = ((t * 2.0) as i32) % 2 == 0;
        let py = if up { y - 9.0 } else { y - 7.0 };
        self.rect(x + 4.0, py, 1.0, 5.0, 0xa87a4a, 1.0)?;
        self.rect(x + 3.0, y - 3.0, 5.0, 3.0, 0x5a5a7a, 1.0)?;
        self.rect(x + 4.0, y - 3.0, 3.0, 2.0, 0xa8a8c8, 1.0)
    }

    /// Cổng tam quan nhỏ: hai cột đỏ, mái cong vàng.
    fn gate(&self, x: f32, ground: f32) -> Result<()> {
        let (x, g) = (x.round(), ground.round());
        for cx in [x - 7.0, x + 6.0] {
            self.rect(cx - 1.0, g - 22.0, 3.0, 22.0, 0x3a0a08, 1.0)?;
            self.rect(cx, g - 22.0, 1.0, 22.0, 0xd8402a, 1.0)?;
        }
        self.rect(x - 9.0, g - 18.0, 19.0, 2.0, 0x3a0a08, 1.0)?;
        self.rect(x - 8.0, g - 18.0, 17.0, 1.0, 0xc8402a, 1.0)?;
        self.rect(x - 11.0, g - 25.0, 23.0, 3.0, 0x3a2408, 1.0)?;
        self.rect(x - 10.0, g - 25.0, 21.0, 2.0, 0xe0a830, 1.0)?;
        self.rect(x - 10.0, g - 25.0, 21.0, 1.0, 0xfff0a0, 1.0)?;
        self.rect(x - 12.0, g - 27.0, 2.0, 2.0, 0x3a2408, 1.0)?;
        self.rect(x + 11.0, g - 27.0, 2.0, 2.0, 0x3a2408, 1.0)?;
        self.cell(x - 12.0, g - 28.0, 0xe0a830, 1.0)?;
        self.cell(x + 12.0, g - 28.0, 0xe0a830, 1.0)?;
        self.rect(x - 2.0, g - 22.0, 5.0, 3.0, 0x3a2408, 1.0)?;
        self.rect(x - 1.0, g - 22.0, 3.0, 2.0, 0xf0c040, 1.0)
    }

    /// Thuỷ cung dưới đáy: tháp san hô mái vòm, cửa sổ sáng lần lượt; sò mở ra lúc cá cắn, lộ ngọc trai sáng.
    fn sea_palace(&self, left: f32, right: f32, floor: f32) -> Result<()> {
        let t = self.now;
        let w = right - left;
        let base = floor - 3.0;
        let towers = [(0.42, 6.0, 14.0, 0x3ab8b0), (0.5, 8.0, 19.0, 0x4ad0c8), (0.6, 6.0, 12.0, 0x3ab8b0), (0.36, 4.0, 9.0, 0xe86a5a), (0.67, 4.0, 10.0, 0xe86a5a)];
        for (i, (fx, tw, th, tone)) in towers.into_iter().enumerate() {
            let x = (left + w * fx).round();
            let y = base - th;
            let dark = mix(tone, 0x0a2040, 0.45);
            self.rect(x - 1.0, y, tw + 2.0, th, 0x0a2a3a, 0.9)?;
            self.rect(x, y, tw, th, tone, 0.9)?;
            self.rect(x, y, 1.0, th, mix(tone, 0xffffff, 0.35), 0.9)?;
            self.rect(x + tw - 1.0, y, 1.0, th, dark, 0.9)?;
            // Mái vòm và chóp.
            self.rect(x, y - 2.0, tw, 2.0, 0xf0c040, 0.95)?;
            self.rect(x + 1.0, y - 3.0, tw - 2.0, 1.0, 0xf0c040, 0.95)?;
            self.rect(x + tw / 2.0 - 0.5, y - 5.0, 1.0, 2.0, 0xfff0a0, 0.95)?;
            // Cửa sổ sáng chạy lần lượt.
            let mut wy = y + 2.0;
            let mut n = 0;
            while wy < base - 3.0 {
                let run = ((t * 1.8 - i as f32 * 0.7 - n as f32 * 0.5).sin() * 0.5 + 0.5).powi(2);
                let lit = if self.night { 0.6 + run * 0.4 } else { 0.35 + run * 0.5 };
                self.rect(x + tw / 2.0 - 1.0, wy, 2.0, 2.0, 0xfff0a0, lit)?;
                wy += 4.0;
                n += 1;
            }
        }
        // Sò dưới đáy.
        let (sx, sy) = ((left + w * 0.22).round(), floor - 4.0);
        let open = if self.pond_biting() || self.pond_reeling().is_some() { 3.0 } else { 1.0 };
        self.rect(sx - 4.0, sy, 9.0, 2.0, 0x8a5a6a, 1.0)?;
        self.rect(sx - 3.0, sy, 7.0, 1.0, 0xf0b0c0, 1.0)?;
        self.rect(sx - 4.0, sy - open - 1.0, 9.0, 2.0, 0x8a5a6a, 1.0)?;
        self.rect(sx - 3.0, sy - open - 1.0, 7.0, 1.0, 0xf8c8d8, 1.0)?;
        if open > 1.0 {
            self.halo(sx + 0.5, sy - 1.0, 6.0, 0xf8f0ff, 0.4)?;
            self.rect(sx - 1.0, sy - 2.0, 3.0, 2.0, 0xffffff, 1.0)?;
        }
        Ok(())
    }

    /// Rồng vàng uốn khúc nhô lên mặt nước: các khúc thân nhấp nhô theo sóng chạy từ đầu về đuôi (như đang bơi), vảy
    /// và ánh vàng chạy dọc thân; cổ luôn ngóc khỏi mặt nước nên đầu (bờm đỏ, râu) đứng một chỗ, chỉ nhấp nhô nhẹ, đuôi
    /// lặn dần xuống nước. Cá cắn thì rồng ngóc đầu cao, mắt sáng.
    fn gold_dragon(&self, left: f32, right: f32, top: f32) -> Result<()> {
        let t = self.now;
        let w = right - left;
        let rise = if self.pond_biting() { 5.0 } else { 0.0 };
        let (x0, x1) = ((left + w * 0.3).round(), (left + w * 0.78).round());
        let n = (x1 - x0) as i32;
        let smooth = |v: f32| {
            let v = v.clamp(0.0, 1.0);
            v * v * (3.0 - 2.0 * v)
        };
        // Cổ cao chừng này trên mặt nước, nhấp nhô theo nhịp bơi.
        let neck = 7.0 + (t * 1.6).sin() + rise;
        let mut head = (x1, top - neck);
        for s in 0..=n {
            let x = x0 + s as f32;
            let k = s as f32 / n as f32;
            let wave = (k * PI * 3.0 + t * 1.6).sin();
            // Đuôi lặn dần (không thò ra một khúc cụt), gần đầu thì thân vươn dần lên cổ.
            let (tail, front) = (smooth(k / 0.15), smooth((k - 0.78) / 0.22));
            let body = (wave * 6.0 + 2.0) * tail - (1.0 - tail) * 2.0;
            let lift = body * (1.0 - front) + neck * front;
            if lift <= 0.0 {
                continue;
            }
            let y = (top - lift).round();
            // Thân dày 3 ô: viền, vàng đậm, vàng, vảy sáng.
            self.rect(x, y - 2.0, 1.0, 5.0, 0x5a3a08, 1.0)?;
            self.rect(x, y - 1.0, 1.0, 3.0, 0xd8a028, 1.0)?;
            self.cell(x, y - 1.0, 0xffe070, 1.0)?;
            if s % 3 == 0 {
                self.cell(x, y, 0xa87010, 1.0)?;
            }
            // Ánh vàng chạy dọc thân.
            let run = ((k * 8.0 - t * 3.0).sin() * 0.5 + 0.5).powi(8);
            self.cell(x, y - 1.0, 0xffffff, run)?;
            // Vây lưng đỏ.
            if s % 4 == 1 {
                self.cell(x, y - 3.0, 0xd83a2a, 1.0)?;
            }
            head = (x, y);
        }
        // Đầu rồng ở cuối thân.
        let (hx, hy) = (head.0.round(), (head.1 - 2.0).round());
        self.rect(hx - 1.0, hy - 3.0, 7.0, 6.0, 0x5a3a08, 1.0)?;
        self.rect(hx, hy - 2.0, 5.0, 4.0, 0xd8a028, 1.0)?;
        self.rect(hx, hy - 2.0, 3.0, 1.0, 0xffe070, 1.0)?;
        self.rect(hx + 5.0, hy, 3.0, 2.0, 0xd8a028, 1.0)?;
        self.rect(hx + 5.0, hy + 2.0, 3.0, 1.0, 0x5a3a08, 1.0)?;
        let eye = if self.pond_biting() || self.night { 0xff4020 } else { 0x2a1008 };
        if self.pond_biting() {
            self.halo(hx + 3.0, hy - 1.0, 4.0, 0xff6040, 0.4)?;
        }
        self.cell(hx + 3.0, hy - 1.0, eye, 1.0)?;
        // Sừng, bờm đỏ, râu bay.
        self.cell(hx + 1.0, hy - 4.0, 0xfff0a0, 1.0)?;
        self.cell(hx, hy - 5.0, 0xfff0a0, 1.0)?;
        for j in 0..4 {
            let sway = ((t * 3.0 + j as f32).sin() * 1.0).round();
            self.cell(hx - 2.0 - j as f32, hy - 2.0 + sway + j as f32 * 0.5, 0xd83a2a, 1.0)?;
        }
        for j in 0..5 {
            let sway = ((t * 2.5 + j as f32 * 0.6).sin() * 1.0).round();
            self.cell(hx + 8.0 + j as f32, hy + 1.0 + sway, 0xfff0a0, 1.0 - j as f32 * 0.15)?;
        }
        Ok(())
    }

    /// Cây thần bên phải ao: thân to mạch sáng chạy lên, tán ngọc bích, quả đèn sáng nhấp nháy.
    fn world_tree(&self, x: f32, floor: f32) -> Result<()> {
        let t = self.now;
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), 58.0, -6.0, 9.0, 5.0);
        let top = *trunk.last().unwrap_or(&(x, floor - 58.0));
        for (i, (dx, dy)) in [(-14.0, -10.0), (12.0, -8.0)].into_iter().enumerate() {
            px.bough(top, (top.0 + dx, top.1 + dy), if i == 0 { -3.0 } else { 3.0 }, 4.0, 2.0);
        }
        px.wood_pass(WORLD_BARK, 77);
        let tones = [WORLD_LEAVES_BACK, WORLD_LEAVES, WORLD_LEAVES_LIGHT];
        for (i, (dx, dy, r)) in [(-12.0, -8.0, 8.0), (11.0, -6.0, 8.0), (-3.0, -17.0, 10.0), (-15.0, 0.0, 6.0), (13.0, 2.0, 6.0), (2.0, -6.0, 9.0)].into_iter().enumerate() {
            let sway = super::super::trees::sway(t, i as u32 + 5, 0.7);
            px.blob((top.0 + dx + sway).round(), (top.1 + dy).round(), r, tones[i % tones.len()], 120 + i as u32 * 17);
        }
        px.draw(self, self.light)?;
        // Mạch sáng chạy dọc thân.
        for (j, &(cx, cy)) in trunk.iter().enumerate() {
            let k = j as f32 / trunk.len() as f32;
            let pulse = ((t * 1.5 - k * 6.0).sin() * 0.5 + 0.5).powi(4);
            self.cell(cx + (k * 9.0).sin(), cy, 0x7affd0, 0.15 + 0.8 * pulse)?;
        }
        // Quả đèn trên tán.
        let ring = if self.pond_biting() { 1.0 } else { 0.0 };
        for (i, (dx, dy)) in [(-12.0, -6.0), (8.0, -10.0), (-4.0, -20.0), (14.0, 0.0), (-16.0, 2.0), (2.0, -4.0)].into_iter().enumerate() {
            let k = (t * 1.8 + i as f32 * 1.3).sin() * 0.5 + 0.5;
            let (fx, fy) = ((top.0 + dx).round(), (top.1 + dy).round());
            if self.night || ring > 0.0 {
                self.halo(fx, fy, 4.0 + ring * 2.0, 0xfff0a0, 0.2 + 0.2 * k + ring * 0.15)?;
            }
            self.rect(fx, fy, 2.0, 2.0, 0x8a6a10, 1.0)?;
            self.cell(fx, fy, 0xfff0a0, 0.6 + 0.4 * k)?;
        }
        Ok(())
    }
}

const WORLD_BARK: Bark = Bark { edge: 0x1a140a, dark: 0x3e2e1a, mid: 0x5e4628, light: 0x86663a };
const WORLD_LEAVES: Leaves = Leaves { edge: 0x0e3a2e, dark: 0x1e6a50, mid: 0x2e9a72, light: 0x5ad0a0 };
const WORLD_LEAVES_BACK: Leaves = Leaves { edge: 0x0a2e24, dark: 0x16523e, mid: 0x247a5a, light: 0x40a882 };
const WORLD_LEAVES_LIGHT: Leaves = Leaves { edge: 0x0e3a2e, dark: 0x26785a, mid: 0x3ab088, light: 0x7ae8b8 };
