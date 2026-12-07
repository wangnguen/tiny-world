//! Cây cối quanh góc câu: thân thon dần có vân vỏ, cành rẽ nhánh, tán lá từng chùm đổ bóng, hoa, đung đưa theo gió.
//!
//! Vẽ theo kiểu pixel art: mọi ô gom vào lưới `Pixels` (ô sau đè ô trước) rồi mới tô ra, mỗi màu một cọ, các ô liền
//! nhau trên một hàng gộp thành một dải, nên viền sắc (không nét làm mịn) và nhẹ máy dù cây có vài nghìn ô. Ánh sáng
//! chiếu từ trên bên trái: mép trái, mép trên sáng; mép phải, mép dưới tối. Ban đêm cả cây tối đi, ngả lam, và mép
//! phía trăng (trên, trái) có viền sáng để vẫn nhìn rõ trên nền tối (màn hình đen, trời đêm).

use super::looks::hash;
use super::{mix, Scene};
use anyhow::Result;
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::PI;

/// Màu gỗ (thân, cành): viền, tối, giữa, sáng.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bark {
    pub edge: u32,
    pub dark: u32,
    pub mid: u32,
    pub light: u32,
}

/// Màu một chùm lá (hay chùm hoa): viền, tối, giữa, sáng.
#[derive(Debug, Clone, Copy)]
pub(super) struct Leaves {
    pub edge: u32,
    pub dark: u32,
    pub mid: u32,
    pub light: u32,
}

/// Viền ánh trăng ban đêm.
const MOON: u32 = 0xc4ceee;
/// Màu trời đêm mà cây ngả về.
const NIGHT: u32 = 0x141a34;

/// Lưới ô của một cây (toạ độ nguyên, đơn vị px của cảnh).
#[derive(Default)]
pub(super) struct Pixels {
    cells: HashMap<(i32, i32), u32>,
    /// Ô gỗ (thân, cành), để biết mép nào sáng, mép nào tối.
    wood: HashMap<(i32, i32), ()>,
}

impl Pixels {
    pub fn set(&mut self, x: i32, y: i32, hex: u32) {
        self.cells.insert((x, y), hex);
    }

    pub fn has(&self, x: i32, y: i32) -> bool {
        self.cells.contains_key(&(x, y))
    }

    /// Một đoạn gỗ: các dải ngang `(y, x0, x1)` (tính cả hai đầu). Gom lại, tô một lần ở `wood_pass`.
    fn span(&mut self, y: i32, x0: i32, x1: i32) {
        for x in x0.min(x1)..=x0.max(x1) {
            self.wood.insert((x, y), ());
        }
    }

