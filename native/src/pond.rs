//! Vẽ góc câu cá (`sim::fishing::Session`): tấm ván chỗ pet ngồi, ao có bờ đất và cỏ, mặt nước gợn, bóng cá bơi, cần
//! câu cắm ở bờ, dây, phao nhấp nhô (cá rỉa thì giật, cá cắn thì chìm), cá bay lên bờ lúc câu được, nước bắn lúc xổng.
//! Một lớp vẽ nằm dưới các pet, chỉ vẽ lúc đang câu; cả lớp hiện dần, mờ dần theo `Session::fade`.

use crate::gfx::{scale, Canvas, Color, Gfx, Layer};
use crate::sim::fishing::{self, Phase, Session, CAST_TIME, POND_DEPTH, REEL_TIME, SHOW_TIME, TABLE};
use anyhow::Result;
use std::collections::BTreeMap;
use std::f32::consts::PI;
use windows::Win32::Graphics::Direct2D::ID2D1Brush;

/// Lớp vẽ phủ từ chừng này px bên trái chỗ ngồi tới quá bờ phải ao, từ chừng này px trên mặt đất (ngọn cần, cá bay).
const LEFT: f64 = 38.0;
const RIGHT: f64 = 10.0;
const ABOVE: f64 = 110.0;
/// Cần câu: gốc cắm ở bờ trái ao, ngọn chìa ra trên mặt nước.
const ROD_REACH: f32 = 48.0;
const ROD_HEIGHT: f32 = 74.0;
/// Mỗi ô của hình cá to chừng này px, cá to quá thì thu nhỏ cho vừa `FISH_MAX` px.
const FISH_CELL: f32 = 2.0;
const FISH_MAX: f32 = 60.0;
/// Cá bay từ phao lên bờ trong chừng này giây, cao nhất chừng này px.
const FLIGHT: f32 = 0.6;
const ARC: f32 = 64.0;

pub struct Pond {
    layer: Layer,
    shown: bool,
}

impl Pond {
    pub fn new(mut layer: Layer) -> Result<Self> {
        layer.set_visible(false)?;
        Ok(Self { layer, shown: false })
    }

    /// Vẽ lại theo buổi câu `session` (`None`: ẩn). `now`: giây, cho sóng nước, lấp lánh; `night`: nước tối hơn.
    pub fn update(&mut self, gfx: &Gfx, session: Option<&Session>, now: f64, night: bool, px: f64) -> Result<()> {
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
            Scene { canvas, s, x0, y0, now: now as f32, night }.draw()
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
}

impl Scene<'_> {
    fn x(&self, x: f64) -> f32 {
        (x - self.x0) as f32
    }

    fn y(&self, y: f64) -> f32 {
        (y - self.y0) as f32
    }

    fn solid(&self, hex: u32, alpha: f32) -> Result<ID2D1Brush> {
        Ok(self.canvas.brush(Color::hex(hex, alpha))?.into())
    }

    fn draw(&self) -> Result<()> {
        self.plank()?;
        self.water()?;
        self.shadows()?;
        let tip = self.rod()?;
        self.line_and_bobber(tip)?;
        self.catch()?;
        Ok(())
    }

    /// Tấm ván chỗ pet ngồi, từ sau lưng pet tới bờ ao.
    fn plank(&self) -> Result<()> {
        let c = self.canvas;
        let (left, right) = (self.x(self.s.spot) - 30.0, self.x(self.s.pond.left) + 2.0);
        let floor = self.y(self.s.pond.floor);
        c.fill_rect(left, floor - 4.0, right - left, 4.0, &self.solid(0x7a5636, 1.0)?);
        c.fill_rect(left, floor - 4.0, right - left, 1.0, &self.solid(0x9c7449, 1.0)?);
        let seam = self.solid(0x5a3e26, 1.0)?;
        let mut x = left + 9.0;
        while x < right - 2.0 {
            c.fill_rect(x, floor - 3.0, 1.0, 3.0, &seam);
            x += 10.0;
        }
        Ok(())
    }

