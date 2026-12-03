//! Lấy pet từ Petdex (petdex.dev, thư viện pet định dạng Codex của cộng đồng) cho cửa sổ Nhập pet: người dùng dán link
//! trang pet hoặc slug, app tìm trong danh sách pet của Petdex rồi tải sheet và `pet.json`. Chỉ gọi mạng khi người dùng
//! bấm lấy pet; chỉ tải từ máy chủ của Petdex.

use crate::error::{AppError, AppResult};
use crate::i18n;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const MANIFEST_URL: &str = "https://petdex.dev/api/manifest";
/// Trang của một pet: `https://petdex.dev/pets/<slug>`.
pub const PAGE_PREFIX: &str = "https://petdex.dev/pets/";
/// Chỉ tải sheet và `pet.json` từ những chỗ này.
const ASSET_PREFIXES: [&str; 2] = ["https://assets.petdex.dev/", "https://petdex.dev/"];
const TIMEOUT: Duration = Duration::from_secs(30);
/// Danh sách pet (khoảng 2 MB với 5 nghìn pet) giữ chừng này rồi mới hỏi lại.
const MANIFEST_TTL: Duration = Duration::from_secs(30 * 60);
const MAX_MANIFEST_BYTES: usize = 32 << 20;
const MAX_SHEET_BYTES: usize = 16 << 20;
const MAX_PET_JSON_BYTES: usize = 64 << 10;
const SLUG_MAX_LEN: usize = 100;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    slug: String,
    display_name: String,
    #[serde(default)]
    submitted_by: Option<String>,
    spritesheet_url: String,
    pet_json_url: String,
}

#[derive(Deserialize)]
struct Manifest {
    pets: Vec<Entry>,
}

#[derive(Deserialize, Default)]
struct PetJson {
    #[serde(default)]
    description: Option<String>,
}

/// Pet lấy được: tên, người vẽ, trang Petdex và sheet (base64).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PetdexPet {
    pub slug: String,
    pub name: String,
    pub author: String,
    pub page: String,
    pub description: String,
    pub image: String,
    /// Base64.
    pub sheet: String,
    /// "webp" hoặc "png".
    pub ext: String,
}

/// Danh sách pet của Petdex, giữ lại một lúc để lấy nhiều pet liền không phải tải lại.
#[derive(Default)]
pub struct Petdex {
    cache: Mutex<Option<(Instant, Arc<Vec<Entry>>)>>,
}

impl Petdex {
    /// Lấy pet theo link trang pet hoặc slug (`input`).
    pub async fn fetch(&self, input: &str) -> AppResult<PetdexPet> {
        let slug = slug_of(input).ok_or_else(|| AppError::bad_request(i18n::t("errors.petdexLink")))?;
        let client = client()?;
        let entries = self.entries(&client).await?;
        let entry = entries
            .iter()
            .find(|e| e.slug == slug)
            .cloned()
            .ok_or_else(|| AppError::bad_request(i18n::tf("errors.petdexNotFound", &[("slug", &slug)])))?;
        if !allowed(&entry.spritesheet_url) || !allowed(&entry.pet_json_url) {
            return Err(odd("link"));
        }
        let sheet = download(&client, &entry.spritesheet_url, MAX_SHEET_BYTES).await?;
        let ext = image_ext(&sheet).ok_or_else(|| odd("sheet"))?;
        // pet.json chỉ để lấy câu mô tả; lỗi thì bỏ qua.
        let info: PetJson = match download(&client, &entry.pet_json_url, MAX_PET_JSON_BYTES).await {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => PetJson::default(),
        };
        Ok(PetdexPet {
            page: format!("{PAGE_PREFIX}{}", entry.slug),
            slug: entry.slug,
            name: entry.display_name,
            author: entry.submitted_by.unwrap_or_default(),
            description: info.description.unwrap_or_default(),
            image: entry.spritesheet_url,
            sheet: base64::engine::general_purpose::STANDARD.encode(&sheet),
            ext: ext.to_owned(),
        })
    }

    async fn entries(&self, client: &reqwest::Client) -> AppResult<Arc<Vec<Entry>>> {
        let mut cache = self.cache.lock().await;
        if let Some((at, entries)) = cache.as_ref() {
            if at.elapsed() < MANIFEST_TTL {
                return Ok(entries.clone());
            }
        }
        let bytes = download(client, MANIFEST_URL, MAX_MANIFEST_BYTES).await?;
        let manifest: Manifest = serde_json::from_slice(&bytes).map_err(odd)?;
        let entries = Arc::new(manifest.pets);
        *cache = Some((Instant::now(), entries.clone()));
        Ok(entries)
    }
}

