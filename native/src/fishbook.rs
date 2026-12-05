//! Sổ cá: mỗi loài đã câu được bao nhiêu con, con to nhất, đã gặp biến thể màu nào, ngày câu được con đầu tiên. Lưu ở
//! `fishbook.json` trong thư mục dữ liệu; Cài đặt đọc qua command `fishbook`.

use crate::sim::fishing::Catch;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use tinyworld_backend::storage::write_atomic;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub count: u32,
    /// Con to nhất (cm); rác không có.
    pub best: Option<f64>,
    /// Con to nhất là cỡ khủng.
    pub record: bool,
    /// Biến thể màu đã gặp ("albino", "gold").
    pub variants: BTreeSet<String>,
    /// Ngày câu được con đầu tiên, dạng "2026-12-06".
    pub first: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    fish: BTreeMap<String, Entry>,
}

/// Thêm một con vào sổ thì biết: loài mới, to hơn con to nhất trước đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    pub first: bool,
    pub bigger: bool,
}

pub struct FishBook {
    path: PathBuf,
    file: File,
}

impl FishBook {
    pub fn load(path: PathBuf) -> Self {
        let file = std::fs::read(&path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        Self { path, file }
    }

    /// Ghi con `catch` (loài `id`) câu được ngày `day` rồi lưu.
    pub fn add(&mut self, id: &str, catch: &Catch, day: &str) -> Added {
        let added = add(&mut self.file.fish, id, catch, day);
        self.save();
        added
    }

    /// Cả sổ, gửi cho Cài đặt.
    pub fn json(&self) -> serde_json::Value {
        serde_json::to_value(&self.file.fish).unwrap_or_default()
    }

    fn save(&self) {
        let result = serde_json::to_vec(&self.file).map_err(|e| e.to_string()).and_then(|bytes| {
            write_atomic(&self.path, &bytes).map_err(|e| e.message)
        });
        if let Err(e) = result {
            log!("Không lưu được fishbook.json: {e}");
        }
    }
}

fn add(book: &mut BTreeMap<String, Entry>, id: &str, catch: &Catch, day: &str) -> Added {
    let entry = book.entry(id.to_owned()).or_default();
    let first = entry.count == 0;
    if first {
        entry.first = day.to_owned();
    }
    entry.count += 1;
    let bigger = catch.size.is_some_and(|size| entry.best.is_none_or(|best| size > best));
    if bigger {
        entry.best = catch.size;
        entry.record = catch.record;
    }
    if let Some(variant) = catch.variant {
        entry.variants.insert(variant.key().to_owned());
    }
    Added { first, bigger }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::fishing::Variant;

    fn catch(size: Option<f64>, variant: Option<Variant>, record: bool) -> Catch {
        Catch { species: 0, size, variant, record }
    }

    #[test]
    fn ghi_so_con_con_to_nhat_bien_the_ngay_dau() {
        let mut book = BTreeMap::new();
        let first = add(&mut book, "chep", &catch(Some(30.0), None, false), "2026-12-06");
        assert_eq!(first, Added { first: true, bigger: true });
        let smaller = add(&mut book, "chep", &catch(Some(25.0), Some(Variant::Gold), false), "2026-12-07");
        assert_eq!(smaller, Added { first: false, bigger: false });
        let bigger = add(&mut book, "chep", &catch(Some(58.0), None, true), "2026-12-08");
        assert!(bigger.bigger);
        let entry = &book["chep"];
        assert_eq!(entry.count, 3);
        assert_eq!(entry.best, Some(58.0));
        assert!(entry.record);
        assert_eq!(entry.first, "2026-12-06");
        assert!(entry.variants.contains("gold"));
    }

    #[test]
    fn rac_khong_co_co() {
        let mut book = BTreeMap::new();
        let added = add(&mut book, "dep-to-ong", &catch(None, None, false), "2026-12-06");
        assert_eq!(added, Added { first: true, bigger: false });
        assert_eq!(book["dep-to-ong"].best, None);
    }
}