    /// Bờ đất có cỏ, nước sẫm dần xuống đáy, mặt nước gợn.
    fn water(&self) -> Result<()> {
        let c = self.canvas;
        let p = self.s.pond;
        let (left, right, top, floor) = (self.x(p.left), self.x(p.right), self.y(p.top), self.y(p.floor));
        c.fill_rect(left - 3.0, top - 2.0, right - left + 6.0, floor - top + 2.0, &self.solid(0x5b4630, 1.0)?);
        let (surface, deep) = if self.night { (0x3f6680, 0x1f3446) } else { (0x6fa2b8, 0x3b6a82) };
        let gradient = c.linear((0.0, top), (0.0, floor), &[(0.0, Color::hex(surface, 0.95)), (1.0, Color::hex(deep, 0.95))])?;
        c.fill_rect(left, top, right - left, floor - top, &gradient);
        // Gợn sóng: vệt sáng ngắn trôi chầm chậm trên mặt nước.
        let glint = self.solid(if self.night { 0x8fb4c8 } else { 0xc4e3ec }, 0.8)?;
        let drift = (self.now * 6.0) % 14.0;
        let mut x = left + drift - 14.0;
        while x < right {
            let (a, b) = (x.max(left), (x + 6.0).min(right));
            if b > a {
                c.fill_rect(a, top, b - a, 1.0, &glint);
            }
            x += 14.0;
        }
        // Cỏ hai bên bờ.
        let (grass, dark) = (self.solid(0x6f9a4a, 1.0)?, self.solid(0x4c7334, 1.0)?);
        for (dx, h) in [(-4.0, 4.0), (-2.0, 6.0), (0.0, 3.0)] {
            c.fill_rect(left + dx, top - 2.0 - h, 1.0, h, &grass);
            c.fill_rect(right - dx - 1.0, top - 2.0 - h + 1.0, 1.0, h - 1.0, &dark);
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
            let alpha = shadow.alpha as f32 * 0.5;
            if alpha <= 0.01 {
                continue;
            }
            let brush = self.canvas.brush(Color::rgba(16, 30, 42, f64::from(alpha)))?;
            let len = shadow.length as f32;
            let (x, y) = (self.x(shadow.x), top + 3.0 + shadow.depth as f32 * room);
            let ry = (len * 0.17).max(1.5);
            c.fill_ellipse(x, y, len * 0.4, ry, &brush);
            let tail = x - shadow.dir as f32 * len * 0.42;
            c.fill_ellipse(tail, y, len * 0.12, ry * 1.1, &brush);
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
                (bx + (tip.0 - bx) * k, top + (tip.1 + 14.0 - top) * k, 0.0)
            }
            Phase::Bite => (bx, top + 1.0, 3.5 + (t * 16.0).sin()),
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
            let (surface, deep) = if self.night { (0x3f6680, 0x1f3446) } else { (0x6fa2b8, 0x3b6a82) };
            let water = c.linear((0.0, top), (0.0, self.y(self.s.pond.floor)), &[(0.0, Color::hex(surface, 0.85)), (1.0, Color::hex(deep, 0.85))])?;
            c.fill_rect(x - 3.5, top + 1.0, 7.0, cy + 3.0 - top, &water);
        }
        // Xổng: nước bắn lên.
        if self.s.phase == Phase::Miss && t < 0.6 {
            let drop = self.canvas.brush(Color::rgba(200, 228, 238, f64::from(0.9 * (1.0 - t / 0.6))))?;
            for (vx, vy) in [(-14.0, -30.0), (-5.0, -42.0), (6.0, -38.0), (15.0, -26.0)] {
                let (px, py) = (bx + vx * t, top + vy * t + 60.0 * t * t);
                c.fill_rect(px, py, 1.5, 1.5, &drop);
            }
        }
        Ok(())
    }

    /// Con vừa câu được: bay vòng từ phao lên tấm ván, giãy vài cái rồi mờ đi.
    fn catch(&self) -> Result<()> {
        let Phase::Show(catch) = self.s.phase else {
            return Ok(());
        };
        let species = &TABLE.fish[catch.species];
        let rows = &species.rows;
        let cols = rows.iter().map(String::len).max().unwrap_or(0) as f32;
        if cols == 0.0 {
            return Ok(());
        }
        let cell = FISH_CELL.min(FISH_MAX / cols);
        let (w, h) = (cols * cell, rows.len() as f32 * cell);
        let t = self.s.time as f32;
        let from = (self.x(self.s.bobber), self.y(self.s.pond.top));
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

fn parse_hex(color: &str) -> Option<u32> {
    u32::from_str_radix(color.strip_prefix('#')?, 16).ok()
}

/// Điểm (CSS pixel của overlay) nằm trên mặt ao của `session`: bấm vào đó để thả câu.
pub fn hit(session: &Session, x: f64, y: f64) -> bool {
    let p = session.pond;
    session.phase != Phase::End && x >= p.left && x <= p.right && y >= p.top - 4.0 && y <= p.floor
}

