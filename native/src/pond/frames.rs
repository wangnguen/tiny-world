//! Ảnh động góc câu cá cho trang giới thiệu (`scripts/render-ponds.mjs`): vẽ bằng đúng code của overlay vào bộ nhớ.
//! Mỗi kiểu hồ một chuỗi khung hình (không có cần), mỗi kiểu cần một chuỗi (chỉ cần, dây, phao trên nền trong suốt),
//! cùng cỡ để trang chồng cần lên hồ. Ghi ra `<dir>/pond-<kiểu>.rgba`, `<dir>/rod-<kiểu>.rgba` (ban ngày) và bản
//! `-night` (ban đêm), RGBA, các khung nối nhau từ trên xuống, cùng `<dir>/frames.json` (cỡ, số khung, chỗ pet ngồi).
//! Ao không đột biến, chưa có cá.

use super::{Parts, Rod, Scene, Style, ABOVE, LEFT, RIGHT};
use crate::gfx::Offscreen;
use crate::sim::fishing::{layout, Session};
use anyhow::{Context, Result};
use std::path::Path;

/// Pet rộng chừng này px (định chỗ ngồi, chỗ ao).
const PET_WIDTH: f64 = 60.0;
/// Số khung mỗi giây và số giây một vòng của ảnh động.
const FPS: u32 = 12;
const SECONDS: u32 = 4;

pub fn render(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let (spot, pond) = layout(0.0, 10_000.0, ABOVE, PET_WIDTH, 1.0);
    let mut s = Session::showcase(spot, pond);
    s.fade = 1.0;
    // Qua lúc phao vừa rơi xuống (vòng sóng), phao chỉ nhấp nhô.
    s.time = 10.0;
    let (x0, y0) = (spot - LEFT, pond.floor - ABOVE);
    let (width, height) = ((pond.right + RIGHT - x0).ceil() as u32, ABOVE.ceil() as u32);
    let screen = Offscreen::new(width, height)?;
    let frames = FPS * SECONDS;
    let shoot = |name: String, style: Style, rod: Rod, parts: Parts, night: bool| -> Result<()> {
        let light = if night { 0.0 } else { 1.0 };
        let mut bytes = Vec::with_capacity((width * height * 4 * frames) as usize);
        for i in 0..frames {
            let now = i as f32 / FPS as f32;
            let scene = |canvas: &_| Scene { canvas, s: &s, x0, y0, scale: 1.0, now, light, night, mutation: None, weather: None, style, rod, parts, pixel_scale: 1.0 }.draw();
            bytes.extend(screen.paint(scene)?);
        }
        std::fs::write(dir.join(format!("{name}.rgba")), bytes).with_context(|| name.clone())
    };
    for (night, suffix) in [(false, ""), (true, "-night")] {
        for style in Style::ALL {
            shoot(format!("pond-{}{suffix}", style.key()), style, Rod::default(), Parts::Pond, night)?;
        }
        for rod in Rod::ALL {
            shoot(format!("rod-{}{suffix}", rod.key()), Style::default(), rod, Parts::Rod, night)?;
        }
    }
    let manifest = serde_json::json!({
        "width": width,
        "height": height,
        "frames": frames,
        "fps": FPS,
        "spot": spot - x0,
        "floor": pond.floor - y0,
        "ponds": Style::ALL.map(Style::key),
        "rods": Rod::ALL.map(Rod::key),
    });
    std::fs::write(dir.join("frames.json"), serde_json::to_string_pretty(&manifest)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::scale;
    use crate::sim::mutation::Mutation;

    /// Soát cỡ góc câu theo cỡ pet (skill pond-art): vẽ ao sen, cần gỗ, cầu vồng ở pet 50%, 75%, 100%, 150%, 200% (màn
    /// 100%) ra `$SOAT_DIR/co-<cỡ>-<rộng>x<cao>-<chỗ ngồi>.rgba`, rồi ghép với pet bằng
    /// `.claude/skills/pond-art/pet-sizes.mjs`. Không chạy cùng test thường:
    /// `SOAT_DIR=<thư mục> cargo test -p tinyworld-native --lib ve_goc_cau_theo_co_pet -- --ignored`.
    #[test]
    #[ignore]
    fn ve_goc_cau_theo_co_pet() {
        let dir = std::path::PathBuf::from(std::env::var("SOAT_DIR").expect("SOAT_DIR"));
        let style = std::env::var("SOAT_POND").ok().and_then(|k| Style::from_key(&k)).unwrap_or_default();
        let rod = std::env::var("SOAT_ROD").ok().and_then(|k| Rod::from_key(&k)).unwrap_or_default();
        for k in [0.5_f64, 0.75, 1.0, 1.5, 2.0] {
            // Như `Pond::update` ở màn 100%.
            let zoom = k;
            let floor = ABOVE * zoom;
            let (spot, pond) = layout(0.0, 10_000.0, floor, PET_WIDTH * k, k);
            let mut s = Session::showcase(spot, pond);
            s.fade = 1.0;
            s.time = 10.0;
            let (x0, y0) = (spot - LEFT * zoom, pond.floor - ABOVE * zoom);
            let (width, height) = ((pond.right + RIGHT * zoom - x0).ceil() as u32, (ABOVE * zoom).ceil() as u32);
            let screen = Offscreen::new(width, height).unwrap();
            let bytes = screen
                .paint(|canvas| {
                    canvas.transform(&scale(zoom as f32, zoom as f32));
                    Scene {
                        canvas, s: &s, x0, y0, scale: zoom, now: 0.0, light: 1.0, night: false,
                        mutation: Some(Mutation::Rainbow), weather: None, style, rod, parts: Parts::All,
                        pixel_scale: zoom as f32,
                    }
                    .draw()
                })
                .unwrap();
            std::fs::write(dir.join(format!("co-{k}-{width}x{height}-{}.rgba", spot - x0)), bytes).unwrap();
        }
    }
}
