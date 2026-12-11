//! Trời riêng của ao (`sim::pond_weather`, không theo trời thật của thành phố) vẽ lên góc câu: nắng có mặt trời, tia
//! nắng chiếu xuống ao, bóng nắng và nước lấp lánh; nắng nóng thêm hơi nước bốc lên từ mặt ao; nhiều mây có mây trôi;
//! mưa có mây xám, hạt mưa, vòng sóng trên mặt ao; giông thêm mưa xiên, chớp, sóng; đêm trời quang có trăng, sao, vệt
//! trăng trên nước; tuyết rơi, mặt ao đóng lớp băng mỏng; sương mù trôi thành dải; gió có lá bay, vệt gió, sóng lăn tăn.
//!
//! Bốn lớp theo thứ tự vẽ của `Scene::paint`: `weather_sky` (sau cùng: mặt trời, trăng sao), rồi hiệu ứng đột biến trên
//! trời (cầu vồng, cực quang, sao băng), `weather_clouds` (mây trôi trước cầu vồng), `weather_water` (trên mặt nước và
//! bờ: tia nắng, sóng, ánh nước, hơi nước, sương) và `weather_front` (trước cả cảnh: mưa, tuyết, lá, chớp). Mặt trời,
//! trăng đặt lệch phải, cao hơn đỉnh cầu vồng nên không bị cầu vồng che; hồ mặt trăng có sẵn trăng nên trời quang không
//! vẽ thêm trăng. Mọi hình nằm thấp hơn ngọn cần (`SKY_TOP`), toạ độ tròn px của cảnh, chỗ đặt bốc bằng `hash` cố định
//! nên không nhấp nháy.

use super::looks::{hash, Style};
use super::mask::Mask;
use super::{mix, Scene, RIGHT};
use crate::sim::mutation::Mutation;
use crate::sim::pond_weather::Weather;
use anyhow::Result;

/// Trên cùng của vùng trời (px của cảnh, tính từ mép trên lớp vẽ): ngang ngọn cần, hiệu ứng trời không cao hơn.
const SKY_TOP: f32 = 50.0;
/// Giông: chớp một lần mỗi chừng này giây, sáng chừng này giây.
const THUNDER_EVERY: f32 = 5.3;
const THUNDER_FLASH: f32 = 0.35;