/// Slug từ link trang pet (`https://petdex.dev/pets/boba`, có hay không `https://`, `www.`, `/` cuối, `?...`) hoặc
/// slug gõ thẳng (`boba`).
pub fn slug_of(input: &str) -> Option<String> {
    let input = input.trim();
    let rest = input.strip_prefix("https://").or_else(|| input.strip_prefix("http://")).unwrap_or(input);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let slug = match rest.strip_prefix("petdex.dev/") {
        Some(path) => {
            let path = path.split(['?', '#']).next().unwrap_or_default();
            let mut parts = path.split('/').filter(|p| !p.is_empty());
            match (parts.next(), parts.next()) {
                (Some("pets"), Some(slug)) => slug,
                _ => return None,
            }
        }
        None if rest.contains('/') || rest.contains('.') => return None,
        None => rest,
    };
    let valid = !slug.is_empty()
        && slug.len() <= SLUG_MAX_LEN
        && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then(|| slug.to_ascii_lowercase())
}

fn allowed(url: &str) -> bool {
    ASSET_PREFIXES.iter().any(|prefix| url.starts_with(prefix)) && !url.contains("..")
}

/// Đuôi file theo mấy byte đầu: WebP hay PNG; loại khác không nhận.
pub fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else {
        None
    }
}

fn client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("TinyWorld/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AppError::internal(i18n::tf("errors.httpClient", &[("error", &e)])))
}

/// Tải `url`, dừng khi quá `max` byte.
async fn download(client: &reqwest::Client, url: &str, max: usize) -> AppResult<Vec<u8>> {
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(network_error)?;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        data.extend_from_slice(&chunk);
        if data.len() > max {
            return Err(AppError::bad_request(i18n::t("errors.petdexTooBig")));
        }
    }
    Ok(data)
}

fn network_error(e: reqwest::Error) -> AppError {
    if e.is_connect() || e.is_timeout() {
        AppError::offline(i18n::t("errors.petdexOffline"))
    } else {
        AppError::unavailable(i18n::tf("errors.petdexFailed", &[("error", &e)]))
    }
}

fn odd(error: impl std::fmt::Display) -> AppError {
    AppError::internal(i18n::tf("errors.petdexOdd", &[("error", &error)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_slug_tu_link_hoac_go_thang() {
        for (input, slug) in [
            ("https://petdex.dev/pets/boba", "boba"),
            ("  petdex.dev/pets/Boba/  ", "boba"),
            ("https://www.petdex.dev/pets/usagi-9?tab=1#x", "usagi-9"),
            ("http://petdex.dev/pets/chiikawa_v2/", "chiikawa_v2"),
            ("capvolt", "capvolt"),
        ] {
            assert_eq!(slug_of(input).as_deref(), Some(slug), "{input}");
        }
        for input in ["", "https://petdex.dev/", "https://petdex.dev/docs", "https://evil.dev/pets/boba", "a/b", "boba.zip", "bo ba", "https://petdex.dev/pets/../x"] {
            assert_eq!(slug_of(input), None, "{input}");
        }
    }

    #[test]
    fn chi_tai_tu_may_chu_petdex() {
        assert!(allowed("https://assets.petdex.dev/curated/boba/sprite-v2.webp"));
        assert!(!allowed("https://assets.petdex.dev.evil.com/x.webp"));
        assert!(!allowed("http://assets.petdex.dev/x.webp"));
        assert!(!allowed("https://example.com/x.webp"));
    }

    #[test]
    fn nhan_dang_anh_webp_png() {
        assert_eq!(image_ext(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(image_ext(b"\x89PNG\r\n\x1a\n...."), Some("png"));
        assert_eq!(image_ext(b"GIF89a........"), None);
    }

    #[test]
    fn doc_danh_sach_pet() {
        let body = br#"{ "generatedAt": "x", "total": 1, "pets": [{ "slug": "boba", "displayName": "Boba",
            "kind": "creature", "submittedBy": "railly", "spritesheetUrl": "https://assets.petdex.dev/a.webp",
            "petJsonUrl": "https://assets.petdex.dev/a.json", "zipUrl": "https://assets.petdex.dev/a.zip" }] }"#;
        let manifest: Manifest = serde_json::from_slice(body).unwrap();
        assert_eq!(manifest.pets[0].display_name, "Boba");
        assert_eq!(manifest.pets[0].submitted_by.as_deref(), Some("railly"));
    }
}
