//! Hình pixel một màu (bóng cá, vòng sóng, bọt): đánh dấu ô nguyên px của cảnh rồi vẽ mỗi hàng thành vài dải.
//! Mỗi ô chỉ tô một lần nên chỗ các hình chồng nhau không sẫm hơn, mép không nhoè như elip vẽ thẳng.

use crate::gfx::Canvas;
use windows::Win32::Graphics::Direct2D::ID2D1Brush;

pub struct Mask {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    on: Vec<bool>,
}

impl Mask {
    /// Vùng ô từ góc `(x0, y0)` (px của cảnh), rộng `w`, cao `h` ô.
    pub fn new(x0: i32, y0: i32, w: i32, h: i32) -> Self {
        let (w, h) = (w.max(0), h.max(0));
        Self { x0, y0, w, h, on: vec![false; (w * h) as usize] }
    }

    /// Vùng ô bao quanh hình elip tâm `(cx, cy)`, bán trục `rx`, `ry`, thêm `pad` ô mỗi bên.
    pub fn around(cx: f32, cy: f32, rx: f32, ry: f32, pad: i32) -> Self {
        let (x0, y0) = ((cx - rx).floor() as i32 - pad, (cy - ry).floor() as i32 - pad);
        let (x1, y1) = ((cx + rx).ceil() as i32 + pad, (cy + ry).ceil() as i32 + pad);
        Self::new(x0, y0, x1 - x0, y1 - y0)
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        let (i, j) = (x - self.x0, y - self.y0);
        i >= 0 && j >= 0 && i < self.w && j < self.h && self.on[(j * self.w + i) as usize]
    }

    pub fn set(&mut self, x: i32, y: i32) {
        let (i, j) = (x - self.x0, y - self.y0);
        if i >= 0 && j >= 0 && i < self.w && j < self.h {
            self.on[(j * self.w + i) as usize] = true;
        }
    }

    /// Đánh dấu ô có tâm nằm trong elip.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 {
            let dy = (y as f32 + 0.5 - cy) / ry;
            if dy.abs() > 1.0 {
                continue;
            }
            let half = rx * (1.0 - dy * dy).sqrt();
            // Ô có tâm trong khoảng [cx - half, cx + half].
            let from = (cx - half - 0.5).ceil() as i32;
            let to = (cx + half - 0.5).floor() as i32;
            for x in from..=to {
                self.set(x, y);
            }
        }
    }

    /// Ô đang bật mà có ô kề (trên, dưới, trái, phải) tắt: viền 1 px của hình.
    pub fn edge(&self, x: i32, y: i32) -> bool {
        self.get(x, y) && [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| !self.get(x + dx, y + dy))
    }

    /// Vẽ ô trong lòng bằng `core` (`None`: bỏ trống), ô viền bằng `rim`. Ô liền nhau cùng loại gộp thành một dải.
    pub fn draw(&self, canvas: &Canvas, core: Option<&ID2D1Brush>, rim: &ID2D1Brush) {
        for y in self.y0..self.y0 + self.h {
            let mut x = self.x0;
            while x < self.x0 + self.w {
                if !self.get(x, y) {
                    x += 1;
                    continue;
                }
                let edge = self.edge(x, y);
                let start = x;
                while x < self.x0 + self.w && self.get(x, y) && self.edge(x, y) == edge {
                    x += 1;
                }
                let brush = if edge { Some(rim) } else { core };
                if let Some(brush) = brush {
                    canvas.fill_rect(start as f32, y as f32, (x - start) as f32, 1.0, brush);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elip_doi_xung_va_vien_mot_o() {
        let mut m = Mask::around(10.0, 5.0, 6.0, 3.0, 1);
        m.ellipse(10.0, 5.0, 6.0, 3.0);
        for y in 0..12 {
            for x in 0..22 {
                // Tâm ở giữa ô 9|10 và 4|5: hình đối xứng qua tâm.
                assert_eq!(m.get(x, y), m.get(19 - x, 9 - y), "({x}, {y})");
            }
        }
        assert!(m.get(4, 4) && m.edge(4, 4));
        assert!(m.get(10, 5) && !m.edge(10, 5));
        assert!(!m.get(3, 4));
    }
}