    /// Cành thẳng từ `from` tới `to`, dày `w0` ở gốc, `w1` ở ngọn.
    pub fn limb(&mut self, from: (f32, f32), to: (f32, f32), w0: f32, w1: f32) {
        let steps = ((to.0 - from.0).abs().max((to.1 - from.1).abs()) * 2.0).ceil().max(1.0) as i32;
        for s in 0..=steps {
            let k = s as f32 / steps as f32;
            let (x, y) = (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
            let w = (w0 + (w1 - w0) * k).max(1.0);
            let half = (w - 1.0) / 2.0;
            let (y0, y1) = ((y - half).round() as i32, (y + half).round() as i32);
            for yy in y0..=y1 {
                self.span(yy, (x - half).round() as i32, (x + half).round() as i32);
            }
        }
    }

    /// Cành cong qua điểm giữa lệch `bow` px (vuông góc với cành), chia nhiều đoạn thẳng.
    pub fn bough(&mut self, from: (f32, f32), to: (f32, f32), bow: f32, w0: f32, w1: f32) -> Vec<(f32, f32)> {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let normal = (-dy / len, dx / len);
        let at = |k: f32| {
            let b = (k * PI).sin() * bow;
            (from.0 + dx * k + normal.0 * b, from.1 + dy * k + normal.1 * b)
        };
        let n = 6;
        let points: Vec<_> = (0..=n).map(|i| at(i as f32 / n as f32)).collect();
        for i in 0..n {
            let (k0, k1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            self.limb(points[i], points[i + 1], w0 + (w1 - w0) * k0, w0 + (w1 - w0) * k1);
        }
        points
    }

    /// Thân cây từ gốc `base` lên cao `h`, ngọn lệch `bend` px so với gốc, dày `w0` ở gốc, `w1` ở ngọn; gốc loe ra
    /// thành rễ. Trả về đường giữa thân (từ gốc lên), để gắn cành.
    pub fn trunk(&mut self, base: (f32, f32), h: f32, bend: f32, w0: f32, w1: f32) -> Vec<(f32, f32)> {
        let mut line = Vec::new();
        for j in 0..h as i32 {
            let k = j as f32 / h;
            let cx = base.0 + bend * k.powf(1.6);
            let flare = if j < 3 { (3 - j) as f32 * 1.2 } else { 0.0 };
            let w = w0 + (w1 - w0) * k + flare;
            let y = (base.1 - j as f32).round() as i32;
            self.span(y, (cx - w / 2.0).round() as i32, (cx + w / 2.0 - 1.0).round() as i32);
            line.push((cx, base.1 - j as f32));
        }
        line
    }

    /// Tô gỗ đã gom: viền quanh, mép trái sáng, mép phải tối, vân vỏ dọc theo `seed`.
    pub fn wood_pass(&mut self, bark: Bark, seed: u32) {
        let set = std::mem::take(&mut self.wood);
        let wood: Vec<(i32, i32)> = set.keys().copied().collect();
        let is = |x: i32, y: i32| set.contains_key(&(x, y));
        let mut out = Vec::with_capacity(wood.len() * 2);
        for &(x, y) in &wood {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if !is(x + dx, y + dy) {
                    out.push((x + dx, y + dy, bark.edge));
                }
            }
        }
        for &(x, y) in &wood {
            let tone = if !is(x - 1, y) {
                bark.light
            } else if !is(x + 1, y) || !is(x, y + 1) && !is(x + 1, y + 1) {
                bark.dark
            } else if hash(seed ^ ((x as u32).wrapping_mul(7919)) ^ ((y / 3) as u32).wrapping_mul(104_729)) < 0.16 {
                // Vân vỏ: vệt tối ngắn chạy dọc.
                bark.dark
            } else {
                bark.mid
            };
            out.push((x, y, tone));
        }
        // Viền trước, thân sau: chỗ hai cành chạm nhau không có viền ở giữa.
        let (edges, fill): (Vec<_>, Vec<_>) = out.into_iter().partition(|(_, _, c)| *c == bark.edge);
        for (x, y, c) in edges.into_iter().chain(fill) {
            if c == bark.edge && is(x, y) {
                continue;
            }
            self.set(x, y, c);
        }
    }

    /// Một chùm lá tròn gồ ghề quanh (`cx`, `cy`) bán kính `r`: mép trên trái sáng, dưới phải tối, lấm tấm lá; chỗ
    /// giáp chùm đã vẽ trước dùng màu tối thay viền, cho ra từng lớp chùm chồng lên nhau.
    pub fn blob(&mut self, cx: f32, cy: f32, r: f32, leaves: Leaves, seed: u32) {
        let inside = |x: i32, y: i32| {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let ang = dy.atan2(dx);
            // Mép gồ ghề: bán kính đổi theo góc, như các cụm lá nhỏ.
            let bump = (ang * 5.0 + seed as f32).sin() * 0.12 + (ang * 9.0 + seed as f32 * 1.7).sin() * 0.06;
            (dx * dx + dy * dy).sqrt() <= r * (1.0 + bump)
        };
        let (x0, x1) = ((cx - r * 1.3).floor() as i32, (cx + r * 1.3).ceil() as i32);
        let (y0, y1) = ((cy - r * 1.3).floor() as i32, (cy + r * 1.3).ceil() as i32);
        let mut mine = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                if inside(x, y) {
                    mine.push((x, y));
                }
            }
        }
        for &(x, y) in &mine {
            let n = hash(seed.wrapping_mul(31) ^ (x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663));
            let border = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| !inside(x + dx, y + dy));
            let tone = if border {
                // Giáp chùm phía sau thì chỉ tối đi, giáp khoảng trống mới là viền.
                let behind = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| !inside(x + dx, y + dy) && self.has(x + dx, y + dy));
                if behind { leaves.dark } else { leaves.edge }
            } else {
                // Sáng tối theo hướng: trên trái sáng; pha ngẫu nhiên cho ra từng đốm lá.
                let v = (-(x as f32 + 0.5 - cx) * 0.55 - (y as f32 + 0.5 - cy) * 0.85) / r + (n - 0.5) * 0.45;
                if v > 0.38 {
                    leaves.light
                } else if v > -0.3 {
                    if n < 0.07 { leaves.light } else { leaves.mid }
                } else {
                    leaves.dark
                }
            };
            self.set(x, y, tone);
        }
    }

    /// Tô ra cảnh: ban đêm ngả màu đêm theo độ sáng `light` (1 ngày, 0 đêm) và viền trăng ở mép trên, mép trái.
    pub fn draw(&self, scene: &Scene, light: f32) -> Result<()> {
        let dark = 1.0 - light;
        let mut by_color: BTreeMap<u32, Vec<(i32, i32)>> = BTreeMap::new();
        for (&(x, y), &hex) in &self.cells {
            let mut c = mix(hex, NIGHT, 0.55 * dark);
            if dark > 0.05 && (!self.has(x, y - 1) || !self.has(x - 1, y)) {
                c = mix(c, MOON, 0.55 * dark);
            }
            by_color.entry(c).or_default().push((y, x));
        }
        for (hex, mut cells) in by_color {
            cells.sort_unstable();
            let brush = scene.solid(hex, 1.0)?;
            let mut i = 0;
            while i < cells.len() {
                let (y, x0) = cells[i];
                let mut x1 = x0;
                while i + 1 < cells.len() && cells[i + 1] == (y, x1 + 1) {
                    x1 += 1;
                    i += 1;
                }
                scene.canvas.fill_rect(x0 as f32, y as f32, (x1 - x0 + 1) as f32, 1.0, &brush);
                i += 1;
            }
        }
        Ok(())
    }
}

