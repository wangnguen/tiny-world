//! Vẽ khung hình góc câu cá (mọi kiểu hồ, kiểu cần) ra thư mục cho trang giới thiệu. Chạy qua
//! `node scripts/render-ponds.mjs`, không chạy tay: `cargo run -p tinyworld-native --example pond-frames -- <thư mục>`.

fn main() {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!("pond-frames: thiếu thư mục ra");
        std::process::exit(2);
    };
    if let Err(err) = tinyworld_native::render_pond_frames(std::path::Path::new(&dir)) {
        eprintln!("pond-frames: {err:#}");
        std::process::exit(1);
    }
}
