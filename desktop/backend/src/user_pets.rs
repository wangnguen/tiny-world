//! Pet người dùng tự nhập trong cửa sổ Nhập pet. Mỗi con một thư mục `pets/<id>/` trong thư mục dữ liệu:
//!
//! - `pet.json`, `atlas.webp`: sprite pack như pack đóng gói sẵn (assets/README.md), overlay nạp thẳng từ đây;
//! - `source.webp` hoặc `source.png`: sheet gốc (định dạng pet Codex), để mở lại chọn frame;
//! - `import.json`: nguồn, người vẽ, cách chọn frame (như assets/pet-imports/<pack>/import.json).
//!
//! Lưu thì ghi vào thư mục tạm trước (`stage`), overlay kiểm tra pack (đọc manifest, giải mã ảnh) rồi mới thay thư mục
//! cũ (`commit`), để pack hỏng không bao giờ nằm ở chỗ overlay nạp.

use crate::error::{AppError, AppResult};
use crate::i18n;
use base64::Engine;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Thư mục chứa pet nhập, trong thư mục dữ liệu.
pub const DIR: &str = "pets";
/// Mã pet nhập luôn bắt đầu bằng chừng này, để không trùng pack đóng gói sẵn.
pub const PREFIX: &str = "u-";
const ID_MAX_LEN: usize = 48;
/// Phần tên trong mã tạo từ tên pet dài tối đa chừng này.
const SLUG_MAX_LEN: usize = 32;
/// Tối đa chừng này pet nhập.
pub const MAX_USER_PETS: usize = 60;
pub const MANIFEST: &str = "pet.json";
pub const ATLAS: &str = "atlas.webp";
pub const INFO: &str = "import.json";
/// Sheet gốc nhận WebP hoặc PNG.
const SOURCE_EXTS: [&str; 2] = ["webp", "png"];
pub const MAX_MANIFEST_BYTES: usize = 64 << 10;
pub const MAX_ATLAS_BYTES: usize = 8 << 20;
pub const MAX_SOURCE_BYTES: usize = 16 << 20;
pub const MAX_INFO_BYTES: usize = 64 << 10;
/// Tên pet dài tối đa chừng này ký tự.
pub const NAME_MAX: usize = 40;
/// Thư mục tạm lúc lưu và thư mục cũ lúc thay, cùng chỗ với các pet (đổi tên trong cùng ổ đĩa).
const STAGING: &str = ".staging-";
const OLD: &str = ".old-";

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join(DIR)
}

/// Mã hợp lệ của pet nhập: `u-` rồi chữ thường, số, gạch nối.
pub fn is_user_id(id: &str) -> bool {
    id.len() <= ID_MAX_LEN
        && id.strip_prefix(PREFIX).is_some_and(|rest| {
            !rest.is_empty()
                && !rest.starts_with('-')
                && !rest.ends_with('-')
                && rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Mã cho pet mới từ `hint` (slug Petdex, tên pet): chữ thường không dấu, số, gạch nối; trùng pet đã có thì thêm
/// "-2", "-3"...
pub fn new_id(data_dir: &Path, hint: &str) -> String {
    let mut slug = String::new();
    for c in hint.chars().map(fold) {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= SLUG_MAX_LEN {
            break;
        }
    }
    let slug = match slug.trim_matches('-') {
        "" => "pet",
        slug => slug,
    };
    let base = format!("{PREFIX}{slug}");
    let root = dir(data_dir);
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
        .find(|id| !root.join(id).exists())
        .expect("luôn có mã chưa dùng")
}

/// Bỏ dấu tiếng Việt cho mã ("Mèo Mướp" thành "meo-muop"); chữ khác giữ nguyên.
fn fold(c: char) -> char {
    const GROUPS: [(&str, char); 12] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("ÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬ", 'a'),
        ("èéẻẽẹêềếểễệ", 'e'),
        ("ÈÉẺẼẸÊỀẾỂỄỆ", 'e'),
        ("ìíỉĩị", 'i'),
        ("ÌÍỈĨỊ", 'i'),
        ("òóỏõọôồốổỗộơờớởỡợ", 'o'),
        ("ÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢ", 'o'),
        ("ùúủũụưừứửữự", 'u'),
        ("ÙÚỦŨỤƯỪỨỬỮỰ", 'u'),
        ("ỳýỷỹỵ", 'y'),
        ("ỲÝỶỸỴ", 'y'),
    ];
    if c == 'đ' || c == 'Đ' {
        return 'd';
    }
    GROUPS.iter().find(|(group, _)| group.contains(c)).map_or(c, |(_, plain)| *plain)
}

/// Một pet nhập gửi cho Cài đặt: manifest, atlas (base64) và `import.json` (nguồn, người vẽ; `null` nếu thiếu).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UserPet {
    pub id: String,
    pub manifest: Value,
    pub atlas: String,
    pub info: Value,
}

/// Sheet gốc của một pet nhập (mở lại để sửa).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    /// Base64.
    pub data: String,
    /// "webp" hoặc "png".
    pub ext: String,
    pub info: Value,
}

