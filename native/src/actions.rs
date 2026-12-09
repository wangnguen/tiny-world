//! Hàng nút cạnh pet: rê chuột vào pet chừng nửa giây thì hiện ba nút tròn (chat, ghi chú, hẹn giờ), con trỏ rời cả
//! pet lẫn hàng nút thì ẩn. Vẽ như nhãn nhiệt độ (`tag.rs`): nền kem viền tím đậm, bóng đổ xuống; nút dưới con trỏ sáng
//! lên. Đứng thành cột cạnh thân pet về phía pet đang nhìn (sát mép màn hình thì sang bên kia), giữa thân: nhãn nhiệt độ
//! ở sau lưng ngang đầu, bong bóng ở trên đầu, không đè nhau.

use crate::gfx::{point, scale, Color, Gfx, Group, Layer};
use crate::sim::terrain::Bounds;
use crate::sim::{js_round, Point, Rect};
use anyhow::Result;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;

/// Việc của một nút.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Chat,
    Notes,
    Remind,
}

/// Thứ tự nút từ trên xuống.
const ACTIONS: [Action; 3] = [Action::Chat, Action::Notes, Action::Remind];
/// Đường kính một nút (CSS pixel).
const SIZE: f64 = 26.0;
/// Khoảng giữa hai nút.
const SPACING: f64 = 5.0;
/// Cách thân pet.
const GAP: f64 = 6.0;
/// Con trỏ cách hàng nút dưới chừng này vẫn tính là trên hàng nút (đi từ pet sang nút không bị ẩn giữa chừng).
const SLACK: f64 = 8.0;
const BORDER: f32 = 2.0;
const SHADOW: f32 = 2.0;
const ICON: f32 = 16.0;
const INK: Color = Color::hex(0x2a2340, 1.0);
const PAPER: Color = Color::hex(0xfffaf0, 1.0);
const HOT: Color = Color::hex(0xffe08a, 1.0);
const FADE_SECONDS: f32 = 0.12;

/// Hình trên nút (SVG 16×16, nét tím đậm). Chuỗi cố định, không có gì người dùng nhập.
fn icon_svg(action: Action) -> &'static str {
    match action {
        // Bong bóng chat có ba chấm.
        Action::Chat => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M2.5 4.2a1.7 1.7 0 0 1 1.7-1.7h7.6a1.7 1.7 0 0 1 1.7 1.7v5.1a1.7 1.7 0 0 1-1.7 1.7H7.2L4.4 13.3v-2.3h-.2a1.7 1.7 0 0 1-1.7-1.7z" fill="#cfe3ff" stroke="#2a2340" stroke-width="1.3" stroke-linejoin="round"/><circle cx="5.6" cy="6.8" r=".9" fill="#2a2340"/><circle cx="8" cy="6.8" r=".9" fill="#2a2340"/><circle cx="10.4" cy="6.8" r=".9" fill="#2a2340"/></svg>"##
        }
        // Tờ ghi chú gập góc, có dòng chữ.
        Action::Notes => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M3.2 2.2h7.3l2.3 2.3v9.3H3.2z" fill="#fff3a6" stroke="#2a2340" stroke-width="1.3" stroke-linejoin="round"/><path d="M10.3 2.4v2.3h2.3" fill="none" stroke="#2a2340" stroke-width="1.1" stroke-linejoin="round"/><path d="M5.2 7.2h5.6M5.2 9.4h5.6M5.2 11.6h3.6" stroke="#2a2340" stroke-width="1.1" stroke-linecap="round"/></svg>"##
        }
        // Đồng hồ báo thức có hai chuông.
        Action::Remind => {
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M2.4 5.1a2.4 2.4 0 0 1 3-3M13.6 5.1a2.4 2.4 0 0 0-3-3" fill="none" stroke="#2a2340" stroke-width="1.3" stroke-linecap="round"/><circle cx="8" cy="8.8" r="4.9" fill="#ffd0c2" stroke="#2a2340" stroke-width="1.3"/><path d="M8 6.2v2.8l1.9 1.2M4.6 13.6l-.9 1M11.4 13.6l.9 1" fill="none" stroke="#2a2340" stroke-width="1.2" stroke-linecap="round"/></svg>"##
        }
    }
}

pub struct PetActions {
    /// Nhóm riêng để đưa hàng nút lên trên các pet lúc hiện.
    group: Group,
    layer: Layer,
    shown: bool,
    /// Góc trên trái của cột nút (CSS pixel) lúc đang hiện.
    origin: Option<Point>,
    hot: Option<Action>,
    /// Lần vẽ trước: nút sáng và pixel màn hình cho một CSS pixel.
    drawn: Option<(Option<Action>, f64)>,
}

/// Bề ngang, bề cao của cột nút (CSS pixel).
fn column() -> (f64, f64) {
    (SIZE, SIZE * ACTIONS.len() as f64 + SPACING * (ACTIONS.len() - 1) as f64)
}

/// Chỗ đặt cột nút (góc trên trái) cạnh thân `body`, về phía pet nhìn (`facing` 1: sang phải), không đủ chỗ thì sang
/// bên kia; giữa thân, không ra khỏi `bounds`.
fn spot(body: Rect, facing: i8, bounds: &Bounds) -> Point {
    let (width, height) = column();
    let right = body.x + body.width + GAP;
    let left = body.x - GAP - width;
    let fits = |x: f64| x >= bounds.left + GAP && x + width <= bounds.right - GAP;
    let (ahead, behind) = if facing > 0 { (right, left) } else { (left, right) };
    let x = if fits(ahead) || !fits(behind) { ahead } else { behind };
    let y = (body.y + (body.height - height) / 2.0).max(bounds.top + GAP).min(bounds.floor - height);
    Point { x, y }
}

