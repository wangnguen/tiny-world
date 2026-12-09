//! Chụp màn hình cho việc giao `/chup`: mở công cụ cắt màn hình của Windows (`ms-screenclip:`), chờ ảnh người dùng
//! cắt vào clipboard rồi lưu PNG vào thư mục Ảnh\TinyWorld; khung chat hiện ảnh đó để chép, dán lại.

use base64::Engine;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tinyworld_backend::chat;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

/// Chờ người dùng cắt ảnh lâu nhất chừng này (bỏ ngang thì thôi, không báo gì).
const WAIT: Duration = Duration::from_secs(90);
/// Xem clipboard đổi chưa mỗi chừng này.
const POLL: Duration = Duration::from_millis(250);
/// Định dạng clipboard của ảnh: `BITMAPINFO` rồi tới điểm ảnh, không có phần đầu file BMP.
const CF_DIB: u32 = 8;

/// Ảnh vừa chụp: chỗ lưu và ảnh PNG dạng `data:` cho khung chat.
pub struct Shot {
    pub path: PathBuf,
    pub src: String,
}

/// Thư mục `TinyWorld` trong một thư mục quen của Windows (`id`), kể cả khi người dùng đã dời nó sang OneDrive; không
/// đọc được thì lấy `%USERPROFILE%\<fallback>`.
fn known_folder(id: &windows::core::GUID, fallback: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};

    let found = unsafe {
        SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok().and_then(|path| {
            let text = path.to_string().ok();
            CoTaskMemFree(Some(path.0 as *const _));
            text
        })
    };
    let base = found
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(fallback)))?;
    Some(base.join("TinyWorld"))
}

/// Thư mục lưu ảnh chụp: Ảnh\TinyWorld.
pub fn folder() -> Option<PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Pictures, "Pictures")
}

/// Thư mục xuất ghi chú: Tài liệu\TinyWorld.
pub fn documents() -> Option<PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Documents, "Documents")
}

/// Mở công cụ cắt màn hình rồi chờ ảnh (chặn luồng tới `WAIT`: gọi ở luồng riêng). `None`: không mở được, người dùng
/// bỏ ngang, hoặc lưu không được.
pub fn capture() -> Option<Shot> {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};

    // ShellExecute cần COM đơn luồng; luồng này mới tạo.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let mut seen = unsafe { GetClipboardSequenceNumber() };
    if !chat::shell_open("ms-screenclip:") {
        return None;
    }
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        std::thread::sleep(POLL);
        let now = unsafe { GetClipboardSequenceNumber() };
        if now == seen {
            continue;
        }
        match clipboard_dib() {
            // App khác đang giữ clipboard: lần sau đọc lại.
            Err(()) => continue,
            // Chép chữ chứ không phải ảnh: chờ tiếp.
            Ok(None) => seen = now,
            Ok(Some(dib)) => return save(&dib),
        }
    }
    None
}

/// Ảnh trong clipboard (`CF_DIB`). `Err`: không mở được clipboard lúc này.
fn clipboard_dib() -> Result<Option<Vec<u8>>, ()> {
    unsafe {
        OpenClipboard(None).map_err(|_| ())?;
        let data = GetClipboardData(CF_DIB).ok().and_then(|handle: HANDLE| {
            let memory = HGLOBAL(handle.0);
            let pointer = GlobalLock(memory) as *const u8;
            if pointer.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(pointer, GlobalSize(memory)).to_vec();
            let _ = GlobalUnlock(memory);
            Some(bytes)
        });
        let _ = CloseClipboard();
        Ok(data)
    }
}

/// File BMP từ `CF_DIB`: thêm phần đầu file (14 byte) chỉ chỗ bắt đầu điểm ảnh.
fn bmp_file(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |at: usize| dib.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let header = u32_at(0)? as usize;
    let bits = u16::from_le_bytes([*dib.get(14)?, *dib.get(15)?]);
    let compression = u32_at(16)?;
    let used = u32_at(32)? as usize;
    // BI_BITFIELDS với BITMAPINFOHEADER: ba mặt nạ màu nằm sau phần đầu.
    let masks = if header == 40 && compression == 3 { 12 } else { 0 };
    let colors = if bits <= 8 && used == 0 { 1 << bits } else { used };
    let palette = colors * 4;
    let offset = 14 + header + masks + palette;
    let size = 14 + dib.len();
    let mut file = Vec::with_capacity(size);
    file.extend_from_slice(b"BM");
    file.extend_from_slice(&u32::try_from(size).ok()?.to_le_bytes());
    file.extend_from_slice(&[0; 4]);
    file.extend_from_slice(&u32::try_from(offset).ok()?.to_le_bytes());
    file.extend_from_slice(dib);
    Some(file)
}

fn save(dib: &[u8]) -> Option<Shot> {
    let image = match bmp_file(dib).map(|file| image::load_from_memory_with_format(&file, image::ImageFormat::Bmp)) {
        Some(Ok(image)) => image.to_rgb8(),
        Some(Err(e)) => {
            log!("Không đọc được ảnh chụp màn hình: {e}");
            return None;
        }
        None => return None,
    };
    let mut png = Vec::new();
    if let Err(e) = image.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png) {
        log!("Không mã hoá được ảnh chụp màn hình: {e}");
        return None;
    }
    let dir = folder()?;
    let stamp = jiff::Zoned::now().strftime("%Y%m%d-%H%M%S").to_string();
    let path = dir.join(format!("screenshot-{stamp}.png"));
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, &png)) {
        log!("Không lưu được ảnh chụp màn hình vào {}: {e}", path.display());
        return None;
    }
    let src = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
    Some(Shot { path, src })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dib_thanh_file_bmp_doc_duoc() {
        // Ảnh 2x1, 32 bit, BI_RGB: điểm đỏ rồi điểm xanh lá (thứ tự BGRA, hàng dưới lên trên).
        let mut dib = Vec::new();
        for value in [40u32, 2, 1] {
            dib.extend_from_slice(&value.to_le_bytes());
        }
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&[0; 24]);
        dib.extend_from_slice(&[0, 0, 255, 0, 0, 255, 0, 0]);
        let file = bmp_file(&dib).expect("đủ phần đầu");
        let image = image::load_from_memory_with_format(&file, image::ImageFormat::Bmp).expect("BMP hợp lệ").to_rgb8();
        assert_eq!(image.dimensions(), (2, 1));
        assert_eq!(image.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(image.get_pixel(1, 0).0, [0, 255, 0]);
    }
}