/// Các file của một pet sắp lưu, đã giải mã base64 và kiểm tra cỡ (`Files::decode`).
#[derive(Debug, Clone, PartialEq)]
pub struct Files {
    pub manifest: Vec<u8>,
    pub atlas: Vec<u8>,
    /// Sheet gốc và đuôi file; `None` khi sửa pet đã có mà không đổi sheet.
    pub source: Option<(Vec<u8>, &'static str)>,
    pub info: Vec<u8>,
}

impl Files {
    /// Kiểm tra cỡ và giải mã các phần cửa sổ Nhập pet gửi. Tên pet (`manifest.name`) phải có, tối đa `NAME_MAX` ký tự.
    pub fn decode(manifest: &Value, atlas: &str, source: Option<(&str, &str)>, info: &Value) -> AppResult<Self> {
        let name = manifest.get("name").and_then(Value::as_str).map(str::trim).unwrap_or_default();
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(AppError::bad_request(i18n::tf("errors.petName", &[("max", &NAME_MAX)])));
        }
        let manifest = serde_json::to_vec_pretty(manifest)?;
        let info = serde_json::to_vec_pretty(info)?;
        if manifest.len() > MAX_MANIFEST_BYTES || info.len() > MAX_INFO_BYTES {
            return Err(too_big());
        }
        let source = match source {
            None => None,
            Some((data, ext)) => {
                let ext = SOURCE_EXTS.into_iter().find(|e| *e == ext).ok_or_else(invalid)?;
                Some((base64_limited(data, MAX_SOURCE_BYTES)?, ext))
            }
        };
        Ok(Self { manifest, atlas: base64_limited(atlas, MAX_ATLAS_BYTES)?, source, info })
    }
}

fn too_big() -> AppError {
    AppError::bad_request(i18n::t("errors.petTooBig"))
}

fn invalid() -> AppError {
    AppError::bad_request(i18n::t("errors.petInvalid"))
}

/// Giải mã base64, từ chối khi quá `max` byte (đo trước trên chuỗi để khỏi giải mã chuỗi cực dài).
fn base64_limited(data: &str, max: usize) -> AppResult<Vec<u8>> {
    if data.len() > max.div_ceil(3) * 4 {
        return Err(too_big());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| invalid())?;
    if bytes.is_empty() {
        return Err(invalid());
    }
    Ok(bytes)
}

fn encode(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Đọc file, từ chối file quá `max` byte.
fn read_limited(path: &Path, max: usize) -> AppResult<Vec<u8>> {
    let size = fs::metadata(path)?.len();
    if size > max as u64 {
        return Err(too_big());
    }
    Ok(fs::read(path)?)
}

/// Mã của các pet nhập đang có, theo thứ tự tên.
pub fn ids(data_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir(data_dir)) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .filter(|id| is_user_id(id))
        .collect();
    ids.sort();
    ids.truncate(MAX_USER_PETS);
    ids
}