/// Lá nhỏ đung đưa: lệch nguyên ô theo thời gian `t`, mỗi chùm một nhịp.
pub(super) fn sway(t: f32, i: u32, amp: f32) -> f32 {
    ((t * 0.9 + i as f32 * 1.3).sin() * amp).round()
}

/// Chùm lá theo kiểu cây: (lệch x, lệch y so với ngọn thân, bán kính). Vẽ theo thứ tự: chùm trên, chùm sau trước.
type Crown = [(f32, f32, f32)];

impl Scene<'_> {
    /// Tán lá: các chùm `crown` quanh `top` (ngọn thân), màu xoay vòng theo `tones`, đung đưa nhẹ.
    fn crown(&self, px: &mut Pixels, top: (f32, f32), crown: &Crown, tones: &[Leaves], seed: u32) {
        for (i, &(dx, dy, r)) in crown.iter().enumerate() {
            let i = i as u32;
            let sx = sway(self.now, i + seed, 0.7);
            px.blob((top.0 + dx + sx).round(), (top.1 + dy).round(), r, tones[i as usize % tones.len()], seed + i * 17);
        }
    }

    /// Cây anh đào (Hồ anh đào): thân thấp toả ba nhánh, tán hoa hồng xoè rộng.
    pub(super) fn sakura_tree(&self, x: f32, floor: f32) -> Result<()> {
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), 56.0, -4.0, 8.0, 4.0);
        let top = *trunk.last().unwrap_or(&(x, floor - 56.0));
        px.bough(top, (top.0 - 26.0, top.1 - 14.0), 4.0, 3.5, 1.5);
        px.bough(top, (top.0 + 16.0, top.1 - 16.0), -3.0, 3.0, 1.5);
        px.bough((top.0, top.1 + 4.0), (top.0 - 6.0, top.1 - 26.0), 2.0, 3.0, 1.5);
        px.wood_pass(SAKURA_BARK, 11);
        let pink = [
            Leaves { edge: 0x8e3e62, dark: 0xd8709a, mid: 0xf2a2c2, light: 0xffd6e6 },
            Leaves { edge: 0x8e3e62, dark: 0xe07ea6, mid: 0xf6b6d0, light: 0xfff0f6 },
        ];
        self.crown(&mut px, top, &[(-14.0, -24.0, 10.0), (2.0, -30.0, 11.0), (16.0, -22.0, 9.0), (-28.0, -14.0, 8.0), (-6.0, -16.0, 11.0), (12.0, -12.0, 8.0), (-20.0, -6.0, 7.0)], &pink, 3);
        px.draw(self, self.light)
    }

    /// Cây phong (Hồ mùa thu): thân thẳng, tán tròn dày đỏ cam vàng.
    pub(super) fn maple_tree(&self, x: f32, floor: f32) -> Result<()> {
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), 60.0, 2.0, 8.0, 5.0);
        let top = *trunk.last().unwrap_or(&(x, floor - 60.0));
        px.bough(top, (top.0 - 18.0, top.1 - 16.0), 3.0, 3.5, 1.5);
        px.bough(top, (top.0 + 10.0, top.1 - 18.0), -3.0, 3.0, 1.5);
        px.wood_pass(MAPLE_BARK, 23);
        let tones = [
            Leaves { edge: 0x5a160c, dark: 0xa82a18, mid: 0xd8462a, light: 0xf28a4a },
            Leaves { edge: 0x5a2a0c, dark: 0xc8601a, mid: 0xf0922e, light: 0xffc860 },
            Leaves { edge: 0x5a160c, dark: 0xb8381e, mid: 0xe86030, light: 0xf8b050 },
        ];
        self.crown(&mut px, top, &[(-14.0, -32.0, 11.0), (4.0, -34.0, 11.0), (-24.0, -20.0, 10.0), (13.0, -20.0, 9.0), (-5.0, -22.0, 12.0), (-15.0, -8.0, 9.0), (6.0, -8.0, 9.0)], &tones, 5);
        px.draw(self, self.light)
    }

    /// Cây khô (Hồ ma quái): thân vặn, cành trụi rẽ nhiều nhánh như móng vuốt; vỏ xám tím để đêm còn thấy (viền trăng).
    pub(super) fn dead_tree(&self, x: f32, floor: f32) -> Result<()> {
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), 62.0, -6.0, 8.0, 3.0);
        let at = |j: usize| trunk[j.min(trunk.len() - 1)];
        // (gốc trên thân, hướng, dài): mỗi cành rẽ thêm hai nhánh con, nhánh con rẽ tiếp một lần nữa.
        for (j, ang, len, w) in [(30usize, -2.5f32, 26.0f32, 3.0f32), (44, -1.0, 11.0, 2.5), (52, -2.1, 20.0, 2.5), (61, -1.6, 14.0, 2.0), (20, -2.8, 14.0, 2.0)] {
            branch(&mut px, at(j), ang, len, w, 2, j as u32);
        }
        px.wood_pass(DEAD_BARK, 31);
        px.draw(self, self.light)
    }

    /// Cây cổ thụ (Hồ rừng rậm): thân to có rễ bạnh, tán xanh đậm nhiều tầng, dây leo rủ xuống ao.
    pub(super) fn jungle_tree(&self, x: f32, floor: f32) -> Result<()> {
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), 92.0, -5.0, 12.0, 6.0);
        let top = *trunk.last().unwrap_or(&(x, floor - 92.0));
        // Rễ bạnh hai bên gốc.
        px.limb((x - 4.0, floor - 12.0), (x - 12.0, floor), 3.0, 1.5);
        px.limb((x + 4.0, floor - 10.0), (x + 11.0, floor), 3.0, 1.5);
        px.bough(top, (top.0 - 28.0, top.1 - 10.0), 4.0, 4.0, 2.0);
        px.bough((top.0, top.1 + 8.0), (top.0 + 16.0, top.1 - 6.0), -3.0, 3.0, 1.5);
        px.wood_pass(JUNGLE_BARK, 41);
        let greens = [
            Leaves { edge: 0x0e2e12, dark: 0x1e5a22, mid: 0x2e7e2e, light: 0x56a83e },
            Leaves { edge: 0x0e2e12, dark: 0x24642a, mid: 0x3a8c34, light: 0x6ab84a },
        ];
        let crown: [(f32, f32, f32); 8] =
            [(-34.0, -14.0, 10.0), (-18.0, -22.0, 13.0), (2.0, -24.0, 13.0), (18.0, -16.0, 10.0), (-44.0, -4.0, 8.0), (-26.0, -6.0, 11.0), (-6.0, -8.0, 12.0), (12.0, -2.0, 9.0)];
        self.crown(&mut px, top, &crown, &greens, 7);
        // Dây leo rủ từ tán xuống, lắc nhẹ phần đuôi.
        for (i, (vx, len)) in [(-40.0, 40.0), (-28.0, 54.0), (-16.0, 34.0), (-4.0, 46.0)].into_iter().enumerate() {
            for j in 0..len as i32 {
                let k = j as f32 / len;
                let s = ((self.now * 0.8 + i as f32).sin() * 2.0 * k).round();
                let (vx, vy) = ((top.0 + vx + s).round() as i32, (top.1 + 2.0).round() as i32 + j);
                if !px.has(vx, vy) {
                    px.set(vx, vy, if j % 5 == 2 { 0x6ab84a } else { 0x2e6a26 });
                }
                if j % 6 == 3 {
                    px.set(vx + if (j / 6) % 2 == 0 { -1 } else { 1 }, vy, 0x5aa83e);
                }
            }
        }
        px.draw(self, self.light)
    }

    /// Cây mai (Hồ ngày Tết): thân cong, ba cành mảnh chìa ra (hoa, đèn lồng vẽ ở `looks`). Trả về ba cành (điểm dọc
    /// cành, từ gốc ra ngọn) để gắn hoa.
    pub(super) fn apricot_wood(&self, x: f32, floor: f32) -> Result<[Vec<(f32, f32)>; 3]> {
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), 70.0, -8.0, 7.0, 3.0);
        let at = |j: usize| trunk[j.min(trunk.len() - 1)];
        let branches = [
            px.bough(at(58), (at(58).0 - 38.0, at(58).1 - 14.0), 4.0, 2.5, 1.0),
            px.bough(at(42), (at(42).0 - 30.0, at(42).1 - 6.0), 3.0, 2.5, 1.0),
            px.bough(at(66), (at(66).0 + 12.0, at(66).1 - 18.0), -3.0, 2.0, 1.0),
        ];
        px.wood_pass(MAPLE_BARK, 53);
        px.draw(self, self.light)?;
        Ok(branches)
    }

    /// Cây chà là (Ốc đảo): thân cong có đốt, tàu lá xoè có lá chét, chùm quả.
    pub(super) fn date_palm(&self, x: f32, floor: f32, h: f32) -> Result<()> {
        let mut px = Pixels::default();
        let trunk = px.trunk((x, floor), h, -10.0, 5.0, 3.0);
        px.wood_pass(PALM_BARK, 61);
        // Đốt thân: vạch tối cách đều.
        for (j, &(cx, cy)) in trunk.iter().enumerate().skip(4) {
            if j % 4 == 0 {
                let w = 5.0 - 2.0 * j as f32 / h;
                for x in (cx - w / 2.0).round() as i32..=(cx + w / 2.0 - 1.0).round() as i32 {
                    px.set(x, cy.round() as i32, PALM_BARK.dark);
                }
            }
        }
        let top = *trunk.last().unwrap_or(&(x, floor - h));
        let sway = (self.now * 0.9).sin() * 1.5;
        // Tàu lá (lệch x, lệch y của ngọn so với ngọn thân, độ vồng lên): ba tàu phía sau màu tối vẽ trước, bốn tàu
        // phía trước đè lên.
        let back = [(-12.0, -6.0, 3.0), (10.0, -7.0, 3.0), (-2.0, -11.0, 2.0)];
        let front = [(-19.0, 5.0, 4.0), (18.0, 4.0, 4.0), (-9.0, 10.0, 2.0), (8.0, 11.0, 2.0)];
        for (i, (dx, dy, lift)) in back.into_iter().chain(front).enumerate() {
            let leaves = if i < back.len() { PALM_BACK } else { PALM_FRONT };
            frond(&mut px, top, (dx + sway, dy), lift, leaves, 97 + i as u32 * 13);
        }
        // Chùm quả dưới gốc tàu lá: quả sáng ở trên trái, tối ở dưới phải.
        let (tx, ty) = (top.0.round() as i32, top.1.round() as i32);
        for (dx, dy, hex) in [(-2, 2, 0xa8643a), (0, 3, 0x8a4a2a), (2, 2, 0x8a4a2a), (-1, 4, 0x6a3420), (1, 4, 0x5a2c1a)] {
            px.set(tx + dx, ty + dy, hex);
        }
        px.draw(self, self.light)
    }
}

