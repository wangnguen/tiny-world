//! Vẽ góc câu cá (`sim::fishing::Session`): tấm ván chỗ pet ngồi, ao có bờ đất và cỏ, mặt nước gợn, bóng cá bơi, cần
//! câu cắm ở bờ, dây, phao nhấp nhô (cá rỉa thì giật, cá cắn thì chìm), cá bay lên bờ lúc câu được, nước bắn lúc xổng.
//! Ao có đột biến (`sim::mutation`) thì nước đổi màu và có thêm hiệu ứng: sương tím, cầu vồng, sao băng, cực quang,
//! bong bóng, mưa vàng. Một lớp vẽ nằm dưới các pet, chỉ vẽ lúc đang câu; cả lớp hiện dần, mờ dần theo `Session::fade`.

use crate::gfx::{scale, Canvas, Color, Gfx, Layer};
use crate::sim::fishing::{self, Phase, Session, CAST_TIME, NIGHT_LIGHT, REEL_TIME, SHOW_TIME, TABLE};
use crate::sim::mutation::Mutation;
use crate::sim::pond_weather::Weather;
use anyhow::Result;
use std::collections::BTreeMap;
use std::f32::consts::PI;
use mask::Mask;
use windows::Win32::Graphics::Direct2D::ID2D1Brush;

/// Lớp vẽ phủ từ chừng này px bên trái chỗ ngồi tới quá bờ phải ao, từ chừng này px trên mặt đất (ngọn cần, cá bay).
const LEFT: f64 = 38.0;
/// Lề phải đủ cho cây đứng trên bờ, tán xoè hai bên thân.
const RIGHT: f64 = 40.0;
const ABOVE: f64 = 150.0;
/// Cần câu: gốc cắm ở bờ trái ao, ngọn chìa ra trên mặt nước.
const ROD_REACH: f32 = 84.0;
const ROD_HEIGHT: f32 = 96.0;
/// Đuôi cần nằm lùi sau mép ao chừng này px; giá chữ Y đỡ thân cần cao chừng này px trên sàn.
const ROD_BACK: f32 = 24.0;
const STAND_HEIGHT: f32 = 30.0;
/// Mỗi ô của hình cá to chừng này px, cá to quá thì thu nhỏ cho vừa `FISH_MAX` px. Ô luôn tròn số điểm ảnh thật
/// (ít nhất 1) nên cá rộng hơn 30 ô vẽ ô mịn 1 điểm ảnh và rộng tới 2 px mỗi ô (con to nhất 40 ô: 80 px).
const FISH_CELL: f32 = 2.0;
const FISH_MAX: f32 = 60.0;
/// Cá văng từ đầu dây lên bờ trong chừng này giây, vồng lên chừng này px.
const FLIGHT: f32 = 0.5;
const ARC: f32 = 26.0;
/// Đầu dây (phao) lúc giật xong treo dưới ngọn cần chừng này px.
const HANG: f32 = 14.0;
/// Cầu vồng: đỉnh cao chừng này px trên mặt nước (thấp hơn ngọn cần, khỏi lấn cả cảnh), mỗi dải dày chừng này px.
const RAINBOW_HEIGHT: f32 = 60.0;
const RAINBOW_BAND: f32 = 2.0;

mod frames;
mod looks;
mod mask;
mod trees;
mod weather;

pub use frames::render as render_frames;
pub use looks::{Rod, Style};

pub struct Pond {
    layer: Layer,
    shown: bool,
    pub style: Style,
    pub rod: Rod,
    /// Xem thử: ép ngày (`false`) hay đêm (`true`).
    pub force_night: Option<bool>,
}

/// Bầu trời của ao lúc vẽ.
#[derive(Debug, Clone, Copy)]
pub struct PondSky {
    /// Độ sáng (`fishing::pond_light`): 1 ngày, 0 đêm, nước tối dần.
    pub light: f64,
    /// Đột biến đang có ở ao.
    pub mutation: Option<Mutation>,
    /// Trời riêng của ao (`sim::pond_weather`).
    pub weather: Option<Weather>,
}