/// Mọi pet nhập đọc được; con lỗi (thiếu file, file quá cỡ) bị bỏ qua và ghi log.
pub fn list(data_dir: &Path) -> Vec<UserPet> {
    ids(data_dir)
        .into_iter()
        .filter_map(|id| match read(data_dir, &id) {
            Ok(pet) => Some(pet),
            Err(e) => {
                log!("Pet nhập {id} lỗi, bỏ qua: {}", e.message);
                None
            }
        })
        .collect()
}

fn read(data_dir: &Path, id: &str) -> AppResult<UserPet> {
    let path = dir(data_dir).join(id);
    let manifest = serde_json::from_slice(&read_limited(&path.join(MANIFEST), MAX_MANIFEST_BYTES)?)?;
    let atlas = encode(&read_limited(&path.join(ATLAS), MAX_ATLAS_BYTES)?);
    Ok(UserPet { id: id.to_owned(), manifest, atlas, info: read_info(&path) })
}

fn read_info(path: &Path) -> Value {
    read_limited(&path.join(INFO), MAX_INFO_BYTES)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

/// File sheet gốc trong thư mục `path`, nếu có.
fn source_file(path: &Path) -> Option<(PathBuf, &'static str)> {
    SOURCE_EXTS.into_iter().map(|ext| (path.join(format!("source.{ext}")), ext)).find(|(file, _)| file.is_file())
}

/// Sheet gốc và `import.json` của pet `id`, để mở lại chọn frame.
pub fn source(data_dir: &Path, id: &str) -> AppResult<Source> {
    let path = existing(data_dir, id)?;
    let (file, ext) = source_file(&path).ok_or_else(|| AppError::bad_request(i18n::t("errors.petNoSource")))?;
    Ok(Source { data: encode(&read_limited(&file, MAX_SOURCE_BYTES)?), ext: ext.to_owned(), info: read_info(&path) })
}

/// Thư mục của pet nhập `id` đang có.
fn existing(data_dir: &Path, id: &str) -> AppResult<PathBuf> {
    let path = dir(data_dir).join(id);
    if !is_user_id(id) || !path.is_dir() {
        return Err(AppError::bad_request(i18n::t("errors.petNotFound")));
    }
    Ok(path)
}

/// Ghi `files` của pet `id` vào thư mục tạm, trả về thư mục đó. Sửa pet đã có mà không gửi sheet gốc thì chép sheet cũ
/// sang; pet mới phải có sheet gốc.
pub fn stage(data_dir: &Path, id: &str, files: &Files) -> AppResult<PathBuf> {
    if !is_user_id(id) {
        return Err(AppError::bad_request(i18n::t("errors.petNotFound")));
    }
    let root = dir(data_dir);
    let target = root.join(id);
    recover_pack(&target, &root.join(format!("{OLD}{id}")))?;
    if !target.exists() && ids(data_dir).len() >= MAX_USER_PETS {
        return Err(AppError::bad_request(i18n::tf("errors.petTooMany", &[("max", &MAX_USER_PETS)])));
    }
    let staged = root.join(format!("{STAGING}{id}"));
    let _ = fs::remove_dir_all(&staged);
    fs::create_dir_all(&staged)?;
    let written = write_staged(&staged, &target, files);
    if written.is_err() {
        let _ = fs::remove_dir_all(&staged);
    }
    written.map(|()| staged)
}

fn write_staged(staged: &Path, target: &Path, files: &Files) -> AppResult<()> {
    fs::write(staged.join(MANIFEST), &files.manifest)?;
    fs::write(staged.join(ATLAS), &files.atlas)?;
    fs::write(staged.join(INFO), &files.info)?;
    match (&files.source, source_file(target)) {
        (Some((bytes, ext)), _) => fs::write(staged.join(format!("source.{ext}")), bytes)?,
        (None, Some((file, ext))) => {
            fs::copy(file, staged.join(format!("source.{ext}")))?;
        }
        (None, None) => return Err(AppError::bad_request(i18n::t("errors.petNoSource"))),
    }
    Ok(())
}

/// Thay thư mục của pet `id` bằng thư mục tạm `staged` (`stage`) đã được overlay kiểm tra.
pub fn commit(data_dir: &Path, id: &str, staged: &Path) -> AppResult<()> {
    let root = dir(data_dir);
    let target = root.join(id);
    let old = root.join(format!("{OLD}{id}"));
    recover_pack(&target, &old)?;
    if target.exists() {
        fs::rename(&target, &old)?;
    }
    if let Err(e) = fs::rename(staged, &target) {
        // Trả lại pet cũ.
        if old.exists() {
            let _ = fs::rename(&old, &target);
        }
        return Err(e.into());
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Sau khi tắt ngang lúc thay thư mục, bản đã lưu nằm trong .old-*.
fn recover_pack(target: &Path, old: &Path) -> std::io::Result<()> {
    if old.try_exists()? {
        if target.try_exists()? {
            fs::remove_dir_all(old)?;
        } else {
            fs::rename(old, target)?;
        }
    }
    Ok(())
}

/// Bỏ thư mục tạm khi overlay không nhận pack.
pub fn discard(staged: &Path) {
    let _ = fs::remove_dir_all(staged);
}

/// Xoá pet nhập `id`. Không có thì báo lỗi.
pub fn delete(data_dir: &Path, id: &str) -> AppResult<()> {
    let path = existing(data_dir, id)?;
    fs::remove_dir_all(path)?;
    Ok(())
}

/// Dọn thư mục tạm còn sót lại khi app tắt ngang lúc đang lưu (lúc mở app).
pub fn clean_leftovers(data_dir: &Path) {
    let root = dir(data_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(id) = name.strip_prefix(OLD).filter(|id| is_user_id(id)) {
            if let Err(e) = recover_pack(&root.join(id), &entry.path()) {
                log!("Không khôi phục được pet {id}: {e}");
            }
        } else if name.starts_with(STAGING) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tinyworld-user-pets-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn files(name: &str, source: bool) -> Files {
        let atlas = encode(b"RIFF....WEBP");
        let sheet = encode(b"\x89PNG....");
        Files::decode(
            &json!({ "name": name, "animations": {} }),
            &atlas,
            source.then_some((sheet.as_str(), "png")),
            &json!({ "source": { "type": "file" } }),
        )
        .unwrap()
    }

    fn save(data_dir: &Path, id: &str, files: &Files) -> AppResult<()> {
        let staged = stage(data_dir, id, files)?;
        commit(data_dir, id, &staged)
    }

    #[test]
    fn ma_pet_nhap_chi_nhan_chu_thuong_so_gach_noi() {
        for id in ["u-boba", "u-meo-2", "u-a"] {
            assert!(is_user_id(id), "{id}");
        }
        for id in ["", "u-", "boba", "p-boba", "u-Boba", "u-../x", "u-a/b", "u--a", "u-a-", &format!("u-{}", "a".repeat(60))] {
            assert!(!is_user_id(id), "{id}");
        }
    }

    #[test]
    fn ma_moi_bo_dau_va_khong_trung() {
        let dir = temp_dir("new-id");
        assert_eq!(new_id(&dir, "Mèo Mướp — Đen"), "u-meo-muop-den");
        assert_eq!(new_id(&dir, "boba"), "u-boba");
        assert_eq!(new_id(&dir, "  !!  "), "u-pet");
        assert_eq!(new_id(&dir, &"x".repeat(100)), format!("u-{}", "x".repeat(32)));
        save(&dir, "u-boba", &files("Boba", true)).unwrap();
        assert_eq!(new_id(&dir, "boba"), "u-boba-2");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn luu_doc_lai_sua_va_xoa() {
        let dir = temp_dir("roundtrip");
        save(&dir, "u-boba", &files("Boba", true)).unwrap();
        let pets = list(&dir);
        assert_eq!(pets.len(), 1);
        assert_eq!(pets[0].manifest["name"], "Boba");
        assert_eq!(pets[0].info["source"]["type"], "file");
        assert_eq!(source(&dir, "u-boba").unwrap().ext, "png");
        // Sửa mà không gửi sheet gốc: giữ sheet cũ.
        save(&dir, "u-boba", &files("Boba 2", false)).unwrap();
        assert_eq!(list(&dir)[0].manifest["name"], "Boba 2");
        assert_eq!(source(&dir, "u-boba").unwrap().data, encode(b"\x89PNG...."));
        assert!(fs::read_dir(super::dir(&dir)).unwrap().count() == 1, "không còn thư mục tạm");
        delete(&dir, "u-boba").unwrap();
        assert!(list(&dir).is_empty());
        assert_eq!(delete(&dir, "u-boba").unwrap_err().code, "BAD_REQUEST");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pet_moi_phai_co_sheet_goc() {
        let dir = temp_dir("no-source");
        assert_eq!(stage(&dir, "u-boba", &files("Boba", false)).unwrap_err().code, "BAD_REQUEST");
        assert!(!super::dir(&dir).join(format!("{STAGING}u-boba")).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tu_choi_ten_rong_file_qua_co_va_du_lieu_la() {
        let atlas = encode(b"RIFF");
        let named = |name: &str| json!({ "name": name });
        assert!(Files::decode(&named(" "), &atlas, None, &Value::Null).is_err());
        assert!(Files::decode(&named(&"x".repeat(NAME_MAX + 1)), &atlas, None, &Value::Null).is_err());
        assert!(Files::decode(&named("Boba"), "không phải base64", None, &Value::Null).is_err());
        assert!(Files::decode(&named("Boba"), &atlas, Some((&atlas, "exe")), &Value::Null).is_err());
        let huge = "A".repeat(MAX_ATLAS_BYTES.div_ceil(3) * 4 + 4);
        assert!(Files::decode(&named("Boba"), &huge, None, &Value::Null).is_err());
        assert!(Files::decode(&named("Boba"), &atlas, None, &Value::Null).is_ok());
    }

    #[test]
    fn bo_qua_thu_muc_la_va_don_thu_muc_tam() {
        let dir = temp_dir("leftovers");
        let root = super::dir(&dir);
        fs::create_dir_all(root.join("p-boba")).unwrap();
        fs::create_dir_all(root.join(format!("{STAGING}u-x"))).unwrap();
        fs::create_dir_all(root.join("u-broken")).unwrap();
        assert_eq!(ids(&dir), ["u-broken"]);
        assert!(list(&dir).is_empty(), "thiếu pet.json thì bỏ qua");
        clean_leftovers(&dir);
        assert!(!root.join(format!("{STAGING}u-x")).exists());
        assert!(root.join("p-boba").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mo_lai_phuc_hoi_pet_khi_tat_ngang_luc_thay_thu_muc() {
        let data = temp_dir("interrupted-save");
        let root = super::dir(&data);
        let target = root.join("u-boba");
        let old = root.join(format!("{OLD}u-boba"));
        save(&data, "u-boba", &files("Boba", true)).unwrap();
        let staged = stage(&data, "u-boba", &files("Boba mới", false)).unwrap();
        fs::rename(&target, &old).unwrap();

        clean_leftovers(&data);
        assert_eq!(list(&data)[0].manifest["name"], "Boba");
        assert!(!old.exists());
        assert!(!staged.exists());
        fs::remove_dir_all(data).unwrap();
    }
}