/// Một tàu lá cọ từ `top` tới ngọn lệch `end`, vồng lên `lift` px rồi rủ xuống. Sống lá liền nét màu sáng; lá chét rủ
/// xuống từ sống lá thành từng nhóm (cách một khe), dài ở gốc, ngắn dần ra ngọn, đầu lá so le. Mặt trên sáng, phần rủ
/// tối dần, đầu lá màu viền: ban đêm chỉ mép trên của tàu có viền trăng, không thành chấm rời.
fn frond(px: &mut Pixels, top: (f32, f32), end: (f32, f32), lift: f32, leaves: Leaves, seed: u32) {
    let (dx, dy) = end;
    let steps = ((dx.abs().max(dy.abs() + 6.0)) * 3.0).ceil() as i32;
    let mut last = None;
    let mut n = 0;
    for s in 0..=steps {
        let k = s as f32 / steps as f32;
        let fx = top.0 + dx * k;
        let fy = top.1 + dy * k + 6.0 * k * k - lift * (k * PI).sin();
        let at = (fx.round() as i32, fy.round() as i32);
        if last == Some(at) {
            continue;
        }
        last = Some(at);
        n += 1;
        let (ix, iy) = at;
        // Lá chét: nghiêng theo hướng tàu; tàu dựng đứng thì xoè hai bên.
        let out = if dx.abs() < 5.0 { if n % 2 == 0 { 1 } else { -1 } } else if dx < 0.0 { -1 } else { 1 };
        if n > 2 && n % 3 != 0 {
            let jag = hash(seed.wrapping_mul(131) ^ (n as u32).wrapping_mul(7919));
            let len = ((1.0 + 4.0 * (1.0 - k)) * (0.75 + 0.5 * jag)).round().max(1.0) as i32;
            for j in 1..=len {
                let tone = if j == len && len >= 3 { leaves.edge } else if j * 2 <= len { leaves.mid } else { leaves.dark };
                let x = ix + (j / 2) * out;
                if !px.has(x, iy + j) || tone != leaves.edge {
                    px.set(x, iy + j, tone);
                }
            }
        }
        px.set(ix, iy, if k < 0.85 { leaves.light } else { leaves.mid });
    }
}