impl PetActions {
    pub fn new(gfx: &Gfx) -> Result<Self> {
        let group = gfx.group()?;
        let mut layer = gfx.layer(Some(&group))?;
        layer.set_visible(false)?;
        Ok(Self { group, layer, shown: false, origin: None, hot: None, drawn: None })
    }

    /// Đang hiện.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Đặt hàng nút cạnh thân pet `body` (pet nhìn về `facing`) trong `bounds`; `None` là ẩn.
    pub fn place(&mut self, gfx: &Gfx, body: Option<Rect>, facing: i8, bounds: &Bounds, px: f64) -> Result<()> {
        let Some(body) = body else {
            if self.shown {
                self.shown = false;
                self.origin = None;
                self.hot = None;
                self.layer.set_visible(false)?;
            }
            return Ok(());
        };
        if !self.shown {
            self.shown = true;
            // Pet tạo sau nằm trên: đưa hàng nút lên trên cùng mỗi lần hiện.
            gfx.raise(&self.group)?;
            self.layer.set_visible(true)?;
            gfx.fade_in(&self.layer, FADE_SECONDS)?;
        }
        let at = spot(body, facing, bounds);
        self.origin = Some(at);
        let (width, height) = column();
        let resized =
            self.layer.resize(gfx, (width * px).ceil() as u32, ((height + f64::from(SHADOW)) * px).ceil() as u32)?;
        if resized || self.drawn != Some((self.hot, px)) {
            self.drawn = Some((self.hot, px));
            self.draw(px)?;
        }
        self.layer.move_to((js_round(at.x) * px).round() as f32, (js_round(at.y) * px).round() as f32)
    }

    /// Nút dưới `point` (CSS pixel của overlay).
    pub fn hit(&self, point: Point) -> Option<Action> {
        let origin = self.origin?;
        let r = SIZE / 2.0;
        ACTIONS.into_iter().enumerate().find_map(|(i, action)| {
            let cx = origin.x + r;
            let cy = origin.y + i as f64 * (SIZE + SPACING) + r;
            ((point.x - cx).hypot(point.y - cy) <= r + 1.0).then_some(action)
        })
    }

    /// `point` nằm trên (hay sát) hàng nút: con trỏ đang đi từ pet sang nút, chưa ẩn.
    pub fn near(&self, point: Point) -> bool {
        let Some(origin) = self.origin else {
            return false;
        };
        let (width, height) = column();
        point.x >= origin.x - SLACK
            && point.x <= origin.x + width + SLACK
            && point.y >= origin.y - SLACK
            && point.y <= origin.y + height + SLACK
    }

    /// Đổi nút đang sáng (con trỏ nằm trên). Trả về `true` nếu có đổi (phải vẽ lại).
    pub fn set_hot(&mut self, hot: Option<Action>) -> bool {
        let changed = hot != self.hot;
        self.hot = hot;
        changed
    }

    fn draw(&self, px: f64) -> Result<()> {
        let k = px as f32;
        let r = (SIZE / 2.0) as f32;
        let hot = self.hot;
        self.layer.draw(|canvas| {
            canvas.transform(&scale(k, k));
            let ink = canvas.brush(INK)?;
            let paper = canvas.brush(PAPER)?;
            let light = canvas.brush(HOT)?;
            let shadow = canvas.brush(Color::rgba(42, 35, 64, 0.35))?;
            let circle = |cx: f32, cy: f32, radius: f32| D2D1_ELLIPSE { point: point(cx, cy), radiusX: radius, radiusY: radius };
            for (i, action) in ACTIONS.into_iter().enumerate() {
                let cy = i as f32 * (SIZE + SPACING) as f32 + r;
                unsafe {
                    canvas.dc.FillEllipse(&circle(r, cy + SHADOW, r), &shadow);
                    canvas.dc.FillEllipse(&circle(r, cy, r), &ink);
                    let fill = if hot == Some(action) { &light } else { &paper };
                    canvas.dc.FillEllipse(&circle(r, cy, r - BORDER), fill);
                }
            }
            // Hình vẽ theo pixel màn hình cho nét: bỏ phép phóng to, tính chỗ bằng tay.
            canvas.reset();
            for (i, action) in ACTIONS.into_iter().enumerate() {
                let cy = i as f32 * (SIZE + SPACING) as f32 + r;
                canvas.svg(icon_svg(action), (r - ICON / 2.0) * k, (cy - ICON / 2.0) * k, ICON * k)?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> Bounds {
        Bounds { left: 0.0, right: 1000.0, top: 0.0, floor: 600.0 }
    }

    #[test]
    fn dung_ve_phia_pet_nhin_sat_mep_thi_sang_ben_kia() {
        let body = Rect { x: 400.0, y: 500.0, width: 60.0, height: 60.0 };
        assert_eq!(spot(body, 1, &bounds()).x, 400.0 + 60.0 + GAP);
        assert_eq!(spot(body, -1, &bounds()).x, 400.0 - GAP - SIZE);
        let edge = Rect { x: 960.0, ..body };
        assert_eq!(spot(edge, 1, &bounds()).x, 960.0 - GAP - SIZE, "mép phải: sang trái");
        // Không lọt xuống dưới đáy vùng làm việc.
        let (_, height) = column();
        assert!(spot(body, 1, &bounds()).y + height <= 600.0);
    }
}