impl Pond {
    pub fn new(mut layer: Layer) -> Result<Self> {
        layer.set_visible(false)?;
        Ok(Self { layer, shown: false, style: Style::default(), rod: Rod::default(), force_night: None })
    }

    /// Vẽ lại theo buổi câu `session` (`None`: ẩn) dưới bầu trời `sky` của ao. `now`: giây, cho sóng nước, lấp lánh.
    pub fn update(&mut self, gfx: &Gfx, session: Option<&Session>, now: f64, sky: PondSky, px: f64) -> Result<()> {
        let PondSky { light, mutation, weather } = sky;
        let light = self.force_night.map_or(light, |night| if night { 0.0 } else { 1.0 }) as f32;
        let night = f64::from(light) < NIGHT_LIGHT;
        let Some(s) = session else {
            if self.shown {
                self.shown = false;
                self.layer.set_visible(false)?;
            }
            return Ok(());
        };
        // Cả cảnh vẽ theo cỡ gốc rồi phóng theo cỡ góc câu (`Pond::scale`, theo cỡ pet). Vẫn tắt làm mịn kể cả khi thu
        // nhỏ (pet dưới 100%): mỗi điểm ảnh lấy màu của một px cảnh, hình sắc như pixel art (làm mịn thì nhoè cả cảnh).
        let k = s.pond.scale;
        let x0 = s.spot - LEFT * k;
        let y0 = s.pond.floor - ABOVE * k;
        let width = s.pond.right + RIGHT * k - x0;
        let (w, h) = ((width * px).ceil() as u32, (ABOVE * k * px).ceil() as u32);
        self.layer.resize(gfx, w, h)?;
        self.layer.move_to((x0 * px).round() as f32, (y0 * px).round() as f32)?;
        self.layer.set_opacity(s.fade as f32)?;
        if !self.shown {
            self.shown = true;
            self.layer.set_visible(true)?;
        }
        self.layer.draw(|canvas| {
            let pixel_scale = (px * k) as f32;
            canvas.transform(&scale(pixel_scale, pixel_scale));
            Scene {
                canvas, s, x0, y0, scale: k, now: now as f32, light, night, mutation, weather,
                style: self.style, rod: self.rod, parts: Parts::All, pixel_scale,
            }.draw()
        })
    }
}

struct Scene<'a> {
    canvas: &'a Canvas,
    s: &'a Session,
    /// Góc trên trái của cảnh (px của overlay); một px của cảnh là `scale` px overlay (`Pond::scale`, theo cỡ pet).
    x0: f64,
    y0: f64,
    scale: f64,
    now: f32,
    /// Độ sáng của ao (1 ngày, 0 đêm); `night`: tối hẳn (đèn sáng lên).
    light: f32,
    night: bool,
    mutation: Option<Mutation>,
    /// Trời riêng của ao (`weather.rs`); `None`: không vẽ trời.
    weather: Option<Weather>,
    style: Style,
    rod: Rod,
    parts: Parts,
    pixel_scale: f32,
}