/// Cành cây khô từ `from` theo góc `ang` (radian, 0 là sang phải, âm là lên trên), dài `len`, dày `w`; còn `depth`
/// thì rẽ hai nhánh con ngắn hơn, mảnh hơn.
fn branch(px: &mut Pixels, from: (f32, f32), ang: f32, len: f32, w: f32, depth: u32, seed: u32) {
    let bow = (hash(seed) - 0.5) * 6.0;
    let to = (from.0 + ang.cos() * len, from.1 + ang.sin() * len);
    let points = px.bough(from, to, bow, w, (w * 0.5).max(1.0));
    if depth == 0 {
        return;
    }
    let tip = points[points.len() - 1];
    let mid = points[points.len() / 2 + 1];
    branch(px, tip, ang - 0.5 - hash(seed + 1) * 0.3, len * 0.55, (w * 0.6).max(1.0), depth - 1, seed * 3 + 1);
    branch(px, mid, ang + 0.6 + hash(seed + 2) * 0.3, len * 0.5, (w * 0.5).max(1.0), depth - 1, seed * 3 + 2);
}

const SAKURA_BARK: Bark = Bark { edge: 0x2a1610, dark: 0x4a2a20, mid: 0x6a4434, light: 0x8a624c };
const MAPLE_BARK: Bark = Bark { edge: 0x24160c, dark: 0x3e2818, mid: 0x5a3a26, light: 0x7a5636 };
const DEAD_BARK: Bark = Bark { edge: 0x16121a, dark: 0x3a3442, mid: 0x564e5e, light: 0x7a7284 };
const JUNGLE_BARK: Bark = Bark { edge: 0x1a1008, dark: 0x3e2a16, mid: 0x5a3e22, light: 0x7e5a34 };
const PALM_BARK: Bark = Bark { edge: 0x3a2410, dark: 0x6a4626, mid: 0x9a6a3a, light: 0xbe8e56 };
/// Lá cọ: tàu phía trước, tàu phía sau (tối hơn cho có chiều sâu).
const PALM_FRONT: Leaves = Leaves { edge: 0x1e4a26, dark: 0x2e6a34, mid: 0x4a8c40, light: 0x78b85c };
const PALM_BACK: Leaves = Leaves { edge: 0x183c20, dark: 0x245a2c, mid: 0x3a7636, light: 0x5a9a4a };