impl Scene<'_> {
    /// Bề ngang cả cảnh (px của cảnh).
    fn scene_width(&self) -> f32 {
        self.x(self.s.pond.right) + RIGHT as f32
    }

    /// Mặt trời, trăng sao: vẽ đầu tiên, nằm sau mọi thứ (cả cầu vồng).
    pub(super) fn weather_sky(&self) -> Result<()> {
        let Some(weather) = self.weather else {
            return Ok(());
        };
        match weather {
            Weather::Sunny if !self.night => self.sun(false)?,
            Weather::Heat if !self.night => self.sun(true)?,
            Weather::Clear if self.night => self.moon_and_stars()?,
            _ => {}
        }
        Ok(())
    }

    /// Mây trôi: sau mặt trời, cầu vồng, trước tấm ván và ao.
    pub(super) fn weather_clouds(&self) -> Result<()> {
        let Some(weather) = self.weather else {
            return Ok(());
        };
        match weather {
            Weather::Cloudy => self.clouds(3, (0xf4f6fa, 0xc4ccd8), 2.0)?,
            Weather::Rain => self.clouds(2, (0xb4bcc8, 0x848e9e), 3.0)?,
            Weather::Snow => self.clouds(2, (0xe4e8f0, 0xb0b8c6), 1.5)?,
            Weather::Storm => self.clouds(3, (0x6c7282, 0x444a58), 5.0)?,
            Weather::Wind => self.clouds(2, (0xeef0f4, 0xbcc4d0), 9.0)?,
            _ => {}
        }
        Ok(())
    }

    /// Trên mặt nước, bờ: vòng mưa, ánh nắng, ánh trăng, băng mỏng, sương, sóng.
    pub(super) fn weather_water(&self) -> Result<()> {
        let Some(weather) = self.weather else {
            return Ok(());
        };
        match weather {
            Weather::Sunny if !self.night => {
                self.sunbeams(false)?;
                self.sun_path(false)?;
                self.glints(8, 0xfff6d0)?;
            }
            Weather::Heat if !self.night => {
                self.sunbeams(true)?;
                self.sun_path(true)?;
                self.glints(9, 0xffe8b0)?;
                self.steam()?;
                self.heat_haze()?;
            }
            Weather::Clear if self.night && self.style != Style::Moon => self.moon_path()?,
            Weather::Rain => self.ripples(5, 1.3)?,
            Weather::Storm => {
                self.ripples(8, 0.9)?;
                self.chop(7, 26.0)?;
            }
            Weather::Snow => self.ice()?,
            Weather::Fog => self.fog()?,
            Weather::Wind => self.chop(5, 18.0)?,
            _ => {}
        }
        Ok(())
    }

    /// Trước cả cảnh: hạt mưa, bông tuyết, lá bay, vệt gió, chớp.
    pub(super) fn weather_front(&self) -> Result<()> {
        let Some(weather) = self.weather else {
            return Ok(());
        };
        match weather {
            Weather::Rain => self.rain(26, 95.0, 5.0, 3.0)?,
            Weather::Storm => {
                self.rain(44, 140.0, 14.0, 4.0)?;
                self.lightning()?;
            }
            Weather::Snow => self.snow()?,
            Weather::Wind => self.wind()?,
            _ => {}
        }
        Ok(())
    }

    /// Màu theo ngày đêm: đêm tối dần về xanh đêm.
    fn by_light(&self, day: u32) -> u32 {
        mix(mix(day, 0x2a3450, 0.55), day, self.light)
    }

    /// Tâm mặt trời: lệch phải trên ao, cao hơn đỉnh cầu vồng (đột biến) ở chỗ đó nên hai thứ không chạm nhau.
    fn sun_at(&self) -> (f32, f32) {
        let left = self.x(self.s.pond.left);
        let right = self.x(self.s.pond.right);
        ((left + (right - left) * 0.7).round() + 0.5, SKY_TOP + 8.5)
    }

    /// Mặt trời tròn pixel trên trời ao, tia sáng nháy quanh; `hot`: nắng nóng, to hơn, cam hơn, có quầng.
    fn sun(&self, hot: bool) -> Result<()> {
        let (cx, cy) = self.sun_at();
        let r = if hot { 5.0 } else { 4.5 };
        let (core, rim) = if hot { (0xffbe5c, 0xe8822e) } else { (0xffe48a, 0xf0b448) };
        // Quầng sáng mềm (quầng được phép mờ mép); nắng nóng thì quầng cam, đập theo nhịp.
        let pulse = 0.5 + 0.5 * (self.now * 2.2).sin();
        if hot {
            self.canvas.fill_circle(cx, cy, r + 4.5, &self.solid(0xffb050, 0.14 + 0.06 * pulse)?);
            self.canvas.fill_circle(cx, cy, r + 2.5, &self.solid(0xffc870, 0.2 + 0.06 * pulse)?);
        } else {
            self.canvas.fill_circle(cx, cy, r + 4.0, &self.solid(0xfff0a0, 0.16 + 0.04 * pulse)?);
        }
        let mut disc = Mask::around(cx, cy, r, r, 1);
        disc.ellipse(cx, cy, r, r);
        disc.draw(self.canvas, Some(&self.solid(core, 1.0)?), &self.solid(rim, 1.0)?);
        // Đốm sáng góc trên trái.
        self.rect(cx.floor() - 2.0, cy.floor() - 2.0, 2.0, 1.0, 0xfffbe8, 1.0)?;
        // Tám tia, hai nhóm thay nhau sáng.
        let ray = self.solid(core, 1.0)?;
        let blink = (self.now * 1.6).sin() > 0.0;
        for (i, (dx, dy)) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (-0.7, -0.7), (0.7, -0.7)]
            .into_iter()
            .enumerate()
        {
            let far = if (i < 4) == blink { r + 4.0 } else { r + 3.0 };
            let (x, y) = ((cx + dx * far).floor(), (cy + dy * far).floor());
            self.canvas.fill_rect(x, y, 1.0, 1.0, &ray);
            if i < 4 && (i < 4) == blink {
                self.canvas.fill_rect((cx + dx * (far - 1.0)).floor(), (cy + dy * (far - 1.0)).floor(), 1.0, 1.0, &ray);
            }
        }
        Ok(())
    }

    /// Tia nắng: ba dải sáng mờ xiên từ mặt trời xuống mặt ao (nắng từ trên phải chiếu xuống trái), mỗi dải là các
    /// hàng ô bậc thang, rộng dần về phía nước, sáng lên tắt xuống chậm, so le nhau; `hot`: vàng cam, đậm hơn.
    fn sunbeams(&self, hot: bool) -> Result<()> {
        // Cầu vồng luôn ở phía đối diện mặt trời: có cầu vồng thì thôi tia nắng, khỏi vắt ngang các dải màu.
        if self.mutation == Some(Mutation::Rainbow) {
            return Ok(());
        }
        let (sx, sy) = self.sun_at();
        let (left, right) = (self.x(self.s.pond.left), self.x(self.s.pond.right));
        let top = self.y(self.s.pond.top);
        let tone = if hot { 0xffc862 } else { 0xffe27a };
        let strength = if hot { 0.26 } else { 0.22 };
        let from = sy + 8.0;
        // Mỗi dải: chân giữa trên mặt nước (phần bề ngang ao), bề rộng ở chân.
        for (i, (aim, foot_w)) in [(0.22f32, 16.0f32), (0.5, 12.0)].into_iter().enumerate() {
            let k = 0.5 + 0.5 * (self.now * 0.6 + i as f32 * 2.4).sin();
            let alpha = strength * (0.55 + 0.45 * k);
            let foot = left + (right - left) * aim;
            let mut y = from;
            while y < top {
                let f = (y - from) / (top - from);
                let x = sx + (foot - sx) * f;
                // Loe từ 2 px ở mặt trời ra `foot_w` px ở mặt nước, mép bậc thang theo ô; xuống thấp thì sáng hơn.
                let w = (2.0 + (foot_w - 2.0) * f).round();
                self.rect((x - w / 2.0).round(), y, w, 1.0, tone, alpha * (0.25 + 0.75 * f))?;
                // Lõi giữa dải sáng hơn chút.
                let core = (w / 3.0).round().max(1.0);
                self.rect((x - core / 2.0).round(), y, core, 1.0, tone, alpha * 0.5 * f)?;
                y += 1.0;
            }
        }
        Ok(())
    }

    /// Bóng nắng trên mặt nước dưới mặt trời: vài gạch vàng sáng lắc lư (như vệt trăng), hẹp dần xuống sâu.
    fn sun_path(&self, hot: bool) -> Result<()> {
        let top = self.y(self.s.pond.top);
        let (cx, _) = self.sun_at();
        let tone = if hot { 0xffd890 } else { 0xfff4c0 };
        for row in 0..5 {
            let wobble = ((self.now * 1.9 + row as f32 * 1.1).sin() * 1.5).round();
            let w = 8.0 - row as f32 * 1.5;
            self.rect((cx - w / 2.0 + wobble).round(), top + 1.0 + row as f32 * 2.0, w.round(), 1.0, tone, 0.75 - row as f32 * 0.12)?;
        }
        Ok(())
    }

    /// Nắng nóng làm nước bốc hơi: các làn hơi nước mọc lên từ mặt ao, uốn lượn, loang rộng và nhạt dần khi lên cao;
    /// mỗi làn một nhịp, hết lượt thì mọc lại ở chỗ khác. Làn hơi lượn nhẹ, lõi trắng ngà, hai bên mờ hơn.
    fn steam(&self) -> Result<()> {
        let (left, right) = (self.x(self.s.pond.left), self.x(self.s.pond.right));
        let top = self.y(self.s.pond.top);
        const RISE: f32 = 26.0;
        const TAIL: f32 = 13.0;
        for i in 0..9u32 {
            let phase = self.now * 0.3 + hash(i * 47 + 141);
            let k = phase % 1.0;
            let round = phase.floor() as u32;
            let x0 = left + 8.0 + hash(i * 47 + round * 13 + 142) * (right - left - 16.0);
            // Đầu làn hơi ở độ cao `k * RISE`, đuôi kéo xuống tới mặt nước khi mới mọc.
            let head = k * RISE;
            let tail = (head - TAIL).max(0.0);
            let mut h = tail;
            while h <= head {
                let y = (top - 1.0 - h).round();
                // Lượn nhẹ, lên cao thì lượn rộng hơn chút và hơi ngả theo gió.
                let sway = (h * 0.16 - self.now * 1.4 + i as f32 * 1.9).sin() * (0.6 + h * 0.05) + h * 0.08;
                let x = (x0 + sway).round();
                let fade = (1.0 - h / RISE) * (0.35 + 0.65 * (h - tail) / TAIL);
                // Lõi 2 ô trắng ngà, viền xám ngà nhạt hai bên (vẫn thấy trên nền sáng); lên cao thì loang rộng thêm.
                self.rect(x, y, 2.0, 1.0, 0xfffaf2, 0.75 * fade)?;
                let spread = if h > RISE * 0.45 { 2.0 } else { 1.0 };
                self.rect(x - spread, y, spread, 1.0, 0xe2d8cc, 0.4 * fade)?;
                self.rect(x + 2.0, y, spread, 1.0, 0xe2d8cc, 0.4 * fade)?;
                h += 1.0;
            }
        }
        // Mặt nước nóng loá: hàng trên cùng sáng lên lăn tăn.
        let mut x = left + 2.0;
        while x < right - 4.0 {
            let k = (x * 0.35 + self.now * 3.0).sin();
            if k > 0.2 {
                self.rect(x, top, 2.0, 1.0, 0xfff2d8, 0.45 * k)?;
            }
            x += 3.0;
        }
        Ok(())
    }

    /// Trăng tròn có vết, quầng mờ; sao nhỏ nháy rải trên trời. Hồ mặt trăng có sẵn trăng to nên chỉ vẽ sao.
    fn moon_and_stars(&self) -> Result<()> {
        let width = self.scene_width();
        let top = self.y(self.s.pond.top);
        for i in 0..12u32 {
            let x = (hash(i * 3 + 101) * (width - 4.0)).round() + 2.0;
            let y = (SKY_TOP + hash(i * 3 + 102) * (top - SKY_TOP - 26.0)).round();
            let k = 0.5 + 0.5 * (self.now * (1.2 + hash(i * 3 + 103) * 1.8) + i as f32).sin();
            self.rect(x, y, 1.0, 1.0, 0xfff6dc, 0.35 + 0.6 * k)?;
            if i % 4 == 0 && k > 0.8 {
                // Sao sáng hẳn thì có chữ thập nhỏ.
                self.rect(x - 1.0, y, 3.0, 1.0, 0xfff6dc, 0.35)?;
                self.rect(x, y - 1.0, 1.0, 3.0, 0xfff6dc, 0.35)?;
            }
        }
        if self.style == Style::Moon {
            return Ok(());
        }
        let (cx, cy) = self.moon_at();
        let r = 4.5;
        self.canvas.fill_circle(cx, cy, r + 5.0, &self.solid(0xf4ecc8, 0.10)?);
        let mut disc = Mask::around(cx, cy, r, r, 1);
        disc.ellipse(cx, cy, r, r);
        disc.draw(self.canvas, Some(&self.solid(0xf2eac6, 1.0)?), &self.solid(0xc8bc90, 1.0)?);
        self.rect(cx.floor() + 1.0, cy.floor() - 1.0, 2.0, 1.0, 0xd8cca4, 1.0)?;
        self.rect(cx.floor() - 2.0, cy.floor() + 1.0, 1.0, 1.0, 0xd8cca4, 1.0)?;
        self.rect(cx.floor() - 2.0, cy.floor() - 3.0, 2.0, 1.0, 0xfffbe8, 1.0)
    }

    fn moon_at(&self) -> (f32, f32) {
        let left = self.x(self.s.pond.left);
        let right = self.x(self.s.pond.right);
        ((left + (right - left) * 0.7).round() + 0.5, SKY_TOP + 9.5)
    }

    /// Vệt trăng trên mặt nước dưới trăng: vài gạch sáng lắc lư.
    fn moon_path(&self) -> Result<()> {
        let top = self.y(self.s.pond.top);
        let (cx, _) = self.moon_at();
        for row in 0..4 {
            let wobble = ((self.now * 1.7 + row as f32 * 1.3).sin() * 1.5).round();
            let w = 6.0 - row as f32;
            self.rect((cx - w / 2.0 + wobble).round(), top + 1.0 + row as f32 * 2.0, w, 1.0, 0xf4ecc8, 0.55 - row as f32 * 0.1)?;
        }
        Ok(())
    }

    /// `n` đám mây pixel trôi ngang trời ao (`speed` px/giây), tông `(thân, viền)`; đêm thì tối lại.
    fn clouds(&self, n: u32, (body, rim): (u32, u32), speed: f32) -> Result<()> {
        let width = self.scene_width();
        let (body, rim) = (self.by_light(body), self.by_light(rim));
        let (fill, edge) = (self.solid(body, 0.95)?, self.solid(rim, 0.95)?);
        let light = self.solid(mix(body, 0xffffff, 0.35), 0.95)?;
        for i in 0..n {
            let w = 22.0 + hash(i * 5 + 11) * 14.0;
            let span = width + w * 2.0;
            let x = ((hash(i * 5 + 12) * span + self.now * speed * (0.8 + hash(i * 5 + 13) * 0.4)) % span - w).round() + 0.5;
            let y = (SKY_TOP + 7.0 + hash(i * 5 + 14) * 12.0).round() + 0.5;
            let h = 4.0 + hash(i * 5 + 15) * 2.0;
            let mut cloud = Mask::around(x, y, w * 0.6, h * 2.0, 2);
            cloud.ellipse(x, y + 1.0, w * 0.5, h * 0.7);
            cloud.ellipse(x - w * 0.18, y - h * 0.3, w * 0.22, h * 0.8);
            cloud.ellipse(x + w * 0.12, y - h * 0.55, w * 0.25, h);
            cloud.draw(self.canvas, Some(&fill), &edge);
            // Mép trên sáng (ánh sáng từ trên).
            self.canvas.fill_rect(x.floor(), (y - h * 1.55).round() + 1.0, (w * 0.24).round(), 1.0, &light);
        }
        Ok(())
    }

    /// `n` đốm sáng nháy trên mặt nước.
    fn glints(&self, n: u32, tone: u32) -> Result<()> {
        let left = self.x(self.s.pond.left);
        let right = self.x(self.s.pond.right);
        let top = self.y(self.s.pond.top);
        for i in 0..n {
            let k = (self.now * (0.9 + hash(i * 7 + 21) * 0.8) + hash(i * 7 + 22) * 6.0).sin();
            if k < 0.3 {
                continue;
            }
            let x = (left + 6.0 + hash(i * 7 + 23) * (right - left - 12.0)).round();
            let y = top + 2.0 + (hash(i * 7 + 24) * 8.0).round();
            self.rect(x, y, 2.0, 1.0, tone, (k - 0.3) / 0.7 * 0.9)?;
            if k > 0.85 {
                self.rect(x, y - 1.0, 1.0, 1.0, tone, 0.6)?;
            }
        }
        Ok(())
    }

    /// Hơi nóng: gạch sáng mờ lượn lên trên mặt ao và bờ.
    fn heat_haze(&self) -> Result<()> {
        let width = self.scene_width();
        let top = self.y(self.s.pond.top);
        for i in 0..9u32 {
            let k = (self.now * 0.5 + hash(i * 11 + 31)) % 1.0;
            let x0 = hash(i * 11 + 32) * width;
            let y = (top - 4.0 - k * 26.0).round();
            let x = (x0 + (self.now * 4.0 + i as f32 * 1.7).sin() * 1.5).round();
            self.rect(x, y, 1.0, 3.0, 0xfff0d0, 0.32 * (1.0 - k))?;
        }
        Ok(())
    }

    /// Vòng sóng hạt mưa rơi trên mặt ao: `n` chỗ, mỗi vòng nở trong `period` giây.
    fn ripples(&self, n: u32, period: f32) -> Result<()> {
        let left = self.x(self.s.pond.left);
        let right = self.x(self.s.pond.right);
        let top = self.y(self.s.pond.top);
        let tone = self.by_light(0xdcecf8);
        for i in 0..n {
            let phase = self.now / period + hash(i * 13 + 41);
            let k = phase % 1.0;
            // Mỗi lượt một chỗ mới trên mặt ao.
            let round = phase.floor() as u32;
            let x = left + 6.0 + hash(i * 13 + round * 97 + 42) * (right - left - 12.0);
            let r = 1.0 + k * 3.5;
            let ring = self.solid(tone, 0.75 * (1.0 - k))?;
            self.pixel_ring(x, top + 2.0, r, (r * 0.4).max(1.0), &ring);
        }
        Ok(())
    }

    /// Sóng lăn tăn chạy ngang mặt ao (gió, giông): `n` gạch sáng, `speed` px/giây.
    fn chop(&self, n: u32, speed: f32) -> Result<()> {
        let left = self.x(self.s.pond.left);
        let right = self.x(self.s.pond.right);
        let top = self.y(self.s.pond.top);
        let span = right - left - 8.0;
        let tone = self.by_light(0xe8f2fa);
        for i in 0..n {
            let x = left + 4.0 + (hash(i * 17 + 51) * span + self.now * speed) % span;
            let y = top + 1.0 + (hash(i * 17 + 52) * 6.0).round();
            let k = 0.5 + 0.5 * (self.now * 3.0 + i as f32).sin();
            self.rect(x.round(), y, 3.0, 1.0, tone, 0.35 + 0.35 * k)?;
            self.rect(x.round() + 1.0, y - 1.0, 1.0, 1.0, tone, 0.3 * k)?;
        }
        Ok(())
    }

    /// Mặt ao đóng lớp băng mỏng: viền sáng trên mặt nước, vài vệt nứt.
    fn ice(&self) -> Result<()> {
        let left = self.x(self.s.pond.left);
        let right = self.x(self.s.pond.right);
        let top = self.y(self.s.pond.top);
        self.rect(left + 2.0, top, right - left - 4.0, 1.0, 0xeef6ff, 0.6)?;
        for i in 0..5u32 {
            let x = (left + 10.0 + hash(i * 19 + 61) * (right - left - 30.0)).round();
            let w = 4.0 + (hash(i * 19 + 62) * 6.0).round();
            self.rect(x, top + 2.0 + (i % 2) as f32, w, 1.0, 0xe4f0fc, 0.35)?;
        }
        Ok(())
    }

    /// Sương mù: lớp sương phủ mặt nước và bốn dải sương trôi chậm ngang cả cảnh, mỗi dải là chuỗi đoạn sương nối tiếp
    /// (đoạn dày ở giữa, mép bậc thang theo ô) nên lúc nào cũng phủ qua ao.
    fn fog(&self) -> Result<()> {
        let width = self.scene_width();
        let top = self.y(self.s.pond.top);
        let tone = self.by_light(0xe8eef4);
        let (left, right) = (self.x(self.s.pond.left), self.x(self.s.pond.right));
        self.rect(left, top, right - left, 4.0, tone, 0.3)?;
        for (i, y) in [top - 24.0, top - 15.0, top - 7.0, top + 1.0].into_iter().enumerate() {
            let i = i as u32;
            // Đoạn dài `seg`, cách nhau `period`, cả dải trôi `speed` px/giây (dải dưới chậm hơn).
            let period = 64.0 + hash(i * 23 + 71) * 30.0;
            let seg = period * 0.7;
            let speed = 5.0 - i as f32;
            let shift = (hash(i * 23 + 72) * period + self.now * speed) % period;
            let mut x = shift - period;
            while x < width {
                for (row, (inset, alpha)) in [(8.0, 0.26), (2.0, 0.42), (0.0, 0.5), (5.0, 0.32)].into_iter().enumerate() {
                    let x0 = (x + inset).round().max(0.0);
                    let x1 = (x + seg - inset).round().min(width);
                    if x1 > x0 {
                        self.rect(x0, y + row as f32, x1 - x0, 1.0, tone, alpha)?;
                    }
                }
                x += period;
            }
        }
        Ok(())
    }

    /// `n` hạt mưa rơi `speed` px/giây, xiên `slant` px từ trên trời tới mặt ao, mỗi hạt dài `len` px.
    fn rain(&self, n: u32, speed: f32, slant: f32, len: f32) -> Result<()> {
        let width = self.scene_width();
        let top = self.y(self.s.pond.top);
        let fall = top - SKY_TOP;
        let drop = self.solid(self.by_light(0xc4d8ee), 0.75)?;
        for i in 0..n {
            let k = (self.now * speed / fall + hash(i * 29 + 81)) % 1.0;
            let x = (hash(i * 29 + 82) * (width + slant) - k * slant).round();
            let y = (SKY_TOP + k * (fall - len)).round();
            self.canvas.fill_rect(x, y, 1.0, len, &drop);
        }
        Ok(())
    }

    /// Chớp: mỗi `THUNDER_EVERY` giây một tia sét nhánh xuống ao, cả cảnh loé sáng hai lần.
    fn lightning(&self) -> Result<()> {
        let t = self.now % THUNDER_EVERY;
        if t > THUNDER_FLASH {
            return Ok(());
        }
        let round = (self.now / THUNDER_EVERY).floor() as u32;
        // Loé hai nhịp: sáng, tắt chút, sáng lại.
        let on = !(0.12..0.18).contains(&t);
        if !on {
            return Ok(());
        }
        let fade = 1.0 - t / THUNDER_FLASH;
        let (left, right) = (self.x(self.s.pond.left), self.x(self.s.pond.right));
        let (top, floor) = (self.y(self.s.pond.top), self.y(self.s.pond.floor));
        // Mặt ao loé sáng (chỉ tô lên chỗ có nước, khỏi thành một khung trắng trên màn hình).
        self.canvas.fill_rect(left, top, right - left, floor - top, &self.solid(0xf4f6ff, 0.28 * fade)?);
        let bolt = self.solid(0xfffbe0, fade.max(0.4))?;
        let glow = self.solid(0xc8d8ff, 0.4 * fade)?;
        let mut x = (left + 20.0 + hash(round * 31 + 91) * (right - left - 40.0)).round();
        let mut y = SKY_TOP + 12.0;
        let mut step = 0;
        while y < top - 2.0 {
            let dx = if hash(round * 31 + step * 7 + 92) < 0.5 { -2.0 } else { 2.0 };
            let h = 4.0 + (hash(round * 31 + step * 7 + 93) * 4.0).round();
            self.canvas.fill_rect(x - 1.0, y, 3.0, h, &glow);
            self.canvas.fill_rect(x, y, 1.0, h, &bolt);
            self.canvas.fill_rect(x.min(x + dx), y + h - 1.0, 2.0, 1.0, &bolt);
            x += dx;
            y += h;
            step += 1;
        }
        Ok(())
    }

    /// Tuyết: bông 1–2 px rơi chậm, đung đưa ngang.
    fn snow(&self) -> Result<()> {
        let width = self.scene_width();
        let top = self.y(self.s.pond.top);
        let fall = top - SKY_TOP;
        let tone = self.by_light(0xffffff);
        for i in 0..34u32 {
            let speed = 10.0 + hash(i * 37 + 111) * 8.0;
            let k = (self.now * speed / fall + hash(i * 37 + 112)) % 1.0;
            let sway = (self.now * 1.3 + i as f32 * 0.9).sin() * 2.5;
            let x = (hash(i * 37 + 113) * width + sway).round();
            let y = (SKY_TOP + k * fall).round();
            let size = if i % 3 == 0 { 2.0 } else { 1.0 };
            self.rect(x, y, size, size, tone, 0.9)?;
        }
        Ok(())
    }

    /// Gió: lá bay ngang lượn lên xuống, vệt gió trắng mờ vụt qua.
    fn wind(&self) -> Result<()> {
        let width = self.scene_width();
        let top = self.y(self.s.pond.top);
        let streak = self.solid(self.by_light(0xffffff), 0.55)?;
        for i in 0..5u32 {
            let len = 14.0 + hash(i * 41 + 121) * 10.0;
            let span = width + len;
            let x = ((hash(i * 41 + 122) * span + self.now * 110.0) % span - len).round();
            let y = (SKY_TOP + 6.0 + hash(i * 41 + 123) * (top - SKY_TOP - 14.0)).round();
            self.canvas.fill_rect(x, y, len, 1.0, &streak);
        }
        let leaves = [0x8fbf5a, 0xd9a441, 0xc9683c, 0x6fa04a];
        for i in 0..8u32 {
            let span = width + 10.0;
            let speed = 45.0 + hash(i * 43 + 131) * 30.0;
            let x = ((hash(i * 43 + 132) * span + self.now * speed) % span - 5.0).round();
            let y = (SKY_TOP + 8.0 + hash(i * 43 + 133) * (top - SKY_TOP - 10.0) + (self.now * 3.0 + i as f32).sin() * 3.0).round();
            let tone = self.by_light(leaves[i as usize % leaves.len()]);
            // Lá lật: lúc ngang 2×1, lúc nghiêng thêm một ô chéo.
            self.rect(x, y, 2.0, 1.0, tone, 1.0)?;
            if (self.now * 5.0 + i as f32).sin() > 0.0 {
                self.rect(x + 1.0, y - 1.0, 1.0, 1.0, tone, 1.0)?;
            } else {
                self.rect(x - 1.0, y + 1.0, 1.0, 1.0, tone, 1.0)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Parts, Rod, Style, ABOVE, LEFT};
    use super::*;
    use crate::gfx::Offscreen;
    use crate::sim::fishing::{layout, Session};

    /// Vẽ như app: thời tiết kỳ ảo kèm đột biến của nó.
    fn render(weather: Option<Weather>, night: bool, now: f32) -> (Vec<u8>, usize) {
        render_with(weather, weather.and_then(Weather::mutation), Style::default(), night, now)
    }

    fn render_with(weather: Option<Weather>, mutation: Option<Mutation>, style: Style, night: bool, now: f32) -> (Vec<u8>, usize) {
        let (spot, pond) = layout(0.0, 10_000.0, ABOVE, 60.0, 1.0);
        let mut s = Session::showcase(spot, pond);
        s.fade = 1.0;
        s.time = 10.0;
        let (x0, y0) = (spot - LEFT, pond.floor - ABOVE);
        let (width, height) = ((pond.right + RIGHT - x0).ceil() as u32, ABOVE.ceil() as u32);
        let screen = Offscreen::new(width, height).unwrap();
        let light = if night { 0.0 } else { 1.0 };
        let mut made = 0;
        let bytes = screen
            .paint(|canvas| {
                let scene = Scene {
                    canvas, s: &s, x0, y0, scale: 1.0, now, light, night, mutation, weather,
                    style, rod: Rod::default(), parts: Parts::All, pixel_scale: 1.0,
                };
                scene.draw()?;
                made = canvas.brushes_made();
                Ok(())
            })
            .unwrap();
        (bytes, made)
    }

    #[test]
    fn moi_kieu_troi_ve_khac_cam_ao_thuong() {
        let (plain, _) = render(None, false, 1.0);
        let (plain_night, _) = render(None, true, 1.0);
        for weather in Weather::ALL {
            // Như lịch của ao: kiểu chỉ có ban đêm thì vẽ đêm.
            let night = !Weather::DAY.contains(&weather);
            let base = if night { &plain_night } else { &plain };
            // Giông chớp ở đầu mỗi chu kỳ: lấy lúc đang chớp.
            let now = if weather == Weather::Storm { THUNDER_EVERY * 3.0 + 0.05 } else { 1.0 };
            let (bytes, _) = render(Some(weather), night, now);
            let changed = bytes.chunks(4).zip(base.chunks(4)).filter(|(a, b)| a != b).count();
            assert!(changed > 40, "{weather:?}: chỉ đổi {changed} điểm ảnh");
        }
    }

    #[test]
    fn hieu_ung_troi_khong_cao_hon_ngon_can() {
        // Thời tiết thường; kiểu kỳ ảo vẽ bằng hiệu ứng đột biến (cực quang, sao băng được lên cao hơn).
        for weather in Weather::ALL.into_iter().filter(|w| w.mutation().is_none()) {
            for now in [0.3, 1.7, 4.1] {
                let night = !Weather::DAY.contains(&weather);
                let (plain, _) = render(None, night, now);
                let (bytes, _) = render(Some(weather), night, now);
                let (spot, pond) = layout(0.0, 10_000.0, ABOVE, 60.0, 1.0);
                let width = (pond.right + RIGHT - (spot - LEFT)).ceil() as usize;
                let above = (SKY_TOP as usize - 2) * width * 4;
                let row = (0..above).step_by(4).find(|&i| bytes[i..i + 4] != plain[i..i + 4]).map(|i| i / 4 / width);
                assert_eq!(row, None, "{weather:?} lúc {now}: vẽ ở hàng {row:?}, cao hơn ngọn cần");
            }
        }
    }

    /// Số điểm ảnh khác nhau giữa hai ảnh, chỉ tính các hàng trên `rows`.
    fn diff_above(a: &[u8], b: &[u8], rows: usize) -> Vec<usize> {
        let (spot, pond) = layout(0.0, 10_000.0, ABOVE, 60.0, 1.0);
        let width = (pond.right + RIGHT - (spot - LEFT)).ceil() as usize;
        (0..rows * width).filter(|&i| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4]).collect()
    }

    #[test]
    fn mat_troi_khong_de_len_cau_vong() {
        // Soát vùng trời quanh mặt trời (tới dưới đỉnh cầu vồng); thấp hơn là hơi nước bay trước chân cầu vồng.
        let rows = (SKY_TOP + 22.0) as usize;
        for weather in [Weather::Sunny, Weather::Heat] {
            for now in [0.3, 1.7, 4.1] {
                let (plain, _) = render(None, false, now);
                let (rainbow, _) = render_with(None, Some(Mutation::Rainbow), Style::default(), false, now);
                let (both, _) = render_with(Some(weather), Some(Mutation::Rainbow), Style::default(), false, now);
                let bands = diff_above(&plain, &rainbow, rows);
                let (spot, pond) = layout(0.0, 10_000.0, ABOVE, 60.0, 1.0);
                let width = (pond.right + RIGHT - (spot - LEFT)).ceil() as usize;
                let covered: Vec<(usize, usize)> = (diff_above(&rainbow, &both, rows).into_iter())
                    .filter(|i| bands.contains(i))
                    .map(|i| (i % width, i / width))
                    .collect();
                assert!(covered.is_empty(), "{weather:?} lúc {now}: đè lên ô cầu vồng {covered:?}");
            }
        }
    }

    #[test]
    fn ho_mat_trang_khong_ve_them_trang() {
        // Hồ mặt trăng, đêm trời quang: chỉ thêm sao (vài ô 1 px), không thêm cái trăng thứ hai.
        let (plain, _) = render_with(None, None, Style::Moon, true, 1.0);
        let (clear, _) = render_with(Some(Weather::Clear), None, Style::Moon, true, 1.0);
        let (lotus, _) = render(None, true, 1.0);
        let (lotus_clear, _) = render(Some(Weather::Clear), true, 1.0);
        let rows = ABOVE as usize;
        let moon = diff_above(&plain, &clear, rows).len();
        let full = diff_above(&lotus, &lotus_clear, rows).len();
        assert!(moon > 0 && moon * 3 < full, "hồ mặt trăng đổi {moon} ô, hồ thường {full} ô");
    }

    #[test]
    fn mot_mau_chi_tao_mot_brush_moi_lan_ve() {
        // Cảnh ao sen có mưa: hàng trăm ô tô màu nhưng chỉ vài chục màu khác nhau.
        let (_, made) = render(Some(Weather::Rain), false, 1.0);
        assert!(made > 0 && made < 200, "{made} brush");
    }

    /// Soát bằng mắt: vẽ ao sen + cần gỗ với từng kiểu trời (ngày và đêm, 24 khung, 12 khung/giây) ra
    /// `$SOAT_DIR/weather-<trời>[-night].rgba` và `weather.json`. Không chạy cùng test thường:
    /// `SOAT_DIR=<thư mục> cargo test -p tinyworld-native --lib ve_troi_cua_ao -- --ignored`.
    #[test]
    #[ignore]
    fn ve_troi_cua_ao() {
        let dir = std::path::PathBuf::from(std::env::var("SOAT_DIR").expect("SOAT_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        let (spot, pond) = layout(0.0, 10_000.0, ABOVE, 60.0, 1.0);
        let (x0, y0) = (spot - LEFT, pond.floor - ABOVE);
        let (width, height) = ((pond.right + RIGHT - x0).ceil() as u32, ABOVE.ceil() as u32);
        let mut names = Vec::new();
        for weather in Weather::ALL {
            for night in [false, true] {
                let name = format!("weather-{}{}", weather.key(), if night { "-night" } else { "" });
                let mut bytes = Vec::new();
                for i in 0..24 {
                    // Giông: khung 6 rơi đúng lúc chớp.
                    let now = THUNDER_EVERY * 2.0 - 0.45 + i as f32 / 12.0;
                    bytes.extend(render(Some(weather), night, now).0);
                }
                std::fs::write(dir.join(format!("{name}.rgba")), bytes).unwrap();
                names.push(name);
            }
        }
        let manifest = serde_json::json!({ "width": width, "height": height, "frames": 24, "spot": spot - x0, "floor": pond.floor - y0, "names": names });
        std::fs::write(dir.join("weather.json"), manifest.to_string()).unwrap();
    }
}