/// Vẽ phần nào của góc câu: cả hai (overlay), chỉ ao hay chỉ cần câu và phao (ảnh cho trang giới thiệu, chồng lên nhau).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parts {
    All,
    Pond,
    Rod,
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

    /// Toạ độ overlay sang toạ độ cảnh (cỡ gốc).
    fn x(&self, x: f64) -> f32 {
        ((x - self.x0) / self.scale) as f32
    }

    fn y(&self, y: f64) -> f32 {
        ((y - self.y0) / self.scale) as f32
    }

    /// Nét mảnh `width` px của cảnh nhưng không mảnh hơn một điểm ảnh thật: góc câu thu nhỏ (pet dưới 100%) thì dây
    /// câu, nét 1 px không đứt quãng.
    fn hairline(&self, width: f32) -> f32 {
        width.max(1.0 / self.pixel_scale)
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
            _ => {
                let p = self.style.palette();
                (mix(p.night.0, p.day.0, self.light), mix(p.night.1, p.day.1, self.light))
            }
        }
    }

    fn glint_color(&self) -> u32 {
        match self.mutation {
            Some(Mutation::Gold) => 0xffe27a,
            Some(Mutation::Mist) => 0xe0d4ff,
            Some(Mutation::Aurora) => 0xa8ffe0,
            _ => mix(mix(self.style.palette().glint, 0x5a7a90, 0.4), self.style.palette().glint, self.light),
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
                // Sáu dải màu cong qua ao, chân cầu vồng chìm dưới mặt nước. Mỗi dải tô kín từng cột pixel, không
                // để hở hay chồng nhau giữa hai dải; dải dày đều cả ở chân lẫn ở đỉnh.
                let (cx, rx) = (((left + right) / 2.0).round(), ((right - left) / 2.0 + 4.0).round());
                let colors = [0xff5c5c, 0xffa03c, 0xffdc46, 0x5ccf6e, 0x46a6f2, 0x9070f0];
                for (i, hex) in colors.into_iter().enumerate() {
                    let (outer, inner) = (i as f32 * RAINBOW_BAND, (i + 1) as f32 * RAINBOW_BAND);
                    let brush = self.solid(hex, 0.82)?;
                    self.rainbow_band(cx, top + 2.0, (rx - outer, RAINBOW_HEIGHT - outer), (rx - inner, RAINBOW_HEIGHT - inner), top, &brush);
                }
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
                    let ring: ID2D1Brush = self.canvas.brush(Color::rgba(230, 248, 255, f64::from(0.85 * (1.0 - k))))?.into();
                    self.pixel_ring(x, y, r, r, &ring);
                    c.fill_rect(x.floor() - (r * 0.5).round(), y.floor() - (r * 0.5).round(), 1.0, 1.0, &ring);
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

    /// Vẽ cả cảnh theo lưới điểm ảnh (không làm mịn viền), xong thì trả chế độ làm mịn cho lớp khác.
    fn draw(&self) -> Result<()> {
        self.canvas.pixel_art(true);
        let done = self.paint();
        self.canvas.pixel_art(false);
        done
    }

    fn paint(&self) -> Result<()> {
        let (pond, rod) = (self.parts != Parts::Rod, self.parts != Parts::Pond);
        if pond {
            self.weather_sky()?;
            self.sky_effect()?;
            self.weather_clouds()?;
            self.backdrop()?;
            self.basin()?;
            self.shadows()?;
            self.surface()?;
            self.banks()?;
            self.dock()?;
            self.water_effect()?;
            self.weather_water()?;
        }
        if rod {
            let tip = self.rod()?;
            // Pet còn đang đi ra: cần cắm sẵn ở bờ, chưa thả dây.
            if self.s.phase != Phase::Travel {
                self.line_and_bobber(tip)?;
            }
            self.catch(tip)?;
        }
        if pond {
            self.ambient()?;
            self.weather_front()?;
        }
        Ok(())
    }

    /// Bóng cá: hình con cá sẫm màu nước (quầng mờ, thân, đầu, vây lưng, đuôi chẻ quẫy theo nhịp bơi) ở độ sâu riêng;
    /// con to thì sủi bọt, cá huyền thoại thì lấp lánh.
    fn shadows(&self) -> Result<()> {
        let c = self.canvas;
        let p = self.s.pond;
        let top = self.y(p.top);
        let floor = self.y(p.floor);
        let room = floor - top - 6.0;
        let (_, deep) = self.water_colors();
        let tone = mix(deep, 0x050a10, 0.6);
        for shadow in &self.s.shadows {
            let big = shadow.catch.big();
            let alpha = shadow.alpha as f32 * if big { 0.7 } else { 0.58 };
            if alpha <= 0.01 {
                continue;
            }
            let len = (shadow.length / self.scale) as f32;
            let ry = (len * 0.16).max(1.5);
            let y = (top + 3.0 + shadow.depth as f32 * room).clamp(top + ry + 1.0, (floor - ry - 4.0).max(top + ry + 1.0));
            let x = self.x(shadow.x);
            let dir = shadow.dir as f32;
            let thrash = shadow.swim == fishing::Swim::Hooked && self.s.fight.is_some_and(|f| f.thrashing(self.s.time));
            // Quẫy đuôi: bơi thì đều, vùng thì mạnh và nhanh.
            let wag = if thrash { (self.now * 28.0).sin() * ry * 1.2 } else { (self.now * 7.0 + x * 0.2).sin() * ry * 0.45 };
            // Dựng cả con thành một hình pixel rồi tô một lần: chỗ thân, đầu, vây chồng nhau không sẫm hơn, không có
            // quầng elip mờ bao quanh. Viền ngoài nhạt hơn một chút cho mềm mép.
            let (x, y) = (x.round() + 0.5, y.round() + 0.5);
            let mut fish = Mask::around(x, y, len * 0.55, ry * 2.0, 2);
            fish.ellipse(x, y, len * 0.36, ry);
            fish.ellipse(x + dir * len * 0.24, y, len * 0.16, ry * 0.9);
            // Vây lưng, vây bụng.
            fish.ellipse(x - dir * len * 0.04, y - ry * 0.95, len * 0.12, ry * 0.45);
            fish.ellipse(x + dir * len * 0.08, y + ry * 0.9, len * 0.06, ry * 0.35);
            // Cuống đuôi và đuôi chẻ đôi.
            let stem = x - dir * len * 0.38;
            fish.ellipse(stem, y + wag * 0.4, len * 0.08, ry * 0.5);
            let tail = x - dir * len * 0.47;
            fish.ellipse(tail, y + wag - ry * 0.55, (len * 0.07).max(1.0), ry * 0.55);
            fish.ellipse(tail, y + wag + ry * 0.55, (len * 0.07).max(1.0), ry * 0.55);
            fish.draw(c, Some(&self.solid(tone, alpha)?), &self.solid(tone, alpha * 0.75)?);
            if big {
                // Bọt nhỏ nổi lên từ miệng: một chấm rồi nở thành vòng pixel.
                let k = (self.now * 0.8 + x * 0.05) % 1.0;
                let (bx, by) = (x + dir * len * 0.4, y - ry - k * (y - ry - top));
                let bubble = self.solid(0xe8f8ff, 0.7 * (1.0 - k) * shadow.alpha as f32)?;
                if k < 0.35 {
                    c.fill_rect(bx.floor(), by.floor(), 1.0, 1.0, &bubble);
                } else {
                    self.pixel_ring(bx, by, 1.2 + k, 1.2 + k, &bubble);
                }
            }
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
        // Đuôi cần tựa sàn ngay cạnh pet, thân gác lên giá chữ Y cắm ở mép bờ.
        let base = (self.x(self.s.pond.left) - ROD_BACK, self.y(self.s.pond.floor) - 6.0);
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
        // Giá chữ Y: chỗ thân cần cao hơn sàn `STAND_HEIGHT` px.
        let k = (STAND_HEIGHT / -dy).clamp(0.05, 0.6);
        let fork = (base.0 + dx * k, base.1 + dy * k);
        let floor = self.y(self.s.pond.floor) - 5.0;
        let (wood, dark) = (0x7a5532, 0x3a2414);
        for (tone, width) in [(dark, 1.6), (wood, 0.0)] {
            let brush = self.solid(tone, 1.0)?;
            c.line((fork.0, floor), (fork.0, fork.1 + 3.0), &brush, 2.4 + width);
            c.line((fork.0, fork.1 + 3.5), (fork.0 - 3.5, fork.1 - 2.0), &brush, 1.4 + width);
            c.line((fork.0, fork.1 + 3.5), (fork.0 + 3.5, fork.1 - 2.0), &brush, 1.4 + width);
        }
        // Dây buộc chỗ chạc, chân cọc đóng xuống sàn.
        self.rect(fork.0 - 1.5, fork.1 + 5.0, 3.0, 1.0, 0xd8c890, 1.0)?;
        self.rect(fork.0 - 2.5, floor - 1.0, 5.0, 2.0, dark, 1.0)?;
        self.draw_rod(base, tip)?;
        // Kẹp đuôi cần xuống sàn.
        self.rect(base.0 - 2.0, base.1 + 1.0, 4.0, 2.0, dark, 1.0)?;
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
        c.line(tip, (x, y + sunk - 2.0), &line, self.hairline(0.8));
        // Vòng sóng: lúc phao vừa rơi xuống, lúc cá cắn.
        let ring = |age: f32| -> Result<()> {
            let k = (age / 0.8).min(1.0);
            let brush: ID2D1Brush = self.canvas.brush(Color::rgba(220, 240, 246, f64::from(0.7 * (1.0 - k))))?.into();
            self.pixel_ring(bx, top + 0.5, 2.0 + 9.0 * k, 1.0 + 2.0 * k, &brush);
            Ok(())
        };
        match self.s.phase {
            Phase::Wait { .. } if t < 0.8 => ring(t)?,
            Phase::Bite => ring(t % 0.8)?,
            Phase::Fight => ring((t * 1.6) % 0.8)?,
            _ => {}
        }
        // Phao theo kiểu cần; chìm thì chỉ vẽ phần còn nổi trên mặt nước (không phủ gì lên nước, cá bên dưới vẫn thấy).
        let cy = y + sunk;
        self.bobber_glow(x, cy)?;
        if sunk > 0.5 {
            c.push_clip(x - 10.0, cy - 14.0, 20.0, top + 1.0 - (cy - 14.0));
            self.draw_bobber(x, cy)?;
            c.pop_clip();
        } else {
            self.draw_bobber(x, cy)?;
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
            if let Some((rows, cell, w, _)) = fish_art(species, self.pixel_scale) {
                let wiggle = species.tier == fishing::Tier::Junk || ((t * 9.0) as i32) % 2 == 0;
                self.sprite(rows, &species.colors(catch.variant), (x - w / 2.0, y + 1.0), cell, wiggle, 1.0)?;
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
        let Some((rows, cell, w, h)) = fish_art(species, self.pixel_scale) else {
            return Ok(());
        };
        let t = self.s.time as f32;
        let from = (tip.0, tip.1 + HANG + 1.0 + h / 2.0);
        let to = (self.x(self.s.pond.left) - w / 2.0 - 4.0, self.y(self.s.pond.floor) - 4.0 - h / 2.0);
        let k = (t / FLIGHT).min(1.0);
        let (cx, cy) = (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k - ARC * (k * PI).sin());
        // Giãy: lật qua lật lại lúc mới lên bờ.
        let flop = species.tier != fishing::Tier::Junk && t > FLIGHT && t < FLIGHT + 1.6 && ((t * 7.0) as i32) % 2 == 0;
        let alpha = (((SHOW_TIME as f32) - t) / 0.5).clamp(0.0, 1.0);
        let at = (cx - w / 2.0, cy - h / 2.0);
        self.sprite(rows, &species.colors(catch.variant), at, cell, !flop, alpha)?;
        // Cỡ khủng, biến thể: lấp lánh quanh cá.
        if catch.record || catch.variant.is_some() || species.tier == fishing::Tier::Legend {
            let k = (self.now * 5.0).sin() * 0.5 + 0.5;
            // Biến thể thời tiết lấp lánh theo màu của nó: tuyết trắng, sấm vàng chanh, nắng cam, cực quang xanh lục...
            let (r, g, b) = match catch.variant {
                Some(fishing::Variant::Moon) => (210, 220, 255),
                Some(fishing::Variant::Snow | fishing::Variant::Fog) => (240, 246, 255),
                Some(fishing::Variant::Aurora) => (120, 255, 200),
                Some(fishing::Variant::Thunder) => (255, 245, 120),
                Some(fishing::Variant::Heat) => (255, 160, 60),
                Some(fishing::Variant::Wind) => (170, 255, 225),
                Some(fishing::Variant::Sun) => (255, 200, 130),
                Some(fishing::Variant::Cloud) => (220, 230, 250),
                Some(fishing::Variant::Rain) => (150, 210, 255),
                Some(fishing::Variant::Rainbow) => (255, 190, 230),
                Some(fishing::Variant::Meteor) => (255, 236, 190),
                Some(fishing::Variant::Mist) => (220, 200, 255),
                Some(fishing::Variant::Bubbles) => (200, 250, 255),
                _ => (255, 232, 150),
            };
            let spark = self.canvas.brush(Color::rgba(r, g, b, f64::from(alpha * k)))?;
            for (dx, dy) in [(-0.55, -0.6), (0.5, -0.7), (0.6, 0.5)] {
                let (x, y) = (cx + dx * w, cy + dy * h);
                self.canvas.fill_rect(x - 1.5, y, 4.0, 1.0, &spark);
                self.canvas.fill_rect(x, y - 1.5, 1.0, 4.0, &spark);
            }
        }
        Ok(())
    }

    /// Vòng pixel 1 px (sóng, bọt) quanh tâm `(cx, cy)`, bán trục `rx`, `ry`.
    fn pixel_ring(&self, cx: f32, cy: f32, rx: f32, ry: f32, brush: &ID2D1Brush) {
        let (cx, cy) = (cx.floor() + 0.5, cy.floor() + 0.5);
        let mut ring = Mask::around(cx, cy, rx, ry, 1);
        ring.ellipse(cx, cy, rx, ry);
        ring.draw(self.canvas, None, brush);
    }

    /// Một dải cầu vồng giữa hai nửa elip đồng tâm (bán trục ngang, đứng `outer`, `inner`), tô theo cột pixel tới mặt
    /// nước `floor`. Cột liền nhau cùng chiều cao gộp thành một khối.
    fn rainbow_band(&self, cx: f32, cy: f32, outer: (f32, f32), inner: (f32, f32), floor: f32, brush: &ID2D1Brush) {
        // Hàng pixel đầu tiên có tâm nằm dưới cung `(r, ry)` ở cột cách tâm `dx`; ngoài cung thì tới mặt nước.
        let edge = |(r, ry): (f32, f32), dx: f32| {
            let k = dx / r;
            if k.abs() >= 1.0 {
                return floor;
            }
            (cy - ry * (1.0 - k * k).sqrt() - 0.5).ceil().min(floor)
        };
        let mut run: Option<(i32, i32, f32, f32)> = None;
        let flush = |run: Option<(i32, i32, f32, f32)>| {
            if let Some((from, to, a, b)) = run {
                self.canvas.fill_rect(from as f32, a, (to - from) as f32, b - a, brush);
            }
        };
        for x in (cx - outer.0).floor() as i32..=(cx + outer.0).ceil() as i32 {
            let dx = x as f32 + 0.5 - cx;
            let (a, b) = (edge(outer, dx), edge(inner, dx));
            if b <= a {
                flush(run.take());
                continue;
            }
            run = match run {
                Some((from, to, ra, rb)) if to == x && ra == a && rb == b => Some((from, x + 1, a, b)),
                other => {
                    flush(other);
                    Some((x, x + 1, a, b))
                }
            };
        }
        flush(run);
    }

    /// Vẽ hình pixel `rows` với bảng màu `colors`, góc trên trái `at`; `right`: quay sang phải như trong bảng.
    fn sprite(&self, rows: &[String], colors: &BTreeMap<String, String>, at: (f32, f32), cell: f32, right: bool, alpha: f32) -> Result<()> {
        // Giữ nhịp lấy mẫu theo cùng một lưới khi hình di chuyển trên màn hình có DPI lẻ.
        let snap = |value: f32| (value * self.pixel_scale).round() / self.pixel_scale;
        let at = (snap(at.0), snap(at.1));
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
                // Mép mỗi ô bám lưới điểm ảnh thật: ô liền nhau không hở, không chồng, mọi ô cùng cỡ đều bằng nhau.
                let (x0, x1) = (snap(at.0 + c as f32 * cell), snap(at.0 + (c + 1) as f32 * cell));
                let (y0, y1) = (snap(at.1 + r as f32 * cell), snap(at.1 + (r + 1) as f32 * cell));
                if x1 > x0 && y1 > y0 {
                    self.canvas.fill_rect(x0, y0, x1 - x0, y1 - y0, &brush);
                }
            }
        }
        Ok(())
    }
}

/// Hình cá, cỡ ô, bề rộng và bề cao (px của cảnh). Vẽ hình mịn `fine` (ô nửa cỡ) khi có. Cỡ ô làm tròn theo điểm
/// ảnh thật (`pixel_scale`: điểm ảnh thật mỗi px của cảnh), ít nhất 1: ô nào cũng bằng nhau, viền 1 ô không đứt.
fn fish_art(species: &fishing::Species, pixel_scale: f32) -> Option<(&[String], f32, f32, f32)> {
    let size = |rows: &[String]| (rows.iter().map(String::len).max().unwrap_or(0) as f32, rows.len() as f32);
    let (cols, _) = size(&species.rows);
    if cols == 0.0 {
        return None;
    }
    let base = FISH_CELL.min(FISH_MAX / cols);
    // Ô mịn nhỏ hơn 3/4 điểm ảnh thật (góc câu thu nhỏ theo pet) thì làm tròn lên thành cá to ra: vẽ hình thường.
    let fine = !species.fine.is_empty() && base / 2.0 * pixel_scale >= 0.75;
    let (rows, want) = if fine { (&species.fine, base / 2.0) } else { (&species.rows, base) };
    let cell = (want * pixel_scale).round().max(1.0) / pixel_scale;
    let (cols, lines) = size(rows);
    Some((rows, cell, cols * cell, lines * cell))
}

fn parse_hex(color: &str) -> Option<u32> {
    u32::from_str_radix(color.strip_prefix('#')?, 16).ok()
}

/// Điểm (CSS pixel của overlay) nằm trên mặt ao của `session`: bấm vào đó để thả câu.
pub fn hit(session: &Session, x: f64, y: f64) -> bool {
    let p = session.pond;
    session.phase != Phase::End && x >= p.left && x <= p.right && y >= p.top - 4.0 * p.scale && y <= p.floor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ve_ban_chi_tiet_o_tron_diem_anh_that() {
        for pixel_scale in [1.0_f32, 1.25, 1.5, 2.0] {
            for species in &TABLE.fish {
                let (rows, cell, width, height) = fish_art(species, pixel_scale).unwrap();
                let expected = if species.fine.is_empty() { &species.rows } else { &species.fine };
                assert_eq!(rows, expected.as_slice(), "{}", species.id);
                let device = cell * pixel_scale;
                assert!(device >= 1.0 - 1e-4 && (device - device.round()).abs() < 1e-4, "{} {device}", species.id);
                assert!((width - rows[0].len() as f32 * cell).abs() < 1e-3 && (height - rows.len() as f32 * cell).abs() < 1e-3);
                // Cá tới 30 ô: đúng cỡ cũ ở màn 100%, 200%.
                if (pixel_scale == 1.0 || pixel_scale == 2.0) && species.rows[0].len() <= 30 {
                    assert!((width - species.rows[0].len() as f32 * FISH_CELL).abs() < 1e-3, "{}", species.id);
                }
                assert!(width <= 80.0 + 1e-3, "{} rộng {width}", species.id);
            }
        }
    }

    #[test]
    fn goc_cau_thu_nho_thi_ve_hinh_thuong_moi_o_mot_diem_anh() {
        // Pet 50%: ô mịn chỉ còn nửa điểm ảnh, làm tròn lên thì cá to gấp đôi; hình thường mỗi ô đúng một điểm ảnh.
        for species in TABLE.fish.iter().filter(|s| !s.fine.is_empty() && s.rows[0].len() <= 30) {
            let (rows, cell, width, _) = fish_art(species, 0.5).unwrap();
            assert_eq!(rows, species.rows.as_slice(), "{}", species.id);
            assert!((cell * 0.5 - 1.0).abs() < 1e-4, "{} {cell}", species.id);
            assert!((width - species.rows[0].len() as f32 * FISH_CELL).abs() < 1e-3, "{}", species.id);
        }
    }
}

